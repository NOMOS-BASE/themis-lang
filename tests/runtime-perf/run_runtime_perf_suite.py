#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Runtime and compiler performance baseline suite (task-24).

Measures five areas with real binaries and emits two clearly separated records:

- ``RESULTS.json`` / ``RESULTS.md``: deterministic checks only (schema,
  counters, artifact identity, resource-policy arithmetic and validation). No
  timings, RSS, timestamps, host paths or revision are written there.
- ``BASELINE.json`` / ``BASELINE.md``: a tracked, explicitly non-normative
  measurement snapshot with revision, host, date, wall times and peak RSS.
  These values depend on the machine and load and are excluded from the
  deterministic records and from artifact hashes.

Workloads:
1. Compiler: stage0 ``themis-lower --json selfhost/compiler.themis`` and
   ``themis-build --lib --tir`` stage1 object build; selfhost stage1
   self-compile of ``selfhost/compiler.themis`` via the C launcher.
2. App runtime memory/allocator: native Themis fixtures built from
   ``std.mem.allocator`` (64 MiB hold/release and 512 x 4 MiB churn).
3. Task scheduler throughput: the host-runtime public task ABI, explicit
   spawn/join batches through the Rust benchmark fixture.
4. Zero-copy large reads: direct ``themis_rt_fs_read`` 1 MiB chunks versus the
   host-buffer ``themis_rt_fs_read_bytes`` fallback over a cached 8 MiB file.
5. TLS/network: 512 loopback TLS handshakes and a 1 GiB TCP loopback transfer.
6. Parallel ``--separate`` memory admission: tiny-budget concurrency reduction,
   many-module admission under a shared budget, and large-TIR refusal with
   deterministic diagnostics/exit/report code.

Also exercises the stage0 compiler resource-manager R1 flags
(``--jobs``/``-j``, ``--memory-limit``, ``--resource-report``) on
``themis-build``, ``themis-lower``, ``themis-check`` and ``tir-check``
plus the task-66 R2 admission slice in ``themis-build --separate``.

The suite targets the repository's reference macOS arm64 host (the TLS
provider and pinned clang are macOS arm64). Values are cached and repeated
where cheap; compiler stages run once. Python 3 standard library only.
"""

from __future__ import annotations

import argparse
import datetime
import hashlib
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
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
COMPILER = ROOT / "compiler"
RELEASE = COMPILER / "target" / "release"
THEMIS_BUILD = RELEASE / "themis-build"
THEMIS_LOWER = RELEASE / "themis-lower"
THEMIS_CHECK = RELEASE / "themis-check"
TIR_CHECK = RELEASE / "tir-check"
THEMIS_RUN = RELEASE / "themis-run"
HOST_BINDINGS = ROOT / "std" / "host-bindings.json"
BENCH_MANIFEST = HERE / "fixtures" / "runtime_bench" / "Cargo.toml"
MIN_APP = HERE / "fixtures" / "min_app.themis"
PARALLEL_WORKSPACE = HERE / "fixtures" / "workspace_parallel"
SELFHOST_SOURCE = ROOT / "selfhost" / "compiler.themis"
SELFHOST_LAUNCHER = ROOT / "selfhost" / "launcher.c"
HOST_RUNTIME_SRC = ROOT / "compiler" / "crates" / "host-runtime" / "src" / "lib.rs"
ARCHIVE_BENCH_SRC = HERE / "fixtures" / "archive_bench.c"
# Production archive policy (compiler/crates/llvm/build.rs and
# scripts/selfhost-bootstrap.sh): opt-level=2, one codegen unit.
ARCHIVE_PROD_FLAGS = ["-C", "opt-level=2", "-C", "codegen-units=1"]
# Before baseline for the archive-linked workloads (task-24/1e569b0 behavior).
ARCHIVE_OPT0_FLAGS = ["-C", "opt-level=0"]
# Stage1 object/sidecar digests for the current selfhost source and pinned
# toolchain. Refresh these together with RESULTS/BASELINE when the selfhost
# source or toolchain changes. The clean task-56 before/after evidence on the
# v0.5.0 selfhost source is preserved in BASELINE-before-task56.json and
# BASELINE-task56-after.json (digests 81fdabd5... / 18cb4595... / 3279ba3b... /
# 27ee1996... / d5aec33f... at 2cda6c5 and 801bc5a respectively).
STAGE1_EXPECTED_DIGESTS = {
    "object": "b40a2cea7920c6f67eb7ceaae83a7299b2037cbe23445f36854ddec2f57af2c6",
    "ir": "c99b0a470f30f6530e852cca5b9079fd4d20d005691b961ce289f659dfa731c2",
    "provenance": "842ab274d421ee9ac4df1310ace60702101d34f4ea5c597a435ba5dd5a162b77",
    "span_table": "75a51ce4f17469e9441c476e39d2eb4a1163e1c9b216cc75a44e8b5a47e7d1ec",
    "source_map": "0727dbed681ae02cae1d4a68a07806149053a556f74e4b6ce6556d830363dd77",
}
RESULT_SCHEMA = "themis.runtime_perf.result.v1"
BASELINE_SCHEMA = "themis.runtime_perf.baseline.v1"
FAST_REPEATS = 3


def find_tool(name: str, fallback: str) -> str:
    found = shutil.which(name)
    if found:
        return found
    return fallback if Path(fallback).exists() else name


def find_cargo() -> str:
    return find_tool("cargo", str(Path.home() / ".cargo" / "bin" / "cargo"))


def find_rustc() -> str:
    return find_tool("rustc", str(Path.home() / ".cargo" / "bin" / "rustc"))


def baseline_env(extra: dict[str, str] | None = None) -> dict[str, str]:
    env = dict(os.environ)
    for key in list(env):
        if key.startswith("THEMIS_RESOURCE_") or key in (
            "THEMIS_RUNTIME_WORKERS",
            "THEMIS_RUNTIME_TASK_QUEUE",
            "THEMIS_RUNTIME_TASK_MEMORY",
        ):
            del env[key]
    if extra:
        env.update(extra)
    return env


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def median(values: list[float]) -> float:
    return statistics.median(values) if values else 0.0


class Measured(dict):
    """Mapping with attribute access so callers can use proc["x"] or proc.x."""

    def __getattr__(self, name: str):
        try:
            return self[name]
        except KeyError as exc:
            raise AttributeError(name) from exc


def run_measured(
    cmd: list[str | Path],
    *,
    env: dict[str, str] | None = None,
    cwd: Path | None = None,
    timeout: float = 900.0,
) -> dict:
    """Run one child, returning wall time, peak RSS and captured output.

    Uses ``os.wait4`` so peak RSS and wall time belong to this child only (not a
    running maximum across earlier children). Output goes to temporary files
    to avoid pipe deadlock on large TIR streams.
    """
    with tempfile.TemporaryFile() as out_file, tempfile.TemporaryFile() as err_file:
        process = subprocess.Popen(
            [str(part) for part in cmd],
            cwd=str(cwd or ROOT),
            stdin=subprocess.DEVNULL,
            stdout=out_file,
            stderr=err_file,
            env=baseline_env(env),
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
                raise TimeoutError("command timed out: %s" % " ".join(str(p) for p in cmd))
            time.sleep(0.005)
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
        # macOS ru_maxrss is bytes; Linux reports KiB.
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


def run_checked(cmd: list[str | Path], *, env: dict[str, str] | None = None,
                cwd: Path | None = None, timeout: float = 900.0) -> subprocess.CompletedProcess:
    return subprocess.run(
        [str(part) for part in cmd],
        cwd=str(cwd or ROOT),
        capture_output=True,
        text=True,
        env=baseline_env(env),
        timeout=timeout,
    )


class Suite:
    def __init__(self, no_build: bool = False) -> None:
        self.results: list[dict] = []
        self.metrics: dict = {}
        self.work = Path(tempfile.mkdtemp(prefix="themis-runtime-perf-"))
        self.bench: Path | None = None
        self.no_build = no_build
        # Snapshot the measured tree before any build/output file is written so
        # the baseline records the state of the source tree, not the untracked
        # RESULTS/BASELINE files produced at the end of the run.
        self.git_revision = run_checked(["git", "rev-parse", "HEAD"], timeout=30).stdout.strip()
        self.git_dirty_lines = [
            line for line in run_checked(["git", "status", "--porcelain"], timeout=30).stdout.splitlines()
            if line.strip()
        ]

    def check(self, name: str, ok: bool, detail: str) -> None:
        self.results.append({"name": name, "ok": bool(ok), "detail": detail})
        print("%-42s %s  %s" % (name, "PASS" if ok else "FAIL", detail), flush=True)

    # -- setup ---------------------------------------------------------
    def build_release_tools(self) -> None:
        builds = [
            ("themis-llvm", "themis-build"),
            ("themis-tir-lower", "themis-lower"),
            ("themis-typeck", "themis-check"),
            ("themis-tir-check", "tir-check"),
            ("themis-runner", "themis-run"),
        ]
        problems = []
        if not self.no_build:
            for package, binary in builds:
                proc = run_checked(
                    [
                        find_cargo(), "build", "--release",
                        "--manifest-path", str(COMPILER / "Cargo.toml"),
                        "-p", package, "--bin", binary,
                    ],
                    timeout=1800,
                )
                if proc.returncode != 0:
                    problems.append("%s/%s: %s" % (package, binary, (proc.stderr or proc.stdout).strip()[-300:]))
        missing = [name for name, path in (
            ("themis-build", THEMIS_BUILD), ("themis-lower", THEMIS_LOWER),
            ("themis-check", THEMIS_CHECK), ("tir-check", TIR_CHECK),
            ("themis-run", THEMIS_RUN),
        ) if not path.exists()]
        if missing:
            problems.append("missing binaries: %s" % ", ".join(missing))
        if self.no_build and not problems:
            detail = "build skipped (--no-build); 5 release binaries present"
        else:
            detail = "5 release binaries present" if not problems else "; ".join(problems)
        self.check("perf_release_tools_built", not problems, detail)

    def build_bench(self) -> None:
        target = self.work / "bench-target"
        proc = run_checked(
            [
                find_cargo(), "build", "--release", "--locked",
                "--manifest-path", str(BENCH_MANIFEST),
                "--target-dir", str(target),
            ],
            timeout=1800,
        )
        if proc.returncode == 0 and (target / "release" / "runtime-bench").exists():
            self.bench = target / "release" / "runtime-bench"
            self.check("perf_runtime_bench_fixture_built", True, "runtime-bench release fixture")
        else:
            self.check("perf_runtime_bench_fixture_built", False,
                       (proc.stderr or proc.stdout).strip()[-400:])

    # -- compiler workloads --------------------------------------------
    def compiler_workloads(self) -> None:
        source_check = run_checked(
            [sys.executable, str(ROOT / "scripts" / "build_selfhost.py"), "--check"], timeout=120
        )
        check_ok = source_check.returncode == 0
        detail = "selfhost aggregate matches fragments"
        if check_ok:
            try:
                summary = json.loads(source_check.stdout.strip().splitlines()[-1])
                detail = "selfhost aggregate bytes=%s sha256=%s" % (
                    summary.get("bytes"), str(summary.get("sha256"))[:16])
            except (ValueError, IndexError):
                pass
        self.check("perf_selfhost_source_current", check_ok,
                   detail if check_ok else (source_check.stderr or source_check.stdout).strip()[-300:])

        compiler_metrics: dict = {}
        # Stage0 lower of the selfhost compiler.
        lower = run_measured([THEMIS_LOWER, "--json", SELFHOST_SOURCE], timeout=600)
        lower_ok = lower["returncode"] == 0
        lower_doc = None
        if lower_ok:
            try:
                lower_doc = json.loads(lower["stdout"])
            except ValueError:
                lower_ok = False
        if lower_ok and isinstance(lower_doc, dict):
            compiler_metrics["stage0_lower_selfhost"] = {
                "seconds": lower["wall_seconds"],
                "max_rss_bytes": lower["max_rss_bytes"],
                "output_bytes": len(lower["stdout"].encode("utf-8")),
                "output_sha256": sha256_bytes(lower["stdout"].encode("utf-8")),
                "tir_schema_version": lower_doc.get("tir_schema_version"),
            }
            self.check("perf_stage0_lower_selfhost", True,
                       "exit 0; tir_schema_version=%s; output_bytes=%d"
                       % (lower_doc.get("tir_schema_version"), compiler_metrics["stage0_lower_selfhost"]["output_bytes"]))
        else:
            self.check("perf_stage0_lower_selfhost", False,
                       "exit %d: %s" % (lower["returncode"], lower["stderr"].strip()[-300:]))

        # Patch the selfhost compiler's own recursion budget, as the bootstrap
        # script does, and build the stage1 object with stage0 themis-build --tir.
        if lower_ok and lower_doc is not None:
            for check in lower_doc.get("module", {}).get("runtime_checks", []):
                if check.get("check_kind") == "resource_quota":
                    check["condition"] = "call depth stays at or below 4000000 nested frames"
            lower_doc.get("module", {}).get("metadata", {}).get("recursion_budget", {})["limit"] = 4000000
            patched = self.work / "stage1_boot.tir.json"
            patched.write_text(json.dumps(lower_doc, sort_keys=True, separators=(",", ":")) + "\n")
            stage1_object = self.work / "stage1.o"
            build = run_measured(
                [THEMIS_BUILD, "--lib", "--tir", patched, "--source-root", ROOT,
                 "--host-bindings", HOST_BINDINGS, "-o", stage1_object], timeout=600,
            )
            identity_problems: list[str] = []
            if build["returncode"] == 0 and stage1_object.exists():
                compiler_metrics["stage0_build_stage1_object"] = {
                    "seconds": build["wall_seconds"],
                    "max_rss_bytes": build["max_rss_bytes"],
                    "object_bytes": stage1_object.stat().st_size,
                    "object_sha256": sha256_file(stage1_object),
                }
                self.check("perf_stage0_build_stage1_object", True,
                           "exit 0; object_bytes=%d" % stage1_object.stat().st_size)
                actual_digests = {
                    "object": sha256_file(stage1_object),
                    "ir": sha256_file(Path(str(stage1_object) + ".ll")),
                    "provenance": sha256_file(Path(str(stage1_object) + ".provenance.json")),
                    "span_table": sha256_file(Path(str(stage1_object) + ".span_table.json")),
                    "source_map": sha256_file(Path(str(stage1_object) + ".sourcemap.json")),
                }
                for label, expected in STAGE1_EXPECTED_DIGESTS.items():
                    if actual_digests.get(label) != expected:
                        identity_problems.append("%s sha256=%r expected %s" % (
                            label, actual_digests.get(label), expected))
            else:
                self.check("perf_stage0_build_stage1_object", False,
                           "exit %d: %s" % (build["returncode"], build["stderr"].strip()[-300:]))
                identity_problems.append("stage1 build did not complete")
                compiler_metrics["stage0_build_stage1_object"] = {
                    "seconds": build["wall_seconds"], "max_rss_bytes": build["max_rss_bytes"]}
            self.check("perf_stage0_build_output_identity", not identity_problems,
                       "stage1 object/IR/provenance/span_table/source_map match the recorded expected digests for the current selfhost source"
                       if not identity_problems else "; ".join(identity_problems))

            # Build the production (opt2+cgu1) archive and the previous opt0
            # archive, link the same stage1 object with each, and run both
            # self-compiles. This isolates the archive build effect on the
            # selfhost workload and proves identical TIR output.
            archive = self.work / "libthemis_host_runtime.a"
            archive_proc = run_checked(
                [find_rustc(), "--crate-name", "themis_host_runtime", "--edition", "2021",
                 "--crate-type", "staticlib", *ARCHIVE_PROD_FLAGS, "-o", archive, HOST_RUNTIME_SRC],
                timeout=600,
            )
            opt0_dir = self.work / "archive-opt0"
            opt0_dir.mkdir(parents=True, exist_ok=True)
            archive_opt0 = opt0_dir / "libthemis_host_runtime.a"
            archive_opt0_proc = run_checked(
                [find_rustc(), "--crate-name", "themis_host_runtime", "--edition", "2021",
                 "--crate-type", "staticlib", *ARCHIVE_OPT0_FLAGS, "-o", archive_opt0, HOST_RUNTIME_SRC],
                timeout=600,
            )
            stage1 = self.work / "stage1"
            stage1_opt0 = self.work / "stage1-opt0"
            link_proc = None
            link0_proc = None
            if archive_proc.returncode == 0:
                link_proc = run_checked(
                    ["/usr/bin/clang", "-target", "arm64-apple-macosx14.0.0", "-O0",
                     SELFHOST_LAUNCHER, stage1_object, archive,
                     "-framework", "Security", "-framework", "CoreFoundation", "-o", stage1],
                    timeout=600,
                )
            if archive_opt0_proc.returncode == 0:
                link0_proc = run_checked(
                    ["/usr/bin/clang", "-target", "arm64-apple-macosx14.0.0", "-O0",
                     SELFHOST_LAUNCHER, stage1_object, archive_opt0,
                     "-framework", "Security", "-framework", "CoreFoundation", "-o", stage1_opt0],
                    timeout=600,
                )
            link_ok = link_proc is not None and link_proc.returncode == 0 and stage1.exists()
            link0_ok = link0_proc is not None and link0_proc.returncode == 0 and stage1_opt0.exists()
            self.check("perf_selfhost_stage1_launcher_linked", link_ok and link0_ok,
                       "stage1 executables built (opt0 and opt2 archives)" if link_ok and link0_ok else
                       "archive/link failed: %s" % ((archive_proc.stderr or (link_proc.stderr if link_proc else "") or (link0_proc.stderr if link0_proc else "")).strip()[-300:]))
            if link_ok:
                out_tir = self.work / "stage1_out.tir.json"
                compile_run = run_measured(
                    [stage1, "--memory-limit", "3072", "--jobs", "2",
                     SELFHOST_SOURCE, out_tir], timeout=600,
                )
                ok = compile_run["returncode"] == 0 and out_tir.exists() and out_tir.stat().st_size > 0
                if ok:
                    compiler_metrics["selfhost_stage1_compile"] = {
                        "seconds": compile_run["wall_seconds"],
                        "max_rss_bytes": compile_run["max_rss_bytes"],
                        "output_bytes": out_tir.stat().st_size,
                        "output_sha256": sha256_file(out_tir),
                        "flags": ["--memory-limit", "3072", "--jobs", "2"],
                        "archive": "opt2+cgu1",
                    }
                    self.check("perf_selfhost_stage1_compile", True,
                               "exit 0; bytes=%d; sha256=%s" % (
                                   out_tir.stat().st_size, sha256_file(out_tir)[:16]))
                else:
                    self.check("perf_selfhost_stage1_compile", False,
                               "exit %d; output_exists=%s; stderr=%r; stdout=%r" % (
                                   compile_run["returncode"], out_tir.exists(),
                                   compile_run["stderr"].strip()[-300:],
                                   compile_run["stdout"].strip()[-200:]))
                    compiler_metrics["selfhost_stage1_compile"] = {
                        "seconds": compile_run["wall_seconds"], "max_rss_bytes": compile_run["max_rss_bytes"]}
                # opt0-archive comparison on the same stage1 object/source.
                eq_problems: list[str] = []
                if link0_ok:
                    out_tir0 = self.work / "stage1_out_opt0.tir.json"
                    compile0 = run_measured(
                        [stage1_opt0, "--memory-limit", "3072", "--jobs", "2",
                         SELFHOST_SOURCE, out_tir0], timeout=600,
                    )
                    ok0 = compile0["returncode"] == 0 and out_tir0.exists() and out_tir0.stat().st_size > 0
                    if ok0:
                        compiler_metrics["selfhost_stage1_compile_opt0_archive"] = {
                            "seconds": compile0["wall_seconds"],
                            "max_rss_bytes": compile0["max_rss_bytes"],
                            "output_bytes": out_tir0.stat().st_size,
                            "output_sha256": sha256_file(out_tir0),
                            "archive": "opt0",
                        }
                        if ok and sha256_file(out_tir) != sha256_file(out_tir0):
                            eq_problems.append("stage1 TIR differs between opt0 and opt2 archives")
                    else:
                        eq_problems.append("opt0-archive stage1 compile exit %d: %s" % (
                            compile0["returncode"], compile0["stderr"].strip()[-200:]))
                else:
                    eq_problems.append("opt0-archive stage1 link failed")
                if not ok:
                    eq_problems.append("production-archive stage1 compile failed")
                self.check("perf_selfhost_archive_equivalence", not eq_problems,
                           "same stage1 object linked with opt0 vs opt2+cgu1 archives produces byte-identical selfhost TIR"
                           if not eq_problems else "; ".join(eq_problems))
                if "selfhost_stage1_compile" in compiler_metrics and "selfhost_stage1_compile_opt0_archive" in compiler_metrics:
                    before = compiler_metrics["selfhost_stage1_compile_opt0_archive"]["seconds"]
                    after = compiler_metrics["selfhost_stage1_compile"]["seconds"]
                    compiler_metrics["selfhost_archive_speedup"] = before / after if after > 0 else 0.0
        self.metrics["compiler"] = compiler_metrics

    # -- stage0 resource flags -----------------------------------------
    def stage0_flags(self) -> None:
        work = self.work / "stage0"
        work.mkdir(parents=True, exist_ok=True)
        default_out = work / "default-app"
        explicit_out = work / "explicit-app"
        report_default = work / "default.resources.json"
        report_explicit = work / "explicit.resources.json"

        default = run_measured(
            [THEMIS_BUILD, "--resource-report", report_default, MIN_APP.name, "-o", default_out],
            cwd=MIN_APP.parent, timeout=300)
        explicit = run_measured(
            [THEMIS_BUILD, "--jobs", "3", "--memory-limit", "64MiB",
             "--resource-report", report_explicit, MIN_APP.name, "-o", explicit_out],
            cwd=MIN_APP.parent, timeout=300)

        problems: list[str] = []
        if default["returncode"] != 0:
            problems.append("default exit %d: %s" % (default["returncode"], default["stderr"].strip()[-200:]))
        if explicit["returncode"] != 0:
            problems.append("explicit exit %d: %s" % (explicit["returncode"], explicit["stderr"].strip()[-200:]))
        if "resources policy=explicit jobs=3 jobs_effective=1 units=1 memory_bytes=67108864" not in explicit["stderr"]:
            problems.append("explicit stderr lacks expected resource summary: %r" % explicit["stderr"][-300:])
        try:
            default_report = json.loads(report_default.read_text())
            explicit_report = json.loads(report_explicit.read_text())
        except (OSError, ValueError) as exc:
            default_report = explicit_report = None
            problems.append("cannot parse reports: %s" % exc)
        watchdog_problems: list[str] = []
        if default_report is not None:
            det = default_report.get("detected", {})
            eff = default_report.get("effective", {})
            cores_total = int(det.get("cores_total", 0))
            cores_usable = int(det.get("cores_usable", 0))
            total_ram = int(det.get("total_ram_bytes", 0))
            available = int(det.get("available_ram_bytes", 0))
            expected_jobs = min(cores_usable, 85 * cores_total // 100)
            expected_jobs = max(1, min(256, expected_jobs))
            expected_memory = min(available, 85 * total_ram // 100)
            if det.get("detection") != "os":
                expected_memory = 128 * 1024 * 1024
            if default_report.get("schema_version") != "1.1" or default_report.get("record_kind") != "build_resources":
                problems.append("default report identity mismatch")
            if default_report.get("policy") != "auto":
                problems.append("default report policy=%r" % default_report.get("policy"))
            if eff.get("jobs") != expected_jobs or eff.get("jobs_effective") != 1 or eff.get("units") != 1:
                problems.append("default jobs effective=%r expected=%d" % (eff.get("jobs"), expected_jobs))
            if eff.get("memory_limit_bytes") != expected_memory:
                problems.append("default memory=%r expected=%d" % (eff.get("memory_limit_bytes"), expected_memory))
            if default_report.get("result", {}).get("exit_status") != 0:
                problems.append("default report result=%r" % default_report.get("result"))
            watchdog = default_report.get("watchdog", {})
            if (watchdog.get("enabled") is not True or watchdog.get("interval_ms") != 50
                    or watchdog.get("limit_bytes") != expected_memory
                    or watchdog.get("scope") != "self-process"
                    or watchdog.get("clang_children") != "not-sampled"):
                watchdog_problems.append(
                    "default auto-policy watchdog=%r expected enabled=True interval_ms=50 limit_bytes=%d scope=self-process clang_children=not-sampled"
                    % (watchdog, expected_memory))
        else:
            watchdog_problems.append("default report unavailable")
        if explicit_report is not None:
            eff = explicit_report.get("effective", {})
            if explicit_report.get("policy") != "explicit":
                problems.append("explicit report policy=%r" % explicit_report.get("policy"))
            if eff.get("jobs") != 3 or eff.get("memory_limit_bytes") != 67108864:
                problems.append("explicit report effective=%r" % eff)
            req = explicit_report.get("requested", {})
            if req.get("jobs") != 3 or req.get("memory_limit") != 67108864:
                problems.append("explicit report requested=%r" % req)
        if default_out.exists() and explicit_out.exists():
            if sha256_file(default_out) != sha256_file(explicit_out):
                problems.append("executables differ across resource flags")
            if sha256_file(Path(str(default_out) + ".provenance.json")) != sha256_file(
                    Path(str(explicit_out) + ".provenance.json")):
                problems.append("provenance differs across resource flags")
        else:
            problems.append("built executables missing")
        self.check("perf_stage0_build_flags_and_report", not problems,
                   "default 85% report and explicit --jobs 3 --memory-limit 64MiB report verified; artifacts byte-identical"
                   if not problems else "; ".join(problems))
        self.check("perf_stage0_default_watchdog_report", not watchdog_problems,
                   "default auto policy arms the self-process RSS watchdog at the effective 85% limit (interval 50 ms)"
                   if not watchdog_problems else "; ".join(watchdog_problems))

        # Watchdog enforcement: the stage0 tools below use ~1.6 GB normally, so
        # a 64 MiB effective budget must terminate them cleanly with exit 70 and
        # RES-E-COMPILER-MEMORY (ordinary exit status, not SIGABRT/SIGSEGV).
        watchdog_metrics: dict = {}
        low_cap_problems: list[str] = []
        for tool_name, command, cwd in (
            ("themis-lower", [THEMIS_LOWER, "--memory-limit", "64MiB", "--json",
                              "selfhost/compiler.themis"], ROOT),
            ("themis-build", [THEMIS_BUILD, "--lib", "--memory-limit", "64MiB",
                              "--host-bindings", HOST_BINDINGS,
                              "selfhost/compiler.themis", "-o", work / "watchdog-stage1.o"], ROOT),
            ("themis-check", [THEMIS_CHECK, "--memory-limit", "64MiB",
                              "selfhost/compiler.themis"], ROOT),
        ):
            proc = run_measured(command, cwd=cwd, timeout=180)
            watchdog_metrics[tool_name] = {
                "seconds": proc["wall_seconds"],
                "returncode": proc["returncode"],
                "max_rss_bytes": proc["max_rss_bytes"],
            }
            if proc["returncode"] != 70:
                low_cap_problems.append("%s exit %r, expected ordinary exit 70; stderr=%r" % (
                    tool_name, proc["returncode"], proc["stderr"].strip()[-200:]))
            if "RES-E-COMPILER-MEMORY" not in proc["stderr"]:
                low_cap_problems.append("%s stderr lacks RES-E-COMPILER-MEMORY: %r" % (
                    tool_name, proc["stderr"].strip()[-200:]))
        self.check("perf_stage0_watchdog_low_cap", not low_cap_problems,
                   "themis-lower/themis-build/themis-check under --memory-limit 64MiB exit 70 with RES-E-COMPILER-MEMORY (no signal)"
                   if not low_cap_problems else "; ".join(low_cap_problems))
        self.metrics.setdefault("compiler", {})["watchdog_low_cap"] = watchdog_metrics

        # Process-isolated executable bridge lower bound: spawning a tiny
        # Themis-built executable from a parent process. This is the OS spawn
        # floor the themis-dist exec bridge pays before its 5 ms poll loop; it
        # is context for the async/exec-bridge investigation, not a dist test.
        spawn_samples: list[float] = []
        spawn_problems: list[str] = []
        if default_out.exists():
            for _ in range(30):
                spawn = run_measured([default_out], timeout=30)
                if spawn["returncode"] != 0:
                    spawn_problems.append("spawn exit %d" % spawn["returncode"])
                    break
                spawn_samples.append(spawn["wall_seconds"])
        else:
            spawn_problems.append("min_app executable unavailable")
        self.check("perf_exec_bridge_spawn_floor", not spawn_problems,
                   "30 isolated spawns of the tiny Themis executable exited 0"
                   if not spawn_problems else "; ".join(spawn_problems))
        if not spawn_problems:
            self.metrics["exec_bridge"] = {
                "spawns": len(spawn_samples),
                "total_seconds": sum(spawn_samples),
                "median_seconds": median(spawn_samples),
                "samples_seconds": spawn_samples,
                "median_per_spawn_ms": median(spawn_samples) * 1000.0,
                "note": "lower bound for the themis-dist executable bridge (OS spawn + minimal startup); the bridge adds a 5 ms child poll loop and HTTP dispatch",
            }

        # themis-lower and themis-check flags/report.
        lower_out = work / "min-lowered.tir.json"
        lower_report = work / "lower.resources.json"
        lower = run_measured(
            [THEMIS_LOWER, "--jobs", "2", "--memory-limit", "64MiB",
             "--resource-report", lower_report, "--json", MIN_APP], timeout=300)
        lower_problems: list[str] = []
        if lower["returncode"] != 0:
            lower_problems.append("themis-lower exit %d" % lower["returncode"])
        if "resources policy=explicit jobs=2 jobs_effective=1 units=1 memory_bytes=67108864" not in lower["stderr"]:
            lower_problems.append("themis-lower summary missing: %r" % lower["stderr"][-200:])
        try:
            lower_doc = json.loads(lower["stdout"])
            lower_report_doc = json.loads(lower_report.read_text())
            if lower_report_doc.get("tool") != "themis-lower" or lower_report_doc.get("policy") != "explicit":
                lower_problems.append("themis-lower report identity/policy mismatch")
            if lower_report_doc.get("effective", {}).get("jobs") != 2:
                lower_problems.append("themis-lower report jobs mismatch")
            lower_out.write_text(lower["stdout"])
        except (OSError, ValueError) as exc:
            lower_problems.append("themis-lower output/report parse: %s" % exc)
        if not lower_doc.get("tir_schema_version"):
            lower_problems.append("themis-lower output lacks tir_schema_version")

        check_report = work / "check.resources.json"
        check = run_measured(
            [THEMIS_CHECK, "--jobs", "2", "--memory-limit", "64MiB",
             "--resource-report", check_report, "--check", MIN_APP], timeout=300)
        check_problems: list[str] = []
        if check["returncode"] != 0:
            check_problems.append("themis-check exit %d" % check["returncode"])
        try:
            check_report_doc = json.loads(check_report.read_text())
            if check_report_doc.get("tool") != "themis-check" or check_report_doc.get("effective", {}).get("jobs") != 2:
                check_problems.append("themis-check report mismatch")
        except (OSError, ValueError) as exc:
            check_problems.append("themis-check report parse: %s" % exc)

        tir_report = work / "tir-check.resources.json"
        tir = run_measured(
            [TIR_CHECK, "--jobs", "2", "--memory-limit", "64MiB",
             "--resource-report", tir_report, "--document", lower_out], timeout=300)
        tir_problems: list[str] = []
        if tir["returncode"] != 0:
            tir_problems.append("tir-check exit %d: %s" % (tir["returncode"], tir["stderr"].strip()[-200:]))
        try:
            tir_report_doc = json.loads(tir_report.read_text())
            if tir_report_doc.get("tool") != "tir-check" or tir_report_doc.get("effective", {}).get("jobs") != 2:
                tir_problems.append("tir-check report mismatch")
        except (OSError, ValueError) as exc:
            tir_problems.append("tir-check report parse: %s" % exc)

        all_problems = lower_problems + check_problems + tir_problems
        self.check("perf_stage0_lower_check_tir_flags", not all_problems,
                   "themis-lower/themis-check/tir-check flags and reports verified" if not all_problems else "; ".join(all_problems))

        # Validation matrix: usage errors exit 2 with the RES-E-* code.
        validation_cases = [
            ("themis-build", [THEMIS_BUILD, "--jobs", "0", MIN_APP, "-o", work / "bad"], "RES-E-JOBS-RANGE"),
            ("themis-build", [THEMIS_BUILD, "--jobs", "257", MIN_APP, "-o", work / "bad"], "RES-E-JOBS-RANGE"),
            ("themis-build", [THEMIS_BUILD, "--memory-limit", "32MiB", MIN_APP, "-o", work / "bad"], "RES-E-MEMORY-RANGE"),
            ("themis-build", [THEMIS_BUILD, "--memory-limit", "1.5GiB", MIN_APP, "-o", work / "bad"], "RES-E-MEMORY-FORMAT"),
            ("themis-build", [THEMIS_BUILD, "--jobs", "1", "-j", "2", MIN_APP, "-o", work / "bad"], "RES-E-USAGE-DUPLICATE"),
            ("themis-lower", [THEMIS_LOWER, "--jobs", "0", MIN_APP], "RES-E-JOBS-RANGE"),
            ("themis-lower", [THEMIS_LOWER, "--memory-limit", "32MiB", MIN_APP], "RES-E-MEMORY-RANGE"),
            ("themis-lower", [THEMIS_LOWER, "--memory-limit"], "RES-E-USAGE"),
            ("themis-check", [THEMIS_CHECK, "--jobs", "257", MIN_APP], "RES-E-JOBS-RANGE"),
            ("themis-check", [THEMIS_CHECK, "--memory-limit", "1.5GiB", MIN_APP], "RES-E-MEMORY-FORMAT"),
            ("tir-check", [TIR_CHECK, "--jobs", "0", "--document", MIN_APP], "RES-E-JOBS-RANGE"),
            ("tir-check", [TIR_CHECK, "--memory-limit", "32MiB", "--document", MIN_APP], "RES-E-MEMORY-RANGE"),
        ]
        validation_problems: list[str] = []
        for tool, command, code in validation_cases:
            proc = run_checked(command, timeout=120)
            if proc.returncode != 2 or code not in proc.stderr:
                validation_problems.append("%s %s: rc=%d code=%r stderr=%r" % (
                    tool, " ".join(str(p) for p in command[1:3]), proc.returncode,
                    code, proc.stderr.strip()[-120:]))
        self.check("perf_stage0_flags_validation", not validation_problems,
                   "%d/%d usage errors exit 2 with their RES-E code" % (
                       len(validation_cases) - len(validation_problems), len(validation_cases))
                   if not validation_problems else "; ".join(validation_problems[:4]))

        help_problems: list[str] = []
        for tool, path in (("themis-build", THEMIS_BUILD), ("themis-lower", THEMIS_LOWER), ("themis-check", THEMIS_CHECK)):
            proc = run_checked([path, "--help"], timeout=120)
            if proc.returncode != 0:
                help_problems.append("%s --help exit %d" % (tool, proc.returncode))
            for needle in ("--jobs", "--memory-limit", "--resource-report"):
                if needle not in proc.stdout:
                    help_problems.append("%s --help lacks %s" % (tool, needle))
        self.check("perf_stage0_flags_help", not help_problems,
                   "themis-build/themis-lower/themis-check help lists --jobs/--memory-limit/--resource-report"
                   if not help_problems else "; ".join(help_problems))

        # Parallel --separate workspace build: determinism across jobs and
        # bounded make-like speedup on independent module objects.
        j1 = work / "parallel-j1"
        j3 = work / "parallel-j3"
        jobs_samples: dict[str, list[float]] = {"1": [], "3": []}
        rss_samples: dict[str, list[int]] = {"1": [], "3": []}
        parallel_ok = True
        parallel_problems: list[str] = []
        for jobs in ("1", "3"):
            out_dir = j1 if jobs == "1" else j3
            samples = []
            rss = []
            for _ in range(FAST_REPEATS):
                proc = run_measured(
                    [THEMIS_BUILD, "--workspace", PARALLEL_WORKSPACE, "--separate",
                     "--jobs", jobs, "--memory-limit", "256MiB",
                     "--emit-module-objects", out_dir / "objects",
                     "-o", out_dir / "app"], timeout=300)
                if proc["returncode"] != 0:
                    parallel_ok = False
                    parallel_problems.append("jobs=%s exit %d: %s" % (
                        jobs, proc["returncode"], proc["stderr"].strip()[-200:]))
                    break
                samples.append(proc["wall_seconds"])
                rss.append(proc["max_rss_bytes"])
            if samples:
                jobs_samples[jobs] = samples
                rss_samples[jobs] = rss
        if parallel_ok and j1.joinpath("app").exists() and j3.joinpath("app").exists():
            if sha256_file(j1 / "app") != sha256_file(j3 / "app"):
                parallel_ok = False
                parallel_problems.append("executable differs between jobs=1 and jobs=3")
            objects1 = sorted((j1 / "objects").glob("*.o")) if (j1 / "objects").exists() else []
            objects3 = sorted((j3 / "objects").glob("*.o")) if (j3 / "objects").exists() else []
            if len(objects1) != 3 or len(objects3) != 3:
                parallel_ok = False
                parallel_problems.append("expected 3 module objects, got %d/%d" % (len(objects1), len(objects3)))
            else:
                for left, right in zip(objects1, objects3):
                    if left.name != right.name or sha256_file(left) != sha256_file(right):
                        parallel_ok = False
                        parallel_problems.append("module object differs: %s" % left.name)
                        break
        else:
            parallel_ok = False
        self.check("perf_parallel_separate_build", parallel_ok,
                   "3 module objects and executable byte-identical for --jobs 1 vs 3"
                   if parallel_ok else "; ".join(parallel_problems))
        if parallel_ok:
            t1 = median(jobs_samples["1"])
            t3 = median(jobs_samples["3"])
            self.metrics["workspace_parallel"] = {
                "modules": 3,
                "jobs_1_seconds": t1,
                "jobs_3_seconds": t3,
                "jobs_1_samples_seconds": jobs_samples["1"],
                "jobs_3_samples_seconds": jobs_samples["3"],
                "jobs_1_peak_rss_bytes": max(rss_samples["1"]),
                "jobs_3_peak_rss_bytes": max(rss_samples["3"]),
                "speedup": (t1 / t3) if t3 > 0 else 0.0,
                "note": "cached tiny 3-module workspace; per-build clang startup and link dominate; artifact bytes equal across jobs",
            }

    # -- parallel --separate memory admission (task-66) -----------------
    def parallel_admission(self) -> None:
        work = self.work / "parallel_admission"
        work.mkdir(parents=True, exist_ok=True)
        metrics: dict = {}
        self.metrics["parallel_admission"] = metrics
        warning_prefix = "themis-build: RES-W-MEMORY-PRESSURE"
        refusal_prefix = "themis-build: RES-E-UNIT-TOO-LARGE"

        def comparison_problems(label: str, reference: Path, candidate: Path) -> list[str]:
            problems: list[str] = []
            if not reference.joinpath("app").exists() or not candidate.joinpath("app").exists():
                return ["%s: executable missing" % label]
            if sha256_file(reference / "app") != sha256_file(candidate / "app"):
                problems.append("%s: executable differs" % label)
            ref_objects = sorted((reference / "objects").glob("*.o"))
            cand_objects = sorted((candidate / "objects").glob("*.o"))
            if not ref_objects or [p.name for p in ref_objects] != [p.name for p in cand_objects]:
                problems.append("%s: module object set differs (%d vs %d)" % (
                    label, len(ref_objects), len(cand_objects)))
            else:
                for left, right in zip(ref_objects, cand_objects):
                    if sha256_file(left) != sha256_file(right):
                        problems.append("%s: module object differs: %s" % (label, left.name))
                        break
            return problems

        # 1) Tiny budget on the 3-module fixture: admission reduces concurrency
        # to one module at a time (two 32 MiB reservations exceed the 56 MiB
        # capacity at --memory-limit 64MiB) and emits a deterministic warning,
        # while outputs stay byte-identical to the normal budget run.
        tiny_ref = work / "tiny-reference"
        tiny_cap = work / "tiny-64mib"
        tiny_cap2 = work / "tiny-64mib-repeat"
        tiny_commands = (
            ("reference", tiny_ref, "256MiB"),
            ("tiny", tiny_cap, "64MiB"),
            ("tiny-repeat", tiny_cap2, "64MiB"),
        )
        tiny_runs: dict[str, dict] = {}
        tiny_problems: list[str] = []
        for label, out_dir, memory in tiny_commands:
            out_dir.mkdir(parents=True, exist_ok=True)
            proc = run_measured(
                [THEMIS_BUILD, "--workspace", PARALLEL_WORKSPACE, "--separate",
                 "--jobs", "3", "--memory-limit", memory,
                 "--emit-module-objects", out_dir / "objects", "-o", out_dir / "app"],
                timeout=300)
            tiny_runs[label] = proc
            if proc["returncode"] != 0:
                tiny_problems.append("%s exit %d: %s" % (
                    label, proc["returncode"], proc["stderr"].strip()[-250:]))
        if not tiny_problems:
            if "RES-W-MEMORY-PRESSURE" in tiny_runs["reference"]["stderr"]:
                tiny_problems.append("normal 256MiB run unexpectedly emitted pressure warning")
            tiny_warnings = [line for line in tiny_runs["tiny"]["stderr"].splitlines()
                             if line.startswith(warning_prefix)]
            repeat_warnings = [line for line in tiny_runs["tiny-repeat"]["stderr"].splitlines()
                               if line.startswith(warning_prefix)]
            if len(tiny_warnings) != 1:
                tiny_problems.append("expected one deterministic pressure warning, got %r" % tiny_warnings)
            elif not (("jobs=3" in tiny_warnings[0])
                      and ("capacity=58720256" in tiny_warnings[0])
                      and ("estimate_table=res-estimates-v1" in tiny_warnings[0])):
                tiny_problems.append("pressure warning lacks expected fields: %s" % tiny_warnings[0])
            if tiny_warnings != repeat_warnings:
                tiny_problems.append("pressure warning differs between repeated runs")
            tiny_problems.extend(comparison_problems("tiny budget", tiny_ref, tiny_cap))
            tiny_problems.extend(comparison_problems("tiny budget repeat", tiny_ref, tiny_cap2))
        self.check("perf_parallel_admission_tiny_budget", not tiny_problems,
                   "3-module --separate build at --memory-limit 64MiB reduces admission to one module at a time, deterministic RES-W-MEMORY-PRESSURE warning, outputs byte-identical to 256MiB"
                   if not tiny_problems else "; ".join(tiny_problems))
        metrics["tiny_budget"] = {
            "memory_limit_bytes": 67108864,
            "capacity_bytes": 58720256,
            "jobs": 3,
            "reference_seconds": tiny_runs.get("reference", {}).get("wall_seconds", 0.0),
            "tiny_seconds": tiny_runs.get("tiny", {}).get("wall_seconds", 0.0),
            "tiny_peak_rss_bytes": tiny_runs.get("tiny", {}).get("max_rss_bytes", 0),
            "warning": ("RES-W-MEMORY-PRESSURE" in tiny_runs.get("tiny", {}).get("stderr", "")),
        }

        # 2) Many modules: a 10-module chain with --jobs 8 and a 256MiB budget
        # holds at most seven 32MiB-base reservations, so admission pauses some
        # workers yet every module object and the executable match jobs=1.
        many = work / "many"
        (many / "src").mkdir(parents=True, exist_ok=True)
        many_modules = []
        for index in range(10):
            module_id = "perf.many.m%d" % index
            path = "m%d.themis" % index
            if index == 0:
                source = (
                    'module m0 id "perf.many.m0" generation 1 aliasing tree_borrows do\n'
                    "  export version 1 fn value () -> Int effects none do\n"
                    "    ret 0\n"
                    "  end\n"
                    "end\n"
                )
            elif index < 9:
                source = (
                    'module m%d id "%s" generation 1 aliasing tree_borrows do\n'
                    '  import "perf.many.m%d" as prev\n'
                    "  export version 1 fn value () -> Int effects none do\n"
                    "    ret prev.value() add 1\n"
                    "  end\n"
                    "end\n"
                ) % (index, module_id, index - 1)
            else:
                source = (
                    'module m9 id "perf.many.m9" generation 1 aliasing tree_borrows do\n'
                    '  import "perf.many.m8" as prev\n'
                    "  export version 1 fn themis_main () -> Int effects none do\n"
                    "    ret prev.value() add 1\n"
                    "  end\n"
                    "end\n"
                )
            (many / "src" / path).write_text(source)
            many_modules.append({"id": module_id, "path": "src/" + path})
        (many / "themis.manifest.json").write_text(json.dumps({
            "schema_version": "themis.package_manifest.v1.1",
            "name": "perf_many",
            "version": "0.1.0",
            "modules": many_modules,
        }, indent=2) + "\n")
        many_1 = work / "many-jobs1"
        many_8 = work / "many-jobs8"
        many_problems: list[str] = []
        many_runs: dict[str, dict] = {}
        for jobs, out_dir in (("1", many_1), ("8", many_8)):
            out_dir.mkdir(parents=True, exist_ok=True)
            proc = run_measured(
                [THEMIS_BUILD, "--workspace", many, "--separate",
                 "--jobs", jobs, "--memory-limit", "256MiB",
                 "--emit-module-objects", out_dir / "objects", "-o", out_dir / "app"],
                timeout=300)
            many_runs[jobs] = proc
            if proc["returncode"] != 0:
                many_problems.append("jobs=%s exit %d: %s" % (
                    jobs, proc["returncode"], proc["stderr"].strip()[-250:]))
        if not many_problems:
            if "RES-W-MEMORY-PRESSURE" in many_runs["1"]["stderr"]:
                many_problems.append("jobs=1 unexpectedly emitted pressure warning")
            warnings = [line for line in many_runs["8"]["stderr"].splitlines()
                        if line.startswith(warning_prefix)]
            if not warnings or "jobs=8" not in warnings[0] or "modules=10" not in warnings[0]:
                many_problems.append("jobs=8 expected pressure warning with jobs=8/modules=10, got %r" % warnings)
            many_problems.extend(comparison_problems("many modules", many_1, many_8))
            objects = sorted((many_8 / "objects").glob("*.o"))
            if len(objects) != 10:
                many_problems.append("expected 10 module objects, got %d" % len(objects))
        self.check("perf_parallel_admission_many_modules", not many_problems,
                   "10-module --separate build at --jobs 8 / 256MiB admits under the budget, emits pressure warning, and matches jobs=1 objects/executable"
                   if not many_problems else "; ".join(many_problems))
        t1 = many_runs.get("1", {}).get("wall_seconds", 0.0)
        t8 = many_runs.get("8", {}).get("wall_seconds", 0.0)
        metrics["many_modules"] = {
            "modules": 10,
            "jobs": 8,
            "memory_limit_bytes": 268435456,
            "capacity_bytes": 241591911,
            "jobs_1_seconds": t1,
            "jobs_8_seconds": t8,
            "speedup": (t1 / t8) if t8 > 0 else 0.0,
            "jobs_8_peak_rss_bytes": many_runs.get("8", {}).get("max_rss_bytes", 0),
            "warning": ("RES-W-MEMORY-PRESSURE" in many_runs.get("8", {}).get("stderr", "")),
        }

        # 3) Large TIR under a small budget: one module's reservation exceeds
        # budget minus driver reserve. Refuse before creating object/output
        # paths or starting any clang child, with a deterministic diagnostic and
        # run-class exit 1, and record the primary code in the resource report.
        large = work / "large"
        (large / "src").mkdir(parents=True, exist_ok=True)
        function_count = 2000
        big_lines = ['module big id "perf.large.big" generation 1 aliasing tree_borrows do']
        for index in range(function_count):
            big_lines.append("  export version 1 fn f%d (x: Int) -> Int effects none do" % index)
            big_lines.append("    ret x add %d" % (index + 1))
            big_lines.append("  end")
        big_lines.append("end")
        (large / "src" / "big.themis").write_text("\n".join(big_lines) + "\n")
        (large / "src" / "app.themis").write_text(
            'module app id "perf.large.app" generation 1 aliasing tree_borrows do\n'
            '  import "perf.large.big" as big\n'
            "  export version 1 fn themis_main () -> Int effects none do\n"
            "    ret big.f0(1)\n"
            "  end\n"
            "end\n")
        (large / "themis.manifest.json").write_text(json.dumps({
            "schema_version": "themis.package_manifest.v1.1",
            "name": "perf_large",
            "version": "0.1.0",
            "modules": [
                {"id": "perf.large.big", "path": "src/big.themis"},
                {"id": "perf.large.app", "path": "src/app.themis"},
            ],
        }, indent=2) + "\n")
        refusal_problems: list[str] = []
        refusal_runs: dict[str, dict] = {}
        refusal_report = work / "refusal.resources.json"
        for label, out_root, report_path in (
            ("first", work / "refusal", refusal_report),
            ("repeat", work / "refusal-repeat", work / "refusal-repeat.resources.json"),
        ):
            if out_root.exists():
                shutil.rmtree(out_root)
            proc = run_measured(
                [THEMIS_BUILD, "--workspace", large, "--separate",
                 "--jobs", "3", "--memory-limit", "256MiB",
                 "--resource-report", report_path,
                 "--emit-module-objects", out_root / "objects", "-o", out_root / "app"],
                timeout=300)
            refusal_runs[label] = proc
            if label == "first":
                if proc["returncode"] != 1:
                    refusal_problems.append("exit %d expected 1; stderr=%s" % (
                        proc["returncode"], proc["stderr"].strip()[-300:]))
                diagnostics = [line for line in proc["stderr"].splitlines()
                               if line.startswith(refusal_prefix)]
                if len(diagnostics) != 1:
                    refusal_problems.append("expected one refusal diagnostic, got %r" % diagnostics)
                else:
                    diagnostic = diagnostics[0]
                    if not (("module `perf.large.big`" in diagnostic)
                            and ("tir_bytes=" in diagnostic)
                            and ("admission capacity is 241591911 bytes" in diagnostic)
                            and ("refusing before starting any clang child" in diagnostic)
                            and ("estimate_table=res-estimates-v1" in diagnostic)):
                        refusal_problems.append("refusal diagnostic lacks expected fields: %s" % diagnostic)
                if out_root.exists():
                    refusal_problems.append("refused build created output/object path %s" % out_root)
                if "RES-E-COMPILER-MEMORY" in proc["stderr"]:
                    refusal_problems.append("watchdog fired before admission refusal")
                try:
                    report = json.loads(report_path.read_text())
                    result = report.get("result", {})
                    if result.get("exit_status") != 1 or result.get("primary_code") != "RES-E-UNIT-TOO-LARGE":
                        refusal_problems.append("resource report result=%r expected exit_status=1 primary_code=RES-E-UNIT-TOO-LARGE" % result)
                except (OSError, ValueError) as exc:
                    refusal_problems.append("cannot parse refusal resource report: %s" % exc)
            else:
                first_diag = [line for line in refusal_runs["first"]["stderr"].splitlines()
                              if line.startswith(refusal_prefix)]
                repeat_diag = [line for line in proc["stderr"].splitlines()
                               if line.startswith(refusal_prefix)]
                if proc["returncode"] != 1 or first_diag != repeat_diag:
                    refusal_problems.append("repeated refusal not deterministic: rc=%d diag=%r" % (
                        proc["returncode"], repeat_diag))
        self.check("perf_parallel_admission_refusal", not refusal_problems,
                   "large-TIR module under 256MiB budget refused before clang with RES-E-UNIT-TOO-LARGE exit 1, deterministic diagnostic, no output/object paths, report primary code recorded"
                   if not refusal_problems else "; ".join(refusal_problems))
        metrics["refusal"] = {
            "modules": 2,
            "functions": function_count,
            "jobs": 3,
            "memory_limit_bytes": 268435456,
            "capacity_bytes": 241591911,
            "returncode": refusal_runs.get("first", {}).get("returncode", 0),
            "seconds": refusal_runs.get("first", {}).get("wall_seconds", 0.0),
            "primary_code": "RES-E-UNIT-TOO-LARGE",
            "output_created": (work / "refusal").exists(),
        }

    # -- app allocator --------------------------------------------------
    def app_allocator_workloads(self) -> None:
        allocator_src = (ROOT / "std" / "mem" / "allocator.themis").read_text()
        stripped = allocator_src.rstrip()
        if not stripped.endswith("end"):
            self.check("perf_app_allocator_build", False, "std.mem.allocator source does not end with module end")
            return
        base = stripped[:-3].rstrip()
        fixtures = {
            "hold_64mib": """
  export version 1 fn themis_main () -> Int effects memory_mutate do
    let r: Result <Int, Text> = allocate(0, 67108864, 8)
    let p: Int = match r { ok(v) -> v, err(_) -> 0 }
    let rel: Result <Unit, Text> = if p gt 0 then release(0, p, 67108864, 8) else err("STD-E-MEM-01")
    let ok: Bool = match rel { ok(_) -> true, err(_) -> false }
    ret if (p gt 0) and ok then 0 else 1
  end
""",
            "churn_512x4mib": """
  fn churn (n: Int) -> Int effects memory_mutate do
    let r: Result <Int, Text> = allocate(0, 4194304, 8)
    let p: Int = match r { ok(v) -> v, err(_) -> 0 }
    let rel: Result <Unit, Text> = if p gt 0 then release(0, p, 4194304, 8) else err("STD-E-MEM-01")
    let ok: Bool = match rel { ok(_) -> true, err(_) -> false }
    ret if not ok then 1 else if n le 0 then 0 else churn(n sub 1)
  end
  export version 1 fn themis_main () -> Int effects memory_mutate do
    ret churn(512)
  end
""",
        }
        built: dict[str, Path] = {}
        problems: list[str] = []
        for name, tail in fixtures.items():
            directory = self.work / ("app-" + name)
            directory.mkdir(parents=True, exist_ok=True)
            (directory / "fixture.themis").write_text(base + "\n" + tail + "\nend\n")
            exe = directory / "fixture"
            build = run_checked(
                [THEMIS_BUILD, "--host-bindings", HOST_BINDINGS, "fixture.themis", "-o", "fixture"],
                cwd=directory, timeout=300,
            )
            if build.returncode != 0 or not exe.exists():
                problems.append("%s build failed: %s" % (name, (build.stderr or build.stdout).strip()[-300:]))
            else:
                built[name] = exe
        self.check("perf_app_allocator_build", not problems,
                   "2 native Themis allocator fixtures built against std.mem.allocator" if not problems else "; ".join(problems))
        if problems:
            return
        hold_samples, hold_rss = [], []
        churn_samples, churn_rss = [], []
        wrapper_samples = []
        run_problems: list[str] = []
        for _ in range(FAST_REPEATS):
            proc = run_measured([built["hold_64mib"]], timeout=120)
            if proc["returncode"] != 0:
                run_problems.append("hold exit %d" % proc["returncode"])
            hold_samples.append(proc["wall_seconds"])
            hold_rss.append(proc["max_rss_bytes"])
            proc = run_measured([built["churn_512x4mib"]], timeout=120)
            if proc["returncode"] != 0:
                run_problems.append("churn exit %d" % proc["returncode"])
            churn_samples.append(proc["wall_seconds"])
            churn_rss.append(proc["max_rss_bytes"])
            proc = run_measured([THEMIS_RUN, built["churn_512x4mib"]], timeout=120)
            if proc["returncode"] != 0:
                run_problems.append("wrapper churn exit %d" % proc["returncode"])
            wrapper_samples.append(proc["wall_seconds"])
        self.check("perf_app_allocator_runs", not run_problems,
                   "hold 64MiB, churn 512x4MiB and wrapper-wrapped churn exit 0"
                   if not run_problems else "; ".join(run_problems))
        if not run_problems:
            self.metrics["app_runtime"] = {
                "allocator_hold_64mib": {
                    "seconds": median(hold_samples),
                    "samples_seconds": hold_samples,
                    "peak_rss_bytes": max(hold_rss),
                    "ops": 2,
                },
                "allocator_churn_512x4mib": {
                    "seconds": median(churn_samples),
                    "samples_seconds": churn_samples,
                    "peak_rss_bytes": max(churn_rss),
                    "allocation_bytes": 512 * 4 * 1024 * 1024,
                    "allocation_ops_per_second": (512 * 2) / median(churn_samples) if median(churn_samples) > 0 else 0.0,
                },
                "wrapper_themis_run_churn_512x4mib": {
                    "seconds": median(wrapper_samples),
                    "samples_seconds": wrapper_samples,
                    "overhead_seconds": median(wrapper_samples) - median(churn_samples),
                },
            }

    # -- runtime bench (scheduler, zero-copy, TLS, TCP) ----------------
    def runtime_bench_workloads(self) -> None:
        if self.bench is None:
            self.check("perf_runtime_bench_workloads", False, "runtime-bench fixture unavailable")
            return
        bench = self.bench

        # Scheduler throughput: explicit spawn/join batches.
        scheduler_metrics = None
        scheduler_problems: list[str] = []
        scheduler_samples: list[float] = []
        scheduler_rss: list[int] = []
        scheduler_env = {"THEMIS_RESOURCE_JOBS": "8", "THEMIS_RESOURCE_MAX_TASKS": "256"}
        for _ in range(FAST_REPEATS):
            proc = run_measured(
                [bench, "scheduler", "--tasks", "262144", "--batch", "64"],
                env=scheduler_env, timeout=300,
            )
            try:
                doc = json.loads(proc.stdout.strip().splitlines()[-1])
            except (ValueError, IndexError):
                scheduler_problems.append("scheduler output not JSON: %r" % proc.stdout[-200:])
                break
            if proc["returncode"] != 0 or doc.get("tasks") != 262144 or doc.get("joined") != 262144:
                scheduler_problems.append("scheduler rc=%d doc=%r" % (proc["returncode"], doc))
                break
            if doc.get("refused") != 0 or doc.get("bad_join") != 0:
                scheduler_problems.append("scheduler refused/bad_join: %r" % doc)
                break
            scheduler_samples.append(proc["wall_seconds"])
            scheduler_rss.append(proc["max_rss_bytes"])
        self.check("perf_scheduler_explicit_tasks", not scheduler_problems,
                   "262144 explicit tasks joined in 64-task batches; refused=0 bad_join=0"
                   if not scheduler_problems else "; ".join(scheduler_problems))
        if not scheduler_problems:
            seconds = median(scheduler_samples)
            scheduler_metrics = {
                "tasks": 262144,
                "batch": 64,
                "workers": 8,
                "max_tasks": 256,
                "seconds": seconds,
                "samples_seconds": scheduler_samples,
                "peak_rss_bytes": max(scheduler_rss),
                "tasks_per_second": 262144 / seconds if seconds > 0 else 0.0,
            }
            self.metrics["scheduler"] = scheduler_metrics

        # Zero-copy large reads: direct (1 MiB chunks) vs host-buffer fallback
        # (64 KiB chunks), both over a cached 8 MiB file for 2 GiB per mode.
        file_size = 8 * 1024 * 1024
        iterations = 256
        expected_bytes = file_size * iterations
        data_file = self.work / "perf-read-8mib.bin"
        data_file.write_bytes(b"Z" * file_size)
        fs_metrics: dict = {}
        fs_problems: list[str] = []
        for mode, chunk in (("direct", 1024 * 1024), ("fallback", 65536)):
            samples: list[float] = []
            rss: list[int] = []
            for _ in range(FAST_REPEATS):
                proc = run_measured(
                    [bench, "fs", "--file", data_file, "--iterations", str(iterations),
                     "--chunk-size", str(chunk), "--mode", mode], timeout=300,
                )
                try:
                    doc = json.loads(proc.stdout.strip().splitlines()[-1])
                except (ValueError, IndexError):
                    fs_problems.append("%s output not JSON: %r" % (mode, proc.stdout[-200:]))
                    break
                if (proc["returncode"] != 0 or doc.get("bytes_read") != expected_bytes
                        or doc.get("eof_reads") != iterations):
                    fs_problems.append("%s rc=%d doc=%r expected_bytes=%d" % (
                        mode, proc["returncode"], doc, expected_bytes))
                    break
                samples.append(proc["wall_seconds"])
                rss.append(proc["max_rss_bytes"])
            if samples:
                fs_metrics[mode] = {
                    "iterations": iterations,
                    "bytes_read": expected_bytes,
                    "chunk_size": chunk,
                    "seconds": median(samples),
                    "samples_seconds": samples,
                    "peak_rss_bytes": max(rss),
                    "mib_per_second": (expected_bytes / (1024 * 1024)) / median(samples)
                    if median(samples) > 0 else 0.0,
                }
        self.check("perf_zero_copy_large_read", not fs_problems,
                   "2 GiB direct (1 MiB chunks) and 2 GiB host-buffer fallback (64 KiB chunks) counters verified"
                   if not fs_problems else "; ".join(fs_problems))
        if not fs_problems and "direct" in fs_metrics and "fallback" in fs_metrics:
            fs_metrics["direct_vs_fallback_speedup"] = (
                fs_metrics["fallback"]["seconds"] / fs_metrics["direct"]["seconds"]
                if fs_metrics["direct"]["seconds"] > 0 else 0.0)
            self.metrics["zero_copy"] = fs_metrics

        # TLS loopback handshakes.
        tls_samples, tls_rss = [], []
        tls_problems: list[str] = []
        for _ in range(FAST_REPEATS):
            proc = run_measured([bench, "tls", "--iterations", "512"], timeout=300)
            try:
                doc = json.loads(proc.stdout.strip().splitlines()[-1])
            except (ValueError, IndexError):
                tls_problems.append("tls output not JSON: %r" % proc.stdout[-200:])
                break
            if proc["returncode"] != 0 or doc.get("handshakes") != 512:
                tls_problems.append("tls rc=%d doc=%r" % (proc["returncode"], doc))
                break
            tls_samples.append(proc["wall_seconds"])
            tls_rss.append(proc["max_rss_bytes"])
        self.check("perf_tls_loopback_handshakes", not tls_problems,
                   "512 TLS loopback handshakes completed" if not tls_problems else "; ".join(tls_problems))
        if not tls_problems:
            seconds = median(tls_samples)
            self.metrics["tls"] = {
                "handshakes": 512,
                "seconds": seconds,
                "samples_seconds": tls_samples,
                "peak_rss_bytes": max(tls_rss),
                "handshakes_per_second": 512 / seconds if seconds > 0 else 0.0,
            }

        # TCP loopback transfer.
        tcp_bytes = 1024 * 1024 * 1024
        tcp_samples, tcp_rss = [], []
        tcp_problems: list[str] = []
        for _ in range(FAST_REPEATS):
            proc = run_measured(
                [bench, "tcp", "--bytes", str(tcp_bytes), "--chunk-size", "65536"], timeout=300)
            try:
                doc = json.loads(proc.stdout.strip().splitlines()[-1])
            except (ValueError, IndexError):
                tcp_problems.append("tcp output not JSON: %r" % proc.stdout[-200:])
                break
            if (proc["returncode"] != 0 or doc.get("bytes_sent") != tcp_bytes
                    or doc.get("bytes_received") != tcp_bytes):
                tcp_problems.append("tcp rc=%d doc=%r" % (proc["returncode"], doc))
                break
            tcp_samples.append(proc["wall_seconds"])
            tcp_rss.append(proc["max_rss_bytes"])
        self.check("perf_network_tcp_loopback", not tcp_problems,
                   "1 GiB loopback TCP transfer sent/received" if not tcp_problems else "; ".join(tcp_problems))
        if not tcp_problems:
            seconds = median(tcp_samples)
            self.metrics["network"] = {
                "bytes": tcp_bytes,
                "chunk_size": 65536,
                "seconds": seconds,
                "samples_seconds": tcp_samples,
                "peak_rss_bytes": max(tcp_rss),
                "mib_per_second": (tcp_bytes / (1024 * 1024)) / seconds if seconds > 0 else 0.0,
            }

    # -- production archive before/after ---------------------------------
    def archive_bench_workloads(self) -> None:
        """Build opt0 and opt2+cgu1 archives, verify determinism/symbols and
        benchmark the C ABI runtime through the archive itself (scheduler,
        allocator, direct/fallback fs, TLS, TCP). Timings are baseline-only
        (BEFORE=opt0 vs AFTER=production); checks assert counters, symbols and
        byte-deterministic archive output."""
        work = self.work / "archive"
        work.mkdir(parents=True, exist_ok=True)
        archive_problems: list[str] = []

        build_rs = (ROOT / "compiler" / "crates" / "llvm" / "build.rs").read_text()
        bootstrap = (ROOT / "scripts" / "selfhost-bootstrap.sh").read_text()
        if 'arg("opt-level=2")' not in build_rs or 'arg("codegen-units=1")' not in build_rs:
            archive_problems.append("compiler/crates/llvm/build.rs does not compile host-runtime with opt-level=2/codegen-units=1")
        if "opt-level=2 -C codegen-units=1" not in bootstrap:
            archive_problems.append("scripts/selfhost-bootstrap.sh does not use opt-level=2/codegen-units=1")

        def build_archive(directory: Path, flags: list[str]) -> dict:
            directory.mkdir(parents=True, exist_ok=True)
            output = directory / "libthemis_host_runtime.a"
            proc = run_measured(
                [find_rustc(), "--crate-name", "themis_host_runtime", "--edition", "2021",
                 "--crate-type", "staticlib", *flags, "-o", output, HOST_RUNTIME_SRC],
                timeout=600,
            )
            if proc["returncode"] != 0 or not output.exists():
                raise RuntimeError("rustc archive failed: %s" % proc["stderr"].strip()[-300:])
            return {
                "path": output,
                "seconds": proc["wall_seconds"],
                "max_rss_bytes": proc["max_rss_bytes"],
                "bytes": output.stat().st_size,
                "sha256": sha256_file(output),
            }

        try:
            prod_a = build_archive(work / "prod-a", ARCHIVE_PROD_FLAGS)
            prod_b = build_archive(work / "prod-b", ARCHIVE_PROD_FLAGS)
            opt0 = build_archive(work / "opt0", ARCHIVE_OPT0_FLAGS)
        except Exception as exc:  # noqa: BLE001
            archive_problems.append("archive build failed: %s" % exc)
            prod_a = prod_b = opt0 = None

        if prod_a and prod_b and opt0:
            if prod_a["sha256"] != prod_b["sha256"]:
                archive_problems.append("production archive is not byte-deterministic across builds")
            if prod_a["sha256"] == opt0["sha256"]:
                archive_problems.append("production archive equals the opt-level=0 archive")
            if prod_b["sha256"] != prod_a["sha256"]:
                archive_problems.append("prod-b hash mismatch")
            nm = run_checked(["/usr/bin/nm", str(prod_a["path"])], timeout=60)
            symbols = set()
            for line in nm.stdout.splitlines():
                parts = line.split()
                if len(parts) >= 3 and parts[-2] == "T" and parts[-1].startswith("_themis_rt_"):
                    symbols.add(parts[-1])
            if len(symbols) != 69:
                archive_problems.append("production archive exports %d _themis_rt_ symbols, expected 69" % len(symbols))
        self.check("perf_host_runtime_archive_optimized", not archive_problems,
                   "opt-level=2/codegen-units=1 wired in build.rs + bootstrap; archive repeat-build byte-identical (%d bytes, sha %s); 69 ABI 0.6.0 symbols; differs from opt0"
                   % (prod_a["bytes"], prod_a["sha256"][:16]) if not archive_problems and prod_a else "; ".join(archive_problems))
        if archive_problems or not prod_a:
            return

        benches: dict[str, Path] = {}
        build_problems: list[str] = []
        for tag, item in (("opt0", opt0), ("opt2", prod_a)):
            exe = work / ("archive-bench-" + tag)
            proc = run_checked(
                ["/usr/bin/clang", "-target", "arm64-apple-macosx14.0.0", "-O2",
                 ARCHIVE_BENCH_SRC, item["path"], "-pthread",
                 "-framework", "Security", "-framework", "CoreFoundation", "-o", exe],
                timeout=300,
            )
            if proc.returncode != 0 or not exe.exists():
                build_problems.append("archive-bench %s link failed: %s" % (tag, (proc.stderr or proc.stdout).strip()[-300:]))
            else:
                benches[tag] = exe
        if build_problems:
            self.check("perf_archive_bench", False, "; ".join(build_problems))
            return

        certs = ROOT / "compiler" / "crates" / "host-runtime" / "tests" / "certs"
        data_file = work / "read-8mib.bin"
        data_file.write_bytes(b"Z" * (8 * 1024 * 1024))
        fs_bytes = 8 * 1024 * 1024 * 128

        def workload_command(tag: str, kind: str) -> list[str]:
            exe = benches[tag]
            if kind == "scheduler":
                return [exe, "scheduler", "262144"]
            if kind == "alloc":
                return [exe, "alloc", "4096"]
            if kind == "fs_direct":
                return [exe, "fs", data_file, "128", "1048576", "direct"]
            if kind == "fs_fallback":
                return [exe, "fs", data_file, "128", "65536", "fallback"]
            if kind == "tls":
                return [exe, "tls", certs / "server.crt", certs / "server.key", certs / "ca.crt", "256"]
            if kind == "tcp":
                return [exe, "tcp", "1073741824", "65536"]
            raise ValueError(kind)

        def expected_counters(kind: str, doc: dict) -> list[str]:
            wrong = []
            if kind == "scheduler":
                if doc.get("tasks") != 262144 or doc.get("joined") != 262144 or doc.get("refused") != 0 or doc.get("bad_join") != 0:
                    wrong.append("scheduler counters=%r" % doc)
            elif kind == "alloc":
                if doc.get("ops") != 8192 or doc.get("bytes") != 4096 * 4 * 1024 * 1024:
                    wrong.append("alloc counters=%r" % doc)
            elif kind in ("fs_direct", "fs_fallback"):
                if doc.get("bytes_read") != fs_bytes or doc.get("eof_reads") != 128 or doc.get("closed") != 0:
                    wrong.append("%s counters=%r" % (kind, doc))
            elif kind == "tls":
                if doc.get("handshakes") != 256:
                    wrong.append("tls counters=%r" % doc)
            elif kind == "tcp":
                if doc.get("bytes_sent") != 1073741824 or doc.get("bytes_received") != 1073741824 or doc.get("closed") != 1:
                    wrong.append("tcp counters=%r" % doc)
            return wrong

        kinds = ["scheduler", "alloc", "fs_direct", "fs_fallback", "tls", "tcp"]
        counters_problems: list[str] = []
        measured: dict[str, dict] = {"opt0": {}, "opt2": {}}
        for tag in ("opt0", "opt2"):
            for kind in kinds:
                samples: list[float] = []
                rss: list[int] = []
                for _ in range(FAST_REPEATS):
                    proc = run_measured(
                        workload_command(tag, kind),
                        env={"THEMIS_RESOURCE_JOBS": "8", "THEMIS_RESOURCE_MAX_TASKS": "256"}
                        if kind == "scheduler" else None,
                        timeout=600,
                    )
                    try:
                        doc = json.loads(proc["stdout"].strip().splitlines()[-1])
                    except (ValueError, IndexError):
                        counters_problems.append("%s/%s output not JSON: %r" % (tag, kind, proc["stdout"][-200:]))
                        break
                    if proc["returncode"] != 0:
                        counters_problems.append("%s/%s exit %d: %s" % (tag, kind, proc["returncode"], proc["stderr"].strip()[-200:]))
                        break
                    wrong = expected_counters(kind, doc)
                    if wrong:
                        counters_problems.extend("%s/%s %s" % (tag, kind, w) for w in wrong)
                        break
                    samples.append(proc["wall_seconds"])
                    rss.append(proc["max_rss_bytes"])
                if samples:
                    measured[tag][kind] = {
                        "seconds": median(samples),
                        "samples_seconds": samples,
                        "peak_rss_bytes": max(rss),
                    }
        self.check("perf_archive_bench", not counters_problems,
                   "opt0 and opt2 archives: scheduler/alloc/fs direct+fallback/TLS/TCP counters verified"
                   if not counters_problems else "; ".join(counters_problems[:4]))

        speedups = {}
        for kind in kinds:
            before = measured["opt0"].get(kind)
            after = measured["opt2"].get(kind)
            if before and after and after["seconds"] > 0:
                speedups[kind] = before["seconds"] / after["seconds"]
        self.metrics["archive_runtime"] = {
            "before_opt0": measured["opt0"],
            "after_opt2_cgu1": measured["opt2"],
            "speedups": speedups,
            "archive": {
                "opt0": {"bytes": opt0["bytes"], "sha256": opt0["sha256"],
                          "build_seconds": opt0["seconds"], "build_peak_rss_bytes": opt0["max_rss_bytes"]},
                "opt2_cgu1": {"bytes": prod_a["bytes"], "sha256": prod_a["sha256"],
                               "build_seconds": prod_a["seconds"], "build_peak_rss_bytes": prod_a["max_rss_bytes"]},
                "deterministic": prod_a["sha256"] == prod_b["sha256"],
                "exported_symbols": 69,
                "production_flags": "-C opt-level=2 -C codegen-units=1",
                "note": "C ABI benchmark linked directly against libthemis_host_runtime.a; before=opt-level=0 (task-24 archive policy), after=production opt-level=2/codegen-units=1",
            },
        }

    # -- reporting ------------------------------------------------------
    def write_results(self) -> None:
        total = len(self.results)
        passed = sum(1 for item in self.results if item["ok"])
        payload = {
            "schema": RESULT_SCHEMA,
            "suite": "tests/runtime-perf",
            "checks": total,
            "passed": passed,
            "failed": total - passed,
            "results": self.results,
        }
        (HERE / "RESULTS.json").write_text(json.dumps(payload, indent=2, sort_keys=True) + "\n")
        lines = [
            "# tests/runtime-perf -- deterministic checks",
            "",
            "Replay:",
            "",
            "```",
            "python3 tests/runtime-perf/run_runtime_perf_suite.py --write-results --write-baseline",
            "```",
            "",
            "## Result",
            "",
            "```",
            "ALL %d CHECKS PASS" % passed if passed == total else "%d OF %d CHECKS FAILED" % (total - passed, total),
            "```",
            "",
            "This file and `RESULTS.json` contain only deterministic checks (schema, counters, artifact identity, policy arithmetic and validation). Timings and peak RSS are deliberately excluded; they live in the clearly labelled non-normative `BASELINE.json` / `BASELINE.md`. The baseline is environment-dependent run evidence and is not part of any artifact or provenance hash.",
            "",
            "| check | status | detail |",
            "| --- | --- | --- |",
        ]
        for item in self.results:
            lines.append("| `%s` | %s | %s |" % (
                item["name"], "pass" if item["ok"] else "FAIL",
                item["detail"].replace("|", "\\|")))
        lines.append("")
        (HERE / "RESULTS.md").write_text("\n".join(lines))

    def write_baseline(self) -> None:
        revision = self.git_revision
        dirty_lines = self.git_dirty_lines
        host = {
            "platform": sys.platform,
            "machine": platform.machine(),
            "release": platform.release(),
            "python": platform.python_version(),
            "cpu_count": os.cpu_count(),
            "cpu_brand": run_checked(["sysctl", "-n", "machdep.cpu.brand_string"], timeout=30).stdout.strip()
            if sys.platform == "darwin" else "",
            "rustc": run_checked([find_rustc(), "--version"], timeout=30).stdout.strip(),
            "clang": run_checked(["/usr/bin/clang", "--version"], timeout=30).stdout.splitlines()[0].strip()
            if Path("/usr/bin/clang").exists() else "",
            "themis_build_sha256": sha256_file(THEMIS_BUILD) if THEMIS_BUILD.exists() else "",
            "themis_lower_sha256": sha256_file(THEMIS_LOWER) if THEMIS_LOWER.exists() else "",
        }
        payload = {
            "schema": BASELINE_SCHEMA,
            "non_normative": True,
            "note": (
                "Measured performance snapshot. Timings and peak RSS depend on the host, "
                "page cache and load and are not reproducible guarantees; they are excluded "
                "from RESULTS.json, artifact hashes and provenance. Deterministic checks live "
                "in RESULTS.json."
            ),
            "revision": revision,
            "working_tree_dirty": bool(dirty_lines),
            "dirty_paths_count": len(dirty_lines),
            "dirty_paths_sample": dirty_lines[:10],
            "date_utc": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
            "host": host,
            "workloads": self.metrics,
        }
        (HERE / "BASELINE.json").write_text(json.dumps(payload, indent=2, sort_keys=True) + "\n")
        lines = [
            "# tests/runtime-perf -- non-normative measured baseline",
            "",
            "**Non-normative measurement.** Timings and peak RSS below are environment-dependent run evidence, not reproducibility guarantees, and are excluded from `RESULTS.json`, artifact hashes and build provenance. `RESULTS.json` holds the deterministic checks (counters, artifact identity, policy arithmetic).",
            "",
            "**Archive determinism scope (recorded environment only).** The archive sha256/size values in `BASELINE.json` and any archive results are recorded-environment evidence. Repeat builds inside the recorded environment were byte-identical for the fixed `libthemis_host_runtime.a` basename, but archive bytes and hashes can vary across build environments (for example, 19,663,504 bytes / sha256 `bdfa1334...` at `5da600a` versus 19,663,496 bytes / `9f078a23...` recorded at `a6963c1`). No absolute cross-environment archive byte-identity is claimed; cross-environment behavioral evidence is the 69-symbol export, archive-linked counters and same-environment selfhost TIR equivalence. Measured results remain non-normative.",
            "",
            "- revision: `%s`" % (revision or "?"),
            "- working tree dirty at measurement: `%s` (%d changed paths)" % (bool(dirty_lines), len(dirty_lines)),
            "- date (UTC): %s" % payload["date_utc"],
            "- host: %s %s, %s CPU, %s" % (
                host["platform"], host["machine"], host["cpu_count"], host["cpu_brand"] or "unknown CPU"),
            "- rustc: %s" % host["rustc"],
            "- clang: %s" % host["clang"],
            "",
            "## Compiler (stage0 and selfhost)",
            "",
            "| workload | seconds | peak RSS bytes | notes |",
            "| --- | ---: | ---: | --- |",
        ]
        compiler = self.metrics.get("compiler", {})
        for key in (
            "stage0_lower_selfhost",
            "stage0_build_stage1_object",
            "selfhost_stage1_compile",
        ):
            item = compiler.get(key)
            if not item:
                continue
            notes = ""
            if key == "selfhost_stage1_compile":
                notes = "flags `--memory-limit 3072 --jobs 2`; output %d bytes" % item.get("output_bytes", 0)
            elif key == "stage0_lower_selfhost":
                notes = "TIR %d bytes" % item.get("output_bytes", 0)
            elif key == "stage0_build_stage1_object":
                notes = "object %d bytes; sha256 `%s`; matching recorded expected digests (perf_stage0_build_output_identity)" % (
                    item.get("object_bytes", 0), item.get("object_sha256", "")[:16])
            lines.append("| `%s` | %.4f | %d | %s |" % (
                key, item.get("seconds", 0.0), item.get("max_rss_bytes", 0), notes))
        before_path = HERE / "BASELINE-before-task56.json"
        after_path = HERE / "BASELINE-task56-after.json"
        def _stage0_build(path: Path) -> tuple[str, dict]:
            try:
                payload = json.loads(path.read_text())
                return (str(payload.get("revision", "")),
                        payload.get("workloads", {}).get("compiler", {})
                        .get("stage0_build_stage1_object", {}))
            except (OSError, ValueError, TypeError, KeyError):
                return "", {}
        before_revision, before_build = _stage0_build(before_path)
        after_revision, after_build = _stage0_build(after_path)
        after_build_current = compiler.get("stage0_build_stage1_object", {})
        if not after_build:
            after_revision, after_build = revision or "", compiler.get("stage0_build_stage1_object", {})
        if before_build and after_build:
            speedup = (before_build.get("seconds", 0.0) / after_build["seconds"]
                       if after_build.get("seconds", 0.0) > 0 else 0.0)
            lines += [
                "",
                "### Stage0 `themis-build --lib --tir` optimization (task-56, non-normative)",
                "",
                "| capture | seconds | peak RSS bytes | object bytes | object sha256 |",
                "| --- | ---: | ---: | ---: | --- |",
                "| v0.5.0 before (`%s`, clean) | %.4f | %d | %d | `%s` |" % (
                    before_revision[:12], before_build.get("seconds", 0.0),
                    before_build.get("max_rss_bytes", 0), before_build.get("object_bytes", 0),
                    before_build.get("object_sha256", "")),
                "| task-56 optimized (`%s`, clean, same v0.5.0 source) | %.4f | %d | %d | `%s` |" % (
                    after_revision[:12], after_build.get("seconds", 0.0),
                    after_build.get("max_rss_bytes", 0), after_build.get("object_bytes", 0),
                    after_build.get("object_sha256", "")),
                "",
                "Measured speedup **%.2fx** on the same v0.5.0 selfhost source; the stage1 object and sidecar digests were byte-identical between those two captures, asserted deterministically by `perf_stage0_build_output_identity` (whose expected digests are refreshed for the current selfhost source when it changes). The current capture at `%s` recorded `stage0_build_stage1_object` %.4f s / %d bytes / object sha256 `%s`; the selfhost source may have advanced since the task-56 before/after captures. Timings are non-normative; profile breakdown and residual costs are in `docs/design/runtime-performance-baseline.md` and `runtime-performance-plan.md`." % (
                    speedup, (revision or ""), after_build_current.get("seconds", 0.0),
                    after_build_current.get("max_rss_bytes", 0), after_build_current.get("object_sha256", "")),
            ]
        parallel = self.metrics.get("workspace_parallel")
        if parallel:
            lines += [
                "",
                "### Parallel workspace `--separate` (3-module fixture)",
                "",
                "| configuration | median seconds | speedup vs jobs=1 | peak RSS bytes |",
                "| --- | ---: | ---: | ---: |",
                "| `--jobs 1` | %.4f | 1.00x | %d |" % (
                    parallel["jobs_1_seconds"], parallel["jobs_1_peak_rss_bytes"]),
                "| `--jobs 3` | %.4f | %.2fx | %d |" % (
                    parallel["jobs_3_seconds"], parallel["speedup"], parallel["jobs_3_peak_rss_bytes"]),
                "",
                "Objects and executable are byte-identical across job counts. The fixture is tiny; clang process startup dominates, so this understates parallel savings on larger module graphs.",
            ]
        admission = self.metrics.get("parallel_admission")
        if admission:
            lines += [
                "",
                "### Parallel `--separate` memory admission (task-66)",
                "",
                "Estimates: `32 MiB + 80 * TIR bytes + 32 * source bytes` per module (`res-estimates-v1`); admission capacity is `memory_limit_bytes - driver_reserve_bytes`.",
                "",
                "| workload | measured | notes |",
                "| --- | --- | --- |",
            ]
            tiny = admission.get("tiny_budget")
            if tiny:
                lines.append(
                    "| 3-module fixture, `--jobs 3`, `--memory-limit 64MiB` | %.4f s; peak RSS %d bytes | capacity %d bytes; deterministic `RES-W-MEMORY-PRESSURE` warning; concurrency reduced to one module; outputs match normal budget |"
                    % (tiny.get("tiny_seconds", 0.0), tiny.get("tiny_peak_rss_bytes", 0),
                       tiny.get("capacity_bytes", 0)))
            many = admission.get("many_modules")
            if many:
                lines.append(
                    "| 10-module chain, `--jobs 1` vs `--jobs 8`, `--memory-limit 256MiB` | %.4f s vs %.4f s; %.2fx; peak RSS %d bytes | capacity %d bytes; admission warning and reduced concurrency; objects/executable identical across job counts |"
                    % (many.get("jobs_1_seconds", 0.0), many.get("jobs_8_seconds", 0.0),
                       many.get("speedup", 0.0), many.get("jobs_8_peak_rss_bytes", 0),
                       many.get("capacity_bytes", 0)))
            refusal = admission.get("refusal")
            if refusal:
                lines.append(
                    "| 2000-function module, `--jobs 3`, `--memory-limit 256MiB` | exit %d in %.4f s | `%s`; no output/object paths created; resource report primary code recorded |"
                    % (refusal.get("returncode", 0), refusal.get("seconds", 0.0),
                       refusal.get("primary_code", "")))
        lines += [
            "",
            "## App runtime memory/allocator",
            "",
            "| workload | median seconds | peak RSS bytes | notes |",
            "| --- | ---: | ---: | --- |",
        ]
        app = self.metrics.get("app_runtime", {})
        hold = app.get("allocator_hold_64mib")
        if hold:
            lines.append("| `allocator_hold_64mib` | %.4f | %d | native std.mem.allocator 64 MiB allocate + release |" % (
                hold["seconds"], hold["peak_rss_bytes"]))
        churn = app.get("allocator_churn_512x4mib")
        if churn:
            lines.append("| `allocator_churn_512x4mib` | %.4f | %d | %.0f allocation ops/s |" % (
                churn["seconds"], churn["peak_rss_bytes"], churn["allocation_ops_per_second"]))
            wrapper = app.get("wrapper_themis_run_churn_512x4mib")
            if wrapper:
                lines.append("| `wrapper_themis_run_churn_512x4mib` | %.4f | %d | themis-run wrapper; overhead %.4f s vs direct |" % (
                    wrapper["seconds"], churn["peak_rss_bytes"], wrapper["overhead_seconds"]))
        lines += [
            "",
            "## Scheduler, zero-copy, TLS and network",
            "",
            "| workload | metric | peak RSS bytes |",
            "| --- | --- | ---: |",
        ]
        scheduler = self.metrics.get("scheduler")
        if scheduler:
            lines.append("| scheduler 262144 explicit tasks (8 workers, batch 64) | %.4f s; %.0f tasks/s | %d |" % (
                scheduler["seconds"], scheduler["tasks_per_second"], scheduler["peak_rss_bytes"]))
        zero = self.metrics.get("zero_copy", {})
        if zero.get("direct"):
            d = zero["direct"]
            lines.append("| zero-copy direct fs read, 2 GiB in 1 MiB chunks | %.4f s; %.0f MiB/s | %d |" % (
                d["seconds"], d["mib_per_second"], d["peak_rss_bytes"]))
        if zero.get("fallback"):
            f = zero["fallback"]
            lines.append("| host-buffer fallback fs read, 2 GiB in 64 KiB chunks | %.4f s; %.0f MiB/s | %d |" % (
                f["seconds"], f["mib_per_second"], f["peak_rss_bytes"]))
        if zero.get("direct") and zero.get("fallback"):
            lines.append("| direct vs fallback | %.2fx | - |" % zero.get("direct_vs_fallback_speedup", 0.0))
        tls = self.metrics.get("tls")
        if tls:
            lines.append("| TLS loopback handshakes (512) | %.4f s; %.0f handshakes/s | %d |" % (
                tls["seconds"], tls["handshakes_per_second"], tls["peak_rss_bytes"]))
        network = self.metrics.get("network")
        if network:
            lines.append("| TCP loopback 1 GiB (64 KiB chunks) | %.4f s; %.0f MiB/s | %d |" % (
                network["seconds"], network["mib_per_second"], network["peak_rss_bytes"]))
        bridge = self.metrics.get("exec_bridge")
        if bridge:
            lines.append("| process spawn floor (30 isolated spawns of min_app) | median %.3f ms/spawn; total %.4f s | - |" % (
                bridge["median_per_spawn_ms"], bridge["total_seconds"]))
        lines += [
            "",
            "## Notes",
            "",
            "- The zero-copy file benchmark reads a cached 8 MiB file repeatedly (2 GiB total per mode); it measures host-path overhead and copy avoidance, not disk bandwidth.",
            "- The scheduler benchmark uses the public runtime task ABI with an empty child body; it measures scheduling/spawn/join overhead, not application work.",
            "- Compiler stages run once; fast runtime workloads are the median of three samples on this host. The `BASELINE.json` file records the individual samples.",
            "- `--jobs` on single-file stage0 tools is validated and reported but effective concurrency is one unit; workspace `--separate` uses up to `--jobs` workers, measured above.",
            "",
        ]
        (HERE / "BASELINE.md").write_text("\n".join(lines))

    def cleanup(self) -> None:
        shutil.rmtree(self.work, ignore_errors=True)


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Runtime/compiler performance baseline suite")
    parser.add_argument("--write-results", action="store_true",
                        help="rewrite deterministic RESULTS.json/RESULTS.md")
    parser.add_argument("--write-baseline", action="store_true",
                        help="rewrite non-normative measured BASELINE.json/BASELINE.md")
    parser.add_argument("--no-build", action="store_true",
                        help="use existing release stage0 binaries (still builds runtime-bench)")
    args = parser.parse_args(argv)

    suite = Suite(no_build=args.no_build)
    print("building release stage0 tools and runtime-bench fixture ...", flush=True)
    try:
        suite.build_release_tools()
        suite.build_bench()
        suite.compiler_workloads()
        suite.stage0_flags()
        suite.parallel_admission()
        suite.app_allocator_workloads()
        suite.runtime_bench_workloads()
        suite.archive_bench_workloads()
    finally:
        if args.write_results:
            suite.write_results()
        if args.write_baseline:
            suite.write_baseline()
        total = len(suite.results)
        passed = sum(1 for item in suite.results if item["ok"])
        print()
        if passed == total:
            print("ALL %d CHECKS PASS" % total)
        else:
            print("%d OF %d CHECKS FAILED" % (total - passed, total))
        suite.cleanup()
    return 0 if all(item["ok"] for item in suite.results) else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
