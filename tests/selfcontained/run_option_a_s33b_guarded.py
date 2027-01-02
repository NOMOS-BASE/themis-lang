#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Option A S33b guarded fixed-point, Tier A0 audit and real-chain measurement.

Historical slice runner: it pins the S33b source/C0'/C1 hashes and is not run
against later sources. S35 later implemented the 641..900 tier and moved the
fail-closed boundary to 901 (see run_option_a_s35_guarded.py and
OPTION-A-S35-GUARDED-RESULTS.json); the "no 641-900 tier" statements below
describe the S33b slice state only.

Heavy measurement runner for S33b (513..640 wide tier). It runs, strictly
serially and one process at a time (no background jobs):

  1. rebuild C0' (stage0; light) from the S33b source, or use --c0;
  2. C0' -> C1 at a 3072 MiB RSS cap (the ONE guarded S33b C0'->C1 build; the
     280-tier target is S itself, expected 4,767,744 B);
  3. Tier A0 audit of C1 (codesign strict, tamper -9, no dylibs / undefined
     symbols / artifact tool strings, 280-tier wide geometry);
  4. C1 -> C2 at a 3072 MiB cap;
  5. C2 -> C3 at a 3072 MiB cap;
  6. C1 = C2 = C3 byte fixed point + Tier A0 audits of C2 and C3;
  7. the real `option-a` chain candidate (mock=False, release_evidence=False,
     checked-in chain-fixtures-s32.json), with the guarded C1/C2/C3 passed as
     --c1/--c2/--c3 expected hashes.

The 513..640 probes are run separately by run_option_a_s33b_test.py
(--compiler <guarded C1>); the S33a 300..512 pins are revalidated by
run_option_a_s33_test.py. No 641-900 tier exists.

HOST PREFLIGHT (owner-directed after the S33 incident; S33b tightening):
before EVERY heavy compile the host must satisfy memory_pressure free% >= 55,
swap used <= 2000 MB, load average (1 min) <= 4.0, and available memory
>= limit + max(512 MiB, limit/4) (mirrors the wrapper explicit-limit
headroom). Every heavy compile runs through themis-run --memory-preflight
refuse --memory-metric rss --resource-report. If a criterion is not met the
runner refuses before invoking the compiler (exit 2); it never pushes through.
Free%, swap, load and available bytes are measured and recorded before and
after every heavy run (the chain is unguarded internally, so it is preflighted
and measured around the whole run). The runner stops immediately (exit 2, no
retry) on a child SIGKILL/SIGSEGV, a watchdog/cap trigger, a wrapper
host-memory refusal (exit 73), free% < 35, or swap used > 2400 MB.

Candidate/experimental subset only; release_evidence remains false; R7/R8
remain pending; the rich selfhost/compiler.themis is still not compiled.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import run_option_a_s33_test as s33  # noqa: E402

ROOT = s33.ROOT
SOURCE = s33.SOURCE
SOURCE_REL = "selfhost/selfcontained/option_a/compiler.themis"
BUILD = s33.BUILD
AUDIT = s33.AUDIT
CHAIN = "scripts/run_selfcontained_chain.py"
FIXTURES = "tests/selfcontained/option_a/chain-fixtures-s32.json"
C0_CAP_LABEL = "3072MiB"
C0_CAP_BYTES = 3221225472
C1_CAP_LABEL = "3072MiB"
C1_CAP_BYTES = 3221225472

# Recorded S33b pins (S33b source 135,762 B / 2,338 lines / 280 functions;
# stage0-built C0' d496818b...; C1 = C2 = C3 f1260e4f...).
EXPECTED_C0_PRIME = {
    "bytes": 1362896,
    "sha256": "d496818be262b4fe05e821791052455d942243d15046eb903456925b132dd1d1",
}
EXPECTED_C1 = {
    "bytes": 4767744,
    "sha256": "f1260e4fb8e0abd030dfac6baaadc136b29dbb2542c40b35e6b7a8d128527538",
}
EXPECTED_SOURCE = {
    "bytes": 135762,
    "sha256": "fcc619676078cd70e641d4b720511f003c2c578ea6a43f9e49997b1cfcd28199",
    "lines": 2338,
    "functions": 280,
}
EXPECTED_280 = {
    "target_bytes": 4767744,
    "text_size": 4718592,
    "pages": 1152,
    "cdlen": 36963,
    "sblen": 36983,
    "sig_size": 49152,
    "linkedit_vmaddr": 4294967296 + 4718592,
    "linkedit_fileoff": 4718592,
    "text_section_size": 4589584,
}
EXPECTED_LOAD_COMMANDS = s33.EXPECTED_LOAD_COMMANDS


def audit_compiler(artifact: Path, label: str, timeout: int = 300) -> dict:
    """Tier A0 audit of a 280-tier compiler artifact (C1/C2/C3)."""
    cmd = [sys.executable, str(AUDIT), "audit", "--tamper-exec", "--scan-source",
           "selfhost/selfcontained/option_a", "--json", "--artifact", str(artifact)]
    proc = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True, timeout=timeout)
    rec = {"label": label, "artifact": str(artifact),
           "command": " ".join(str(c) for c in cmd), "audit_exit": proc.returncode, "ok": False}
    try:
        doc = json.loads(proc.stdout)
    except Exception as exc:  # noqa: BLE001
        rec["audit_error"] = "%s: %s" % (exc, (proc.stderr or proc.stdout)[-400:])
        return rec
    arts = doc.get("artifacts", [])
    if len(arts) != 1:
        rec["audit_error"] = "expected one artifact, got %d" % len(arts)
        return rec
    a = arts[0]
    facts = a.get("facts", {})
    segs = {s.get("name"): s for s in facts.get("segments", [])}
    cs = facts.get("code_signature", {})
    text = segs.get("__TEXT", {})
    link = segs.get("__LINKEDIT", {})
    text_section = {}
    for sec in text.get("sections", []):
        if sec.get("name") == "__text":
            text_section = sec
    tamper = a.get("tamper", {})
    codesign = a.get("codesign", {})
    scan = doc.get("source_scan", {})
    geom = {
        "text_vmsize": int(text.get("vmsize", "0"), 16),
        "text_filesize": text.get("filesize"),
        "text_section_size": text_section.get("size"),
        "linkedit_vmaddr": int(link.get("vmaddr", "0"), 16),
        "linkedit_vmsize": int(link.get("vmsize", "0"), 16),
        "linkedit_filesize": link.get("filesize"),
        "linkedit_fileoff": link.get("fileoff"),
        "n_code_slots": cs.get("n_code_slots"),
        "code_limit": cs.get("code_limit"),
        "dataoff": cs.get("dataoff"),
        "datasize": cs.get("datasize"),
        "own_hashes_valid": cs.get("own_hashes_valid"),
    }
    rec.update({
        "audit_overall_ok": bool(doc.get("ok")),
        "source_scan_ok": bool(scan.get("ok")),
        "source_scan_findings": len(scan.get("findings", [])),
        "artifact_ok": bool(a.get("ok")),
        "codesign_status": codesign.get("status"),
        "tamper_status": tamper.get("status"),
        "tamper_exec_returncode": tamper.get("execution_returncode"),
        "dylibs": facts.get("dylibs"),
        "undefined_symbols": facts.get("undefined_symbols"),
        "artifact_string_findings": facts.get("artifact_string_findings"),
        "load_commands": facts.get("load_commands"),
        "geometry": geom,
        "errors": a.get("errors", []),
        "size": a.get("size"),
        "sha256": a.get("sha256"),
    })
    geom_ok = (
        geom["text_vmsize"] == EXPECTED_280["text_size"]
        and geom["text_filesize"] == EXPECTED_280["text_size"]
        and geom["text_section_size"] == EXPECTED_280["text_section_size"]
        and geom["linkedit_vmaddr"] == EXPECTED_280["linkedit_vmaddr"]
        and geom["linkedit_vmsize"] == EXPECTED_280["sig_size"]
        and geom["linkedit_filesize"] == EXPECTED_280["sig_size"]
        and geom["linkedit_fileoff"] == EXPECTED_280["linkedit_fileoff"]
        and geom["n_code_slots"] == EXPECTED_280["pages"]
        and geom["code_limit"] == EXPECTED_280["text_size"]
        and geom["dataoff"] == EXPECTED_280["text_size"]
        and geom["datasize"] == EXPECTED_280["sig_size"]
        and geom["own_hashes_valid"] is True
    )
    rec["geometry_ok"] = geom_ok
    rec["tier_a0_ok"] = bool(
        rec["audit_exit"] == 0 and rec["audit_overall_ok"] and rec["source_scan_ok"]
        and rec["source_scan_findings"] == 0 and rec["artifact_ok"]
        and rec["codesign_status"] == "pass" and rec["tamper_status"] == "pass"
        and rec["tamper_exec_returncode"] == -9
        and rec["dylibs"] == [] and rec["undefined_symbols"] == []
        and rec["artifact_string_findings"] == [] and rec["errors"] == []
        and rec["load_commands"] == EXPECTED_LOAD_COMMANDS and geom_ok)
    rec["ok"] = rec["tier_a0_ok"]
    return rec


def summarize_run(name: str, rec: dict, output: Path) -> dict:
    """Flatten one guarded compile record for the results JSON."""
    child = rec.get("child", {})
    before = rec.get("host_before", {})
    after = rec.get("host_after", {})
    return {
        "name": name,
        "command": rec.get("command"),
        "wrapper_host_memory_preflight": rec.get("wrapper_host_memory_preflight"),
        "cap_label": rec.get("cap_label"),
        "cap_bytes": rec.get("cap_bytes"),
        "memory_metric": "rss",
        "exit_status": rec.get("exit_status"),
        "duration_s": rec.get("duration_s"),
        "child": child,
        "watchdog": rec.get("watchdog"),
        "host_before": before,
        "host_after": after,
        "free_percent_before": before.get("free_percent"),
        "free_percent_after": after.get("free_percent"),
        "available_bytes_before": before.get("available_bytes"),
        "available_bytes_after": after.get("available_bytes"),
        "swap_before": before.get("swap"),
        "swap_after": after.get("swap"),
        "swap_used_mb_before": before.get("swap_used_mb"),
        "swap_used_mb_after": after.get("swap_used_mb"),
        "load_before": [before.get("load1"), before.get("load5"), before.get("load15")],
        "load_after": [after.get("load1"), after.get("load5"), after.get("load15")],
        "stop_reasons": rec.get("stop_reasons", []),
        "output_bytes": output.stat().st_size if output.is_file() else None,
        "output_sha256": s33.sha256_file(output) if output.is_file() else None,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description="Option A S33b guarded fixed point, audits and real chain")
    parser.add_argument("--c0", help="Existing C0' executable (default: build with scripts/build_option_a_compiler.py)")
    parser.add_argument("--work-dir", default="/tmp/s33b/guarded")
    parser.add_argument("--write-results", action="store_true")
    parser.add_argument("--fixture-manifest", default=FIXTURES)
    parser.add_argument("--free-min", type=float, default=s33.DEFAULT_FREE_MIN)
    parser.add_argument("--swap-max-mb", type=float, default=s33.DEFAULT_SWAP_MAX_MB)
    parser.add_argument("--load-max", type=float, default=s33.DEFAULT_LOAD_MAX)
    parser.add_argument("--preflight-only", action="store_true")
    args = parser.parse_args()
    thresholds = {"free_min": args.free_min, "swap_max_mb": args.swap_max_mb,
                  "load_max": args.load_max,
                  "available_min": s33.required_available_bytes(C0_CAP_BYTES)}

    host0 = s33.host_state()
    pre0 = s33.preflight_failures(host0, args.free_min, args.swap_max_mb,
                                  args.load_max, thresholds["available_min"])
    print("HOST PREFLIGHT: %s" % s33.host_line(host0))
    if pre0:
        print("HOST PREFLIGHT: REFUSE (%s)" % "; ".join(pre0), file=sys.stderr)
        return 2
    if args.preflight_only:
        print("HOST PREFLIGHT: PASS")
        return 0

    work = Path(args.work_dir)
    work.mkdir(parents=True, exist_ok=True)
    failures = []
    stop_reasons = []

    def fail(msg):
        failures.append(msg)
        print("FAIL " + msg, file=sys.stderr)

    # 0. Source shape / pins (static).
    src_text = SOURCE.read_text(encoding="utf-8")
    source_fns = len(re.findall(r"(?m)^  (?:export version 1 )?fn ", src_text))
    source_doc = {"path": SOURCE_REL, "bytes": SOURCE.stat().st_size,
                  "sha256": s33.sha256_file(SOURCE), "functions": source_fns,
                  "lines": src_text.count("\n")}
    if (source_doc["sha256"] != EXPECTED_SOURCE["sha256"]
            or source_doc["bytes"] != EXPECTED_SOURCE["bytes"]
            or source_fns != EXPECTED_SOURCE["functions"]
            or source_doc["lines"] != EXPECTED_SOURCE["lines"]):
        fail("source pin mismatch: %r != expected %r" % (source_doc, EXPECTED_SOURCE))

    # 1. C0' (rebuild or --c0).
    if args.c0:
        c0 = Path(args.c0)
        if not c0.is_file():
            print("FAIL C0' not found: %s" % c0, file=sys.stderr)
            return 1
        c0_build = {"compiler": str(c0), "compiler_sha256": s33.sha256_file(c0),
                    "compiler_bytes": c0.stat().st_size, "note": "provided with --c0"}
    else:
        seed_dir = work / "c0-build"
        build = subprocess.run([sys.executable, str(BUILD), "--out-dir", str(seed_dir)],
                               cwd=str(ROOT), capture_output=True, text=True, timeout=1500)
        if build.returncode != 0:
            fail("build_option_a_compiler failed: " + (build.stderr or build.stdout).strip()[-700:])
            print("option A S33b guarded: FAIL")
            return 1
        c0_build = json.loads((seed_dir / "build.json").read_text())
        c0 = Path(c0_build["compiler"])
    c0_sha = s33.sha256_file(c0)
    c0_bytes = c0.stat().st_size
    if (c0_sha != EXPECTED_C0_PRIME["sha256"] or c0_bytes != EXPECTED_C0_PRIME["bytes"]):
        fail("C0' pin mismatch: %d B %s != expected %r" % (c0_bytes, c0_sha, EXPECTED_C0_PRIME))
    print("C0': %s (%d B, sha256 %s)" % (c0, c0_bytes, c0_sha))
    print("memory protocol: free_min=%s swap_max_mb=%s load_max=%s stop_free<%s stop_swap>%s serial=yes wrapper_preflight=refuse" % (
        args.free_min, args.swap_max_mb, args.load_max, s33.STOP_FREE_MIN, s33.STOP_SWAP_MAX_MB))

    c1 = work / "C1.macho"
    c2 = work / "C2.macho"
    c3 = work / "C3.macho"
    guarded_runs = []
    pins = {}
    audits = []

    def do_step(name, compiler, source, out, cap_label, cap_bytes, report_name):
        rec = s33.run_guarded_compile(compiler, source, out, cap_label=cap_label,
                                      cap_bytes=cap_bytes, report_path=work / report_name,
                                      thresholds=thresholds)
        run = summarize_run(name, rec, out)
        guarded_runs.append(run)
        print("%s: rc=%s child=%s rss=%s wall=%ss free=%s->%s swap=%s->%sMB avail=%s->%sB%s" % (
            name, run["exit_status"], run["child"].get("exit_code"),
            run["child"].get("peak_rss_bytes"), run["duration_s"],
            run["free_percent_before"], run["free_percent_after"],
            run["swap_used_mb_before"], run["swap_used_mb_after"],
            run["available_bytes_before"], run["available_bytes_after"],
            (" STOP=" + "; ".join(run["stop_reasons"])) if run["stop_reasons"] else ""))
        if rec.get("aborted"):
            stop_reasons.extend(["%s preflight refused: %s" % (
                name, "; ".join(rec.get("preflight_failures", [])))])
        if rec.get("stop_reasons"):
            stop_reasons.extend("%s: %s" % (name, s) for s in rec["stop_reasons"])
        return rec

    # 2. C0' -> C1 (ONE guarded C0'->C1 build for S33b; 3072 MiB).
    r1 = do_step("c0_to_c1", c0, Path(SOURCE_REL), c1, C0_CAP_LABEL, C0_CAP_BYTES,
                 "c0-to-c1.resources.json")
    if not r1.get("aborted") and not r1.get("stop_reasons"):
        if not (r1.get("exit_status") == 0 and r1["child"].get("exit_code") == 0 and c1.is_file()):
            fail("C0' -> C1 failed: rc=%r child=%r artifact=%r stderr=%r" % (
                r1.get("exit_status"), r1["child"].get("exit_code"), c1.is_file(),
                (r1.get("stderr_tail") or "")[-300:]))
        elif c1.stat().st_size != EXPECTED_280["target_bytes"]:
            fail("C0' -> C1 size %d != expected 280-tier %d" % (
                c1.stat().st_size, EXPECTED_280["target_bytes"]))
    if c1.is_file():
        c1.chmod(0o755)
        pins["c1"] = {"bytes": c1.stat().st_size, "sha256": s33.sha256_file(c1)}
        if pins["c1"]["sha256"] != EXPECTED_C1["sha256"]:
            fail("C1 pin mismatch: %s != expected %s" % (pins["c1"]["sha256"], EXPECTED_C1["sha256"]))

    # 3. Audit C1 + C1 -> C2.
    if c1.is_file() and not stop_reasons:
        a1 = audit_compiler(c1, "C1")
        audits.append(a1)
        print("audit C1: ok=%s codesign=%s tamper=%s tamper_rc=%s geom_ok=%s source_findings=%s" % (
            a1.get("ok"), a1.get("codesign_status"), a1.get("tamper_status"),
            a1.get("tamper_exec_returncode"), a1.get("geometry_ok"), a1.get("source_scan_findings")))
        if not a1.get("ok"):
            fail("C1 Tier A0 audit failed: %r" % {k: a1.get(k) for k in (
                "audit_overall_ok", "codesign_status", "tamper_status", "tamper_exec_returncode",
                "dylibs", "undefined_symbols", "artifact_string_findings", "geometry", "errors", "audit_error")})
        r2 = do_step("c1_to_c2", c1, Path(SOURCE_REL), c2, C1_CAP_LABEL, C1_CAP_BYTES,
                     "c1-to-c2.resources.json")
        if not r2.get("aborted") and not r2.get("stop_reasons"):
            if not (r2.get("exit_status") == 0 and r2["child"].get("exit_code") == 0 and c2.is_file()):
                fail("C1 -> C2 failed: rc=%r child=%r artifact=%r stderr=%r" % (
                    r2.get("exit_status"), r2["child"].get("exit_code"), c2.is_file(),
                    (r2.get("stderr_tail") or "")[-300:]))
        if c2.is_file():
            c2.chmod(0o755)
            pins["c2"] = {"bytes": c2.stat().st_size, "sha256": s33.sha256_file(c2)}

    # 4. Audit C2 + C2 -> C3.
    if c2.is_file() and not stop_reasons:
        a2 = audit_compiler(c2, "C2")
        audits.append(a2)
        print("audit C2: ok=%s codesign=%s tamper=%s tamper_rc=%s geom_ok=%s" % (
            a2.get("ok"), a2.get("codesign_status"), a2.get("tamper_status"),
            a2.get("tamper_exec_returncode"), a2.get("geometry_ok")))
        if not a2.get("ok"):
            fail("C2 Tier A0 audit failed")
        r3 = do_step("c2_to_c3", c2, Path(SOURCE_REL), c3, C1_CAP_LABEL, C1_CAP_BYTES,
                     "c2-to-c3.resources.json")
        if not r3.get("aborted") and not r3.get("stop_reasons"):
            if not (r3.get("exit_status") == 0 and r3["child"].get("exit_code") == 0 and c3.is_file()):
                fail("C2 -> C3 failed: rc=%r child=%r artifact=%r stderr=%r" % (
                    r3.get("exit_status"), r3["child"].get("exit_code"), c3.is_file(),
                    (r3.get("stderr_tail") or "")[-300:]))
        if c3.is_file():
            c3.chmod(0o755)
            pins["c3"] = {"bytes": c3.stat().st_size, "sha256": s33.sha256_file(c3)}

    # 5. Audit C3 + fixed point.
    if c3.is_file() and not stop_reasons:
        a3 = audit_compiler(c3, "C3")
        audits.append(a3)
        print("audit C3: ok=%s codesign=%s tamper=%s tamper_rc=%s geom_ok=%s" % (
            a3.get("ok"), a3.get("codesign_status"), a3.get("tamper_status"),
            a3.get("tamper_exec_returncode"), a3.get("geometry_ok")))
        if not a3.get("ok"):
            fail("C3 Tier A0 audit failed")
    fixed_ok = bool(
        pins.get("c1") and pins.get("c2") and pins.get("c3")
        and pins["c1"]["sha256"] == pins["c2"]["sha256"] == pins["c3"]["sha256"]
        and pins["c1"]["sha256"] == EXPECTED_C1["sha256"])
    if pins.get("c1") and pins.get("c2") and pins.get("c3"):
        if not fixed_ok:
            fail("fixed point failed: C1=%s C2=%s C3=%s expected=%s" % (
                pins["c1"]["sha256"], pins["c2"]["sha256"], pins["c3"]["sha256"],
                EXPECTED_C1["sha256"]))

    # 6. Real option-a chain candidate (serial; preflighted and measured around the whole run).
    chain_rec = {"ok": False, "ran": False}
    if not stop_reasons and not failures:
        before = s33.host_state()
        pre = s33.preflight_failures(before, args.free_min, args.swap_max_mb,
                                     args.load_max, thresholds["available_min"])
        chain_rec = {"ran": False, "host_before": before, "preflight_failures": pre}
        if pre:
            stop_reasons.extend(["chain preflight refused: %s" % "; ".join(pre)])
        else:
            chain_dir = work / "chain"
            chain_report = work / "chain-report.json"
            cmd = [sys.executable, str(CHAIN), "option-a", "--c0", str(c0),
                   "--source", SOURCE_REL, "--fixture-manifest", args.fixture_manifest,
                   "--c1", str(c1), "--c2", str(c2), "--c3", str(c3),
                   "--output-dir", str(chain_dir), "--report", str(chain_report), "--json"]
            t0 = time.monotonic()
            timed_out = False
            try:
                proc = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True, timeout=900)
                rc, stdout, stderr = proc.returncode, proc.stdout, proc.stderr
            except subprocess.TimeoutExpired:
                timed_out = True
                rc, stdout, stderr = None, "", "timeout after 900s"
            duration = round(time.monotonic() - t0, 2)
            after = s33.host_state()
            report = {}
            if chain_report.is_file():
                try:
                    report = json.loads(chain_report.read_text(encoding="utf-8"))
                except Exception as exc:  # noqa: BLE001
                    report = {"parse_error": str(exc)}
            ch = report.get("chain", {}) or {}
            fixtures = report.get("fixtures", []) or []
            audit_apps = (report.get("audits", {}) or {}).get("apps", []) or []
            clean = report.get("clean_env", {}) or {}
            fixture_failures = 0
            for f in fixtures:
                comp_ok = bool((f.get("compile") or {}).get("ok"))
                audit_ok = bool((f.get("audit") or {}).get("ok"))
                run_ok = bool((f.get("run") or {}).get("ok"))
                matches = (f.get("run") or {}).get("matches", {}) or {}
                if not (comp_ok and audit_ok and run_ok and all(matches.get(k) for k in ("exit", "stdout", "stderr"))):
                    fixture_failures += 1
            stops = []
            if timed_out:
                stops.append("chain timeout after 900s")
            if before.get("free_percent") is not None and after.get("free_percent") is not None and after["free_percent"] < s33.STOP_FREE_MIN:
                stops.append("free%% after chain %s < %s" % (after["free_percent"], s33.STOP_FREE_MIN))
            if after.get("swap_used_mb") is not None and after["swap_used_mb"] > s33.STOP_SWAP_MAX_MB:
                stops.append("swap used after chain %s MB > %s MB" % (after["swap_used_mb"], s33.STOP_SWAP_MAX_MB))
            if stops:
                stop_reasons.extend(stops)
            chain_rec = {
                "ran": True,
                "command": " ".join(str(c) for c in cmd),
                "exit_status": rc,
                "duration_s": duration,
                "host_before": before,
                "host_after": after,
                "free_percent_before": before.get("free_percent"),
                "free_percent_after": after.get("free_percent"),
                "available_bytes_before": before.get("available_bytes"),
                "available_bytes_after": after.get("available_bytes"),
                "swap_before": before.get("swap"),
                "swap_after": after.get("swap"),
                "swap_used_mb_before": before.get("swap_used_mb"),
                "swap_used_mb_after": after.get("swap_used_mb"),
                "load_before": [before.get("load1"), before.get("load5"), before.get("load15")],
                "load_after": [after.get("load1"), after.get("load5"), after.get("load15")],
                "stop_reasons": stops,
                "report": str(chain_report),
                "result": "PASS" if report.get("ok") else "FAIL",
                "ok_report": bool(report.get("ok")),
                "mode": report.get("mode"),
                "bootstrap_kind": (report.get("bootstrap") or {}).get("kind"),
                "evidence_class": report.get("evidence_class"),
                "mock": report.get("mock"),
                "release_evidence": report.get("release_evidence"),
                "chain": {k: ch.get(k) for k in (
                    "complete", "fixed_point", "stop_reason", "produced", "c1_sha256",
                    "c2_sha256", "c3_sha256")},
                "fixture_stage_runs": len(fixtures),
                "fixture_failures": fixture_failures,
                "apps_audited": len(audit_apps),
                "apps_all_ok": bool(audit_apps) and all(bool(a.get("ok")) for a in audit_apps),
                "clean_env": {"checks": len(clean.get("checks", []) or []),
                              "all_path_isolated": clean.get("all_path_isolated"),
                              "forbidden_tools_resolvable": clean.get("forbidden_tools_resolvable")},
                "errors": report.get("errors", []),
                "stdout_tail": (stdout or "").strip()[-500:],
                "stderr_tail": (stderr or "").strip()[-500:],
            }
            chain_hashes_ok = bool(
                ch.get("c1_sha256") == pins.get("c1", {}).get("sha256")
                and ch.get("c2_sha256") == pins.get("c2", {}).get("sha256")
                and ch.get("c3_sha256") == pins.get("c3", {}).get("sha256"))
            chain_rec["hashes_match_guarded"] = chain_hashes_ok
            chain_ok = bool(
                rc == 0 and report.get("ok") and report.get("evidence_class") == "option-a-candidate-chain"
                and report.get("mock") is False and report.get("release_evidence") is False
                and ch.get("complete") is True and ch.get("fixed_point") is True
                and not report.get("errors") and fixture_failures == 0
                and len(fixtures) == 40 and len(audit_apps) == 40 and chain_rec["apps_all_ok"]
                and clean.get("all_path_isolated") is True
                and clean.get("forbidden_tools_resolvable") is False and chain_hashes_ok
                and not stops)
            chain_rec["ok"] = chain_ok
            print("chain: ran=%s result=%s exit=%s duration=%ss fixtures=%d failures=%d apps=%d free=%s->%s swap=%s->%sMB hashes_match=%s%s" % (
                True, chain_rec["result"], rc, duration, len(fixtures), fixture_failures,
                len(audit_apps), before.get("free_percent"), after.get("free_percent"),
                before.get("swap_used_mb"), after.get("swap_used_mb"), chain_hashes_ok,
                (" STOP=" + "; ".join(stops)) if stops else ""))
            if not chain_ok and not stops:
                fail("real option-a chain failed: %r" % {
                    k: chain_rec.get(k) for k in (
                        "result", "ok_report", "evidence_class", "mock", "release_evidence",
                        "chain", "fixture_stage_runs", "fixture_failures", "apps_audited",
                        "apps_all_ok", "clean_env", "errors", "hashes_match_guarded")})
    else:
        chain_rec = {"ran": False, "ok": False, "skipped": "stopped or earlier failure"}

    host_end = s33.host_state()
    tier_a0_ok = bool(audits) and all(a.get("ok") for a in audits) and len(audits) == 3
    ok = bool(not failures and not stop_reasons and tier_a0_ok and fixed_ok and chain_rec.get("ok"))
    c0_peak = next((r["child"].get("peak_rss_bytes") for r in guarded_runs if r["name"] == "c0_to_c1"), None)
    c0_peak_above_cap = bool(c0_peak is not None and c0_peak > C0_CAP_BYTES)
    if c0_peak_above_cap:
        qualification = ("C0'->C1 observed child peak RSS %d B is %d B above the nominal 3072 MiB cap (%d B); "
                         "the watchdog did not trigger and the compile exited 0 (the peak is sampled between "
                         "watchdog checks; the C0' seed's stage0 allocator has a ~38.2 GB footprint and its "
                         "resident peak varies with host reclaim). Per the owner directive this is flagged as "
                         "near/above-cap; no retry was made. C1->C2 and C2->C3 stayed far below the cap." % (
                             c0_peak, c0_peak - C0_CAP_BYTES, C0_CAP_BYTES))
    else:
        qualification = ("C0'->C1 observed child peak RSS %s B is within the nominal 3072 MiB cap (%d B)." % (
            c0_peak, C0_CAP_BYTES))
    all_guarded = []
    for run in guarded_runs:
        all_guarded.append({k: run[k] for k in (
            "name", "command", "wrapper_host_memory_preflight", "cap_label", "cap_bytes",
            "memory_metric", "exit_status", "duration_s", "child", "watchdog",
            "host_before", "host_after", "free_percent_before", "free_percent_after",
            "available_bytes_before", "available_bytes_after", "swap_before", "swap_after",
            "swap_used_mb_before", "swap_used_mb_after", "load_before", "load_after",
            "stop_reasons", "output_bytes", "output_sha256")})
    record = {
        "schema": "themis.option_a_s33b_guarded_results.v1",
        "slice": "S33b guarded fixed point (C0'->C1 3072MiB, C1->C2/C2->C3 3072MiB), Tier A0 audits, real option-a candidate chain; 513..640 wide tier source; candidate/experimental subset only",
        "plan": "selfhost/selfcontained/OPTION-A.md",
        "source": source_doc,
        "c0_seed": {"stage0_built": True, "gating": False, "build": {k: c0_build.get(k) for k in (
            "compiler", "compiler_sha256", "compiler_bytes", "source_sha256", "source_bytes",
            "seed_bindings_sha256", "seed_runtime_c_sha256", "seed_runtime_asm_sha256",
            "entry_asm_sha256", "bootstrap_recursion_budget", "note")}},
        "memory_protocol": {
            "serial": True, "one_heavy_process_at_a_time": True, "background_jobs": False,
            "preflight": {"free_percent_min": args.free_min,
                          "swap_used_mb_max": args.swap_max_mb,
                          "load1_max": args.load_max,
                          "available_min_bytes": thresholds["available_min"],
                          "wrapper_preflight": "themis-run --memory-preflight refuse (RES-E-HOST-MEMORY exit 73 => stop)",
                          "refuse_behavior": "exit 2, no heavy compile invoked"},
            "stop_conditions": {"free_percent_below": s33.STOP_FREE_MIN,
                                "swap_used_mb_above": s33.STOP_SWAP_MAX_MB,
                                "child_signal": "stop", "watchdog_trigger": "stop",
                                "wrapper_host_memory_refusal": "stop", "retry_on_stop": False},
            "caps": {"c0_to_c1": C0_CAP_LABEL, "c1_to_c2": C1_CAP_LABEL,
                     "c2_to_c3": C1_CAP_LABEL,
                     "probe_compiles": "3072MiB in run_option_a_s33b_test.py --compiler C1"},
            "note": "Host state (memory_pressure free%, sysctl vm.swapusage, os.getloadavg, vm_stat available bytes) is recorded before/after every heavy run. The option-a chain runs its own C0'->C1/C1->C2/C2->C3 internally without per-compile caps; it is preflighted before the run and measured around the whole run.",
        },
        "geometry": {"tier": "280-function wide tier (widestride, maxf 280, hbase 4,587,536, stride 16,384, code_size 4,589,584)",
                     "expected": EXPECTED_280,
                     "note": "derived from text_size=round_up_64KiB(1024+code_size+65536), pages=text_size/4096, cdlen=99+pages*32, sblen=20+cdlen, sig_size=round_up_16KiB(sblen); S33b 640 tier target 10,715,136 B is covered by OPTION-A-S33B-RESULTS.json"},
        "pins": {"c0_prime": {"bytes": c0_bytes, "sha256": c0_sha, "gating": False, "stage0_built": True},
                 "source": {"bytes": source_doc["bytes"], "sha256": source_doc["sha256"],
                            "functions": source_doc["functions"], "lines": source_doc["lines"]},
                 "c1": pins.get("c1"), "c2": pins.get("c2"), "c3": pins.get("c3"),
                 "expected_c1": EXPECTED_C1,
                 "fixed_point": fixed_ok},
        "guarded_rss_runs": all_guarded,
        "tier_a0_audit": {"overall_ok": tier_a0_ok,
                          "source_scan_ok": all(a.get("source_scan_ok") for a in audits) if audits else None,
                          "source_scan_findings": sum(a.get("source_scan_findings", 0) for a in audits),
                          "artifacts": audits},
        "fixed_point": {"ok": fixed_ok,
                        "c1_sha256": pins.get("c1", {}).get("sha256"),
                        "c2_sha256": pins.get("c2", {}).get("sha256"),
                        "c3_sha256": pins.get("c3", {}).get("sha256"),
                        "c1_bytes": pins.get("c1", {}).get("bytes"),
                        "c2_bytes": pins.get("c2", {}).get("bytes"),
                        "c3_bytes": pins.get("c3", {}).get("bytes")},
        "c0_to_c1_peak_rss_bytes": c0_peak,
        "c0_to_c1_peak_above_nominal_cap": c0_peak_above_cap,
        "qualification": qualification,
        "real_chain": chain_rec,
        "host_before": host0,
        "host_after": host_end,
        "ok": ok,
        "stopped": bool(stop_reasons),
        "stop_reasons": stop_reasons,
        "failures": failures,
        "notes": "Guard rails for this slice: host preflight free% >= 55, swap used <= 2000 MB, load1 <= 4.0, available >= limit + max(512 MiB, limit/4) before every heavy compile; wrapper --memory-preflight refuse; stop on SIGKILL/SIGSEGV, watchdog/cap kill, wrapper refusal, free% < 35, or swap used > 2400 MB. 513..640 probes (target 10,715,136 B) are in OPTION-A-S33B-RESULTS.json; the S33a 300..512 pins and the 641 count-guard negative are in OPTION-A-S33B-S33-REVALIDATION.json. No 641-900 tier. C1/C2/C3 are candidate/experimental; release_evidence=false; R7/R8 pending; rich selfhost/compiler.themis is not compiled. Full S2-S8/S11 suite loop skipped this slice for host safety.",
    }
    if args.write_results:
        (HERE / "OPTION-A-S33B-GUARDED-RESULTS.json").write_text(
            json.dumps(record, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print("HOST after: %s" % s33.host_line(host_end))
    print("option A S33b guarded: %s (fixed_point=%s tier_a0=%s chain=%s failures=%d%s)" % (
        "pass" if ok else "fail", fixed_ok, tier_a0_ok, chain_rec.get("ok"),
        len(failures), (", stopped: " + "; ".join(stop_reasons)) if stop_reasons else ""))
    if ok:
        return 0
    return 2 if stop_reasons else 1


if __name__ == "__main__":
    sys.exit(main())
