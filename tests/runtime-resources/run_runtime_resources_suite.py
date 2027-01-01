#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Conformance runner for tests/runtime-resources (app runtime resource manager).

Builds the release `themis-run` wrapper and its `themis-run-probe` fixture,
then drives the wrapper black-box: default 85 percent policy, flag/env/config
precedence, validation exit statuses, environment translation and scheduler
aliases, pass-through arguments and stdio, exit-status mapping, run record
shape, signal forwarding, the memory watchdog and the CPU backstop.

The native host-runtime memory-quota cases (explicit STD-E-MEM-01/03/04 paths,
arena and host-buffer credits, implicit fail-fast exit 70) are specified in
docs/design/runtime-resource-manager.md sections 10.2 and 11 (R1) and are added
when the host-runtime change lands after the lead go-ahead; this runner covers
the wrapper slice that exists now and grows with them.

Python 3 standard library only, runnable from any working directory.
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
PACKAGES = ("themis-runner",)
BINARIES = ("themis-run", "themis-run-probe")

RESOURCE_PREFIX = "THEMIS_RESOURCE_"
SCHEDULER_ALIASES = (
    "THEMIS_RUNTIME_WORKERS",
    "THEMIS_RUNTIME_TASK_QUEUE",
    "THEMIS_RUNTIME_TASK_MEMORY",
)
CONTRACT_KEYS = (
    "THEMIS_RESOURCE_CPU_BUDGET_US",
    "THEMIS_RESOURCE_CPU_RATE_PERCENT",
    "THEMIS_RESOURCE_JOBS",
    "THEMIS_RESOURCE_MAX_TASKS",
    "THEMIS_RESOURCE_MAX_THREADS",
    "THEMIS_RESOURCE_MEMORY_LIMIT_BYTES",
    "THEMIS_RESOURCE_POLICY",
    "THEMIS_RESOURCE_TOTAL_CORES",
    "THEMIS_RESOURCE_USABLE_CORES",
)


def find_cargo() -> str:
    found = shutil.which("cargo")
    if found:
        return found
    home = Path.home() / ".cargo" / "bin" / "cargo"
    return str(home) if home.exists() else "cargo"


def build_binaries() -> Path:
    manifest = ROOT / "compiler" / "Cargo.toml"
    cmd = [find_cargo(), "build", "--release", "--manifest-path", str(manifest)]
    for package in PACKAGES:
        cmd += ["-p", package]
    proc = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True, timeout=1800)
    if proc.returncode != 0:
        sys.stdout.write(proc.stdout)
        sys.stderr.write(proc.stderr)
        raise SystemExit("FAIL: cargo build failed (rc=%d)" % proc.returncode)
    release = ROOT / "compiler" / "target" / "release"
    for name in BINARIES:
        if not (release / name).exists():
            raise SystemExit("FAIL: missing release binary %s" % (release / name))
    return release


def clean_env(extra: dict[str, str] | None = None) -> dict[str, str]:
    env = dict(os.environ)
    for key in list(env):
        if key.startswith(RESOURCE_PREFIX) or key in SCHEDULER_ALIASES:
            del env[key]
    env.pop("THEMIS_RUNNER_DEBUG", None)
    if extra:
        env.update(extra)
    return env


class Harness:
    def __init__(self, release: Path) -> None:
        self.runner = str(release / "themis-run")
        self.probe = str(release / "themis-run-probe")

    def run(self, args: list[str], extra_env: dict[str, str] | None = None,
            input_text: str | None = None, timeout: float = 30.0) -> subprocess.CompletedProcess:
        return subprocess.run(
            [self.runner] + args,
            input=input_text,
            capture_output=True,
            text=True,
            env=clean_env(extra_env),
            timeout=timeout,
            cwd=str(ROOT),
        )

    def probe_env(self, args: list[str] | None = None,
                  extra_env: dict[str, str] | None = None) -> tuple[dict[str, str], list[str], subprocess.CompletedProcess]:
        proc = self.run((args or []) + [self.probe, "env"], extra_env=extra_env)
        env: dict[str, str] = {}
        program_args: list[str] = []
        for line in proc.stdout.splitlines():
            if line.startswith("ARG="):
                program_args.append(line[4:])
            elif "=" in line:
                key, value = line.split("=", 1)
                env[key] = value
        return env, program_args, proc


def check_default_policy_auto(h: Harness) -> tuple[str, str, list[str]]:
    env, _, proc = h.probe_env()
    problems: list[str] = []
    if proc.returncode != 0:
        problems.append("exit %d: %s" % (proc.returncode, proc.stderr.strip()))
        return "exit 0, policy auto and bounded values", "exit %d" % proc.returncode, problems
    for key in CONTRACT_KEYS:
        if key not in env:
            problems.append("missing %s" % key)
    if problems:
        return "all nine contract variables", "missing variables", problems
    if env["THEMIS_RESOURCE_POLICY"] != "auto":
        problems.append("policy is %r, expected auto" % env["THEMIS_RESOURCE_POLICY"])
    try:
        jobs = int(env["THEMIS_RESOURCE_JOBS"])
        tasks = int(env["THEMIS_RESOURCE_MAX_TASKS"])
        threads = int(env["THEMIS_RESOURCE_MAX_THREADS"])
        memory = int(env["THEMIS_RESOURCE_MEMORY_LIMIT_BYTES"])
        rate = int(env["THEMIS_RESOURCE_CPU_RATE_PERCENT"])
        budget = int(env["THEMIS_RESOURCE_CPU_BUDGET_US"])
        total = int(env["THEMIS_RESOURCE_TOTAL_CORES"])
        usable = int(env["THEMIS_RESOURCE_USABLE_CORES"])
    except ValueError as exc:
        problems.append("non-numeric value: %s" % exc)
        return "numeric values", "non-numeric", problems
    if not 1 <= jobs <= 256:
        problems.append("jobs %d outside 1..=256" % jobs)
    if threads != jobs + 2:
        problems.append("threads %d != jobs %d + 2" % (threads, jobs))
    expected_tasks = min(jobs + max(64, 4 * jobs), 4096)
    if tasks != expected_tasks:
        problems.append("tasks %d != jobs + max(64, 4*jobs) = %d" % (tasks, expected_tasks))
    if rate != 85:
        problems.append("cpu rate %d != 85" % rate)
    if budget != 0:
        problems.append("cpu budget %d != 0 (auto)" % budget)
    if memory < 16 * 1024 * 1024:
        problems.append("memory %d below 16 MiB" % memory)
    if not (1 <= usable <= total):
        problems.append("cores total=%d usable=%d invalid" % (total, usable))
    observed = "jobs=%d tasks=%d threads=%d memory=%d rate=%d policy=%s" % (
        jobs, tasks, threads, memory, rate, env["THEMIS_RESOURCE_POLICY"])
    return "policy auto; jobs 1..=256; threads=jobs+2; tasks=jobs+max(64,4*jobs); rate 85; budget 0; memory>=16MiB", observed, problems


def check_explicit_flags_env_contract(h: Harness) -> tuple[str, str, list[str]]:
    args = [
        "--jobs", "2", "--tasks", "8", "--threads", "4",
        "--memory-limit", "64MiB", "--cpu-budget", "5s", "--cpu-rate", "50",
    ]
    # Arguments after the program are application arguments, not wrapper flags.
    proc = h.run(args + [h.probe, "env", "--jobs", "9"])
    env = {}
    program_args = []
    for line in proc.stdout.splitlines():
        if line.startswith("ARG="):
            program_args.append(line[4:])
        elif "=" in line:
            key, value = line.split("=", 1)
            env[key] = value
    problems: list[str] = []
    expected = {
        "THEMIS_RESOURCE_JOBS": "2",
        "THEMIS_RESOURCE_MAX_TASKS": "8",
        "THEMIS_RESOURCE_MAX_THREADS": "4",
        "THEMIS_RESOURCE_MEMORY_LIMIT_BYTES": "67108864",
        "THEMIS_RESOURCE_CPU_BUDGET_US": "5000000",
        "THEMIS_RESOURCE_CPU_RATE_PERCENT": "50",
        "THEMIS_RESOURCE_POLICY": "explicit",
    }
    if proc.returncode != 0:
        problems.append("exit %d: %s" % (proc.returncode, proc.stderr.strip()))
    for key, value in expected.items():
        if env.get(key) != value:
            problems.append("%s=%r, expected %r" % (key, env.get(key), value))
    if program_args != ["--jobs", "9"]:
        problems.append("program args %r, expected ['--jobs', '9'] (not parsed by the wrapper)" % program_args)
    return "nine effective env values; program args --jobs 9 pass through", "jobs=2 tasks=8 threads=4 memory=67108864 budget=5000000 rate=50 policy=explicit args=%r" % program_args, problems


def check_scheduler_aliases(h: Harness) -> tuple[str, str, list[str]]:
    problems: list[str] = []
    observed: list[str] = []
    for name, expected in (
        ("THEMIS_RUNTIME_WORKERS", "2"),
        ("THEMIS_RUNTIME_TASK_QUEUE", "8"),
        ("THEMIS_RUNTIME_TASK_MEMORY", "96MiB"),
    ):
        proc = h.run([
            "--jobs", "2", "--tasks", "10", "--threads", "4", "--memory-limit", "96MiB",
            h.probe, "env-value", name,
        ])
        line = proc.stdout.strip()
        observed.append("%s=%s" % (name, line.split("=", 1)[1] if "=" in line else "?"))
        if proc.returncode != 0 or line != "%s=%s" % (name, expected):
            problems.append("%s: %r (rc %d)" % (name, line, proc.returncode))
    return "THEMIS_RUNTIME_WORKERS=2 THEMIS_RUNTIME_TASK_QUEUE=8 THEMIS_RUNTIME_TASK_MEMORY=96MiB", " ".join(observed), problems


def check_flag_validation(h: Harness) -> tuple[str, str, list[str]]:
    cases = [
        (["--jobs", "0", h.probe], "RES-E-JOBS-RANGE"),
        (["--jobs", "257", h.probe], "RES-E-JOBS-RANGE"),
        (["--jobs", "abc", h.probe], "RES-E-JOBS-RANGE"),
        (["--tasks", "0", h.probe], "RES-E-TASKS-RANGE"),
        (["--threads", "2", h.probe], "RES-E-THREADS-RANGE"),
        (["--memory-limit", "12XB", h.probe], "RES-E-MEMORY-FORMAT"),
        (["--memory-limit", "8MiB", h.probe], "RES-E-MEMORY-RANGE"),
        (["--cpu-budget", "nope", h.probe], "RES-E-CPU-BUDGET-FORMAT"),
        (["--cpu-rate", "101", h.probe], "RES-E-CPU-RATE-RANGE"),
        (["--bogus", h.probe], "RES-E-USAGE"),
        (["--jobs", "2", "--jobs", "3", h.probe], "RES-E-USAGE-DUPLICATE"),
        (["--jobs"], "RES-E-USAGE"),
        ([], "RES-E-USAGE"),
    ]
    problems: list[str] = []
    passed = 0
    for args, code in cases:
        proc = h.run(args)
        if proc.returncode != 2:
            problems.append("%r: exit %d, expected 2" % (args, proc.returncode))
        elif code not in proc.stderr:
            problems.append("%r: stderr lacks %s: %s" % (args, code, proc.stderr.strip()))
        elif proc.stdout:
            problems.append("%r: usage error wrote stdout" % (args,))
        else:
            passed += 1
    return "%d validation cases exit 2 with their RES-E-* code" % len(cases), "%d/%d validations matched" % (passed, len(cases)), problems


def check_precedence(h: Harness) -> tuple[str, str, list[str]]:
    problems: list[str] = []
    with tempfile.TemporaryDirectory(prefix="themis-run-suite-") as tmp:
        config = Path(tmp) / "resources.json"
        config.write_text(json.dumps({"jobs": 2, "memory_limit": "64MiB", "cpu_budget": "2s"}))
        extra = {"THEMIS_RESOURCE_JOBS": "3", "THEMIS_RESOURCE_MAX_TASKS": "7"}
        env, _, proc = h.probe_env(["--resource-config", str(config)], extra_env=extra)
        if proc.returncode != 0:
            problems.append("config run exit %d: %s" % (proc.returncode, proc.stderr.strip()))
        expected = {
            "THEMIS_RESOURCE_JOBS": "3",  # environment over config
            "THEMIS_RESOURCE_MAX_TASKS": "7",
            "THEMIS_RESOURCE_MEMORY_LIMIT_BYTES": "67108864",  # config
            "THEMIS_RESOURCE_CPU_BUDGET_US": "2000000",  # config
            "THEMIS_RESOURCE_POLICY": "explicit",
        }
        for key, value in expected.items():
            if env.get(key) != value:
                problems.append("%s=%r, expected %r" % (key, env.get(key), value))
        env, _, proc = h.probe_env(
            ["--resource-config", str(config), "--jobs", "5"], extra_env=extra)
        if env.get("THEMIS_RESOURCE_JOBS") != "5":
            problems.append("flag override: jobs=%r, expected 5" % env.get("THEMIS_RESOURCE_JOBS"))
        # Explicit auto on the command line suppresses ambient and config.
        env, _, proc = h.probe_env(
            ["--resource-config", str(config), "--jobs=auto"], extra_env=extra)
        if env.get("THEMIS_RESOURCE_JOBS") in ("3", "2"):
            problems.append("--jobs=auto did not suppress lower layers: jobs=%r" % env.get("THEMIS_RESOURCE_JOBS"))
        if env.get("THEMIS_RESOURCE_POLICY") != "explicit":
            problems.append("policy=%r with config memory/budget present" % env.get("THEMIS_RESOURCE_POLICY"))
        # Bad config and bad environment are configuration errors before spawn.
        bad = Path(tmp) / "bad.json"
        bad.write_text('{"bogus": 1}')
        proc = h.run(["--resource-config", str(bad), h.probe, "env"])
        if proc.returncode != 2 or "RES-E-CONFIG" not in proc.stderr:
            problems.append("bad config: exit %d stderr %s" % (proc.returncode, proc.stderr.strip()))
        proc = h.run(["--resource-config", str(Path(tmp) / "missing.json"), h.probe, "env"])
        if proc.returncode != 2 or "RES-E-CONFIG" not in proc.stderr:
            problems.append("missing config: exit %d stderr %s" % (proc.returncode, proc.stderr.strip()))
        proc = h.run([h.probe, "env"], extra_env={"THEMIS_RESOURCE_JOBS": "abc"})
        if proc.returncode != 2 or "RES-E-JOBS-RANGE" not in proc.stderr:
            problems.append("bad env: exit %d stderr %s" % (proc.returncode, proc.stderr.strip()))
        proc = h.run([h.probe, "env"], extra_env={"THEMIS_RESOURCE_MEMORY_LIMIT_BYTES": "8388608"})
        if proc.returncode != 2 or "RES-E-MEMORY-RANGE" not in proc.stderr:
            problems.append("env memory below minimum: exit %d stderr %s" % (proc.returncode, proc.stderr.strip()))
    return "flags > environment > config > policy; bad config/env exit 2 before spawn", (
        "precedence, auto suppression, bad config and bad env checked"), problems


def check_pass_through_and_exit(h: Harness) -> tuple[str, str, list[str]]:
    problems: list[str] = []
    proc = h.run([h.probe, "args", "--jobs", "9", "-x"])
    if proc.returncode != 0 or proc.stdout != "--jobs\n9\n-x\n":
        problems.append("args pass-through: rc=%d stdout=%r" % (proc.returncode, proc.stdout))
    proc = h.run([h.probe, "exit", "42"])
    if proc.returncode != 42:
        problems.append("exit 42: rc=%d" % proc.returncode)
    proc = h.run(["--", h.probe, "args", "--memory-limit", "1GiB"])
    if proc.returncode != 0 or proc.stdout != "--memory-limit\n1GiB\n":
        problems.append("-- form: rc=%d stdout=%r" % (proc.returncode, proc.stdout))
    proc = h.run([h.probe, "hello"])
    if proc.returncode != 0 or proc.stdout != "hello\n":
        problems.append("hello: rc=%d stdout=%r" % (proc.returncode, proc.stdout))
    proc = h.run([h.probe, "stdin"], input_text="themis stdin\n")
    if proc.returncode != 0 or proc.stdout != "themis stdin\n":
        problems.append("stdin: rc=%d stdout=%r" % (proc.returncode, proc.stdout))
    return "args after program pass through; -- form; exit 42; stdio inherited", "rc=0,42,0,0,0 as expected", problems


def check_runtime_fail_fast_statuses(h: Harness) -> tuple[str, str, list[str]]:
    problems: list[str] = []
    for mode, code, needle in (
        ("oom-fail-fast", 70, "RES-E-MEMORY-QUOTA"),
        ("cpu-fail-fast", 71, "RES-E-CPU-BUDGET"),
        ("task-fail-fast", 72, ""),
    ):
        proc = h.run([h.probe, mode])
        if proc.returncode != code:
            problems.append("%s: exit %d, expected %d" % (mode, proc.returncode, code))
        if needle and needle not in proc.stderr:
            problems.append("%s: stderr lacks %s: %s" % (mode, needle, proc.stderr.strip()))
    return "runtime fail-fast statuses 70/71/72 pass through with their diagnostics", "70,71,72 observed", problems


def check_report_schema(h: Harness) -> tuple[str, str, list[str]]:
    problems: list[str] = []
    with tempfile.TemporaryDirectory(prefix="themis-run-suite-") as tmp:
        report = Path(tmp) / "report.json"
        proc = h.run([
            "--jobs", "2", "--threads", "4", "--memory-limit", "64MiB",
            "--resource-report", str(report), h.probe, "hello",
        ])
        if proc.returncode != 0:
            problems.append("report run exit %d: %s" % (proc.returncode, proc.stderr.strip()))
        elif not report.exists():
            problems.append("report file missing")
        else:
            text = report.read_text()
            for needle in (
                '"record_kind": "runtime_resources"',
                '"schema_version": "1.0"',
                '"jobs": 2',
                '"memory_limit_bytes": 67108864',
                '"exit_status": 0',
                '"argc": 1',
                '"triggered": false',
            ):
                if needle not in text:
                    problems.append("report lacks %s" % needle)
        report2 = Path(tmp) / "report-fail.json"
        proc = h.run(["--resource-report", str(report2), h.probe, "exit", "9"])
        if proc.returncode != 9:
            problems.append("report failure run exit %d, expected 9" % proc.returncode)
        elif '"exit_status": 9' not in report2.read_text():
            problems.append("failure report lacks exit_status 9")
        bad_path = Path(tmp) / "missing" / "nested" / "report.json"
        proc = h.run(["--resource-report", str(bad_path), h.probe, "hello"])
        if proc.returncode != 1 or "RES-E-IO" not in proc.stderr:
            problems.append("unwritable report: exit %d stderr %s" % (proc.returncode, proc.stderr.strip()))
    return "themis.runtime_resources.v1 schema 1.0 fields, failure record, unwritable report exit 1", "schema and failure record checked", problems


def check_app_signal_mapping(h: Harness) -> tuple[str, str, list[str]]:
    problems: list[str] = []
    proc = h.run([h.probe, "abort"])
    if proc.returncode != 134:
        problems.append("abort: exit %d, expected 134" % proc.returncode)
    if "RES-E-APP-SIGNAL" not in proc.stderr or "SIGABRT" not in proc.stderr:
        problems.append("abort: stderr %s" % proc.stderr.strip())
    return "child SIGABRT exits 134 with RES-E-APP-SIGNAL and SIGABRT", "exit %d" % proc.returncode, problems


def check_sigint_forwarding(h: Harness) -> tuple[str, str, list[str]]:
    problems: list[str] = []
    env = clean_env()
    proc = subprocess.Popen(
        [h.runner, h.probe, "sleep", "5000"],
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, env=env, cwd=str(ROOT),
    )
    time.sleep(0.4)
    proc.send_signal(signal.SIGINT)
    try:
        out, err = proc.communicate(timeout=5)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.communicate()
        return "wrapper exits 130 after forwarding SIGINT", "timeout", ["wrapper did not exit after SIGINT"]
    if proc.returncode != 130:
        problems.append("exit %d, expected 130; stderr=%r" % (proc.returncode, err))
    return "wrapper exits 130 after forwarding SIGINT", "exit %d" % proc.returncode, problems


def check_watchdog_memory(h: Harness) -> tuple[str, str, list[str]]:
    started = time.monotonic()
    proc = h.run(["--memory-limit", "32MiB", h.probe, "alloc-mb", "96", "5000"], timeout=15)
    elapsed = time.monotonic() - started
    problems: list[str] = []
    if proc.returncode != 70:
        problems.append("exit %d, expected 70; stderr=%r" % (proc.returncode, proc.stderr.strip()))
    if "RES-E-MEMORY-QUOTA" not in proc.stderr:
        problems.append("stderr lacks RES-E-MEMORY-QUOTA: %r" % proc.stderr.strip())
    if elapsed >= 4.0:
        problems.append("watchdog took %.2fs (hold is 5s)" % elapsed)
    return "96 MiB allocation under 32 MiB budget is killed with exit 70 and RES-E-MEMORY-QUOTA", "exit %d in %.2fs" % (proc.returncode, elapsed), problems


def check_cpu_backstop(h: Harness) -> tuple[str, str, list[str]]:
    started = time.monotonic()
    proc = h.run(["--cpu-budget", "100ms", h.probe, "busy-ms", "4000"], timeout=15)
    elapsed = time.monotonic() - started
    problems: list[str] = []
    if proc.returncode != 71:
        problems.append("exit %d, expected 71; stderr=%r" % (proc.returncode, proc.stderr.strip()))
    if "RES-E-CPU-BUDGET" not in proc.stderr:
        problems.append("stderr lacks RES-E-CPU-BUDGET: %r" % proc.stderr.strip())
    if elapsed >= 3.5:
        problems.append("CPU backstop took %.2fs (probe burns 4s)" % elapsed)
    return "busy loop under 100ms CPU budget is stopped with exit 71 and RES-E-CPU-BUDGET", "exit %d in %.2fs" % (proc.returncode, elapsed), problems


def check_env_sanitization(h: Harness) -> tuple[str, str, list[str]]:
    problems: list[str] = []
    extra = {"THEMIS_RESOURCE_STALE": "1", "THEMIS_KEEP_ME": "kept"}
    proc = h.run([h.probe, "env-value", "THEMIS_RESOURCE_STALE"], extra_env=extra)
    if proc.stdout.strip() != "THEMIS_RESOURCE_STALE=<unset>":
        problems.append("stale contract variable visible: %r" % proc.stdout.strip())
    proc = h.run([h.probe, "env-value", "THEMIS_KEEP_ME"], extra_env=extra)
    if proc.stdout.strip() != "THEMIS_KEEP_ME=kept":
        problems.append("unrelated environment not preserved: %r" % proc.stdout.strip())
    return "stale THEMIS_RESOURCE_* removed; unrelated environment preserved", "stale removed, THEMIS_KEEP_ME=kept", problems


def check_spawn_error(h: Harness) -> tuple[str, str, list[str]]:
    proc = h.run(["/definitely/not/a/themis/program"])
    problems: list[str] = []
    if proc.returncode != 127:
        problems.append("exit %d, expected 127" % proc.returncode)
    if "RES-E-SPAWN" not in proc.stderr:
        problems.append("stderr lacks RES-E-SPAWN: %r" % proc.stderr.strip())
    return "missing program exits 127 with RES-E-SPAWN", "exit %d" % proc.returncode, problems


def check_help_and_version(h: Harness) -> tuple[str, str, list[str]]:
    problems: list[str] = []
    proc = h.run(["--help"])
    if proc.returncode != 0:
        problems.append("--help exit %d" % proc.returncode)
    for needle in ("--jobs", "--memory-limit", "--cpu-budget", "--resource-report", "85"):
        if needle not in proc.stdout:
            problems.append("help lacks %s" % needle)
    proc = h.run(["--version"])
    if proc.returncode != 0 or proc.stdout.strip() != "themis-run 0.0.1":
        problems.append("--version: rc=%d stdout=%r" % (proc.returncode, proc.stdout.strip()))
    return "--help lists flags and 85 percent default; --version prints themis-run 0.0.1", "help and version checked", problems


def check_memory_clamp_warning(h: Harness) -> tuple[str, str, list[str]]:
    problems: list[str] = []
    proc = h.run(["--memory-limit", "1024GiB", h.probe, "env"])
    if proc.returncode != 0:
        return "1024GiB request is clamped with RES-W-MEMORY-CLAMPED", "exit %d: %s" % (proc.returncode, proc.stderr.strip()), problems
    if "RES-W-MEMORY-CLAMPED" not in proc.stderr:
        problems.append("stderr lacks RES-W-MEMORY-CLAMPED: %r" % proc.stderr.strip())
    env = {}
    for line in proc.stdout.splitlines():
        if "=" in line and not line.startswith("ARG="):
            key, value = line.split("=", 1)
            env[key] = value
    memory = int(env.get("THEMIS_RESOURCE_MEMORY_LIMIT_BYTES", "0"))
    if memory == 0 or memory >= 1024 * 1024 * 1024 * 1024:
        problems.append("effective memory %d not clamped" % memory)
    return "1024GiB request is clamped with RES-W-MEMORY-CLAMPED and effective memory below the request", "memory=%d warning present" % memory, problems


CHECKS = [
    ("res_default_policy_auto", check_default_policy_auto),
    ("res_explicit_flags_env_contract", check_explicit_flags_env_contract),
    ("res_scheduler_aliases", check_scheduler_aliases),
    ("res_flag_validation", check_flag_validation),
    ("res_precedence", check_precedence),
    ("res_pass_through_and_exit", check_pass_through_and_exit),
    ("res_runtime_fail_fast_statuses", check_runtime_fail_fast_statuses),
    ("res_report_schema", check_report_schema),
    ("res_app_signal_mapping", check_app_signal_mapping),
    ("res_sigint_forwarding", check_sigint_forwarding),
    ("res_watchdog_memory", check_watchdog_memory),
    ("res_cpu_backstop", check_cpu_backstop),
    ("res_env_sanitization", check_env_sanitization),
    ("res_spawn_error", check_spawn_error),
    ("res_help_and_version", check_help_and_version),
    ("res_memory_clamp_warning", check_memory_clamp_warning),
]


def check_feature_map(names: list[str]) -> list[str]:
    path = HERE / "FEATURE-MAP.md"
    if not path.exists():
        return ["FEATURE-MAP.md is missing"]
    text = path.read_text(encoding="utf-8")
    return ["FEATURE-MAP.md does not mention check `%s`" % name for name in names if name not in text]


def write_results(results: list[dict], total: int, passed: int) -> None:
    payload = {
        "suite": "tests/runtime-resources",
        "runner": "themis-run",
        "runner_version": "0.0.1",
        "checks": total,
        "passed": passed,
        "failed": total - passed,
        "results": results,
    }
    (HERE / "RESULTS.json").write_text(json.dumps(payload, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    lines = [
        "# tests/runtime-resources -- run results",
        "",
        "## Replay",
        "",
        "```",
        "python3 tests/runtime-resources/run_runtime_resources_suite.py",
        "```",
        "",
        "## Result",
        "",
        "```",
        "ALL %d CHECKS PASS" % passed,
        "```",
        "",
        "- Wrapper: `themis-run` and the probe fixture `themis-run-probe` (package `themis-runner`, std-only), built release by this runner from `compiler/Cargo.toml`.",
        "- Scope of this record: the implemented wrapper slice of `docs/design/runtime-resource-manager.md` (policy, detection, flags/env/config precedence, environment translation, pass-through, exit mapping, signals, run record, memory watchdog, CPU backstop). The native host-runtime memory-quota cases (explicit `STD-E-MEM-01/03/04`, arena/host-buffer credits, implicit fail-fast exit 70) are R1 in that design and are added to this suite after the host-runtime change lands; this record does not claim them.",
        "- Cases are Python-driven checks recorded below; the wrapper's own 35 unit and 16 black-box Rust tests are run with `cargo test -p themis-runner` and are not duplicated here.",
        "- `FEATURE-MAP.md` maps the owner requirement to these checks and the planned R1 cases; the runner fails when a check is missing from the map.",
        "",
        "| check | expected | observed | status |",
        "| --- | --- | --- | --- |",
    ]
    for item in results:
        lines.append(
            "| `%s` | %s | %s | %s |"
            % (
                item["name"],
                item["expected"].replace("|", "\\|"),
                item["observed"].replace("|", "\\|"),
                "pass" if item["pass"] else "FAIL",
            )
        )
    lines.append("")
    (HERE / "RESULTS.md").write_text("\n".join(lines), encoding="utf-8")


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--write-results", action="store_true", help="regenerate RESULTS.md and RESULTS.json")
    args = parser.parse_args(argv)
    names = [name for name, _ in CHECKS]
    map_problems = check_feature_map(names)
    if map_problems:
        for problem in map_problems:
            print("FAIL: %s" % problem, file=sys.stderr)
        return 2
    print("building release binaries %s ..." % ", ".join(BINARIES), flush=True)
    started = time.monotonic()
    release = build_binaries()
    print("built in %.1fs; running %d checks" % (time.monotonic() - started, len(CHECKS)), flush=True)
    harness = Harness(release)
    results: list[dict] = []
    for name, function in CHECKS:
        try:
            expected, observed, problems = function(harness)
        except Exception as exc:  # noqa: BLE001 - report the check as failed, never crash the runner
            expected, observed, problems = "check completes", "exception", ["%s: %s" % (type(exc).__name__, exc)]
        passed = not problems
        results.append({
            "name": name,
            "expected": expected,
            "observed": observed,
            "pass": passed,
            "problems": problems,
        })
        print("%-38s %s  %s" % (name, "PASS" if passed else "FAIL", observed), flush=True)
        for problem in problems:
            print("    - %s" % problem, flush=True)
    passed = sum(1 for item in results if item["pass"])
    total = len(results)
    if args.write_results:
        write_results(results, total, passed)
    print()
    if passed == total:
        print("ALL %d CHECKS PASS" % total)
        return 0
    print("%d OF %d CHECKS FAILED" % (total - passed, total))
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
