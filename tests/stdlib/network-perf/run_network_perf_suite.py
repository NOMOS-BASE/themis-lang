#!/usr/bin/env python3
"""Blocking network/TLS/HTTP workload measurements for task-67.

The runner builds the standalone Rust benchmark fixture under
``tests/stdlib/network-perf/fixtures/network_bench`` (linking the public
``themis-host-runtime`` crate), runs each workload several times, validates the
deterministic counters, and writes ``RESULTS.json`` / ``RESULTS.md``.

All wall times and latency samples are non-normative run evidence for this
host. The deterministic checks assert counters, exit statuses and the TLS
rotation refusal; no pass/fail depends on a timing value.

Usage:
  python3 tests/stdlib/network-perf/run_network_perf_suite.py
  python3 tests/stdlib/network-perf/run_network_perf_suite.py --no-build
  python3 tests/stdlib/network-perf/run_network_perf_suite.py \
      --baseline-bin /path/to/baseline/network-bench --write-baseline
"""

from __future__ import annotations

import argparse
import json
import os
import platform
import shutil
import signal
import statistics
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
FIXTURE_DIR = HERE / "fixtures" / "network_bench"
BENCH_BIN = FIXTURE_DIR / "target" / "release" / "network-bench"
SCHEMA = "themis.network_perf.result.v1"

# Workloads are (name, argv, env, repeats, counter_check_kind).
# ``jobs=4`` is pinned so worker-blocking and concurrency saturation are
# comparable across captures.
WORKLOADS = [
    ("tls-loopback-1", ["tls-handshakes", "--mode", "loopback", "--iterations", "128",
                        "--connections", "1"], {"THEMIS_RESOURCE_JOBS": "4"}, 5),
    ("tls-loopback-4", ["tls-handshakes", "--mode", "loopback", "--iterations", "256",
                        "--connections", "4"], {"THEMIS_RESOURCE_JOBS": "4"}, 5),
    ("tls-loopback-8", ["tls-handshakes", "--mode", "loopback", "--iterations", "256",
                        "--connections", "8"], {"THEMIS_RESOURCE_JOBS": "4"}, 5),
    ("tls-accept-1", ["tls-handshakes", "--mode", "accept", "--iterations", "128",
                      "--connections", "1"], {"THEMIS_RESOURCE_JOBS": "4"}, 5),
    ("tls-roundtrips", ["tls-roundtrips", "--roundtrips", "2000", "--chunk-size", "4096"],
     {"THEMIS_RESOURCE_JOBS": "4"}, 5),
    ("http-keepalive-1", ["http-roundtrips", "--requests", "400", "--connections", "1",
                          "--mode", "keepalive"], {"THEMIS_RESOURCE_JOBS": "4"}, 5),
    ("http-close-1", ["http-roundtrips", "--requests", "100", "--connections", "1",
                      "--mode", "close"], {"THEMIS_RESOURCE_JOBS": "4"}, 5),
    ("http-keepalive-4", ["http-roundtrips", "--requests", "100", "--connections", "4",
                          "--mode", "keepalive"], {"THEMIS_RESOURCE_JOBS": "4"}, 5),
    ("http-close-4", ["http-roundtrips", "--requests", "25", "--connections", "4",
                      "--mode", "close"], {"THEMIS_RESOURCE_JOBS": "4"}, 5),
    ("http-tls-keepalive-1", ["http-roundtrips", "--requests", "200", "--connections", "1",
                              "--mode", "keepalive", "--tls"],
     {"THEMIS_RESOURCE_JOBS": "4"}, 5),
    ("http-tls-close-1", ["http-roundtrips", "--requests", "50", "--connections", "1",
                          "--mode", "close", "--tls"], {"THEMIS_RESOURCE_JOBS": "4"}, 5),
    ("worker-blocking", ["worker-blocking", "--blockers", "4"],
     {"THEMIS_RESOURCE_JOBS": "4", "THEMIS_RESOURCE_MAX_TASKS": "64"}, 3),
    ("tls-rotate", ["tls-rotate"], {"THEMIS_RESOURCE_JOBS": "4"}, 1),
]


@dataclass
class Measured:
    returncode: int
    stdout: str
    stderr: str
    wall_seconds: float
    max_rss_bytes: int
    user_seconds: float
    system_seconds: float


def run_measured(argv: list[str], env: dict[str, str] | None = None,
                 timeout: float = 120.0) -> Measured:
    child_env = os.environ.copy()
    child_env.update(env or {})
    with tempfile.TemporaryFile() as out_file, tempfile.TemporaryFile() as err_file:
        process = subprocess.Popen(
            argv,
            cwd=str(ROOT),
            stdin=subprocess.DEVNULL,
            stdout=out_file,
            stderr=err_file,
            env=child_env,
            start_new_session=True,
        )
        started = time.monotonic()
        status = None
        usage = None
        while True:
            try:
                done, raw_status, raw_usage = os.wait4(process.pid, os.WNOHANG)
            except ChildProcessError:
                done, raw_status, raw_usage = process.pid, 0, None
            if done:
                status = raw_status
                usage = raw_usage
                break
            if time.monotonic() - started > timeout:
                try:
                    os.killpg(process.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
                try:
                    os.wait4(process.pid, 0)
                except ChildProcessError:
                    pass
                raise TimeoutError("workload timed out: %s" % " ".join(argv))
            time.sleep(0.002)
        elapsed = time.monotonic() - started
        if os.WIFEXITED(status):
            code = os.WEXITSTATUS(status)
        elif os.WIFSIGNALED(status):
            code = -os.WTERMSIG(status)
        else:
            code = 1
        process.returncode = code
        out_file.seek(0)
        err_file.seek(0)
        stdout = out_file.read().decode("utf-8", errors="replace")
        stderr = err_file.read().decode("utf-8", errors="replace")
        max_rss = int(usage.ru_maxrss) if usage is not None else 0
        if sys.platform != "darwin":
            max_rss *= 1024
        return Measured(
            returncode=code,
            stdout=stdout,
            stderr=stderr,
            wall_seconds=elapsed,
            max_rss_bytes=max_rss,
            user_seconds=float(usage.ru_utime) if usage is not None else 0.0,
            system_seconds=float(usage.ru_stime) if usage is not None else 0.0,
        )


def parse_result(output: str) -> tuple[dict | None, str]:
    lines = [line.strip() for line in output.splitlines() if line.strip()]
    if not lines:
        return None, "no JSON result line on stdout"
    try:
        document = json.loads(lines[-1])
    except json.JSONDecodeError as error:
        return None, "invalid JSON result: %s" % error
    if not isinstance(document, dict) or "workload" not in document:
        return None, "result is not a workload JSON object"
    return document, ""


def validate_workload(name: str, document: dict) -> tuple[bool, str]:
    workload = document.get("workload")
    if name == "tls-rotate":
        ok = document.get("first", 0) > 0 and document.get("second") == -7
        return ok, "first=%s second=%s (expected >0, -7; resumed session must not bypass verification)" % (
            document.get("first"), document.get("second"))
    if workload == "tls_handshakes":
        ok = (document.get("errors") == 0
              and document.get("handshakes") == document.get("iterations"))
        return ok, "handshakes=%s/%s errors=%s" % (
            document.get("handshakes"), document.get("iterations"), document.get("errors"))
    if workload == "tls_roundtrips":
        expected_echo = document.get("chunk_size", 0) * document.get("roundtrips", 0)
        ok = (document.get("errors") == 0
              and document.get("completed") == document.get("roundtrips")
              and document.get("echoed") == expected_echo
              and document.get("bytes") == expected_echo * 2)
        return ok, "completed=%s/%s echoed=%s/%s bytes=%s/%s errors=%s" % (
            document.get("completed"), document.get("roundtrips"),
            document.get("echoed"), expected_echo,
            document.get("bytes"), expected_echo * 2, document.get("errors"))
    if workload == "http_roundtrips":
        expected = document.get("requests", 0) * document.get("connections", 0)
        server_expected = (document.get("connections", 0)
                           if document.get("mode") == "keepalive"
                           else expected)
        ok = (document.get("errors") == 0
              and document.get("completed") == expected
              and document.get("server_requests") == expected
              and document.get("server_connections") == server_expected)
        return ok, "completed=%s/%s server_requests=%s/%s server_connections=%s/%s errors=%s" % (
            document.get("completed"), expected,
            document.get("server_requests"), expected,
            document.get("server_connections"), server_expected,
            document.get("errors"))
    if workload == "worker_blocking":
        ok = (document.get("workers_started") == document.get("blockers")
              and document.get("blocked_running") == document.get("blockers")
              and document.get("blocked_completed") == 0
              and document.get("blocked_queued", 0) >= 1
              and document.get("probe_status") == 0)
        return ok, ("workers=%s blockers=%s running=%s blocked_completed=%s blocked_queued=%s probe_status=%s") % (
            document.get("workers_started"), document.get("blockers"),
            document.get("blocked_running"), document.get("blocked_completed"),
            document.get("blocked_queued"), document.get("probe_status"))
    return False, "unknown workload result %r" % workload


def median(values: list[float]) -> float:
    return statistics.median(values) if values else 0.0


def run_workloads(bench: Path) -> tuple[dict, list[dict]]:
    measurements: dict[str, dict] = {}
    checks: list[dict] = []
    for name, argv, env, repeats in WORKLOADS:
        samples: list[dict] = []
        failures: list[str] = []
        for _ in range(repeats):
            measured = run_measured([str(bench)] + argv, env=env)
            document, error = parse_result(measured.stdout)
            if measured.returncode != 0 or document is None:
                failures.append("exit=%s %s %s" % (
                    measured.returncode, error, measured.stderr.strip()[:160]))
                continue
            ok, detail = validate_workload(name, document)
            if not ok:
                failures.append(detail)
                continue
            samples.append({
                "wall_seconds": round(measured.wall_seconds, 6),
                "max_rss_bytes": measured.max_rss_bytes,
                "result": document,
            })
        checks.append({
            "name": "workload-" + name,
            "ok": not failures and len(samples) == repeats,
            "detail": ("%d/%d valid samples; %s" % (
                len(samples), repeats, validate_workload(name, samples[0]["result"])[1]
                if samples else failures[0] if failures else "no samples")),
        })
        if not samples:
            measurements[name] = {"invalid": True, "failures": failures}
            continue
        walls = [sample["wall_seconds"] for sample in samples]
        results = [sample["result"] for sample in samples]
        entry: dict = {
            "samples_seconds": walls,
            "median_seconds": round(median(walls), 6),
            "peak_rss_bytes": max(sample["max_rss_bytes"] for sample in samples),
            "result": results[0],
        }
        workload = results[0].get("workload")
        if workload == "http_roundtrips":
            total = results[0]["requests"] * results[0]["connections"]
            entry["median_requests_per_second"] = round(total / median(walls), 1) if median(walls) else 0
        elif workload == "worker_blocking":
            entry["baseline_cpu_task_us"] = round(median(
                [float(result["baseline_us"]) for result in results]), 1)
            entry["unblocked_cpu_task_us"] = round(median(
                [float(result["unblocked_us"]) for result in results]), 1)
            entry["probe_window_ms"] = results[0].get("probe_window_ms", 0)
        elif workload == "tls_handshakes":
            entry["median_handshakes_per_second"] = round(
                results[0]["iterations"] / median(walls), 1) if median(walls) else 0
        elif workload == "tls_roundtrips":
            entry["median_roundtrips_per_second"] = round(
                results[0]["roundtrips"] / median(walls), 1) if median(walls) else 0
        for key in ("p50_us", "p99_us"):
            if key in results[0]:
                entry["median_" + key] = round(median(
                    [float(result[key]) for result in results]), 1)
        measurements[name] = entry
    return measurements, checks


def compare(baseline: dict, current: dict) -> dict:
    comparison: dict = {}
    for name, current_entry in current.items():
        baseline_entry = baseline.get(name)
        if not baseline_entry or current_entry.get("invalid") or baseline_entry.get("invalid"):
            continue
        base_wall = baseline_entry.get("median_seconds", 0)
        cur_wall = current_entry.get("median_seconds", 0)
        row = {
            "baseline_median_seconds": base_wall,
            "current_median_seconds": cur_wall,
            "wall_speedup": round(base_wall / cur_wall, 2) if cur_wall else 0,
        }
        for key in ("median_requests_per_second", "median_handshakes_per_second",
                    "median_roundtrips_per_second", "median_p50_us", "median_p99_us"):
            if key in baseline_entry and key in current_entry:
                row["baseline_" + key] = baseline_entry[key]
                row["current_" + key] = current_entry[key]
                if key.endswith("_per_second") and current_entry[key]:
                    row[key.replace("median_", "") + "_speedup"] = round(
                        current_entry[key] / baseline_entry[key], 2)
        comparison[name] = row
    return comparison


def write_markdown(result: dict) -> None:
    lines = [
        "# tests/stdlib/network-perf -- run results",
        "",
        "**Non-normative measurement snapshot.** Wall times, throughput and",
        "latency depend on this host, page cache and scheduler load; no pass/fail",
        "depends on a timing value. Deterministic checks assert counters, exit",
        "statuses and the TLS rotation refusal.",
        "",
        "## Source state",
        "",
        "- Repository HEAD: `%s`" % result["revision"],
        "- Working tree dirty at measurement: `%s` (%d changed paths)" % (
            result["dirty"], result["dirty_paths"]),
        "- Host: %s" % result["host"],
        "- Date (UTC): %s" % result["date"],
        "",
        "## Replay",
        "",
        "```",
        "python3 tests/stdlib/network-perf/run_network_perf_suite.py --baseline-bin <baseline-network-bench>",
        "```",
        "",
        "## Checks",
        "",
        "| Check | Result | Detail |",
        "|---|---|---|",
    ]
    for check in result["checks"]:
        lines.append("| `%s` | %s | %s |" % (
            check["name"], "PASS" if check["ok"] else "FAIL", check["detail"]))
    lines += [
        "",
        "## Measurements (medians; non-normative)",
        "",
        "| Workload | Median s | Throughput/s | p50 us | p99 us |",
        "|---|---:|---:|---:|---:|",
    ]
    for name, entry in result["measurements"].items():
        if entry.get("invalid"):
            lines.append("| `%s` | invalid | - | - | - |" % name)
            continue
        rate = (entry.get("median_requests_per_second")
                or entry.get("median_handshakes_per_second")
                or entry.get("median_roundtrips_per_second") or "-")
        lines.append("| `%s` | %.4f | %s | %s | %s |" % (
            name, entry["median_seconds"], rate,
            entry.get("median_p50_us", "-"), entry.get("median_p99_us", "-")))
    if result.get("comparison"):
        lines += [
            "",
            "## Baseline comparison (d119ac1 baseline binary; non-normative)",
            "",
            "| Workload | Baseline s | Current s | Wall speedup | p50 baseline -> current (us) |",
            "|---|---:|---:|---:|---|",
        ]
        for name, row in result["comparison"].items():
            p50 = "-"
            if "baseline_median_p50_us" in row:
                p50 = "%s -> %s" % (row["baseline_median_p50_us"], row["current_median_p50_us"])
            lines.append("| `%s` | %.4f | %.4f | %.2fx | %s |" % (
                name, row["baseline_median_seconds"], row["current_median_seconds"],
                row.get("wall_speedup", 0), p50))
    lines += [
        "",
        "## Notes",
        "",
        "- `tls-loopback-*` is an in-process loopback pair (server thread spawned by",
        "  `themis_rt_tls_loopback`); `tls-accept-1` uses a persistent listener plus",
        "  `tls_accept`/`tls_handshake`. Both remain blocking calls; the task pool",
        "  executes `connections` tasks up to the pinned 4 workers.",
        "- `http-*` runs real HTTP/1.1 request/response wire bytes over TCP (or TLS",
        "  with `--tls`). Keepalive reuses one connection for all requests; close",
        "  opens and closes a connection per request. The stdlib HTTP server serves",
        "  one request per connection, so its current behaviour is the `close` shape.",
        "- `worker-blocking` fills all 4 workers with blocking receives, submits one",
        "  CPU task, and observes that it stays queued (`blocked_completed == 0`)",
        "  until the sockets are unblocked.",
        "- `tls-rotate` is a security regression probe: the same endpoint serves the",
        "  trusted certificate, then an untrusted certificate. A resumed session must",
        "  not make the second verified handshake succeed. This is the reason the",
        "  SecureTransport session-reuse prototype is not enabled.",
        "",
    ]
    (HERE / "RESULTS.md").write_text("\n".join(lines))


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--no-build", action="store_true",
                        help="reuse the already-built release benchmark binary")
    parser.add_argument("--baseline-bin", type=Path,
                        help="optional baseline network-bench binary for before/after comparison")
    parser.add_argument("--write-baseline", action="store_true",
                        help="write BASELINE-before-task67.json from --baseline-bin measurements")
    parser.add_argument("--no-write", action="store_true",
                        help="do not rewrite RESULTS.json/RESULTS.md")
    args = parser.parse_args()

    if not args.no_build:
        build = subprocess.run(
            ["cargo", "build", "--release", "--manifest-path", str(FIXTURE_DIR / "Cargo.toml")],
            cwd=str(ROOT), capture_output=True, text=True)
        if build.returncode != 0:
            print(build.stderr[-2000:], file=sys.stderr)
            print("network-perf: fixture build failed", file=sys.stderr)
            return 2
    if not BENCH_BIN.exists():
        print("network-perf: missing benchmark binary %s" % BENCH_BIN, file=sys.stderr)
        return 2

    revision = subprocess.run(
        ["git", "rev-parse", "HEAD"], cwd=str(ROOT), capture_output=True, text=True,
        check=True).stdout.strip()
    tracked_outputs = (
        "tests/stdlib/network-perf/RESULTS.json",
        "tests/stdlib/network-perf/RESULTS.md",
        "tests/stdlib/network-perf/BASELINE-before-task67.json",
    )
    dirty_paths = []
    for line in subprocess.run(
            ["git", "status", "--porcelain"], cwd=str(ROOT), capture_output=True,
            text=True, check=True).stdout.splitlines():
        if not line.strip():
            continue
        path = line[3:].strip()
        if path in tracked_outputs:
            continue
        dirty_paths.append(line)
    measurements, checks = run_workloads(BENCH_BIN)
    result = {
        "schema": SCHEMA,
        "revision": revision,
        "dirty": bool(dirty_paths),
        "dirty_paths": len(dirty_paths),
        "host": "%s %s, %s CPUs, %s" % (
            platform.system(), platform.machine(), os.cpu_count(), platform.release()),
        "date": time.strftime("%Y-%m-%d", time.gmtime()),
        "checks": checks,
        "measurements": measurements,
        "status": "complete" if all(check["ok"] for check in checks) else "incomplete",
    }
    if args.baseline_bin:
        baseline_measurements, baseline_checks = run_workloads(args.baseline_bin.resolve())
        result["baseline"] = {
            "source_revision": "d119ac1",
            "measurements": baseline_measurements,
            "checks": baseline_checks,
        }
        result["comparison"] = compare(baseline_measurements, measurements)
        if args.write_baseline:
            baseline = {
                "schema": "themis.network_perf.baseline.v1",
                "source_revision": "d119ac1",
                "host": result["host"],
                "date": result["date"],
                "workloads": baseline_measurements,
            }
            (HERE / "BASELINE-before-task67.json").write_text(
                json.dumps(baseline, indent=2, sort_keys=True) + "\n")
        result["baseline"]["checks_passed"] = sum(
            1 for check in baseline_checks if check["ok"])
        result["baseline"]["checks_total"] = len(baseline_checks)

    for check in checks:
        print("%-34s %s  %s" % (check["name"], "PASS" if check["ok"] else "FAIL",
                                check["detail"]))
    for name, entry in measurements.items():
        if entry.get("invalid"):
            print("%-26s invalid" % name)
        else:
            print("%-26s median=%.4fs" % (name, entry["median_seconds"]))
    print("network-perf: status=%s checks=%d/%d" % (
        result["status"], sum(1 for check in checks if check["ok"]), len(checks)))
    if not args.no_write:
        (HERE / "RESULTS.json").write_text(
            json.dumps(result, indent=2, sort_keys=True) + "\n")
        write_markdown(result)
    return 0 if result["status"] == "complete" else 1


if __name__ == "__main__":
    sys.exit(main())
