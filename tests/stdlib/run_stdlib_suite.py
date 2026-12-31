#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Fixture coverage runner for tests/stdlib (GATE-13, WP-22 to WP-25).

The runner parses the standard-library companion artifact
spec/stdlib/themis-stdlib.md and the host runtime table of
spec/abi/themis-abi-arm64.md section 3.4 at run time on every invocation. No
version string, module ID, error code, conformance ID or ABI symbol is
hardcoded here: if the artifacts change, the parsed sets change with them and
the FEATURE-MAP comparison follows the artifact sets.

Parsing rules (anchored table rows, never prose):
- version: first line matching ``**Version:** <x.y.z>``;
- module IDs: table rows whose first cell is a backticked ``std.<a>.<b>``
  token (module inventory tables of sections 2.1 to 14.1);
- error codes: table rows whose first cell is a backticked ``STD-E-<AREA>-NN``
  token (error-code tables of sections 2.3 to 14.3);
- conformance IDs: table rows whose first cell is a backticked
  ``STD-<AREA>-NN`` token with ``STD-E-`` excluded (conformance tables of
  sections 2.5 to 14.5); prose mentions such as "a conformance ID follows
  STD-COR-01" are not table rows and are excluded;
- ABI symbols: table rows of section 3.4 whose first cell is a backticked
  ``_themis_rt_*`` token, bounded by the next section heading.

Fixture discovery layout (see README.md):
tests/stdlib/modules/<module_id>/<kind>/<case>/ with <kind> in
positive, negative, capability, refusal, reloadable. A reloadable fixture set
passes the GATE-13 check only when the case directories load_01, load_02,
load_03, load_04 and load_05 are all present. A case directory may carry an
expected.json descriptor; the scaffold reads and JSON-checks it only when it is
present, because the descriptor schema is fixed by the harness design card.

Status: the gate passes only when every module has at least one positive
fixture, at least one negative fixture and the five reloadable cases
load_01 to load_05, and every conformance ID has a fixture row in
FEATURE-MAP.md (Status is not ``not yet implemented`` and Fixtures is not
``none``). Otherwise the runner exits 1 and records status ``incomplete``.
"""

from __future__ import annotations

import argparse
import datetime
import json
import re
import subprocess
import sys
from pathlib import Path

KINDS = ("positive", "negative", "capability", "refusal", "reloadable")
RELOADABLE_CASES = ("load_01", "load_02", "load_03", "load_04", "load_05")
BASELINE_COUNTS = {
    "modules": 27,
    "codes": 80,
    "conformance_ids": 53,
    "abi_symbols": 16,
}

VERSION_LINE_RE = re.compile(
    r"^\*\*Version:\*\*[ \t]*([0-9]+\.[0-9]+\.[0-9]+)[ \t]*$", re.MULTILINE
)
MODULE_ID_RE = re.compile(r"^std\.[a-z]+\.[a-z]+$")
MODULE_TOKEN_RE = re.compile(r"std\.[a-z]+\.[a-z]+")
MODULE_ROW_RE = re.compile(r"^\|\s*`(std\.[a-z]+\.[a-z]+)`\s*\|")
CODE_ROW_RE = re.compile(r"^\|\s*`(STD-E-[A-Z]+-[0-9]+)`\s*\|")
CONFORMANCE_ROW_RE = re.compile(
    r"^\|\s*`(STD-(?!E-)[A-Z]+-[0-9]+)`\s*\|\s*(.+?)\s*\|\s*$"
)
ABI_SECTION_RE = re.compile(r"^###\s+3\.4\b")
SECTION_HEADING_RE = re.compile(r"^#{2,3}\s")
ABI_ROW_RE = re.compile(r"^\|\s*`(_themis_rt_[a-z_]+)`\s*\|")

FEATURE_CONFORMANCE_ROW_RE = re.compile(
    r"^\|\s*`?(STD-(?!E-)[A-Z]+-[0-9]+)`?\s*\|"
)
FEATURE_MODULE_ROW_RE = re.compile(r"^\|\s*`?(std\.[a-z]+\.[a-z]+)`?\s*\|")

EXPECTATION_KIND_MAP = {
    "positive": ["positive"],
    "negative": ["negative"],
    "capability": ["capability"],
    "capability refusal": ["refusal"],
    "network api must": ["positive", "negative"],
    "reloadable": ["reloadable"],
    "requirement coverage": ["positive"],
}


def repo_root() -> Path:
    return Path(__file__).resolve().parent.parent.parent


def split_row(line: str) -> list[str]:
    return [cell.strip() for cell in line.strip().strip("|").split("|")]


def read_text(path: Path) -> str:
    try:
        return path.read_text(encoding="utf-8")
    except OSError as exc:
        raise SystemExit("FAIL: cannot read %s: %s" % (path, exc))


def parse_spec(root: Path) -> dict:
    path = root / "spec" / "stdlib" / "themis-stdlib.md"
    text = read_text(path)

    version_match = VERSION_LINE_RE.search(text)
    if not version_match:
        raise SystemExit("FAIL: no **Version:** line in %s" % path)
    version = version_match.group(1)

    modules: list[str] = []
    codes: list[str] = []
    conf_ids: list[str] = []
    conf_expect: dict[str, str] = {}
    for line in text.splitlines():
        match = MODULE_ROW_RE.match(line)
        if match:
            module = match.group(1)
            if module not in modules:
                modules.append(module)
            continue
        match = CODE_ROW_RE.match(line)
        if match:
            code = match.group(1)
            if code not in codes:
                codes.append(code)
            continue
        match = CONFORMANCE_ROW_RE.match(line)
        if match:
            conf_id = match.group(1)
            if conf_id not in conf_ids:
                conf_ids.append(conf_id)
            conf_expect[conf_id] = match.group(2)

    return {
        "path": path,
        "version": version,
        "modules": modules,
        "codes": codes,
        "conformance_ids": conf_ids,
        "conformance_expect": conf_expect,
    }


def parse_abi(root: Path) -> dict:
    path = root / "spec" / "abi" / "themis-abi-arm64.md"
    text = read_text(path)
    symbols: list[str] = []
    in_section = False
    for line in text.splitlines():
        if ABI_SECTION_RE.match(line):
            in_section = True
            continue
        if in_section and SECTION_HEADING_RE.match(line):
            break
        if not in_section:
            continue
        match = ABI_ROW_RE.match(line)
        if match:
            symbol = match.group(1)
            if symbol not in symbols:
                symbols.append(symbol)
    return {"path": path, "symbols": symbols}


def expected_kinds(expectation: str) -> list[str] | None:
    prefix = expectation.split(":", 1)[0].strip().lower()
    return EXPECTATION_KIND_MAP.get(prefix)


def parse_feature_map(path: Path) -> dict:
    text = read_text(path)
    conformance: dict[str, dict] = {}
    conformance_order: list[str] = []
    modules: dict[str, dict] = {}
    module_order: list[str] = []
    for line in text.splitlines():
        match = FEATURE_CONFORMANCE_ROW_RE.match(line)
        if match:
            cells = split_row(line)
            conf_id = match.group(1)
            entry = {
                "cluster": cells[1] if len(cells) > 1 else "",
                "modules": MODULE_TOKEN_RE.findall(cells[2]) if len(cells) > 2 else [],
                "kinds": split_list(cells[3]) if len(cells) > 3 else [],
                "status": cells[4] if len(cells) > 4 else "",
                "fixtures": cells[5] if len(cells) > 5 else "",
            }
            if conf_id not in conformance:
                conformance_order.append(conf_id)
            conformance[conf_id] = entry
            continue
        match = FEATURE_MODULE_ROW_RE.match(line)
        if match:
            cells = split_row(line)
            module = match.group(1)
            entry = {
                "cluster": cells[1] if len(cells) > 1 else "",
                "capabilities": cells[2] if len(cells) > 2 else "",
                "kinds": split_list(cells[3]) if len(cells) > 3 else [],
                "status": cells[4] if len(cells) > 4 else "",
            }
            if module not in modules:
                module_order.append(module)
            modules[module] = entry
    return {
        "path": path,
        "conformance": conformance,
        "conformance_order": conformance_order,
        "modules": modules,
        "module_order": module_order,
    }


def split_list(cell: str) -> list[str]:
    return [item.strip() for item in cell.split(",") if item.strip()]


def feature_map_errors(spec: dict, feature_map: dict) -> list[str]:
    errors: list[str] = []
    spec_conf = set(spec["conformance_ids"])
    map_conf = set(feature_map["conformance"])
    spec_mods = set(spec["modules"])
    map_mods = set(feature_map["modules"])

    missing_conf = sorted(spec_conf - map_conf)
    extra_conf = sorted(map_conf - spec_conf)
    if missing_conf:
        errors.append("FEATURE-MAP missing conformance IDs: %s" % ", ".join(missing_conf))
    if extra_conf:
        errors.append("FEATURE-MAP has conformance IDs absent from spec: %s" % ", ".join(extra_conf))
    if feature_map["conformance_order"] != spec["conformance_ids"]:
        errors.append("FEATURE-MAP conformance-ID row order differs from spec order")

    missing_mods = sorted(spec_mods - map_mods)
    extra_mods = sorted(map_mods - spec_mods)
    if missing_mods:
        errors.append("FEATURE-MAP missing module IDs: %s" % ", ".join(missing_mods))
    if extra_mods:
        errors.append("FEATURE-MAP has module IDs absent from spec: %s" % ", ".join(extra_mods))
    if feature_map["module_order"] != spec["modules"]:
        errors.append("FEATURE-MAP module-ID row order differs from spec order")

    for conf_id in spec["conformance_ids"]:
        entry = feature_map["conformance"].get(conf_id)
        if entry is None:
            continue
        if not entry["modules"]:
            errors.append("FEATURE-MAP %s has no module IDs in Module(s)" % conf_id)
        unknown_mods = sorted(set(entry["modules"]) - spec_mods)
        if unknown_mods:
            errors.append(
                "FEATURE-MAP %s names unknown module IDs: %s"
                % (conf_id, ", ".join(unknown_mods))
            )
        if not entry["kinds"]:
            errors.append("FEATURE-MAP %s has no required fixture kinds" % conf_id)
        unknown_kinds = sorted(set(entry["kinds"]) - set(KINDS))
        if unknown_kinds:
            errors.append(
                "FEATURE-MAP %s names unknown fixture kinds: %s"
                % (conf_id, ", ".join(unknown_kinds))
            )
        derived = expected_kinds(spec["conformance_expect"].get(conf_id, ""))
        if derived is not None and sorted(entry["kinds"]) != sorted(derived):
            errors.append(
                "FEATURE-MAP %s fixture kinds %s differ from spec expectation kinds %s"
                % (conf_id, entry["kinds"], derived)
            )
        if not entry["status"]:
            errors.append("FEATURE-MAP %s has an empty Status" % conf_id)

    for module in spec["modules"]:
        entry = feature_map["modules"].get(module)
        if entry is None:
            continue
        if not entry["kinds"]:
            errors.append("FEATURE-MAP module %s has no required fixture kinds" % module)
        unknown_kinds = sorted(set(entry["kinds"]) - set(KINDS))
        if unknown_kinds:
            errors.append(
                "FEATURE-MAP module %s names unknown fixture kinds: %s"
                % (module, ", ".join(unknown_kinds))
            )
        if not entry["status"]:
            errors.append("FEATURE-MAP module %s has an empty Status" % module)
    return errors


def discover_fixtures(root: Path, modules: list[str]) -> dict:
    modules_dir = root / "tests" / "stdlib" / "modules"
    per_module: dict[str, dict] = {}
    fixtures_found = 0
    expected_files = 0
    fixture_errors: list[str] = []
    for module in modules:
        counts = {kind: 0 for kind in KINDS}
        reloadable_cases: list[str] = []
        module_dir = modules_dir / module
        if module_dir.is_dir():
            for kind in KINDS:
                kind_dir = module_dir / kind
                if not kind_dir.is_dir():
                    continue
                case_dirs = sorted(p for p in kind_dir.iterdir() if p.is_dir())
                counts[kind] = len(case_dirs)
                if kind == "reloadable":
                    reloadable_cases = [p.name for p in case_dirs]
                for case_dir in case_dirs:
                    fixtures_found += 1
                    expected_path = case_dir / "expected.json"
                    if expected_path.is_file():
                        expected_files += 1
                        try:
                            document = json.loads(expected_path.read_text(encoding="utf-8"))
                        except (OSError, ValueError) as exc:
                            fixture_errors.append(
                                "%s: expected.json is not valid JSON: %s"
                                % (expected_path.relative_to(root), exc)
                            )
                            continue
                        if not isinstance(document, dict):
                            fixture_errors.append(
                                "%s: expected.json is not a JSON object"
                                % expected_path.relative_to(root)
                            )
        per_module[module] = {
            "positive": counts["positive"],
            "negative": counts["negative"],
            "capability": counts["capability"],
            "refusal": counts["refusal"],
            "reloadable": counts["reloadable"],
            "reloadable_cases": reloadable_cases,
        }
    return {
        "per_module": per_module,
        "fixtures_found": fixtures_found,
        "expected_files": expected_files,
        "fixture_errors": fixture_errors,
    }


def git_head(root: Path) -> str | None:
    try:
        proc = subprocess.run(
            ["git", "rev-parse", "HEAD"],
            cwd=str(root),
            capture_output=True,
            text=True,
        )
    except OSError:
        return None
    sha = proc.stdout.strip()
    return sha if proc.returncode == 0 and sha else None


def build_results(root: Path) -> dict:
    spec = parse_spec(root)
    abi = parse_abi(root)
    feature_map = parse_feature_map(root / "tests" / "stdlib" / "FEATURE-MAP.md")
    map_errors = feature_map_errors(spec, feature_map)
    discovery = discover_fixtures(root, spec["modules"])

    missing_modules: list[str] = []
    for module in spec["modules"]:
        entry = discovery["per_module"][module]
        cases = entry["reloadable_cases"]
        reloadable_complete = all(case in cases for case in RELOADABLE_CASES)
        if entry["positive"] < 1 or entry["negative"] < 1 or not reloadable_complete:
            missing_modules.append(module)

    missing_conformance: list[str] = []
    for conf_id in spec["conformance_ids"]:
        row = feature_map["conformance"].get(conf_id)
        if row is None:
            missing_conformance.append(conf_id)
            continue
        fixtures_cell = row["fixtures"].strip().lower()
        if row["status"].strip().lower() == "not yet implemented" or fixtures_cell in ("", "none"):
            missing_conformance.append(conf_id)

    gate_passed = (
        not missing_modules
        and not missing_conformance
        and not map_errors
        and not discovery["fixture_errors"]
    )

    return {
        "schema_version": "1.0",
        "gate": "GATE-13",
        "spec_version": spec["version"],
        "abi_profile_symbol_count": len(abi["symbols"]),
        "abi_symbols": abi["symbols"],
        "error_codes": spec["codes"],
        "modules": spec["modules"],
        "conformance_ids": spec["conformance_ids"],
        "fixtures_found": discovery["fixtures_found"],
        "expected_files": discovery["expected_files"],
        "per_module": discovery["per_module"],
        "missing_modules": missing_modules,
        "missing_conformance_ids": missing_conformance,
        "fixture_errors": discovery["fixture_errors"],
        "feature_map": {
            "conformance_ids": len(feature_map["conformance"]),
            "modules": len(feature_map["modules"]),
            "conformance_ids_match_spec": (
                set(feature_map["conformance"]) == set(spec["conformance_ids"])
            ),
            "modules_match_spec": set(feature_map["modules"]) == set(spec["modules"]),
            "errors": map_errors,
        },
        "status": "complete" if gate_passed else "incomplete",
        "commit": git_head(root),
        "date": datetime.date.today().isoformat(),
    }


def write_results(root: Path, results: dict) -> None:
    stdlib_dir = root / "tests" / "stdlib"
    json_path = stdlib_dir / "RESULTS.json"
    json_path.write_text(
        json.dumps(results, indent=2, ensure_ascii=True) + "\n", encoding="utf-8"
    )

    lines: list[str] = []
    lines.append("# tests/stdlib -- run results")
    lines.append("")
    lines.append("## Source state")
    lines.append("")
    commit = results["commit"] or "unknown"
    lines.append("- Repository HEAD at the recorded run: `%s`." % commit)
    lines.append(
        "- Standard-library artifact: `spec/stdlib/themis-stdlib.md`, version %s"
        " (parsed at run time)." % results["spec_version"]
    )
    lines.append(
        "- ABI artifact: `spec/abi/themis-abi-arm64.md` section 3.4, %d host runtime"
        " symbols (parsed at run time)." % results["abi_profile_symbol_count"]
    )
    lines.append("- Date: %s (Asia/Ho_Chi_Minh)." % results["date"])
    lines.append("")
    lines.append("## Replay")
    lines.append("")
    lines.append("```")
    lines.append("python3 tests/stdlib/run_stdlib_suite.py")
    lines.append("python3 tests/stdlib/run_stdlib_suite.py --self-test")
    lines.append("```")
    lines.append("")
    lines.append("## Summary")
    lines.append("")
    lines.append("- Gate: %s (WP-22 to WP-25 standard-library fixtures)" % results["gate"])
    lines.append("- Status: `%s`" % results["status"])
    lines.append("- Spec version: %s" % results["spec_version"])
    lines.append("- Fixtures found: %d" % results["fixtures_found"])
    lines.append(
        "- Modules: %d, missing coverage: %d"
        % (len(results["modules"]), len(results["missing_modules"]))
    )
    lines.append("- Error codes parsed: %d" % len(results["error_codes"]))
    lines.append(
        "- Conformance IDs: %d, missing fixture rows: %d"
        % (len(results["conformance_ids"]), len(results["missing_conformance_ids"]))
    )
    lines.append("- ABI host runtime symbols: %d" % results["abi_profile_symbol_count"])
    fm = results["feature_map"]
    lines.append(
        "- FEATURE-MAP: conformance IDs %d (match spec: %s), modules %d (match spec: %s)"
        % (
            fm["conformance_ids"],
            "yes" if fm["conformance_ids_match_spec"] else "no",
            fm["modules"],
            "yes" if fm["modules_match_spec"] else "no",
        )
    )
    lines.append("")
    lines.append("### Per-module fixture counts")
    lines.append("")
    lines.append("| Module | positive | negative | capability | refusal | reloadable |")
    lines.append("|---|---:|---:|---:|---:|---:|")
    for module in results["modules"]:
        entry = results["per_module"][module]
        lines.append(
            "| `%s` | %d | %d | %d | %d | %d |"
            % (
                module,
                entry["positive"],
                entry["negative"],
                entry["capability"],
                entry["refusal"],
                entry["reloadable"],
            )
        )
    lines.append("")
    lines.append("## Missing")
    lines.append("")
    lines.append("### Modules without full fixture coverage")
    lines.append("")
    if results["missing_modules"]:
        for module in results["missing_modules"]:
            lines.append("- `%s`" % module)
    else:
        lines.append("- none")
    lines.append("")
    lines.append("### Conformance IDs without a fixture row")
    lines.append("")
    if results["missing_conformance_ids"]:
        for conf_id in results["missing_conformance_ids"]:
            lines.append("- `%s`" % conf_id)
    else:
        lines.append("- none")
    lines.append("")
    if results["feature_map"]["errors"]:
        lines.append("### FEATURE-MAP errors")
        lines.append("")
        for error in results["feature_map"]["errors"]:
            lines.append("- %s" % error)
        lines.append("")
    md_path = stdlib_dir / "RESULTS.md"
    md_path.write_text("\n".join(lines), encoding="utf-8")


def print_summary(results: dict) -> None:
    fm = results["feature_map"]
    print("stdlib suite: gate=%s" % results["gate"])
    print("spec: spec/stdlib/themis-stdlib.md version %s" % results["spec_version"])
    print(
        "parsed: modules=%d codes=%d conformance_ids=%d abi_symbols=%d"
        % (
            len(results["modules"]),
            len(results["error_codes"]),
            len(results["conformance_ids"]),
            len(results["abi_symbols"]),
        )
    )
    print(
        "FEATURE-MAP: conformance_ids=%d modules=%d (conformance set match: %s, module set match: %s)"
        % (
            fm["conformance_ids"],
            fm["modules"],
            "yes" if fm["conformance_ids_match_spec"] else "no",
            "yes" if fm["modules_match_spec"] else "no",
        )
    )
    print("fixtures found: %d" % results["fixtures_found"])
    print(
        "modules missing coverage: %d/%d"
        % (len(results["missing_modules"]), len(results["modules"]))
    )
    print(
        "conformance IDs missing fixture rows: %d/%d"
        % (len(results["missing_conformance_ids"]), len(results["conformance_ids"]))
    )
    for error in results["feature_map"]["errors"]:
        print("FEATURE-MAP ERROR: %s" % error)
    for error in results["fixture_errors"]:
        print("FIXTURE ERROR: %s" % error)
    print("status: %s" % results["status"])


def run_self_test(root: Path) -> int:
    spec = parse_spec(root)
    abi = parse_abi(root)
    feature_map = parse_feature_map(root / "tests" / "stdlib" / "FEATURE-MAP.md")

    checks: list[tuple[str, bool, str]] = []

    def record(name: str, ok: bool, detail: str = "") -> None:
        checks.append((name, ok, detail))

    modules = spec["modules"]
    codes = spec["codes"]
    conf_ids = spec["conformance_ids"]
    symbols = abi["symbols"]

    record(
        "spec version matches X.Y.Z",
        bool(re.match(r"^[0-9]+\.[0-9]+\.[0-9]+$", spec["version"])),
        "version=%s" % spec["version"],
    )
    record(
        "module IDs are distinct and match std.<area>.<name>",
        len(modules) > 0
        and len(modules) == len(set(modules))
        and all(MODULE_ID_RE.match(module) for module in modules),
        "modules=%d" % len(modules),
    )
    record(
        "error codes are distinct and match STD-E-<AREA>-NN",
        len(codes) > 0
        and len(codes) == len(set(codes))
        and all(re.match(r"^STD-E-[A-Z]{2,3}-[0-9]{2}$", code) for code in codes),
        "codes=%d" % len(codes),
    )
    record(
        "conformance IDs are distinct and match STD-<AREA>-NN",
        len(conf_ids) > 0
        and len(conf_ids) == len(set(conf_ids))
        and all(
            re.match(r"^STD-(?!E-)[A-Z]{2,3}-[0-9]{2}$", conf_id)
            for conf_id in conf_ids
        ),
        "conformance_ids=%d" % len(conf_ids),
    )
    unmapped = [
        conf_id
        for conf_id in conf_ids
        if expected_kinds(spec["conformance_expect"].get(conf_id, "")) is None
    ]
    record(
        "every conformance expectation maps to a fixture kind",
        not unmapped,
        "unmapped=%d" % len(unmapped),
    )
    record(
        "ABI host runtime symbols are distinct and match _themis_rt_*",
        len(symbols) > 0
        and len(symbols) == len(set(symbols))
        and all(re.match(r"^_themis_rt_[a-z_]+$", symbol) for symbol in symbols),
        "abi_symbols=%d" % len(symbols),
    )
    record(
        "error codes and conformance IDs do not overlap",
        not (set(codes) & set(conf_ids)),
        "",
    )

    # Anchored table-row parsing excludes prose tokens and error-code rows.
    sample_conf = CONFORMANCE_ROW_RE.match(
        "| `STD-AGT-04` | capability refusal: a tool call is refused |"
    )
    sample_prose = CONFORMANCE_ROW_RE.match(
        "- runs `STD-COR-01` twice in prose"
    )
    sample_error = CONFORMANCE_ROW_RE.match(
        "| `STD-E-COR-01` | collection index out of bounds |"
    )
    record(
        "conformance row regex accepts table rows only",
        bool(sample_conf)
        and sample_conf.group(1) == "STD-AGT-04"
        and sample_prose is None
        and sample_error is None,
        "",
    )

    fm_conf = feature_map["conformance"]
    fm_mods = feature_map["modules"]
    record(
        "FEATURE-MAP conformance ID set equals spec set",
        set(fm_conf) == set(conf_ids),
        "FEATURE-MAP=%d spec=%d" % (len(fm_conf), len(conf_ids)),
    )
    record(
        "FEATURE-MAP module ID set equals spec set",
        set(fm_mods) == set(modules),
        "FEATURE-MAP=%d spec=%d" % (len(fm_mods), len(modules)),
    )
    record(
        "FEATURE-MAP conformance ID order equals spec order",
        feature_map["conformance_order"] == conf_ids,
        "",
    )
    record(
        "FEATURE-MAP module ID order equals spec order",
        feature_map["module_order"] == modules,
        "",
    )
    record(
        "FEATURE-MAP conformance rows name known modules and kinds",
        all(
            bool(row["modules"])
            and set(row["modules"]) <= set(modules)
            and bool(row["kinds"])
            and set(row["kinds"]) <= set(KINDS)
            for row in fm_conf.values()
        ),
        "",
    )
    record(
        "FEATURE-MAP conformance kinds equal spec expectation kinds",
        all(
            sorted(fm_conf[conf_id]["kinds"])
            == sorted(expected_kinds(spec["conformance_expect"][conf_id]) or [])
            for conf_id in conf_ids
            if conf_id in fm_conf
            and expected_kinds(spec["conformance_expect"].get(conf_id, "")) is not None
        ),
        "",
    )
    record(
        "FEATURE-MAP module rows name known kinds",
        all(
            bool(row["kinds"]) and set(row["kinds"]) <= set(KINDS)
            for row in fm_mods.values()
        ),
        "",
    )
    record(
        "FEATURE-MAP rows carry a Status",
        all(bool(row["status"]) for row in fm_conf.values())
        and all(bool(row["status"]) for row in fm_mods.values()),
        "",
    )
    record(
        "FEATURE-MAP matches spec without errors",
        not feature_map_errors(spec, feature_map),
        "",
    )

    print("stdlib suite self-test")
    print(
        "modules=%d codes=%d conformance_ids=%d abi_symbols=%d"
        % (len(modules), len(codes), len(conf_ids), len(symbols))
    )
    print(
        "FEATURE-MAP: conformance_ids=%d modules=%d"
        % (len(fm_conf), len(fm_mods))
    )
    print(
        "baseline (informational, not enforced): modules=%d codes=%d"
        " conformance_ids=%d abi_symbols=%d"
        % (
            BASELINE_COUNTS["modules"],
            BASELINE_COUNTS["codes"],
            BASELINE_COUNTS["conformance_ids"],
            BASELINE_COUNTS["abi_symbols"],
        )
    )
    passed = 0
    for name, ok, detail in checks:
        suffix = (" (%s)" % detail) if detail else ""
        print("%s %s%s" % ("PASS" if ok else "FAIL", name, suffix))
        if ok:
            passed += 1
    print("SUMMARY: %d/%d self-tests passed, %d failed" % (passed, len(checks), len(checks) - passed))
    return 0 if passed == len(checks) else 1


def main() -> int:
    parser = argparse.ArgumentParser(
        description="tests/stdlib fixture coverage runner (GATE-13)"
    )
    parser.add_argument(
        "--self-test",
        action="store_true",
        help="check spec parsing invariants and FEATURE-MAP consistency, exit 0/1",
    )
    parser.add_argument(
        "--json",
        action="store_true",
        help="print the RESULTS.json document to stdout instead of writing report files",
    )
    args = parser.parse_args()

    root = repo_root()
    if args.self_test:
        return run_self_test(root)

    results = build_results(root)
    if args.json:
        print(json.dumps(results, indent=2, ensure_ascii=True))
    else:
        write_results(root, results)
        print_summary(results)
        print("wrote tests/stdlib/RESULTS.json and tests/stdlib/RESULTS.md")
    if results["status"] == "complete":
        print("PASS: GATE-13 fixture coverage complete")
        return 0
    print("FAIL: GATE-13 fixture coverage incomplete (exit 1)")
    return 1


if __name__ == "__main__":
    sys.exit(main())
