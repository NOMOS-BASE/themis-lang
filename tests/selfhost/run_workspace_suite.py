#!/usr/bin/env python3
"""Selfhost workspace bridge runner (stage0 merged source -> stage1/stage2).

Stage0 `themis-build --workspace` resolves explicit imports and emits a canonical
merged single-module source; stage1 and stage2 must compile that module to valid,
byte-identical TIR and a native executable exiting 42. This is a bridge, not
selfhost `import`/qualified-name support.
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

ROOT = Path(__file__).resolve().parents[2]
WORKSPACE = "tests/selfhost/workspace"
EXPECTED_EXIT = 42
SELFHOST_SOURCE = "selfhost/compiler.themis"
LAUNCHER_C = "selfhost/launcher.c"
HOST_RUNTIME_SRC = "compiler/crates/host-runtime/src/lib.rs"
HOST_BINDINGS = "std/host-bindings.json"
CLANG = "/usr/bin/clang"
TARGET = "arm64-apple-macosx14.0.0"
BOOTSTRAP_RECURSION_BUDGET = 4000000
TIMEOUT = 600
EXPECTED_MODULES = ["selfhost.workspace.math", "selfhost.workspace.app"]


class Suite:
    def __init__(self, args):
        self.args = args
        self.work = Path(tempfile.mkdtemp(prefix="themis-selfhost-workspace-"))
        self.checks = []
        self.commands = []
        self.artifacts = {}
        self.elapsed = 0.0
        self.stage_flags = []
        if getattr(args, "jobs", None):
            self.stage_flags.extend(["--jobs", args.jobs])
        if getattr(args, "memory_limit", None):
            self.stage_flags.extend(["--memory-limit", args.memory_limit])

    def clean(self, text):
        text = str(text).replace(str(self.work), "$WORK").replace(str(ROOT), ".")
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

    @staticmethod
    def pick(name, override=None):
        if override:
            return Path(override)
        candidate = ROOT / "compiler" / "target" / "release" / name
        return candidate if candidate.exists() else Path(name)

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

    def compile_stage(self, compiler, src, out, label):
        env = dict(os.environ)
        env["THEMIS_SELFHOST_TIMEOUT_SEC"] = str(TIMEOUT)
        proc = self.run([compiler] + self.stage_flags + [src, out], label=label, env=env)
        if proc.returncode != 0:
            return proc, None
        try:
            return proc, json.loads(Path(out).read_text())
        except Exception:  # noqa: BLE001
            return proc, None

    def build_stages(self):
        lower = self.pick("themis-lower", self.args.themis_lower)
        build = self.pick("themis-build", self.args.themis_build)
        tir_check = self.pick("tir-check", self.args.tir_check)
        self.build = build
        self.tir_check = tir_check
        missing = [p.name for p in (lower, build, tir_check) if not Path(p).is_file()]
        self.check("toolchain_binaries_present", not missing, "missing: %s" % ", ".join(missing) if missing else "themis-lower, themis-build, tir-check")
        self.build_host_runtime()
        proc = self.run([lower, "--json", ROOT / SELFHOST_SOURCE], label="stage0 lower selfhost source")
        lowered = self.work / "stage1_lowered.tir.json"
        lowered.write_text(proc.stdout)
        boot = self.patch_budget(lowered, self.work / "stage1_boot.tir.json")
        stage1_obj = self.work / "stage1.o"
        proc = self.run(
            [build, "--lib", "--tir", boot, "-o", stage1_obj, "--source-root", ROOT, "--host-bindings", ROOT / HOST_BINDINGS],
            label="stage1 object (themis-build --tir)",
        )
        self.check("stage1_object_built", proc.returncode == 0 and stage1_obj.is_file(), proc.stderr.strip()[-300:])
        stage1 = self.work / "stage1"
        self.check("stage1_linked", self.link_stage(stage1_obj, stage1), self.clean(stage1))
        self1 = self.work / "stage1_self.tir.json"
        proc, doc = self.compile_stage(stage1, ROOT / SELFHOST_SOURCE, self1, "stage1 self compile for stage2")
        self.check("stage1_self_compile", proc.returncode == 0 and doc is not None, proc.stderr.strip()[-300:])
        stage2_boot = self.patch_budget(self1, self.work / "stage2_boot.tir.json") if self1.is_file() else None
        stage2_obj = self.work / "stage2.o"
        if stage2_boot is not None:
            proc = self.run(
                [build, "--lib", "--tir", stage2_boot, "-o", stage2_obj, "--source-root", ROOT, "--host-bindings", ROOT / HOST_BINDINGS],
                label="stage2 object (themis-build --tir)",
            )
            self.check("stage2_object_built", proc.returncode == 0 and stage2_obj.is_file(), proc.stderr.strip()[-300:])
            stage2 = self.work / "stage2"
            self.check("stage2_linked", self.link_stage(stage2_obj, stage2), self.clean(stage2))
            self.artifacts["stage1_self_tir"] = {"sha256": self.sha256_file(self1), "size": self1.stat().st_size}
            self.artifacts["stage2_object"] = {"sha256": self.sha256_file(stage2_obj)}
        else:
            self.check("stage2_object_built", False, "stage1 self compile missing")
            stage2 = self.work / "stage2"
        return stage1, stage2

    def run_workspace(self, stage1, stage2):
        out = self.work / "workspace"
        out.mkdir(parents=True, exist_ok=True)
        merged = out / "merged.themis"
        ws_tir = out / "workspace.tir.json"
        plan = out / "build_plan.txt"
        proc = self.run(
            [self.build, "--workspace", ROOT / WORKSPACE, "--check", "--emit-merged-source", merged, "--emit-tir", ws_tir, "--emit-build-plan", plan],
            label="stage0 workspace resolution and merged source",
        )
        emitted = proc.returncode == 0 and merged.is_file() and ws_tir.is_file()
        self.check("workspace_stage0_resolved", emitted, proc.stderr.strip()[-300:])
        if not emitted:
            return
        text = merged.read_text()
        self.check("workspace_merged_source_nonempty", len(text) > 0 and "import " not in text, "bytes=%d" % len(text))
        plan_text = plan.read_text() if plan.is_file() else ""
        modules_ok = "entry\tselfhost.workspace.app" in plan_text and all(("module\t" + module) in plan_text for module in EXPECTED_MODULES)
        self.check("workspace_plan_modules", modules_ok, self.clean(plan_text.strip()[-300:]))

        s1_tir = out / "stage1_workspace.tir.json"
        proc, doc1 = self.compile_stage(stage1, merged, s1_tir, "stage1 compile merged workspace")
        self.check("workspace_stage1_compile", proc.returncode == 0 and doc1 is not None, proc.stderr.strip()[-300:])
        if s1_tir.is_file():
            tc = self.run([self.tir_check, "--document", s1_tir, "--json"])
            ok = tc.returncode == 0
            try:
                ok = ok and json.loads(tc.stdout).get("ok") is True
            except Exception:  # noqa: BLE001
                ok = False
            self.check("workspace_stage1_tir_check", ok, tc.stdout.strip()[:180])
            exe = out / "stage1_workspace.exe"
            proc = self.run([self.build, "--tir", s1_tir, "-o", exe, "--source-root", ROOT], label="stage1 workspace native build")
            exit_code = self.run([exe]).returncode if exe.is_file() else None
            self.check("workspace_stage1_run_exit", proc.returncode == 0 and exit_code == EXPECTED_EXIT, "exit=%r expected=%d" % (exit_code, EXPECTED_EXIT))
            self.artifacts["workspace_stage1_tir"] = {"sha256": self.sha256_file(s1_tir), "size": s1_tir.stat().st_size}
            s2_tir = out / "stage2_workspace.tir.json"
            proc, doc2 = self.compile_stage(stage2, merged, s2_tir, "stage2 compile merged workspace")
            self.check("workspace_stage2_compile", proc.returncode == 0 and doc2 is not None, proc.stderr.strip()[-300:])
            same = s2_tir.is_file() and s1_tir.read_bytes() == s2_tir.read_bytes()
            self.check("workspace_stage1_stage2_tir_identical", same)
            if s2_tir.is_file():
                tc2 = self.run([self.tir_check, "--document", s2_tir, "--json"])
                ok2 = tc2.returncode == 0
                try:
                    ok2 = ok2 and json.loads(tc2.stdout).get("ok") is True
                except Exception:  # noqa: BLE001
                    ok2 = False
                self.check("workspace_stage2_tir_check", ok2, tc2.stdout.strip()[:180])
                self.artifacts["workspace_stage2_tir"] = {"sha256": self.sha256_file(s2_tir), "size": s2_tir.stat().st_size}

    def run_all(self):
        started = time.time()
        stage1, stage2 = self.build_stages()
        self.run_workspace(stage1, stage2)
        self.elapsed = round(time.time() - started, 2)
        return all(c["ok"] for c in self.checks)


def results_document(suite, ok):
    revision = subprocess.run(["git", "rev-parse", "HEAD"], cwd=str(ROOT), capture_output=True, text=True).stdout.strip()
    status = subprocess.run(["git", "status", "--porcelain"], cwd=str(ROOT), capture_output=True, text=True).stdout.strip()
    return {
        "schema": "themis.selfhost.workspace_bridge.v1",
        "suite": "tests/selfhost/run_workspace_suite.py",
        "status": "pass" if ok else "fail",
        "passed_count": sum(1 for c in suite.checks if c["ok"]),
        "failed_count": sum(1 for c in suite.checks if not c["ok"]),
        "check_count": len(suite.checks),
        "checks": suite.checks,
        "artifacts": suite.artifacts,
        "commands": suite.commands,
        "repository_revision": revision,
        "working_tree_dirty": bool(status),
        "bootstrap_recursion_budget": BOOTSTRAP_RECURSION_BUDGET,
        "note": "stage0 workspace resolution + merged source bridge; not selfhost import syntax support",
    }


def write_results(suite, ok, out_dir):
    document = results_document(suite, ok)
    (out_dir / "RESULTS.json").write_text(json.dumps(document, indent=2, sort_keys=True) + "\n")
    lines = ["# Selfhost workspace bridge results", "", "Generated by `python3 tests/selfhost/run_workspace_suite.py`.", "",
             "- Repository revision: `%s` (working tree dirty: %s)" % (document["repository_revision"], document["working_tree_dirty"]),
             "- Suite status: **%s** -- %d of %d checks passed" % (document["status"], document["passed_count"], document["check_count"]),
             "- Bridge: stage0 `themis-build --workspace --emit-merged-source` -> stage1/stage2 compile one merged module; not selfhost import syntax support.", ""]
    for item in document["artifacts"]:
        art = document["artifacts"][item]
        lines.append("- `%s`: %s bytes, sha256 `%s`" % (item, art.get("size", ""), art.get("sha256", "")))
    lines.append("")
    for check in suite.checks:
        lines.append("| %s | %s | %s |" % (check["name"], "pass" if check["ok"] else "fail", check["detail"][:200]))
    (out_dir / "RESULTS.md").write_text("\n".join(lines) + "\n")
    return document


def main():
    parser = argparse.ArgumentParser(description="Selfhost workspace bridge runner (stage0 merged source -> stage1/stage2)")
    parser.add_argument("--no-write", action="store_true")
    parser.add_argument("--keep-work", action="store_true")
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--themis-build")
    parser.add_argument("--themis-lower")
    parser.add_argument("--tir-check")
    parser.add_argument("--rustc")
    parser.add_argument("--jobs", help="worker slots passed to selfhost launcher (default 85%% policy)")
    parser.add_argument("--memory-limit", help="memory budget passed to selfhost launcher (default 85%% policy)")
    args = parser.parse_args()
    suite = Suite(args)
    ok = False
    document = None
    try:
        ok = suite.run_all()
    finally:
        if not args.no_write:
            document = write_results(suite, ok, ROOT / "tests" / "selfhost" / "workspace")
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
    print("selfhost workspace bridge: %s (%d/%d checks passed)" % ("pass" if ok else "fail", passed, total))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
