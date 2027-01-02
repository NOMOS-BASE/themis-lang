#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""R6 type/borrow checker acceptance corpus (stage0 oracle + selfhost checker).

This suite is the acceptance base for round R6 of the self-hosted compiler
workstream (see docs/design/selfhost-typecheck-plan.md). By default every
fixture is checked by the trusted stage0 `themis-check` binary so that the
exact stage0 diagnostic contract is recorded in manifest.json. Passing
`--themis-check <selfhost-binary>` runs the same manifest against the R6
self-hosted checker; results record the actual checker (kind, label, binary
sha256 and selfhost source sha256) instead of labelling it stage0.

For each case in manifest.json the runner:
  * runs `themis-check --json --check <program>` twice and requires identical
    stdout bytes and exit code (determinism);
  * checks the JSON document schema version and that every observed diagnostic
    code is registered in spec/diagnostics/registry.json with the expected
    category, severity and span fields present;
  * checks `ok`, the sorted `diagnostic_codes` list and the sorted code ->
    category map against the manifest;
  * for positive cases whose manifest `run.build` is true, builds the program
    with stage0 `themis-build` in a temporary directory and runs the executable,
    requiring the manifest `run.expected_exit` status. A positive with
    `run.build` false is check-only and records its declared reason.

The runner uses the Python 3 standard library only. It writes deterministic
RESULTS.json and RESULTS.md next to this script (sorted keys, manifest order,
no timestamps, durations or absolute paths) unless --no-write is given. A
repeated run on the same tree yields byte-identical tracked result files.

Usage:
  python3 tests/selfhost/typecheck-corpus/run_typecheck_corpus.py
  python3 tests/selfhost/typecheck-corpus/run_typecheck_corpus.py --no-write
  python3 tests/selfhost/typecheck-corpus/run_typecheck_corpus.py --json
  python3 tests/selfhost/typecheck-corpus/run_typecheck_corpus.py --no-run
  python3 tests/selfhost/typecheck-corpus/run_typecheck_corpus.py --no-build
  python3 tests/selfhost/typecheck-corpus/run_typecheck_corpus.py \
      --themis-check PATH --themis-build PATH
"""

from __future__ import annotations

import argparse
import hashlib
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

SUITE_DIR = Path(__file__).resolve().parent
ROOT = Path(__file__).resolve().parents[3]
MANIFEST_PATH = SUITE_DIR / "manifest.json"
REGISTRY_PATH = ROOT / "spec" / "diagnostics" / "registry.json"
RESULTS_JSON = SUITE_DIR / "RESULTS.json"
RESULTS_MD = SUITE_DIR / "RESULTS.md"
MANIFEST_NAME = "tests/selfhost/typecheck-corpus/manifest.json"
RESULTS_SCHEMA = "themis-selfhost-typecheck-corpus-results/1"


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def find_cargo() -> str:
    found = shutil.which("cargo")
    if found:
        return found
    home = Path.home() / ".cargo" / "bin" / "cargo"
    if home.exists():
        return str(home)
    return "cargo"


def read_json(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def build_package(cargo: str, package: str) -> None:
    cmd = [
        cargo,
        "build",
        "--release",
        "--manifest-path",
        str(ROOT / "compiler" / "Cargo.toml"),
        "-p",
        package,
    ]
    proc = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True)
    if proc.returncode != 0:
        sys.stdout.write(proc.stdout)
        sys.stderr.write(proc.stderr)
        raise SystemExit(
            "FAIL: cargo build --release -p %s failed (rc=%d)"
            % (package, proc.returncode)
        )


def resolve_binary(
    name: str,
    package: str,
    override: str | None,
    no_build: bool,
    cargo: str,
) -> Path:
    if override:
        path = Path(override)
        if not path.exists():
            raise SystemExit("FAIL: %s override does not exist: %s" % (name, override))
        return path.resolve()
    if not no_build:
        build_package(cargo, package)
    path = ROOT / "compiler" / "target" / "release" / name
    if not path.exists():
        raise SystemExit(
            "FAIL: missing stage0 binary %s (run without --no-build)" % path
        )
    return path


def run_check(binary: Path, args: list[str]) -> tuple[int, bytes, bytes]:
    cmd = [str(binary), "--json", "--check"] + list(args)
    proc = subprocess.run(cmd, cwd=str(ROOT), capture_output=True)
    return proc.returncode, proc.stdout, proc.stderr


def marker_bundle(rel_programs: list[str], programs: list[Path]) -> str:
    """Concatenate sources with selfhost file markers matching stage0's file args."""
    parts: list[str] = []
    for rel, path in zip(rel_programs, programs):
        text = path.read_text(encoding="utf-8")
        parts.append("// @themis-file tests/selfhost/typecheck-corpus/%s\n" % rel)
        parts.append(text)
        if not text.endswith("\n"):
            parts.append("\n")
    return "".join(parts)


def case_programs(case: dict) -> list[str]:
    if "programs" in case:
        return list(case["programs"])
    return [case["program"]]


def check_case(
    case: dict,
    check_binary: Path,
    build_binary: Path | None,
    registry: dict,
    registry_codes: dict,
    no_run: bool,
    checker_kind: str,
) -> dict:
    name = case["name"]
    failures: list[str] = []
    expected = case["expected"]
    want_ok = bool(expected["ok"])
    want_codes = sorted(expected["codes"])
    want_categories = expected["categories"]

    # The manifest itself must be consistent with the registry.
    if sorted(want_categories.keys()) != want_codes:
        failures.append("manifest categories keys do not match expected codes")
    for code in want_codes:
        entry = registry_codes.get(code)
        if entry is None:
            failures.append("manifest expected code %s is not in the registry" % code)
        elif entry.get("category") != want_categories.get(code):
            failures.append(
                "manifest category for %s is %r but registry says %r"
                % (code, want_categories.get(code), entry.get("category"))
            )

    rel_programs = case_programs(case)
    programs = [SUITE_DIR / rel for rel in rel_programs]
    missing = [rel for rel, path in zip(rel_programs, programs) if not path.exists()]
    if missing:
        failures.append("missing program(s) %s" % ", ".join(missing))
        record = {
            "name": name,
            "kind": case["kind"],
            "rule": case["rule"],
            "program": ", ".join(rel_programs),
            "expected": {"ok": want_ok, "codes": want_codes, "categories": want_categories},
            "observed": {"ok": None, "codes": [], "categories": {}},
            "run": {"status": "not-run", "expected_exit": None, "observed_exit": None},
            "failures": failures,
            "result": "FAIL",
        }
        if len(rel_programs) > 1:
            record["programs"] = rel_programs
        return record

    program = programs[0]
    rel_args = ["tests/selfhost/typecheck-corpus/%s" % rel for rel in rel_programs]
    with tempfile.TemporaryDirectory(prefix="themis-typecheck-corpus-") as merge_tmp:
        if checker_kind == "selfhost":
            merged = Path(merge_tmp) / "bundle.themis"
            merged.write_text(marker_bundle(rel_programs, programs), encoding="utf-8")
            run_args = [str(merged)]
        else:
            run_args = rel_args
        rc1, out1, err1 = run_check(check_binary, run_args)
        rc2, out2, err2 = run_check(check_binary, run_args)
    if out1 != out2:
        failures.append("stdout differs between run 1 and run 2 (non-deterministic)")
    if rc1 != rc2:
        failures.append("exit code differs between runs: %s vs %s" % (rc1, rc2))
    if err1 != err2:
        failures.append("stderr differs between runs")

    want_rc = 0 if want_ok else 1
    if rc1 != want_rc:
        failures.append("exit code expected %d, got %d" % (want_rc, rc1))

    document = {}
    try:
        document = json.loads(out1.decode("utf-8"))
    except Exception as exc:  # noqa: BLE001
        failures.append(
            "stdout is not one JSON document: %s; stderr=%s"
            % (exc, err1.decode("utf-8", errors="replace").strip()[:300])
        )

    schema_version = registry.get("schema_version")
    observed_ok = document.get("ok")
    observed_codes = sorted(document.get("diagnostic_codes", []))
    observed_categories: dict[str, str] = {}

    if document:
        if document.get("schema_version") != schema_version:
            failures.append(
                "document schema_version expected %r, got %r"
                % (schema_version, document.get("schema_version"))
            )
        if observed_ok != want_ok:
            failures.append("ok expected %r, got %r" % (want_ok, observed_ok))
        if observed_codes != want_codes:
            failures.append(
                "diagnostic_codes expected %s, got %s" % (want_codes, observed_codes)
            )
        for diagnostic in document.get("diagnostics", []):
            code = diagnostic.get("code")
            category = diagnostic.get("category")
            if code not in registry_codes:
                failures.append("observed diagnostic code %r is not in the registry" % code)
                continue
            entry = registry_codes[code]
            if category != entry.get("category"):
                failures.append(
                    "observed category for %s is %r but registry says %r"
                    % (code, category, entry.get("category"))
                )
            if diagnostic.get("severity") != entry.get("severity"):
                failures.append(
                    "observed severity for %s is %r but registry says %r"
                    % (code, diagnostic.get("severity"), entry.get("severity"))
                )
            if diagnostic.get("schema_version") != schema_version:
                failures.append(
                    "diagnostic %s schema_version expected %r, got %r"
                    % (code, schema_version, diagnostic.get("schema_version"))
                )
            span = diagnostic.get("span")
            if not isinstance(span, dict):
                failures.append("diagnostic %s has no span object" % code)
            else:
                for field in (
                    "file",
                    "start_byte",
                    "end_byte",
                    "start_line",
                    "start_col",
                    "end_line",
                    "end_col",
                ):
                    if field not in span:
                        failures.append("diagnostic %s span missing %s" % (code, field))
            previous = observed_categories.get(code)
            if previous is not None and previous != category:
                failures.append(
                    "diagnostic code %s observed with conflicting categories" % code
                )
            observed_categories[code] = category

        if observed_categories != want_categories:
            failures.append(
                "code categories expected %s, got %s"
                % (want_categories, observed_categories)
            )

        expected_diags = case.get("expected_diagnostics")
        if expected_diags is not None:
            observed_diags = document.get("diagnostics", [])
            if observed_diags != expected_diags:
                failures.append(
                    "exact diagnostic parity mismatch: expected %d diagnostic(s), got %d"
                    % (len(expected_diags), len(observed_diags))
                )
                for index in range(max(len(expected_diags), len(observed_diags))):
                    want = expected_diags[index] if index < len(expected_diags) else None
                    got = observed_diags[index] if index < len(observed_diags) else None
                    if want == got:
                        continue
                    if want is None or got is None:
                        failures.append(
                            "diagnostic[%d] %s" % (index, "unexpected" if want is None else "missing")
                        )
                        continue
                    for field in sorted(set(want) | set(got)):
                        if want.get(field) != got.get(field):
                            failures.append(
                                "diagnostic[%d] %s field %s: expected %r, got %r"
                                % (index, want.get("code"), field, want.get(field), got.get(field))
                            )
        expected_spans = case.get("expected_spans")
        if expected_spans is not None:
            observed_spans = [
                {"code": d.get("code"), "span": d.get("span")}
                for d in document.get("diagnostics", [])
            ]
            def span_key(item):
                return (
                    item.get("code"),
                    json.dumps(item.get("span"), sort_keys=True),
                )
            if sorted(observed_spans, key=span_key) != sorted(expected_spans, key=span_key):
                failures.append(
                    "span parity mismatch: expected %r, got %r"
                    % (sorted(expected_spans, key=span_key), sorted(observed_spans, key=span_key))
                )

    run_info = {
        "status": "not-applicable" if case["kind"] == "negative" else "check-only",
        "expected_exit": None,
        "observed_exit": None,
    }
    if case["kind"] == "positive":
        run_spec = case.get("run", {})
        if run_spec.get("build"):
            run_info["expected_exit"] = run_spec.get("expected_exit")
            if no_run:
                run_info["status"] = "skipped-no-run"
            elif build_binary is None:
                failures.append("themis-build binary is required for positive build/run")
                run_info["status"] = "build-tool-missing"
            else:
                with tempfile.TemporaryDirectory(prefix="themis-typecheck-corpus-") as tmp:
                    exe = Path(tmp) / (name + ".bin")
                    build = subprocess.run(
                        [
                            str(build_binary),
                            str(program),
                            "-o",
                            str(exe),
                            "--source-root",
                            str(ROOT),
                        ],
                        cwd=str(ROOT),
                        capture_output=True,
                        text=True,
                        timeout=180,
                    )
                    if build.returncode != 0:
                        failures.append(
                            "stage0 build failed (rc=%d): %s"
                            % (build.returncode, build.stderr.strip()[-200:])
                        )
                        run_info["status"] = "build-failed"
                    else:
                        executed = subprocess.run(
                            [str(exe)], capture_output=True, text=True, timeout=60
                        )
                        run_info["status"] = "built-and-ran"
                        run_info["observed_exit"] = executed.returncode
                        if executed.returncode != run_spec.get("expected_exit"):
                            failures.append(
                                "stage0 run exit expected %r, got %r"
                                % (run_spec.get("expected_exit"), executed.returncode)
                            )
        else:
            run_info["status"] = "check-only"
            run_info["reason"] = run_spec.get("reason", "")

    record = {
        "name": name,
        "kind": case["kind"],
        "rule": case["rule"],
        "program": ", ".join(rel_programs),
        "expected": {"ok": want_ok, "codes": want_codes, "categories": want_categories},
        "observed": {
            "ok": observed_ok,
            "codes": observed_codes,
            "categories": observed_categories,
        },
        "run": run_info,
        "failures": failures,
        "result": "PASS" if not failures else "FAIL",
    }
    if len(rel_programs) > 1:
        record["programs"] = rel_programs
    return record


def render_markdown(record: dict) -> str:
    summary = record["summary"]
    checker = record.get("checker", {})
    kind = checker.get("kind", "stage0")
    label = checker.get("label", "stage0 themis-check")
    lines: list[str] = []
    lines.append("# Self-host typecheck corpus results")
    lines.append("")
    if kind == "selfhost":
        lines.append(
            "Selfhost checker acceptance run: the R6 self-hosted checker is compared "
            "against the stage0 oracle contract recorded in `manifest.json`. See "
            "[the R6 plan](../../../docs/design/selfhost-typecheck-plan.md)."
        )
    else:
        lines.append(
            "Stage0 oracle run: every fixture is checked by the trusted stage0 "
            "`themis-check` and records the exact diagnostic contract the selfhost "
            "checker must reproduce. See [the R6 plan](../../../docs/design/selfhost-typecheck-plan.md)."
        )
    lines.append("")
    lines.append("## Command")
    lines.append("")
    lines.append("```")
    if kind == "selfhost":
        lines.append(
            "python3 tests/selfhost/typecheck-corpus/run_typecheck_corpus.py "
            "--themis-check <selfhost-check> --no-build --checker-kind selfhost "
            "--results-basename " + record.get("results_basename", "RESULTS-selfhost")
        )
    else:
        lines.append("python3 tests/selfhost/typecheck-corpus/run_typecheck_corpus.py")
    lines.append("```")
    lines.append("")
    lines.append("## Summary")
    lines.append("")
    lines.append("- Cases: %d (%d positive, %d negative)" % (summary["total"], summary["positive"], summary["negative"]))
    lines.append("- Passed: %d" % summary["passed"])
    lines.append("- Failed: %d" % summary["failed"])
    lines.append(
        "- Positive build/run: %d built and ran, %d check-only"
        % (summary["built_and_ran"], summary["check_only"])
    )
    lines.append("- Checker under test: %s (`%s`, sha256 `%s`)" % (label, checker.get("binary", "?"), checker.get("sha256", "?")))
    if checker.get("source_sha256"):
        lines.append("- Selfhost source: `%s` (sha256 `%s`)" % (checker.get("source", "selfhost/compiler.themis"), checker["source_sha256"]))
    if checker.get("note"):
        lines.append("- Note: %s" % checker["note"])
    lines.append(
        "- Stage0 reference contract: `themis-check` (%s schema %s), registry version %s"
        % (
            "themis-typeck",
            record["stage0"]["diagnostic_schema_version"],
            record["stage0"]["registry_version"],
        )
    )
    lines.append("")
    lines.append("## Positive cases")
    lines.append("")
    lines.append("| Case | Rule | Expected | Observed | Positive build/run | Result |")
    lines.append("|---|---|---|---|---|---|")
    for case in record["cases"]:
        if case["kind"] != "positive":
            continue
        run = case["run"]
        if run["status"] == "built-and-ran":
            run_text = "built+ran, exit %s" % run["observed_exit"]
        elif run["status"] == "check-only":
            run_text = "check-only"
        elif run["status"] == "skipped-no-run":
            run_text = "skipped (--no-run)"
        else:
            run_text = run["status"]
        lines.append(
            "| `%s` | `%s` | ok=%s | ok=%s codes=%s | %s | %s |"
            % (
                case["name"],
                case["rule"],
                case["expected"]["ok"],
                case["observed"]["ok"],
                case["observed"]["codes"],
                run_text,
                case["result"],
            )
        )
    lines.append("")
    lines.append("## Negative cases")
    lines.append("")
    lines.append("| Case | Rule | Expected codes (category) | Observed codes | Result |")
    lines.append("|---|---|---|---|---|")
    for case in record["cases"]:
        if case["kind"] != "negative":
            continue
        expected_text = ", ".join(
            "%s (%s)" % (code, case["expected"]["categories"][code])
            for code in case["expected"]["codes"]
        )
        lines.append(
            "| `%s` | `%s` | %s | %s | %s |"
            % (
                case["name"],
                case["rule"],
                expected_text,
                ", ".join(case["observed"]["codes"]),
                case["result"],
            )
        )
    lines.append("")
    lines.append("## Notes")
    lines.append("")
    lines.append(
        "- The corpus is independent of `tests/selfhost/corpus` and its runner. "
        "The checker binary is selected with `--themis-check`; positive build/run "
        "uses stage0 `themis-build` only for the declared executable checks."
    )
    lines.append(
        "- Positive cases with `run.build: true` are built and executed; "
        "`positive_scope_task` is check-only because the native backend rejects "
        "`CancelToken` (`LLVM-E-ABI: unresolved enum declaration CancelToken`). "
        "See manifest.json for the declared reason."
    )
    lines.append(
        "- Expected diagnostic codes are the exact sorted stage0 "
        "`themis-check --json` `diagnostic_codes`; the code -> category map is "
        "validated against `spec/diagnostics/registry.json` schema %s."
        % record["stage0"]["diagnostic_schema_version"]
    )
    if kind == "selfhost":
        lines.append(
            "- This record is selfhost-check evidence against the stage0 oracle: "
            "code sets, categories, registry validity, span presence and positive "
            "build/run match. R6.7 additionally compares all diagnostic fields/"
            "rendered text/spans for `parity: exact` cases and seven-field spans "
            "for `span_parity` cases; for other cases diagnostic text and exact "
            "span byte/line values are not compared. R6.3-R6.5 remain a bounded "
            "local analysis, not a full borrow/lifetime checker."
        )
        lines.append(
            "- R6.6 coverage includes trait/impl method bodies, generic record/enum "
            "declarations and nominal type arguments, and a multi-module bundle mode "
            "(`programs`; stage0 receives the original files) for `COH-ORPHAN` and "
            "cross-module coherence/signature checks. `COH-GEN-OVERLAP` is a stage0 "
            "generation-reload API check never emitted by single-source "
            "`themis-check`; monomorphization caps and const-evaluation budgets are "
            "not checked. R6.7 diagnostic parity: cases with `parity: exact` compare "
            "all stage0 diagnostic fields, rendered text and spans; `span_parity` "
            "cases compare seven-field spans (multi-module). The selfhost run is "
            "given a `// @themis-file` marker bundle so per-file byte/line/column/file "
            "spans match stage0; other negative cases still compare codes/categories/"
            "registry validity/span presence, not full diagnostic text or spans. See "
            "the R6 plan sections 3.6-3.7."
        )
    else:
        lines.append(
            "- This is the stage0 oracle record. The selfhost checker acceptance "
            "run is recorded separately in `RESULTS-selfhost.json` / "
            "`RESULTS-selfhost.md`."
        )
    lines.append("")
    return "\n".join(lines) + "\n"


def main() -> int:
    parser = argparse.ArgumentParser(description="R6 typecheck acceptance corpus (stage0 oracle / selfhost checker)")
    parser.add_argument("--themis-check", help="path to the checker binary (stage0 themis-check or a selfhost checker)")
    parser.add_argument("--themis-build", help="path to the stage0 themis-build binary")
    parser.add_argument("--checker-kind", choices=["stage0", "selfhost"], help="checker kind recorded in RESULTS (default: inferred from the binary name)")
    parser.add_argument("--checker-label", help="human-readable checker label recorded in RESULTS")
    parser.add_argument("--checker-note", help="evidence note recorded in RESULTS, e.g. stage1 or stage2 fixed point")
    parser.add_argument("--results-basename", default="RESULTS", help="write <basename>.json and <basename>.md next to this script (default: RESULTS)")
    parser.add_argument("--cargo", help="cargo executable to use for release builds")
    parser.add_argument("--no-build", action="store_true", help="do not run cargo build")
    parser.add_argument("--no-run", action="store_true", help="skip positive build/run checks")
    parser.add_argument("--no-write", action="store_true", help="do not rewrite the results files")
    parser.add_argument("--json", action="store_true", help="print the deterministic result record as JSON")
    args = parser.parse_args()

    if not MANIFEST_PATH.exists():
        raise SystemExit("FAIL: missing manifest %s" % MANIFEST_PATH)
    manifest = read_json(MANIFEST_PATH)
    registry = read_json(REGISTRY_PATH)
    registry_codes = {entry["code"]: entry for entry in registry["codes"]}
    schema_version = registry.get("schema_version")
    registry_version = registry.get("registry_version")

    cargo = args.cargo or find_cargo()
    check_binary = resolve_binary(
        "themis-check", "themis-typeck", args.themis_check, args.no_build, cargo
    )
    cases = manifest["cases"]
    need_build = any(
        case["kind"] == "positive" and case.get("run", {}).get("build") for case in cases
    )
    build_binary: Path | None = None
    if need_build and not args.no_run:
        build_binary = resolve_binary(
            "themis-build", "themis-llvm", args.themis_build, args.no_build, cargo
        )

    checker_kind = args.checker_kind or "selfhost" if check_binary.name != "themis-check" else "stage0"
    if args.checker_kind:
        checker_kind = args.checker_kind
    results: list[dict] = []
    for case in cases:
        results.append(
            check_case(
                case,
                check_binary,
                build_binary,
                registry,
                registry_codes,
                args.no_run,
                checker_kind,
            )
        )

    passed = sum(1 for item in results if item["result"] == "PASS")
    failed = len(results) - passed
    positive = [item for item in results if item["kind"] == "positive"]
    negative = [item for item in results if item["kind"] == "negative"]
    built_and_ran = sum(1 for item in positive if item["run"]["status"] == "built-and-ran")
    check_only = sum(1 for item in positive if item["run"]["status"] == "check-only")
    checker_label = args.checker_label or (
        "selfhost checker (%s)" % check_binary.name if checker_kind == "selfhost" else "stage0 themis-check"
    )
    checker = {
        "kind": checker_kind,
        "label": checker_label,
        "binary": check_binary.name,
        "sha256": sha256_file(check_binary),
        "diagnostic_schema_version": schema_version,
        "registry_version": registry_version,
        "note": args.checker_note or "",
    }
    if checker_kind == "selfhost":
        source_path = ROOT / "selfhost" / "compiler.themis"
        if source_path.is_file():
            checker["source"] = "selfhost/compiler.themis"
            checker["source_sha256"] = sha256_file(source_path)
    record = {
        "schema": RESULTS_SCHEMA,
        "manifest": MANIFEST_NAME,
        "results_basename": args.results_basename,
        "checker": checker,
        "stage0": {
            "checker": "themis-check",
            "package": "themis-typeck",
            "diagnostic_schema_version": schema_version,
            "registry_version": registry_version,
        },
        "summary": {
            "total": len(results),
            "passed": passed,
            "failed": failed,
            "positive": len(positive),
            "negative": len(negative),
            "built_and_ran": built_and_ran,
            "check_only": check_only,
        },
        "cases": results,
    }

    if not args.no_write:
        (SUITE_DIR / (args.results_basename + ".json")).write_text(
            json.dumps(record, indent=2, sort_keys=True) + "\n", encoding="utf-8"
        )
        (SUITE_DIR / (args.results_basename + ".md")).write_text(
            render_markdown(record), encoding="utf-8"
        )

    if args.json:
        print(json.dumps(record, indent=2, sort_keys=True))
    else:
        for item in results:
            marker = "PASS" if item["result"] == "PASS" else "FAIL"
            extra = ""
            if item["kind"] == "positive":
                extra = " [%s]" % item["run"]["status"]
            print("%s %s%s" % (marker, item["name"], extra))
            for failure in item["failures"]:
                print("  - %s" % failure)
        print(
            "Typecheck corpus: %d passed, %d failed, %d total (%d positive, %d negative; %d built and ran, %d check-only)"
            % (
                passed,
                failed,
                len(results),
                len(positive),
                len(negative),
                built_and_ran,
                check_only,
            )
        )
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
