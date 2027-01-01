#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Self-hosted compiler full-language corpus runner (extension of SB-0.1).

Builds the Themis-authored compiler in `selfhost/compiler.themis` through the
stage0 -> stage1 -> stage2 -> stage3 bootstrap and compiles the R1/R2/R3/R4/R5 corpus in
`tests/selfhost/corpus/`:

  * executable programs (`themis_main () -> Int`) are built by stage0 and by
    stage1/stage2 from their emitted TIR, run, and their exit statuses must
    equal the declared value;
  * library programs (`export version 1 fn <name> (allocator heap: Allocator)`)
    are built as objects by stage0 and by stage1/stage2 from TIR, linked with a
    generated C driver that calls the export with the default heap handle 0,
    and run with the same exit-status comparison;
  * every selfhost TIR artifact is canonical JSON, passes `tir-check --document`
    and is byte-identical between stage1 and stage2;
  * the compiler self-compiles: stage1 and stage2 TIR for
    `selfhost/compiler.themis` are byte-identical, and the stage2 and stage3
    objects (stage3 built from stage2's TIR) are byte-identical;
  * every negative program in `tests/selfhost/corpus/negative/` is rejected by
    stage1 with a bootstrap `ERROR:` diagnostic, no output file, and is also
    rejected by the stage0 checker.

The runner is deterministic by default: tracked RESULTS.json/RESULTS.md contain
no timestamps or elapsed times (elapsed is printed to stdout only). Host paths
are sanitised to `$WORK`, `.` and `$HOME` in recorded commands. Only the Python
standard library is used.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
SELFHOST_SOURCE = "selfhost/compiler.themis"
LAUNCHER_C = "selfhost/launcher.c"
HOST_RUNTIME_SRC = "compiler/crates/host-runtime/src/lib.rs"
CLANG = "/usr/bin/clang"
TARGET = "arm64-apple-macosx14.0.0"
BOOTSTRAP_RECURSION_BUDGET = 4000000
HOST_BINDINGS = "std/host-bindings.json"
TIMEOUT = 600
REPORT_RE = re.compile(r"selfhost-launcher: peak_rss_bytes=(\d+) elapsed_seconds=([0-9.]+)")


def strip_launcher_report(stderr):
    return "\n".join(
        line for line in (stderr or "").splitlines()
        if not line.startswith("selfhost-launcher: peak_rss_bytes=")
    )

CORPUS = [
    {"path": "tests/selfhost/corpus/result_ok_err.themis", "kind": "exe", "expected_exit": 43},
    {"path": "tests/selfhost/corpus/enums.themis", "kind": "exe", "expected_exit": 44},
    {"path": "tests/selfhost/corpus/patterns_themis.themis", "kind": "exe", "expected_exit": 35},
    {"path": "tests/selfhost/corpus/patterns_catchall.themis", "kind": "exe", "expected_exit": 42},
    {"path": "tests/selfhost/corpus/float_arith.themis", "kind": "exe", "expected_exit": 42},
    {"path": "tests/selfhost/corpus/option_general.themis", "kind": "exe", "expected_exit": 42},
    {"path": "tests/selfhost/corpus/bytes_lib.themis", "kind": "lib", "export_name": "probe", "expected_exit": 42},
    # R2 extension
    {"path": "tests/selfhost/corpus/field_assign.themis", "kind": "exe", "expected_exit": 13},
    {"path": "tests/selfhost/corpus/const_eval.themis", "kind": "exe", "expected_exit": 42},
    {"path": "tests/selfhost/corpus/panic_expr.themis", "kind": "exe", "expected_exit": 42},
    {"path": "tests/selfhost/corpus/effects_clock.themis", "kind": "exe", "expected_exit": 42},
    {"path": "tests/selfhost/corpus/arena_alloc_lib.themis", "kind": "lib", "export_name": "probe", "expected_exit": 42},
    {"path": "tests/selfhost/corpus/let_infer.themis", "kind": "exe", "expected_exit": 42},
    {"path": "tests/selfhost/corpus/tuple_array.themis", "kind": "exe", "expected_exit": 40},
    # R3 extension
    {"path": "tests/selfhost/corpus/capability_grant.themis", "kind": "exe", "expected_exit": 42},
    {"path": "tests/selfhost/corpus/conversion_identity.themis", "kind": "exe", "expected_exit": 42},
    {"path": "tests/selfhost/corpus/move_borrow_linear.themis", "kind": "exe", "expected_exit": 42},
    {"path": "tests/selfhost/corpus/atomic_ops.themis", "kind": "exe", "expected_exit": 42},
    {"path": "tests/selfhost/corpus/fn_values.themis", "kind": "exe", "expected_exit": 42},
    {"path": "tests/selfhost/corpus/scope_region.themis", "kind": "exe", "expected_exit": 42},
    {"path": "tests/selfhost/corpus/termination_clause.themis", "kind": "exe", "expected_exit": 42},
    # R4 extension (bounded)
    {"path": "tests/selfhost/corpus/export_const.themis", "kind": "exe", "expected_exit": 45},
    {"path": "tests/selfhost/corpus/low_level.themis", "kind": "exe", "expected_exit": 42},
    {"path": "tests/selfhost/corpus/dispatch_export.themis", "kind": "exe", "expected_exit": 42},
    {"path": "tests/selfhost/corpus/capability_runtime_lib.themis", "kind": "lib", "export_name": "probe", "expected_exit": 42, "driver": "capability"},
    {"path": "tests/selfhost/corpus/capability_audit.themis", "kind": "exe", "expected_exit": 42},
    {"path": "tests/selfhost/corpus/composite_ret.themis", "kind": "exe", "expected_exit": 42},
    {"path": "tests/selfhost/corpus/branch_derive.themis", "kind": "exe", "expected_exit": 42},
    {"path": "tests/selfhost/corpus/scope_branch.themis", "kind": "exe", "expected_exit": 42},
    {"path": "tests/selfhost/corpus/dispatch_forward.themis", "kind": "exe", "expected_exit": 42},
    # R5 post-V1 IFC/refinement (secret/declassify/refine erase to i64 in TIR)
    {"path": "tests/selfhost/corpus/post_v1_ifc_refinement.themis", "kind": "exe", "expected_exit": 42},
]
NEGATIVE_DIR = "tests/selfhost/corpus/negative"
NEG_POSTV1_DIR = "tests/selfhost/corpus/negative_postv1"
TIR_ONLY = [
    {"path": "tests/selfhost/corpus/tir_only/straight_unused.themis", "tokens": ["capability_derive", "capability_revoke"]},
    {"path": "tests/selfhost/corpus/tir_only/load_unload.themis", "tokens": ["unsupported_construct", "load", "unload"]},
]


class Suite:
    def __init__(self, args):
        self.args = args
        self.work = Path(tempfile.mkdtemp(prefix="themis-selfhost-full-"))
        self.checks = []
        self.rows = []
        self.artifacts = {}
        self.commands = []
        self.negative = []
        self.negative_postv1 = []
        self.tir_only = []
        self.elapsed = 0.0
        self.stage_flags = []
        if getattr(args, "jobs", None):
            self.stage_flags.extend(["--jobs", args.jobs])
        if getattr(args, "memory_limit", None):
            self.stage_flags.extend(["--memory-limit", args.memory_limit])
        self._build_tools()

    # -- helpers ---------------------------------------------------------
    def _build_tools(self):
        def pick(name):
            override = getattr(self.args, name.replace("-", "_"), None)
            return Path(override) if override else ROOT / "compiler" / "target" / "release" / name
        self.lower = pick("themis-lower")
        self.build = pick("themis-build")
        self.tir_check = pick("tir-check")
        self.checker = pick("themis-check")

    def clean(self, text):
        text = str(text)
        text = text.replace(str(self.work), "$WORK")
        text = text.replace(str(ROOT), ".")
        home = str(Path.home())
        if home and home != "/":
            text = text.replace(home, "$HOME")
        return text

    def run(self, cmd, cwd=None, label=None, timeout=TIMEOUT, env=None):
        cmd = [str(c) for c in cmd]
        if label:
            self.commands.append(label + ": " + self.clean(" ".join(cmd)))
        try:
            return subprocess.run(cmd, cwd=str(cwd or ROOT), capture_output=True, text=True, timeout=timeout, env=env)
        except (OSError, subprocess.TimeoutExpired) as exc:
            class Failed:
                returncode = 127
                stdout = ""
                stderr = "cannot run command: %s" % exc
            return Failed()

    def check(self, name, ok, detail=""):
        self.checks.append({"name": name, "ok": bool(ok), "detail": str(detail)})
        print(("PASS " if ok else "FAIL ") + name + ((" :: " + str(detail)) if detail else ""))
        return bool(ok)

    def sha256_file(self, path):
        digest = hashlib.sha256()
        with open(path, "rb") as handle:
            for chunk in iter(lambda: handle.read(1 << 20), b""):
                digest.update(chunk)
        return digest.hexdigest()

    def patch_budget(self, src, dst):
        doc = json.loads(Path(src).read_text())
        metadata = doc["module"]["metadata"]
        metadata.setdefault("recursion_budget", {})["limit"] = BOOTSTRAP_RECURSION_BUDGET
        metadata["recursion_budget"]["source"] = "default"
        for entry in doc["module"].get("runtime_checks", []):
            if entry.get("check_kind") == "resource_quota":
                entry["condition"] = "call depth stays at or below %d nested frames" % BOOTSTRAP_RECURSION_BUDGET
        Path(dst).write_text(json.dumps(doc, sort_keys=True, separators=(",", ":")))
        return dst

    def tir_ok(self, path):
        proc = self.run([self.tir_check, "--document", path, "--json"])
        if proc.returncode != 0:
            return False, proc.stdout.strip()[:160]
        try:
            doc = json.loads(proc.stdout)
            return doc.get("ok") is True, "ok"
        except Exception:  # noqa: BLE001
            return False, proc.stdout.strip()[:160]

    def module_id(self, src):
        match = re.search(r'id\s+"([^"]+)"', Path(ROOT / src).read_text())
        return match.group(1) if match else ""

    def native_symbol(self, module_id, export_name):
        return (
            "themis_"
            + module_id.replace("_", "_x5f").replace(".", "_x2e")
            + "__"
            + export_name.replace("_", "_x5f")
        )

    def extract_module_metadata(self, obj):
        """Read the embedded themis.module_meta.v1 JSON bytes from a library object."""
        nm = subprocess.run(["/usr/bin/nm", "-n", str(obj)], capture_output=True, text=True).stdout
        addr = None
        for line in nm.splitlines():
            parts = line.split()
            if len(parts) >= 3 and "l_themis_meta_" in parts[2]:
                addr = int(parts[0], 16)
                break
        if addr is None:
            raise RuntimeError("module metadata symbol not found in %s" % obj)
        otool = subprocess.run(["/usr/bin/otool", "-l", str(obj)], capture_output=True, text=True).stdout
        sections = []
        cur = {}
        for line in otool.splitlines():
            line = line.strip()
            m = re.match(r"sectname (\S+)", line)
            if m:
                cur = {"name": m.group(1)}
            m = re.match(r"addr (0x[0-9a-f]+)", line)
            if m and cur:
                cur["addr"] = int(m.group(1), 16)
            m = re.match(r"size (0x[0-9a-f]+)", line)
            if m and cur:
                cur["size"] = int(m.group(1), 16)
            m = re.match(r"offset (\d+)", line)
            if m and cur:
                cur["off"] = int(m.group(1))
                sections.append(cur)
                cur = {}
        data = obj.read_bytes()
        start = None
        for sec in sections:
            if sec.get("addr", 0) <= addr < sec.get("addr", 0) + sec.get("size", 0):
                start = sec["off"] + (addr - sec["addr"])
                break
        if start is None:
            raise RuntimeError("module metadata section not found in %s" % obj)
        i = start
        depth = 0
        in_str = False
        esc = False
        while i < len(data):
            ch = chr(data[i])
            if in_str:
                if esc:
                    esc = False
                elif ch == "\\":
                    esc = True
                elif ch == '"':
                    in_str = False
            else:
                if ch == '"':
                    in_str = True
                elif ch == "{":
                    depth += 1
                elif ch == "}":
                    depth -= 1
                    if depth == 0:
                        i += 1
                        break
            i += 1
        return data[start:i]

    def link_lib_driver(self, obj, out, symbol, mode="int"):
        driver = self.work / (out.name + "_driver.c")
        if mode == "capability":
            meta = self.extract_module_metadata(obj)
            arr = ", ".join("0x%02x" % b for b in meta)
            text = (
                "#include <stdio.h>\n"
                "extern int themis_rt_init(long, long);\n"
                "extern int themis_rt_process_init(long, long);\n"
                "extern int themis_rt_fini(long);\n"
                "extern long themis_rt_capability_class(long);\n"
                "extern long %s(long heap);\n"
                "static const unsigned char themis_module_meta[] = {%s};\n"
                "int main(int argc, char **argv) {\n"
                "  if (themis_rt_init((long)themis_module_meta, (long)sizeof themis_module_meta) != 0) return 125;\n"
                "  if (themis_rt_process_init((long)argc, (long)argv) != 0) return 125;\n"
                "  long h = %s(0);\n"
                "  long cls = themis_rt_capability_class(h);\n"
                "  int rc = 42;\n"
                "  if (h == 0) rc = 7; else if (cls != 1) rc = 8;\n"
                "  themis_rt_fini(0);\n"
                "  return rc;\n"
                "}\n" % (symbol, arr, symbol)
            )
            driver.write_text(text)
        else:
            driver.write_text(
                "#include <stdio.h>\n"
                "extern long %s(long heap);\n"
                "int main(void) { long r = %s(0); return (int)(r & 255); }\n" % (symbol, symbol)
            )
        return self.run(
            [CLANG, "-target", TARGET, "-O0", driver, obj, self.archive, "-framework", "Security", "-framework", "CoreFoundation", "-o", out],
            label="link C driver " + out.name,
        )

    # -- bootstrap stages ------------------------------------------------
    def build_host_runtime(self):
        rustc = self.args.rustc
        if not rustc:
            candidate = Path.home() / ".cargo" / "bin" / "rustc"
            rustc = str(candidate) if candidate.exists() else "rustc"
        self.archive = self.work / "libthemis_host_runtime.a"
        proc = self.run(
            [rustc, "--crate-name", "themis_host_runtime", "--edition", "2021", "--crate-type", "staticlib", "-C", "opt-level=0", "-o", self.archive, ROOT / HOST_RUNTIME_SRC],
            label="host runtime archive",
        )
        self.check("host_runtime_archive_built", proc.returncode == 0 and self.archive.is_file(), proc.stderr.strip()[-300:])

    def link_stage(self, obj, out):
        proc = self.run(
            [CLANG, "-target", TARGET, "-O0", ROOT / LAUNCHER_C, obj, self.archive, "-framework", "Security", "-framework", "CoreFoundation", "-o", out],
            label="link launcher " + out.name,
        )
        return proc.returncode == 0 and out.is_file()

    def build_stage1(self):
        lowered = self.work / "stage1_lowered.tir.json"
        proc = self.run([self.lower, "--json", ROOT / SELFHOST_SOURCE], label="stage0 lower selfhost source")
        self.check("stage1_lowered_by_stage0", proc.returncode == 0 and proc.stdout.strip() != "", proc.stderr.strip()[-300:])
        lowered.write_text(proc.stdout)
        boot = self.patch_budget(lowered, self.work / "stage1_boot.tir.json")
        self.artifacts["stage1_lowered_tir"] = {"sha256": self.sha256_file(lowered), "size": lowered.stat().st_size}
        obj = self.work / "stage1.o"
        proc = self.run([self.build, "--lib", "--tir", boot, "-o", obj, "--source-root", ROOT, "--host-bindings", ROOT / HOST_BINDINGS], label="stage1 object")
        self.check("stage1_object_built", proc.returncode == 0 and obj.is_file(), proc.stderr.strip()[-300:])
        self.artifacts["stage1_object"] = {"sha256": self.sha256_file(obj)}
        stage1 = self.work / "stage1"
        self.check("stage1_linked", self.link_stage(obj, stage1), self.clean(stage1))
        return stage1

    def compile_stage(self, compiler, src, out, label, report=False):
        env = dict(os.environ)
        env["THEMIS_SELFHOST_TIMEOUT_SEC"] = str(TIMEOUT)
        if report:
            env["THEMIS_SELFHOST_REPORT"] = "1"
        proc = self.run([compiler] + self.stage_flags + [ROOT / src, out], label=label, env=env)
        if report:
            m = REPORT_RE.search(proc.stderr or "")
            if m:
                print("self_compile_memory label=%s peak_rss_bytes=%s elapsed_seconds=%s" % (label, m.group(1), m.group(2)))
            proc.stderr = strip_launcher_report(proc.stderr)
        if proc.returncode != 0:
            return proc, None
        try:
            return proc, json.loads(Path(out).read_text())
        except Exception:  # noqa: BLE001
            return proc, None

    # -- corpus ----------------------------------------------------------
    def build_and_run_stage0(self, row, tag, exe):
        src = row["path"]
        if row["kind"] == "exe":
            proc = self.run([self.build, ROOT / src, "-o", exe, "--source-root", ROOT], label="stage0 build " + src)
            if proc.returncode != 0 or not exe.is_file():
                return proc.returncode, proc.stderr.strip()[-200:]
            return self.run([exe]).returncode, ""
        obj = self.work / (tag + ".o")
        proc = self.run([self.build, "--lib", ROOT / src, "-o", obj, "--source-root", ROOT], label="stage0 library " + src)
        if proc.returncode != 0 or not obj.is_file():
            return proc.returncode, proc.stderr.strip()[-200:]
        symbol = self.native_symbol(self.module_id(src), row["export_name"])
        link = self.link_lib_driver(obj, exe, symbol, row.get("driver", "int"))
        if link.returncode != 0:
            return link.returncode, link.stderr.strip()[-200:]
        return self.run([exe]).returncode, ""

    def build_and_run_tir(self, row, tir, tag, exe):
        if row["kind"] == "exe":
            proc = self.run([self.build, "--tir", tir, "-o", exe, "--source-root", ROOT], label="TIR build " + tag)
            if proc.returncode != 0 or not exe.is_file():
                return proc.returncode, proc.stderr.strip()[-200:]
            return self.run([exe]).returncode, ""
        obj = self.work / (tag + ".o")
        proc = self.run([self.build, "--lib", "--tir", tir, "-o", obj, "--source-root", ROOT], label="TIR library build " + tag)
        if proc.returncode != 0 or not obj.is_file():
            return proc.returncode, proc.stderr.strip()[-200:]
        symbol = self.native_symbol(self.module_id(row["path"]), row["export_name"])
        link = self.link_lib_driver(obj, exe, symbol, row.get("driver", "int"))
        if link.returncode != 0:
            return link.returncode, link.stderr.strip()[-200:]
        return self.run([exe]).returncode, ""

    def run_corpus(self, stage1, stage2):
        for index, row in enumerate(CORPUS):
            src = row["path"]
            result = {"program": src, "kind": row["kind"], "expected_exit": row["expected_exit"]}
            prefix = "corpus_%d" % index

            def rec(name, ok, detail=""):
                result[name] = {"ok": bool(ok), "detail": str(detail)}
                self.check("%s :: %s" % (src, name), ok, detail)

            # stage0 reference: source -> native + TIR
            s0_tir = self.work / (prefix + "_stage0.tir.json")
            proc = self.run([self.lower, "--json", ROOT / src], label="stage0 lower " + src)
            if proc.returncode == 0 and proc.stdout.strip():
                s0_tir.write_text(proc.stdout)
            rec("stage0_lower", proc.returncode == 0, proc.stderr.strip()[-200:])
            ok0, detail0 = self.tir_ok(s0_tir) if s0_tir.is_file() else (False, "missing TIR")
            rec("stage0_tir_check", ok0, detail0)
            s0_exit, err0 = self.build_and_run_stage0(row, prefix + "_stage0", self.work / (prefix + "_stage0_exe"))
            rec("stage0_exit", s0_exit == row["expected_exit"], "exit=%r expected=%d %s" % (s0_exit, row["expected_exit"], err0))
            result["stage0_exit"] = s0_exit

            # stage1
            s1_tir = self.work / (prefix + "_stage1.tir.json")
            proc, doc1 = self.compile_stage(stage1, src, s1_tir, "stage1 compile " + src)
            rec("stage1_compile", proc.returncode == 0 and doc1 is not None, proc.stderr.strip()[-200:])
            ok1, detail1 = self.tir_ok(s1_tir) if s1_tir.is_file() else (False, "missing TIR")
            rec("stage1_tir_check", ok1, detail1)
            s1_exit, err1 = self.build_and_run_tir(row, s1_tir, prefix + "_stage1", self.work / (prefix + "_stage1_exe"))
            rec("stage1_exit", s1_exit == row["expected_exit"], "exit=%r expected=%d %s" % (s1_exit, row["expected_exit"], err1))
            result["stage1_exit"] = s1_exit
            result["stage1_tir_bytes"] = s1_tir.stat().st_size if s1_tir.is_file() else 0
            result["stage1_tir_sha256"] = self.sha256_file(s1_tir) if s1_tir.is_file() else ""

            # stage2: compile, byte-identical TIR, execute
            s2_tir = self.work / (prefix + "_stage2.tir.json")
            proc, doc2 = self.compile_stage(stage2, src, s2_tir, "stage2 compile " + src)
            rec("stage2_compile", proc.returncode == 0 and doc2 is not None, proc.stderr.strip()[-200:])
            same = s1_tir.is_file() and s2_tir.is_file() and s1_tir.read_bytes() == s2_tir.read_bytes()
            rec("stage1_stage2_tir_byte_identical", same)
            s2_exit, err2 = self.build_and_run_tir(row, s2_tir, prefix + "_stage2", self.work / (prefix + "_stage2_exe"))
            rec("stage2_exit", s2_exit == row["expected_exit"], "exit=%r expected=%d %s" % (s2_exit, row["expected_exit"], err2))
            result["stage2_exit"] = s2_exit
            self.rows.append(result)

    # -- self compile ----------------------------------------------------
    def run_self_compile(self, stage1, stage2, stage2_obj):
        self1 = self.work / "self_stage1.tir.json"
        proc, doc = self.compile_stage(stage1, SELFHOST_SOURCE, self1, "stage1 self compile", report=True)
        self.check("stage1_self_compile", proc.returncode == 0 and doc is not None, proc.stderr.strip()[-300:])
        ok, detail = self.tir_ok(self1) if self1.is_file() else (False, "missing TIR")
        self.check("stage1_self_tir_check", ok, detail)
        self.artifacts["stage1_self_tir"] = {"sha256": self.sha256_file(self1), "size": self1.stat().st_size}
        self2 = self.work / "self_stage2.tir.json"
        proc, doc = self.compile_stage(stage2, SELFHOST_SOURCE, self2, "stage2 self compile")
        self.check("stage2_self_compile", proc.returncode == 0 and doc is not None, proc.stderr.strip()[-300:])
        same = self1.is_file() and self2.is_file() and self1.read_bytes() == self2.read_bytes()
        self.check("stage1_stage2_self_tir_byte_identical", same)
        ok, detail = self.tir_ok(self2) if self2.is_file() else (False, "missing TIR")
        self.check("stage2_self_tir_check", ok, detail)
        self.artifacts["stage2_self_tir"] = {"sha256": self.sha256_file(self2), "size": self2.stat().st_size}
        if self2.is_file():
            boot3 = self.patch_budget(self2, self.work / "stage3_boot.tir.json")
            stage3_obj = self.work / "stage3.o"
            proc = self.run([self.build, "--lib", "--tir", boot3, "-o", stage3_obj, "--source-root", ROOT, "--host-bindings", ROOT / HOST_BINDINGS], label="stage3 object")
            built = proc.returncode == 0 and stage3_obj.is_file() and stage2_obj.is_file()
            self.check("stage2_stage3_object_byte_identical", built and self.sha256_file(stage3_obj) == self.sha256_file(stage2_obj), "stage2=%s stage3=%s" % (self.sha256_file(stage2_obj) if stage2_obj.is_file() else "?", self.sha256_file(stage3_obj) if stage3_obj.is_file() else "?"))
            if stage3_obj.is_file():
                self.artifacts["stage3_object"] = {"sha256": self.sha256_file(stage3_obj)}

    # -- negatives -------------------------------------------------------
    def run_negatives(self, stage1):
        for path in sorted((ROOT / NEGATIVE_DIR).glob("*.themis")):
            rel = str(path.relative_to(ROOT))
            out = self.work / ("neg_" + path.stem + ".tir.json")
            proc = self.run([stage1] + self.stage_flags + [ROOT / rel, out], label="stage1 negative " + rel)
            rejected = proc.returncode != 0 and not out.exists() and "ERROR:" in proc.stderr
            self.check("negative :: " + rel, rejected, "exit=%d output_exists=%s stderr=%s" % (proc.returncode, out.exists(), proc.stderr.strip()[-160:]))
            check_proc = self.run([self.checker, "--check", ROOT / rel])
            self.check("negative_stage0 :: " + rel, check_proc.returncode != 0, "stage0 check exit=%d" % check_proc.returncode)
            self.negative.append({"program": rel, "stage1_exit": proc.returncode, "output_exists": out.exists(), "stderr": proc.stderr.strip(), "stage0_check_exit": check_proc.returncode})

    def run_negatives_postv1(self, stage1):
        for path in sorted((ROOT / NEG_POSTV1_DIR).glob("*.themis")):
            rel = str(path.relative_to(ROOT))
            out = self.work / ("negpv1_" + path.stem + ".tir.json")
            proc = self.run([stage1] + self.stage_flags + [ROOT / rel, out], label="stage1 postv1 negative " + rel)
            rejected = proc.returncode != 0 and not out.exists() and "ERROR:" in proc.stderr
            self.check("negative_postv1 :: " + rel, rejected, "exit=%d output_exists=%s stderr=%s" % (proc.returncode, out.exists(), proc.stderr.strip()[-160:]))
            # stage0 themis-check accepts post-V1 syntax at check time; the stage0
            # lowerer is the reference oracle for constructs with no V1 TIR form.
            lower = self.run([self.lower, "--json", ROOT / rel], label="stage0 lower postv1 " + rel)
            self.check("negative_postv1_stage0_lower :: " + rel, lower.returncode != 0, "stage0 lower exit=%d" % lower.returncode)
            self.negative_postv1.append({"program": rel, "stage1_exit": proc.returncode, "output_exists": out.exists(), "stderr": proc.stderr.strip(), "stage0_lower_exit": lower.returncode, "stage0_check_accepts": True})

    def run_tir_only(self, stage1):
        for row in TIR_ONLY:
            src = row["path"]
            out = self.work / ("tir_only_" + Path(src).stem + ".tir.json")
            proc, doc = self.compile_stage(stage1, src, out, "stage1 TIR-only compile " + src)
            self.check("tir_only :: " + src + " :: stage1_compile", proc.returncode == 0 and doc is not None, proc.stderr.strip()[-160:])
            ok, detail = self.tir_ok(out) if out.is_file() else (False, "missing TIR")
            self.check("tir_only :: " + src + " :: tir_check", ok, detail)
            text = out.read_text() if out.is_file() else ""
            missing = [tok for tok in row["tokens"] if tok not in text]
            self.check("tir_only :: " + src + " :: expected_tokens", not missing, "missing=%s" % missing)
            self.tir_only.append({"program": src, "tokens": row["tokens"], "stage1_tir_bytes": out.stat().st_size if out.is_file() else 0})

    # -- main ------------------------------------------------------------
    def run_all(self):
        started = time.time()
        missing = [p.name for p in (self.lower, self.build, self.tir_check, self.checker) if not p.is_file()]
        self.check("toolchain_binaries_present", not missing, "missing: %s" % ", ".join(missing) if missing else "themis-lower, themis-build, tir-check, themis-check")
        gen = self.run([sys.executable, ROOT / "scripts" / "build_selfhost.py", "--check"], label="selfhost source generation check")
        self.check("selfhost_source_generation_check", gen.returncode == 0, (gen.stdout + gen.stderr).strip()[-300:])
        self.build_host_runtime()
        stage1 = self.build_stage1()

        # stage1 self-compiles; stage2 is built from stage1's TIR
        self1 = self.work / "self_stage1.tir.json"
        proc, doc = self.compile_stage(stage1, SELFHOST_SOURCE, self1, "stage1 self compile for stage2")
        self.check("stage1_self_compile_for_stage2", proc.returncode == 0 and doc is not None, proc.stderr.strip()[-300:])
        boot2 = self.patch_budget(self1, self.work / "stage2_boot.tir.json")
        stage2_obj = self.work / "stage2.o"
        proc = self.run([self.build, "--lib", "--tir", boot2, "-o", stage2_obj, "--source-root", ROOT, "--host-bindings", ROOT / HOST_BINDINGS], label="stage2 object")
        self.check("stage2_object_built", proc.returncode == 0 and stage2_obj.is_file(), proc.stderr.strip()[-300:])
        self.artifacts["stage2_object"] = {"sha256": self.sha256_file(stage2_obj)}
        stage2 = self.work / "stage2"
        self.check("stage2_linked", self.link_stage(stage2_obj, stage2), self.clean(stage2))

        self.run_corpus(stage1, stage2)
        self.run_self_compile(stage1, stage2, stage2_obj)
        self.run_negatives(stage1)
        self.run_negatives_postv1(stage1)
        self.run_tir_only(stage1)
        self.elapsed = round(time.time() - started, 2)
        return all(c["ok"] for c in self.checks)


def results_document(suite, ok):
    revision = subprocess.run(["git", "rev-parse", "HEAD"], cwd=str(ROOT), capture_output=True, text=True).stdout.strip()
    status = subprocess.run(["git", "status", "--porcelain"], cwd=str(ROOT), capture_output=True, text=True).stdout.strip()
    document = {
        "schema": "themis.selfhost_full_corpus_results.v1",
        "suite": "tests/selfhost/corpus/run_full_corpus.py",
        "repository_revision": revision,
        "working_tree_dirty": bool(status),
        "bootstrap_tier": "SB-0.1 + R1/R2/R3/R4/R5 full-language extension: stage1 and stage2 TIR byte-identical; stage2 and stage3 object byte-identical",
        "bootstrap_recursion_budget": BOOTSTRAP_RECURSION_BUDGET,
        "corpus": suite.rows,
        "negative": suite.negative,
        "negative_postv1": suite.negative_postv1,
        "tir_only": suite.tir_only,
        "artifacts": suite.artifacts,
        "checks": suite.checks,
        "check_count": len(suite.checks),
        "passed_count": sum(1 for c in suite.checks if c["ok"]),
        "failed_count": sum(1 for c in suite.checks if not c["ok"]),
        "commands": suite.commands,
        "status": "pass" if ok else "fail",
    }
    return document


def write_results(suite, ok, out_dir):
    document = results_document(suite, ok)
    (out_dir / "RESULTS.json").write_text(json.dumps(document, indent=2, sort_keys=True) + "\n")

    lines = []
    lines.append("# Self-hosted compiler R1/R2/R3/R4/R5 full-corpus results")
    lines.append("")
    revision = document["repository_revision"]
    status = document["working_tree_dirty"]
    lines.append("Generated by `python3 tests/selfhost/corpus/run_full_corpus.py` (deterministic: no timestamps or")
    lines.append("elapsed times are recorded in this file; elapsed is printed to stdout only).")
    lines.append("")
    lines.append("- Repository revision: `%s` (working tree dirty: %s)" % (revision or "unknown", bool(status)))
    lines.append("- Suite status: **%s** -- %d of %d checks passed, %d failed" % (document["status"], document["passed_count"], document["check_count"], document["failed_count"]))
    lines.append("- Bootstrap tier: %s" % document["bootstrap_tier"])
    lines.append("- Bootstrap recursion budget written to the compiler's own TIR metadata: %d frames (default 1024)" % BOOTSTRAP_RECURSION_BUDGET)
    lines.append("")
    lines.append("## Corpus")
    lines.append("")
    lines.append("| Program | Kind | Expected exit | stage0 exit | stage1 exit | stage2 exit | stage1 TIR bytes | stage1 TIR sha256 (prefix) |")
    lines.append("|---|---|---:|---:|---:|---:|---:|---|")
    for row in suite.rows:
        lines.append("| `%s` | %s | %d | %s | %s | %s | %s | `%s` |" % (
            row["program"], row["kind"], row["expected_exit"], row.get("stage0_exit"), row.get("stage1_exit"),
            row.get("stage2_exit"), row.get("stage1_tir_bytes", "?"), (row.get("stage1_tir_sha256") or "")[:16]))
    lines.append("")
    lines.append("## Negative programs")
    lines.append("")
    lines.append("| Program | stage1 exit | output exists | stage1 stderr | stage0 checker exit |")
    lines.append("|---|---:|---|---|---:|")
    for item in suite.negative:
        lines.append("| `%s` | %d | %s | `%s` | %d |" % (
            item["program"], item["stage1_exit"], item["output_exists"], item["stderr"].replace("|", "\\|"), item["stage0_check_exit"]))
    lines.append("")
    lines.append("## Fixed point artifacts")
    lines.append("")
    lines.append("| Artifact | Bytes | sha256 |")
    lines.append("|---|---:|---|")
    for key in ("stage1_lowered_tir", "stage1_object", "stage2_object", "stage3_object", "stage1_self_tir", "stage2_self_tir"):
        art = suite.artifacts.get(key)
        if art:
            lines.append("| %s | %s | `%s` |" % (key, art.get("size", ""), art.get("sha256", "")))
    lines.append("")
    lines.append("`stage1_self_tir` and `stage2_self_tir` are the TIR emitted by stage1 and stage2 for")
    lines.append("`selfhost/compiler.themis`; they are byte-identical. The stage2 object is built from")
    lines.append("stage1's TIR with the bootstrap recursion budget declared; the stage3 object is rebuilt")
    lines.append("from stage2's TIR and is byte-identical to the stage2 object.")
    lines.append("")
    lines.append("## Checks")
    lines.append("")
    lines.append("| Check | Result | Detail |")
    lines.append("|---|---|---|")
    for check in suite.checks:
        detail = check["detail"].replace("|", "\\|").replace("\n", " ")[:160]
        lines.append("| %s | %s | %s |" % (check["name"], "pass" if check["ok"] else "FAIL", detail))
    lines.append("")
    lines.append("## Scope")
    lines.append("")
    lines.append("This corpus covers the R1-R5 extensions of the declared SB-0.1 subset: R1 Result,")
    lines.append("enums, patterns, Float, Option, Bytes; R2 field assignment, const, panic, expression")
    lines.append("statements, effects/coverage, arena/alloc, let/if inference, tuple/array; R3")
    lines.append("capabilities/grants/attenuation (conservative revoke), conversion relations with")
    lines.append("propagate/convert_to, Region/slice/linear/atomic/borrow/fn types, move/borrow, atomic")
    lines.append("load/store/cas, fn_ref/call_indirect, simple scope regions, termination abort; R4")
    lines.append("export const, low_level, dispatch, exported/audited capability runtime and composite/")
    lines.append("branch capability cases; R5 post-V1 IFC/refinement (`secret`/`declassify`/`refine`,")
    lines.append("erased to i64) with honest rejection of user effects/handlers, dependent fn/arrays,")
    lines.append("detached task and `impl special` (26 native executables + 3 library programs with")
    lines.append("generated C drivers; 15 V1 negatives + 4 post-V1 negatives). It is not the full V1")
    lines.append("language; remaining constructs are tracked in the published coverage matrix")
    lines.append("`docs/design/selfhost-full-language-coverage.md`. Scope tasks/cancel/checkpoint,")
    lines.append("non-identity conversion execution, general traits/impls/generics, native post-V1")
    lines.append("runtime, and R6 checks/diagnostics/spans remain; stage0 Rust stays the trusted seed.")
    lines.append("")
    (out_dir / "RESULTS.md").write_text("\n".join(lines) + "\n")
    return document


def main():
    parser = argparse.ArgumentParser(description="Self-hosted compiler R1/R2/R3/R4/R5 full-corpus runner")
    parser.add_argument("--no-write", action="store_true")
    parser.add_argument("--keep-work", action="store_true")
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--themis-build")
    parser.add_argument("--themis-lower")
    parser.add_argument("--tir-check")
    parser.add_argument("--themis-check")
    parser.add_argument("--rustc")
    parser.add_argument("--jobs", help="worker slots passed to selfhost launcher (1..256 or auto; default 85%% policy)")
    parser.add_argument("--memory-limit", help="memory budget passed to selfhost launcher (SIZE, bare MiB or MiB/MB/GiB/GB, or auto; default 85%% policy)")
    args = parser.parse_args()
    suite = Suite(args)
    ok = False
    document = None
    try:
        ok = suite.run_all()
    finally:
        if not args.no_write:
            document = write_results(suite, ok, ROOT / "tests" / "selfhost" / "corpus")
        elif args.json:
            document = results_document(suite, ok)
        if args.json and document is not None:
            print(json.dumps(document, indent=2, sort_keys=True))
        print("elapsed_seconds=%s" % suite.elapsed)
        if args.keep_work:
            print("work directory kept:", suite.work)
        else:
            shutil.rmtree(suite.work, ignore_errors=True)
    passed = sum(1 for c in suite.checks if c["ok"])
    total = len(suite.checks)
    print("selfhost full corpus: %s (%d/%d checks passed)" % ("pass" if ok else "fail", passed, total))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
