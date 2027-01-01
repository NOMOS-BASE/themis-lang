#!/usr/bin/env python3
"""Run the tracked Themis Lang conformance suites.

The conformance suites live under ``tests/<area>/run_*.py``. This runner is the
release-gate entry point for them: it runs each suite sequentially from the
repository root, reports the exit status and a short summary, and exits nonzero
when any suite fails.

Usage:
    python3 scripts/run-conformance.py [--list] [--only AREA ...] [--skip AREA ...]

AREAs are directory names under ``tests/`` (for example ``native``, ``stdlib``
or ``tir``). Without ``--only`` every discovered suite runs; ``--skip`` removes
areas from that set. The script never edits a suite or its results files: each
suite runner owns its own ``RESULTS.md`` / ``RESULTS.json``.

The native and standard-library suites require macOS Apple Silicon ARM64 and the
pinned toolchain (Rust 1.101.0, Apple clang 21.0.0). All suites are offline.
"""

from __future__ import annotations

import argparse
import os
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TESTS = ROOT / "tests"


def discover() -> list[tuple[str, Path]]:
    suites: list[tuple[str, Path]] = []
    for path in sorted(TESTS.glob("*/run_*.py")) + sorted(TESTS.glob("*/run_conformance.py")):
        # Avoid a duplicate if a suite ever ships both naming patterns.
        if any(path == existing for _, existing in suites):
            continue
        area = path.parent.name
        suites.append((area, path))
    return suites


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--list", action="store_true", help="print the discovered suites and exit")
    parser.add_argument("--only", action="append", default=[], metavar="AREA", help="run only this area (repeatable)")
    parser.add_argument("--skip", action="append", default=[], metavar="AREA", help="skip this area (repeatable)")
    args = parser.parse_args(argv)

    suites = discover()
    if not suites:
        print("no conformance suites found under tests/", file=sys.stderr)
        return 2
    available = {area for area, _ in suites}
    for area in args.only + args.skip:
        if area not in available:
            print(f"unknown suite area {area!r}; available: {', '.join(sorted(available))}", file=sys.stderr)
            return 2
    selected = [
        (area, path)
        for area, path in suites
        if (not args.only or area in args.only) and area not in args.skip
    ]
    if args.list:
        for area, path in selected:
            print(f"{area}\t{path.relative_to(ROOT)}")
        return 0
    if not selected:
        print("no suites selected", file=sys.stderr)
        return 2

    failed: list[str] = []
    started = time.monotonic()
    for area, path in selected:
        print(f"== {area}: python3 {path.relative_to(ROOT)}", flush=True)
        suite_started = time.monotonic()
        proc = subprocess.run([sys.executable, str(path)], cwd=str(ROOT))
        elapsed = time.monotonic() - suite_started
        if proc.returncode == 0:
            print(f"-- {area}: PASS ({elapsed:.1f}s)", flush=True)
        else:
            failed.append(area)
            print(f"-- {area}: FAIL exit={proc.returncode} ({elapsed:.1f}s)", flush=True)

    total = time.monotonic() - started
    passed = len(selected) - len(failed)
    print(f"CONFORMANCE SUMMARY: {passed}/{len(selected)} suites passed, {len(failed)} failed, {total:.1f}s")
    if failed:
        print("FAILED: " + ", ".join(failed), file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
