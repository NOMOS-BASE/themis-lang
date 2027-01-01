#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Measure the themis-dist executable-bridge spawn floor and dispatch latency.

This is a measurement helper, not a conformance case. It starts one real
themis-dist node with a single `exec` export pointing at a tiny Themis-built
executable (falling back to a tiny shell probe when `themis-build` is not
available), then records:

1. the direct OS spawn floor for the same tiny executable from this Python
   harness (subprocess spawn + wait, no themis-dist node or poll loop); and
2. the round-trip latency of `POST /v1/dispatch` for that immediate-exit
   export, including HTTP, node spawn, the try_wait poll and reaping.

Both phases are run with the same repeats and warmup against whichever
`--binary` is supplied, so a baseline binary and the adaptive-poll binary can be
compared on the same host. Timings are single-host snapshots; run the helper
before and after a change and use the medians. The script prints JSON and can
append it with `--json PATH`.

Example:

    python3 tests/distributed/measure_exec_bridge.py \
        --binary compiler/target/release/themis-dist --label adaptive

Use `--tiny-exe` to reuse one built probe for both baseline and candidate runs.
"""

from __future__ import annotations

import argparse
import json
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from urllib.parse import urlparse

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
sys.path.insert(0, str(HERE))

import run_distributed_suite as suite  # noqa: E402

TINY_PROGRAM = """module perf_min id "dist.exec.tiny" generation 1 aliasing tree_borrows do
  export version 1 fn themis_main () -> Int effects none do
    ret 0
  end
end
"""


def percentile(samples: list[float], fraction: float) -> float:
    ordered = sorted(samples)
    if not ordered:
        return 0.0
    position = (len(ordered) - 1) * fraction
    lower = int(position)
    upper = min(lower + 1, len(ordered) - 1)
    weight = position - lower
    return ordered[lower] * (1.0 - weight) + ordered[upper] * weight


def summarize(samples: list[float]) -> dict:
    return {
        "count": len(samples),
        "median_ms": round(statistics.median(samples), 4),
        "min_ms": round(min(samples), 4),
        "p95_ms": round(percentile(samples, 0.95), 4),
        "max_ms": round(max(samples), 4),
        "mean_ms": round(statistics.mean(samples), 4),
    }


def build_tiny_exe(workdir: Path, themis_build: Path | None) -> tuple[Path, str]:
    if themis_build is not None and themis_build.exists():
        src_dir = workdir / "tiny"
        src_dir.mkdir(parents=True, exist_ok=True)
        source = src_dir / "tiny.themis"
        source.write_text(TINY_PROGRAM, encoding="ascii")
        out = workdir / "tiny-app"
        rc, _out, _err = suite.run(
            [themis_build, source, "-o", out, "--source-root", src_dir],
            cwd=workdir,
            timeout=180,
        )
        if rc == 0 and out.exists():
            return out, "themis-build executable (ret 0)"
    fallback = workdir / "tiny-fallback.sh"
    fallback.write_text("#!/bin/sh\nexit 0\n", encoding="ascii")
    fallback.chmod(0o755)
    return fallback, "fallback shell probe (themis-build unavailable)"


def tiny_config(tiny_exe: Path) -> dict:
    return {
        "schema_version": "1.0",
        "record_kind": "dist_node_config",
        "node_id": "node-exec-bench",
        "allowed_callers": ["cli"],
        "exports": [
            {
                "name": "exec.tiny",
                "module_id": "fixture.exec",
                "generation": "fixture.exec@g1",
                "kind": "exec",
                "params": [],
                "policy": {"class": "process_control", "rights": ["call"], "audit": True},
                "executable": str(tiny_exe),
            }
        ],
        "capabilities": [
            {
                "caller_id": "cli",
                "token": "cap-root-proc",
                "class": "process_control",
                "rights": ["call"],
                "parent": None,
                "audit": True,
            }
        ],
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--binary", default=str(ROOT / "compiler" / "target" / "release" / "themis-dist"),
                        help="themis-dist binary to measure (default: release build)")
    parser.add_argument("--themis-build", default=str(ROOT / "compiler" / "target" / "release" / "themis-build"),
                        help="themis-build binary used to produce the tiny probe")
    parser.add_argument("--tiny-exe", default="",
                        help="reuse an existing tiny executable instead of building one")
    parser.add_argument("--label", default="candidate", help="label printed in the JSON record")
    parser.add_argument("--repeats", type=int, default=40, help="timed samples per phase (default 40)")
    parser.add_argument("--warmup", type=int, default=5, help="untimed warmup samples per phase (default 5)")
    parser.add_argument("--json", default="", help="write the JSON result to this file")
    args = parser.parse_args()

    binary = Path(args.binary).resolve()
    if not binary.exists():
        raise SystemExit("FAIL: missing themis-dist binary %s" % binary)
    if args.repeats < 1:
        raise SystemExit("FAIL: --repeats must be at least 1")

    workdir = Path(tempfile.mkdtemp(prefix="themis-exec-bench-"))
    node = None
    try:
        if args.tiny_exe:
            tiny_exe = Path(args.tiny_exe).resolve()
            if not tiny_exe.exists():
                raise SystemExit("FAIL: missing --tiny-exe %s" % tiny_exe)
            probe_note = "supplied tiny executable"
        else:
            tiny_exe, probe_note = build_tiny_exe(workdir, Path(args.themis_build))
        config_path = workdir / "node.json"
        config_path.write_text(json.dumps(tiny_config(tiny_exe), sort_keys=True), encoding="ascii")
        node = suite.ServerProc(binary, [
            "serve", "--config", str(config_path), "--bind", "127.0.0.1:0",
            "--admin-token", "admin-token", "--drain-timeout-ms", "2000",
        ])
        url = node.wait_ready()
        port = urlparse(url).port
        if port is None:
            raise SystemExit("FAIL: node readiness URL has no port: %s" % url)

        # Warm up both phases without recording samples.
        for _ in range(args.warmup):
            subprocess.run(
                [str(tiny_exe)], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL, check=False,
            )
        for index in range(args.warmup):
            request = suite.dispatch_record(
                "bench-warm-%d" % index, "cli", "cap-root-proc", "exec.tiny", [], 5000,
            )
            status, record, _body = suite.post_json(port, "/v1/dispatch", request)
            if status != 200 or record.get("result") != 0:
                raise SystemExit("FAIL: warmup dispatch returned %d %r" % (status, record))

        spawn_samples: list[float] = []
        for _ in range(args.repeats):
            started = time.perf_counter_ns()
            proc = subprocess.run(
                [str(tiny_exe)], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL, check=False,
            )
            elapsed_ms = (time.perf_counter_ns() - started) / 1_000_000.0
            if proc.returncode != 0:
                raise SystemExit("FAIL: direct spawn exited %r" % proc.returncode)
            spawn_samples.append(elapsed_ms)

        dispatch_samples: list[float] = []
        for index in range(args.repeats):
            request = suite.dispatch_record(
                "bench-%d" % index, "cli", "cap-root-proc", "exec.tiny", [], 5000,
            )
            started = time.perf_counter_ns()
            status, record, _body = suite.post_json(port, "/v1/dispatch", request)
            elapsed_ms = (time.perf_counter_ns() - started) / 1_000_000.0
            if status != 200 or record.get("result") != 0:
                raise SystemExit("FAIL: dispatch %d returned %d %r" % (index, status, record))
            dispatch_samples.append(elapsed_ms)

        spawn_summary = summarize(spawn_samples)
        dispatch_summary = summarize(dispatch_samples)
        result = {
            "label": args.label,
            "binary": str(binary),
            "probe_note": probe_note,
            "tiny_exe": str(tiny_exe),
            "repeats": args.repeats,
            "warmup": args.warmup,
            "spawn_floor": spawn_summary,
            "dispatch": dispatch_summary,
            "dispatch_minus_spawn_median_ms": round(
                dispatch_summary["median_ms"] - spawn_summary["median_ms"], 4,
            ),
            "note": "Single-host snapshot. Direct spawn floor includes this Python harness; dispatch includes HTTP plus node spawn, adaptive try_wait poll and reaping.",
            "samples": {
                "spawn_floor_ms": [round(value, 4) for value in spawn_samples],
                "dispatch_ms": [round(value, 4) for value in dispatch_samples],
            },
        }
        print(json.dumps(result, indent=2, sort_keys=True))
        if args.json:
            output = Path(args.json)
            with output.open("a", encoding="ascii") as handle:
                handle.write(json.dumps(result, sort_keys=True) + "\n")
            print("JSON appended to %s" % output, file=sys.stderr)

        try:
            rc, _out, _err = suite.run(
                [binary, "shutdown", "--node", url, "--admin-token", "admin-token"],
                timeout=10,
            )
            if rc == 0:
                try:
                    node.proc.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    node.stop()
            else:
                node.stop()
        except Exception:  # noqa: BLE001
            node.stop()
        return 0
    finally:
        if node is not None and node.proc.poll() is None:
            node.stop()
        shutil.rmtree(workdir, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
