#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Targeted conformance runner for the runtime task scheduler.

Builds and runs the host-runtime scheduler unit tests and the task/scheduler
integration targets. It does not run the full stdlib/effects/detached/
runtime-evolution/native gates; those are listed in README.md and must stay
green under their own runners when the memory constraint permits.

Python 3 standard library only. Exits 0 only when every command passes.
"""

from __future__ import annotations

import argparse
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
MANIFEST = ROOT / "compiler" / "Cargo.toml"
RESULT_RE = re.compile(r"test result: (\w+)\. (\d+) passed; (\d+) failed; (\d+) ignored")

COMMANDS = [
    ("scheduler unit tests", ["--lib", "scheduler::tests", "--", "--test-threads=1"]),
    ("host-runtime task tests", ["--test", "host_runtime", "task", "--", "--test-threads=1"]),
    ("scheduler global pool tests", ["--test", "scheduler_global", "--", "--test-threads=1"]),
    ("scheduler argv flag tests", ["--test", "scheduler_flags"]),
    ("scheduler environment tests", ["--test", "scheduler_env"]),
    ("CPU budget/rate and task/thread limit tests", ["--test", "resource_limits", "--", "--test-threads=1"]),
]


def find_cargo() -> str:
    found = shutil.which("cargo")
    if found:
        return found
    home = Path.home() / ".cargo" / "bin" / "cargo"
    return str(home) if home.exists() else "cargo"


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--no-build", action="store_true", help="accepted for compatibility; cargo still checks freshness")
    parser.parse_args()
    cargo = find_cargo()
    failures = 0
    for label, args in COMMANDS:
        cmd = [cargo, "test", "--manifest-path", str(MANIFEST), "-p", "themis-host-runtime"] + args
        proc = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True)
        output = proc.stdout + proc.stderr
        match = RESULT_RE.search(output)
        if proc.returncode == 0 and match and int(match.group(3)) == 0:
            print(f"PASS {label}: {match.group(0)}")
        else:
            failures += 1
            print(f"FAIL {label}: rc={proc.returncode}")
            tail = "\n".join(output.strip().splitlines()[-25:])
            print(tail)
        if proc.returncode == 0 and match is None:
            print(f"  (no test result line for {label})")
    if failures:
        print(f"FAILED {failures} of {len(COMMANDS)} scheduler commands")
        return 1
    print(f"ALL {len(COMMANDS)} SCHEDULER COMMANDS PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
