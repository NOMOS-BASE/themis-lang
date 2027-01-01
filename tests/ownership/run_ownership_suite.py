#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Conformance runner for tests/ownership (WP-07, AC-03, LDS 6.2, 6.4).

Runs every fixture under tests/ownership/<group>/<name>/:

- checks the themis-check JSON output codes and schema;
- checks the schema version and every diagnostic code/category against
  spec/diagnostics/registry.json (DR-LDS-D12);
- for fixtures that request lowering, runs themis-lower --json twice, checks
  the TIR schema/canonical versions from spec/tir/themis-tir-schema.md,
  validates the document with tir-check --document, optionally checks the
  tir-verify verdict (`verify`, `verify_mutations`) and checks the requested
  TIR fields (effects, coverage markers, runtime checks, path ids, scope
  regions and exit joins);
- for fixtures that request a lowering rejection, asserts the documented
  rejection message (limitation witnesses).

Prints `ALL <N> CASES PASS` plus a per-group table; exits 1 on failure.
ASCII only, Python standard library only, runs from any working directory.
"""

from __future__ import annotations

import copy
import json
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

GROUPS = ("positive", "prohibition", "rule_boundary", "concurrency")
PACKAGES = ("themis-tir-lower", "themis-tir", "themis-tir-check", "themis-parser", "themis-typeck", "themis-verify")
BINARIES = ("themis-check", "themis-lower", "tir-check", "tir-verify", "themis-print")
TIR_SPEC = "spec/tir/themis-tir-schema.md"
TIR_SCHEMA_RE = re.compile(r"^\*\*Schema version:\*\*\s*(\S+)\s*$", re.MULTILINE)
TIR_CANONICAL_RE = re.compile(r"^\*\*Canonical form version:\*\*\s*(\S+)\s*$", re.MULTILINE)
# The published schema artifact is 0.0.10; V1 no-import lowering keeps emitting
# the 0.0.9 tuple, which is the tuple these source-lowering fixtures expect.
TIR_EMISSION_RE = re.compile(r"^\*\*No-import V1 emission:\*\*\s*(\S+)\s*$", re.MULTILINE)
# Mandatory runtime-check failure behavior per check_kind, taken from the spec:
# overflow traps (DB-0.1 5.2 checked i64 arithmetic), resource_quota is the
# LDS 4.6 recursion budget check and fails with panic_record (TIR schema 1.2.3).
MANDATORY_CHECK_FAILURE_BEHAVIOR = {"overflow": "trap", "resource_quota": "panic_record"}


def repo_root() -> Path:
    return Path(__file__).resolve().parent.parent.parent


def find_cargo() -> str:
    found = shutil.which("cargo")
    if found:
        return found
    home = Path.home() / ".cargo" / "bin" / "cargo"
    return str(home) if home.exists() else "cargo"


def build_binaries(root: Path) -> Path:
    manifest = root / "compiler" / "Cargo.toml"
    cmd = [find_cargo(), "build", "--release", "--manifest-path", str(manifest)]
    for package in PACKAGES:
        cmd += ["-p", package]
    proc = subprocess.run(cmd, cwd=str(root), capture_output=True, text=True, timeout=1800)
    if proc.returncode != 0:
        sys.stdout.write(proc.stdout)
        sys.stderr.write(proc.stderr)
        raise SystemExit("FAIL: cargo build failed (rc=%d)" % proc.returncode)
    release = root / "compiler" / "target" / "release"
    for name in BINARIES:
        if not (release / name).exists():
            raise SystemExit("FAIL: missing release binary %s" % (release / name))
    return release


def load_registry(root: Path) -> tuple[str, dict[str, dict]]:
    path = root / "spec" / "diagnostics" / "registry.json"
    try:
        doc = json.loads(path.read_text(encoding="utf-8"))
        schema = doc["schema_version"]
        codes = {entry["code"]: entry for entry in doc["codes"]}
    except (OSError, ValueError, KeyError) as exc:
        raise SystemExit("FAIL: cannot read registry %s: %s" % (path, exc))
    if not isinstance(schema, str) or not schema:
        raise SystemExit("FAIL: invalid registry schema_version in %s" % path)
    return schema, codes


def load_tir_versions(root: Path) -> tuple[str, str]:
    path = root / TIR_SPEC
    try:
        body = path.read_text(encoding="utf-8")
    except OSError as exc:
        raise SystemExit("FAIL: cannot read TIR schema spec %s: %s" % (path, exc))
    emission = TIR_EMISSION_RE.search(body)
    if emission is None:
        raise SystemExit(
            "FAIL: %s is missing the no-import V1 emission header line" % TIR_SPEC
        )
    return emission.group(1), emission.group(1)


def run(cmd: list[str], cwd: Path | None = None) -> tuple[int, bytes, bytes]:
    proc = subprocess.run(cmd, cwd=str(cwd) if cwd else None, capture_output=True)
    return proc.returncode, proc.stdout, proc.stderr


def text(data: bytes) -> str:
    return data.decode("utf-8", errors="replace")


def list_fixtures(suite_dir: Path) -> list[tuple[str, Path]]:
    fixtures: list[tuple[str, Path]] = []
    for group_dir in sorted(p for p in suite_dir.iterdir() if p.is_dir()):
        for case_dir in sorted(p for p in group_dir.iterdir() if p.is_dir()):
            if (case_dir / "expected.json").exists():
                fixtures.append((group_dir.name, case_dir))
    order = {name: index for index, name in enumerate(GROUPS)}
    fixtures.sort(key=lambda item: (order.get(item[0], len(order)), item[0], item[1].name))
    return fixtures


def count_failure_paths(node) -> int:
    total = 0
    if isinstance(node, dict):
        for key, value in node.items():
            if key == "failure_path":
                total += 1
            total += count_failure_paths(value)
    elif isinstance(node, list):
        for value in node:
            total += count_failure_paths(value)
    return total


def collect_instructions(module: dict) -> list[tuple[str, str, dict]]:
    """Return (function display_name, function id, instruction) in document order."""
    out: list[tuple[str, str, dict]] = []
    for fn in module.get("functions", []):
        for region in fn.get("regions", []):
            for block in region.get("blocks", []):
                for instr in block.get("instructions", []):
                    out.append((fn.get("display_name", ""), fn.get("id", ""), instr))
    return out


def scope_region_records(module: dict) -> list[tuple[str | None, dict]]:
    """Return (scope_name, region) for every scope region in region order."""
    out: list[tuple[str | None, dict]] = []
    for fn in module.get("functions", []):
        for region in fn.get("regions", []):
            if region.get("kind") != "scope":
                continue
            name = None
            for block in region.get("blocks", []):
                if block.get("scope_name"):
                    name = block["scope_name"]
                    break
            out.append((name, region))
    return out


def region_instructions(region: dict) -> list[dict]:
    return [
        instr
        for block in region.get("blocks", [])
        for instr in block.get("instructions", [])
    ]


def check_tir(doc: dict, expected: dict, failures: list[str], label: str) -> None:
    module = doc.get("module", {})
    functions = {fn.get("display_name"): fn for fn in module.get("functions", [])}

    if "function_count" in expected:
        want = expected["function_count"]
        got = len(module.get("functions", []))
        if got != want:
            failures.append("tir function_count expected %d, got %d" % (want, got))

    for name, want_cov in expected.get("function_coverage", {}).items():
        fn = functions.get(name)
        if fn is None:
            failures.append("tir function_coverage: missing function %r" % name)
            continue
        for key, value in want_cov.items():
            got = fn.get("coverage", {}).get(key)
            if got != value:
                failures.append(
                    "tir function_coverage[%s].%s expected %r, got %r" % (name, key, value, got)
                )

    if expected.get("region_coverage_incomplete"):
        for fn in module.get("functions", []):
            regions = fn.get("regions", [])
            if not regions:
                failures.append("tir region_coverage_incomplete: function %s has no regions" % fn.get("id"))
            for region in regions:
                cov = region.get("coverage", {})
                if cov.get("effects") != "incomplete" or cov.get("capabilities") != "incomplete":
                    failures.append(
                        "tir region %s coverage expected incomplete/incomplete, got %r"
                        % (region.get("id"), cov)
                    )

    for name, want_effects in expected.get("function_effects", {}).items():
        fn = functions.get(name)
        if fn is None:
            failures.append("tir function_effects: missing function %r" % name)
            continue
        got = sorted(fn.get("effects", []))
        if got != sorted(want_effects):
            failures.append("tir function_effects[%s] expected %s, got %s" % (name, sorted(want_effects), got))

    if "module_low_level" in expected:
        got = module.get("low_level", False)
        if got != expected["module_low_level"]:
            failures.append("tir low_level expected %r, got %r" % (expected["module_low_level"], got))

    if "module_termination" in expected:
        got = module.get("termination")
        if got != expected["module_termination"]:
            failures.append("tir termination expected %r, got %r" % (expected["module_termination"], got))

    if "mandatory_runtime_checks" in expected:
        want_checks = expected["mandatory_runtime_checks"]
        raw_checks = module.get("runtime_checks") or []
        by_kind = {"overflow": [], "resource_quota": []}
        for check in raw_checks:
            kind = check.get("check_kind")
            if kind not in by_kind:
                failures.append(
                    "tir runtime_check kind %r is not a DB-0.1 mandatory check" % kind
                )
                continue
            by_kind[kind].append(check)
            cid = check.get("check_id")
            if check.get("mandatory") is not True:
                failures.append(
                    "tir runtime_check %s mandatory expected true, got %r"
                    % (cid, check.get("mandatory"))
                )
            want_behavior = MANDATORY_CHECK_FAILURE_BEHAVIOR[kind]
            if check.get("failure_behavior") != want_behavior:
                failures.append(
                    "tir runtime_check %s failure_behavior expected %r, got %r"
                    % (cid, want_behavior, check.get("failure_behavior"))
                )
            if check.get("policy_selected") is not False:
                failures.append(
                    "tir runtime_check %s policy_selected expected false, got %r"
                    % (cid, check.get("policy_selected"))
                )
            if check.get("removable_under") is not None:
                failures.append(
                    "tir runtime_check %s removable_under expected null, got %r"
                    % (cid, check.get("removable_under"))
                )
        for kind in ("overflow", "resource_quota"):
            want_count = want_checks.get(kind, 0)
            got_count = len(by_kind[kind])
            if got_count != want_count:
                failures.append(
                    "tir mandatory runtime_checks.%s expected %d, got %d"
                    % (kind, want_count, got_count)
                )
        if len(raw_checks) != len(by_kind["overflow"]) + len(by_kind["resource_quota"]):
            failures.append(
                "tir unexpected runtime_checks beyond mandatory overflow/resource_quota: got %d"
                % len(raw_checks)
            )
        fn_by_id = {fn.get("id"): fn for fn in module.get("functions", [])}
        quota_by_fn = {}
        for check in by_kind["resource_quota"]:
            point = check.get("program_point", {})
            fid = point.get("function")
            fn = fn_by_id.get(fid)
            cid = check.get("check_id")
            if fn is None:
                failures.append(
                    "tir resource_quota check %s names unknown function %r" % (cid, fid)
                )
                continue
            if fid in quota_by_fn:
                failures.append(
                    "tir function %s has duplicate resource_quota depth check" % fid
                )
            quota_by_fn[fid] = check
            blocks = [
                b.get("id") for r in fn.get("regions", []) for b in r.get("blocks", [])
            ]
            entry_block = blocks[0] if blocks else None
            if point.get("block") != entry_block:
                failures.append(
                    "tir resource_quota check %s expected entry block %r, got %r"
                    % (cid, entry_block, point.get("block"))
                )
            if "instruction" in point:
                failures.append(
                    "tir resource_quota check %s unexpected program_point.instruction %r"
                    % (cid, point.get("instruction"))
                )
            if cid not in (fn.get("runtime_check_ids") or []):
                failures.append(
                    "tir resource_quota check %s missing from function %s runtime_check_ids"
                    % (cid, fid)
                )
        for fn in module.get("functions", []):
            fid = fn.get("id")
            if fn.get("low_level"):
                if fid in quota_by_fn:
                    failures.append(
                        "tir low_level function %s must not carry a resource_quota depth check"
                        % fid
                    )
                continue
            if fid not in quota_by_fn:
                failures.append(
                    "tir function %s missing the resource_quota depth check" % fid
                )
        binop_sites = {}
        for fn in module.get("functions", []):
            for region in fn.get("regions", []):
                for block in region.get("blocks", []):
                    for instr in block.get("instructions", []):
                        if (
                            instr.get("kind") == "binop"
                            and instr.get("op") in ("add", "sub", "mul")
                            and instr.get("type") == {"kind": "i64"}
                        ):
                            binop_sites[
                                (fn.get("id"), block.get("id"), instr.get("id"))
                            ] = instr
        seen_sites = set()
        for check in by_kind["overflow"]:
            point = check.get("program_point", {})
            site = (point.get("function"), point.get("block"), point.get("instruction"))
            cid = check.get("check_id")
            if site not in binop_sites:
                failures.append(
                    "tir overflow check %s does not point at an i64 add/sub/mul binop instruction: %r"
                    % (cid, list(site))
                )
                continue
            if site in seen_sites:
                failures.append(
                    "tir duplicate overflow check for binop %r" % (list(site),)
                )
            seen_sites.add(site)
            fn = fn_by_id.get(site[0], {})
            if cid not in (fn.get("runtime_check_ids") or []):
                failures.append(
                    "tir overflow check %s missing from function %s runtime_check_ids"
                    % (cid, site[0])
                )
        if len(seen_sites) != len(binop_sites):
            missing = sorted(set(binop_sites) - seen_sites)
            failures.append(
                "tir i64 add/sub/mul binops missing overflow check: %r" % (missing,)
            )

    checks = {c.get("check_id"): c for c in module.get("runtime_checks", [])}
    if "panic_sites" in expected:
        instrs = collect_instructions(module)
        panics = [(name, fid, instr) for name, fid, instr in instrs if instr.get("kind") == "panic"]
        want = sorted(expected["panic_sites"], key=lambda p: (p.get("function"), p.get("class")))
        got = sorted(panics, key=lambda p: (p[0], p[2].get("class")))
        if len(got) != len(want):
            failures.append("tir panic_sites expected %d, got %d" % (len(want), len(got)))
        else:
            for (name, fid, instr), spec in zip(got, want):
                if name != spec.get("function"):
                    failures.append("tir panic function expected %r, got %r" % (spec.get("function"), name))
                if instr.get("class") != spec.get("class"):
                    failures.append("tir panic class expected %r, got %r" % (spec.get("class"), instr.get("class")))
                if instr.get("termination") != spec.get("termination"):
                    failures.append(
                        "tir panic termination expected %r, got %r" % (spec.get("termination"), instr.get("termination"))
                    )
                prefix = spec.get("path_id_prefix", "p.panic.")
                if not str(instr.get("path_id", "")).startswith(prefix):
                    failures.append("tir panic path_id expected prefix %r, got %r" % (prefix, instr.get("path_id")))
                rid = instr.get("runtime_check_id")
                if rid not in checks:
                    failures.append("tir panic runtime_check_id %r does not resolve" % rid)
                    continue
                record = checks[rid]
                if record.get("check_kind") != spec.get("check_kind"):
                    failures.append(
                        "tir runtime check kind expected %r, got %r" % (spec.get("check_kind"), record.get("check_kind"))
                    )
                if record.get("failure_behavior") != spec.get("failure_behavior", "panic_record"):
                    failures.append(
                        "tir runtime check failure_behavior expected %r, got %r"
                        % (spec.get("failure_behavior", "panic_record"), record.get("failure_behavior"))
                    )
                if record.get("program_point", {}).get("function") != fid:
                    failures.append(
                        "tir runtime check program_point.function expected %r, got %r"
                        % (fid, record.get("program_point", {}).get("function"))
                    )
                if rid not in functions.get(functions.get(name, {}).get("display_name"), {}).get("runtime_check_ids", []):
                    failures.append("tir runtime_check_id %r missing from function runtime_check_ids" % rid)

    if "conversion_relation_ids" in expected:
        got = sorted(r.get("id") for r in module.get("conversion_relations", []))
        if got != sorted(expected["conversion_relation_ids"]):
            failures.append(
                "tir conversion_relation_ids expected %s, got %s"
                % (sorted(expected["conversion_relation_ids"]), got)
            )

    instrs = collect_instructions(module)
    relation_ids = {r.get("id") for r in module.get("conversion_relations", [])}

    for key, kind in (
        ("propagate_relation_ids", "propagate"),
        ("convert_relation_ids", "convert"),
    ):
        if key in expected:
            got = sorted(
                instr.get("conversion_relation_id")
                for _, _, instr in instrs
                if instr.get("kind") == kind
            )
            if got != sorted(expected[key]):
                failures.append("tir %s expected %s, got %s" % (key, sorted(expected[key]), got))
            for rid in got:
                if rid not in relation_ids:
                    failures.append("tir %s relation id %r does not resolve" % (key, rid))

    if "cancel_path_ids" in expected:
        got = sorted(instr.get("path_id") for _, _, instr in instrs if instr.get("kind") == "cancel")
        if got != sorted(expected["cancel_path_ids"]):
            failures.append("tir cancel_path_ids expected %s, got %s" % (sorted(expected["cancel_path_ids"]), got))

    if "failure_path_count" in expected:
        got = count_failure_paths(module)
        if got != expected["failure_path_count"]:
            failures.append("tir failure_path_count expected %d, got %d" % (expected["failure_path_count"], got))

    for key, kind, fields in (
        ("capability_grants", "capability_grant", ("function", "capability", "boundary")),
        ("capability_derives", "capability_derive", ("function", "capability", "parent", "rights")),
    ):
        if key in expected:
            got = []
            for name, _, instr in instrs:
                if instr.get("kind") == kind:
                    entry = {f: (name if f == "function" else instr.get(f)) for f in fields}
                    got.append(entry)
            want = expected[key]
            norm = lambda items: sorted(json.dumps(i, sort_keys=True) for i in items)
            if norm(got) != norm(want):
                failures.append("tir %s expected %s, got %s" % (key, want, got))

    scopes = scope_region_records(module)
    if "scope_regions" in expected:
        want = expected["scope_regions"]
        if len(scopes) != len(want):
            failures.append("tir scope_regions expected %d scope regions, got %d" % (len(want), len(scopes)))
        for (name, region), spec in zip(scopes, want):
            label_name = spec.get("scope")
            if name != label_name:
                failures.append("tir scope_regions order expected scope %r, got %r" % (label_name, name))
            if region.get("cancel_token") != spec.get("cancel_token"):
                failures.append(
                    "tir scope_regions[%s].cancel_token expected %r, got %r"
                    % (label_name, spec.get("cancel_token"), region.get("cancel_token"))
                )
            if "cancel_tokens" in spec:
                got = [
                    instr.get("token")
                    for instr in region_instructions(region)
                    if instr.get("kind") == "cancel"
                ]
                if got != spec["cancel_tokens"]:
                    failures.append(
                        "tir scope_regions[%s].cancel_tokens expected %r, got %r"
                        % (label_name, spec["cancel_tokens"], got)
                    )

    if "task_parents" in expected:
        got = {}
        for fn in module.get("functions", []):
            for region in fn.get("regions", []):
                if region.get("kind") == "task":
                    got[region.get("name")] = region.get("parent_scope")
        if got != expected["task_parents"]:
            failures.append("tir task_parents expected %r, got %r" % (expected["task_parents"], got))

    if "scope_exit" in expected:
        spec = expected["scope_exit"]
        target = None
        for name, region in scopes:
            if name == spec.get("scope"):
                target = region
        if target is None:
            failures.append("tir scope_exit: missing scope region %r" % spec.get("scope"))
        else:
            block = None
            for candidate in target.get("blocks", []):
                if (candidate.get("terminator") or {}).get("kind") == spec.get("terminator"):
                    block = candidate
            if block is None:
                failures.append(
                    "tir scope_exit: scope %r has no block terminated by %r"
                    % (spec.get("scope"), spec.get("terminator"))
                )
            else:
                instrs = block.get("instructions", [])
                kinds = [instr.get("kind") for instr in instrs]
                tail = spec.get("tail", [])
                if not tail or kinds[-len(tail):] != tail:
                    failures.append("tir scope_exit tail expected %r, got %r" % (tail, kinds))
                if "tasks" in spec:
                    tasks = [instr.get("task") for instr in instrs if instr.get("kind") == "task_join"]
                    if tasks != spec["tasks"]:
                        failures.append("tir scope_exit task_join expected %r, got %r" % (spec["tasks"], tasks))
                joins = [instr.get("scope") for instr in instrs if instr.get("kind") == "scope_join"]
                want_joins = spec["joins"] if "joins" in spec else [spec.get("scope")]
                if joins != want_joins:
                    failures.append(
                        "tir scope_exit scope_join expected %r, got %r" % (want_joins, joins)
                    )
                if "block_count" in spec:
                    got_blocks = len(target.get("blocks", []))
                    if got_blocks != spec["block_count"]:
                        failures.append(
                            "tir scope_exit block_count expected %d, got %d"
                            % (spec["block_count"], got_blocks)
                        )
                if spec.get("single_joins"):
                    all_instrs = region_instructions(target)
                    all_tasks = [i.get("task") for i in all_instrs if i.get("kind") == "task_join"]
                    if "tasks" in spec:
                        want_tasks = spec["tasks"]
                    else:
                        want_tasks = list(dict.fromkeys(all_tasks))
                    if all_tasks != want_tasks:
                        failures.append(
                            "tir scope_exit join duplicate or dead-block task_join: expected %r across region, got %r"
                            % (want_tasks, all_tasks)
                        )
                    all_scopes = [i.get("scope") for i in all_instrs if i.get("kind") == "scope_join"]
                    if all_scopes != want_joins:
                        failures.append(
                            "tir scope_exit join duplicate or dead-block scope_join: expected %r across region, got %r"
                            % (want_joins, all_scopes)
                        )
                    dead_joins = [
                        instr.get("kind")
                        for other_block in target.get("blocks", [])
                        if other_block.get("id") != block.get("id")
                        for instr in other_block.get("instructions", [])
                        if instr.get("kind") in ("task_join", "scope_join")
                    ]
                    if dead_joins:
                        failures.append(
                            "tir scope_exit dead-block joins expected none, got %r" % dead_joins
                        )

    if "scope_join_counts" in expected:
        got_counts: dict[str, int] = {}
        for _, _, instr in collect_instructions(module):
            if instr.get("kind") == "scope_join":
                scope = instr.get("scope")
                got_counts[scope] = got_counts.get(scope, 0) + 1
        want_counts = expected["scope_join_counts"]
        for scope, want_count in want_counts.items():
            got = got_counts.get(scope, 0)
            if got != want_count:
                failures.append(
                    "tir scope_join_counts[%s] expected %d, got %d" % (scope, want_count, got)
                )
        for scope, got in got_counts.items():
            if scope not in want_counts:
                failures.append(
                    "tir scope_join_counts unexpected scope %r with %d scope_join" % (scope, got)
                )

    del label


def report_verdict(data: bytes) -> str:
    try:
        return str(json.loads(text(data)).get("verdict", ""))
    except ValueError:
        return ""


def mutate_tir(tir_doc: dict, mutation: dict) -> dict:
    """Apply one negative witness mutation to a lowered TIR document."""
    mutated = copy.deepcopy(tir_doc)
    for fn in mutated.get("module", {}).get("functions", []):
        for region in fn.get("regions", []):
            if region.get("kind") == "scope" and "timeout_unit" in mutation:
                region.setdefault("timeout", {})["unit"] = mutation["timeout_unit"]
            for block in region.get("blocks", []):
                block["instructions"] = [
                    instr
                    for instr in block.get("instructions", [])
                    if instr.get("kind") not in mutation.get("drop_instruction_kinds", [])
                ]
    return mutated


def check_fixture(release: Path, case_dir: Path, want_schema: str, codes: dict[str, dict],
                  tir_schema: str, tir_canonical: str) -> list[str]:
    failures: list[str] = []
    try:
        expected = json.loads((case_dir / "expected.json").read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        return ["cannot read expected.json: %s" % exc]
    sources = sorted(p.name for p in case_dir.glob("*.themis"))
    if not sources:
        return ["no *.themis source file in fixture directory"]

    want_ok = bool(expected["ok"])
    want_codes = sorted(expected["codes"])
    for code_text in want_codes:
        if code_text not in codes:
            failures.append("expected code %r is not in spec/diagnostics/registry.json" % code_text)
    if want_ok and want_codes:
        failures.append("fixture marks ok true but lists expected codes")
    if not want_ok and not want_codes:
        failures.append("fixture marks ok false but lists no expected code")

    cmd = [str(release / "themis-check"), "--json", "--check"] + sources
    rc1, out1, err1 = run(cmd, cwd=case_dir)
    rc2, out2, err2 = run(cmd, cwd=case_dir)
    if out1 != out2 or rc1 != rc2 or err1 != err2:
        failures.append("themis-check output is not deterministic across two runs")

    want_rc = 0 if want_ok else 1
    if rc1 != want_rc:
        failures.append("themis-check exit code expected %d, got %d" % (want_rc, rc1))
    try:
        document = json.loads(text(out1))
    except ValueError as exc:
        failures.append("themis-check stdout is not one JSON document: %s; stderr=%s" % (exc, text(err1).strip()[:400]))
        return failures

    if document.get("schema_version") != want_schema:
        failures.append("check schema_version expected %r, got %r" % (want_schema, document.get("schema_version")))
    if document.get("ok") != want_ok:
        failures.append("check ok expected %r, got %r" % (want_ok, document.get("ok")))
    got_codes = sorted(document.get("diagnostic_codes", []))
    if got_codes != want_codes:
        failures.append("diagnostic_codes expected %s, got %s" % (want_codes, got_codes))
    for entry in document.get("diagnostics", []):
        code = entry.get("code")
        if code not in codes:
            failures.append("emitted code %r is not in spec/diagnostics/registry.json" % code)
            continue
        spec = codes[code]
        if entry.get("category") != spec.get("category"):
            failures.append("diagnostic %s category expected %r, got %r" % (code, spec.get("category"), entry.get("category")))
        if entry.get("severity") != spec.get("severity"):
            failures.append("diagnostic %s severity expected %r, got %r" % (code, spec.get("severity"), entry.get("severity")))
        if entry.get("schema_version") != want_schema:
            failures.append("diagnostic %s schema_version expected %r, got %r" % (code, want_schema, entry.get("schema_version")))
    for needle in expected.get("forbid_substring", []):
        if needle in text(out1):
            failures.append("check output contains forbidden substring %r" % needle)

    lower_mode = expected.get("lower", "skip")
    if lower_mode != "skip":
        if len(sources) != 1:
            failures.append("lowering requires exactly one source file, got %d" % len(sources))
            return failures
        lower_cmd = [str(release / "themis-lower"), "--json", sources[0]]
        lrc1, lout1, lerr1 = run(lower_cmd, cwd=case_dir)
        lrc2, lout2, lerr2 = run(lower_cmd, cwd=case_dir)
        if lout1 != lout2 or lrc1 != lrc2 or lerr1 != lerr2:
            failures.append("themis-lower output is not deterministic across two runs")
        if lower_mode == "ok":
            if lrc1 != 0:
                failures.append("themis-lower expected exit 0, got %d: %s" % (lrc1, text(lerr1).strip()[:400]))
                return failures
            try:
                tir_doc = json.loads(text(lout1))
            except ValueError as exc:
                failures.append("themis-lower stdout is not one JSON document: %s" % exc)
                return failures
            if tir_doc.get("tir_schema_version") != tir_schema:
                failures.append("tir_schema_version expected %r, got %r" % (tir_schema, tir_doc.get("tir_schema_version")))
            if tir_doc.get("canonical_form_version") != tir_canonical:
                failures.append(
                    "canonical_form_version expected %r, got %r" % (tir_canonical, tir_doc.get("canonical_form_version"))
                )
            with tempfile.TemporaryDirectory(prefix="themis-ownership-") as tmp:
                tir_path = Path(tmp) / "doc.json"
                tir_path.write_bytes(lout1)
                vrc, vout, verr = run([str(release / "tir-check"), "--document", str(tir_path)])
                if vrc != 0:
                    failures.append("tir-check rejected the lowered document: %s" % text(verr).strip()[:400])
                prc, pout, perr = run([str(release / "themis-print"), str(tir_path)])
                if prc != 0:
                    failures.append(
                        "themis-print expected exit 0 (round-trip), got %d: %s"
                        % (prc, text(perr).strip()[:400])
                    )
                elif not text(pout).strip():
                    failures.append("themis-print round-trip produced empty output")
                if expected.get("verify") == "pass":
                    vrc, vout, verr = run([str(release / "tir-verify"), "--json", str(tir_path)])
                    verdict = report_verdict(vout)
                    if vrc != 0 or verdict != "pass":
                        failures.append(
                            "tir-verify expected pass, got rc=%d verdict=%r: %s"
                            % (vrc, verdict, text(verr).strip()[:400])
                        )
                for index, mutation in enumerate(expected.get("verify_mutations", [])):
                    mutated_path = Path(tmp) / ("mutation-%d.json" % index)
                    mutated_path.write_text(
                        json.dumps(mutate_tir(tir_doc, mutation), sort_keys=True, separators=(",", ":")),
                        encoding="utf-8",
                    )
                    vrc, vout, verr = run([str(release / "tir-verify"), "--json", str(mutated_path)])
                    want_verdict = "fail(%s)" % mutation["expect"]
                    got_verdict = report_verdict(vout)
                    if vrc == 0 or got_verdict != want_verdict:
                        failures.append(
                            "tir-verify mutation %d expected %s, got rc=%d verdict=%r: %s"
                            % (index, want_verdict, vrc, got_verdict, text(verr).strip()[:400])
                        )
            check_tir(tir_doc, expected.get("tir", {}), failures, case_dir.name)
        elif lower_mode == "reject":
            if lrc1 == 0:
                failures.append("themis-lower expected a rejection, got exit 0")
            else:
                if "lower_rc" in expected and lrc1 != expected["lower_rc"]:
                    failures.append("themis-lower exit code expected %d, got %d" % (expected["lower_rc"], lrc1))
                needle = expected.get("lower_contains", "")
                haystack = text(lerr1) + "\n" + text(lout1)
                if needle and needle not in haystack:
                    failures.append("themis-lower rejection message missing %r: %s" % (needle, haystack.strip()[:400]))
        else:
            failures.append("unknown lower mode %r" % lower_mode)
    return failures


def main() -> int:
    root = repo_root()
    suite_dir = Path(__file__).resolve().parent
    release = build_binaries(root)
    want_schema, codes = load_registry(root)
    tir_schema, tir_canonical = load_tir_versions(root)
    fixtures = list_fixtures(suite_dir)
    if not fixtures:
        print("FAIL: no fixtures found under %s" % suite_dir)
        return 1

    counts: dict[str, int] = {}
    passed = 0
    failed: list[tuple[str, str, list[str]]] = []
    for group, case_dir in fixtures:
        counts[group] = counts.get(group, 0) + 1
        problems = check_fixture(release, case_dir, want_schema, codes, tir_schema, tir_canonical)
        if problems:
            failed.append((group, case_dir.name, problems))
        else:
            passed += 1

    print("group summary:")
    for group in sorted(counts, key=lambda g: (GROUPS.index(g) if g in GROUPS else 99, g)):
        group_failed = sum(1 for g, _, _ in failed if g == group)
        print(
            "  %-14s %3d cases  %3d pass  %3d fail"
            % (group, counts[group], counts[group] - group_failed, group_failed)
        )
    if failed:
        for group, name, problems in failed:
            print("FAIL %s/%s" % (group, name))
            for problem in problems:
                print("  - %s" % problem)
        print("FAILED %d of %d cases" % (len(failed), len(fixtures)))
        return 1
    print("ALL %d CASES PASS" % passed)
    return 0


if __name__ == "__main__":
    sys.exit(main())
