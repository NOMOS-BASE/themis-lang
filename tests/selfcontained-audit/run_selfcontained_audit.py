#!/usr/bin/env python3
"""Suite entry point for the independent self-containment audit toolkit.

The implementation lives in `scripts/audit-selfcontained.py` so that the audit
can be run directly from the repository root. This wrapper exists so the
repository's test-suite convention (`python3 tests/.../run_*.py`) also works and
so `scripts/run-conformance.py` can run this area without arguments.

With no arguments the wrapper runs the toolkit's `self-test` and exits with its
status. This is the green default used by the conformance runner. Explicit
subcommands (`self-test`, `audit`, `scan`, `compile-run`) are forwarded to the
implementation unchanged.

Prototype artifacts are not audited in the no-argument default: generated
artifact locations are not stable repository state. Audit them explicitly with
`audit --artifact <path>` or through the selfhost backend subset suite.
"""

from __future__ import annotations

import runpy
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "scripts" / "audit-selfcontained.py"


def _run_script(argv: list) -> int:
    """Run the implementation with `argv` and return its process status."""
    old_argv = sys.argv
    sys.argv = [str(SCRIPT)] + list(argv)
    try:
        runpy.run_path(str(SCRIPT), run_name="__main__")
        return 0
    except SystemExit as exc:
        code = exc.code
        if code is None:
            return 0
        if isinstance(code, int):
            return code
        print(str(code), file=sys.stderr)
        return 1
    finally:
        sys.argv = old_argv


def main() -> int:
    if not SCRIPT.is_file():
        print("selfcontained audit: missing %s" % SCRIPT, file=sys.stderr)
        return 2
    argv = sys.argv[1:]
    if not argv:
        # Meaningful green default for run-conformance.py and direct invocation.
        return _run_script(["self-test"])
    return _run_script(argv)


if __name__ == "__main__":
    sys.exit(main())
