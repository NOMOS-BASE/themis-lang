#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Conformance runner for tests/tir (WP-05).

Builds the release binaries used by the suite (themis-lower, themis-print,
themis-parse and tir-check), then checks every fixture under
tests/tir/<group>/<name>/:

- positive and unsupported fixtures: deterministic lowering (two byte-identical
  TIR runs and two identical hash records), TIR schema validation, printer
  canonical text versus parser canonical text, TIR re-lowering identity from
  the printed source, symbol ID preservation against themis-parse --json, and
  the unsupported_construct marker / specialization metadata where expected;
- negative ANS fixtures: exit code 1, no TIR on stdout and matching diagnostic
  codes;
- negative TIR document fixtures: tir-check --document exit code 1 and the
  expected TIR diagnostic code.
"""

from __future__ import annotations

import json
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

GROUPS = ("roundtrip", "unsupported", "negative", "external")
PACKAGES = ("themis-tir-lower", "themis-tir", "themis-tir-check", "themis-parser")
BINARIES = ("themis-lower", "themis-print", "themis-parse")
EXPECTED_KEYS = ("ok", "roundtrip", "unsupported")
# The expected version pair is read from the schema artifact instead of a
# hardcoded allowlist: a hardcoded tuple broke every fixture on each schema
# bump.
SCHEMA_SPEC = "spec/tir/themis-tir-schema.md"
SCHEMA_VERSION_RE = re.compile(r"^\*\*Schema version:\*\*\s*(\S+)\s*$", re.MULTILINE)
CANONICAL_VERSION_RE = re.compile(r"^\*\*Canonical form version:\*\*\s*(\S+)\s*$", re.MULTILINE)
V1_EMISSION_RE = re.compile(r"^\*\*No-import V1 emission:\*\*\s*(\S+)\s*$", re.MULTILINE)
IMPORT_EMISSION_RE = re.compile(r"^\*\*Import-using emission:\*\*\s*(\S+)\s*$", re.MULTILINE)
CODE_LINE_RE = re.compile(r"^([A-Z][A-Z0-9]*(?:-[A-Z0-9]+)+):")
TIR_CODE_RE = re.compile(r"^(TIR-[0-9]+)\b")
UNSUPPORTED_CONSTRUCTS = ("load", "unload")


def repo_root() -> Path:
    return Path(__file__).resolve().parent.parent.parent


def load_spec_versions(root: Path) -> tuple[str, str, str, str]:
    """Return (published schema, published canonical, V1 emission, import emission).

    The spec artifact is the single source of truth; a missing or unreadable
    artifact is a hard failure (no silent fallback to an old version tuple).
    Published tuple 0.0.10 is the schema artifact version; no-import V1
    lowering keeps emitting the 0.0.9 tuple and only import-using per-module
    TIR emits 0.0.10.
    """
    path = root / SCHEMA_SPEC
    try:
        body = path.read_text(encoding="utf-8")
    except OSError as exc:
        raise SystemExit("FAIL: cannot read TIR schema spec %s: %s" % (path, exc))
    schema = SCHEMA_VERSION_RE.search(body)
    canonical = CANONICAL_VERSION_RE.search(body)
    v1_emission = V1_EMISSION_RE.search(body)
    import_emission = IMPORT_EMISSION_RE.search(body)
    missing = []
    if schema is None:
        missing.append("Schema version")
    if canonical is None:
        missing.append("Canonical form version")
    if v1_emission is None:
        missing.append("No-import V1 emission")
    if import_emission is None:
        missing.append("Import-using emission")
    if missing:
        raise SystemExit(
            "FAIL: %s has no %s header line" % (SCHEMA_SPEC, " / ".join(missing))
        )
    return schema.group(1), canonical.group(1), v1_emission.group(1), import_emission.group(1)


def find_cargo() -> str:
    found = shutil.which("cargo")
    if found:
        return found
    home = Path.home() / ".cargo" / "bin" / "cargo"
    if home.exists():
        return str(home)
    return "cargo"


def build_binaries(root: Path) -> Path:
    manifest = root / "compiler" / "Cargo.toml"
    cmd = [find_cargo(), "build", "--release", "--manifest-path", str(manifest)]
    for package in PACKAGES:
        cmd += ["-p", package]
    proc = subprocess.run(cmd, cwd=str(root), capture_output=True, text=True)
    if proc.returncode != 0:
        sys.stdout.write(proc.stdout)
        sys.stderr.write(proc.stderr)
        raise SystemExit("FAIL: cargo build failed (rc=%d)" % proc.returncode)
    release = root / "compiler" / "target" / "release"
    for name in BINARIES:
        if not (release / name).exists():
            raise SystemExit("FAIL: missing release binary %s" % (release / name))
    if not (release / "themis-tir-check").exists() and not (release / "tir-check").exists():
        raise SystemExit("FAIL: missing release binary for the TIR validator")
    return release


def run(cmd: list[str], cwd: Path | None = None) -> tuple[int, bytes, bytes]:
    proc = subprocess.run(cmd, cwd=str(cwd) if cwd else None, capture_output=True)
    return proc.returncode, proc.stdout, proc.stderr


def text(data: bytes) -> str:
    return data.decode("utf-8", errors="replace")


def list_fixtures(tir_dir: Path) -> list[tuple[str, Path]]:
    fixtures: list[tuple[str, Path]] = []
    for group_dir in sorted(p for p in tir_dir.iterdir() if p.is_dir()):
        for case_dir in sorted(p for p in group_dir.iterdir() if p.is_dir()):
            if (case_dir / "expected.json").exists():
                fixtures.append((group_dir.name, case_dir))
    order = {name: index for index, name in enumerate(GROUPS)}
    fixtures.sort(key=lambda item: (order.get(item[0], len(order)), item[0], item[1].name))
    return fixtures


def parser_symbols(parse_bin: Path, source: Path) -> tuple[list[str], list[str], list[str]]:
    """Return (all symbol ids, declaration-level symbol ids, module error list)."""
    rc, out, err = run([str(parse_bin), "--json", str(source)])
    if rc != 0:
        return [], [], ["themis-parse --json failed (rc=%d): %s" % (rc, text(err).strip()[:300])]
    try:
        doc = json.loads(out.decode("utf-8"))
    except Exception as exc:  # noqa: BLE001
        return [], [], ["themis-parse --json output is not JSON: %s" % exc]
    if not doc.get("ok"):
        return [], [], ["themis-parse --json reports ok=false"]
    symbols = doc.get("symbols", [])
    all_ids = [entry["id"] for entry in symbols]
    kinds = {entry["id"]: entry["kind"] for entry in symbols}
    decl_kinds = {"record", "enum", "trait", "impl", "capability", "grant", "const", "fn"}
    decl_ids: list[str] = []
    for entry in symbols:
        if entry["kind"] not in decl_kinds:
            continue
        parent = entry.get("parent")
        if parent and kinds.get(parent) == "trait":
            continue
        decl_ids.append(entry["id"])
    return all_ids, decl_ids, []


def collect_instructions(node, kind: str, found: list) -> None:
    if isinstance(node, dict):
        if node.get("kind") == kind:
            found.append(node)
        for value in node.values():
            collect_instructions(value, kind, found)
    elif isinstance(node, list):
        for value in node:
            collect_instructions(value, kind, found)


def tir_symbol_ids(document: dict) -> tuple[str, list[str], list[str]]:
    module = document["module"]
    module_id = module["module_id"]
    decl_ids = [entry["symbol_id"] for entry in module["declarations"]]
    fn_ids = [fn["symbol_id"] for fn in module["functions"]]
    return module_id, decl_ids, fn_ids


def lower_cmd(lower_bin: Path, mode: str, revision: str, source: Path, profile: Path | None) -> list[str]:
    cmd = [str(lower_bin)]
    if mode == "json":
        cmd.append("--json")
    elif mode == "hash":
        cmd.append("--hash")
    cmd += ["--source-revision", revision]
    if profile is not None:
        cmd += ["--profile", str(profile)]
    cmd.append(str(source))
    return cmd


def check_positive(
    binaries: dict[str, Path],
    group: str,
    case: Path,
    expected: dict,
    versions: tuple[str, str, str, str],
) -> list[str]:
    failures: list[str] = []
    source = case / "main.themis"
    if not source.exists():
        return ["missing main.themis"]
    profile = case / "profile.json" if (case / "profile.json").exists() else None
    revision = "tir-suite:%s/%s" % (group, case.name)
    lower_bin = binaries["themis-lower"]

    # (1) lower --json twice: byte-identical; --hash twice: identical.
    rc1, out1, err1 = run(lower_cmd(lower_bin, "json", revision, source, profile))
    rc2, out2, err2 = run(lower_cmd(lower_bin, "json", revision, source, profile))
    if rc1 != 0 or rc2 != 0:
        return [
            "themis-lower --json expected exit 0, got %d/%d; stderr=%s"
            % (rc1, rc2, text(err1).strip()[:300])
        ]
    if out1 != out2:
        failures.append("tir_json differs between run 1 and run 2")
    if err1 != err2:
        failures.append("themis-lower stderr differs between run 1 and run 2")
    try:
        document = json.loads(out1.decode("utf-8"))
    except Exception as exc:  # noqa: BLE001
        return failures + ["tir_json is not JSON: %s" % exc]
    schema_version = document.get("tir_schema_version")
    _published_schema, _published_canonical, expected_schema, _import_emission = versions
    # The no-import V1 emission tuple is 0.0.9/0.0.9 from the spec header; the
    # published artifact tuple (0.0.10) and the import-using emission tuple
    # (0.0.10) are checked by the external-reference fixtures instead.
    expected_canonical = expected_schema
    if schema_version != expected_schema:
        failures.append(
            "tir_schema_version expected %r (no-import V1 emission from %s), got %r"
            % (expected_schema, SCHEMA_SPEC, schema_version)
        )
    if document.get("canonical_form_version") != expected_canonical:
        failures.append(
            "canonical_form_version expected %r (no-import V1 emission from %s), got %r"
            % (expected_canonical, SCHEMA_SPEC, document.get("canonical_form_version"))
        )
    if document.get("source_revision") != revision:
        failures.append("source_revision expected %r, got %r" % (revision, document.get("source_revision")))

    hrc1, hout1, herr1 = run(lower_cmd(lower_bin, "hash", revision, source, profile))
    hrc2, hout2, herr2 = run(lower_cmd(lower_bin, "hash", revision, source, profile))
    if hrc1 != 0 or hrc2 != 0:
        return failures + [
            "themis-lower --hash expected exit 0, got %d/%d; stderr=%s"
            % (hrc1, hrc2, text(herr1).strip()[:300])
        ]
    if hout1 != hout2:
        failures.append("hash record differs between run 1 and run 2")
    if herr1 != herr2:
        failures.append("themis-lower --hash stderr differs between run 1 and run 2")
    try:
        hash_record = json.loads(hout1.decode("utf-8"))
    except Exception as exc:  # noqa: BLE001
        return failures + ["hash record is not JSON: %s" % exc]
    if hash_record.get("canonicalization_version") != expected_canonical:
        failures.append(
            "hash record canonicalization_version expected %r from %s, got %r"
            % (expected_canonical, SCHEMA_SPEC, hash_record.get("canonicalization_version"))
        )
    if hash_record.get("hash_algorithm") != "sha-256":
        failures.append("hash_algorithm expected sha-256, got %r" % hash_record.get("hash_algorithm"))
    digest = hash_record.get("digest", "")
    if not re.fullmatch(r"[0-9a-f]{64}", digest or ""):
        failures.append("hash digest is not 64 lowercase hex chars: %r" % digest)

    with tempfile.TemporaryDirectory(prefix="tir-suite-") as tmp:
        tmpdir = Path(tmp)
        tir_path = tmpdir / "tir.json"
        tir_path.write_bytes(out1)

        # (2) TIR schema validation through tir-check --document.
        vrc, vout, verr = run([str(binaries["tir-check"]), "--document", str(tir_path)])
        if vrc != 0:
            failures.append(
                "tir-check --document expected exit 0, got %d; out=%s err=%s"
                % (vrc, text(vout).strip()[:300], text(verr).strip()[:200])
            )

        # (3) printed canonical ANS equals parser canonical text.
        prc, pout, perr = run([str(binaries["themis-print"]), str(tir_path)])
        if prc != 0:
            failures.append(
                "themis-print expected exit 0, got %d; stderr=%s" % (prc, text(perr).strip()[:300])
            )
            printed = None
        else:
            printed = pout
            crc, cout, cerr = run([str(binaries["themis-parse"]), "--canonical", str(source)])
            if crc != 0:
                failures.append(
                    "themis-parse --canonical failed (rc=%d): %s" % (crc, text(cerr).strip()[:200])
                )
            elif expected.get("canonical_text", True):
                if printed != cout:
                    failures.append(
                        "printed ANS differs from themis-parse --canonical main.themis: %r vs %r"
                        % (text(printed)[:300], text(cout)[:300])
                    )

        # (4) re-lower printed ANS: byte-identical TIR and identical hash.
        if printed is not None:
            printed_path = tmpdir / "printed.themis"
            printed_path.write_bytes(printed)
            rrc, rout, rerr = run(lower_cmd(lower_bin, "json", revision, printed_path, profile))
            if rrc != 0:
                failures.append(
                    "re-lowering printed ANS failed (rc=%d): %s" % (rrc, text(rerr).strip()[:300])
                )
            elif rout != out1:
                failures.append("re-lowered printed ANS produced different TIR bytes")
            rhrc, rhout, rherr = run(lower_cmd(lower_bin, "hash", revision, printed_path, profile))
            if rhrc != 0:
                failures.append(
                    "hash of printed ANS failed (rc=%d): %s" % (rhrc, text(rherr).strip()[:300])
                )
            elif rhout != hout1:
                failures.append("hash of printed ANS differs from source hash")
            prc2, pcanon, _ = run([str(binaries["themis-parse"]), "--canonical", str(printed_path)])
            if prc2 == 0 and pcanon != printed:
                failures.append("themis-print output is not canonical text (parse --canonical differs)")

        # (5) symbol IDs: TIR symbols versus themis-parse --json symbols.
        all_ids, parse_decl_ids, parse_errors = parser_symbols(binaries["themis-parse"], source)
        failures.extend(parse_errors)
        if not parse_errors:
            module_id, decl_ids, fn_ids = tir_symbol_ids(document)
            tir_set = sorted({module_id} | set(decl_ids) | set(fn_ids))
            parser_set = sorted({module_id} | set(parse_decl_ids))
            if tir_set != parser_set:
                failures.append("TIR symbol IDs %s differ from parser declaration symbols %s" % (tir_set, parser_set))
            if len(tir_set) != len(parser_set):
                failures.append("TIR symbol count %d differs from parser count %d" % (len(tir_set), len(parser_set)))
            missing = [sid for sid in tir_set if sid not in all_ids]
            if missing:
                failures.append("TIR symbol IDs missing from themis-parse --json symbols: %s" % missing)
            decl_fn_ids = [
                entry["symbol_id"] for entry in document["module"]["declarations"] if entry["kind"] == "fn"
            ]
            if sorted(decl_fn_ids) != sorted(fn_ids):
                failures.append("function symbol IDs %s differ from fn declaration symbol IDs %s" % (fn_ids, decl_fn_ids))
            if "symbols" in expected:
                want = sorted(expected["symbols"])
                if tir_set != want:
                    failures.append("TIR symbol IDs expected %s, got %s" % (want, tir_set))

    # (6) markers and metadata.
    unsupported_nodes: list = []
    collect_instructions(document, "unsupported_construct", unsupported_nodes)
    if expected.get("unsupported"):
        if not unsupported_nodes:
            failures.append("expected unsupported_construct marker, found none")
        for node in unsupported_nodes:
            if node.get("construct") not in UNSUPPORTED_CONSTRUCTS:
                failures.append("unsupported_construct construct %r not in %s" % (node.get("construct"), UNSUPPORTED_CONSTRUCTS))
            if node.get("type") != {"kind": "unit"}:
                failures.append("unsupported_construct type expected unit, got %r" % node.get("type"))
        if "source_texts" in expected:
            got = sorted(node.get("source_text", "") for node in unsupported_nodes)
            want = sorted(expected["source_texts"])
            if got != want:
                failures.append("unsupported_construct source_text expected %s, got %s" % (want, got))
    elif unsupported_nodes:
        failures.append("unexpected unsupported_construct marker in fixture with unsupported=false")

    if "specializations" in expected:
        specs = document["module"]["metadata"]["specializations"]
        got = sorted(entry["identity"] for entry in specs)
        want = sorted(expected["specializations"])
        if got != want:
            failures.append("specialization identities expected %s, got %s" % (want, got))

    return failures


def check_negative_ans(binaries: dict[str, Path], group: str, case: Path, expected: dict) -> list[str]:
    failures: list[str] = []
    source = case / "main.themis"
    if not source.exists():
        return ["missing main.themis"]
    profile = case / "profile.json" if (case / "profile.json").exists() else None
    revision = "tir-suite:%s/%s" % (group, case.name)
    cmd = lower_cmd(binaries["themis-lower"], "json", revision, source, profile)

    rc1, out1, err1 = run(cmd)
    rc2, out2, err2 = run(cmd)
    if rc1 != 1 or rc2 != 1:
        failures.append("themis-lower --json expected exit 1, got %d/%d" % (rc1, rc2))
    if out1 != out2:
        failures.append("themis-lower stdout differs between run 1 and run 2")
    if err1 != err2:
        failures.append("themis-lower stderr differs between run 1 and run 2")
    if b'"tir_schema_version"' in out1:
        failures.append("stdout contains a TIR document for a check-fail fixture")
    if out1.strip():
        failures.append("stdout is not empty for a check-fail fixture: %r" % text(out1)[:200])
    codes = sorted(
        {match.group(1) for match in (CODE_LINE_RE.match(line) for line in text(err1).splitlines()) if match}
    )
    want = sorted(expected.get("codes", []))
    if codes != want:
        failures.append("diagnostic codes expected %s, got %s" % (want, codes))
    return failures


def canonical_bytes(obj) -> bytes:
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")


def apply_mutation(document: dict, mutation: str) -> None:
    module = document["module"]
    if mutation == "block_args":
        blocks = [block for region in module["functions"][0]["regions"] for block in region["blocks"]]
        params_by_id = {block["id"]: len(block.get("params", [])) for block in blocks}
        for block in blocks:
            terminator = block["terminator"]
            if terminator["kind"] == "br" and params_by_id.get(terminator["target"], 0) > 0:
                terminator["args"] = []
                return
        raise ValueError("no br edge with a parameterized target found")
    if mutation == "unsupported_bad":
        found = []
        collect_instructions(document, "unsupported_construct", found)
        if not found:
            raise ValueError("no unsupported_construct instruction found")
        found[0]["construct"] = "import"
        found[0]["source_text"] = 'import "x"'
        return
    if mutation == "metadata_missing":
        del module["metadata"]
        return
    if mutation == "coverage_missing":
        del module["functions"][0]["coverage"]
        return
    raise ValueError("unknown mutation %r" % mutation)


def check_external_document(
    tir_check: Path,
    group: str,
    case: Path,
    expected: dict,
    import_emission_version: str,
) -> list[str]:
    """Validate a tracked TIR 0.0.10 external-reference fixture.

    The fixture is a committed canonical document (not derived from source
    lowering): `tir-check --document` must accept it when `ok` is true and
    reject it with exactly the expected TIR code set otherwise. The digest
    record and exit code must be stable across two runs and across the plain
    and `--json` output forms.
    """
    failures: list[str] = []
    document_name = expected.get("document")
    if not isinstance(document_name, str):
        return ["external fixture has no `document` file name"]
    document = case / document_name
    if not document.exists():
        return ["missing external document %s" % document_name]
    first = run([str(tir_check), "--document", str(document)])
    second = run([str(tir_check), "--document", str(document)])
    rc1, out1, err1 = first
    rc2, out2, err2 = second
    want_rc = 0 if expected.get("ok") else 1
    if rc1 != want_rc or rc2 != want_rc:
        failures.append("tir-check --document expected exit %d, got %d/%d; out=%s" % (
            want_rc, rc1, rc2, text(out1).strip()[:200]))
    if out1 != out2 or err1 != err2:
        failures.append("tir-check --document output differs between run 1 and run 2")
    if expected.get("ok"):
        try:
            digest = json.loads(out1.decode("utf-8"))
        except Exception as exc:  # noqa: BLE001
            return failures + ["positive external document output is not JSON: %s" % exc]
        if digest.get("hash_algorithm") != "sha-256":
            failures.append("digest hash_algorithm is not sha-256")
        if digest.get("canonicalization_version") != import_emission_version:
            failures.append(
                "digest canonicalization_version is not the import-using emission canonical form %s"
                % import_emission_version
            )
        hexdigest = digest.get("digest")
        if not (isinstance(hexdigest, str) and len(hexdigest) == 64
                and all(ch in "0123456789abcdef" for ch in hexdigest)):
            failures.append("digest is not 64 lowercase hex characters")
        third = run([str(tir_check), "--document", str(document), "--json"])
        try:
            js = json.loads(third[1].decode("utf-8"))
        except Exception as exc:  # noqa: BLE001
            return failures + ["positive external document --json output is not JSON: %s" % exc]
        if js.get("ok") is not True:
            failures.append("positive external --json document reports ok != true")
        if js.get("digest") != digest:
            failures.append("--json digest differs from the plain digest record")
    else:
        codes = sorted({
            match.group(1)
            for match in (TIR_CODE_RE.match(line) for line in text(out1).splitlines())
            if match
        })
        want = sorted(expected.get("codes", []))
        if codes != want:
            failures.append("expected TIR codes %s, got %s" % (want, codes))
    return failures


def check_negative_document(binaries: dict[str, Path], group: str, case: Path, expected: dict) -> list[str]:
    failures: list[str] = []
    revision = "tir-suite:%s/%s" % (group, case.name)
    source = case / "main.themis"
    tracked = case / expected["document"]
    use_tracked = tracked.exists()
    derived: bytes | None = None
    derived_schema = None
    if "mutation" in expected:
        if not source.exists():
            return ["missing main.themis for mutation %s" % expected["mutation"]]
        rc, out, err = run(lower_cmd(binaries["themis-lower"], "json", revision, source, None))
        if rc != 0:
            failures.append(
                "base main.themis does not lower (rc=%d): %s" % (rc, text(err).strip()[:200])
            )
        else:
            try:
                base = json.loads(out.decode("utf-8"))
                derived_schema = base.get("tir_schema_version")
                mutated = json.loads(out.decode("utf-8"))
                apply_mutation(mutated, expected["mutation"])
                derived = canonical_bytes(mutated)
            except Exception as exc:  # noqa: BLE001
                failures.append("cannot derive %s mutation: %s" % (expected["mutation"], exc))
    if use_tracked and derived_schema is not None:
        try:
            tracked_schema = json.loads(tracked.read_text(encoding="utf-8")).get("tir_schema_version")
        except Exception:  # noqa: BLE001
            tracked_schema = None
        if tracked_schema != derived_schema:
            use_tracked = False
    if not use_tracked and derived is None:
        return failures + ["no usable document: tracked file missing and no derivable mutation"]

    with tempfile.TemporaryDirectory(prefix="tir-suite-") as tmp:
        if use_tracked:
            document = tracked
            mode = "tracked"
        else:
            document = Path(tmp) / "document.json"
            document.write_bytes(derived)
            mode = "derived"
        cmd = [str(binaries["tir-check"]), "--document", str(document)]
        rc1, out1, err1 = run(cmd)
        rc2, out2, err2 = run(cmd)
        if rc1 != 1 or rc2 != 1:
            failures.append(
                "tir-check --document (%s) expected exit 1, got %d/%d; out=%s"
                % (mode, rc1, rc2, text(out1).strip()[:200])
            )
        if out1 != out2 or err1 != err2:
            failures.append("tir-check --document output differs between run 1 and run 2")
        codes = sorted(
            {match.group(1) for match in (TIR_CODE_RE.match(line) for line in text(out1).splitlines()) if match}
        )
        want = sorted(expected.get("codes", []))
        if codes != want:
            failures.append(
                "TIR diagnostic codes expected %s, got %s (stdout=%s)"
                % (want, codes, text(out1).strip()[:200])
            )
    return failures


def main() -> int:
    root = repo_root()
    tir_dir = Path(__file__).resolve().parent
    versions = load_spec_versions(root)
    print(
        "TIR versions from %s: published schema=%s canonical=%s; no-import V1 emission=%s; import-using emission=%s"
        % (SCHEMA_SPEC, versions[0], versions[1], versions[2], versions[3])
    )
    release = build_binaries(root)
    binaries = {name: release / name for name in BINARIES}
    tir_check = release / "themis-tir-check"
    if not tir_check.exists():
        tir_check = release / "tir-check"
    binaries["tir-check"] = tir_check

    fixtures = list_fixtures(tir_dir)
    if not fixtures:
        print("FAIL: no fixtures found under %s" % tir_dir)
        return 1

    counts: dict[str, int] = {}
    passed = 0
    failed: list[tuple[str, str, list[str]]] = []
    for group, case in fixtures:
        counts[group] = counts.get(group, 0) + 1
        try:
            expected = json.loads((case / "expected.json").read_text(encoding="utf-8"))
        except Exception as exc:  # noqa: BLE001
            failed.append((group, case.name, ["expected.json is not valid JSON: %s" % exc]))
            continue
        missing = [key for key in EXPECTED_KEYS if key not in expected]
        if missing:
            failed.append((group, case.name, ["expected.json missing keys: %s" % missing]))
            continue
        if group == "external":
            problems = check_external_document(
                binaries["tir-check"], group, case, expected, versions[3]
            )
        elif expected.get("ok"):
            problems = check_positive(binaries, group, case, expected, versions)
        elif "document" in expected:
            problems = check_negative_document(binaries, group, case, expected)
        else:
            problems = check_negative_ans(binaries, group, case, expected)
        if problems:
            failed.append((group, case.name, problems))
        else:
            passed += 1

    print("group summary:")
    for group in sorted(counts, key=lambda g: (GROUPS.index(g) if g in GROUPS else 99, g)):
        group_failed = sum(1 for g, _, _ in failed if g == group)
        print(
            "  %-12s %3d fixtures  %3d pass  %3d fail"
            % (group, counts[group], counts[group] - group_failed, group_failed)
        )

    if failed:
        for group, name, problems in failed:
            print("FAIL %s/%s" % (group, name))
            for problem in problems:
                print("  - %s" % problem)
        print("FAILED %d of %d fixtures" % (len(failed), len(fixtures)))
        return 1

    print("ALL %d FIXTURES PASS" % passed)
    return 0


if __name__ == "__main__":
    sys.exit(main())
