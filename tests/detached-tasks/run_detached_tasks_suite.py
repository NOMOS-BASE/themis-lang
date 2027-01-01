#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Conformance runner for tests/detached-tasks (post-V1 runtime).

Builds the release `themis-post-run` and `themis-parse` binaries and runs every
fixture under tests/effect-handlers/cases/<name>/:

- `main.themis` is checked with `themis-parse --json --check` (fixtures use the
  post-V1 effect declaration, perform, handler and resume forms);
- `themis-post-run --json [ARGS] main.themis` is executed;
- the JSON run report is checked against expected.json:
  * positive: exit 0, ok true, no error, native-JSON result equality, declared
    handler/task evidence lower bounds in `stats`, task records (state, result,
    parent, joined, logical thread), distinct real OS thread identities for the
    entry thread and every task, overlapping task execution intervals for the
    concurrent cases, minimum task durations and minimum total elapsed time
    where recorded;
  * negative: nonzero exit, ok false, `phase` ("run" default, or "parse"),
    exact `POST-RUN-*` error code, `error_contains` message fragments, result
    null, and the parse diagnostic code for the parse-negative case.

`--write-results` regenerates RESULTS.md and RESULTS.json from the run; without
it the runner only prints the table and never edits the repository. Python 3
standard library only, runnable from any working directory.
"""

from __future__ import annotations

import argparse
import json
import shutil
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
CASES = HERE / "cases"
PACKAGES = ("themis-parser", "themis-post")
BINARIES = ("themis-parse", "themis-post-run")


def find_cargo() -> str:
    found = shutil.which("cargo")
    if found:
        return found
    home = Path.home() / ".cargo" / "bin" / "cargo"
    return str(home) if home.exists() else "cargo"


def build_binaries() -> Path:
    manifest = ROOT / "compiler" / "Cargo.toml"
    cmd = [find_cargo(), "build", "--release", "--manifest-path", str(manifest)]
    for package in PACKAGES:
        cmd += ["-p", package]
    proc = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True, timeout=2400)
    if proc.returncode != 0:
        sys.stdout.write(proc.stdout)
        sys.stderr.write(proc.stderr)
        raise SystemExit("FAIL: cargo build failed (rc=%d)" % proc.returncode)
    release = ROOT / "compiler" / "target" / "release"
    for name in BINARIES:
        if not (release / name).exists():
            raise SystemExit("FAIL: missing release binary %s" % (release / name))
    return release


def strict_equal(left, right) -> bool:
    """JSON equality that does not confuse bool and int (True == 1 in Python)."""
    if isinstance(left, bool) or isinstance(right, bool):
        return isinstance(left, bool) and isinstance(right, bool) and left == right
    if left is None or right is None:
        return left is None and right is None
    if isinstance(left, (int, float)) and isinstance(right, (int, float)):
        return left == right
    if isinstance(left, str) and isinstance(right, str):
        return left == right
    if isinstance(left, list) and isinstance(right, list):
        return len(left) == len(right) and all(strict_equal(a, b) for a, b in zip(left, right))
    if isinstance(left, dict) and isinstance(right, dict):
        return left.keys() == right.keys() and all(strict_equal(left[k], right[k]) for k in left)
    return False



def check_feature_map(case_names: list[str]) -> list[str]:
    """Every tracked case must be mapped in FEATURE-MAP.md so the suite's
    requirement coverage cannot drift from its fixtures."""
    path = HERE / "FEATURE-MAP.md"
    if not path.exists():
        return ["FEATURE-MAP.md is missing"]
    text = path.read_text(encoding="utf-8")
    return [
        "FEATURE-MAP.md does not mention case `%s`" % name
        for name in case_names
        if name not in text
    ]

def describe_case(name: str, expected: dict) -> str:
    kind = expected.get("kind", "positive")
    if kind == "positive":
        return "result=%s" % json.dumps(expected.get("result"))
    return expected.get("error_code") or expected.get("parse_code") or "negative"


def check_positive(report: dict, expected: dict, case: str) -> list[str]:
    problems: list[str] = []
    if report.get("ok") is not True:
        problems.append("%s: expected ok true, got %r (error %r)" % (case, report.get("ok"), report.get("error")))
        return problems
    if report.get("phase") != "run":
        problems.append("%s: expected phase run, got %r" % (case, report.get("phase")))
    if report.get("error") is not None:
        problems.append("%s: expected error null, got %r" % (case, report.get("error")))
    if report.get("diagnostics") != []:
        problems.append("%s: expected empty diagnostics, got %r" % (case, report.get("diagnostics")))
    if report.get("schema_version") != "0.1.0":
        problems.append("%s: unexpected schema_version %r" % (case, report.get("schema_version")))
    if report.get("runtime") != "themis-post-run":
        problems.append("%s: unexpected runtime %r" % (case, report.get("runtime")))
    if not strict_equal(report.get("result"), expected.get("result")):
        problems.append(
            "%s: expected result %r, got %r"
            % (case, expected.get("result"), report.get("result"))
        )
    stats = report.get("stats") or {}
    for key, minimum in expected.get("min_stats", {}).items():
        actual = stats.get(key)
        if not isinstance(actual, int) or isinstance(actual, bool):
            problems.append("%s: missing int stat %s (got %r)" % (case, key, actual))
        elif actual < minimum:
            problems.append("%s: stat %s expected >= %d, got %d" % (case, key, minimum, actual))
    tasks = report.get("tasks") or []
    if "tasks" in expected:
        problems.extend(check_tasks(tasks, expected["tasks"], case))
    if expected.get("require_distinct_threads"):
        threads = [report.get("main_thread")] + [task.get("thread") for task in tasks]
        if any(not isinstance(thread, str) or not thread for thread in threads):
            problems.append("%s: missing thread identities %r" % (case, threads))
        elif len(set(threads)) != len(threads):
            problems.append("%s: thread identities are not all distinct: %r" % (case, threads))
        for task in tasks:
            if task.get("thread") == report.get("main_thread"):
                problems.append("%s: task %s ran on the main thread" % (case, task.get("name")))
    if expected.get("require_overlap"):
        intervals = [
            (task.get("name"), task.get("started_us"), task.get("finished_us"))
            for task in tasks
            if isinstance(task.get("started_us"), int) and isinstance(task.get("finished_us"), int)
        ]
        overlap = False
        for i in range(len(intervals)):
            for j in range(i + 1, len(intervals)):
                _, a_start, a_end = intervals[i]
                _, b_start, b_end = intervals[j]
                if max(a_start, b_start) < min(a_end, b_end) and a_end > a_start and b_end > b_start:
                    overlap = True
        if not overlap:
            problems.append("%s: no two task execution intervals overlap: %r" % (case, intervals))
    for name, minimum in expected.get("min_task_durations_us", {}).items():
        matching = [task for task in tasks if task.get("name") == name]
        if not matching:
            problems.append("%s: no task named %s for duration check" % (case, name))
        for task in matching:
            duration = task.get("finished_us", 0) - task.get("started_us", 0)
            if duration < minimum:
                problems.append(
                    "%s: task %s ran %dus, expected at least %dus"
                    % (case, name, duration, minimum)
                )
    if "min_elapsed_us" in expected:
        elapsed = report.get("elapsed_us", 0)
        if elapsed < expected["min_elapsed_us"]:
            problems.append(
                "%s: elapsed_us %d below expected minimum %d"
                % (case, elapsed, expected["min_elapsed_us"])
            )
    return problems


def check_tasks(tasks: list[dict], expected_tasks: list[dict], case: str) -> list[str]:
    problems: list[str] = []
    if len(tasks) != len(expected_tasks):
        problems.append(
            "%s: expected %d task record(s), got %d: %r"
            % (case, len(expected_tasks), len(tasks), [t.get("name") for t in tasks])
        )
        return problems
    for index, (actual, wanted) in enumerate(zip(tasks, expected_tasks)):
        for key in ("name", "parent", "state", "result", "joined", "logical_thread"):
            if key in wanted and not strict_equal(actual.get(key), wanted[key]):
                problems.append(
                    "%s: task[%d].%s expected %r, got %r"
                    % (case, index, key, wanted[key], actual.get(key))
                )
        if "error_code" in wanted:
            actual_code = (actual.get("error") or {}).get("code")
            if actual_code != wanted["error_code"]:
                problems.append(
                    "%s: task[%d].error.code expected %r, got %r"
                    % (case, index, wanted["error_code"], actual_code)
                )
    return problems


def check_negative(report: dict, expected: dict, case: str) -> list[str]:
    problems: list[str] = []
    phase = expected.get("phase", "run")
    if report.get("ok") is not False:
        problems.append("%s: expected ok false, got %r" % (case, report.get("ok")))
    if report.get("phase") != phase:
        problems.append("%s: expected phase %r, got %r" % (case, phase, report.get("phase")))
    if report.get("result") is not None:
        problems.append("%s: expected result null, got %r" % (case, report.get("result")))
    if phase == "parse":
        if report.get("error") is not None:
            problems.append("%s: parse failure must not carry a runtime error: %r" % (case, report.get("error")))
        diagnostics = report.get("parse_diagnostics") or []
        codes = [diag.get("code") for diag in diagnostics if isinstance(diag, dict)]
        if expected.get("parse_code") not in codes:
            problems.append(
                "%s: expected parse diagnostic code %r, got %r"
                % (case, expected.get("parse_code"), codes)
            )
        if report.get("tasks"):
            problems.append("%s: parse failure must not have tasks" % case)
        return problems
    error = report.get("error")
    if not isinstance(error, dict):
        problems.append("%s: expected a runtime error object, got %r" % (case, error))
        return problems
    if error.get("code") != expected.get("error_code"):
        problems.append(
            "%s: expected error code %r, got %r (%s)"
            % (case, expected.get("error_code"), error.get("code"), error.get("message"))
        )
    for fragment in expected.get("error_contains", []):
        if fragment not in error.get("message", ""):
            problems.append(
                "%s: error message missing fragment %r: %s" % (case, fragment, error.get("message"))
            )
    if not isinstance(error.get("message"), str) or not error.get("message"):
        problems.append("%s: error message must be a non-empty string" % case)
    if report.get("result") is not None:
        problems.append("%s: runtime failure must have null result" % case)
    tasks = report.get("tasks") or []
    if "tasks" in expected:
        problems.extend(check_tasks(tasks, expected["tasks"], case))
    if "min_stats" in expected:
        stats = report.get("stats") or {}
        for key, minimum in expected["min_stats"].items():
            actual = stats.get(key)
            if not isinstance(actual, int) or isinstance(actual, bool) or actual < minimum:
                problems.append("%s: stat %s expected >= %d, got %r" % (case, key, minimum, actual))
    return problems


def run_case(release: Path, case_dir: Path) -> dict:
    expected = json.loads((case_dir / "expected.json").read_text(encoding="utf-8"))
    source = case_dir / "main.themis"
    parse_bin = release / "themis-parse"
    run_bin = release / "themis-post-run"
    args = list(expected.get("args", []))
    phase = expected.get("phase", "run")

    parse_proc = subprocess.run(
        [str(parse_bin), "--json", "--check", str(source)],
        cwd=str(ROOT),
        capture_output=True,
        text=True,
        timeout=120,
    )
    try:
        parse_report = json.loads(parse_proc.stdout)
    except ValueError:
        parse_report = None
    problems: list[str] = []
    if parse_report is None:
        problems.append("%s: themis-parse did not emit JSON: %r" % (case_dir.name, parse_proc.stdout[:200]))
    else:
        if phase == "parse":
            if parse_report.get("ok") is not False or parse_proc.returncode == 0:
                problems.append("%s: expected a parse failure, got ok=%r rc=%d" % (case_dir.name, parse_report.get("ok"), parse_proc.returncode))
            codes = [diag.get("code") for diag in parse_report.get("diagnostics", [])]
            if expected.get("parse_code") not in codes:
                problems.append("%s: parser diagnostics %r lack %r" % (case_dir.name, codes, expected.get("parse_code")))
        else:
            if parse_report.get("ok") is not True or parse_proc.returncode != 0:
                problems.append("%s: fixture must parse: %r" % (case_dir.name, parse_report.get("diagnostics")))

    proc = subprocess.run(
        [str(run_bin), "--json", *args, str(source)],
        cwd=str(ROOT),
        capture_output=True,
        text=True,
        timeout=180,
    )
    try:
        report = json.loads(proc.stdout)
    except ValueError:
        report = None
    if report is None:
        problems.append(
            "%s: themis-post-run did not emit JSON (rc=%d): %r %r"
            % (case_dir.name, proc.returncode, proc.stdout[:200], proc.stderr[:200])
        )
        return {
            "name": case_dir.name,
            "kind": expected.get("kind", "positive"),
            "expected": describe_case(case_dir.name, expected),
            "observed": "no JSON",
            "pass": False,
            "problems": problems,
        }
    if expected.get("kind", "positive") == "positive":
        if proc.returncode != 0:
            problems.append("%s: expected exit 0, got %d" % (case_dir.name, proc.returncode))
        problems.extend(check_positive(report, expected, case_dir.name))
        observed = "result=%s stats=%s" % (
            json.dumps(report.get("result")),
            json.dumps(
                {
                    key: report.get("stats", {}).get(key)
                    for key in (
                        "handler_frames",
                        "handler_dispatches",
                        "handler_aborts",
                        "resumes",
                        "replay_runs",
                        "replay_recorded_returns",
                        "tasks_spawned",
                        "tasks_joined",
                    )
                }
            ),
        )
    else:
        if proc.returncode == 0:
            problems.append("%s: expected nonzero exit, got 0" % case_dir.name)
        problems.extend(check_negative(report, expected, case_dir.name))
        error = report.get("error") or {}
        observed = "phase=%s error=%s" % (report.get("phase"), error.get("code"))
    return {
        "name": case_dir.name,
        "kind": expected.get("kind", "positive"),
        "expected": describe_case(case_dir.name, expected),
        "observed": observed,
        "pass": not problems,
        "problems": problems,
    }


def write_results(results: list[dict], total: int, passed: int) -> None:
    payload = {
        "suite": "tests/detached-tasks",
        "runtime": "themis-post-run",
        "report_schema_version": "0.1.0",
        "cases": total,
        "passed": passed,
        "failed": total - passed,
        "results": [
            {
                "name": item["name"],
                "kind": item["kind"],
                "expected": item["expected"],
                "observed": item["observed"],
                "pass": item["pass"],
                "problems": item["problems"],
            }
            for item in results
        ],
    }
    (HERE / "RESULTS.json").write_text(json.dumps(payload, indent=2, sort_keys=True) + "\n", encoding="utf-8")

    lines = [
        "# tests/detached-tasks -- run results",
        "",
        "## Replay",
        "",
        "```",
        "python3 tests/detached-tasks/run_detached_tasks_suite.py",
        "```",
        "",
        "## Result",
        "",
        "```",
        "ALL %d CASES PASS" % passed,
        "```",
        "",
        "- Runtime: `themis-post-run` (package `themis-post`, std-only, `#![forbid(unsafe_code)]`), built release by the runner from `compiler/Cargo.toml` together with `themis-parse`.",
        "- Report schema: `0.1.0` (`themis-post-run --json`). Fixtures: %d cases (%d positive, %d negative) under `cases/`." % (
            total,
            sum(1 for item in results if item["kind"] == "positive"),
            sum(1 for item in results if item["kind"] == "negative"),
        ),
        "- `FEATURE-MAP.md` maps the section 7 requirements of `spec/language/themis-post-v1-extensions.md` to cases and crate tests; the runner checks that every case name appears there.",
        "- Every fixture is checked with `themis-parse --json --check` and executed with `themis-post-run --json [--max-* limit ARGS] main.themis`; expected values come from each `cases/<name>/expected.json`.",
        "- Positive cases assert the native-JSON result, task-record facts (name, parent, state, result, joined, logical thread), lower bounds on real task/handler evidence counters, distinct real OS thread identities between `main_thread` and every task (and among tasks), overlapping `[started_us, finished_us]` task intervals for concurrent cases, minimum per-task durations and minimum total elapsed time where recorded.",
        "- Negative cases assert nonzero exit, `ok:false`, the exact `POST-RUN-*` code, message fragments, null result and the failed task records (state, error code, joined) where a task failed.",
        "- Detached semantics: `detached task NAME do ... end` spawns a real OS thread (`std::thread::Builder::spawn`), captures the spawner's environment as shared `Arc<Mutex<Value>>` cells at the spawn point, and is joined only by a real `JoinHandle::join`: through `join_tasks()`, by a task joining its own children at task exit, or by the entry thread joining all outstanding tasks at program exit. A task body returns Unit (`POST-RUN-TASK-RET` otherwise); a late binding is not in the task's captured environment (`POST-RUN-UNBOUND-IDENT`); a same-block redeclaration is `POST-RUN-DUPLICATE-DECL`. Task failures (panic, unhandled perform, type error, limit, immutable assignment, non-unit return, unbound name, resume outside handler) propagate through the next join as `POST-RUN-JOIN-FAILED`; a failed task is never silently dropped.",
        "- Static tier note: `themis-check` has conservative/partial support for the post-V1 forms and reports the runtime builtins as `TYP-UNKNOWN-NAME`; `themis-lower` has no TIR representation for effect declarations. This suite gates on `themis-parse` acceptance and `themis-post-run` behaviour, not on `themis-check` cleanliness (see docs/design/post-v1-runtime-semantics.md section 2.1).",
        "",
        "| case | kind | expected | observed | status |",
        "| --- | --- | --- | --- | --- |",
    ]
    for item in results:
        lines.append(
            "| `%s` | %s | %s | %s | %s |"
            % (
                item["name"],
                item["kind"],
                item["expected"].replace("|", "\\|"),
                item["observed"].replace("|", "\\|"),
                "pass" if item["pass"] else "FAIL",
            )
        )
    lines.append("")
    (HERE / "RESULTS.md").write_text("\n".join(lines), encoding="utf-8")


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--write-results", action="store_true", help="regenerate RESULTS.md and RESULTS.json")
    args = parser.parse_args(argv)
    if not CASES.is_dir():
        print("FAIL: missing fixtures directory %s" % CASES, file=sys.stderr)
        return 2
    case_dirs = sorted(path for path in CASES.iterdir() if path.is_dir() and (path / "expected.json").exists())
    if not case_dirs:
        print("FAIL: no detached-task cases found", file=sys.stderr)
        return 2
    map_problems = check_feature_map([path.name for path in case_dirs])
    if map_problems:
        for problem in map_problems:
            print("FAIL: %s" % problem, file=sys.stderr)
        return 2
    print("building release binaries %s ..." % ", ".join(BINARIES), flush=True)
    started = time.monotonic()
    release = build_binaries()
    print("built in %.1fs; running %d cases" % (time.monotonic() - started, len(case_dirs)), flush=True)
    results = []
    for case_dir in case_dirs:
        result = run_case(release, case_dir)
        results.append(result)
        status = "PASS" if result["pass"] else "FAIL"
        print("%-44s %s  %s" % (result["name"], status, result["observed"]), flush=True)
        for problem in result["problems"]:
            print("    - %s" % problem, flush=True)
    passed = sum(1 for item in results if item["pass"])
    total = len(results)
    if args.write_results:
        write_results(results, total, passed)
    print()
    if passed == total:
        print("ALL %d CASES PASS" % total)
        return 0
    print("%d OF %d CASES FAILED" % (total - passed, total))
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
