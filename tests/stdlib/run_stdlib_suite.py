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
  ``_themis_rt_*`` token, bounded by the next section heading;
- diagnostic codes: the ``code`` field of every entry of
  spec/diagnostics/registry.json.

Fixture discovery layout (see README.md):
tests/stdlib/modules/<module_id>/<kind>/<case>/ with <kind> in
positive, negative, capability, refusal, reloadable.

Each case directory carries an expected.json descriptor validated against the
closed field sets of tests/stdlib/expected.schema.json (pure standard-library
Python, no third-party schema library). A valid descriptor is executed through
tests/stdlib/harness (binary stdlib-qa-harness) with the mode of its kind and
case. A case directory without expected.json, a descriptor that fails
validation, a missing harness binary or a build failure is never reported as a
pass: the fixture row records outcome error or fail and the gate stays
incomplete.

Status: the gate passes (exit 0) only when every module has at least one
passing positive fixture, at least one passing negative fixture and the five
passing reloadable cases load_01 to load_05, every conformance ID has a
fixture row in FEATURE-MAP.md (Status is not ``not yet implemented`` and
Fixtures is not ``none``), the harness built, and no fixture row is failed,
errored or not implemented. Otherwise the runner exits 1 and records status
``incomplete``.
"""

from __future__ import annotations

import argparse
import datetime
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

KINDS = ("positive", "negative", "capability", "refusal", "reloadable")
RELOADABLE_CASES = ("load_01", "load_02", "load_03", "load_04", "load_05")
PHASES = ("build", "run", "verify", "check")
HANDLE_KINDS = ("Frame", "Callback", "FunctionRef", "ExternalHandle", "Thread", "Task")
CHECK_TOOLS = ("themis-check", "tir-verify", "themis-build")
TRAP_EXIT = {"SIGTRAP": 133, "SIGABRT": 134}
SIGNAL_EXIT = {"SIGTERM": 143}
# TIR document versions accepted in the LOAD-05 fixture documents: the TIR
# 0.0.9 compatibility window of THEMIS-TIR-001 (0.0.7, 0.0.8, 0.0.9).
TIR_DOCUMENT_VERSIONS = ("0.0.7", "0.0.8", "0.0.9")

BASELINE_COUNTS = {
    "modules": 27,
    "codes": 80,
    "conformance_ids": 53,
    "abi_symbols": 16,
}

TOP_LEVEL_REQUIRED = (
    "schema_version",
    "fixture_id",
    "module_id",
    "kind",
    "conformance_id",
    "phase",
    "expected",
)
TOP_LEVEL_ALLOWED = set(TOP_LEVEL_REQUIRED) | {"description", "source", "case"}

ENTRY_REQUIRED = (
    "export_name",
    "exercises",
    "arguments",
    "expected_result",
    "expected_exit_status",
)
ENTRY_ALLOWED = set(ENTRY_REQUIRED) | {"native_symbol"}

RESULT_EXPECTED_REQUIRED = ("entries", "error_code")
RESULT_EXPECTED_ALLOWED = set(RESULT_EXPECTED_REQUIRED) | {
    "trap",
    "allowed_stderr",
    "expected_stderr",
    "entry_allocator",
    "expected_signal",
}

CHECK_EXPECTED_REQUIRED = ("tool", "diagnostic_code", "exit_status_nonzero")
CHECK_EXPECTED_ALLOWED = set(CHECK_EXPECTED_REQUIRED) | {"forbidden_codes"}

EXPORT_META_FIELDS = ("export_name", "native_symbol", "visibility")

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

HARNESS_BIN_REL = "tests/stdlib/harness/target/debug/stdlib-qa-harness"
HARNESS_MANIFEST_REL = "tests/stdlib/harness/Cargo.toml"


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


def error_code_numbers(codes: list[str]) -> dict[str, int]:
    """Map each STD-E-<AREA>-NN code to area_index * 100 + NN.

    area_index is the 1-based position of the area in the order areas first
    appear in the parsed error-code list, the same rule the harness spec index
    validator enforces.
    """
    areas: list[str] = []
    numbers: dict[str, int] = {}
    for code in codes:
        rest = code[len("STD-E-"):]
        area, ordinal = rest.split("-", 1)
        if area not in areas:
            areas.append(area)
        numbers[code] = (areas.index(area) + 1) * 100 + int(ordinal)
    return numbers


def parse_diag_registry(root: Path) -> set[str]:
    path = root / "spec" / "diagnostics" / "registry.json"
    text = read_text(path)
    try:
        document = json.loads(text)
    except ValueError as exc:
        raise SystemExit("FAIL: diagnostics registry is not valid JSON: %s" % exc)
    entries = document.get("codes") if isinstance(document, dict) else None
    if not isinstance(entries, list):
        raise SystemExit("FAIL: diagnostics registry has no codes list")
    codes: set[str] = set()
    for entry in entries:
        if isinstance(entry, dict) and isinstance(entry.get("code"), str):
            codes.add(entry["code"])
    if not codes:
        raise SystemExit("FAIL: diagnostics registry parsed no diagnostic codes")
    return codes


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


# ---------------------------------------------------------------------------
# Descriptor validation (closed field sets of expected.schema.json)
# ---------------------------------------------------------------------------


def _is_int(value) -> bool:
    return isinstance(value, int) and not isinstance(value, bool)


def _is_nonempty_str(value) -> bool:
    return isinstance(value, str) and len(value) > 0


def _object_errors(value, path: str, allowed, required) -> list[str]:
    if not isinstance(value, dict):
        return ["%s must be an object" % path]
    errors: list[str] = []
    unknown = sorted(set(value) - set(allowed))
    if unknown:
        errors.append("%s has unknown field(s): %s" % (path, ", ".join(unknown)))
    missing = sorted(set(required) - set(value))
    if missing:
        errors.append("%s missing required field(s): %s" % (path, ", ".join(missing)))
    return errors


def _source_errors(source) -> list[str]:
    path = "source"
    if not isinstance(source, dict):
        return ["%s must be an object" % path]
    keys = set(source)
    if keys == {"module_source", "driver"}:
        errors = []
        for field in ("module_source", "driver"):
            if not _is_nonempty_str(source[field]):
                errors.append("%s.%s must be a non-empty string" % (path, field))
        return errors
    if keys == {"standalone_source"}:
        if not _is_nonempty_str(source["standalone_source"]):
            return ["%s.standalone_source must be a non-empty string" % path]
        return []
    return [
        "%s must be either {module_source, driver} or {standalone_source}" % path
    ]


def _entry_errors(
    kind, entry, path, spec, trap_exit, error_code, signal_exit=None
) -> list[str]:
    errors = _object_errors(entry, path, ENTRY_ALLOWED, ENTRY_REQUIRED)
    if not isinstance(entry, dict):
        return errors
    if "export_name" in entry:
        export_name = entry["export_name"]
        if not _is_nonempty_str(export_name):
            errors.append("%s.export_name must be a non-empty string" % path)
        elif export_name == "themis_main":
            errors.append("%s.export_name must not be themis_main" % path)
    if "native_symbol" in entry and not _is_nonempty_str(entry["native_symbol"]):
        errors.append("%s.native_symbol must be a non-empty string" % path)
    if "exercises" in entry:
        exercises = entry["exercises"]
        if not isinstance(exercises, list) or not all(
            _is_nonempty_str(item) for item in exercises
        ):
            errors.append("%s.exercises must be an array of non-empty strings" % path)
        elif trap_exit is None and signal_exit is None and not exercises:
            errors.append("%s.exercises must be non-empty without trap" % path)
    if "arguments" in entry and entry["arguments"] != []:
        errors.append("%s.arguments must be []" % path)
    if "expected_result" in entry:
        result = entry["expected_result"]
        if not _is_int(result):
            errors.append("%s.expected_result must be an integer" % path)
        elif kind == "positive":
            if result != 0:
                errors.append("%s.expected_result must be 0 for positive" % path)
        elif (
            _is_nonempty_str(error_code) and error_code in spec["code_numbers"]
        ):
            number = spec["code_numbers"][error_code]
            if result != number:
                errors.append(
                    "%s.expected_result %d does not equal code number %d of %s"
                    % (path, result, number, error_code)
                )
    if "expected_exit_status" in entry:
        exit_status = entry["expected_exit_status"]
        if not _is_int(exit_status):
            errors.append("%s.expected_exit_status must be an integer" % path)
        elif trap_exit is not None:
            if exit_status != trap_exit:
                errors.append(
                    "%s.expected_exit_status must be %d for trap signal"
                    % (path, trap_exit)
                )
        elif signal_exit is not None:
            if exit_status != signal_exit:
                errors.append(
                    "%s.expected_exit_status must be %d for expected_signal"
                    % (path, signal_exit)
                )
        elif exit_status != 0:
            errors.append("%s.expected_exit_status must be 0 without trap" % path)
    return errors


def _result_expected_errors(kind, expected, phase, spec) -> list[str]:
    errors: list[str] = []
    if phase != "build":
        errors.append("%s descriptor requires phase \"build\"" % kind)
    errors += _object_errors(
        expected, "expected", RESULT_EXPECTED_ALLOWED, RESULT_EXPECTED_REQUIRED
    )
    trap = expected.get("trap")
    trap_exit = None
    if trap is not None:
        errors += _object_errors(trap, "expected.trap", ("signal", "record"), ("signal", "record"))
        if isinstance(trap, dict):
            signal = trap.get("signal")
            if signal in TRAP_EXIT:
                trap_exit = TRAP_EXIT[signal]
            else:
                errors.append("expected.trap.signal must be SIGTRAP or SIGABRT")
            if not _is_nonempty_str(trap.get("record")):
                errors.append("expected.trap.record must be a non-empty string")
    expected_signal = expected.get("expected_signal")
    signal_exit = None
    if expected_signal is not None:
        if trap is not None:
            errors.append("expected.trap and expected.expected_signal are mutually exclusive")
        if expected_signal in SIGNAL_EXIT:
            signal_exit = SIGNAL_EXIT[expected_signal]
        else:
            errors.append("expected.expected_signal must be SIGTERM")
    error_code = expected.get("error_code")
    if kind == "positive":
        if error_code is not None:
            errors.append("positive descriptor requires error_code null")
    else:
        if not _is_nonempty_str(error_code):
            errors.append("negative descriptor requires a non-empty string error_code")
        elif error_code not in spec["code_numbers"]:
            errors.append("error_code `%s` is not in the parsed spec" % error_code)
    entries = expected.get("entries")
    if not isinstance(entries, list):
        errors.append("expected.entries must be an array")
        entries = []
    elif not entries:
        errors.append("expected.entries must be non-empty")
    for index, entry in enumerate(entries):
        errors += _entry_errors(
            kind,
            entry,
            "expected.entries[%d]" % index,
            spec,
            trap_exit,
            error_code,
            signal_exit,
        )
    if "entry_allocator" in expected and not isinstance(
        expected["entry_allocator"], bool
    ):
        errors.append("expected.entry_allocator must be a boolean")
    for field in ("allowed_stderr", "expected_stderr"):
        if field in expected:
            value = expected[field]
            if not isinstance(value, list) or not all(
                isinstance(item, str) for item in value
            ):
                errors.append("expected.%s must be an array of strings" % field)
    return errors


def _check_expected_errors(expected, phase, diag_codes) -> list[str]:
    errors: list[str] = []
    if phase not in ("check", "verify"):
        errors.append("capability/refusal descriptor requires phase check or verify")
    errors += _object_errors(
        expected, "expected", CHECK_EXPECTED_ALLOWED, CHECK_EXPECTED_REQUIRED
    )
    if "tool" in expected and expected["tool"] not in CHECK_TOOLS:
        errors.append(
            "expected.tool must be one of %s" % ", ".join(CHECK_TOOLS)
        )
    if "diagnostic_code" in expected:
        code = expected["diagnostic_code"]
        if not _is_nonempty_str(code):
            errors.append("expected.diagnostic_code must be a non-empty string")
        elif code not in diag_codes:
            errors.append(
                "diagnostic_code `%s` is not in the diagnostics registry" % code
            )
    if "exit_status_nonzero" in expected and expected["exit_status_nonzero"] is not True:
        errors.append("expected.exit_status_nonzero must be true")
    if "forbidden_codes" in expected:
        value = expected["forbidden_codes"]
        if not isinstance(value, list) or not all(
            _is_nonempty_str(item) for item in value
        ):
            errors.append("expected.forbidden_codes must be an array of non-empty strings")
        else:
            unknown = sorted(code for code in value if code not in diag_codes)
            if unknown:
                errors.append(
                    "expected.forbidden_codes has codes outside the diagnostics registry: %s"
                    % ", ".join(unknown)
                )
    return errors


def _is_result_scalar(value) -> bool:
    return (
        isinstance(value, bool)
        or _is_int(value)
        or isinstance(value, str)
        or value is None
    )


def _real_binding_errors(expected) -> list[str]:
    errors: list[str] = []
    binding = expected.get("real_binding")
    if binding is None:
        return errors
    errors += _object_errors(
        binding, "expected.real_binding", ("gen1", "gen2"), ("gen1", "gen2")
    )
    if not isinstance(binding, dict):
        return errors
    for side in ("gen1", "gen2"):
        if side not in binding:
            continue
        entry = binding[side]
        path = "expected.real_binding.%s" % side
        errors += _object_errors(entry, path, ("function", "arguments"), ("function", "arguments"))
        if not isinstance(entry, dict):
            continue
        if "function" in entry and not _is_nonempty_str(entry["function"]):
            errors.append("%s.function must be a non-empty string" % path)
        if "arguments" in entry:
            arguments = entry["arguments"]
            if not isinstance(arguments, list):
                errors.append("%s.arguments must be an array" % path)
            else:
                for index, item in enumerate(arguments):
                    if not (
                        isinstance(item, bool)
                        or _is_int(item)
                        or isinstance(item, str)
                        or item is None
                    ):
                        errors.append(
                            "%s.arguments[%d] must be an integer, boolean, string or null"
                            % (path, index)
                        )
    if (
        isinstance(binding.get("gen1"), dict)
        and isinstance(binding.get("gen2"), dict)
        and binding["gen1"].get("function") == binding["gen2"].get("function")
        and _is_nonempty_str(binding["gen1"].get("function"))
    ):
        errors.append(
            "expected.real_binding must select different functions for gen1 and gen2"
        )
    return errors


def _reloadable_expected_errors(
    expected, phase, case, module_id, diag_codes
) -> list[str]:
    errors: list[str] = []
    if phase not in ("run", "verify"):
        errors.append("reloadable descriptor requires phase run or verify")
    if case not in RELOADABLE_CASES:
        return errors
    if case == "load_01":
        errors += _object_errors(expected, "expected", ("module_meta",), ("module_meta",))
        if "module_meta" in expected:
            meta = expected["module_meta"]
            fields = ("module_id", "generation_id", "exports")
            errors += _object_errors(meta, "expected.module_meta", fields, fields)
            if isinstance(meta, dict):
                if "module_id" in meta:
                    value = meta["module_id"]
                    if not _is_nonempty_str(value):
                        errors.append("expected.module_meta.module_id must be a non-empty string")
                    elif value != module_id:
                        errors.append(
                            "expected.module_meta.module_id must equal descriptor module_id"
                        )
                if "generation_id" in meta and not _is_nonempty_str(meta["generation_id"]):
                    errors.append(
                        "expected.module_meta.generation_id must be a non-empty string"
                    )
                if "exports" in meta:
                    exports = meta["exports"]
                    if not isinstance(exports, list) or not exports:
                        errors.append("expected.module_meta.exports must be a non-empty array")
                    else:
                        for index, export in enumerate(exports):
                            path = "expected.module_meta.exports[%d]" % index
                            errors += _object_errors(
                                export, path, EXPORT_META_FIELDS, EXPORT_META_FIELDS
                            )
                            if not isinstance(export, dict):
                                continue
                            if "export_name" in export and not _is_nonempty_str(
                                export["export_name"]
                            ):
                                errors.append(
                                    "%s.export_name must be a non-empty string" % path
                                )
                            visibility = export.get("visibility")
                            if "visibility" in export and visibility not in (
                                "global",
                                "none",
                            ):
                                errors.append("%s.visibility must be global or none" % path)
                            if "native_symbol" in export:
                                native_symbol = export["native_symbol"]
                                if not isinstance(native_symbol, str):
                                    errors.append("%s.native_symbol must be a string" % path)
                                elif visibility == "none":
                                    if native_symbol != "":
                                        errors.append(
                                            "%s.native_symbol must be empty for visibility none"
                                            % path
                                        )
                                elif not _is_nonempty_str(native_symbol):
                                    errors.append(
                                        "%s.native_symbol must be a non-empty string"
                                        % path
                                    )
    elif case == "load_02":
        fields = ("generations", "export_name", "live_frame_result", "dispatch_result")
        errors += _object_errors(
            expected, "expected", fields + ("real_binding",), fields
        )
        errors += _real_binding_errors(expected)
        if "generations" in expected:
            generations = expected["generations"]
            errors += _object_errors(
                generations, "expected.generations", ("g1", "g2"), ("g1", "g2")
            )
            if isinstance(generations, dict):
                for field in ("g1", "g2"):
                    if field in generations and not _is_int(generations[field]):
                        errors.append("expected.generations.%s must be an integer" % field)
        if "export_name" in expected and not _is_nonempty_str(expected["export_name"]):
            errors.append("expected.export_name must be a non-empty string")
        for field in ("live_frame_result", "dispatch_result"):
            if field in expected and not _is_result_scalar(expected[field]):
                errors.append(
                    "expected.%s must be an integer, boolean, string or null" % field
                )
    elif case == "load_03":
        fields = ("error_code", "state", "reachable_handle_kinds")
        errors += _object_errors(
            expected, "expected", fields + ("real_binding",), fields
        )
        errors += _real_binding_errors(expected)
        if "error_code" in expected and expected["error_code"] != "RT-03":
            errors.append("expected.error_code must be RT-03")
        if "state" in expected:
            state_fields = (
                "current_generation",
                "old_generation",
                "live_frame_result",
                "call_result",
            )
            state = expected["state"]
            errors += _object_errors(state, "expected.state", state_fields, state_fields)
            if isinstance(state, dict):
                for field in ("current_generation", "old_generation"):
                    if field in state and not _is_int(state[field]):
                        errors.append("expected.state.%s must be an integer" % field)
                for field in ("live_frame_result", "call_result"):
                    if field in state and not _is_result_scalar(state[field]):
                        errors.append(
                            "expected.state.%s must be an integer, boolean, string or null"
                            % field
                        )
        if "reachable_handle_kinds" in expected:
            kinds = expected["reachable_handle_kinds"]
            if not isinstance(kinds, list) or not kinds:
                errors.append("expected.reachable_handle_kinds must be a non-empty array")
            else:
                for item in kinds:
                    if item not in HANDLE_KINDS:
                        errors.append(
                            "expected.reachable_handle_kinds has unknown kind %r" % (item,)
                        )
    elif case == "load_04":
        fields = (
            "error_code_while_reachable",
            "handle_kinds",
            "unload_after_release",
            "old_generation_after_unload",
        )
        errors += _object_errors(
            expected, "expected", fields + ("real_binding",), fields
        )
        errors += _real_binding_errors(expected)
        if (
            "error_code_while_reachable" in expected
            and expected["error_code_while_reachable"] != "RT-04"
        ):
            errors.append("expected.error_code_while_reachable must be RT-04")
        if "handle_kinds" in expected:
            kinds = expected["handle_kinds"]
            if not isinstance(kinds, list) or not all(
                item in HANDLE_KINDS for item in kinds
            ):
                errors.append("expected.handle_kinds must list handle kinds only")
            elif len(kinds) != len(HANDLE_KINDS) or set(kinds) != set(HANDLE_KINDS):
                errors.append(
                    "expected.handle_kinds must cover all six handle kinds exactly"
                )
        if "unload_after_release" in expected and expected["unload_after_release"] is not True:
            errors.append("expected.unload_after_release must be true")
        if "old_generation_after_unload" in expected and (
            expected["old_generation_after_unload"] is not None
        ):
            errors.append("expected.old_generation_after_unload must be null")
    elif case == "load_05":
        fields = ("tool", "documents", "change_class", "diagnostic_code", "control")
        errors += _object_errors(expected, "expected", fields, fields)
        if "tool" in expected and expected["tool"] != "tir-verify":
            errors.append("expected.tool must be tir-verify")
        if "change_class" in expected and expected["change_class"] not in (
            "layout",
            "export",
            "signature",
        ):
            errors.append("expected.change_class must be layout, export or signature")
        if "diagnostic_code" in expected:
            code = expected["diagnostic_code"]
            if not _is_nonempty_str(code):
                errors.append("expected.diagnostic_code must be a non-empty string")
            elif code not in diag_codes:
                errors.append(
                    "diagnostic_code `%s` is not in the diagnostics registry" % code
                )
        for label, owner, required in (
            ("documents", expected, True),
            ("control", expected, True),
        ):
            if label == "documents":
                if "documents" in owner:
                    _document_pair_errors(owner["documents"], "expected.documents", errors)
            else:
                if "control" in owner:
                    control = owner["control"]
                    # The schema lists control as optional; the harness
                    # descriptor validator requires it (ruling on the
                    # body-only control pair) and the runner matches it.
                    errors += _object_errors(
                        control, "expected.control", ("documents", "verdict"), ("documents", "verdict")
                    )
                    if isinstance(control, dict):
                        if "documents" in control:
                            _document_pair_errors(
                                control["documents"], "expected.control.documents", errors
                            )
                        if "verdict" in control and control["verdict"] != "allowed":
                            errors.append("expected.control.verdict must be allowed")
                    del required
    return errors


def _document_pair_errors(value, path: str, errors: list[str]) -> None:
    if not isinstance(value, list) or len(value) != 2:
        errors.append("%s must be an array of 2 non-empty strings" % path)
        return
    for index, item in enumerate(value):
        if not _is_nonempty_str(item):
            errors.append("%s[%d] must be a non-empty string" % (path, index))


def validate_descriptor(
    document,
    *,
    spec: dict,
    diag_codes: set[str],
    module_dir: str,
    kind_dir: str,
    case_dir: str,
) -> list[str]:
    if not isinstance(document, dict):
        return ["descriptor must be a JSON object"]
    errors = _object_errors(document, "descriptor", TOP_LEVEL_ALLOWED, TOP_LEVEL_REQUIRED)
    if document.get("schema_version") != "1.0":
        errors.append("schema_version must be \"1.0\"")
    for field in ("fixture_id", "module_id", "conformance_id"):
        if field in document and not _is_nonempty_str(document[field]):
            errors.append("%s must be a non-empty string" % field)
    if "description" in document and not _is_nonempty_str(document["description"]):
        errors.append("description must be a non-empty string")
    kind = document.get("kind")
    if kind not in KINDS:
        errors.append("kind must be one of %s" % ", ".join(KINDS))
    elif kind != kind_dir:
        errors.append("kind `%s` does not match fixture directory `%s`" % (kind, kind_dir))
    module_id = document.get("module_id")
    if isinstance(module_id, str):
        if module_id != module_dir:
            errors.append(
                "module_id `%s` does not match fixture directory `%s`"
                % (module_id, module_dir)
            )
        if module_id not in spec["modules"]:
            errors.append("module_id `%s` is not in the parsed spec" % module_id)
    conformance_id = document.get("conformance_id")
    if isinstance(conformance_id, str) and conformance_id not in spec["conformance_ids"]:
        errors.append(
            "conformance_id `%s` is not in the parsed spec" % conformance_id
        )
    phase = document.get("phase")
    if phase not in PHASES:
        errors.append("phase must be one of %s" % ", ".join(PHASES))
    fixture_id = document.get("fixture_id")
    if isinstance(fixture_id, str):
        expected_fixture = "%s/%s/%s" % (module_dir, kind_dir, case_dir)
        if fixture_id != expected_fixture:
            errors.append(
                "fixture_id `%s` does not equal `%s`" % (fixture_id, expected_fixture)
            )
    case = document.get("case")
    if kind == "reloadable":
        if case not in RELOADABLE_CASES:
            errors.append("reloadable descriptor requires case in %s" % ", ".join(RELOADABLE_CASES))
        elif case != case_dir:
            errors.append("case `%s` does not match case directory `%s`" % (case, case_dir))
    elif "case" in document:
        errors.append("case is only allowed for kind reloadable")
    if "source" in document:
        errors += _source_errors(document["source"])
    elif kind in KINDS and kind != "reloadable":
        errors.append("source is required for kind %s" % kind)
    expected = document.get("expected")
    if not isinstance(expected, dict):
        errors.append("expected must be an object")
        return errors
    if kind in ("positive", "negative"):
        errors += _result_expected_errors(kind, expected, phase, spec)
    elif kind in ("capability", "refusal"):
        errors += _check_expected_errors(expected, phase, diag_codes)
    elif kind == "reloadable":
        errors += _reloadable_expected_errors(expected, phase, case, module_id, diag_codes)
    return errors


def build_spec_index(spec: dict, abi: dict) -> dict:
    return {
        "schema_version": "1.0",
        "spec_version": spec["version"],
        "modules": spec["modules"],
        "error_codes": spec["codes"],
        "error_code_number": spec["code_numbers"],
        "conformance_ids": spec["conformance_ids"],
        "abi_symbols": abi["symbols"],
    }


# ---------------------------------------------------------------------------
# Discovery and harness execution
# ---------------------------------------------------------------------------


def load_05_fixture_errors(case_dir: Path, root: Path) -> list[str]:
    errors: list[str] = []
    expected_path = case_dir / "expected.json"
    try:
        expected = json.loads(expected_path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        return [
            "%s: cannot read expected.json: %s"
            % (expected_path.relative_to(root), exc)
        ]
    body = expected.get("expected", {})
    documents = list(body.get("documents", []))
    documents += list(body.get("control", {}).get("documents", []))
    for name in documents:
        path = case_dir / name
        rel = path.relative_to(root)
        try:
            doc = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError) as exc:
            errors.append("%s: cannot read document: %s" % (rel, exc))
            continue
        fields = (
            ("tir_schema_version", doc.get("tir_schema_version")),
            ("canonical_form_version", doc.get("canonical_form_version")),
            (
                "module.export_table.schema_version",
                doc.get("module", {}).get("export_table", {}).get("schema_version"),
            ),
        )
        for field, value in fields:
            if value not in TIR_DOCUMENT_VERSIONS:
                errors.append(
                    '%s: %s is %r, expected a TIR version in %s'
                    % (rel, field, value, ", ".join(TIR_DOCUMENT_VERSIONS))
                )
    return errors


def discover_cases(root: Path, spec: dict) -> dict:
    modules_dir = root / "tests" / "stdlib" / "modules"
    cases: list[dict] = []
    fixture_errors: list[str] = []
    if modules_dir.is_dir():
        known_modules = set(spec["modules"])
        for entry in sorted(path for path in modules_dir.iterdir() if path.is_dir()):
            if entry.name not in known_modules:
                fixture_errors.append(
                    "%s: module directory is not in the parsed spec"
                    % entry.relative_to(root)
                )
        for module in spec["modules"]:
            module_dir = modules_dir / module
            if not module_dir.is_dir():
                continue
            for entry in sorted(
                path for path in module_dir.iterdir() if path.is_dir()
            ):
                if entry.name not in KINDS:
                    fixture_errors.append(
                        "%s: kind directory is not a known kind"
                        % entry.relative_to(root)
                    )
            for kind in KINDS:
                kind_dir = module_dir / kind
                if not kind_dir.is_dir():
                    continue
                for case_dir in sorted(
                    path for path in kind_dir.iterdir() if path.is_dir()
                ):
                    cases.append(
                        {
                            "module_id": module,
                            "kind": kind,
                            "case": case_dir.name,
                            "dir": case_dir,
                        }
                    )
                    if kind == "reloadable" and case_dir.name == "load_05":
                        fixture_errors.extend(
                            load_05_fixture_errors(case_dir, root)
                        )
    return {"cases": cases, "fixture_errors": fixture_errors}


def read_descriptor(case_dir: Path):
    path = case_dir / "expected.json"
    if not path.is_file():
        return None, "missing expected.json"
    try:
        document = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as exc:
        return None, "expected.json is not valid JSON: %s" % exc
    if not isinstance(document, dict):
        return None, "expected.json is not a JSON object"
    return document, None


def module_coverage_missing(modules: list[str], fixture_results: list[dict]) -> list[str]:
    missing: list[str] = []
    for module in modules:
        rows = [row for row in fixture_results if row["module_id"] == module]
        positive = any(
            row["kind"] == "positive" and row["outcome"] == "pass" for row in rows
        )
        negative = any(
            row["kind"] == "negative" and row["outcome"] == "pass" for row in rows
        )
        reloadable = {
            row["case"]
            for row in rows
            if row["kind"] == "reloadable" and row["outcome"] == "pass"
        }
        if (
            not positive
            or not negative
            or not all(case in reloadable for case in RELOADABLE_CASES)
        ):
            missing.append(module)
    return missing


def resolve_cargo(cargo_override) -> str | None:
    if cargo_override:
        return cargo_override
    env_cargo = os.environ.get("CARGO")
    if env_cargo:
        return env_cargo
    found = shutil.which("cargo")
    if found:
        return found
    candidate = Path.home() / ".cargo" / "bin" / "cargo"
    if candidate.is_file():
        return str(candidate)
    return None


def build_harness(root: Path, cargo_override) -> dict:
    manifest = root / HARNESS_MANIFEST_REL
    cargo = resolve_cargo(cargo_override)
    if cargo is None:
        return {"status": "cargo_missing", "cargo": None, "exit": None,
                "detail": "cargo binary not found"}
    env = dict(os.environ)
    cargo_dir = str(Path(cargo).parent)
    env["PATH"] = cargo_dir + os.pathsep + env.get("PATH", "")
    try:
        proc = subprocess.run(
            [cargo, "build", "--manifest-path", str(manifest)],
            cwd=str(root),
            env=env,
            capture_output=True,
            text=True,
            timeout=600,
        )
    except (OSError, subprocess.TimeoutExpired) as exc:
        return {"status": "build_failed", "cargo": cargo, "exit": None,
                "detail": "cannot run cargo: %s" % exc}
    detail = (proc.stderr or proc.stdout or "").strip()[-400:]
    # Tracked results must not carry host absolute paths: cargo's "Compiling
    # <crate> (<absolute path>)" lines name the repository root, so normalize
    # it to a relative marker before the detail is recorded in RESULTS.json.
    repo_root = str(root)
    if repo_root:
        detail = detail.replace(repo_root + os.sep, "").replace(repo_root, ".")
    if proc.returncode != 0:
        return {"status": "build_failed", "cargo": cargo,
                "exit": proc.returncode, "detail": detail}
    # Cargo's final "Finished ... in 0.0Ns" line carries wall-clock timing and
    # would make the tracked RESULTS files change on every run. Keep any
    # compiler warnings, but drop the timing line; a clean build records a
    # stable success marker.
    detail = "\n".join(
        line for line in detail.splitlines()
        if not re.match(r"^\s*Finished\b", line)
    ).strip()
    if not detail:
        detail = "cargo build succeeded"
    return {"status": "built", "cargo": cargo, "exit": 0, "detail": detail}


def prepare_harness(root: Path, options) -> tuple[Path, bool, dict]:
    default_bin = root / HARNESS_BIN_REL
    if options.harness:
        path = Path(options.harness)
        if not path.is_absolute():
            path = root / path
        present = path.is_file()
        info = {
            "binary": str(path),
            "present": present,
            "status": "override",
            "exit": None,
            "detail": "build skipped: binary supplied by --harness",
        }
        return path, present, info
    build = build_harness(root, options.cargo)
    present = default_bin.is_file()
    info = {
        "binary": HARNESS_BIN_REL,
        "present": present,
        "status": build["status"],
        "exit": build["exit"],
        "detail": build["detail"],
    }
    return default_bin, build["status"] == "built" and present, info


def report_detail(proc: subprocess.CompletedProcess) -> str:
    lines = (proc.stdout or "").strip().splitlines()
    for line in reversed(lines):
        line = line.strip()
        if not line.startswith("{"):
            continue
        try:
            document = json.loads(line)
        except ValueError:
            continue
        if isinstance(document, dict):
            checks = document.get("checks")
            if isinstance(checks, list):
                failed = [
                    "%s: %s" % (check.get("name", "?"), check.get("detail", ""))
                    for check in checks
                    if isinstance(check, dict) and not check.get("ok")
                ]
                if failed:
                    return "; ".join(failed[:4])[:400]
            if "ok" in document:
                return "harness report ok=%s" % document.get("ok")
    tail = ((proc.stderr or "") or (proc.stdout or "")).strip()
    return tail[-400:] if tail else "no harness output"


def module_source_rel(document: dict, module_id: str) -> str:
    source = document.get("source")
    if isinstance(source, dict):
        for field in ("standalone_source", "module_source"):
            value = source.get(field)
            if isinstance(value, str) and value:
                return value
    parts = module_id.split(".")
    if len(parts) == 3 and parts[0] == "std":
        return "std/%s/%s.themis" % (parts[1], parts[2])
    return "std/%s.themis" % module_id


def host_bindings_flag(root: Path) -> list[str]:
    """Host binding manifest flag shared by harness modes and module object builds."""
    manifest = root / "std" / "host-bindings.json"
    if manifest.is_file():
        return ["--host-bindings", str(manifest)]
    return []


def themis_build_object_command(
    themis_build: Path, rel_source: str, out: Path, root: Path
) -> list[str]:
    return [
        str(themis_build),
        "--lib",
        rel_source,
        "-o",
        str(out),
        "--source-root",
        str(root),
    ] + host_bindings_flag(root)


def build_module_object(
    root: Path, rel_source: str, themis_build: Path
) -> tuple[str | None, str | None]:
    out_dir = Path(tempfile.mkdtemp(prefix="themis-stdlib-object-"))
    out = out_dir / "module.o"
    try:
        proc = subprocess.run(
            themis_build_object_command(themis_build, rel_source, out, root),
            cwd=str(root),
            capture_output=True,
            text=True,
            timeout=300,
        )
    except (OSError, subprocess.TimeoutExpired) as exc:
        return None, "cannot run themis-build: %s" % exc
    if proc.returncode != 0:
        tail = ((proc.stderr or "") or (proc.stdout or "")).strip()[-300:]
        return None, "module object build failed (exit %d): %s" % (proc.returncode, tail)
    if not out.is_file():
        return None, "module object build produced no file"
    return str(out), None


def build_module_tir(
    root: Path, rel_source: str, themis_lower: Path
) -> tuple[str | None, str | None]:
    """Compile the module's real TIR document (the input of the object build)."""
    out_dir = Path(tempfile.mkdtemp(prefix="themis-stdlib-tir-"))
    out = out_dir / "module.tir.json"
    try:
        proc = subprocess.run(
            [str(themis_lower), "--json", rel_source],
            cwd=str(root),
            capture_output=True,
            text=True,
            timeout=300,
        )
    except (OSError, subprocess.TimeoutExpired) as exc:
        return None, "cannot run themis-lower: %s" % exc
    if proc.returncode != 0:
        tail = ((proc.stderr or "") or (proc.stdout or "")).strip()[-300:]
        return None, "module TIR build failed (exit %d): %s" % (proc.returncode, tail)
    try:
        out.write_text(proc.stdout, encoding="utf-8")
    except OSError as exc:
        return None, "cannot write module TIR: %s" % exc
    return str(out), None


def mode_for(kind: str, case) -> str:
    if kind in ("positive", "negative"):
        return "call"
    if kind in ("capability", "refusal"):
        return "check"
    if case == "load_01":
        return "load01"
    if case in ("load_02", "load_03", "load_04"):
        return "load"
    return "load05"


def execute_fixtures(
    root: Path,
    spec: dict,
    diag_codes: set[str],
    layout: dict,
    spec_index_path: Path,
    harness_bin: Path,
    harness_ok: bool,
    harness_info: dict,
    options,
) -> list[dict]:
    results: list[dict] = []
    default_themis_build = root / "compiler" / "target" / "release" / "themis-build"
    themis_build = (
        Path(options.themis_build) if options.themis_build else default_themis_build
    )
    default_themis_lower = root / "compiler" / "target" / "release" / "themis-lower"
    themis_lower = (
        Path(options.themis_lower) if options.themis_lower else default_themis_lower
    )
    object_cache: dict[str, tuple[str | None, str | None]] = {}
    tir_cache: dict[str, tuple[str | None, str | None]] = {}
    for case in layout["cases"]:
        fixture_id = "%s/%s/%s" % (case["module_id"], case["kind"], case["case"])
        row = {
            "fixture_id": fixture_id,
            "conformance_id": None,
            "module_id": case["module_id"],
            "kind": case["kind"],
            "case": case["case"],
            "outcome": "error",
            "detail": "",
            "mode": None,
            "exit": None,
        }
        document, error = read_descriptor(case["dir"])
        if error is not None:
            row["detail"] = error
            results.append(row)
            continue
        conformance_id = document.get("conformance_id")
        if _is_nonempty_str(conformance_id):
            row["conformance_id"] = conformance_id
        errors = validate_descriptor(
            document,
            spec=spec,
            diag_codes=diag_codes,
            module_dir=case["module_id"],
            kind_dir=case["kind"],
            case_dir=case["case"],
        )
        if errors:
            row["outcome"] = "fail"
            row["detail"] = "descriptor invalid: " + "; ".join(errors[:4])
            results.append(row)
            continue
        expected_path = case["dir"] / "expected.json"
        mode = mode_for(case["kind"], document.get("case"))
        row["mode"] = mode
        if not harness_ok:
            row["detail"] = "harness unavailable (%s)" % harness_info.get("status", "missing")
            results.append(row)
            continue
        args = [mode, "--expected", str(expected_path), "--spec-index", str(spec_index_path)]
        if mode == "call":
            args += ["--repo-root", str(root)]
            if options.themis_build:
                args += ["--themis-build", str(themis_build)]
        elif mode == "check":
            args += ["--repo-root", str(root)]
            for flag, value in (
                ("--themis-check", options.themis_check),
                ("--tir-verify", options.tir_verify),
                ("--themis-build", options.themis_build),
                ("--themis-lower", options.themis_lower),
            ):
                if value:
                    args += [flag, str(value)]
        elif mode in ("load01", "load"):
            rel_source = module_source_rel(document, case["module_id"])
            if rel_source not in object_cache:
                object_cache[rel_source] = build_module_object(
                    root, rel_source, themis_build
                )
            obj, build_error = object_cache[rel_source]
            if build_error is not None:
                row["outcome"] = "error"
                row["detail"] = build_error
                results.append(row)
                continue
            args += ["--module-object", obj]
            if mode == "load":
                if rel_source not in tir_cache:
                    tir_cache[rel_source] = build_module_tir(
                        root, rel_source, themis_lower
                    )
                tir, tir_error = tir_cache[rel_source]
                if tir_error is not None:
                    row["outcome"] = "error"
                    row["detail"] = tir_error
                    results.append(row)
                    continue
                args += ["--tir", tir]
        else:
            args += ["--repo-root", str(root)]
            if options.tir_verify:
                args += ["--tir-verify", str(options.tir_verify)]
        if mode in ("call", "check"):
            args += host_bindings_flag(root)
        try:
            proc = subprocess.run(
                [str(harness_bin)] + args,
                cwd=str(root),
                capture_output=True,
                text=True,
                timeout=300,
            )
        except (OSError, subprocess.TimeoutExpired) as exc:
            row["outcome"] = "error"
            row["detail"] = "harness invocation failed: %s" % exc
            results.append(row)
            continue
        row["exit"] = proc.returncode
        if proc.returncode == 0:
            row["outcome"] = "pass"
            row["detail"] = "ok"
        elif proc.returncode == 1:
            row["outcome"] = "fail"
            row["detail"] = report_detail(proc)
        elif proc.returncode == 3:
            row["outcome"] = "not_implemented"
            row["detail"] = "harness mode not implemented: %s" % report_detail(proc)
        else:
            row["outcome"] = "error"
            row["detail"] = "harness exit %d: %s" % (proc.returncode, report_detail(proc))
        results.append(row)
    return results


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


def build_results(root: Path, options=None) -> dict:
    if options is None:
        options = parse_options([])
    spec = parse_spec(root)
    diag_codes = parse_diag_registry(root)
    spec["code_numbers"] = error_code_numbers(spec["codes"])
    abi = parse_abi(root)
    feature_map = parse_feature_map(root / "tests" / "stdlib" / "FEATURE-MAP.md")
    map_errors = feature_map_errors(spec, feature_map)
    layout = discover_cases(root, spec)

    per_module: dict[str, dict] = {module: {
        "positive": 0,
        "negative": 0,
        "capability": 0,
        "refusal": 0,
        "reloadable": 0,
        "reloadable_cases": [],
    } for module in spec["modules"]}
    for case in layout["cases"]:
        entry = per_module[case["module_id"]]
        entry[case["kind"]] += 1
        if case["kind"] == "reloadable":
            entry["reloadable_cases"].append(case["case"])

    harness_bin, harness_built, harness_info = prepare_harness(root, options)
    temp_root = Path(tempfile.mkdtemp(prefix="themis-stdlib-run-"))
    try:
        spec_index_path = temp_root / "spec-index.json"
        spec_index_path.write_text(
            json.dumps(build_spec_index(spec, abi), indent=2, ensure_ascii=True) + "\n",
            encoding="utf-8",
        )
        fixture_results = execute_fixtures(
            root,
            spec,
            diag_codes,
            layout,
            spec_index_path,
            harness_bin,
            harness_built,
            harness_info,
            options,
        )
    finally:
        shutil.rmtree(temp_root, ignore_errors=True)

    fixtures_total = len(fixture_results)
    fixtures_passed = sum(1 for row in fixture_results if row["outcome"] == "pass")
    fixtures_failed = sum(
        1 for row in fixture_results if row["outcome"] in ("fail", "error")
    )
    fixtures_not_implemented = sum(
        1 for row in fixture_results if row["outcome"] == "not_implemented"
    )
    fixtures_run = sum(1 for row in fixture_results if row["mode"] is not None)

    missing_modules = module_coverage_missing(spec["modules"], fixture_results)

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
        and not layout["fixture_errors"]
        and harness_built
        and fixtures_total > 0
        and fixtures_failed == 0
        and fixtures_not_implemented == 0
        and fixtures_passed == fixtures_total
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
        "diagnostic_codes_count": len(diag_codes),
        "fixtures_found": fixtures_total,
        "fixtures_total": fixtures_total,
        "fixtures_run": fixtures_run,
        "fixtures_passed": fixtures_passed,
        "fixtures_failed": fixtures_failed,
        "fixtures_not_implemented": fixtures_not_implemented,
        "expected_files": fixtures_total - sum(
            1 for row in fixture_results if row["detail"] == "missing expected.json"
        ),
        "harness_built": harness_built,
        "harness": harness_info,
        "fixture_results": fixture_results,
        "per_module": per_module,
        "missing_modules": missing_modules,
        "missing_conformance_ids": missing_conformance,
        "fixture_errors": layout["fixture_errors"],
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
    lines.append(
        "- Harness: `%s`, built: %s (build status: %s)"
        % (
            results["harness"]["binary"],
            "yes" if results["harness_built"] else "no",
            results["harness"]["status"],
        )
    )
    if results["harness"]["status"] in ("build_failed", "cargo_missing"):
        detail = results["harness"]["detail"] or "(no detail)"
        lines.append("- Harness build detail: %s" % detail.replace("\n", " "))
    lines.append(
        "- Fixtures: total %d, passed %d, failed %d, not implemented %d"
        % (
            results["fixtures_total"],
            results["fixtures_passed"],
            results["fixtures_failed"],
            results["fixtures_not_implemented"],
        )
    )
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
    lines.append("### Fixture results")
    lines.append("")
    if results["fixture_results"]:
        lines.append("| Fixture | Outcome | Mode | Exit | Detail |")
        lines.append("|---|---|---|---:|---|")
        for row in results["fixture_results"]:
            detail = (row["detail"] or "").replace("|", "/").replace("\n", " ")
            if len(detail) > 200:
                detail = detail[:200] + "..."
            lines.append(
                "| `%s` | %s | %s | %s | %s |"
                % (
                    row["fixture_id"],
                    row["outcome"],
                    row["mode"] or "-",
                    "-" if row["exit"] is None else row["exit"],
                    detail,
                )
            )
    else:
        lines.append("- none (no fixture case directories found)")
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
    if results["fixture_errors"]:
        lines.append("### Fixture errors")
        lines.append("")
        for error in results["fixture_errors"]:
            lines.append("- %s" % error)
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
    print(
        "harness: binary=%s built=%s status=%s"
        % (
            results["harness"]["binary"],
            "yes" if results["harness_built"] else "no",
            results["harness"]["status"],
        )
    )
    if results["harness"]["status"] in ("build_failed", "cargo_missing"):
        print("HARNESS ERROR: %s" % (results["harness"]["detail"] or "")[-400:])
    print(
        "fixtures: total=%d passed=%d failed=%d not_implemented=%d"
        % (
            results["fixtures_total"],
            results["fixtures_passed"],
            results["fixtures_failed"],
            results["fixtures_not_implemented"],
        )
    )
    print(
        "modules missing coverage: %d/%d"
        % (len(results["missing_modules"]), len(results["modules"]))
    )
    print(
        "conformance IDs missing fixture rows: %d/%d"
        % (len(results["missing_conformance_ids"]), len(results["conformance_ids"]))
    )
    for row in results["fixture_results"]:
        if row["outcome"] != "pass":
            print("FIXTURE %s: %s" % (row["outcome"].upper(), row["fixture_id"]))
    for error in results["feature_map"]["errors"]:
        print("FEATURE-MAP ERROR: %s" % error)
    for error in results["fixture_errors"]:
        print("FIXTURE ERROR: %s" % error)
    print("status: %s" % results["status"])


# ---------------------------------------------------------------------------
# Self-test
# ---------------------------------------------------------------------------


def sample_descriptors(spec: dict, diag_codes: set[str]) -> dict:
    module = "std.core.types" if "std.core.types" in spec["modules"] else spec["modules"][0]
    conf_id = spec["conformance_ids"][0]
    error_code = spec["codes"][0]
    number = spec["code_numbers"][error_code]
    diag_code = sorted(diag_codes)[0]

    def fixture_id(kind: str, case: str) -> str:
        return "%s/%s/%s" % (module, kind, case)

    def driver_source() -> dict:
        return {
            "module_source": "std/core/types.themis",
            "driver": "tests/stdlib/modules/%s/positive/case_pos/driver.themis"
            % module,
        }

    def entry(result: int = 0) -> dict:
        return {
            "export_name": "fixture_check",
            "exercises": ["probe_call"],
            "arguments": [],
            "expected_result": result,
            "expected_exit_status": 0,
        }

    positive = {
        "schema_version": "1.0",
        "fixture_id": fixture_id("positive", "case_pos"),
        "module_id": module,
        "kind": "positive",
        "conformance_id": conf_id,
        "phase": "build",
        "source": driver_source(),
        "expected": {"entries": [entry(0)], "error_code": None},
    }
    negative = {
        "schema_version": "1.0",
        "fixture_id": fixture_id("negative", "case_neg"),
        "module_id": module,
        "kind": "negative",
        "conformance_id": conf_id,
        "phase": "build",
        "source": driver_source(),
        "expected": {"entries": [entry(number)], "error_code": error_code},
    }
    capability = {
        "schema_version": "1.0",
        "fixture_id": fixture_id("capability", "case_cap"),
        "module_id": module,
        "kind": "capability",
        "conformance_id": conf_id,
        "phase": "check",
        "source": {"standalone_source": "std/core/types.themis"},
        "expected": {
            "tool": "themis-check",
            "diagnostic_code": diag_code,
            "exit_status_nonzero": True,
        },
    }
    refusal = {
        "schema_version": "1.0",
        "fixture_id": fixture_id("refusal", "case_ref"),
        "module_id": module,
        "kind": "refusal",
        "conformance_id": conf_id,
        "phase": "check",
        "source": {"standalone_source": "std/core/types.themis"},
        "expected": {
            "tool": "tir-verify",
            "diagnostic_code": diag_code,
            "exit_status_nonzero": True,
            "forbidden_codes": [diag_code],
        },
    }

    def reloadable(case: str, expected: dict, phase: str = "run") -> dict:
        return {
            "schema_version": "1.0",
            "fixture_id": fixture_id("reloadable", case),
            "module_id": module,
            "kind": "reloadable",
            "conformance_id": conf_id,
            "phase": phase,
            "case": case,
            "expected": expected,
        }

    load_01 = reloadable(
        "load_01",
        {
            "module_meta": {
                "module_id": module,
                "generation_id": "1",
                "exports": [
                    {
                        "export_name": "probe_call",
                        "native_symbol": "themis_probe",
                        "visibility": "global",
                    }
                ],
            }
        },
    )
    load_02 = reloadable(
        "load_02",
        {
            "generations": {"g1": 1, "g2": 2},
            "export_name": "probe_call",
            "live_frame_result": 10,
            "dispatch_result": 20,
        },
    )
    load_03 = reloadable(
        "load_03",
        {
            "error_code": "RT-03",
            "state": {
                "current_generation": 2,
                "old_generation": 1,
                "live_frame_result": 10,
                "call_result": 20,
            },
            "reachable_handle_kinds": ["Frame"],
        },
    )
    load_04 = reloadable(
        "load_04",
        {
            "error_code_while_reachable": "RT-04",
            "handle_kinds": list(HANDLE_KINDS),
            "unload_after_release": True,
            "old_generation_after_unload": None,
        },
    )
    load_05 = reloadable(
        "load_05",
        {
            "tool": "tir-verify",
            "documents": ["gen1.tir.json", "gen2.tir.json"],
            "change_class": "layout",
            "diagnostic_code": diag_code,
            "control": {
                "documents": ["ctrl1.tir.json", "ctrl2.tir.json"],
                "verdict": "allowed",
            },
        },
        phase="verify",
    )
    return {
        "positive": positive,
        "negative": negative,
        "capability": capability,
        "refusal": refusal,
        "load_01": load_01,
        "load_02": load_02,
        "load_03": load_03,
        "load_04": load_04,
        "load_05": load_05,
    }


def run_self_test(root: Path) -> int:
    spec = parse_spec(root)
    abi = parse_abi(root)
    feature_map = parse_feature_map(root / "tests" / "stdlib" / "FEATURE-MAP.md")
    diag_codes = parse_diag_registry(root)
    spec["code_numbers"] = error_code_numbers(spec["codes"])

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
    numbers = spec["code_numbers"]
    record(
        "error code numbers encode area index * 100 + ordinal uniquely",
        len(numbers) == len(codes)
        and len(set(numbers.values())) == len(codes)
        and all(value % 100 == int(code.rsplit("-", 1)[1]) for code, value in numbers.items()),
        "codes=%d" % len(codes),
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

    # Descriptor validation accept/reject cases.
    samples = sample_descriptors(spec, diag_codes)
    module = samples["positive"]["module_id"]

    def validate(kind_dir: str, case_dir: str, document, module_dir: str = module):
        return validate_descriptor(
            document,
            spec=spec,
            diag_codes=diag_codes,
            module_dir=module_dir,
            kind_dir=kind_dir,
            case_dir=case_dir,
        )

    for name in ("positive", "negative", "capability", "refusal"):
        errors = validate(name, "case_%s" % name[:3], samples[name])
        record("descriptor accepts %s sample" % name, not errors, "; ".join(errors[:2]))
    for case in RELOADABLE_CASES:
        errors = validate("reloadable", case, samples[case])
        record("descriptor accepts reloadable %s sample" % case, not errors, "; ".join(errors[:2]))
    capability_export = json.loads(json.dumps(samples["load_01"]))
    capability_export["expected"]["module_meta"]["exports"].insert(
        0,
        {
            "export_name": "filesystem_cap",
            "native_symbol": "",
            "visibility": "none",
        },
    )
    errors = validate("reloadable", "load_01", capability_export)
    record(
        "descriptor accepts load_01 capability export with empty native_symbol",
        not errors,
        "; ".join(errors[:2]),
    )
    positive_allocator = json.loads(json.dumps(samples["positive"]))
    positive_allocator["expected"]["entry_allocator"] = True
    errors = validate("positive", "case_pos", positive_allocator)
    record(
        "descriptor accepts positive entry_allocator true",
        not errors,
        "; ".join(errors[:2]),
    )
    load02_real = json.loads(json.dumps(samples["load_02"]))
    load02_real["expected"]["live_frame_result"] = True
    load02_real["expected"]["dispatch_result"] = False
    load02_real["expected"]["real_binding"] = {
        "gen1": {"function": "int_eq", "arguments": [1, 1]},
        "gen2": {"function": "int_lt", "arguments": [1, 1]},
    }
    errors = validate("reloadable", "load_02", load02_real)
    record(
        "descriptor accepts load_02 real_binding with Boolean results",
        not errors,
        "; ".join(errors[:2]),
    )

    def mutate(name: str, fn):
        document = json.loads(json.dumps(samples[name]))
        fn(document)
        return document

    reject_cases = [
        (
            "reject missing required field",
            mutate("positive", lambda d: d.pop("phase")),
            "positive",
            "case_pos",
            "missing required field",
        ),
        (
            "reject unknown top-level field",
            mutate("positive", lambda d: d.__setitem__("surprise", 1)),
            "positive",
            "case_pos",
            "unknown field",
        ),
        (
            "reject unknown nested entry field",
            mutate("positive", lambda d: d["expected"]["entries"][0].__setitem__("bogus", 1)),
            "positive",
            "case_pos",
            "unknown field",
        ),
        (
            "reject unknown conformance ID",
            mutate("positive", lambda d: d.__setitem__("conformance_id", "STD-ZZZ-99")),
            "positive",
            "case_pos",
            "conformance_id",
        ),
        (
            "reject unknown module ID",
            mutate("positive", lambda d: d.__setitem__("module_id", "std.zzz.zzz")),
            "positive",
            "case_pos",
            "module_id",
        ),
        (
            "reject unknown kind",
            mutate("positive", lambda d: d.__setitem__("kind", "bogus")),
            "positive",
            "case_pos",
            "kind",
        ),
        (
            "reject case not matching case directory",
            mutate("load_01", lambda d: d.__setitem__("case", "load_02")),
            "reloadable",
            "load_01",
            "case",
        ),
        (
            "reject negative error code outside parsed spec",
            mutate(
                "negative",
                lambda d: (
                    d["expected"].__setitem__("error_code", "STD-E-ZZZ-99"),
                    d["expected"]["entries"][0].__setitem__("expected_result", 9999),
                ),
            ),
            "negative",
            "case_neg",
            "error_code",
        ),
        (
            "reject negative expected_result mismatching code number",
            mutate(
                "negative",
                lambda d: d["expected"]["entries"][0].__setitem__(
                    "expected_result",
                    d["expected"]["entries"][0]["expected_result"] + 1,
                ),
            ),
            "negative",
            "case_neg",
            "expected_result",
        ),
        (
            "reject positive with non-null error_code",
            mutate(
                "positive",
                lambda d: d["expected"].__setitem__("error_code", codes[0]),
            ),
            "positive",
            "case_pos",
            "error_code",
        ),
        (
            "reject entry_allocator non-bool",
            mutate(
                "positive",
                lambda d: d["expected"].__setitem__("entry_allocator", "true"),
            ),
            "positive",
            "case_pos",
            "entry_allocator",
        ),
        (
            "reject capability diagnostic code outside registry",
            mutate(
                "capability",
                lambda d: d["expected"].__setitem__("diagnostic_code", "ZZZ-NOT-A-CODE"),
            ),
            "capability",
            "case_cap",
            "diagnostic_code",
        ),
        (
            "reject capability exit_status_nonzero false",
            mutate(
                "capability",
                lambda d: d["expected"].__setitem__("exit_status_nonzero", False),
            ),
            "capability",
            "case_cap",
            "exit_status_nonzero",
        ),
        (
            "reject source mixing module_source and standalone_source",
            mutate(
                "positive",
                lambda d: d["source"].__setitem__(
                    "standalone_source", "std/core/types.themis"
                ),
            ),
            "positive",
            "case_pos",
            "source",
        ),
        (
            "reject positive entries arguments not empty",
            mutate(
                "positive",
                lambda d: d["expected"]["entries"][0].__setitem__("arguments", [1]),
            ),
            "positive",
            "case_pos",
            "arguments",
        ),
        (
            "reject positive trap with non-trap exit status",
            mutate(
                "positive",
                lambda d: d["expected"].__setitem__(
                    "trap", {"signal": "SIGTRAP", "record": "triggered"}
                ),
            ),
            "positive",
            "case_pos",
            "expected_exit_status",
        ),
        (
            "reject load_04 handle_kinds incomplete",
            mutate(
                "load_04",
                lambda d: d["expected"].__setitem__("handle_kinds", list(HANDLE_KINDS[:5])),
            ),
            "reloadable",
            "load_04",
            "handle_kinds",
        ),
        (
            "reject load_05 missing control",
            mutate("load_05", lambda d: d["expected"].pop("control")),
            "reloadable",
            "load_05",
            "control",
        ),
        (
            "reject load_05 bad change_class",
            mutate(
                "load_05",
                lambda d: d["expected"].__setitem__("change_class", "body"),
            ),
            "reloadable",
            "load_05",
            "change_class",
        ),
        (
            "reject fixture_id mismatching directory path",
            mutate(
                "positive",
                lambda d: d.__setitem__("fixture_id", "%s/positive/other" % module),
            ),
            "positive",
            "case_pos",
            "fixture_id",
        ),
        (
            "reject load_02 real_binding with the same function in both generations",
            mutate(
                "load_02",
                lambda d: d["expected"].__setitem__(
                    "real_binding",
                    {
                        "gen1": {"function": "int_eq", "arguments": [1, 1]},
                        "gen2": {"function": "int_eq", "arguments": [1, 2]},
                    },
                ),
            ),
            "reloadable",
            "load_02",
            "different functions",
        ),
        (
            "reject load_02 real_binding with a non-scalar argument",
            mutate(
                "load_02",
                lambda d: d["expected"].__setitem__(
                    "real_binding",
                    {
                        "gen1": {"function": "int_eq", "arguments": [{"x": 1}]},
                        "gen2": {"function": "int_lt", "arguments": [1, 1]},
                    },
                ),
            ),
            "reloadable",
            "load_02",
            "arguments[0]",
        ),
        (
            "reject load_01 capability export with non-empty native_symbol",
            mutate(
                "load_01",
                lambda d: d["expected"]["module_meta"]["exports"].insert(
                    0,
                    {
                        "export_name": "filesystem_cap",
                        "native_symbol": "themis_bad",
                        "visibility": "none",
                    },
                ),
            ),
            "reloadable",
            "load_01",
            "native_symbol",
        ),
        (
            "reject load_01 global export with empty native_symbol",
            mutate(
                "load_01",
                lambda d: d["expected"]["module_meta"]["exports"][0].__setitem__(
                    "native_symbol", ""
                ),
            ),
            "reloadable",
            "load_01",
            "native_symbol",
        ),
    ]
    for name, document, kind_dir, case_dir, needle in reject_cases:
        errors = validate(kind_dir, case_dir, document)
        joined = "; ".join(errors)
        record(name, bool(errors) and needle in joined, joined[:160])

    # Discovery records a missing descriptor as an error row, never a pass.
    tmp_root = Path(tempfile.mkdtemp(prefix="themis-stdlib-selftest-"))
    try:
        missing_dir = tmp_root / "empty_case"
        missing_dir.mkdir()
        document, error = read_descriptor(missing_dir)
        record(
            "missing expected.json is reported as an error",
            document is None and error == "missing expected.json",
            str(error),
        )
        bad_json = tmp_root / "bad_json"
        bad_json.mkdir()
        (bad_json / "expected.json").write_text("{not json\n", encoding="utf-8")
        document, error = read_descriptor(bad_json)
        record(
            "invalid expected.json is reported as an error",
            document is None and "not valid JSON" in (error or ""),
            str(error),
        )
        non_object = tmp_root / "non_object"
        non_object.mkdir()
        (non_object / "expected.json").write_text("[1, 2]\n", encoding="utf-8")
        document, error = read_descriptor(non_object)
        record(
            "non-object expected.json is reported as an error",
            document is None and "not a JSON object" in (error or ""),
            str(error),
        )
        manifest_root = tmp_root / "manifest_root"
        (manifest_root / "std").mkdir(parents=True)
        (manifest_root / "std" / "host-bindings.json").write_text(
            "{}\n", encoding="utf-8"
        )
        expected_flag = [
            "--host-bindings",
            str(manifest_root / "std" / "host-bindings.json"),
        ]
        record(
            "host bindings manifest flag is forwarded when std/host-bindings.json exists",
            host_bindings_flag(manifest_root) == expected_flag
            and themis_build_object_command(
                Path("themis-build"),
                "std/x/y.themis",
                manifest_root / "m.o",
                manifest_root,
            )
            == [
                "themis-build",
                "--lib",
                "std/x/y.themis",
                "-o",
                str(manifest_root / "m.o"),
                "--source-root",
                str(manifest_root),
            ]
            + expected_flag,
            "",
        )
        empty_root = tmp_root / "empty_root"
        empty_root.mkdir()
        record(
            "host bindings manifest flag is omitted without std/host-bindings.json",
            host_bindings_flag(empty_root) == []
            and "--host-bindings"
            not in themis_build_object_command(
                Path("themis-build"),
                "std/x/y.themis",
                empty_root / "m.o",
                empty_root,
            ),
            "",
        )
    finally:
        shutil.rmtree(tmp_root, ignore_errors=True)

    # Gate coverage logic: empty results leave every module missing; one set of
    # pass rows covers a single module.
    one_module = [modules[0]]
    empty_missing = module_coverage_missing(one_module, [])
    rows = []
    for kind, case in (
        ("positive", "case_pos"),
        ("negative", "case_neg"),
    ):
        rows.append({"module_id": modules[0], "kind": kind, "case": case, "outcome": "pass"})
    for case in RELOADABLE_CASES:
        rows.append(
            {"module_id": modules[0], "kind": "reloadable", "case": case, "outcome": "pass"}
        )
    covered_missing = module_coverage_missing(one_module, rows)
    failed_rows = [dict(row, outcome="fail") for row in rows]
    failed_missing = module_coverage_missing(one_module, failed_rows)
    record(
        "coverage gate marks modules missing without passing fixtures",
        empty_missing == one_module,
        "",
    )
    record(
        "coverage gate accepts a module with positive, negative and load_01..05 pass",
        covered_missing == [],
        "",
    )
    record(
        "coverage gate rejects a module whose fixtures fail",
        failed_missing == one_module,
        "",
    )

    print("stdlib suite self-test")
    print(
        "modules=%d codes=%d conformance_ids=%d abi_symbols=%d diagnostic_codes=%d"
        % (len(modules), len(codes), len(conf_ids), len(symbols), len(diag_codes))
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


def parse_options(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="tests/stdlib fixture coverage runner (GATE-13)"
    )
    parser.add_argument(
        "--self-test",
        action="store_true",
        help="check spec parsing invariants, FEATURE-MAP consistency and descriptors, exit 0/1",
    )
    parser.add_argument(
        "--json",
        action="store_true",
        help="print the RESULTS.json document to stdout instead of writing report files",
    )
    parser.add_argument(
        "--harness",
        help="harness binary path override; skips cargo build when given",
    )
    parser.add_argument(
        "--cargo",
        help="cargo binary path override used for the harness build",
    )
    parser.add_argument(
        "--themis-build",
        help="themis-build binary override passed to harness modes and module object builds",
    )
    parser.add_argument(
        "--themis-check",
        help="themis-check binary override passed to harness check mode",
    )
    parser.add_argument(
        "--tir-verify",
        help="tir-verify binary override passed to harness check and load05 modes",
    )
    parser.add_argument(
        "--themis-lower",
        help="themis-lower binary override passed to harness check/load modes and module TIR builds",
    )
    return parser.parse_args(argv)


def main() -> int:
    args = parse_options(sys.argv[1:])

    root = repo_root()
    if args.self_test:
        return run_self_test(root)

    results = build_results(root, args)
    stream = sys.stderr if args.json else sys.stdout
    if args.json:
        print(json.dumps(results, indent=2, ensure_ascii=True))
    else:
        write_results(root, results)
        print_summary(results)
        print("wrote tests/stdlib/RESULTS.json and tests/stdlib/RESULTS.md")
    if results["status"] == "complete":
        print("PASS: GATE-13 fixture coverage complete", file=stream)
        return 0
    print("FAIL: GATE-13 fixture coverage incomplete (exit 1)", file=stream)
    return 1


if __name__ == "__main__":
    sys.exit(main())
