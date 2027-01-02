#!/usr/bin/env python3
"""Validate a selfhost TIR function-span sidecar against its TIR document.

The sidecar schema is the bounded R6.7 `themis.selfhost_span_table.v1` record:
function rows for the TIR `module.functions` emitted by the selfhost compiler,
mapping each TIR function node id to its source byte/line/column span.
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

EXPECTED_RECORD_KEYS = (
    "schema_version",
    "record_kind",
    "producer",
    "tir_schema_version",
    "module_id",
    "source_revision",
    "rows",
)
EXPECTED_ROW_KEYS = (
    "tir_node_id",
    "node_kind",
    "display_name",
    "byte_start",
    "byte_end",
    "line_start",
    "line_end",
    "col_start",
    "col_end",
)


def line_col(source: str, offset: int) -> tuple[int, int]:
    line = source.count("\n", 0, offset) + 1
    last_nl = source.rfind("\n", 0, offset)
    col = offset - last_nl if last_nl >= 0 else offset + 1
    return line, col


def validate(tir_path: Path, sidecar_path: Path, source_path: Path | None) -> dict:
    errors: list[str] = []
    try:
        tir = json.loads(tir_path.read_text(encoding="utf-8"))
        sidecar = json.loads(sidecar_path.read_text(encoding="utf-8"))
    except Exception as exc:  # noqa: BLE001
        return {"ok": False, "errors": ["JSON parse failed: %s" % exc]}
    if not isinstance(sidecar, dict):
        return {"ok": False, "errors": ["sidecar must be a JSON object"]}
    if tuple(sidecar.keys()) != EXPECTED_RECORD_KEYS:
        errors.append(
            "sidecar keys expected %r, got %r"
            % (list(EXPECTED_RECORD_KEYS), list(sidecar.keys()))
        )
    module = tir.get("module", {})
    expected_values = {
        "schema_version": "1.0",
        "record_kind": "selfhost_span_table",
        "producer": "themis-selfhost",
        "tir_schema_version": tir.get("tir_schema_version"),
        "module_id": module.get("module_id"),
        "source_revision": tir.get("source_revision"),
    }
    for key, expected in expected_values.items():
        if sidecar.get(key) != expected:
            errors.append("%s expected %r, got %r" % (key, expected, sidecar.get(key)))
    rows = sidecar.get("rows")
    if not isinstance(rows, list):
        errors.append("rows must be a list")
        rows = []
    functions = module.get("functions", [])
    if len(rows) != len(functions):
        errors.append(
            "row count %d does not match TIR function count %d" % (len(rows), len(functions))
        )
    source = source_path.read_text(encoding="utf-8") if source_path is not None else None
    for index, row in enumerate(rows):
        tag = "row[%d]" % index
        if not isinstance(row, dict):
            errors.append("%s must be an object" % tag)
            continue
        if tuple(row.keys()) != EXPECTED_ROW_KEYS:
            errors.append(
                "%s keys expected %r, got %r"
                % (tag, list(EXPECTED_ROW_KEYS), list(row.keys()))
            )
        fn = functions[index] if index < len(functions) else None
        if fn is not None:
            if row.get("tir_node_id") != fn.get("id"):
                errors.append(
                    "%s tir_node_id expected %r, got %r"
                    % (tag, fn.get("id"), row.get("tir_node_id"))
                )
            if row.get("display_name") != fn.get("display_name"):
                errors.append(
                    "%s display_name expected %r, got %r"
                    % (tag, fn.get("display_name"), row.get("display_name"))
                )
        if row.get("node_kind") != "function":
            errors.append("%s node_kind must be function" % tag)
        ints = {}
        for key in (
            "byte_start",
            "byte_end",
            "line_start",
            "line_end",
            "col_start",
            "col_end",
        ):
            value = row.get(key)
            if not isinstance(value, int) or isinstance(value, bool):
                errors.append("%s %s must be an integer" % (tag, key))
            else:
                ints[key] = value
        if len(ints) == 6:
            if not (0 <= ints["byte_start"] < ints["byte_end"]):
                errors.append(
                    "%s invalid byte span %d..%d"
                    % (tag, ints["byte_start"], ints["byte_end"])
                )
            if source is not None:
                if ints["byte_end"] > len(source):
                    errors.append(
                        "%s byte_end %d exceeds source length %d"
                        % (tag, ints["byte_end"], len(source))
                    )
                else:
                    for prefix, pos_key, line_key, col_key in (
                        ("start", "byte_start", "line_start", "col_start"),
                        ("end", "byte_end", "line_end", "col_end"),
                    ):
                        line, col = line_col(source, ints[pos_key])
                        if ints[line_key] != line or ints[col_key] != col:
                            errors.append(
                                "%s %s line/col expected %d:%d, got %d:%d"
                                % (
                                    tag,
                                    prefix,
                                    line,
                                    col,
                                    ints[line_key],
                                    ints[col_key],
                                )
                            )
                    seg = source[ints["byte_start"] : ints["byte_end"]]
                    if not seg.startswith("fn"):
                        errors.append("%s span does not start at a fn keyword" % tag)
                    if not seg.rstrip().endswith("end"):
                        errors.append("%s span does not end at an end keyword" % tag)
    return {
        "ok": not errors,
        "errors": errors,
        "rows": len(rows),
        "functions": len(functions),
        "module_id": sidecar.get("module_id"),
    }


def main() -> int:
    parser = argparse.ArgumentParser(description="Validate a selfhost TIR function-span sidecar")
    parser.add_argument("--tir", required=True, help="TIR document path")
    parser.add_argument("--sidecar", required=True, help="span sidecar JSON path")
    parser.add_argument("--source", help="optional source path to verify byte/line/col spans")
    args = parser.parse_args()
    result = validate(Path(args.tir), Path(args.sidecar), Path(args.source) if args.source else None)
    print(json.dumps(result, sort_keys=True))
    return 0 if result["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
