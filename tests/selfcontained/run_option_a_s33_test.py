#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Option A S35 revalidation of the S33a probes (300..512) and boundary.

S33a introduced the derived wide-image geometry and the 280/512 function tiers.
S33b keeps the 300..512 probe pins byte-identical and adds the 513..640 tier
(run_option_a_s33b_test.py). S35 keeps the 300..512 probe pins byte-identical
again and adds the 641..900 tier (run_option_a_s35_test.py), so the fail-closed
boundary moves from >640 to >900 and is checked here with a 901-function source
(exit 1, no artifact). This runner revalidates the S33a positive probes
300/400/450/500/512 against their recorded pins, walks the same
geometry/audit/run checks, and checks the moved fail-closed boundary. The
513..640 probes are tested by run_option_a_s33b_test.py and the 641..900 tier
by run_option_a_s35_test.py; this runner does not compile any positive target
with more than 512 functions.

S33b protocol: --compiler <C1> is the S33b candidate C1 (compiled from the
S33b source); heavy compiles run serially through
themis-run --memory-preflight refuse --memory-metric rss --memory-limit
3072MiB --resource-report, after a host preflight of memory_pressure free%
>= 55, swap used <= 2000 MB, load average (1 min) <= 4 and available memory
>= limit + max(512 MiB, limit/4). Stop immediately (exit 2, no retry) on a
child signal, a watchdog trigger, wrapper host-memory refusal, free% < 35, or
swap used > 2400 MB.

The S33a compiler changes (history; still the same functions, now 280):
- emit_image_wide derives one geometry from code_size:
- emit_image_wide derives one geometry from code_size:
    text_size = round_up_64KiB(1024 + code_size + 65536)
    pages     = text_size / 4096
    cdlen     = 99 + pages*32
    sblen     = 20 + cdlen
    sig_size  = round_up_16KiB(sblen)
  and uses these for __TEXT, __LINKEDIT, LC_CODE_SIGNATURE, head size, page
  hashes, CodeDirectory, SuperBlob, signature, and the image-size asserts.
  For the 280-function tier (code_size = 4,587,536 + 2048 = 4,589,584) this
  reproduces __TEXT 4,718,592, pages 1,152, CD 36,963, SB 36,983, sig 49,152
  and target 4,767,744. For the 281-512 tier (code_size = 8,388,624 + 2048 =
  8,390,672) it gives __TEXT 8,519,680, pages 2,080, CD 66,659, SB 66,679,
  sig 81,920 and target 8,601,600.
- g_compile_source keeps narrow and big mode unchanged and keeps
  widestride = ext and ft.count > 250. On the wide path: <=280 functions keep
  maxf 280 / hbase 4,587,536; 281..512 functions use maxf 512 / hbase
  8,388,624 (16 + 512*16384) / stride 16 KiB; S33b adds 513..640 functions
  with maxf 640 / hbase 10,485,776 (16 + 640*16384) / stride 16 KiB (target
  10,715,136 B, geometry checked in run_option_a_s33b_test.py); S35 adds
  641..900 functions with maxf 900 / hbase 14,745,616 (16 + 900*16384) /
  stride 16 KiB (target 15,007,744 B, geometry checked in
  run_option_a_s35_test.py); more than 900 functions fail the ft.count le
  maxf check, so the compiler exits 1 and writes no artifact. Non-ext sources
  stay in big mode (maxf 478); sources above 900 functions fail closed in
  every mode. The 280-tier wide target (C1/C2/C3) maps a 4 GiB bump reserve;
  512/640/900-tier targets keep 2 GiB.

This runner compiles synthetic probes with 300, 400, 450, 500 and 512 total
functions (four rt_* ext stubs + dummy functions + a themis_main that calls
the two highest-numbered dummy functions, calls rt_argc, writes "s33" through
rt_write and returns 42 on success). Each probe must:
- compile twice, byte-deterministically, to exactly 8,601,600 B;
- pass Tier A0 audit: codesign strict, tampered target killed by the kernel
  (execution return code -9), no dylibs, no undefined symbols, no artifact
  string findings, expected __TEXT/__LINKEDIT/CD/SB geometry;
- run standalone from a clean environment with exit 42 and stdout "s33".
The synthetic negative is now 901 functions (one above the moved 900
boundary; S35 moved it from 641 after implementing the 641..900 tier): it must
fail closed with compiler exit 1 and no artifact. It fails at the
function-count check before codegen (about 32 KB RSS); this runner does not
compile any positive target with more than 512 functions.

Memory protocol (owner-directed; the host previously ran out of application
memory during S33; S33b tightens the thresholds):
- heavy compiles run strictly serially, one process at a time, no background
  jobs;
- before EVERY heavy compile the host preflight must pass: memory_pressure
  free >= 55%, swap used <= 2000 MB, load average (1 min) <= 4.0, and
  available memory >= limit + max(512 MiB, limit/4); otherwise the runner
  refuses to run and exits 2 without invoking the compiler;
- every probe compile goes through themis-run --memory-preflight refuse
  --memory-metric rss with a 3072 MiB cap (--memory-limit) and a
  --resource-report; free%, swap and load are recorded before and after each
  heavy compile;
- the runner stops immediately (exit 2, no retry) on a child signal, a
  watchdog trigger, a wrapper host-memory refusal, free% < 35, or swap used
  > 2400 MB.

Pass --compiler <C1> with the S33b candidate C1 (the guarded C1 from
run_option_a_s33b_guarded.py) so probes are compiled by C1 under the 3072 MiB
cap. When run without --compiler/--c0 the runner builds C0' (light) and uses
it as the probe compiler; C0' (stage0-built) is not used for the heavy
memory-sensitive 513..640 evidence run. This runner revalidates the S33a
300..512 pins; run_option_a_s33b_test.py covers the 513..640 probes.
Candidate/experimental subset only; release_evidence remains false; R7/R8
remain pending.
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
HERE = Path(__file__).resolve().parent
BUILD = "scripts/build_option_a_compiler.py"
AUDIT = "scripts/audit-selfcontained.py"
THEMIS_RUN = "compiler/target/release/themis-run"
SOURCE = ROOT / "selfhost" / "selfcontained" / "option_a" / "compiler.themis"

PROBES = [300, 400, 450, 500, 512]
NEGATIVES = [901]

EXPECTED_TARGET_BYTES = 8601600
EXPECTED_512 = {
    "text_size": 8519680,
    "pages": 2080,
    "cdlen": 66659,
    "sblen": 66679,
    "sig_size": 81920,
    "target_bytes": 8601600,
    "linkedit_vmaddr": 4294967296 + 8519680,
    "linkedit_fileoff": 8519680,
    "text_section_size": 8390672,
}
EXPECTED_640 = {
    "text_size": 10616832,
    "pages": 2592,
    "cdlen": 83043,
    "sblen": 83063,
    "sig_size": 98304,
    "target_bytes": 10715136,
    "linkedit_vmaddr": 4294967296 + 10616832,
    "linkedit_fileoff": 10616832,
    "text_section_size": 10487824,
}
EXPECTED_280 = {
    "text_size": 4718592,
    "pages": 1152,
    "cdlen": 36963,
    "sblen": 36983,
    "sig_size": 49152,
    "target_bytes": 4767744,
    "linkedit_vmaddr": 4294967296 + 4718592,
    "linkedit_fileoff": 4718592,
}
# Recorded S33a probe pins (S33a OPTION-A-S33-RESULTS.json); S33b keeps the
# <=512 tiers byte-identical, so the 300..512 targets must keep these hashes.
EXPECTED_PROBE_PINS = {
    300: "21180891c308aa26dac2de2a7a3651e975d46aefd3760df2d1f5986e4f408939",
    400: "60cfdf380636193e4b86733d28749377b18d992ba6c7f91dc1ec4232efbd5c3e",
    450: "ea37467f542ac9c2a5cd5483b06037385b4a5629c469a96fbd69a9d823301cbf",
    500: "452a36b2e089bc044352cadcfca8a7f66f01e97ce276ba6f350d0f6d30fa76eb",
    512: "4822610baa36f6b956323c21792f0007a6922dbc84dc0a950cc912bea951a3f7",
}

# Host preflight thresholds (refuse to start a heavy compile below them).
# S33b tightened these from S33a's 50% / 2200 MB / 6.0.
DEFAULT_FREE_MIN = 55
DEFAULT_SWAP_MAX_MB = 2000.0
DEFAULT_LOAD_MAX = 4.0
# Stop conditions after a heavy compile (abort, do not retry).
STOP_FREE_MIN = 35
STOP_SWAP_MAX_MB = 2400.0


def required_available_bytes(cap_bytes: int) -> int:
    """Mirror themis-run --memory-preflight refuse headroom for an explicit cap."""
    return cap_bytes + max(512 * 1024 * 1024, cap_bytes // 4)

EXPECTED_LOAD_COMMANDS = [
    "LC_SEGMENT_64", "LC_SEGMENT_64", "LC_BUILD_VERSION", "LC_LOAD_DYLINKER",
    "LC_MAIN", "LC_SEGMENT_64", "LC_CODE_SIGNATURE",
]


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def host_state() -> dict:
    """Measure host free%, swap usage (MB), load averages and available bytes."""
    state = {"free_percent": None, "swap_used_mb": None, "swap": "",
             "load1": None, "load5": None, "load15": None,
             "available_bytes": None, "total_bytes": None}
    try:
        mp = subprocess.run(["memory_pressure"], capture_output=True, text=True, timeout=30)
        m = re.search(r"System-wide memory free percentage:\s*(\d+)%", mp.stdout)
        if m:
            state["free_percent"] = int(m.group(1))
    except Exception:  # noqa: BLE001
        pass
    # Mirror the wrapper's macOS available definition: (free + inactive +
    # purgeable) * page_size, clamped to total; used to pre-check the wrapper
    # explicit-limit headroom (limit + max(512 MiB, limit/4)) before spawning.
    try:
        vs = subprocess.run(["vm_stat"], capture_output=True, text=True, timeout=30).stdout
        ps = subprocess.run(["sysctl", "-n", "hw.pagesize"], capture_output=True, text=True, timeout=30)
        mem = subprocess.run(["sysctl", "-n", "hw.memsize"], capture_output=True, text=True, timeout=30)
        page = int(ps.stdout.strip())
        total = int(mem.stdout.strip())

        def pages(name: str) -> int:
            mm = re.search(name + r":\s+(\d+)\.", vs)
            return int(mm.group(1)) if mm else 0

        avail = (pages("Pages free") + pages("Pages inactive") + pages("Pages purgeable")) * page
        state["total_bytes"] = total
        state["available_bytes"] = min(avail, total)
    except Exception:  # noqa: BLE001
        pass
    try:
        sw = subprocess.run(["sysctl", "vm.swapusage"], capture_output=True, text=True, timeout=30)
        state["swap"] = sw.stdout.strip()
        m = re.search(r"used\s*=\s*([\d.]+)M", sw.stdout)
        if m:
            state["swap_used_mb"] = round(float(m.group(1)), 2)
    except Exception:  # noqa: BLE001
        pass
    try:
        l1, l5, l15 = os.getloadavg()
        state["load1"] = round(l1, 2)
        state["load5"] = round(l5, 2)
        state["load15"] = round(l15, 2)
    except Exception:  # noqa: BLE001
        pass
    return state


def preflight_failures(state: dict, free_min: float, swap_max_mb: float, load_max: float,
                       available_min: int | None = None) -> list:
    """Return the list of failed host-preflight criteria (empty = pass)."""
    reasons = []
    fp = state.get("free_percent")
    if fp is None:
        reasons.append("free% unavailable (memory_pressure failed)")
    elif fp < free_min:
        reasons.append("free%% %s < %s" % (fp, free_min))
    sw = state.get("swap_used_mb")
    if sw is None:
        reasons.append("swap usage unavailable (sysctl vm.swapusage failed)")
    elif sw > swap_max_mb:
        reasons.append("swap used %s MB > %s MB" % (sw, swap_max_mb))
    l1 = state.get("load1")
    if l1 is None:
        reasons.append("load average unavailable")
    elif l1 > load_max:
        reasons.append("load1 %s > %s" % (l1, load_max))
    av = state.get("available_bytes")
    if available_min is not None and av is not None and av < available_min:
        reasons.append("available %s B < wrapper required %s B" % (av, available_min))
    return reasons


def host_line(state: dict) -> str:
    avail = state.get("available_bytes")
    av = (" avail=%.2fGB" % (avail / (1 << 30))) if avail is not None else ""
    return "free=%s%% swap_used=%sMB load=%s/%s/%s%s" % (
        state.get("free_percent"), state.get("swap_used_mb"),
        state.get("load1"), state.get("load5"), state.get("load15"), av)


def source_shape() -> dict:
    """Static read-only shape check of the S33b compiler source."""
    src = SOURCE.read_text(encoding="utf-8")
    fn_count = len(re.findall(r"(?m)^  (?:export version 1 )?fn ", src))
    lines = src.count("\n") + (0 if src.endswith("\n") else 1)
    old_constants = ["4718592", "36963", "36983", "49152", "4589584", "4299685888"]
    leftover = {tok: src.count(tok) for tok in old_constants if tok in src}
    markers = {tok: (tok in src) for tok in (
        "tier512", "tier640", "text_size", "cdlen", "sblen", "sig_size", "8388624",
        "10485776", "4587536", "65536", "16384", "3535798305")}
    return {
        "source": "selfhost/selfcontained/option_a/compiler.themis",
        "source_sha256": sha256_file(SOURCE),
        "source_bytes": SOURCE.stat().st_size,
        "lines": lines,
        "functions": fn_count,
        "functions_le_280": fn_count <= 280,
        "old_wide_constants_left": leftover,
        "derived_geometry_markers": markers,
        "note": "S stays at 280 functions: only locals/expressions in existing functions were changed (S33b 640 tier in g_compile_source; 4 GiB wide bump reserve for the 280-tier target in g_fn_finish).",
    }


def geometry_formulas() -> dict:
    """Check the derived wide geometry reproduces the 280/512/640 tier constants."""
    def round_up(n: int, m: int) -> int:
        return ((n + m - 1) // m) * m

    def geom(hbase: int) -> dict:
        code_size = hbase + 2048  # hbase raw helper base + 1024 first block + 1024 ext block
        text_size = round_up(1024 + code_size + 65536, 65536)
        pages = text_size // 4096
        cdlen = 99 + pages * 32
        sblen = 20 + cdlen
        sig_size = round_up(sblen, 16384)
        return {
            "code_size": code_size, "text_size": text_size, "pages": pages,
            "cdlen": cdlen, "sblen": sblen, "sig_size": sig_size,
            "target_bytes": text_size + sig_size,
            "linkedit_vmaddr": 4294967296 + text_size,
            "linkedit_fileoff": text_size,
            "text_section_size": code_size,
        }

    t280 = geom(4587536)
    t512 = geom(8388624)
    t640 = geom(10485776)
    t280_ok = all(t280[k] == EXPECTED_280[k] for k in EXPECTED_280)
    t512_ok = all(t512[k] == EXPECTED_512[k] for k in EXPECTED_512)
    t640_ok = all(t640[k] == EXPECTED_640[k] for k in EXPECTED_640)
    return {
        "formula": "text_size=round_up_64KiB(1024+code_size+65536); pages=text_size/4096; cdlen=99+pages*32; sblen=20+cdlen; sig_size=round_up_16KiB(sblen); target=text_size+sig_size",
        "tier_280": t280, "expected_280": EXPECTED_280, "tier_280_ok": t280_ok,
        "tier_512": t512, "expected_512": EXPECTED_512, "tier_512_ok": t512_ok,
        "tier_640": t640, "expected_640": EXPECTED_640, "tier_640_ok": t640_ok,
        "ok": bool(t280_ok and t512_ok and t640_ok),
    }


def probe_source(n: int) -> str:
    """Deterministic synthetic probe with exactly n function declarations."""
    k = n - 5  # four rt_* ext stubs + themis_main + k dummy functions
    lines = ['module option_a.s33_probe_%d id "option_a.s33_probe_%d" generation 1 aliasing tree_borrows do' % (n, n)]
    lines += [
        "  fn rt_argc (x: Int) -> Int effects none do", "    ret 0", "  end",
        "  fn rt_argv_into (i: Int, buf: Text) -> Int effects memory_mutate do", "    ret 0", "  end",
        "  fn rt_read_file (path: Text, buf: Text) -> Int effects memory_mutate do", "    ret 0", "  end",
        "  fn rt_write_file (path: Text, data: Text) -> Int effects memory_mutate do", "    ret 0", "  end",
    ]
    for i in range(1, k + 1):
        lines += ["  fn f%d () -> Int effects none do" % i, "    ret %d" % ((i % 200) + 1), "  end"]
    a = (k % 200) + 1
    b = ((k - 1) % 200) + 1
    lines += [
        "  export version 1 fn themis_main () -> Int effects memory_mutate do",
        "    let ac: Int = rt_argc(0)",
        "    let a: Int = f%d()" % k,
        "    let b: Int = f%d()" % (k - 1),
        '    let w: Int = rt_write(1, "s33")',
        "    ret if (ac eq 1) and (a eq %d) and (b eq %d) and (w eq 3) then 42 else 0" % (a, b),
        "  end",
        "end",
    ]
    return "\n".join(lines) + "\n"


def clean_env(root: Path):
    empty_bin = root / "empty-bin"
    home = root / "home"
    tmp = root / "tmp"
    for d in (empty_bin, home, tmp):
        d.mkdir(parents=True, exist_ok=True)
    env = {"PATH": str(empty_bin), "HOME": str(home), "TMPDIR": str(tmp),
           "LANG": "C", "LC_ALL": "C", "TZ": "UTC"}
    return env


def run_guarded_compile(compiler: Path, source: Path, out: Path, *,
                        cap_label: str, cap_bytes: int, report_path: Path,
                        thresholds: dict, timeout: int = 600) -> dict:
    """Run one heavy compile under a themis-run RSS cap after host preflight.

    Returns a record with host_before/host_after, child RSS/time, exit status,
    and `stop_reasons` (non-empty means abort immediately, do not retry).
    """
    before = host_state()
    pre = preflight_failures(before, thresholds["free_min"], thresholds["swap_max_mb"],
                             thresholds["load_max"], thresholds.get("available_min"))
    rec = {
        "compiler": str(compiler), "source": str(source), "output": str(out),
        "cap_label": cap_label, "cap_bytes": cap_bytes,
        "host_before": before, "preflight_ok": not pre,
        "preflight_failures": pre, "stop_reasons": [],
    }
    if pre:
        rec["aborted"] = True
        rec["command"] = None
        return rec
    if out.exists():
        out.unlink()
    if report_path.exists():
        report_path.unlink()
    cmd = [str(THEMIS_RUN), "--memory-preflight", "refuse", "--memory-metric", "rss",
           "--memory-limit", cap_label, "--resource-report", str(report_path),
           str(compiler), "compile", str(source), "-o", str(out)]
    t0 = time.monotonic()
    timed_out = False
    try:
        proc = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True, timeout=timeout)
        rc = proc.returncode
        stderr_tail = (proc.stderr or "").strip()[-400:]
        stdout_tail = (proc.stdout or "").strip()[-400:]
    except subprocess.TimeoutExpired:
        timed_out = True
        rc = None
        stderr_tail = "timeout after %ss" % timeout
        stdout_tail = ""
    duration = round(time.monotonic() - t0, 3)
    after = host_state()
    report = {}
    if report_path.is_file():
        try:
            report = json.loads(report_path.read_text(encoding="utf-8"))
        except Exception as exc:  # noqa: BLE001
            report = {"parse_error": str(exc)}
    child = report.get("child", {}) if isinstance(report, dict) else {}
    child = child or {}
    watchdog = report.get("watchdog", {}) if isinstance(report, dict) else {}
    watchdog = watchdog or {}
    stops = []
    if rc == 73:
        stops.append("wrapper host-memory preflight refused (RES-E-HOST-MEMORY exit 73)")
    if timed_out:
        stops.append("compile timeout after %ss" % timeout)
    if rc is not None and rc < 0:
        stops.append("themis-run terminated by signal %s" % rc)
    if child.get("signal") is not None:
        stops.append("child signal %s" % child.get("signal"))
    if watchdog.get("triggered"):
        stops.append("watchdog triggered (%s)" % watchdog.get("kind"))
    fp_after = after.get("free_percent")
    if fp_after is not None and fp_after < STOP_FREE_MIN:
        stops.append("free%% after %s < %s" % (fp_after, STOP_FREE_MIN))
    sw_after = after.get("swap_used_mb")
    if sw_after is not None and sw_after > STOP_SWAP_MAX_MB:
        stops.append("swap used after %s MB > %s MB" % (sw_after, STOP_SWAP_MAX_MB))
    requested = report.get("requested", {}) if isinstance(report, dict) else {}
    rec.update({
        "command": " ".join(str(c) for c in cmd),
        "wrapper_host_memory_preflight": (requested or {}).get("host_memory_preflight"),
        "exit_status": rc,
        "stderr_tail": stderr_tail,
        "stdout_tail": stdout_tail,
        "duration_s": duration,
        "host_after": after,
        "artifact_exists": out.is_file(),
        "artifact_bytes": out.stat().st_size if out.is_file() else None,
        "artifact_sha256": sha256_file(out) if out.is_file() else None,
        "child": {
            "exit_code": child.get("exit_code"),
            "signal": child.get("signal"),
            "peak_rss_bytes": child.get("peak_rss_bytes"),
            "resident_bytes": child.get("resident_bytes"),
            "footprint_bytes": child.get("footprint_bytes"),
            "cpu_us": child.get("cpu_us"),
            "wall_us": child.get("wall_us"),
        },
        "watchdog": {
            "triggered": bool(watchdog.get("triggered")),
            "kind": watchdog.get("kind"),
            "observed_bytes": watchdog.get("observed_bytes"),
        },
        "stop_reasons": stops,
    })
    return rec


def audit_target(artifact: Path, timeout: int = 300, expected: dict | None = None) -> dict:
    """Tier A0 audit: codesign strict, tamper-exec (-9), no dylibs/undefined/tool strings.

    `expected` selects the tier geometry (default: 512 tier, target 8,601,600 B).
    """
    exp = EXPECTED_512 if expected is None else expected
    proc = subprocess.run(
        [sys.executable, str(AUDIT), "audit", "--tamper-exec", "--scan-source",
         "selfhost/selfcontained/option_a", "--json", "--artifact", str(artifact)],
        cwd=str(ROOT), capture_output=True, text=True, timeout=timeout)
    rec = {"audit_command": "python3 scripts/audit-selfcontained.py audit --tamper-exec --scan-source selfhost/selfcontained/option_a --json --artifact %s" % artifact,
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
        geom["text_vmsize"] == exp["text_size"]
        and geom["text_filesize"] == exp["text_size"]
        and geom["text_section_size"] == exp["text_section_size"]
        and geom["linkedit_vmaddr"] == exp["linkedit_vmaddr"]
        and geom["linkedit_vmsize"] == exp["sig_size"]
        and geom["linkedit_filesize"] == exp["sig_size"]
        and geom["linkedit_fileoff"] == exp["linkedit_fileoff"]
        and geom["n_code_slots"] == exp["pages"]
        and geom["code_limit"] == exp["text_size"]
        and geom["dataoff"] == exp["text_size"]
        and geom["datasize"] == exp["sig_size"]
        and geom["own_hashes_valid"] is True
    )
    rec["tier_a0_ok"] = bool(
        rec["audit_exit"] == 0 and rec["audit_overall_ok"] and rec["source_scan_ok"]
        and rec["source_scan_findings"] == 0 and rec["artifact_ok"]
        and rec["codesign_status"] == "pass" and rec["tamper_status"] == "pass"
        and rec["tamper_exec_returncode"] == -9
        and rec["dylibs"] == [] and rec["undefined_symbols"] == []
        and rec["artifact_string_findings"] == [] and rec["errors"] == []
        and rec["load_commands"] == EXPECTED_LOAD_COMMANDS and geom_ok)
    rec["geometry_ok"] = geom_ok
    rec["ok"] = rec["tier_a0_ok"]
    return rec


def _sanitize_paths(value, replacements):
    """Rewrite absolute work/compiler paths in the recorded result to ./ relative paths."""
    if isinstance(value, str):
        for old, new in replacements:
            if old and not old.endswith("/") and value == old:
                value = new
            elif old:
                value = value.replace(old, new)
        return value
    if isinstance(value, list):
        return [_sanitize_paths(v, replacements) for v in value]
    if isinstance(value, dict):
        return {k: _sanitize_paths(v, replacements) for k, v in value.items()}
    return value


def main() -> int:
    parser = argparse.ArgumentParser(description="Option A S35 revalidation of S33a 300..512 probes and >900 fail-closed boundary")
    parser.add_argument("--work-dir")
    parser.add_argument("--keep-work", action="store_true")
    parser.add_argument("--write-results", action="store_true")
    parser.add_argument("--results-file", default="OPTION-A-S33-RESULTS.json",
                        help="results file under tests/selfcontained when --write-results is given")
    parser.add_argument("--compiler", help="Compiler binary used for probes (validated evidence uses C1)")
    parser.add_argument("--c0", help="Use an existing C0' binary instead of rebuilding (also compiler when --compiler is absent)")
    parser.add_argument("--memory-limit", default="3072MiB",
                        help="themis-run RSS cap for probe compiles (default 3072MiB)")
    parser.add_argument("--memory-limit-bytes", type=int, default=3221225472)
    parser.add_argument("--free-min", type=float, default=DEFAULT_FREE_MIN)
    parser.add_argument("--swap-max-mb", type=float, default=DEFAULT_SWAP_MAX_MB)
    parser.add_argument("--load-max", type=float, default=DEFAULT_LOAD_MAX)
    parser.add_argument("--preflight-only", action="store_true",
                        help="Check and print host preflight, then exit (0 pass, 2 refuse); no compile")
    args = parser.parse_args()
    thresholds = {"free_min": args.free_min, "swap_max_mb": args.swap_max_mb,
                  "load_max": args.load_max,
                  "available_min": required_available_bytes(args.memory_limit_bytes)}

    host0 = host_state()
    pre0 = preflight_failures(host0, args.free_min, args.swap_max_mb, args.load_max,
                              thresholds["available_min"])
    print("HOST PREFLIGHT: %s" % host_line(host0))
    if pre0:
        print("HOST PREFLIGHT: REFUSE (%s)" % "; ".join(pre0), file=sys.stderr)
        if args.preflight_only:
            return 2
        if args.write_results:
            # Do not overwrite a completed evidence record with a blocked run;
            # record the refusal next to the work dir only.
            pass
        return 2
    if args.preflight_only:
        print("HOST PREFLIGHT: PASS")
        return 0

    work = Path(args.work_dir) if args.work_dir else Path(tempfile.mkdtemp(prefix="themis-option-a-s33-"))
    work.mkdir(parents=True, exist_ok=True)
    failures = []
    cases = []
    stop_reasons = []

    def fail(msg):
        failures.append(msg)
        print("FAIL " + msg, file=sys.stderr)

    # 1. Compiler resolution: --compiler wins; else --c0 or rebuild C0'.
    if args.compiler:
        compiler = Path(args.compiler)
        if not compiler.is_file():
            print("FAIL compiler not found: %s" % compiler, file=sys.stderr)
            return 1
        compiler_role = "explicit --compiler"
        build_doc = None
        if args.c0:
            c0 = Path(args.c0)
            build_doc = {"compiler": str(c0), "compiler_sha256": sha256_file(c0),
                         "compiler_bytes": c0.stat().st_size,
                         "note": "provided with --c0; probe compiler is --compiler"}
    elif args.c0:
        compiler = Path(args.c0)
        if not compiler.is_file():
            print("FAIL C0' not found: %s" % compiler, file=sys.stderr)
            return 1
        compiler_role = "C0' seed (--c0)"
        build_doc = {"compiler": str(compiler), "compiler_sha256": sha256_file(compiler),
                     "compiler_bytes": compiler.stat().st_size,
                     "note": "probes compiled by C0' directly (not the memory-sensitive evidence protocol; evidence uses C1)"}
    else:
        seed_dir = work / "c0-seed"
        build = subprocess.run([sys.executable, str(BUILD), "--out-dir", str(seed_dir)],
                               cwd=str(ROOT), capture_output=True, text=True, timeout=1500)
        if build.returncode != 0:
            fail("build_option_a_compiler failed: " + (build.stderr or build.stdout).strip()[-700:])
            print("option A S33: FAIL")
            return 1
        build_doc = json.loads((seed_dir / "build.json").read_text())
        compiler = Path(build_doc["compiler"])
        compiler_role = "C0' seed (rebuilt by this runner)"
    compiler_sha = sha256_file(compiler)
    compiler_bytes = compiler.stat().st_size
    print("compiler: %s (%d B, sha256 %s) [%s]" % (compiler, compiler_bytes, compiler_sha, compiler_role))
    print("memory protocol: cap=%s serial=yes free_min=%s swap_max_mb=%s load_max=%s available_min=%s" % (
        args.memory_limit, args.free_min, args.swap_max_mb, args.load_max, thresholds["available_min"]))

    # 2. Static geometry-formula and source-shape checks.
    gf = geometry_formulas()
    cases.append({"name": "wide_geometry_formulas", "kind": "static_formula_check", "ok": gf["ok"],
                  "tier_280_ok": gf["tier_280_ok"], "tier_512_ok": gf["tier_512_ok"],
                  "tier_640_ok": gf["tier_640_ok"],
                  "tier_280": gf["tier_280"], "tier_512": gf["tier_512"], "tier_640": gf["tier_640"]})
    if not gf["ok"]:
        fail("derived geometry formulas do not reproduce expected 280/512/640 tier values")
    ss = source_shape()
    ss_ok = bool(ss["functions_le_280"] and not ss["old_wide_constants_left"]
                 and all(ss["derived_geometry_markers"].values()))
    ss["ok"] = ss_ok
    cases.append({"name": "compiler_source_shape", "kind": "static_source_check", "ok": ss_ok,
                  "source_sha256": ss["source_sha256"], "source_bytes": ss["source_bytes"],
                  "lines": ss["lines"], "functions": ss["functions"],
                  "old_wide_constants_left": ss["old_wide_constants_left"],
                  "derived_geometry_markers": ss["derived_geometry_markers"]})
    if not ss_ok:
        fail("compiler source shape check failed: %r" % {k: ss[k] for k in ("functions", "old_wide_constants_left", "derived_geometry_markers")})

    # 3. Positive probes: 300, 400, 450, 500, 512 functions.
    for n in PROBES:
        if stop_reasons:
            break
        cw = work / ("probe-%d" % n)
        cw.mkdir(parents=True, exist_ok=True)
        src = cw / ("probe_%d.themis" % n)
        src.write_text(probe_source(n), encoding="utf-8")
        rec = {"name": "probe_%d" % n, "kind": "positive_512_tier", "functions": n,
               "source_sha256": sha256_file(src), "source_bytes": src.stat().st_size,
               "expected_target_bytes": EXPECTED_TARGET_BYTES,
               "expected_target_sha256": EXPECTED_PROBE_PINS.get(n),
               "expected_exit": 42, "expected_stdout": "s33", "ok": False}
        out1 = cw / "out1.macho"
        out2 = cw / "out2.macho"
        r1 = run_guarded_compile(compiler, src, out1, cap_label=args.memory_limit,
                                 cap_bytes=args.memory_limit_bytes,
                                 report_path=cw / "compile1.resources.json",
                                 thresholds=thresholds)
        rec["compile1"] = r1
        if r1["stop_reasons"]:
            stop_reasons.extend("probe_%d compile1: %s" % (n, s) for s in r1["stop_reasons"])
            rec["stop_reasons"] = r1["stop_reasons"]
            cases.append(rec)
            break
        if r1.get("aborted"):
            stop_reasons.extend(["probe_%d compile1 preflight refused: %s" % (n, "; ".join(r1["preflight_failures"]))])
            rec["stop_reasons"] = ["preflight refused"]
            cases.append(rec)
            break
        r2 = run_guarded_compile(compiler, src, out2, cap_label=args.memory_limit,
                                 cap_bytes=args.memory_limit_bytes,
                                 report_path=cw / "compile2.resources.json",
                                 thresholds=thresholds)
        rec["compile2"] = r2
        if r2["stop_reasons"]:
            stop_reasons.extend("probe_%d compile2: %s" % (n, s) for s in r2["stop_reasons"])
            rec["stop_reasons"] = r2["stop_reasons"]
            cases.append(rec)
            break
        if r2.get("aborted"):
            stop_reasons.extend(["probe_%d compile2 preflight refused: %s" % (n, "; ".join(r2["preflight_failures"]))])
            rec["stop_reasons"] = ["preflight refused"]
            cases.append(rec)
            break
        c1_ok = (r1.get("exit_status") == 0 and r1["child"].get("exit_code") == 0
                 and r1.get("artifact_exists") and r2.get("exit_status") == 0
                 and r2["child"].get("exit_code") == 0 and r2.get("artifact_exists"))
        if not c1_ok:
            fail("probe_%d: compile failed (rc1=%r child1=%r artifact1=%r rc2=%r child2=%r artifact2=%r)" % (
                n, r1.get("exit_status"), r1["child"].get("exit_code"), r1.get("artifact_exists"),
                r2.get("exit_status"), r2["child"].get("exit_code"), r2.get("artifact_exists")))
            cases.append(rec)
            continue
        deterministic = out1.read_bytes() == out2.read_bytes()
        rec.update({
            "target_bytes": out1.stat().st_size,
            "target_sha256": sha256_file(out1),
            "deterministic": deterministic,
            "compile1_peak_rss_bytes": r1["child"].get("peak_rss_bytes"),
            "compile1_wall_s": r1.get("duration_s"),
            "compile2_peak_rss_bytes": r2["child"].get("peak_rss_bytes"),
            "compile2_wall_s": r2.get("duration_s"),
        })
        audit = audit_target(out1)
        rec["audit"] = audit
        env = clean_env(cw / "runenv")
        os.chmod(out1, 0o755)
        try:
            rp = subprocess.run([str(out1)], cwd=str(cw), env=env, capture_output=True,
                                timeout=60, text=False)
            run_exit, run_stdout, run_stderr = rp.returncode, rp.stdout, rp.stderr
        except subprocess.TimeoutExpired:
            run_exit, run_stdout, run_stderr = None, b"", b"timeout"
        rec.update({"target_exit": run_exit, "target_stdout": run_stdout.decode("latin-1"),
                    "target_stdout_hex": run_stdout.hex(),
                    "target_stderr": run_stderr.decode("latin-1")[-200:]})
        rec["target_ok"] = (run_exit == 42 and run_stdout == b"s33" and not run_stderr)
        rec["pin_ok"] = (EXPECTED_PROBE_PINS.get(n) is None
                         or rec.get("target_sha256") == EXPECTED_PROBE_PINS.get(n))
        rec["ok"] = bool(c1_ok and deterministic and out1.stat().st_size == EXPECTED_TARGET_BYTES
                         and audit.get("ok") and rec["target_ok"] and rec["pin_ok"])
        if not rec["ok"]:
            fail("probe_%d: deterministic=%r bytes=%r pin_ok=%r audit_ok=%r (details: %r)" % (
                n, deterministic, rec.get("target_bytes"), rec.get("pin_ok"), audit.get("ok"),
                {k: audit.get(k) for k in ("audit_overall_ok", "codesign_status", "tamper_status",
                                           "tamper_exec_returncode", "dylibs", "undefined_symbols",
                                           "artifact_string_findings", "source_scan_findings",
                                           "errors", "geometry_ok", "audit_error")}))
        cases.append(rec)

    # 4. Fail-closed negative: 901 functions (one above the moved 900 boundary;
    # S35 implements the 641..900 tier) must exit 1 with no artifact. It fails
    # at the count check before codegen; no >900 target is compiled or run.
    if not stop_reasons:
        for n in NEGATIVES:
            cw = work / ("negative-%d" % n)
            cw.mkdir(parents=True, exist_ok=True)
            src = cw / ("probe_%d.themis" % n)
            src.write_text(probe_source(n), encoding="utf-8")
            out = cw / "out.macho"
            rn = run_guarded_compile(compiler, src, out, cap_label=args.memory_limit,
                                     cap_bytes=args.memory_limit_bytes,
                                     report_path=cw / "compile.resources.json",
                                     thresholds=thresholds)
            rec = {"name": "negative_%d" % n, "kind": "negative_fail_closed_above_900",
                   "functions": n, "description": "%d functions exceed the 900-function wide tier and must fail closed (count-guard check only; exits before codegen)" % n,
                   "source_sha256": sha256_file(src), "source_bytes": src.stat().st_size,
                   "compile": rn, "ok": False}
            if rn["stop_reasons"]:
                stop_reasons.extend("negative_%d: %s" % (n, s) for s in rn["stop_reasons"])
                rec["stop_reasons"] = rn["stop_reasons"]
                cases.append(rec)
                break
            if rn.get("aborted"):
                stop_reasons.extend(["negative_%d preflight refused: %s" % (n, "; ".join(rn["preflight_failures"]))])
                rec["stop_reasons"] = ["preflight refused"]
                cases.append(rec)
                break
            rec.update({
                "compile_exit": rn.get("exit_status"),
                "child_exit": rn["child"].get("exit_code"),
                "artifact_absent": not out.exists(),
                "peak_rss_bytes": rn["child"].get("peak_rss_bytes"),
                "wall_s": rn.get("duration_s"),
                "stop_reasons": rn["stop_reasons"],
            })
            rec["ok"] = bool(rn.get("exit_status") == 1 and rn["child"].get("exit_code") == 1
                             and not out.exists())
            if not rec["ok"]:
                fail("negative_%d: expected exit 1 and no artifact, got exit=%r child=%r artifact=%r (%s)" % (
                    n, rn.get("exit_status"), rn["child"].get("exit_code"), out.exists(),
                    (rn.get("stderr_tail") or "")[-200:]))
            cases.append(rec)

    host_end = host_state()
    ok = (not failures) and (not stop_reasons) and all(c.get("ok") for c in cases)
    record = {
        "schema": "themis.option_a_s33b_revalidation_results.v1",
        "slice": "S35 revalidation of the S33a derived wide geometry probes 300/400/450/500/512 (byte-identical pins, 512 tier) with the fail-closed boundary moved above 900 (negative 901); candidate/experimental subset only",
        "plan": "selfhost/selfcontained/OPTION-A.md",
        "compiler": {"path": str(compiler), "bytes": compiler_bytes, "sha256": compiler_sha,
                     "role": compiler_role},
        "c0_seed": {"stage0_built": True, "gating": False, "build": build_doc},
        "memory_protocol": {
            "serial": True, "one_heavy_process_at_a_time": True, "background_jobs": False,
            "cap_label": args.memory_limit, "cap_bytes": args.memory_limit_bytes,
            "preflight": {"free_percent_min": args.free_min,
                          "swap_used_mb_max": args.swap_max_mb,
                          "load1_max": args.load_max,
                          "available_min_bytes": thresholds["available_min"],
                          "wrapper_preflight": "themis-run --memory-preflight refuse (RES-E-HOST-MEMORY exit 73 => stop)",
                          "refuse_behavior": "exit 2, no heavy compile invoked"},
            "stop_conditions": {"free_percent_below": STOP_FREE_MIN,
                                "swap_used_mb_above": STOP_SWAP_MAX_MB,
                                "child_signal": "stop", "watchdog_trigger": "stop",
                                "retry_on_stop": False},
            "note": "Preflight and host state are measured before/after every heavy compile (memory_pressure free%, sysctl vm.swapusage used, os.getloadavg 1-min, vm_stat available bytes). Probe compiles run through themis-run --memory-preflight refuse --memory-metric rss with the cap above; available memory is pre-checked against limit + max(512 MiB, limit/4).",
        },
        "host_before_suite": host0,
        "host_after_suite": host_end,
        "geometry": {
            "expected_280_tier": EXPECTED_280,
            "expected_512_tier": EXPECTED_512,
            "expected_640_tier": EXPECTED_640,
            "expected_target_bytes": EXPECTED_TARGET_BYTES,
            "expected_probe_pins": {str(k): v for k, v in EXPECTED_PROBE_PINS.items()},
            "formula_check": gf,
        },
        "source_shape": ss,
        "ok": ok,
        "stopped": bool(stop_reasons),
        "stop_reasons": stop_reasons,
        "failures": failures,
        "cases": cases,
        "probe_count": sum(1 for c in cases if c.get("kind") == "positive_512_tier"),
        "protocol_note": "probes are compiled with --compiler (the S35 guarded C1); this runner revalidates the S33a 300..512 pins and the moved >900 fail-closed boundary only. It does not run the C0'->C1/C1->C2/C2->C3 fixed point, the real option-a chain, the 513..640 probes or the 641..900 tier - see run_option_a_s33b_test.py, run_option_a_s35_test.py, run_option_a_s35_guarded.py and OPTION-A-S35-GUARDED-RESULTS.json",
        "notes": "S35 revalidation: the S33a 300/400/450/500/512 targets keep their exact pins (byte-identical); the fail-closed boundary moved from >640 to >900 when S35 implemented the 641..900 tier and is checked at 901 (count-guard check only: exit 1, no artifact, no codegen). The 513..640 tier (maxf 640, hbase 10,485,776, target 10,715,136 B) is covered by run_option_a_s33b_test.py and the new 641..900 tier (maxf 900, hbase 14,745,616, target 15,007,744 B) by run_option_a_s35_test.py. Full S2-S8/S11 suite loop was intentionally skipped for host safety. Candidate/experimental subset only; release_evidence=false; R7/R8 pending; rich selfhost/compiler.themis still not compiled.",
    }
    _repl = [(str(work) + "/", "./"), (str(ROOT) + "/", "./"), (str(work), "."), (str(ROOT), ".")]
    if compiler.parent.is_absolute() and str(compiler.parent) not in ("/", ".") and not str(compiler.parent).startswith(str(work)) and not str(compiler.parent).startswith(str(ROOT)):
        _repl.append((str(compiler.parent) + "/", "./compiler/"))
    record = _sanitize_paths(record, _repl)
    if args.write_results:
        (HERE / args.results_file).write_text(
            json.dumps(record, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    for c in cases:
        extra = ""
        if c.get("kind") == "positive_512_tier" and c.get("target_exit") is not None:
            extra = " exit=%s stdout=%r rss=%s bytes=%s" % (
                c.get("target_exit"), c.get("target_stdout"),
                c.get("compile1_peak_rss_bytes"), c.get("target_bytes"))
        elif c.get("kind") == "negative_fail_closed_above_900":
            extra = " exit=%s artifact_absent=%s rss=%s" % (
                c.get("compile_exit"), c.get("artifact_absent"), c.get("peak_rss_bytes"))
        print("%s %s%s" % ("PASS" if c.get("ok") else "FAIL", c["name"], extra))
    if stop_reasons:
        print("STOP: " + "; ".join(stop_reasons), file=sys.stderr)
    print("HOST after suite: %s" % host_line(host_end))
    print("option A S33b-S33 revalidation: %s (%d cases, %d failures%s)" % (
        "pass" if ok else "fail", len(cases), len(failures),
        (", stopped: " + "; ".join(stop_reasons)) if stop_reasons else ""))
    if args.work_dir is None and not args.keep_work:
        shutil.rmtree(work, ignore_errors=True)
    if ok:
        return 0
    return 2 if stop_reasons else 1


if __name__ == "__main__":
    sys.exit(main())
