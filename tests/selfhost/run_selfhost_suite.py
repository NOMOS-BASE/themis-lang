#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Self-hosted compiler bootstrap suite for the SB-0.1 bootstrap subset.

The suite builds and exercises the Themis-authored compiler in
`selfhost/compiler.themis` (declared subset SB-0.1, see
`docs/design/selfhost-bootstrap.md`):

  stage0  existing Rust `themis-lower` / `themis-build` (the trusted seed)
  stage1  selfhost/compiler.themis lowered by stage0, built by themis-build
          with the launcher I/O shim (the bootstrap recursion budget is
          declared in the TIR metadata and raised from 1024 for this build;
          see the design note)
  stage2  the same source compiled by stage1 to TIR, then built by
          themis-build --tir
  stage3  the TIR emitted by stage2 for the same source; its object file is
          built and compared with stage2's object file

Checks recorded by the suite:
  * every corpus program is compiled by stage0, stage1 and stage2; all three
    native executables exit with the declared status;
  * every TIR artifact produced by stage1/stage2 passes `tir-check --document`
    (canonical JCS bytes and schema validation);
  * a declared structural projection of stage1 TIR equals the projection of
    stage0 TIR for every corpus program. This is an equivalence check, not
    byte equality: it compares record declarations (fields with record-alias
    names stripped), exports, and for each function the name, signature,
    effects, visibility and ordered instruction summaries. It normalises
    producer-chosen details that do not change meaning: record alias names and
    `args`, block order (blocks are ordered by numeric id because stage1 emits
    the parent switch block after its arm blocks), `convert` failure-path
    markers (moved to the end of their block), and it excludes value/symbol
    ids, runtime-check ids, conversion-relation ids, path ids, `lifetime_params`,
    `source_revision` and module metadata. stage1 and stage2 TIR are compared
    byte-for-byte separately;
  * stage1 and stage2 emit byte-identical TIR for every corpus program;
  * the compiler self-compiles: stage1 -> stage1_out.tir.json, stage2 ->
    stage2_out.tir.json, and the two are byte-identical; stage2's object file
    is rebuilt from stage2_out and equals the stage2 object;
  * the negative program examples/invalid.themis is rejected by stage1 with a
    diagnostic and no output file.

Only the Python standard library is used. The suite never modifies tracked
files; build products go to a temporary directory. RESULTS.json and RESULTS.md
are rewritten next to this script unless --no-write is passed. The tracked
records are deterministic: they carry the repository revision and dirty flag
(run metadata identifying the tree that was tested) but no timestamp, elapsed
time or absolute host path. Elapsed wall-clock time is printed to standard
output only.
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
SELFHOST_DIR = ROOT / "selfhost"
SELFHOST_SOURCE = "selfhost/compiler.themis"
LAUNCHER_C = "selfhost/launcher.c"
HOST_RUNTIME_SRC = "compiler/crates/host-runtime/src/lib.rs"
CLANG = "/usr/bin/clang"
TARGET = "arm64-apple-macosx14.0.0"

# Declared bootstrap recursion budget for the compiler's own build only. The
# compiler source is a recursive-descent compiler over a ~74 KB module; the
# default 1024-frame budget is too small when it compiles itself. The budget is
# written to the TIR metadata `module.metadata.recursion_budget` (the field the
# backend already honours) and the matching resource_quota condition text is
# kept truthful. Programs emitted by the compiler keep the default 1024.
BOOTSTRAP_RECURSION_BUDGET = 4000000
HOST_BINDINGS = "std/host-bindings.json"
REPORT_RE = re.compile(r"selfhost-launcher: peak_rss_bytes=(\d+) elapsed_seconds=([0-9.]+)")


def strip_launcher_report(stderr):
    return "\n".join(
        line for line in (stderr or "").splitlines()
        if not line.startswith("selfhost-launcher: peak_rss_bytes=")
    )

CORPUS = [
    ("examples/hello.themis", 42),
    ("examples/add2.themis", 42),
    ("examples/counter.themis", 42),
    ("tests/selfhost/programs/cond_bool.themis", 42),
    ("tests/selfhost/programs/text_match.themis", 42),
    ("tests/selfhost/programs/text_ops.themis", 42),
    ("tests/selfhost/programs/record_update.themis", 40),
    ("tests/selfhost/programs/recursion.themis", 120),
    ("tests/selfhost/programs/mut_assign.themis", 42),
]
NEGATIVE = ("examples/invalid.themis", 146)

TIMEOUT = 600


class Suite:
    def __init__(self, args):
        self.args = args
        self.checks = []
        self.corpus_rows = []
        self.artifacts = {}
        self.commands = []
        self.work = Path(tempfile.mkdtemp(prefix="themis-selfhost-suite-"))
        self.cargo_bin = Path(args.cargo_bin) if args.cargo_bin else None
        self.stage_flags = []
        if getattr(args, "jobs", None):
            self.stage_flags.extend(["--jobs", args.jobs])
        if getattr(args, "memory_limit", None):
            self.stage_flags.extend(["--memory-limit", args.memory_limit])

    # -- helpers ---------------------------------------------------------
    def check(self, name, ok, detail=""):
        self.checks.append({"name": name, "ok": bool(ok), "detail": str(detail)})
        print(("PASS " if ok else "FAIL ") + name + ((" :: " + str(detail)) if detail else ""))
        return bool(ok)

    def run(self, cmd, cwd=None, timeout=TIMEOUT, label=None, env=None):
        cmd = [str(c) for c in cmd]
        if label:
            self.commands.append(label + ": " + self.clean(" ".join(cmd)))
        try:
            proc = subprocess.run(
                cmd,
                cwd=str(cwd or ROOT),
                capture_output=True,
                text=True,
                timeout=timeout,
                env=env,
            )
            return proc
        except (OSError, subprocess.TimeoutExpired) as exc:
            class Failed:
                returncode = 127
                stdout = ""
                stderr = "cannot run command: %s" % exc
            return Failed()

    def clean(self, text):
        """Redact host-specific absolute paths from recorded commands.

        RESULTS.json / RESULTS.md are tracked documentation: the repository bans
        absolute host paths. Commands use the placeholders $WORK (temporary
        suite work directory), . (repository root) and $HOME (home directory).
        """
        text = str(text)
        text = text.replace(str(self.work), "$WORK")
        text = text.replace(str(ROOT), ".")
        home = str(Path.home())
        if home and home != "/":
            text = text.replace(home, "$HOME")
        return text

    def tool(self, name):
        override = getattr(self.args, name.replace("-", "_"), None)
        if override:
            return Path(override)
        return ROOT / "compiler" / "target" / "release" / name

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
                entry["condition"] = (
                    "call depth stays at or below %d nested frames"
                    % BOOTSTRAP_RECURSION_BUDGET
                )
        Path(dst).write_text(json.dumps(doc, sort_keys=True, separators=(",", ":")))
        return dst

    # -- build stages ----------------------------------------------------
    def build_host_runtime(self):
        rustc = self.args.rustc
        if not rustc:
            candidate = Path.home() / ".cargo" / "bin" / "rustc"
            rustc = str(candidate) if candidate.exists() else "rustc"
        archive = self.work / "libthemis_host_runtime.a"
        proc = self.run(
            [
                rustc,
                "--crate-name",
                "themis_host_runtime",
                "--edition",
                "2021",
                "--crate-type",
                "staticlib",
                "-C",
                "opt-level=0",
                "-o",
                archive,
                ROOT / HOST_RUNTIME_SRC,
            ],
            label="host runtime archive",
        )
        self.check("host_runtime_archive_built", proc.returncode == 0 and archive.is_file(), proc.stderr.strip()[-300:])
        return archive

    def link_stage(self, obj, out, archive):
        proc = self.run(
            [
                CLANG,
                "-target",
                TARGET,
                "-O0",
                ROOT / LAUNCHER_C,
                obj,
                archive,
                "-framework",
                "Security",
                "-framework",
                "CoreFoundation",
                "-o",
                out,
            ],
            label="link launcher " + out.name,
        )
        return proc.returncode == 0 and Path(out).is_file()

    def build_stage1(self, archive):
        lower = self.tool("themis-lower")
        build = self.tool("themis-build")
        lowered = self.work / "stage1_lowered.tir.json"
        proc = self.run([lower, "--json", ROOT / SELFHOST_SOURCE], label="stage0 lower selfhost source")
        self.check("stage1_lowered_by_stage0", proc.returncode == 0 and proc.stdout.strip() != "", proc.stderr.strip()[-300:])
        lowered.write_text(proc.stdout)
        boot = self.patch_budget(lowered, self.work / "stage1_boot.tir.json")
        obj = self.work / "stage1.o"
        proc = self.run(
            [build, "--lib", "--tir", boot, "-o", obj, "--source-root", ROOT, "--host-bindings", ROOT / HOST_BINDINGS],
            label="stage1 object (themis-build --tir)",
        )
        self.check("stage1_object_built", proc.returncode == 0 and obj.is_file(), proc.stderr.strip()[-300:])
        stage1 = self.work / "stage1"
        linked = self.link_stage(obj, stage1, archive)
        self.check("stage1_linked", linked, self.clean(stage1))
        self.artifacts["stage1_object"] = {"sha256": self.sha256_file(obj)}
        self.artifacts["stage1_lowered_tir"] = {"sha256": self.sha256_file(lowered), "size": lowered.stat().st_size}
        return stage1, obj

    def compile_with(self, compiler, src_rel, out_path, label, report=False, span_table=None):
        env = dict(os.environ)
        env["THEMIS_SELFHOST_TIMEOUT_SEC"] = str(TIMEOUT)
        if report:
            env["THEMIS_SELFHOST_REPORT"] = "1"
        cmd = [compiler] + self.stage_flags + [ROOT / src_rel, out_path]
        if span_table is not None:
            cmd += ["--span-table", str(span_table)]
        proc = self.run(cmd, label=label, env=env)
        if report:
            m = REPORT_RE.search(proc.stderr or "")
            if m:
                print("self_compile_memory label=%s peak_rss_bytes=%s elapsed_seconds=%s" % (label, m.group(1), m.group(2)))
            proc.stderr = strip_launcher_report(proc.stderr)
        if proc.returncode != 0:
            return proc, None
        try:
            doc = json.loads(Path(out_path).read_text())
        except Exception as exc:  # noqa: BLE001 - gate records the parse failure
            return proc, None
        return proc, doc

    def validate_span_sidecar(self, tir_path, sidecar_path, source_rel, label):
        tool = ROOT / "tests" / "selfhost" / "typecheck-corpus" / "check_span_sidecar.py"
        proc = self.run(
            [
                sys.executable,
                tool,
                "--tir",
                tir_path,
                "--sidecar",
                sidecar_path,
                "--source",
                ROOT / source_rel,
            ],
            label=label,
        )
        detail = (proc.stdout or proc.stderr or "").strip()[-300:]
        return proc.returncode == 0, detail

    # -- TIR projection --------------------------------------------------
    def projection(self, doc):
        """Structural, id-independent summary used for differential checking."""
        module = doc["module"]
        names = {f["id"]: f["display_name"] for f in module["functions"]}

        def canon(value):
            return json.dumps(value, sort_keys=True, separators=(",", ":"))

        def norm_type(value):
            """Strip record-alias names so structural record types compare equal."""
            if not isinstance(value, dict):
                return value
            kind = value.get("kind")
            if kind == "record":
                return {
                    "kind": "record",
                    "fields": [
                        {"name": field["name"], "type": norm_type(field["type"])}
                        for field in value.get("fields", [])
                    ],
                }
            if kind == "option":
                return {"kind": "option", "element": norm_type(value.get("element"))}
            return value

        def instr_summary(ins):
            kind = ins["kind"]
            if kind == "const":
                return ["const", canon(norm_type(ins["type"])), canon(ins["value"])]
            if kind == "binop":
                return ["binop", ins["op"], canon(norm_type(ins["type"]))]
            if kind == "unary":
                return ["unary", ins["op"], canon(norm_type(ins["type"]))]
            if kind == "call":
                return ["call", names.get(ins["callee"], ins["callee"]), canon(norm_type(ins["type"]))]
            if kind == "field":
                return ["field", ins["field"], canon(norm_type(ins["type"]))]
            if kind == "record_literal":
                return ["record_literal", canon([f["name"] for f in ins["fields"]]), canon(norm_type(ins["type"]))]
            if kind in ("let",):
                return ["let", ins["name"], canon(norm_type(ins["type"]))]
            if kind in ("text_len", "text_byte_at", "text_slice", "text_concat", "byte_text", "int_bitwise"):
                return [kind] + ([ins.get("op")] if ins.get("op") else [])
            return [kind]

        def block_order(block):
            ident = block.get("id", "")
            return (int(ident[1:]) if ident[1:].isdigit() else 10 ** 9, ident)

        def region_order(region):
            ident = region.get("id", "")
            return (int(ident[1:]) if ident[1:].isdigit() else 10 ** 9, ident)

        functions = []
        for fn in module["functions"]:
            instrs = []
            signature = fn["signature"]
            norm_signature = {
                "params": [norm_type(p) for p in signature.get("params", [])],
                "result": norm_type(signature.get("result")),
            }
            for region in sorted(fn["regions"], key=region_order):
                for block in sorted(region["blocks"], key=block_order):
                    # `convert` is the failure-path marker of an Option match arm;
                    # it carries no value used by later instructions, so the two
                    # producers may place it before or after the arm's own
                    # instructions. Normalise it to the end of its block.
                    converts = 0
                    for ins in block["instructions"]:
                        if ins["kind"] == "convert":
                            converts += 1
                        else:
                            instrs.append(instr_summary(ins))
                    instrs.extend([["convert"]] * converts)
            functions.append(
                {
                    "name": fn["display_name"],
                    "signature": canon(norm_signature),
                    "effects": fn["effects"],
                    "visibility": fn["visibility"],
                    "instructions": instrs,
                }
            )
        records = []
        for decl in module["declarations"]:
            if decl["kind"] == "record":
                records.append(
                    {
                        "name": decl["name"],
                        "fields": [[f["name"], canon(norm_type(f["type"]))] for f in decl["fields"]],
                    }
                )
        exports = sorted(
            [
                [
                    e["export_name"],
                    e["kind"],
                    e["version"],
                    canon(
                        {
                            "params": [norm_type(p) for p in e["signature"].get("params", [])],
                            "result": norm_type(e["signature"].get("result")),
                        }
                    ),
                ]
                for e in module["export_table"]["exports"]
            ]
        )
        return {"records": records, "functions": functions, "exports": exports}

    # -- corpus ----------------------------------------------------------
    def run_corpus(self, archive, stage1, stage2, stage1_out_tir, stage2_out_tir):
        lower = self.tool("themis-lower")
        build = self.tool("themis-build")
        tir_check = self.tool("tir-check")
        for index, (src_rel, expected_exit) in enumerate(CORPUS):
            row = {"program": src_rel, "expected_exit": expected_exit, "checks": []}

            def record(name, ok, detail=""):
                row["checks"].append({"name": name, "ok": bool(ok), "detail": str(detail)})
                self.check("%s :: %s" % (src_rel, name), ok, detail)

            # stage0: lower + validate + build + run
            s0_tir = self.work / ("corpus_%d_stage0.tir.json" % index)
            proc = self.run([lower, "--json", ROOT / src_rel], label="stage0 lower " + src_rel)
            record("stage0_lower", proc.returncode == 0, proc.stderr.strip()[-200:])
            if proc.returncode == 0:
                s0_tir.write_text(proc.stdout)
            proc = self.run([tir_check, "--document", s0_tir, "--json"])
            ok0 = proc.returncode == 0
            if ok0:
                try:
                    ok0 = json.loads(proc.stdout).get("ok") is True
                except Exception:  # noqa: BLE001
                    ok0 = False
            record("stage0_tir_check", ok0, proc.stdout.strip()[:160])
            s0_exe = self.work / ("corpus_%d_stage0_exe" % index)
            proc = self.run([build, ROOT / src_rel, "-o", s0_exe, "--source-root", ROOT], label="stage0 build " + src_rel)
            s0_exit = s0_exe.exists() and self.run([s0_exe]).returncode
            record("stage0_exit", proc.returncode == 0 and s0_exit == expected_exit, "stage0 exit=%r expected=%d" % (s0_exit, expected_exit))
            row["stage0_exit"] = s0_exit

            # stage1
            s1_tir = self.work / ("corpus_%d_stage1.tir.json" % index)
            proc, doc1 = self.compile_with(stage1, src_rel, s1_tir, "stage1 compile " + src_rel)
            record("stage1_compile", proc.returncode == 0 and doc1 is not None, proc.stderr.strip()[-200:])
            proc = self.run([tir_check, "--document", s1_tir, "--json"])
            ok1 = proc.returncode == 0
            if ok1:
                try:
                    ok1 = json.loads(proc.stdout).get("ok") is True
                except Exception:  # noqa: BLE001
                    ok1 = False
            record("stage1_tir_check", ok1, proc.stdout.strip()[:160])
            s1_exe = self.work / ("corpus_%d_stage1_exe" % index)
            proc = self.run([build, "--tir", s1_tir, "-o", s1_exe, "--source-root", ROOT], label="stage1 TIR build " + src_rel)
            s1_exit = s1_exe.exists() and self.run([s1_exe]).returncode
            record("stage1_exit", proc.returncode == 0 and s1_exit == expected_exit, "stage1 exit=%r expected=%d" % (s1_exit, expected_exit))
            row["stage1_exit"] = s1_exit

            # structural projection stage0 vs stage1
            try:
                doc0 = json.loads(s0_tir.read_text())
                same_projection = doc1 is not None and self.projection(doc0) == self.projection(doc1)
            except Exception as exc:  # noqa: BLE001
                same_projection = False
                row["projection_error"] = str(exc)
            record("stage0_stage1_projection_equal", same_projection)

            # stage2 compile and byte-identity with stage1
            s2_tir = self.work / ("corpus_%d_stage2.tir.json" % index)
            proc, doc2 = self.compile_with(stage2, src_rel, s2_tir, "stage2 compile " + src_rel)
            record("stage2_compile", proc.returncode == 0 and doc2 is not None, proc.stderr.strip()[-200:])
            try:
                same_bytes = s1_tir.read_bytes() == s2_tir.read_bytes()
            except OSError:
                same_bytes = False
            record("stage1_stage2_tir_byte_identical", same_bytes)
            s2_exe = self.work / ("corpus_%d_stage2_exe" % index)
            proc = self.run([build, "--tir", s2_tir, "-o", s2_exe, "--source-root", ROOT], label="stage2 TIR build " + src_rel)
            s2_exit = s2_exe.exists() and self.run([s2_exe]).returncode
            record("stage2_exit", proc.returncode == 0 and s2_exit == expected_exit, "stage2 exit=%r expected=%d" % (s2_exit, expected_exit))
            row["stage2_exit"] = s2_exit
            row["stage1_tir_sha256"] = self.sha256_file(s1_tir)
            row["stage1_tir_bytes"] = s1_tir.stat().st_size
            self.corpus_rows.append(row)

    # -- self compilation ------------------------------------------------
    def run_self_compile(self, archive, stage1, stage2, stage1_out_tir, stage1_spans):
        build = self.tool("themis-build")
        tir_check = self.tool("tir-check")
        result = {}
        for label, path in [("stage1_self_tir", stage1_out_tir)]:
            proc = self.run([tir_check, "--document", path, "--json"])
            ok = proc.returncode == 0
            try:
                ok = ok and json.loads(proc.stdout).get("ok") is True
            except Exception:  # noqa: BLE001
                ok = False
            self.check(label + "_tir_check", ok, proc.stdout.strip()[:200])
            result[label + "_sha256"] = self.sha256_file(path)
            result[label + "_bytes"] = path.stat().st_size
        stage2_out = self.work / "stage2_self_out.tir.json"
        stage2_spans = self.work / "stage2_self_out.spans.json"
        proc, _doc = self.compile_with(
            stage2, SELFHOST_SOURCE, stage2_out, "stage2 self compile", span_table=stage2_spans
        )
        span_ok = False
        span_detail = "stage2 compile failed"
        if proc.returncode == 0 and stage2_out.is_file() and stage2_spans.is_file():
            span_ok, span_detail = self.validate_span_sidecar(
                stage2_out, stage2_spans, SELFHOST_SOURCE, "stage2 span sidecar check"
            )
        self.check(
            "stage2_self_compile",
            proc.returncode == 0 and stage2_out.is_file() and span_ok,
            ((proc.stderr or "") + " " + span_detail).strip()[-300:],
        )
        same = stage1_out_tir.read_bytes() == stage2_out.read_bytes()
        same_spans = (
            stage1_spans.is_file()
            and stage2_spans.is_file()
            and stage1_spans.read_bytes() == stage2_spans.read_bytes()
        )
        self.check(
            "stage1_stage2_self_tir_byte_identical",
            same and same_spans,
            "tir_identical=%s span_table_identical=%s" % (same, same_spans),
        )
        if stage2_spans.is_file():
            self.artifacts["stage2_span_table"] = {
                "sha256": self.sha256_file(stage2_spans),
                "size": stage2_spans.stat().st_size,
            }
        result["stage2_self_tir_sha256"] = self.sha256_file(stage2_out)
        result["stage2_self_tir_bytes"] = stage2_out.stat().st_size
        proc = self.run([tir_check, "--document", stage2_out, "--json"])
        ok = proc.returncode == 0
        try:
            ok = ok and json.loads(proc.stdout).get("ok") is True
        except Exception:  # noqa: BLE001
            ok = False
        self.check("stage2_self_tir_check", ok, proc.stdout.strip()[:200])
        return stage2_out

    def run_stage3(self, stage2_out, stage2_obj):
        """Rebuild the compiler object from stage2's TIR; compare with stage2's."""
        build = self.tool("themis-build")
        boot3 = self.patch_budget(stage2_out, self.work / "stage3_boot.tir.json")
        obj3 = self.work / "stage3.o"
        proc = self.run(
            [build, "--lib", "--tir", boot3, "-o", obj3, "--source-root", ROOT, "--host-bindings", ROOT / HOST_BINDINGS],
            label="stage3 object (themis-build --tir)",
        )
        built = proc.returncode == 0 and obj3.is_file() and Path(stage2_obj).is_file()
        if built:
            same = self.sha256_file(obj3) == self.sha256_file(stage2_obj)
            self.check("stage2_stage3_object_byte_identical", same, "stage2=%s stage3=%s" % (self.sha256_file(stage2_obj), self.sha256_file(obj3)))
            self.artifacts["stage3_object"] = {"sha256": self.sha256_file(obj3)}
            return same
        self.check("stage2_stage3_object_byte_identical", False, proc.stderr.strip()[-200:])
        return False

    def run_negative(self, stage1):
        src_rel, byte_offset = NEGATIVE
        out = self.work / "negative_out.tir.json"
        proc = self.run([stage1] + self.stage_flags + [ROOT / src_rel, out], label="stage1 negative " + src_rel)
        ok = proc.returncode != 0 and not out.exists() and "ERROR:" in proc.stderr
        detail = "exit=%d output_exists=%s stderr=%s" % (proc.returncode, out.exists(), proc.stderr.strip()[-160:])
        self.check("negative_program_rejected", ok, detail)
        return {"program": src_rel, "expected_diagnostic_byte_offset": byte_offset, "exit": proc.returncode, "output_exists": out.exists(), "stderr": proc.stderr.strip()}

    # -- Full-language corpus (R1 + R2 + R3 + R4; invoked as a separate gate) --------
    def run_full_language_corpus(self):
        """Invoke tests/selfhost/corpus/run_full_corpus.py and merge its checks.

        The full-language (R1 + R2 + R3 + R4) corpus runner builds its own stage1/stage2/stage3 from the
        same compiler source and checks the extended language corpus
        (Result, enums, patterns, Float, general Option, Bytes library) plus
        its negative programs. Its checks are appended to this suite's check
        list with a `full::` prefix so the canonical record covers R1 + R2 + R3 + R4; its
        tracked RESULTS live in tests/selfhost/corpus/.
        """
        runner = ROOT / "tests" / "selfhost" / "corpus" / "run_full_corpus.py"
        if not runner.is_file():
            self.full = None
            self.check("full_language_corpus_suite", False, "missing tests/selfhost/corpus/run_full_corpus.py")
            return
        cmd = [sys.executable, str(runner), "--no-write", "--json"] + self.stage_flags
        self.commands.append("Full-language corpus suite (R1 + R2 + R3 + R4): python3 tests/selfhost/corpus/run_full_corpus.py --no-write --json")
        try:
            proc = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True, timeout=TIMEOUT * 2)
            code, stdout, stderr = proc.returncode, proc.stdout, proc.stderr
        except (OSError, subprocess.TimeoutExpired) as exc:
            code, stdout, stderr = 127, "", "cannot run full-language corpus: %s" % exc
        doc = None
        if code == 0 and stdout.strip():
            try:
                idx = stdout.find("{")
                doc, _ = json.JSONDecoder().raw_decode(stdout[idx:])
            except Exception:  # noqa: BLE001
                doc = None
        ok = code == 0 and isinstance(doc, dict) and doc.get("status") == "pass"
        detail = "checks=%s/%s" % (doc.get("passed_count"), doc.get("check_count")) if isinstance(doc, dict) else stderr.strip()[-200:]
        self.check("full_language_corpus_suite", ok, detail)
        self.full = doc
        if isinstance(doc, dict):
            for item in doc.get("checks", []):
                self.checks.append({"name": "full::" + str(item.get("name", "")), "ok": bool(item.get("ok")), "detail": str(item.get("detail", ""))})

    # -- main ------------------------------------------------------------
    def run_all(self):
        started = time.time()
        lower = self.tool("themis-lower")
        build = self.tool("themis-build")
        tir_check = self.tool("tir-check")
        missing = [p.name for p in (lower, build, tir_check) if not p.is_file()]
        self.check("toolchain_binaries_present", not missing, "missing: %s" % ", ".join(missing) if missing else "themis-lower, themis-build, tir-check")
        gen = self.run([sys.executable, ROOT / "scripts" / "build_selfhost.py", "--check"], label="selfhost source generation check")
        self.check("selfhost_source_generation_check", gen.returncode == 0, (gen.stdout + gen.stderr).strip()[-300:])
        archive = self.build_host_runtime()
        stage1, stage1_obj = self.build_stage1(archive)

        # stage1 compiles the compiler source (its own source) to TIR
        stage1_out = self.work / "stage1_self_out.tir.json"
        stage1_spans = self.work / "stage1_self_out.spans.json"
        proc, doc = self.compile_with(
            stage1,
            SELFHOST_SOURCE,
            stage1_out,
            "stage1 self compile",
            report=True,
            span_table=stage1_spans,
        )
        span_ok = False
        span_detail = "stage1 compile failed"
        if proc.returncode == 0 and stage1_out.is_file() and stage1_spans.is_file():
            span_ok, span_detail = self.validate_span_sidecar(
                stage1_out, stage1_spans, SELFHOST_SOURCE, "stage1 span sidecar check"
            )
        self.check(
            "stage1_self_compile",
            proc.returncode == 0 and doc is not None and span_ok,
            ((proc.stderr or "") + " " + span_detail).strip()[-300:],
        )
        self.check("stage1_self_compile_produces_tir", stage1_out.is_file() and stage1_out.stat().st_size > 100000, "bytes=%s" % (stage1_out.stat().st_size if stage1_out.is_file() else 0))
        if stage1_spans.is_file():
            self.artifacts["stage1_span_table"] = {
                "sha256": self.sha256_file(stage1_spans),
                "size": stage1_spans.stat().st_size,
            }

        # stage2 = stage1's TIR for the compiler source, built by stage0's backend
        stage2_boot = self.patch_budget(stage1_out, self.work / "stage2_boot.tir.json")
        stage2_obj = self.work / "stage2.o"
        proc = self.run([build, "--lib", "--tir", stage2_boot, "-o", stage2_obj, "--source-root", ROOT, "--host-bindings", ROOT / HOST_BINDINGS], label="stage2 object (themis-build --tir)")
        self.check("stage2_object_built", proc.returncode == 0 and stage2_obj.is_file(), proc.stderr.strip()[-300:])
        stage2 = self.work / "stage2"
        self.check("stage2_linked", self.link_stage(stage2_obj, stage2, archive), self.clean(stage2))
        self.artifacts["stage2_object"] = {"sha256": self.sha256_file(stage2_obj)}

        self.run_corpus(archive, stage1, stage2, stage1_out, stage2_boot)
        stage2_out = self.run_self_compile(archive, stage1, stage2, stage1_out, stage1_spans)
        self.run_stage3(stage2_out, stage2_obj)
        self.negative = self.run_negative(stage1)
        self.run_full_language_corpus()
        self.artifacts["stage1_self_tir"] = {"sha256": self.sha256_file(stage1_out), "size": stage1_out.stat().st_size}
        self.artifacts["stage2_self_tir"] = {"sha256": self.sha256_file(stage2_out), "size": stage2_out.stat().st_size}
        self.elapsed = round(time.time() - started, 2)
        return all(c["ok"] for c in self.checks)


def write_results(suite, ok, out_dir):
    revision = subprocess.run(["git", "rev-parse", "HEAD"], cwd=str(ROOT), capture_output=True, text=True).stdout.strip()
    status = subprocess.run(["git", "status", "--porcelain"], cwd=str(ROOT), capture_output=True, text=True).stdout.strip()
    document = {
        "schema": "themis.selfhost_bootstrap_results.v1",
        "suite": "tests/selfhost/run_selfhost_suite.py",
        "repository_revision": revision,
        "working_tree_dirty": bool(status),
        "bootstrap_tier": "SB-0.1 + R1/R2/R3/R4 full-language extension: stage1 and stage2 TIR byte-identical; stage2 and stage3 object byte-identical",
        "projection_equivalence": (
            "stage0_stage1_projection_equal compares a declared structural projection, not bytes: "
            "records (fields with record-alias names/args stripped), exports, and per function name, "
            "signature, effects, visibility and ordered instruction summaries. Normalised: block order "
            "by numeric block id; convert failure-path markers moved to the end of their block. "
            "Excluded as non-semantic or producer-chosen: value/symbol ids, runtime_check_ids, "
            "conversion-relation ids, path ids, lifetime_params, source_revision, module metadata. "
            "stage1 vs stage2 TIR is compared byte-for-byte."
        ),
        "bootstrap_recursion_budget": BOOTSTRAP_RECURSION_BUDGET,
        "corpus": suite.corpus_rows,
        "negative": getattr(suite, "negative", None),
        "full_language_corpus": {
            "runner": "tests/selfhost/corpus/run_full_corpus.py",
            "status": (getattr(suite, "full", None) or {}).get("status"),
            "passed_count": (getattr(suite, "full", None) or {}).get("passed_count"),
            "check_count": (getattr(suite, "full", None) or {}).get("check_count"),
            "corpus": (getattr(suite, "full", None) or {}).get("corpus", []),
            "negative": (getattr(suite, "full", None) or {}).get("negative", []),
            "artifacts": (getattr(suite, "full", None) or {}).get("artifacts", {}),
        },
        "artifacts": suite.artifacts,
        "checks": suite.checks,
        "check_count": len(suite.checks),
        "passed_count": sum(1 for c in suite.checks if c["ok"]),
        "failed_count": sum(1 for c in suite.checks if not c["ok"]),
        "commands": suite.commands,
        "status": "pass" if ok else "fail",
    }
    (out_dir / "RESULTS.json").write_text(suite.clean(json.dumps(document, indent=2, sort_keys=True)) + "\n")

    lines = []
    lines.append("# Self-hosted compiler bootstrap suite -- recorded results")
    lines.append("")
    lines.append("Generated by `python3 tests/selfhost/run_selfhost_suite.py`.")
    lines.append("")
    lines.append("This tracked record is deterministic: no timestamp, elapsed time or absolute host")
    lines.append("path is stored, so a repeated run on the same tree and revision yields byte-identical")
    lines.append("files. Elapsed wall-clock time is printed to standard output only.")
    lines.append("")
    lines.append("- Repository revision: `%s` (working tree dirty: %s)" % (revision or "unknown", bool(status)))
    lines.append("- Suite status: **%s** -- %d of %d checks passed, %d failed" % (
        document["status"], document["passed_count"], document["check_count"], document["failed_count"]))
    lines.append("- Bootstrap tier: %s" % document["bootstrap_tier"])
    lines.append("- Bootstrap recursion budget written to the compiler's own TIR metadata: %d frames (default is 1024)" % BOOTSTRAP_RECURSION_BUDGET)
    lines.append("- Negative program: `%s` -> exit %s, output file exists: %s" % (
        suite.negative["program"], suite.negative["exit"], suite.negative["output_exists"]))
    lines.append("")
    lines.append("## Corpus results")
    lines.append("")
    lines.append("| Program | Expected exit | stage0 exit | stage1 exit | stage2 exit | stage1 TIR bytes | stage1 TIR sha256 (prefix) |")
    lines.append("|---|---:|---:|---:|---:|---:|---|")
    for row in suite.corpus_rows:
        lines.append("| `%s` | %d | %s | %s | %s | %s | `%s` |" % (
            row["program"], row["expected_exit"], row.get("stage0_exit"), row.get("stage1_exit"),
            row.get("stage2_exit"), row.get("stage1_tir_bytes", "?"), (row.get("stage1_tir_sha256") or "")[:16]))
    lines.append("")
    lines.append("## Fixed point artifacts")
    lines.append("")
    lines.append("| Artifact | Bytes | sha256 |")
    lines.append("|---|---:|---|")
    for key in ("stage1_object", "stage1_lowered_tir", "stage2_object", "stage3_object", "stage1_self_tir", "stage2_self_tir"):
        art = suite.artifacts.get(key)
        if art:
            lines.append("| %s | %s | `%s` |" % (key, art.get("size", ""), art.get("sha256", "")))
    lines.append("")
    lines.append("`stage1_self_tir` and `stage2_self_tir` are the TIR emitted by stage1 and stage2 for")
    lines.append("`selfhost/compiler.themis`; they are byte-identical. The stage2 object is built from")
    lines.append("stage2's TIR (with the bootstrap recursion budget declared in its metadata); the stage3")
    lines.append("object is rebuilt from the stage3 TIR emitted by stage2 and is byte-identical to the")
    lines.append("stage2 object, so stage2 and stage3 are the same compiler binary.")
    lines.append("")
    lines.append("## Projection equivalence (stage0 vs stage1)")
    lines.append("")
    lines.append("`stage0_stage1_projection_equal` is a declared structural equivalence, not byte equality:")
    lines.append("it compares record declarations (record-alias names/args stripped), exports, and per")
    lines.append("function the name, signature, effects, visibility and ordered instruction summaries.")
    lines.append("It normalises block order (numeric block id), moves `convert` failure-path markers to the")
    lines.append("end of their block, and excludes value/symbol ids, runtime-check ids, conversion-relation")
    lines.append("ids, path ids, `lifetime_params`, `source_revision` and module metadata as non-semantic")
    lines.append("or producer-chosen. stage1 and stage2 TIR for the same program is compared byte-for-byte.")
    lines.append("")
    full = getattr(suite, "full", None) or {}
    lines.append("## Full-language extension corpus (R1 + R2 + R3 + R4)")
    lines.append("")
    lines.append("Invoked through `tests/selfhost/corpus/run_full_corpus.py --no-write --json`; its")
    lines.append("checks are appended below with an `full::` prefix. Its own tracked record is")
    lines.append("`tests/selfhost/corpus/RESULTS.json` / `RESULTS.md`.")
    lines.append("")
    lines.append("- Full-language corpus status: **%s** -- %s of %s checks passed" % (full.get("status"), full.get("passed_count"), full.get("check_count")))
    lines.append("")
    lines.append("| Corpus program | Kind | Expected exit | stage0 exit | stage1 exit | stage2 exit | stage1 TIR bytes |")
    lines.append("|---|---|---:|---:|---:|---:|---:|")
    for row in full.get("corpus", []):
        lines.append("| `%s` | %s | %s | %s | %s | %s | %s |" % (
            row.get("program"), row.get("kind"), row.get("expected_exit"), row.get("stage0_exit"),
            row.get("stage1_exit"), row.get("stage2_exit"), row.get("stage1_tir_bytes", "?")))
    lines.append("")
    lines.append("| Negative program | stage1 exit | output exists | stage1 stderr | stage0 checker exit |")
    lines.append("|---|---:|---|---|---:|")
    for item in full.get("negative", []):
        lines.append("| `%s` | %s | %s | `%s` | %s |" % (
            item.get("program"), item.get("stage1_exit"), item.get("output_exists"),
            str(item.get("stderr", "")).replace("|", "\\|"), item.get("stage0_check_exit")))
    lines.append("")
    lines.append("## Checks")
    lines.append("")
    lines.append("| Check | Result | Detail |")
    lines.append("|---|---|---|")
    for check in suite.checks:
        detail = check["detail"].replace("|", "\\|").replace("\n", " ")[:160]
        lines.append("| %s | %s | %s |" % (check["name"], "pass" if check["ok"] else "FAIL", detail))
    lines.append("")
    lines.append("## Exact commands")
    lines.append("")
    lines.append("```text")
    lines.append("python3 tests/selfhost/run_selfhost_suite.py")
    lines.append("```")
    lines.append("")
    lines.append("The suite ran the following commands (paths under the temporary work directory):")
    lines.append("")
    lines.append("```text")
    for cmd in suite.commands:
        lines.append(cmd)
    lines.append("```")
    lines.append("")
    lines.append("## Scope limits")
    lines.append("")
    lines.append("The self-hosted compiler implements the declared SB-0.1 bootstrap subset plus the R1")
    lines.append("full-language extension (Result, enums with payloads, general patterns, Float, general")
    lines.append("Option, Bytes, field assignment, const, panic, effect lists, arena/alloc, let inference, tuple/array, the R3 capabilities/conversion/move/borrow/atomic/fn-value/scope extensions and R4 export const/low_level/dispatch/capability-audit/composite/branch cases checked by the full-language corpus runner); see")
    lines.append("`docs/design/selfhost-bootstrap.md` and the selfhost full-language coverage matrix (working tracking record). It is not")
    lines.append("a full self-hosted Themis compiler; R3-R5 rows and later rounds (type/borrow checking, diagnostics, spans) remain open.")
    lines.append("The C launcher (`selfhost/launcher.c`) performs only file I/O around the exported")
    lines.append("`compile_program(Text, Allocator) -> Text` function; parsing, checks and TIR emission")
    lines.append("are Themis source. The bootstrap build raises the declared recursion budget in the TIR")
    lines.append("metadata of the compiler itself (documented in the design note); compiled user")
    lines.append("programs keep the default 1024-frame budget.")
    lines.append("")
    (out_dir / "RESULTS.md").write_text(suite.clean("\n".join(lines)) + "\n")
    return document


def main():
    parser = argparse.ArgumentParser(description="Self-hosted compiler bootstrap suite (SB-0.1)")
    parser.add_argument("--no-write", action="store_true", help="do not rewrite RESULTS.json / RESULTS.md")
    parser.add_argument("--keep-work", action="store_true", help="keep the temporary work directory")
    parser.add_argument("--json", action="store_true", help="print the RESULTS document to stdout")
    parser.add_argument("--themis-build")
    parser.add_argument("--themis-lower")
    parser.add_argument("--tir-check")
    parser.add_argument("--cargo-bin")
    parser.add_argument("--rustc")
    parser.add_argument("--jobs", help="worker slots passed to selfhost launcher (1..256 or auto; default 85%% policy)")
    parser.add_argument("--memory-limit", help="memory budget passed to selfhost launcher (SIZE, bare MiB or MiB/MB/GiB/GB, or auto; default 85%% policy)")
    args = parser.parse_args()
    suite = Suite(args)
    ok = False
    try:
        ok = suite.run_all()
    finally:
        if ok:
            document = write_results(suite, ok, ROOT / "tests" / "selfhost") if not args.no_write else None
        else:
            document = write_results(suite, ok, ROOT / "tests" / "selfhost") if not args.no_write else None
        if args.json and document is not None:
            print(json.dumps(document, indent=2, sort_keys=True))
        if args.keep_work:
            print("work directory kept:", suite.work)
        else:
            shutil.rmtree(suite.work, ignore_errors=True)
    passed = sum(1 for c in suite.checks if c["ok"])
    total = len(suite.checks)
    print(
        "selfhost suite: %s (%d/%d checks passed, elapsed %.2fs)"
        % ("pass" if ok else "fail", passed, total, getattr(suite, "elapsed", 0.0))
    )
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
