#!/usr/bin/env python3
"""Build, emit and audit the self-contained Mach-O backend spike.

The emitter is Themis code (`selfhost/backend/macho_emit.themis`): it builds
the arm64 Mach-O, the ARM64 code bytes, and the ad-hoc SHA-256 code signature
in-process. `selfhost/backend/macho_driver.c` is only a bootstrap seed harness
that writes the returned bytes; the generated executable has no dependency on
the harness, host runtime, stage0, LLVM, clang or libSystem (LC_LOAD_DYLIB is
absent; `/usr/lib/dyld` is the unavoidable OS loader).
"""
from __future__ import annotations

import argparse
import hashlib
import json
import shutil
import struct
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
EMITTER = "selfhost/backend/macho_emit.themis"
DRIVER = "selfhost/backend/macho_driver.c"
HOST_RUNTIME = "compiler/crates/host-runtime/src/lib.rs"
CLANG = "/usr/bin/clang"
TARGET = "arm64-apple-macosx14.0.0"


def run(cmd, cwd=None, timeout=300):
    return subprocess.run([str(c) for c in cmd], cwd=str(cwd or ROOT), capture_output=True, text=True, timeout=timeout)


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def parse_macho(path: Path):
    data = path.read_bytes()
    if len(data) < 32:
        raise ValueError("file too small")
    magic, cputype, cpusubtype, filetype, ncmds, sizeofcmds, flags, reserved = struct.unpack_from("<IIIIIIII", data, 0)
    out = {"size": len(data), "magic": hex(magic), "cputype": cputype, "cpusubtype": cpusubtype,
           "filetype": filetype, "ncmds": ncmds, "sizeofcmds": sizeofcmds, "flags": flags,
           "commands": [], "sections": [], "dylibs": []}
    off = 32
    for i in range(ncmds):
        cmd, cmdsize = struct.unpack_from("<II", data, off)
        ent = {"cmd": cmd, "cmdsize": cmdsize, "offset": off}
        if cmd == 0x19:  # LC_SEGMENT_64
            name = data[off + 8:off + 24].split(b"\0", 1)[0].decode("ascii", "replace")
            vmaddr, vmsize, fileoff, filesize, maxprot, initprot, nsects, sflags = struct.unpack_from("<QQQQIIII", data, off + 24)
            ent.update({"segname": name, "vmaddr": vmaddr, "vmsize": vmsize, "fileoff": fileoff, "filesize": filesize,
                        "maxprot": maxprot, "initprot": initprot, "nsects": nsects})
            so = off + 72
            for _ in range(nsects):
                sect = data[so:so + 16].split(b"\0", 1)[0].decode("ascii", "replace")
                seg = data[so + 16:so + 32].split(b"\0", 1)[0].decode("ascii", "replace")
                addr, size = struct.unpack_from("<QQ", data, so + 32)
                foff, align, reloff, nreloc, sf = struct.unpack_from("<IIIII", data, so + 48)
                out["sections"].append({"sectname": sect, "segname": seg, "addr": addr, "size": size,
                                        "offset": foff, "align": align, "flags": sf})
                so += 80
        elif cmd == 0x32:  # LC_BUILD_VERSION
            platform, minos, sdk, ntools = struct.unpack_from("<IIII", data, off + 8)
            ent.update({"platform": platform, "minos": minos, "sdk": sdk, "ntools": ntools})
        elif cmd == 0x0E:  # LC_LOAD_DYLINKER
            nameoff = struct.unpack_from("<I", data, off + 8)[0]
            ent["path"] = data[off + nameoff:off + cmdsize].split(b"\0", 1)[0].decode("ascii", "replace")
        elif cmd == 0x80000028:  # LC_MAIN
            entryoff, stacksize = struct.unpack_from("<QQ", data, off + 8)
            ent.update({"entryoff": entryoff, "stacksize": stacksize})
        elif cmd == 0x1D:  # LC_CODE_SIGNATURE
            dataoff, datasize = struct.unpack_from("<II", data, off + 8)
            ent.update({"dataoff": dataoff, "datasize": datasize})
        elif cmd in (0x0C, 0x8000001F):  # LC_LOAD_DYLIB / LC_LOAD_WEAK_DYLIB
            out["dylibs"].append(cmd)
        out["commands"].append(ent)
        off += cmdsize
    return out


def main() -> int:
    parser = argparse.ArgumentParser(description="Build and audit the Themis Mach-O backend spike")
    parser.add_argument("--out-dir", default="/tmp/themis-selfhost-backend", help="artifact directory (not committed)")
    parser.add_argument("--message", default="themis selfhost backend\n")
    parser.add_argument("--exit-code", type=int, default=42)
    parser.add_argument("--host-archive", help="reuse an existing libthemis_host_runtime.a instead of rebuilding")
    parser.add_argument("--tir", help="emit from a stage0 TIR document (themis_main constant-return subset) instead of message/exit template")
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args()

    out_dir = Path(args.out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    archive = Path(args.host_archive) if args.host_archive else out_dir / "libthemis_host_runtime.a"
    steps = []

    def step(name, proc):
        ok = proc.returncode == 0
        steps.append({"name": name, "ok": ok, "stderr": (proc.stderr or "").strip()[-300:]})
        if not ok:
            print("FAIL %s: %s" % (name, (proc.stderr or proc.stdout).strip()[-500:]), file=sys.stderr)
        return ok

    if not args.host_archive:
        if not step("host_runtime_archive", run([shutil.which("rustc") or "rustc", "--crate-name", "themis_host_runtime",
                                                "--edition", "2021", "--crate-type", "staticlib", "-C", "opt-level=0",
                                                "-o", archive, ROOT / HOST_RUNTIME])):
            return 1
    elif not archive.is_file():
        print("missing host archive %s" % archive, file=sys.stderr)
        return 1

    obj = out_dir / "macho_emit.o"
    # Bootstrap accommodation: the emitter's TIR scanners recurse over the input
    # document, so the seed compiler needs a deeper recursion budget than the
    # 1024-frame default for larger TIR inputs. This affects only how the
    # emitter library is built from stage0 TIR; the emitted target has no
    # runtime check from the emitter.
    lowered = out_dir / "macho_emit.lowered.tir.json"
    lowered_proc = run([ROOT / "compiler/target/release/themis-lower", "--json", ROOT / EMITTER])
    if lowered_proc.returncode == 0:
        lowered.write_text(lowered_proc.stdout)
        budget = 4_000_000
        doc = json.loads(lowered_proc.stdout)
        doc["module"]["metadata"]["recursion_budget"]["limit"] = budget
        for entry in doc["module"].get("runtime_checks", []):
            if entry.get("check_kind") == "resource_quota":
                entry["condition"] = "call depth stays at or below %d nested frames" % budget
        bootstrap_tir = out_dir / "macho_emit.bootstrap.tir.json"
        bootstrap_tir.write_text(json.dumps(doc, sort_keys=True, separators=(",", ":")))
    else:
        bootstrap_tir = lowered
    if not step("emitter_lower", lowered_proc):
        return 1
    if not step("emitter_library", run([ROOT / "compiler/target/release/themis-build", "--lib", "--tir", bootstrap_tir,
                                       "-o", obj, "--source-root", ROOT])):
        return 1
    harness = out_dir / "macho_emit"
    if not step("bootstrap_harness", run([CLANG, "-target", TARGET, "-O0", ROOT / DRIVER, obj, archive,
                                         "-framework", "Security", "-framework", "CoreFoundation", "-o", harness])):
        return 1

    artifact = out_dir / "out.macho"
    if args.tir:
        emit = run([harness, "--tir", args.tir, artifact])
    else:
        emit = run([harness, artifact, args.message, str(args.exit_code)])
    steps.append({"name": "emit_macho", "ok": emit.returncode == 0, "stderr": (emit.stderr or "").strip()[-300:]})
    if emit.returncode != 0 or not artifact.is_file():
        print("FAIL emit_macho: %s" % (emit.stderr or emit.stdout).strip()[-500:], file=sys.stderr)
        return 1
    artifact.chmod(0o755)

    macho = parse_macho(artifact)
    audit = {}
    otool_l = run(["otool", "-L", artifact], timeout=60)
    audit["otool_L"] = (otool_l.stdout or "").strip()
    audit["otool_L_empty"] = otool_l.returncode == 0 and ":" in (otool_l.stdout or "") and len((otool_l.stdout or "").strip().splitlines()) == 1
    nm_u = run(["nm", "-u", artifact], timeout=60)
    audit["nm_u_empty"] = nm_u.returncode == 0 and "no symbols" in ((nm_u.stdout or "") + (nm_u.stderr or "")).lower()
    cs = run(["codesign", "--verify", "--strict", "--verbose", str(artifact)], timeout=60)
    audit["codesign_strict_ok"] = cs.returncode == 0
    audit["codesign_output"] = ((cs.stdout or "") + (cs.stderr or "")).strip()[:300]

    cmd_map = {c["cmd"]: c for c in macho["commands"]}
    audit["has_pagezero"] = any(c.get("segname") == "__PAGEZERO" for c in macho["commands"])
    audit["has_text"] = any(c.get("segname") == "__TEXT" for c in macho["commands"])
    audit["has_linkedit"] = any(c.get("segname") == "__LINKEDIT" for c in macho["commands"])
    audit["has_build_version"] = 0x32 in cmd_map
    audit["has_lc_main"] = 0x80000028 in cmd_map
    audit["has_code_signature"] = 0x1D in cmd_map
    audit["dylinker"] = cmd_map.get(0x0E, {}).get("path")
    audit["dylinker_ok"] = audit["dylinker"] == "/usr/lib/dyld"
    audit["no_dylibs"] = not macho["dylibs"] and audit["otool_L_empty"]
    audit["entryoff"] = cmd_map.get(0x80000028, {}).get("entryoff")
    audit["text_section"] = [s for s in macho["sections"] if s["sectname"] == "__text"]
    audit["no_undef_symbols"] = audit["nm_u_empty"]
    audit["no_forbidden_strings"] = not any(tok in artifact.read_bytes() for tok in (b"execve", b"posix_spawn", b"system\x00", b"popen"))

    run_proc = run([artifact], timeout=15)
    expected_stdout = "" if args.tir else args.message
    audit["run_exit"] = run_proc.returncode
    audit["run_exit_ok"] = run_proc.returncode == args.exit_code
    audit["run_stdout"] = run_proc.stdout
    audit["run_stdout_ok"] = run_proc.stdout == expected_stdout

    artifact2 = out_dir / "out2.macho"
    if args.tir:
        emit2 = run([harness, "--tir", args.tir, artifact2])
    else:
        emit2 = run([harness, artifact2, args.message, str(args.exit_code)])
    audit["deterministic"] = emit2.returncode == 0 and artifact2.is_file() and artifact2.read_bytes() == artifact.read_bytes()
    if artifact2.is_file():
        artifact2.unlink()

    tampered = out_dir / "tampered.macho"
    tampered.write_bytes(artifact.read_bytes())
    raw = bytearray(tampered.read_bytes())
    raw[0x400] ^= 0x01
    tampered.write_bytes(raw)
    tampered.chmod(0o755)
    tc = run(["codesign", "--verify", "--strict", str(tampered)], timeout=60)
    tr = run([tampered], timeout=15)
    audit["tamper_codesign_rejected"] = tc.returncode != 0
    audit["tamper_run_killed"] = tr.returncode != args.exit_code and tr.returncode != 0
    tampered.unlink()

    # Independent R9 toolkit (selfcontained-dev): Mach-O shape, codesign,
    # tamper-exec and source scan for external tool invocation.
    independent_script = ROOT / "scripts" / "audit-selfcontained.py"
    audit["independent_audit"] = {"available": independent_script.is_file()}
    if independent_script.is_file():
        ia = run([sys.executable, independent_script, "audit", "--artifact", artifact.resolve(),
                  "--scan-source", "selfhost/backend", "--tamper-exec", "--json"], timeout=180)
        try:
            ia_doc = json.loads(ia.stdout)
        except json.JSONDecodeError:
            ia_doc = {}
        audit["independent_audit"].update({
            "ok": ia.returncode == 0 and bool(ia_doc.get("ok")),
            "returncode": ia.returncode,
            "schema": ia_doc.get("schema"),
            "result": "PASS" if (ia.returncode == 0 and ia_doc.get("ok")) else "FAIL",
            "source_scan_findings": (ia_doc.get("source_scan") or {}).get("findings", []),
            "stderr": (ia.stderr or "").strip()[-300:],
        })
    else:
        audit["independent_audit"]["ok"] = False

    required = ["otool_L_empty", "nm_u_empty", "codesign_strict_ok", "has_pagezero", "has_text", "has_linkedit",
                "has_build_version", "has_lc_main", "has_code_signature", "dylinker_ok", "no_dylibs",
                "no_undef_symbols", "no_forbidden_strings", "run_exit_ok", "run_stdout_ok", "deterministic",
                "tamper_codesign_rejected", "tamper_run_killed"]
    if independent_script.is_file():
        required.append("independent_audit")
    ok = all(audit.get(k) for k in required)
    summary = {
        "ok": ok,
        "steps": steps,
        "artifact": str(artifact),
        "artifact_bytes": artifact.stat().st_size,
        "artifact_sha256": sha256_file(artifact),
        "emitter": EMITTER,
        "harness": DRIVER,
        "tir_input": args.tir,
        "harness_note": "bootstrap seed writer only; not used by the generated executable at runtime",
        "macho": macho,
        "audit": audit,
        "required": required,
    }
    if independent_script.is_file():
        summary["independent_audit"] = audit["independent_audit"]
    (out_dir / "audit.json").write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n")
    if args.json:
        print(json.dumps(summary, indent=2, sort_keys=True))
    else:
        print("macho backend: %s artifact=%s bytes=%d sha256=%s" % ("pass" if ok else "fail", artifact, artifact.stat().st_size, summary["artifact_sha256"]))
        for key in required:
            print("  %s %s" % ("PASS" if audit.get(key) else "FAIL", key))
        print("  run: stdout=%r exit=%s" % (audit["run_stdout"], audit["run_exit"]))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
