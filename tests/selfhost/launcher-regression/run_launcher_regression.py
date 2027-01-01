#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Regression tests for selfhost/launcher.c flag and --check handling.

The real launcher links the Themis-authored compiler.  These tests link the
same launcher.c against tiny C stubs for the compiler entry points so they can
run in seconds without a bootstrap build.  They pin three contracts:

1. `--json --check` treats the compiler output as a length-bounded Text.  A
   non-NUL-terminated buffer whose trailing bytes (outside `len`) contain
   `"ok":true` must still be treated as a failed check (exit 1), and a genuine
   in-bounds `"ok":true` must return exit 0.
2. A numeric `--memory-limit` after `--memory-limit auto` clears the auto flag
   (last value wins) and exports THEMIS_RESOURCE_MEMORY_LIMIT_BYTES.
3. `--memory-limit auto` after a numeric value unsets the budget variable.

Usage: python3 tests/selfhost/launcher-regression/run_launcher_regression.py
"""

from __future__ import annotations

import os
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
LAUNCHER = ROOT / "selfhost" / "launcher.c"
CLANG = "/usr/bin/clang"
TARGET = "arm64-apple-macosx14.0.0"

STUB = r'''
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

struct text { const char *ptr; long len; };

/* A deliberately non-NUL-terminated result buffer: OK_TAIL follows the
 * reported length so an unbounded strstr() would falsely see it. */
static char g_result[1024];

struct text themis_selfhost_x2ecompiler__check_x5fprogram(const char *src, long len, long heap) {
  (void)heap;
  const char *mem = getenv("THEMIS_RESOURCE_MEMORY_LIMIT_BYTES");
  if (!mem) mem = "unset";
  int is_oob = 0, is_true = 0;
  const char *p = "OOB_CASE";
  long n = (long)strlen(p);
  for (long i = 0; i + n <= len; i++) if (memcmp(src + i, p, (size_t)n) == 0) is_oob = 1;
  p = "TRUE_CASE";
  n = (long)strlen(p);
  for (long i = 0; i + n <= len; i++) if (memcmp(src + i, p, (size_t)n) == 0) is_true = 1;
  if (is_oob) {
    /* Reported length covers only the false envelope; the tail is outside. */
    memcpy(g_result, "{\"ok\":false}\"ok\":true", 22);
    struct text t = { g_result, 12 };
    return t;
  }
  int written;
  if (is_true) {
    written = snprintf(g_result, sizeof(g_result), "{\"ok\":true,\"mem\":\"%s\"}", mem);
  } else {
    written = snprintf(g_result, sizeof(g_result), "{\"ok\":false,\"mem\":\"%s\"}", mem);
  }
  struct text t = { g_result, (long)written };
  return t;
}

struct text themis_selfhost_x2ecompiler__compile_x5fprogram(const char *src, long len, long heap, long a, long b, long c, long d) {
  (void)src; (void)len; (void)heap; (void)a; (void)b; (void)c; (void)d;
  struct text t = { 0, 0 };
  return t;
}

long themis_rt_output_open_path(const char *path, long len) { (void)path; (void)len; return 0; }
int themis_rt_output_close(long handle) { (void)handle; return 0; }
'''


def run_case(exe: Path, source_text: str, extra_args: list[str]) -> tuple[int, str]:
    with tempfile.TemporaryDirectory() as td:
        src = Path(td) / "case.themis"
        src.write_text(source_text, encoding="utf-8")
        proc = subprocess.run(
            [str(exe), "--json", "--check", *extra_args, str(src)],
            capture_output=True,
            text=True,
            timeout=30,
        )
        return proc.returncode, proc.stdout


def main() -> int:
    failures: list[str] = []
    with tempfile.TemporaryDirectory() as td:
        stub = Path(td) / "stub.c"
        stub.write_text(STUB, encoding="utf-8")
        exe = Path(td) / "launcher_mock"
        build = subprocess.run(
            [CLANG, "-target", TARGET, "-O0", str(LAUNCHER), str(stub), "-o", str(exe)],
            capture_output=True,
            text=True,
            timeout=120,
        )
        if build.returncode != 0:
            print("FAIL build launcher regression harness:\n" + build.stderr[-1000:])
            return 1

        # 1. Genuine in-bounds true must pass.
        rc, out = run_case(exe, "// TRUE_CASE\n", [])
        if rc != 0 or '"ok":true' not in out:
            failures.append("true check: expected exit 0 with ok:true, got exit=%d out=%r" % (rc, out))

        # 2. False envelope with an out-of-bounds ok:true tail must fail.  The
        # old unbounded strstr() returned exit 0 here.
        rc, out = run_case(exe, "// OOB_CASE\n", [])
        if rc == 0:
            failures.append("bounded false check: expected nonzero exit, got 0 out=%r" % out)

        # 3. Plain false must fail.
        rc, out = run_case(exe, "// FALSE_CASE\n", [])
        if rc == 0:
            failures.append("false check: expected nonzero exit, got 0 out=%r" % out)

        # 4. Last --memory-limit wins: numeric after auto must export bytes.
        rc, out = run_case(exe, "// TRUE_CASE\n", ["--memory-limit", "auto", "--memory-limit", "32"])
        want = "33554432"
        if rc != 0 or ('"mem":"%s"' % want) not in out:
            failures.append("last numeric memory-limit: expected mem=%s exit 0, got exit=%d out=%r" % (want, rc, out))

        # 5. auto after numeric must unset the exported budget.
        rc, out = run_case(exe, "// TRUE_CASE\n", ["--memory-limit", "64", "--memory-limit", "auto"])
        if rc != 0 or '"mem":"unset"' not in out:
            failures.append("last auto memory-limit: expected mem=unset exit 0, got exit=%d out=%r" % (rc, out))

    if failures:
        for f in failures:
            print("FAIL " + f)
        print("launcher regression: FAIL (%d failures)" % len(failures))
        return 1
    print("launcher regression: PASS (5 checks: true, bounded-false, false, numeric-after-auto, auto-after-numeric)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
