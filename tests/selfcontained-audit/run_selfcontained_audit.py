#!/usr/bin/env python3
"""Suite entry point for the independent self-containment audit toolkit.

The implementation lives in `scripts/audit-selfcontained.py` so that the audit
can be run directly from the repository root. This wrapper exists so the
repository's test-suite convention (`python3 tests/.../run_*.py`) also works.
It adds no logic of its own.
"""

from __future__ import annotations

import runpy
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "scripts" / "audit-selfcontained.py"


def main() -> int:
    if not SCRIPT.is_file():
        print("selfcontained audit: missing %s" % SCRIPT, file=sys.stderr)
        return 2
    runpy.run_path(str(SCRIPT), run_name="__main__")
    return 0


if __name__ == "__main__":
    sys.exit(main())
