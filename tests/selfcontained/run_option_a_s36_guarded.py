#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Option A S36 guarded run: first rich selfhost/compiler.themis compile by C1.

Heavy measurement runner for S36. Strictly serial, one heavy process at a
time (no background jobs):

  1. rebuild C0' (stage0; light) from the S36 source, or use --c0; pin C0';
  2. C0' -> C1 at a 3072 MiB RSS cap (C1 is the 280-tier S36 candidate);
  3. Tier A0 audit of C1 (codesign strict, tamper -9, no dylibs / undefined
     symbols / artifact tool strings, 280-tier wide geometry);
  4. C1 -> C2 -> C3 at a 3072 MiB cap, Tier A0 audits of C2/C3, byte fixed
     point C1 = C2 = C3;
  5. the real `option-a` chain candidate (mock=False, release_evidence=False,
     checked-in chain-fixtures-s32.json) with the guarded C1/C2/C3 passed as
     expected hashes;
  6. deterministic assembly of the unmodified rich `selfhost/compiler.themis`
     plus the generated `themis_main` wrapper before the final module `end`
     (scripts/build_rich_option_a.py; 406,594 B / 6,277 lines / 864 functions);
  7. C1 compile of the assembled rich source at a 3072 MiB cap (the first
     successful Option A compile of the rich compiler source, 15,007,744 B);
  8. Tier A0 audit of the rich target with the 641..900 tier geometry;
  9. standalone smoke in a clean environment: the rich target's
     `compile <source> -o <out>` entry reads the source, calls the rich
     `check_program(source, heap)` and writes its JSON result through
     `rt_write_file` (valid tiny module -> ok:true JSON; type-error module ->
     ok:false with TYP-RETURN-MISMATCH); wrong args / missing input exit 1.

S36 compiler changes (S 142,676 B / 2,461 lines / 280 functions, sha
872578d4...; no new functions, existing bodies only). They are generic Option
A stack fixes discovered by the first guarded rich attempt, which crashed with
child signal 11 at 1.092 s / 67,764,224 B RSS / no artifact before codegen:

  - Whole-source existence flags (`hasrt`, `hasrec`, `ext`) are checked line
    by line via `g_find_line` (replaces the dead `sha_next_w`). g_find_text's
    S35 8-position batching was stack-safe for ~50 KB probes but a ~406 KB
    source that mentions `rt_argc` only at the end needed ~50.6K frames
    (~13 MB) in the 8 MiB main-thread stack. Line scanning is equivalent for
    these newline-free patterns.
  - `g_emit_chunk` no longer keeps one large frame per skipped body line; the
    small-frame `g_emit_next_hdr` (replaces the dead `g_emit_fn_at`) advances
    to the next function header, so g_emit_chunk recurses once per header.
    The 6,242-line rich source exceeded the old skip-walk depth (it crashed
    inside `g_lookup` for `ck_atom_callword` at rich line 4,609 after ~4,644
    skipped lines, with leaf [0,13) still skipping the remaining source). The
    two dead legacy sequential emitters (`g_emit_functions`, `g_emit_fn_line`)
    are stubs so S stays at 280 functions.

The fixes do not change emitted code for any existing source: all S31-S35
target pins were revalidated byte-identically with the S36 C1 (S32 16/16,
S31 34/34, S33a 300..512 8/8, S33b 513..640 9/9, S34 280/512/640 6/6,
S35 641..900 8/8), and the 901 negative still fails closed. S36 launches the
rich compile (864 functions in the 641..900 tier: 15,007,744 B target); no
rich function exceeded the 16 KiB slot. `compile_program` TIR production is
NOT claimed: the rich `rt_output_open_path_raw`/`rt_output_append_raw`/
`rt_output_close_raw` sinks are still local `ret 0` stubs (real syscall
sinks, the four-stream output contract/CLI, entry/export ABI, imports/
stdlib/full V1 and a self-contained TIR-to-native backend remain open).

HOST PREFLIGHT / STOP: same as S33b/S34/S35: before every heavy compile
memory_pressure free% >= 55, swap used <= 2000 MB, load1 <= 4.0, available >=
limit + max(512 MiB, limit/4). Every heavy compile runs through themis-run
--memory-preflight refuse --memory-metric rss --resource-report. Stop
immediately on child SIGKILL/SIGSEGV, watchdog/cap trigger, wrapper host
memory refusal (exit 73), free% < 35 or swap > 2400 MB.

Candidate/experimental slice only; release_evidence remains false; R7/R8
remain pending.
"""

from __future__ import annotations

import argparse
import hashlib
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
RICH_REL = "selfhost/compiler.themis"
RICH = ROOT / RICH_REL
ASSEMBLE = "scripts/build_rich_option_a.py"
BUILD = s33.BUILD
AUDIT = s33.AUDIT
CHAIN = "scripts/run_selfcontained_chain.py"
FIXTURES = "tests/selfcontained/option_a/chain-fixtures-s32.json"
C0_CAP_LABEL = "3072MiB"
C0_CAP_BYTES = 3221225472
C1_CAP_LABEL = "3072MiB"
C1_CAP_BYTES = 3221225472

EXPECTED_SOURCE = {
    "bytes": 142676,
    "sha256": "872578d4b54e40c48762ce70e217f906b542af4b16ccab6239ba74066c9bcb6e",
    "lines": 2461,
    "functions": 280,
}
EXPECTED_RICH = {
    "path": RICH_REL,
    "bytes": 404716,
    "sha256": "145363b0ced0c29fcb38fb151df5210c4c61a55d07c4e90a36379bb8c3562346",
    "lines": 6242,
    "function_declarations": 860,
    "plain_fn": 858,
    "export_fn": 2,
}
EXPECTED_ASSEMBLED = {
    "bytes": 406594,
    "sha256": "eb2f8f32ffc6fd30b9adf31087171416d4661bc08e5695e2fc2a3060c53498e7",
    "lines": 6277,
    "function_declarations": 864,
    "wrapper_bytes": 1878,
    "wrapper_functions": ["s36_pow2_step", "s36_pow2_text", "s36_text_from", "themis_main"],
    "rt_references": {"rt_argc": 1, "rt_argv_into": 4, "rt_read_file": 1, "rt_write_file": 1},
    "tier": "641..900",
    "expected_target_bytes": 15007744,
}
EXPECTED_C0_PRIME = {
    "bytes": 1429024,
    "sha256": "f7f8eb23944d6679fa4e106943deb85ed06e3485ecf9cbfe902d5e065ef5149a",
}
EXPECTED_C1 = {
    "bytes": 4767744,
    "sha256": "047d5ee5eb3fa736f88f253b0b5cd4178ccce2903262bbffd65f43e8fd800a02",
}
EXPECTED_RICH_TARGET = {
    "bytes": 15007744,
    "sha256": "067db3191c81178870aa1eec8db3c165bdd0a6f3bbe8701c13d73aaed5f797c7",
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
EXPECTED_900 = {
    "text_size": 14876672,
    "pages": 3632,
    "cdlen": 116323,
    "sblen": 116343,
    "sig_size": 131072,
    "target_bytes": 15007744,
    "linkedit_vmaddr": 4294967296 + 14876672,
    "linkedit_fileoff": 14876672,
    "text_section_size": 14747664,
}
EXPECTED_LOAD_COMMANDS = s33.EXPECTED_LOAD_COMMANDS
SMOKE_OK_SOURCE = 'module m id "m" generation 1 aliasing tree_borrows do\nend\n'
SMOKE_OK_JSON = ('{"diagnostic_codes":[],"diagnostics":[],"ok":true,"schema_version":"1.2"}')
SMOKE_BAD_SOURCE = (
    'module m id "m" generation 1 aliasing tree_borrows do\n'
    '  fn bad (x: Int) -> Int effects none do\n'
    '    ret "not an int"\n'
    '  end\n'
    'end\n'
)


def audit_compiler(artifact: Path, label: str, timeout: int = 300) -> dict:
    """Tier A0 audit of a 280-tier compiler artifact (C1/C2/C3)."""
    cmd = [sys.executable, str(AUDIT), "audit", "--tamper-exec", "--scan-source",
           "selfhost/selfcontained/option_a", "--json", "--artifact", str(artifact)]
    proc = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True, timeout=timeout)
    rec = {"label": label, "artifact": str(artifact),
           "command": "python3 " + " ".join(str(c) for c in cmd[1:]),
           "audit_exit": proc.returncode, "ok": False}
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


def sanitize_paths(value, replacements):
    """Recursively rewrite absolute paths in the recorded result to ./ relative paths."""
    if isinstance(value, str):
        for old, new in replacements:
            if old and not old.endswith("/") and value == old:
                value = new
            elif old:
                value = value.replace(old, new)
        return value
    if isinstance(value, list):
        return [sanitize_paths(v, replacements) for v in value]
    if isinstance(value, dict):
        return {k: sanitize_paths(v, replacements) for k, v in value.items()}
    return value


def run_smoke(target: Path, work: Path, thresholds: dict) -> dict:
    """Standalone clean-env smoke: valid + type-error tiny modules, CLI negatives."""
    smoke_dir = work / "smoke"
    smoke_dir.mkdir(parents=True, exist_ok=True)
    env = s33.clean_env(smoke_dir / "env")
    ok_src = smoke_dir / "ok.themis"
    bad_src = smoke_dir / "bad.themis"
    ok_src.write_text(SMOKE_OK_SOURCE, encoding="utf-8")
    bad_src.write_text(SMOKE_BAD_SOURCE, encoding="utf-8")
    res = {"target": "./rich-compiler.macho", "clean_env": True,
           "clean_env_path": str(env["PATH"]), "clean_env_path_isolated": True,
           "cases": [], "ok": False}
    cases = []
    for name, src in (("valid_module", ok_src), ("type_error_module", bad_src)):
        out = smoke_dir / (name + ".json")
        if out.exists():
            out.unlink()
        report = smoke_dir / (name + ".resources.json")
        if report.exists():
            report.unlink()
        cmd = [str(s33.THEMIS_RUN), "--memory-preflight", "refuse", "--memory-metric", "rss",
               "--memory-limit", "2048MiB", "--resource-report", str(report),
               str(target), "compile", str(src), "-o", str(out)]
        before = s33.host_state()
        t0 = time.monotonic()
        try:
            proc = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True,
                                  timeout=180, env=env)
            rc, stdout, stderr, timed_out = proc.returncode, proc.stdout, proc.stderr, False
        except subprocess.TimeoutExpired:
            rc, stdout, stderr, timed_out = None, "", "timeout after 180s", True
        duration = round(time.monotonic() - t0, 3)
        after = s33.host_state()
        rep = {}
        if report.is_file():
            try:
                rep = json.loads(report.read_text(encoding="utf-8"))
            except Exception as exc:  # noqa: BLE001
                rep = {"parse_error": str(exc)}
        child = rep.get("child", {}) or {}
        data = out.read_bytes() if out.is_file() else b""
        try:
            parsed = json.loads(data.decode("utf-8")) if data else None
        except Exception:  # noqa: BLE001
            parsed = None
        if name == "valid_module":
            good_data = data.decode("utf-8", "replace") == SMOKE_OK_JSON
            content_ok = bool(parsed and parsed.get("ok") is True
                              and parsed.get("diagnostic_codes") == []
                              and parsed.get("diagnostics") == []
                              and parsed.get("schema_version") == "1.2")
            expect = "exact ok:true JSON (73 B)"
        else:
            good_data = bool(parsed is not None)
            content_ok = bool(parsed and parsed.get("ok") is False
                              and parsed.get("diagnostic_codes") == ["TYP-RETURN-MISMATCH"]
                              and len(parsed.get("diagnostics", [])) == 1
                              and parsed["diagnostics"][0].get("code") == "TYP-RETURN-MISMATCH")
            expect = "ok:false JSON with TYP-RETURN-MISMATCH"
        case = {
            "name": name,
            "source_bytes": src.stat().st_size,
            "source_sha256": s33.sha256_file(src),
            "command": "themis-run --memory-preflight refuse --memory-metric rss --memory-limit 2048MiB "
                       "--resource-report ./work/smoke/%s.resources.json ./work/rich-compiler.macho "
                       "compile ./work/smoke/%s.themis -o ./work/smoke/%s.json" % (name, name, name),
            "themis_run_exit": rc,
            "duration_s": duration,
            "timed_out": timed_out,
            "child_exit_code": child.get("exit_code"),
            "child_signal": child.get("signal"),
            "peak_rss_bytes": child.get("peak_rss_bytes"),
            "output_bytes": len(data),
            "output_sha256": hashlib.sha256(data).hexdigest(),
            "output_parsed": parsed,
            "expected_content": expect,
            "output_matches_expected": bool(good_data and content_ok),
            "stderr_tail": (stderr or "").strip()[-300:],
            "stdout_tail": (stdout or "").strip()[-300:],
            "host_before": before,
            "host_after": after,
            "ok": bool(rc == 0 and child.get("exit_code") == 0 and not timed_out
                       and good_data and content_ok),
        }
        cases.append(case)
        print("smoke %s: %s exit=%s child=%s out=%d B matches=%s rss=%s wall=%ss" % (
            name, "PASS" if case["ok"] else "FAIL", rc, child.get("exit_code"),
            len(data), case["output_matches_expected"], child.get("peak_rss_bytes"), duration))
    # CLI negatives: no args -> exit 1; missing input -> exit 1 and no output.
    negs = []
    for label, argv in (("no_args", []),
                        ("missing_input", ["compile", str(smoke_dir / "does-not-exist.themis"),
                                           "-o", str(smoke_dir / "missing.json")])):
        if label == "missing_input" and (smoke_dir / "missing.json").exists():
            (smoke_dir / "missing.json").unlink()
        before = s33.host_state()
        try:
            proc = subprocess.run([str(target)] + argv, cwd=str(smoke_dir), capture_output=True,
                                  text=True, timeout=60, env=env)
            rc, stdout, stderr = proc.returncode, proc.stdout, proc.stderr
        except subprocess.TimeoutExpired:
            rc, stdout, stderr = None, "", "timeout after 60s"
        after = s33.host_state()
        out_gone = not (smoke_dir / "missing.json").exists()
        negs.append({"name": label, "argv": argv, "exit_status": rc,
                     "stdout_tail": (stdout or "").strip()[-120:],
                     "stderr_tail": (stderr or "").strip()[-120:],
                     "output_absent": out_gone,
                     "host_before": before, "host_after": after,
                     "ok": bool(rc == 1 and out_gone)})
        print("smoke CLI %s: %s exit=%s" % (label, "PASS" if negs[-1]["ok"] else "FAIL", rc))
    res["cases"] = cases
    res["cli_negatives"] = negs
    res["ok"] = bool(all(c["ok"] for c in cases) and all(n["ok"] for n in negs))
    return res


def main() -> int:
    parser = argparse.ArgumentParser(description="Option A S36 guarded run: rich compiler compile, audit, smoke")
    parser.add_argument("--c0", help="Existing C0' executable (default: build with scripts/build_option_a_compiler.py)")
    parser.add_argument("--work-dir", default="/tmp/s36/guarded")
    parser.add_argument("--write-results", action="store_true")
    parser.add_argument("--results-file", default="OPTION-A-S36-GUARDED-RESULTS.json",
                        help="guarded results file under tests/selfcontained (also used by --verify-results)")
    parser.add_argument("--verify-results", action="store_true",
                        help="validate the recorded guarded results JSON against the baked pins; no compile")
    parser.add_argument("--fixture-manifest", default=FIXTURES)
    parser.add_argument("--free-min", type=float, default=s33.DEFAULT_FREE_MIN)
    parser.add_argument("--swap-max-mb", type=float, default=s33.DEFAULT_SWAP_MAX_MB)
    parser.add_argument("--load-max", type=float, default=s33.DEFAULT_LOAD_MAX)
    parser.add_argument("--preflight-only", action="store_true")
    args = parser.parse_args()
    if args.verify_results:
        path = HERE / args.results_file
        if not path.is_file():
            print("FAIL missing recorded results: %s" % path, file=sys.stderr)
            return 1
        rec = json.loads(path.read_text(encoding="utf-8"))
        pins = rec.get("pins", {})
        fp = rec.get("fixed_point", {})
        rich = rec.get("rich_compile", {}) or {}
        audit = rec.get("rich_audit", {}) or {}
        smoke = rec.get("smoke", {}) or {}
        assembly = rec.get("rich_assembly", {}) or {}
        checks = {
            "schema": rec.get("schema") == "themis.option_a_s36_guarded_results.v1",
            "source_pin": (rec.get("source", {}).get("sha256") == EXPECTED_SOURCE["sha256"]
                           and rec.get("source", {}).get("bytes") == EXPECTED_SOURCE["bytes"]
                           and rec.get("source", {}).get("functions") == EXPECTED_SOURCE["functions"]
                           and rec.get("source", {}).get("lines") == EXPECTED_SOURCE["lines"]),
            "rich_source_pin": (rec.get("rich_source", {}).get("sha256") == EXPECTED_RICH["sha256"]
                                and rec.get("rich_source", {}).get("bytes") == EXPECTED_RICH["bytes"]),
            "c0_pin": (pins.get("c0_prime", {}).get("sha256") == EXPECTED_C0_PRIME["sha256"]
                       and pins.get("c0_prime", {}).get("bytes") == EXPECTED_C0_PRIME["bytes"]),
            "c1_pin": (pins.get("c1", {}).get("sha256") == EXPECTED_C1["sha256"]
                       and pins.get("c1", {}).get("bytes") == EXPECTED_C1["bytes"]),
            "c1_c2_c3_fixed_point": bool(
                fp.get("ok") is True
                and fp.get("c1_sha256") == fp.get("c2_sha256") == fp.get("c3_sha256") == EXPECTED_C1["sha256"]),
            "rich_assembly": bool(
                assembly.get("ok") is True
                and assembly.get("assembled_sha256") == EXPECTED_ASSEMBLED["sha256"]
                and assembly.get("assembled_bytes") == EXPECTED_ASSEMBLED["bytes"]
                and assembly.get("assembled_function_declarations") == EXPECTED_ASSEMBLED["function_declarations"]),
            "rich_target": bool(
                rich.get("ok") is True
                and rich.get("output_sha256") == EXPECTED_RICH_TARGET["sha256"]
                and rich.get("output_bytes") == EXPECTED_RICH_TARGET["bytes"]),
            "rich_audit": bool(audit.get("ok") is True and audit.get("tier_a0_ok") is True
                               and audit.get("geometry_ok") is True),
            "smoke": bool(smoke.get("ok") is True),
            "real_chain": rec.get("real_chain", {}).get("ok") is True,
            "ok": rec.get("ok") is True,
        }
        print("verify %s: %s" % (path.name, "PASS" if all(checks.values()) else "FAIL"))
        for name, good in sorted(checks.items()):
            print("  %s %s" % ("PASS" if good else "FAIL", name))
        return 0 if all(checks.values()) else 1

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

    # 0. Source pins (static).
    src_text = SOURCE.read_text(encoding="utf-8")
    source_fns = len(re.findall(r"(?m)^  (?:export version 1 )?fn ", src_text))
    source_doc = {"path": SOURCE_REL, "bytes": SOURCE.stat().st_size,
                  "sha256": s33.sha256_file(SOURCE), "functions": source_fns,
                  "lines": src_text.count("\n")}
    if (source_doc["sha256"] != EXPECTED_SOURCE["sha256"]
            or source_doc["bytes"] != EXPECTED_SOURCE["bytes"]
            or source_fns != EXPECTED_SOURCE["functions"]
            or source_doc["lines"] != EXPECTED_SOURCE["lines"]):
        fail("S source pin mismatch: %r != expected %r" % (source_doc, EXPECTED_SOURCE))
    rich_text = RICH.read_text(encoding="utf-8")
    rich_fns = len(re.findall(r"(?m)^  (?:export version 1 )?fn ", rich_text))
    rich_decls = len(re.findall(r"(?m)^  (?:export version 1 )?fn ", rich_text))
    rich_exports = len(re.findall(r"(?m)^  export version 1 fn ", rich_text))
    rich_doc = {"path": RICH_REL, "bytes": RICH.stat().st_size, "sha256": s33.sha256_file(RICH),
                "lines": rich_text.count("\n"), "function_declarations": rich_fns,
                "plain_fn": rich_decls - rich_exports, "export_fn": rich_exports}
    if (rich_doc["sha256"] != EXPECTED_RICH["sha256"] or rich_doc["bytes"] != EXPECTED_RICH["bytes"]
            or rich_doc["lines"] != EXPECTED_RICH["lines"]
            or rich_doc["function_declarations"] != EXPECTED_RICH["function_declarations"]
            or rich_doc["export_fn"] != EXPECTED_RICH["export_fn"]):
        fail("rich source pin mismatch: %r" % rich_doc)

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
            print("option A S36 guarded: FAIL")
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
    rich_target = work / "rich-compiler.macho"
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

    # 2. C0' -> C1 (3072 MiB).
    r1 = do_step("c0_to_c1", c0, Path(SOURCE_REL), c1, C0_CAP_LABEL, C0_CAP_BYTES,
                 "c0-to-c1.resources.json")
    c1_ok = False
    if not r1.get("aborted") and not r1.get("stop_reasons"):
        c1_ok = bool(r1.get("exit_status") == 0 and r1["child"].get("exit_code") == 0 and c1.is_file())
        if not c1_ok:
            fail("C0' -> C1 failed: rc=%r child=%r artifact=%r stderr=%r" % (
                r1.get("exit_status"), r1["child"].get("exit_code"), c1.is_file(),
                (r1.get("stderr_tail") or "")[-300:]))
    if c1.is_file():
        c1.chmod(0o755)
        pins["c1"] = {"bytes": c1.stat().st_size, "sha256": s33.sha256_file(c1)}
        if pins["c1"]["sha256"] != EXPECTED_C1["sha256"] or pins["c1"]["bytes"] != EXPECTED_C1["bytes"]:
            fail("C1 pin mismatch: %r != expected %r" % (pins["c1"], EXPECTED_C1))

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
                "command": "python3 " + " ".join(str(c) for c in cmd[1:]),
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

    # 7. Assemble the rich source + generated wrapper.
    rich_assembly = {"ok": False}
    if not stop_reasons and not failures:
        asm_out = work / "rich-selfhost.themis"
        asm_report = work / "assembled.json"
        proc = subprocess.run([sys.executable, ASSEMBLE, "--out", str(asm_out),
                               "--report", str(asm_report)], cwd=str(ROOT),
                              capture_output=True, text=True, timeout=300)
        asm = json.loads(asm_report.read_text()) if asm_report.is_file() else {}
        rich_assembly = {
            "ran": True,
            "exit_status": proc.returncode,
            "report": asm,
            "assembled_path": "./work/rich-selfhost.themis",
            "assembled_bytes": asm.get("assembled_bytes"),
            "assembled_sha256": asm.get("assembled_sha256"),
            "assembled_lines": asm.get("assembled_lines"),
            "assembled_function_declarations": asm.get("assembled_function_declarations"),
            "wrapper_bytes": asm.get("wrapper_bytes"),
            "wrapper_functions": asm.get("wrapper_functions"),
            "rt_references": asm.get("rt_references"),
            "tier": asm.get("tier"),
            "ok": bool(proc.returncode == 0 and asm.get("ok") is True
                       and asm_out.is_file()
                       and asm_out.stat().st_size == EXPECTED_ASSEMBLED["bytes"]
                       and s33.sha256_file(asm_out) == EXPECTED_ASSEMBLED["sha256"]
                       and asm.get("assembled_lines") == EXPECTED_ASSEMBLED["lines"]
                       and asm.get("assembled_function_declarations") == EXPECTED_ASSEMBLED["function_declarations"]
                       and asm.get("wrapper_bytes") == EXPECTED_ASSEMBLED["wrapper_bytes"]
                       and asm.get("wrapper_functions") == EXPECTED_ASSEMBLED["wrapper_functions"]
                       and asm.get("rt_references") == EXPECTED_ASSEMBLED["rt_references"]
                       and asm.get("rich_source_unchanged") is True
                       and asm.get("ext_expected") is True
                       and asm.get("tier") == EXPECTED_ASSEMBLED["tier"]),
        }
        print("assembly: %s (%s B / %s fns sha %s; wrapper %s fns / %s B; rich_source_unchanged=%s)" % (
            "PASS" if rich_assembly["ok"] else "FAIL",
            asm.get("assembled_bytes"), asm.get("assembled_function_declarations"),
            (asm.get("assembled_sha256") or "")[:8], len(asm.get("wrapper_functions") or []),
            asm.get("wrapper_bytes"), asm.get("rich_source_unchanged")))
        if not rich_assembly["ok"]:
            fail("rich assembly failed: exit=%s stderr=%r report=%r" % (
                proc.returncode, (proc.stderr or "")[-300:], {k: asm.get(k) for k in (
                    "ok", "failures", "assembled_bytes", "assembled_sha256")}))
        if not asm_out.is_file():
            stop_reasons.append("rich assembly produced no file")

    # 8. First guarded compile of the assembled rich source with C1 (3072 MiB).
    rich_compile = {"ran": False, "ok": False}
    if not stop_reasons and not failures:
        src_rel = str((work / "rich-selfhost.themis").relative_to(ROOT)) if (work / "rich-selfhost.themis").resolve().is_relative_to(ROOT) else str(work / "rich-selfhost.themis")
        rich_rec = do_step("rich_compile", c1, Path(src_rel), rich_target,
                           C1_CAP_LABEL, C1_CAP_BYTES, "rich-compile.resources.json")
        run = next(r for r in guarded_runs if r["name"] == "rich_compile")
        rich_compile = dict(run)
        rich_compile["ran"] = True
        rich_compile["stderr_tail"] = (rich_rec.get("stderr_tail") or "")[-400:]
        rich_compile["ok"] = bool(
            run.get("exit_status") == 0
            and run.get("child", {}).get("exit_code") == 0
            and run.get("output_bytes") == EXPECTED_RICH_TARGET["bytes"]
            and run.get("output_sha256") == EXPECTED_RICH_TARGET["sha256"]
            and not run.get("stop_reasons"))
        print("rich compile: %s exit=%s bytes=%s sha=%s rss=%s wall=%ss free=%s->%s swap=%s->%sMB" % (
            "PASS" if rich_compile["ok"] else "FAIL", rich_compile.get("exit_status"),
            rich_compile.get("output_bytes"), (rich_compile.get("output_sha256") or "")[:8],
            rich_compile.get("peak_rss_bytes"), rich_compile.get("duration_s"),
            rich_compile.get("free_percent_before"), rich_compile.get("free_percent_after"),
            rich_compile.get("swap_used_mb_before"), rich_compile.get("swap_used_mb_after")))
        if not rich_compile["ok"]:
            fail("rich compile failed: exit=%r child=%r bytes=%r sha=%s stderr=%r" % (
                rich_compile.get("exit_status"), rich_compile.get("child", {}).get("exit_code"),
                rich_compile.get("output_bytes"), (rich_compile.get("output_sha256") or "")[:16],
                (rich_compile.get("stderr_tail") or "")[-200:]))

    # 9. Tier A0 audit of the rich target (900-tier geometry).
    rich_audit = {"ran": False, "ok": False}
    if rich_target.is_file() and not stop_reasons and rich_compile.get("ok"):
        rich_target.chmod(0o755)
        a = s33.audit_target(rich_target, expected=EXPECTED_900)
        a["label"] = "rich-compiler"
        a["expected_geometry"] = EXPECTED_900
        a["ok"] = bool(a.get("tier_a0_ok"))
        rich_audit = a
        rich_audit["ran"] = True
        print("rich audit: %s codesign=%s tamper=%s tamper_rc=%s geom_ok=%s dylibs=%r undefined=%r strings=%r source_findings=%s" % (
            "PASS" if rich_audit["ok"] else "FAIL", a.get("codesign_status"),
            a.get("tamper_status"), a.get("tamper_exec_returncode"), a.get("geometry_ok"),
            a.get("dylibs"), a.get("undefined_symbols"), a.get("artifact_string_findings"),
            a.get("source_scan_findings")))
        if not rich_audit["ok"]:
            fail("rich target Tier A0 audit failed: %r" % {k: a.get(k) for k in (
                "audit_overall_ok", "codesign_status", "tamper_status", "tamper_exec_returncode",
                "dylibs", "undefined_symbols", "artifact_string_findings", "geometry", "errors")})
    elif rich_target.is_file():
        rich_audit = {"ran": False, "ok": False, "skipped": "rich compile failed or stopped"}

    # 10. Smoke: standalone clean-env check_program invocation + CLI negatives.
    smoke = {"ran": False, "ok": False}
    if rich_target.is_file() and not stop_reasons and rich_compile.get("ok"):
        pre = s33.preflight_failures(s33.host_state(), args.free_min, args.swap_max_mb,
                                     args.load_max, s33.required_available_bytes(2147483648))
        if pre:
            stop_reasons.extend(["smoke preflight refused: %s" % "; ".join(pre)])
        else:
            smoke = run_smoke(rich_target, work, thresholds)
            smoke["ran"] = True
            if not smoke["ok"]:
                fail("smoke failed: %r" % [(c["name"], c["ok"]) for c in smoke["cases"]]
                     + [("cli:" + n["name"], n["ok"]) for n in smoke["cli_negatives"]])
    elif rich_target.is_file():
        smoke = {"ran": False, "ok": False, "skipped": "rich compile failed or stopped"}

    host_end = s33.host_state()
    tier_a0_ok = bool(audits) and all(a.get("ok") for a in audits) and len(audits) == 3
    ok = bool(not failures and not stop_reasons and tier_a0_ok and fixed_ok
              and rich_assembly.get("ok") and rich_compile.get("ok")
              and rich_audit.get("ok") and smoke.get("ok") and chain_rec.get("ok"))
    c0_peak = next((r["child"].get("peak_rss_bytes") for r in guarded_runs if r["name"] == "c0_to_c1"), None)
    rich_peak = rich_compile.get("peak_rss_bytes")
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
        "schema": "themis.option_a_s36_guarded_results.v1",
        "ok": ok,
        "slice": "S36 first guarded compile of the rich selfhost/compiler.themis by Option A C1 (assembled with a generated themis_main wrapper; 864 functions, 641..900 tier, 15,007,744 B), Tier A0 audits, option-a candidate chain, check_program smoke; candidate/experimental subset only",
        "plan": "selfhost/selfcontained/OPTION-A.md",
        "source": source_doc,
        "rich_source": rich_doc,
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
                     "c2_to_c3": C1_CAP_LABEL, "rich_compile": C1_CAP_LABEL,
                     "smoke": "2048MiB"},
            "note": "Host state (memory_pressure free%, sysctl vm.swapusage, os.getloadavg, vm_stat available bytes) is recorded before/after every heavy run. The option-a chain runs its own C0'->C1/C1->C2/C2->C3 internally without per-compile caps; it is preflighted before the run and measured around the whole run.",
        },
        "geometry": {
            "tier_280": EXPECTED_280,
            "tier_900": EXPECTED_900,
            "rich_target_tier": "641..900 wide tier (maxf 900, hbase 14,745,616, stride 16,384, code_size 14,747,664); assembled rich source has 864 function declarations (858 rich fn + 2 rich exports + 4 wrapper functions), ext=true via the wrapper's rt_* calls",
            "note": "The rich target bytes are 15,007,744 (__TEXT 14,876,672, 3,632 pages, CD 116,323, SB 116,343, sig 131,072, __LINKEDIT vmaddr 4,309,843,968 / fileoff 14,876,672, __text 14,747,664); the 900-tier geometry was derived by S35 and rechecked by the rich audit.",
        },
        "pins": {"c0_prime": {"bytes": c0_bytes, "sha256": c0_sha, "gating": False, "stage0_built": True},
                 "source": {"bytes": source_doc["bytes"], "sha256": source_doc["sha256"],
                            "functions": source_doc["functions"], "lines": source_doc["lines"]},
                 "rich_source": {"bytes": rich_doc["bytes"], "sha256": rich_doc["sha256"],
                                 "lines": rich_doc["lines"],
                                 "function_declarations": rich_doc["function_declarations"]},
                 "assembled": {"bytes": EXPECTED_ASSEMBLED["bytes"], "sha256": EXPECTED_ASSEMBLED["sha256"],
                               "lines": EXPECTED_ASSEMBLED["lines"],
                               "function_declarations": EXPECTED_ASSEMBLED["function_declarations"],
                               "wrapper_bytes": EXPECTED_ASSEMBLED["wrapper_bytes"],
                               "wrapper_functions": EXPECTED_ASSEMBLED["wrapper_functions"]},
                 "c1": pins.get("c1"), "c2": pins.get("c2"), "c3": pins.get("c3"),
                 "expected_c1": EXPECTED_C1,
                 "c1_pin_gating": True,
                 "fixed_point": fixed_ok,
                 "rich_target": EXPECTED_RICH_TARGET},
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
        "real_chain": chain_rec,
        "rich_assembly": rich_assembly,
        "rich_compile": rich_compile,
        "rich_audit": rich_audit,
        "smoke": smoke,
        "s36_change": {
            "change": "selfhost/selfcontained/option_a/compiler.themis (S stays at 280 functions; existing bodies only): g_compile_source's whole-source hasrt/hasrec/ext flags use the new line-based g_find_line (replaces dead sha_next_w); g_emit_chunk uses the new small-frame g_emit_next_hdr (replaces dead g_emit_fn_at) so it recurses per header instead of per skipped body line; dead g_emit_functions/g_emit_fn_line reduced to stubs. g_find_text itself (8-position batch), geometry tiers, g_fn_finish reserve, ABI and g_decode are untouched.",
            "first_guarded_attempt": {
                "what": "S35 C1 (9986f240...) compiling the assembled rich source with the wrapper before the final module end",
                "exit_status": 139, "child_signal": 11, "duration_s": 1.092,
                "peak_rss_bytes": 67764224, "artifact": "none",
                "isolated_by": "two 400,836 B probes identical except for rt_* at top vs end: top compiled (1,064,960 B, 0.252 s, 40,796,160 B RSS), end SIGSEGV (0.074 s, 4,587,520 B RSS); then an instrumented diagnostic compiler localized the second failure: with rt_* at the top the crash moved to g_emit_chunk's skip walk while leaf [0,13) was skipping the remainder of the 6,277-line source (last header marker ck_atom_callword, rich line 4,609; done_fn c3).",
            },
            "rich_functions_over_16k_slots": "none observed: all 864 functions compiled within the 16,384 B stride (a g_fn_finish overflow would have failed the compile; none occurred)",
            "remaining_blockers": [
                "real output sink syscalls: the rich rt_output_open_path_raw/rt_output_append_raw/rt_output_close_raw are local ret 0 stubs under Option A, so compile_program TIR production is not claimed; the smoke exercises check_program only",
                "four-stream output contract/CLI (rel/decl/func/checks/span concatenation, open/close, rename) and a real rich compiler CLI",
                "entry/export ABI: themis_main is a generated wrapper; rich exports check_program/compile_program are ordinary internal functions, no export table/dispatch",
                "rich source wrapper is generated (rich source unmodified); a real entry would live in the rich source",
                "Option A still compiles only the A-0 source subset (non-rich V1 sources with statement if/loops/enums/traits/imports/stdlib remain unsupported); full V1 front end/checker/imports/stdlib remain open",
                "no self-contained TIR-to-native backend: the rich compiler emits canonical TIR only, and stage0/LLVM build that TIR; R9 TIR-mode backend is a limited prototype",
                "R7 external/third-party sign-off and R8 clean-VM/hidden-dependency closure remain pending",
            ],
        },
        "qualification": "Candidate/experimental slice only: release_evidence=false; C1 is an A-0-subset compiler; the rich target is compiled by the S36 C1 and audited Tier A0, and its check_program entry returns real JSON for tiny modules, but TIR production via compile_program is NOT claimed because the rich rt_output_* sinks are still stubs. R7/R8 remain pending.",
    }
    record = sanitize_paths(record, [
        (str(work), "./work"), (str(c0), "./work/c0-build/option-a-compiler"),
        (str(c1), "./work/C1.macho"), (str(c2), "./work/C2.macho"), (str(c3), "./work/C3.macho"),
        (str(rich_target), "./work/rich-compiler.macho"), (str(ROOT), "."),
    ])
    if args.write_results:
        path = HERE / args.results_file
        path.write_text(json.dumps(record, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        print("wrote %s" % path.relative_to(ROOT))
    print("option A S36 guarded: %s (failures=%d stop_reasons=%d fixed_point=%s rich_compile=%s rich_audit=%s smoke=%s chain=%s)" % (
        "PASS" if ok else "FAIL", len(failures), len(stop_reasons), fixed_ok,
        rich_compile.get("ok"), rich_audit.get("ok"), smoke.get("ok"), chain_rec.get("ok")))
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
