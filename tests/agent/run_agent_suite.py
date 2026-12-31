#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Independent contract suite for the Themis agent API v1 (THEMIS-AGENT-001).

Drives the released `themis-agent` binary through its public CLI
(`--request FILE`, `--request -` and `--ndjson`, with `--source-root DIR`)
and checks the envelope, every one of the seventeen operations, the error
code enumeration, the authority negative list N-01 to N-07 of section 6.1,
the typed patch contract, the semantic/textual diff partition, the TIR
validate-and-canonicalize contract and determinism.

The suite reads the live schema `spec/agent/themis-agent-api.schema.json`
to derive the closed result key sets and the closed enums, reads the live
TIR fixture `spec/tir/fixtures/TIR-01.json` as the canonical TIR input, and
never modifies compiler sources, specs or fixtures.

Run from any directory:

    python3 tests/agent/run_agent_suite.py

ASCII only, Python standard library only. Writes deterministic RESULTS.json
and RESULTS.md next to this script (no timestamps, no absolute paths).
"""

from __future__ import annotations

import hashlib
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
COMPILER_DIR = ROOT / "compiler"
BIN = COMPILER_DIR / "target" / "release" / "themis-agent"
SCHEMA_PATH = ROOT / "spec" / "agent" / "themis-agent-api.schema.json"
TIR_FIXTURE = ROOT / "spec" / "tir" / "fixtures" / "TIR-01.json"
RESULTS_JSON = HERE / "RESULTS.json"
RESULTS_MD = HERE / "RESULTS.md"

SOURCE = (
    'module m id "themis.demo.core" generation 1 aliasing tree_borrows do\n'
    "  fn helper (x: Int) -> Int effects none do\n"
    "    ret x\n"
    "  end\n"
    "  fn main () -> Int effects none do\n"
    "    ret helper(1)\n"
    "  end\n"
    "end\n"
)
MAIN_ID = "themis.demo.core/fn#1"
HELPER_ID = "themis.demo.core/fn#0"

BAD_SOURCE = (
    'module m id "m" generation 1 aliasing tree_borrows do\n'
    "  fn f () -> Int effects none\n"
    "    ret 1\n"
    "  end\n"
    "end\n"
)
CAP_SOURCE = (
    'module m id "themis.cap.core" generation 1 aliasing tree_borrows do\n'
    "  capability fs filesystem\n"
    "  grant fs at boundary main\n"
    "  fn keep (c: capability fs) -> capability fs effects filesystem do\n"
    "    ret c\n"
    "  end\n"
    "end\n"
)
REGION_SOURCE = (
    'module m id "themis.reg.core" generation 1 aliasing tree_borrows do\n'
    "  fn one [region a] (x: borrow a Int) -> borrow a Int effects none do\n"
    "    ret x\n"
    "  end\n"
    "end\n"
)
MOVE_SOURCE = (
    'module m id "themis.move.core" generation 1 aliasing tree_borrows do\n'
    "  fn sink (move t: linear Int) -> linear Int effects none do\n"
    "    ret t\n"
    "  end\n"
    "end\n"
)
TYPES_SOURCE = (
    'module m id "themis.types.core" generation 1 aliasing tree_borrows do\n'
    "  record pt { x: Int, y: Int }\n"
    "  enum Color { Red, Blue }\n"
    "  const k: Int = 1 budget 10\n"
    "  fn take (p: pt) -> Int effects none do\n"
    "    ret p.x\n"
    "  end\n"
    "end\n"
)
WORD_SOURCE = SOURCE.replace("fn helper (x: Int)", "fn helper (x:  Int)")
SEMANTIC_SOURCE = SOURCE.replace("ret x", "ret 42")
RETYPE_SOURCE = SOURCE.replace("fn helper (x: Int)", "fn helper (x: Bool)")
PATCH_SOURCE = SOURCE.replace("fn main ()", "fn entry ()")
SPAN_PATCH_SOURCE = SOURCE.replace("ret x", "ret 9")
FAIL_PATCH_SOURCE = SOURCE.replace("ret x", "ret true")

ERROR_CODES = [
    "AGENT-ERR-SCHEMA",
    "AGENT-ERR-UNKNOWN-OP",
    "AGENT-ERR-UNAUTHORIZED",
    "AGENT-ERR-INVALID-PATCH",
    "AGENT-ERR-NON-CANONICAL-TIR",
    "AGENT-ERR-NOT-FOUND",
    "AGENT-ERR-UNSUPPORTED",
    "AGENT-ERR-INTERNAL",
    "AGENT-ERR-TIMEOUT",
]
RESPONSE_OK_KEYS = [
    "canonicalization_version",
    "ok",
    "op",
    "record_kind",
    "request_id",
    "result",
    "schema_version",
]
RESPONSE_ERR_KEYS = [
    "canonicalization_version",
    "error",
    "ok",
    "op",
    "record_kind",
    "request_id",
    "schema_version",
]
DIAG_KEYS = [
    "schema_version",
    "code",
    "severity",
    "category",
    "span",
    "subject",
    "expected",
    "actual",
    "constraints",
    "related",
    "remediation",
    "rendered",
]
SPAN_KEYS = [
    "file",
    "start_byte",
    "end_byte",
    "start_line",
    "start_col",
    "end_line",
    "end_col",
]
DIGEST_KEYS = ["canonicalization_version", "hash_algorithm", "digest"]
GRADES = ["MachineApplicable", "MaybeIncorrect", "HasPlaceholders", "Unspecified"]
SEMANTIC_KINDS = [
    "observable_semantic_change",
    "contract_change",
    "capability_effect_change",
    "resource_behavior_change",
    "assurance_status_change",
    "test_evidence_change",
]
TEXTUAL_KINDS = [
    "textual_source_change",
    "tir_structural_change",
    "wording_only_change",
]
FACT_KEYS = [
    "symbols",
    "signatures",
    "types",
    "effects",
    "capabilities",
    "ownership_lifetimes",
]


def sha256_hex(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def jcs(value) -> str:
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False)


def revision(source: str) -> str:
    return "sha256:" + sha256_hex(source.encode("utf-8"))


def find_cargo() -> str:
    found = shutil.which("cargo")
    if found:
        return found
    home = Path.home() / ".cargo" / "bin" / "cargo"
    if home.exists():
        return str(home)
    return "cargo"


def build_binary() -> None:
    manifest = COMPILER_DIR / "Cargo.toml"
    cmd = [
        find_cargo(),
        "build",
        "--release",
        "--manifest-path",
        str(manifest),
        "-p",
        "themis-agent",
    ]
    proc = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True)
    if proc.returncode != 0:
        sys.stdout.write(proc.stdout)
        sys.stderr.write(proc.stderr)
        raise SystemExit("FAIL: cargo build -p themis-agent failed (rc=%d)" % proc.returncode)
    if not BIN.exists():
        raise SystemExit("FAIL: missing release binary %s" % BIN)


def load_schema() -> dict:
    schema = json.loads(SCHEMA_PATH.read_text(encoding="utf-8"))
    defs = schema.get("$defs", {})
    result_keys = {}
    for name, definition in defs.items():
        if not name.startswith("response_"):
            continue
        parts = definition.get("allOf", [])
        if len(parts) < 2:
            continue
        result = parts[1].get("properties", {}).get("result")
        if isinstance(result, dict) and "required" in result:
            result_keys[name[len("response_"):]] = list(result["required"])
    return {
        "defs": defs,
        "result_keys": result_keys,
        "domains": defs["assurance_domain"]["enum"],
        "statuses": defs["assurance_status"]["enum"],
        "error_code": defs["error_code"]["enum"] if "enum" in defs["error_code"] else ERROR_CODES,
    }


class Ctx:
    def __init__(self, root_dir: Path, tmp_dir: Path, schema: dict):
        self.root_dir = root_dir
        self.tmp_dir = tmp_dir
        self.schema = schema
        self.checks: list[tuple[str, bool]] = []
        self.rev = {}
        for name, text in {
            "main": SOURCE,
            "bad": BAD_SOURCE,
            "cap": CAP_SOURCE,
            "region": REGION_SOURCE,
            "move": MOVE_SOURCE,
            "types": TYPES_SOURCE,
            "word": WORD_SOURCE,
            "semantic": SEMANTIC_SOURCE,
            "retype": RETYPE_SOURCE,
            "patch": PATCH_SOURCE,
            "span_patch": SPAN_PATCH_SOURCE,
            "fail_patch": FAIL_PATCH_SOURCE,
        }.items():
            (root_dir / (name + ".themis")).write_text(text, encoding="utf-8")
            self.rev[name] = revision(text)
        self.tir_obj = json.loads(TIR_FIXTURE.read_text(encoding="utf-8"))
        self.tir_raw = jcs(self.tir_obj)
        self.counter = 0

    # -- check helpers -----------------------------------------------------
    def chk(self, condition: bool, label: str) -> bool:
        self.checks.append((label, bool(condition)))
        return bool(condition)

    def eq(self, actual, expected, label: str) -> bool:
        try:
            shown = json.dumps(actual)
        except TypeError:
            shown = repr(actual)
        return self.chk(actual == expected, "%s [%s]" % (label, shown))

    # -- process helpers ---------------------------------------------------
    def _run(self, cmd: list[str], stdin: bytes | None = None) -> tuple[int, bytes, str]:
        proc = subprocess.run(cmd, input=stdin, capture_output=True)
        return proc.returncode, proc.stdout, proc.stderr.decode("utf-8", errors="replace")

    def invoke(self, body: bytes) -> tuple[int, bytes, str]:
        self.counter += 1
        path = self.tmp_dir / ("request-%03d.json" % self.counter)
        path.write_bytes(body)
        return self._run(
            [str(BIN), "--request", str(path), "--source-root", str(self.root_dir)]
        )

    def invoke_stdin(self, body: bytes) -> tuple[int, bytes, str]:
        return self._run(
            [str(BIN), "--request", "-", "--source-root", str(self.root_dir)], body
        )

    def invoke_ndjson(self, body: bytes) -> tuple[int, bytes, str]:
        return self._run(
            [str(BIN), "--ndjson", "--source-root", str(self.root_dir)], body
        )

    def write_source(self, name: str, text: str) -> str:
        (self.root_dir / (name + ".themis")).write_text(text, encoding="utf-8")
        return revision(text)

    # -- request builders --------------------------------------------------
    def req(self, rid: str, op: str, params: dict) -> bytes:
        body = {
            "record_kind": "themis.agent_request.v1",
            "schema_version": "1.0",
            "canonicalization_version": "jcs-rfc8785-1",
            "request_id": rid,
            "op": op,
            "parameters": params,
        }
        return jcs(body).encode("utf-8")

    def req_raw(self, rid: str, op: str, params_raw: str) -> bytes:
        text = (
            '{"record_kind":"themis.agent_request.v1","schema_version":"1.0",'
            '"canonicalization_version":"jcs-rfc8785-1","request_id":%s,'
            '"op":%s,"parameters":%s}'
            % (json.dumps(rid), json.dumps(op), params_raw)
        )
        return text.encode("utf-8")

    def call(self, rid: str, op: str, params: dict) -> tuple[int, bytes, str, dict | None]:
        rc, out, err = self.invoke(self.req(rid, op, params))
        try:
            value = json.loads(out.decode("utf-8"))
        except Exception:
            value = None
        return rc, out, err, value

    def call_tir(self, rid: str, op: str, tir_raw: str, extra: str = "") -> tuple[int, bytes, dict | None]:
        params = '"tir":%s,"source_revision":%s%s' % (
            tir_raw,
            json.dumps(self.rev["main"]),
            extra,
        )
        rc, out, err = self.invoke(self.req_raw(rid, op, "{" + params + "}"))
        try:
            value = json.loads(out.decode("utf-8"))
        except Exception:
            value = None
        return rc, out, value

    # -- response shape helpers --------------------------------------------
    def envelope(self, resp: dict | None, rid: str, op: str, ok: bool) -> bool:
        if not isinstance(resp, dict):
            return self.chk(False, "response is a JSON object")
        good = True
        good &= self.eq(resp.get("record_kind"), "themis.agent_response.v1", "record_kind")
        good &= self.eq(resp.get("schema_version"), "1.0", "schema_version 1.0")
        good &= self.eq(
            resp.get("canonicalization_version"), "jcs-rfc8785-1", "canonicalization_version"
        )
        good &= self.eq(resp.get("request_id"), rid, "request_id echo")
        good &= self.eq(resp.get("op"), op, "op echo")
        good &= self.eq(resp.get("ok"), ok, "ok value")
        keys = sorted(resp.keys())
        expected = RESPONSE_OK_KEYS if ok else RESPONSE_ERR_KEYS
        good &= self.eq(keys, expected, "closed response member set")
        if ok and op in self.schema["result_keys"]:
            result = resp.get("result")
            if isinstance(result, dict):
                good &= self.eq(
                    sorted(result.keys()),
                    sorted(self.schema["result_keys"][op]),
                    "closed result key set for %s" % op,
                )
            else:
                good &= self.chk(False, "result is an object")
        return bool(good)

    def error(self, resp: dict | None, code: str) -> dict:
        err = resp.get("error") if isinstance(resp, dict) else None
        if not isinstance(err, dict):
            self.chk(False, "error object present")
            return {}
        self.eq(sorted(err.keys()), ["code", "details", "message"], "error closed keys")
        self.eq(err.get("code"), code, "error code")
        self.chk(isinstance(err.get("message"), str) and len(err.get("message", "")) > 0, "error message non-empty")
        self.chk(err.get("details") is None or isinstance(err.get("details"), dict), "error details object or null")
        self.chk(err.get("code") in self.schema["error_code"], "error code in closed enum")
        text = json.dumps(resp)
        self.chk("/Users/" not in text, "no host path in response")
        self.chk("module m id" not in text, "no source text in error response")
        return err

    def span_shape(self, span, label: str) -> bool:
        if not isinstance(span, dict):
            return self.chk(False, label + " span object")
        ok = self.eq(sorted(span.keys()), sorted(SPAN_KEYS), label + " span keys")
        ok &= self.chk(isinstance(span.get("file"), str) and len(span.get("file")) > 0, label + " span file")
        for key in ["start_byte", "end_byte", "start_line", "start_col", "end_line", "end_col"]:
            ok &= self.chk(isinstance(span.get(key), int), "%s span %s int" % (label, key))
        return ok

    def diagnostic_shape(self, diag, label: str) -> bool:
        if not isinstance(diag, dict):
            return self.chk(False, label + " diagnostic object")
        ok = self.eq(sorted(diag.keys()), sorted(DIAG_KEYS), label + " diagnostic keys")
        ok &= self.eq(diag.get("schema_version"), "1.2", label + " diagnostic schema 1.2")
        ok &= self.chk(isinstance(diag.get("code"), str) and diag["code"].startswith(("SYN-", "TYP-", "OWN-", "EFF-", "CAP-", "REG-", "SCO-", "BOR-", "CON-", "BUD-", "TIR-", "GEN-", "ERR-", "MOD-", "COH-", "MEM-", "RES-", "IO-", "SEC-", "PKG-", "CON-", "LNK-", "RUN-", "VER-", "TRN-", "LSP-", "DLG-", "VAR-", "PAR-", "LEX-", "AST-", "SEM-", "VAL-", "CHK-", "MAN-", "OPT-", "VM-", "BYT-", "OPT-", "LLV-", "LNK-", "ENG-", "MAT-", "CTX-", "MOD-", "QAN-", "TST-", "EVD-", "POL-", "GOV-", "REV-", "TRP-", "TCT-", "BEN-", "AGT-")), label + " diagnostic code shape")
        ok &= self.chk(diag.get("severity") in ["error", "warning", "info", "hint"], label + " diagnostic severity")
        ok &= self.chk(isinstance(diag.get("category"), str) and len(diag["category"]) > 0, label + " category")
        ok &= self.span_shape(diag.get("span"), label + " diagnostic")
        ok &= self.chk(diag.get("subject") is None or isinstance(diag.get("subject"), str), label + " subject")
        ok &= self.chk(isinstance(diag.get("expected"), list), label + " expected list")
        ok &= self.chk(isinstance(diag.get("constraints"), list), label + " constraints list")
        ok &= self.chk(isinstance(diag.get("related"), list), label + " related list")
        ok &= self.chk(isinstance(diag.get("rendered"), str), label + " rendered string")
        rem = diag.get("remediation")
        if rem is None:
            ok &= self.chk(True, label + " remediation null")
        elif isinstance(rem, dict):
            ok &= self.eq(sorted(rem.keys()), ["applicability", "replacement", "span"], label + " remediation keys")
            ok &= self.chk(rem.get("applicability") in GRADES, label + " remediation grade closed")
            rspan = rem.get("span")
            ok &= self.chk(isinstance(rspan, dict) and rspan.get("file") is None, label + " remediation span.file null")
        else:
            ok &= self.chk(False, label + " remediation null or object")
        return ok

    def digest_record(self, value, label: str, canon: str = "jcs-rfc8785-1") -> bool:
        if not isinstance(value, dict):
            return self.chk(False, label + " digest record object")
        ok = self.eq(sorted(value.keys()), sorted(DIGEST_KEYS), label + " digest record keys")
        ok &= self.eq(value.get("canonicalization_version"), canon, label + " digest canonicalization")
        ok &= self.eq(value.get("hash_algorithm"), "sha-256", label + " digest algorithm")
        digest = value.get("digest")
        ok &= self.chk(
            isinstance(digest, str)
            and len(digest) == 64
            and all(ch in "0123456789abcdef" for ch in digest),
            label + " digest 64 lowercase hex",
        )
        return ok


# ---------------------------------------------------------------------------
# Cases
# ---------------------------------------------------------------------------

CASES = []


def case(cid: str, title: str, spec: str, fn):
    CASES.append({"id": cid, "title": title, "spec": spec, "fn": fn})


def c_parse_valid(ctx: Ctx):
    rc, out, err, resp = ctx.call("req-ag01", "parse_validate", {"source": SOURCE})
    ctx.eq(rc, 0, "exit code 0")
    ctx.eq(err, "", "stderr empty")
    ctx.envelope(resp, "req-ag01", "parse_validate", True)
    res = resp["result"]
    ctx.eq(res.get("valid"), True, "valid true")
    ctx.eq(res.get("source_revision"), ctx.rev["main"], "source_revision sha256 of source")
    ctx.chk(ctx.rev["main"].startswith("sha256:") and len(ctx.rev["main"]) == 71, "revision scheme shape")
    ctx.chk(isinstance(res.get("canonical_source"), str) and "module m id" in res["canonical_source"], "canonical_source non-null")
    ctx.eq(res.get("diagnostics"), [], "diagnostics empty")


def c_parse_invalid(ctx: Ctx):
    rc, out, err, resp = ctx.call("req-ag02", "parse_validate", {"source": BAD_SOURCE})
    ctx.eq(rc, 0, "exit code 0 for ok=true subject failure")
    ctx.envelope(resp, "req-ag02", "parse_validate", True)
    res = resp["result"]
    ctx.eq(res.get("valid"), False, "valid false")
    ctx.eq(res.get("canonical_source"), None, "canonical_source null")
    ctx.eq(res.get("source_revision"), ctx.rev["bad"], "source_revision echo")
    diags = res.get("diagnostics")
    ctx.chk(isinstance(diags, list) and len(diags) > 0, "diagnostics non-empty")
    for diag in diags or []:
        ctx.diagnostic_shape(diag, "parse invalid")
        ctx.eq(diag.get("severity"), "error", "diagnostic severity error")


def c_parse_remediation(ctx: Ctx):
    rc, out, err, resp = ctx.call("req-ag03", "parse_validate", {"source": BAD_SOURCE})
    ctx.envelope(resp, "req-ag03", "parse_validate", True)
    diags = resp["result"]["diagnostics"]
    with_rem = [d for d in diags if isinstance(d.get("remediation"), dict)]
    ctx.chk(len(with_rem) > 0, "at least one diagnostic carries a remediation")
    for diag in with_rem:
        rem = diag["remediation"]
        ctx.eq(sorted(rem.keys()), ["applicability", "replacement", "span"], "remediation keys")
        ctx.chk(rem["applicability"] in GRADES, "remediation applicability in four grades")
        ctx.eq(rem["span"].get("file"), None, "remediation span.file null projection")
        ctx.eq(sorted(rem["span"].keys()), ["end_byte", "file", "start_byte"], "remediation span keys")


def c_query_symbols(ctx: Ctx):
    rc, out, err, resp = ctx.call(
        "req-ag04", "query_symbols", {"source_revision": ctx.rev["main"], "module": None}
    )
    ctx.eq(rc, 0, "exit code 0")
    ctx.envelope(resp, "req-ag04", "query_symbols", True)
    res = resp["result"]
    ctx.eq(res.get("source_revision"), ctx.rev["main"], "source_revision echo")
    symbols = res.get("symbols")
    ctx.chk(isinstance(symbols, list) and len(symbols) > 0, "symbols non-empty")
    ids = [s.get("symbol_id") for s in symbols]
    ctx.eq(ids, sorted(ids), "symbol list sorted by symbol_id")
    ctx.eq(len(ids), len(set(ids)), "no duplicate symbol_id")
    for sym in symbols:
        ctx.eq(sorted(sym.keys()), ["kind", "name", "signature", "span", "symbol_id"], "symbol entry keys")
        ctx.span_shape(sym.get("span"), "symbol")
    helper = [s for s in symbols if s.get("name") == "helper"]
    ctx.chk(len(helper) == 1, "helper symbol present")
    if helper:
        ctx.eq(helper[0].get("symbol_id"), HELPER_ID, "helper symbol_id stable")
        ctx.eq(helper[0].get("kind"), "function", "helper kind function")
    rc, out, err, filtered = ctx.call(
        "req-ag04f",
        "query_symbols",
        {"source_revision": ctx.rev["main"], "module": "themis.demo.core/fn"},
    )
    ctx.envelope(filtered, "req-ag04f", "query_symbols", True)
    ctx.eq(len(filtered["result"]["symbols"]), 2, "module filter returns two functions")


def c_query_symbols_not_found(ctx: Ctx):
    missing = "sha256:" + "0" * 64
    rc, out, err, resp = ctx.call(
        "req-ag05", "query_symbols", {"source_revision": missing, "module": None}
    )
    ctx.eq(rc, 1, "exit code 1 for error response")
    ctx.envelope(resp, "req-ag05", "query_symbols", False)
    e = ctx.error(resp, "AGENT-ERR-NOT-FOUND")
    ctx.eq(e.get("details", {}).get("kind"), "source_revision", "details.kind source_revision")
    ctx.eq(e.get("details", {}).get("subject_id"), missing, "details.subject_id echo")


def c_query_references(ctx: Ctx):
    rc, out, err, resp = ctx.call(
        "req-ag06o",
        "query_references",
        {"source_revision": ctx.rev["main"], "symbol_id": MAIN_ID, "direction": "outgoing"},
    )
    ctx.envelope(resp, "req-ag06o", "query_references", True)
    res = resp["result"]
    ctx.eq(res.get("symbol_id"), MAIN_ID, "symbol_id echo")
    refs = res.get("references")
    ctx.chk(len(refs) > 0, "outgoing references non-empty")
    for ref in refs:
        ctx.eq(sorted(ref.keys()), ["from_symbol_id", "kind", "span", "to_symbol_id"], "reference keys")
        ctx.span_shape(ref.get("span"), "reference")
    kinds = {r["kind"] for r in refs}
    ctx.chk("call" in kinds, "outgoing includes call kind")
    ctx.chk("declaration" in kinds, "outgoing includes declaration kind")
    call_refs = [r for r in refs if r["kind"] == "call"]
    ctx.chk(any(r["to_symbol_id"] == HELPER_ID for r in call_refs), "call target helper")
    rc, out, err, inc = ctx.call(
        "req-ag06i",
        "query_references",
        {"source_revision": ctx.rev["main"], "symbol_id": HELPER_ID, "direction": "incoming"},
    )
    ctx.envelope(inc, "req-ag06i", "query_references", True)
    inrefs = inc["result"]["references"]
    ctx.chk(
        any(r["kind"] == "call" and r["from_symbol_id"] == MAIN_ID for r in inrefs),
        "incoming call from main",
    )
    rc, out, err, missing = ctx.call(
        "req-ag06m",
        "query_references",
        {"source_revision": ctx.rev["main"], "symbol_id": "no/such#0", "direction": "incoming"},
    )
    ctx.envelope(missing, "req-ag06m", "query_references", False)
    e = ctx.error(missing, "AGENT-ERR-NOT-FOUND")
    ctx.eq(e.get("details", {}).get("kind"), "symbol_id", "missing symbol kind symbol_id")


def c_query_call_graph(ctx: Ctx):
    rc, out, err, resp = ctx.call(
        "req-ag07a",
        "query_call_graph",
        {"source_revision": ctx.rev["main"], "root_symbol_id": None, "direction": "both"},
    )
    ctx.envelope(resp, "req-ag07a", "query_call_graph", True)
    res = resp["result"]
    ctx.eq(res.get("root_symbol_id"), None, "root_symbol_id null echo")
    ctx.eq(len(res.get("nodes")), 2, "two nodes")
    edges = res.get("edges")
    ctx.eq(len(edges), 1, "one call edge")
    edge = edges[0]
    ctx.eq(sorted(edge.keys()), ["callee_symbol_id", "caller_symbol_id", "site_span"], "edge keys")
    ctx.eq(edge["caller_symbol_id"], MAIN_ID, "caller main")
    ctx.eq(edge["callee_symbol_id"], HELPER_ID, "callee helper")
    ctx.span_shape(edge["site_span"], "edge")
    for direction, root, expected_edges in [
        ("incoming", HELPER_ID, 1),
        ("outgoing", MAIN_ID, 1),
        ("both", MAIN_ID, 1),
    ]:
        rid = "req-ag07-%s" % direction
        rc, out, err, r2 = ctx.call(
            rid,
            "query_call_graph",
            {
                "source_revision": ctx.rev["main"],
                "root_symbol_id": root,
                "direction": direction,
            },
        )
        ctx.envelope(r2, rid, "query_call_graph", True)
        ctx.eq(r2["result"].get("root_symbol_id"), root, "%s root echo" % direction)
        ctx.eq(len(r2["result"]["edges"]), expected_edges, "%s edge count" % direction)
    rc, out, err, bad = ctx.call(
        "req-ag07m",
        "query_call_graph",
        {"source_revision": ctx.rev["main"], "root_symbol_id": "missing", "direction": "both"},
    )
    ctx.envelope(bad, "req-ag07m", "query_call_graph", False)
    ctx.error(bad, "AGENT-ERR-NOT-FOUND")


def c_query_dependencies(ctx: Ctx):
    rc, out, err, resp = ctx.call(
        "req-ag08",
        "query_dependencies",
        {"source_revision": ctx.rev["main"], "symbol_id": MAIN_ID},
    )
    ctx.envelope(resp, "req-ag08", "query_dependencies", True)
    deps = resp["result"]["dependencies"]
    ctx.chk(len(deps) > 0, "dependencies non-empty")
    for dep in deps:
        ctx.eq(sorted(dep.keys()), ["dependency_symbol_id", "dependent_symbol_id", "kind"], "dependency keys")
    ctx.chk(
        any(
            d["dependent_symbol_id"] == MAIN_ID
            and d["dependency_symbol_id"] == HELPER_ID
            and d["kind"] == "call"
            for d in deps
        ),
        "call dependency main -> helper",
    )
    rc, out, err, cap = ctx.call(
        "req-ag08cap",
        "query_dependencies",
        {"source_revision": ctx.rev["cap"], "symbol_id": None},
    )
    ctx.envelope(cap, "req-ag08cap", "query_dependencies", True)
    cap_kinds = {d["kind"] for d in cap["result"]["dependencies"]}
    ctx.chk("capability" in cap_kinds, "capability dependency kind")
    ctx.chk("effect" in cap_kinds, "effect dependency kind")
    rc, out, err, typ = ctx.call(
        "req-ag08type",
        "query_dependencies",
        {"source_revision": ctx.rev["types"], "symbol_id": None},
    )
    ctx.envelope(typ, "req-ag08type", "query_dependencies", True)
    type_kinds = {d["kind"] for d in typ["result"]["dependencies"]}
    ctx.chk("type" in type_kinds, "type dependency kind")
    rc, out, err, bad = ctx.call(
        "req-ag08m",
        "query_dependencies",
        {"source_revision": ctx.rev["main"], "symbol_id": "missing"},
    )
    ctx.envelope(bad, "req-ag08m", "query_dependencies", False)
    ctx.error(bad, "AGENT-ERR-NOT-FOUND")


def c_inspect_types(ctx: Ctx):
    rc, out, err, resp = ctx.call(
        "req-ag09", "inspect_types", {"source_revision": ctx.rev["main"], "symbol_id": HELPER_ID}
    )
    ctx.envelope(resp, "req-ag09", "inspect_types", True)
    entries = resp["result"]["entries"]
    ctx.eq(len(entries), 1, "one type entry for helper")
    entry = entries[0]
    ctx.eq(sorted(entry.keys()), ["subject_kind", "symbol_id", "type_kind", "type_text"], "type entry keys")
    ctx.eq(entry.get("symbol_id"), HELPER_ID, "entry symbol_id")
    ctx.eq(entry.get("subject_kind"), "function", "subject_kind function")
    ctx.eq(entry.get("type_text"), "fn(Int) -> Int", "type_text signature")
    ctx.eq(entry.get("type_kind"), "fn", "type_kind fn")
    rc, out, err, decl = ctx.call(
        "req-ag09d", "inspect_types", {"source_revision": ctx.rev["types"], "symbol_id": None}
    )
    ctx.envelope(decl, "req-ag09d", "inspect_types", True)
    kinds = {e["type_kind"] for e in decl["result"]["entries"]}
    ctx.chk("record" in kinds, "record type entry")
    ctx.chk("enum" in kinds, "enum type entry")
    ctx.chk("const" in kinds, "const type entry")


def c_inspect_effects(ctx: Ctx):
    rc, out, err, resp = ctx.call(
        "req-ag10",
        "inspect_effects_capabilities",
        {"source_revision": ctx.rev["cap"], "symbol_id": None},
    )
    ctx.envelope(resp, "req-ag10", "inspect_effects_capabilities", True)
    entries = resp["result"]["entries"]
    ctx.eq(len(entries), 1, "one entry")
    entry = entries[0]
    ctx.eq(sorted(entry.keys()), ["capabilities", "effects", "regions", "symbol_id"], "effects entry keys")
    ctx.eq(entry.get("effects"), ["filesystem"], "effects filesystem")
    ctx.chk("fs" in entry.get("capabilities", []), "capability fs listed")
    rc, out, err, reg = ctx.call(
        "req-ag10r",
        "inspect_effects_capabilities",
        {"source_revision": ctx.rev["region"], "symbol_id": None},
    )
    ctx.envelope(reg, "req-ag10r", "inspect_effects_capabilities", True)
    ctx.chk("a" in reg["result"]["entries"][0].get("regions", []), "region a listed")


def c_inspect_ownership(ctx: Ctx):
    rc, out, err, resp = ctx.call(
        "req-ag11",
        "inspect_ownership_lifetimes",
        {"source_revision": ctx.rev["region"], "symbol_id": None},
    )
    ctx.envelope(resp, "req-ag11", "inspect_ownership_lifetimes", True)
    entries = resp["result"]["entries"]
    ctx.eq(len(entries), 1, "one ownership entry")
    entry = entries[0]
    ctx.eq(sorted(entry.keys()), ["borrows", "ownership_state", "region", "scope", "symbol_id"], "ownership entry keys")
    ctx.eq(entry.get("ownership_state"), "owned", "ownership_state owned")
    ctx.eq(entry.get("scope"), "one", "scope function name")
    ctx.eq(entry.get("region"), "a", "region a")
    borrows = entry.get("borrows")
    ctx.chk(isinstance(borrows, list) and len(borrows) > 0, "borrows non-empty")
    for borrow in borrows:
        ctx.eq(borrow.get("mode"), "shared", "borrow mode shared")
        ctx.span_shape(borrow.get("span"), "borrow")
    rc, out, err, mv = ctx.call(
        "req-ag11m",
        "inspect_ownership_lifetimes",
        {"source_revision": ctx.rev["move"], "symbol_id": None},
    )
    ctx.envelope(mv, "req-ag11m", "inspect_ownership_lifetimes", True)
    ctx.eq(mv["result"]["entries"][0].get("ownership_state"), "moved", "ownership_state moved")
    rc, out, err, bad = ctx.call(
        "req-ag11x",
        "inspect_ownership_lifetimes",
        {"source_revision": ctx.rev["main"], "symbol_id": "missing"},
    )
    ctx.envelope(bad, "req-ag11x", "inspect_ownership_lifetimes", False)
    ctx.error(bad, "AGENT-ERR-NOT-FOUND")


def c_patch_symbol_roundtrip(ctx: Ctx):
    params = {
        "source_revision": ctx.rev["main"],
        "patches": [
            {
                "op": "replace",
                "target": {"symbol_id": MAIN_ID},
                "text": "entry",
                "expected_old_hash": sha256_hex(b"main"),
            }
        ],
    }
    rc, out, err, resp = ctx.call("req-ag12", "apply_typed_patch", params)
    ctx.eq(rc, 0, "exit code 0")
    ctx.envelope(resp, "req-ag12", "apply_typed_patch", True)
    res = resp["result"]
    new_rev = res.get("source_revision")
    ctx.eq(new_rev, ctx.rev["patch"], "new source_revision sha256 of patched source")
    ctx.chk(new_rev != ctx.rev["main"], "new revision differs from old")
    applied = res.get("applied_patches")
    ctx.eq(len(applied), 1, "one applied patch")
    patch = applied[0]
    ctx.eq(sorted(patch.keys()), ["new_hash", "old_hash", "patch_index", "target"], "applied patch keys")
    ctx.eq(patch.get("patch_index"), 0, "patch_index 0")
    ctx.eq(patch.get("target"), {"symbol_id": MAIN_ID}, "target echo")
    ctx.eq(patch.get("old_hash"), sha256_hex(b"main"), "old_hash sha256(main)")
    ctx.eq(patch.get("new_hash"), sha256_hex(b"entry"), "new_hash sha256(entry)")
    diags = res.get("diagnostics")
    ctx.chk(isinstance(diags, list), "diagnostics list")
    ctx.chk(all(d.get("severity") != "error" for d in diags or []), "no error-severity diagnostic on success")
    for diag in diags or []:
        ctx.diagnostic_shape(diag, "patch")
    # roundtrip: the new revision is addressable through --source-root
    ctx.write_source("patched_view", PATCH_SOURCE)
    rc, out, err, syms = ctx.call(
        "req-ag12s", "query_symbols", {"source_revision": new_rev, "module": None}
    )
    ctx.envelope(syms, "req-ag12s", "query_symbols", True)
    ctx.chk(
        any(s.get("symbol_id") == MAIN_ID and s.get("name") == "entry" for s in syms["result"]["symbols"]),
        "patched revision resolves and symbol renamed to entry",
    )


def c_patch_span(ctx: Ctx):
    start = SOURCE.find("ret x")
    end = start + len("ret x")
    params = {
        "source_revision": ctx.rev["main"],
        "patches": [
            {
                "op": "replace",
                "target": {
                    "span": {
                        "file": "main.ans",
                        "start_byte": start,
                        "end_byte": end,
                        "start_line": 3,
                        "start_col": 5,
                        "end_line": 3,
                        "end_col": 10,
                    }
                },
                "text": "ret 9",
                "expected_old_hash": sha256_hex(b"ret x"),
            }
        ],
    }
    rc, out, err, resp = ctx.call("req-ag13", "apply_typed_patch", params)
    ctx.envelope(resp, "req-ag13", "apply_typed_patch", True)
    res = resp["result"]
    ctx.eq(res.get("source_revision"), ctx.rev["span_patch"], "patched revision equals sha256(new source)")
    applied = res["applied_patches"][0]
    ctx.eq(applied.get("new_hash"), sha256_hex(b"ret 9"), "new_hash sha256(ret 9)")
    ctx.eq(applied.get("patch_index"), 0, "patch_index 0")


def c_patch_hash_mismatch(ctx: Ctx):
    params = {
        "source_revision": ctx.rev["main"],
        "patches": [
            {
                "op": "replace",
                "target": {"symbol_id": HELPER_ID},
                "text": "identity",
                "expected_old_hash": "0" * 64,
            }
        ],
    }
    rc, out, err, resp = ctx.call("req-ag14", "apply_typed_patch", params)
    ctx.eq(rc, 1, "exit code 1")
    ctx.envelope(resp, "req-ag14", "apply_typed_patch", False)
    e = ctx.error(resp, "AGENT-ERR-INVALID-PATCH")
    ctx.eq(e.get("details", {}).get("patch_index"), 0, "details.patch_index 0")
    ctx.eq(e.get("details", {}).get("diagnostics"), [], "details.diagnostics empty")
    # the original revision is unchanged
    rc, out, err, syms = ctx.call(
        "req-ag14s", "query_symbols", {"source_revision": ctx.rev["main"], "module": None}
    )
    ctx.envelope(syms, "req-ag14s", "query_symbols", True)
    ctx.chk(any(s.get("name") == "helper" for s in syms["result"]["symbols"]), "source unchanged after reject")


def c_patch_invalid_records(ctx: Ctx):
    base = {"source_revision": ctx.rev["main"]}
    probes = [
        ("bad-op", {"patches": [{"op": "rename", "target": {"symbol_id": HELPER_ID}, "text": "x", "expected_old_hash": None}]}),
        ("two-targets", {"patches": [{"op": "replace", "target": {"symbol_id": HELPER_ID, "path": "x.ans"}, "text": "x", "expected_old_hash": None}]}),
        ("delete-with-text", {"patches": [{"op": "delete", "target": {"symbol_id": HELPER_ID}, "text": "x", "expected_old_hash": None}]}),
        ("empty-patches", {"patches": []}),
        ("unknown-patch-member", {"patches": [{"op": "replace", "target": {"symbol_id": HELPER_ID}, "text": "x", "expected_old_hash": None, "mode": "fast"}]}),
    ]
    for name, extra in probes:
        params = dict(base)
        params.update(extra)
        rid = "req-ag15-" + name
        rc, out, err, resp = ctx.call(rid, "apply_typed_patch", params)
        ctx.envelope(resp, rid, "apply_typed_patch", False)
        e = ctx.error(resp, "AGENT-ERR-SCHEMA")
        ctx.eq(e.get("details", {}).get("stage"), 4, name + " stage 4")


def c_patch_revalidate_atomic(ctx: Ctx):
    start = SOURCE.find("ret x")
    end = start + len("ret x")
    params = {
        "source_revision": ctx.rev["main"],
        "patches": [
            {
                "op": "replace",
                "target": {
                    "span": {
                        "file": "main.ans",
                        "start_byte": start,
                        "end_byte": end,
                        "start_line": 3,
                        "start_col": 5,
                        "end_line": 3,
                        "end_col": 10,
                    }
                },
                "text": "ret true",
                "expected_old_hash": None,
            }
        ],
    }
    rc, out, err, resp = ctx.call("req-ag16", "apply_typed_patch", params)
    ctx.eq(rc, 1, "exit code 1")
    ctx.envelope(resp, "req-ag16", "apply_typed_patch", False)
    e = ctx.error(resp, "AGENT-ERR-INVALID-PATCH")
    ctx.eq(e.get("details", {}).get("patch_index"), 0, "patch_index 0")
    diags = e.get("details", {}).get("diagnostics")
    ctx.chk(isinstance(diags, list) and len(diags) > 0, "revalidate diagnostics non-empty")
    for diag in diags or []:
        ctx.diagnostic_shape(diag, "atomic")
        ctx.eq(diag.get("severity"), "error", "diagnostic severity error")
    rc, out, err, syms = ctx.call(
        "req-ag16s", "query_symbols", {"source_revision": ctx.rev["main"], "module": None}
    )
    ctx.envelope(syms, "req-ag16s", "query_symbols", True)
    ctx.chk(len(syms["result"]["symbols"]) > 0, "original revision intact")


def c_patch_unknown_targets(ctx: Ctx):
    params = {
        "source_revision": ctx.rev["main"],
        "patches": [{"op": "replace", "target": {"path": "other.ans"}, "text": "x", "expected_old_hash": None}],
    }
    rc, out, err, resp = ctx.call("req-ag17p", "apply_typed_patch", params)
    ctx.envelope(resp, "req-ag17p", "apply_typed_patch", False)
    ctx.error(resp, "AGENT-ERR-INVALID-PATCH")
    params = {
        "source_revision": ctx.rev["main"],
        "patches": [
            {
                "op": "replace",
                "target": {
                    "span": {
                        "file": "main.ans",
                        "start_byte": 0,
                        "end_byte": 999999,
                        "start_line": 1,
                        "start_col": 1,
                        "end_line": 1,
                        "end_col": 2,
                    }
                },
                "text": "x",
                "expected_old_hash": None,
            }
        ],
    }
    rc, out, err, resp = ctx.call("req-ag17s", "apply_typed_patch", params)
    ctx.envelope(resp, "req-ag17s", "apply_typed_patch", False)
    ctx.error(resp, "AGENT-ERR-INVALID-PATCH")


def c_diff_wording(ctx: Ctx):
    rc, out, err, resp = ctx.call(
        "req-ag18",
        "semantic_diff",
        {"base_source_revision": ctx.rev["main"], "target_source_revision": ctx.rev["word"]},
    )
    ctx.envelope(resp, "req-ag18", "semantic_diff", True)
    res = resp["result"]
    ctx.eq(res.get("base_source_revision"), ctx.rev["main"], "base revision echo")
    ctx.eq(res.get("target_source_revision"), ctx.rev["word"], "target revision echo")
    semantic = res["semantic"]
    ctx.eq(sorted(semantic.keys()), ["change_kinds", "facts", "semantic_equivalent"], "semantic keys")
    ctx.eq(semantic.get("semantic_equivalent"), True, "semantic_equivalent true")
    ctx.eq(semantic.get("change_kinds"), [], "semantic change_kinds empty")
    textual = res["textual"]
    ctx.eq(sorted(textual.keys()), ["change_kinds", "entries"], "textual keys")
    ctx.eq(textual.get("change_kinds"), ["wording_only_change"], "textual wording_only_change")
    entries = textual.get("entries")
    ctx.chk(len(entries) > 0, "entries non-empty")
    for entry in entries:
        ctx.eq(sorted(entry.keys()), ["change_kind", "entry_id", "semantic_equivalent", "subject_id"], "textual entry keys")
        ctx.eq(entry.get("change_kind"), "wording_only_change", "entry kind wording_only_change")
        ctx.eq(entry.get("semantic_equivalent"), True, "wording entry semantic_equivalent true")


def c_diff_separation(ctx: Ctx):
    rc, out, err, resp = ctx.call(
        "req-ag19",
        "semantic_diff",
        {"base_source_revision": ctx.rev["main"], "target_source_revision": ctx.rev["semantic"]},
    )
    ctx.envelope(resp, "req-ag19", "semantic_diff", True)
    res = resp["result"]
    semantic = res["semantic"]
    ctx.eq(semantic.get("semantic_equivalent"), False, "semantic_equivalent false")
    kinds = semantic.get("change_kinds")
    ctx.chk(len(kinds) > 0, "semantic kinds non-empty")
    ctx.chk(all(k in SEMANTIC_KINDS for k in kinds), "semantic kinds closed six-class set")
    ctx.chk("observable_semantic_change" in kinds, "observable_semantic_change present")
    facts = semantic.get("facts")
    ctx.eq(sorted(facts.keys()), sorted(FACT_KEYS), "facts keys")
    for key in FACT_KEYS:
        ctx.chk(isinstance(facts.get(key), list), "facts.%s list" % key)
    for fact in facts.get("types", []):
        ctx.eq(sorted(fact.keys()), ["after", "before", "changed", "semantic_equivalent", "subject_id"], "fact keys")
    textual = res["textual"]
    tkinds = textual.get("change_kinds")
    ctx.eq(tkinds, ["textual_source_change"], "textual change_kinds")
    ctx.chk(all(k in TEXTUAL_KINDS for k in tkinds), "textual kinds closed three-class set")
    for entry in textual.get("entries", []):
        ctx.eq(entry.get("change_kind"), "textual_source_change", "entry textual_source_change")
        ctx.eq(entry.get("semantic_equivalent"), False, "textual entry semantic_equivalent false")
        ctx.chk(isinstance(entry.get("entry_id"), str) and entry["entry_id"].startswith("e"), "entry_id starts with e")


def c_diff_retype(ctx: Ctx):
    rc, out, err, resp = ctx.call(
        "req-ag20",
        "semantic_diff",
        {"base_source_revision": ctx.rev["main"], "target_source_revision": ctx.rev["retype"]},
    )
    ctx.envelope(resp, "req-ag20", "semantic_diff", True)
    semantic = resp["result"]["semantic"]
    ctx.eq(semantic.get("semantic_equivalent"), False, "semantic_equivalent false")
    ctx.chk("contract_change" in semantic.get("change_kinds", []), "contract_change detected")
    signatures = semantic["facts"]["signatures"]
    retype = [
        f
        for f in signatures
        if f.get("subject_id") == HELPER_ID
        and f.get("changed") is True
        and f.get("before") == "fn(Int)->Int"
        and f.get("after") == "fn(Bool)->Int"
    ]
    ctx.chk(len(retype) == 1, "signature fact retype before/after")
    types = semantic["facts"]["types"]
    ctx.chk(any(f.get("subject_id") == HELPER_ID and f.get("changed") is True for f in types), "type fact changed for helper")
    ctx.chk(all(isinstance(f.get("semantic_equivalent"), bool) for f in types + signatures), "facts carry semantic_equivalent boolean")


def c_run_compiler_tir(ctx: Ctx):
    for optimization in ["none", "tir-opt"]:
        rid = "req-ag21-" + optimization
        rc, out, err, resp = ctx.call(
            rid,
            "run_compiler",
            {"source_revision": ctx.rev["main"], "target": "tir", "optimization": optimization},
        )
        ctx.eq(rc, 0, optimization + " exit code 0")
        ctx.envelope(resp, rid, "run_compiler", True)
        res = resp["result"]
        ctx.eq(res.get("success"), True, optimization + " success true")
        ctx.eq(res.get("target"), "tir", optimization + " target tir")
        ctx.eq(res.get("tir_schema_version"), "0.0.8", optimization + " tir_schema_version")
        ctx.eq(res.get("source_revision"), ctx.rev["main"], optimization + " source_revision echo")
        ctx.digest_record(res.get("tir_hash"), optimization + " tir_hash", "0.0.8")
        ctx.eq(res.get("artifact_hash"), None, optimization + " artifact_hash null for tir target")
        ctx.eq(res.get("diagnostics"), [], optimization + " diagnostics empty")


def c_run_compiler_failure(ctx: Ctx):
    rc, out, err, resp = ctx.call(
        "req-ag23",
        "run_compiler",
        {"source_revision": ctx.rev["bad"], "target": "tir", "optimization": "none"},
    )
    ctx.eq(rc, 0, "ok true subject failure exit 0")
    ctx.envelope(resp, "req-ag23", "run_compiler", True)
    res = resp["result"]
    ctx.eq(res.get("success"), False, "success false")
    ctx.eq(res.get("tir_hash"), None, "tir_hash null")
    ctx.eq(res.get("tir_schema_version"), None, "tir_schema_version null")
    diags = res.get("diagnostics")
    ctx.chk(isinstance(diags, list) and len(diags) > 0, "diagnostics non-empty")
    for diag in diags or []:
        ctx.diagnostic_shape(diag, "compile")
    ctx.eq(res.get("source_revision"), ctx.rev["bad"], "source_revision echo")


def c_run_compiler_unsupported(ctx: Ctx):
    for target in ["bytecode", "native-arm64"]:
        rid = "req-ag24-" + target
        rc, out, err, resp = ctx.call(
            rid,
            "run_compiler",
            {"source_revision": ctx.rev["main"], "target": target, "optimization": "none"},
        )
        ctx.eq(rc, 1, target + " exit code 1")
        ctx.envelope(resp, rid, "run_compiler", False)
        e = ctx.error(resp, "AGENT-ERR-UNSUPPORTED")
        ctx.eq(e.get("details", {}).get("op"), "run_compiler", target + " details.op")
        ctx.eq(e.get("details", {}).get("target"), target, target + " details.target")


def c_run_verifier(ctx: Ctx):
    rc, out, resp = ctx.call_tir("req-ag25", "run_verifier", ctx.tir_raw)
    ctx.eq(rc, 0, "exit code 0")
    ctx.envelope(resp, "req-ag25", "run_verifier", True)
    res = resp["result"]
    ctx.eq(res.get("success"), True, "success true")
    ctx.eq(res.get("source_revision"), ctx.rev["main"], "source_revision echo")
    verifier = res.get("verifier")
    ctx.eq(sorted(verifier.keys()), ["ruleset", "verifier_version"], "verifier keys")
    ctx.chk(isinstance(verifier.get("verifier_version"), str) and len(verifier["verifier_version"]) > 0, "verifier_version non-empty")
    ctx.chk(isinstance(verifier.get("ruleset"), str) and len(verifier["ruleset"]) > 0, "ruleset non-empty")
    claims = res.get("claims")
    ctx.chk(isinstance(claims, list) and len(claims) > 0, "claims non-empty")
    ids = [c.get("claim_id") for c in claims]
    ctx.eq(ids, sorted(ids), "claims sorted by claim_id")
    for claim in claims:
        ctx.eq(sorted(claim.keys()), ["claim_id", "domain", "status"], "claim keys")
        ctx.chk(claim.get("domain") in ctx.schema["domains"], "claim domain in closed fourteen codes")
        ctx.chk(claim.get("status") in ctx.schema["statuses"], "claim status in closed eight statuses")
    ctx.chk(isinstance(res.get("evidence_refs"), list), "evidence_refs list")
    for diag in res.get("diagnostics", []):
        ctx.diagnostic_shape(diag, "verifier")


def c_run_verifier_rejects(ctx: Ctx):
    # non-canonical raw TIR whitespace
    rc, out, resp = ctx.call_tir(
        "req-ag26",
        "run_verifier",
        '{ "tir_schema_version": "0.0.8", "functions": [] }',
    )
    ctx.eq(rc, 1, "non-canonical exit code 1")
    ctx.envelope(resp, "req-ag26", "run_verifier", False)
    e = ctx.error(resp, "AGENT-ERR-NON-CANONICAL-TIR")
    ctx.eq(e.get("details", {}).get("canonical_form_version"), "0.0.8", "details canonical_form_version")
    # canonical bytes but invalid TIR content: ok=true with success=false diagnostics
    rc, out, resp = ctx.call_tir(
        "req-ag26b",
        "run_verifier",
        '{"functions":[],"tir_schema_version":"0.0.8"}',
    )
    ctx.eq(rc, 0, "invalid canonical TIR returns ok=true exit 0")
    ctx.envelope(resp, "req-ag26b", "run_verifier", True)
    res = resp["result"]
    ctx.eq(res.get("success"), False, "invalid canonical TIR success false")
    diags = res.get("diagnostics")
    ctx.chk(isinstance(diags, list) and len(diags) > 0, "invalid canonical TIR diagnostics non-empty")
    for diag in diags or []:
        ctx.diagnostic_shape(diag, "verifier invalid")
    ctx.eq(res.get("claims"), [], "invalid canonical TIR claims empty")


def c_run_tests(ctx: Ctx):
    rc, out, err, resp = ctx.call(
        "req-ag28", "run_tests", {"source_revision": ctx.rev["main"], "filter": None}
    )
    ctx.envelope(resp, "req-ag28", "run_tests", True)
    res = resp["result"]
    ctx.eq(res.get("success"), True, "success true")
    ctx.eq(res.get("source_revision"), ctx.rev["main"], "source_revision echo")
    totals = res.get("totals")
    ctx.eq(sorted(totals.keys()), ["failed", "passed", "skipped"], "totals keys")
    ctx.eq(totals.get("passed"), 5, "passed 5")
    ctx.eq(totals.get("failed"), 0, "failed 0")
    ctx.eq(totals.get("skipped"), 0, "skipped 0")
    ctx.eq(res.get("failures"), [], "failures empty")


def c_run_tests_filter_and_failure(ctx: Ctx):
    rc, out, err, resp = ctx.call(
        "req-ag29", "run_tests", {"source_revision": ctx.rev["main"], "filter": "verify"}
    )
    ctx.envelope(resp, "req-ag29", "run_tests", True)
    ctx.eq(resp["result"]["totals"].get("passed"), 1, "verify filter passed 1")
    ctx.eq(resp["result"]["totals"].get("failed"), 0, "verify filter failed 0")
    rc, out, err, none = ctx.call(
        "req-ag29n", "run_tests", {"source_revision": ctx.rev["main"], "filter": "nomatch"}
    )
    ctx.envelope(none, "req-ag29n", "run_tests", True)
    ctx.eq(none["result"]["totals"].get("passed"), 0, "nomatch filter passed 0")
    ctx.eq(none["result"]["totals"].get("failed"), 0, "nomatch filter failed 0")
    rc, out, err, bad = ctx.call(
        "req-ag30", "run_tests", {"source_revision": ctx.rev["bad"], "filter": None}
    )
    ctx.eq(rc, 0, "subject failure exit 0")
    ctx.envelope(bad, "req-ag30", "run_tests", True)
    res = bad["result"]
    ctx.eq(res.get("success"), False, "success false")
    failures = res.get("failures")
    ctx.chk(isinstance(failures, list) and len(failures) > 0, "failures non-empty")
    ctx.chk(any(f.get("test_id") == "parse" for f in failures), "parse failure recorded")
    for failure in failures:
        ctx.eq(sorted(failure.keys()), ["diagnostic_code", "test_id"], "failure keys")
        ctx.chk(failure.get("diagnostic_code") is None or isinstance(failure.get("diagnostic_code"), str), "diagnostic_code null or string")


def c_diagnostics_remediation(ctx: Ctx):
    rc, out, err, resp = ctx.call(
        "req-ag31",
        "query_diagnostics_remediation",
        {"source_revision": ctx.rev["bad"], "codes": [], "severity_min": None},
    )
    ctx.eq(rc, 0, "exit code 0")
    ctx.envelope(resp, "req-ag31", "query_diagnostics_remediation", True)
    res = resp["result"]
    ctx.eq(res.get("source_revision"), ctx.rev["bad"], "source_revision echo")
    ctx.eq(res.get("diagnostics_schema_version"), "1.2", "diagnostics_schema_version 1.2")
    ctx.eq(res.get("registry_version"), "0.0.5", "registry_version 0.0.5")
    ctx.eq(res.get("remediation_grades"), GRADES, "four remediation grades in order")
    diags = res.get("diagnostics")
    ctx.chk(isinstance(diags, list) and len(diags) > 0, "diagnostics non-empty")
    for diag in diags or []:
        ctx.diagnostic_shape(diag, "remediation")
    first_code = diags[0]["code"]
    rc, out, err, filtered = ctx.call(
        "req-ag31f",
        "query_diagnostics_remediation",
        {"source_revision": ctx.rev["bad"], "codes": [first_code], "severity_min": "error"},
    )
    ctx.envelope(filtered, "req-ag31f", "query_diagnostics_remediation", True)
    fdiags = filtered["result"]["diagnostics"]
    ctx.eq(len(fdiags), 1, "single code filter returns one diagnostic")
    ctx.eq(fdiags[0]["code"], first_code, "filtered code matches")
    rc, out, err, empty = ctx.call(
        "req-ag31v",
        "query_diagnostics_remediation",
        {"source_revision": ctx.rev["main"], "codes": [], "severity_min": None},
    )
    ctx.envelope(empty, "req-ag31v", "query_diagnostics_remediation", True)
    ctx.eq(empty["result"]["diagnostics"], [], "valid source yields no diagnostics")


def c_diagnostics_unregistered(ctx: Ctx):
    rc, out, err, resp = ctx.call(
        "req-ag32",
        "query_diagnostics_remediation",
        {"source_revision": ctx.rev["main"], "codes": ["NO-SUCH-CODE"], "severity_min": None},
    )
    ctx.envelope(resp, "req-ag32", "query_diagnostics_remediation", False)
    e = ctx.error(resp, "AGENT-ERR-SCHEMA")
    ctx.eq(e.get("details", {}).get("stage"), 7, "stage 7")
    violations = e.get("details", {}).get("violations", [])
    ctx.chk(any("unregistered diagnostic code" in v for v in violations), "violation mentions unregistered diagnostic code")


def c_tir_canonical_ok(ctx: Ctx):
    extra = ',"provenance":{"producer":"themis-tir-lower","producer_version":"0.0.1"}'
    rc, out, resp = ctx.call_tir("req-ag33", "tir_validate_canonicalize", ctx.tir_raw, extra)
    ctx.eq(rc, 0, "exit code 0")
    ctx.envelope(resp, "req-ag33", "tir_validate_canonicalize", True)
    res = resp["result"]
    ctx.eq(res.get("tir_schema_version"), "0.0.8", "tir_schema_version 0.0.8")
    ctx.eq(res.get("canonical_form_version"), "0.0.8", "canonical_form_version 0.0.8")
    ctx.eq(res.get("source_revision"), ctx.rev["main"], "source_revision echo")
    ctx.digest_record(res.get("tir_hash"), "tir_hash", "0.0.8")
    ctx.eq(res.get("canonical_tir"), ctx.tir_obj, "canonical_tir equals input TIR object")
    provenance = res.get("provenance")
    ctx.eq(sorted(provenance.keys()), ["producer", "producer_version", "source_revision"], "provenance keys")
    ctx.eq(provenance.get("producer"), "themis-tir-lower", "producer echo")
    ctx.eq(provenance.get("producer_version"), "0.0.1", "producer_version echo")
    ctx.eq(provenance.get("source_revision"), ctx.rev["main"], "provenance.source_revision binds revision")
    # the same canonical TIR hashes identically twice
    rc2, out2, resp2 = ctx.call_tir("req-ag33b", "tir_validate_canonicalize", ctx.tir_raw, extra)
    ctx.eq(resp2["result"]["tir_hash"], res.get("tir_hash"), "tir_hash deterministic across calls")


def c_tir_canonical_reject(ctx: Ctx):
    extra = ',"provenance":{"producer":"themis-tir-lower","producer_version":"0.0.1"}'
    rc, out, resp = ctx.call_tir(
        "req-ag34",
        "tir_validate_canonicalize",
        '{ "tir_schema_version": "0.0.8", "functions": [] }',
        extra,
    )
    ctx.eq(rc, 1, "non-canonical exit code 1")
    ctx.envelope(resp, "req-ag34", "tir_validate_canonicalize", False)
    e = ctx.error(resp, "AGENT-ERR-NON-CANONICAL-TIR")
    ctx.eq(e.get("details", {}).get("canonical_form_version"), "0.0.8", "details canonical_form_version")
    ctx.chk("violations" not in e.get("details", {}) or isinstance(e["details"]["violations"], list), "details violations list or absent")
    rc, out, resp = ctx.call_tir(
        "req-ag35",
        "tir_validate_canonicalize",
        '{"functions":[],"tir_schema_version":"0.0.8"}',
        extra,
    )
    ctx.eq(rc, 1, "invalid canonical TIR exit code 1")
    ctx.envelope(resp, "req-ag35", "tir_validate_canonicalize", False)
    e = ctx.error(resp, "AGENT-ERR-NON-CANONICAL-TIR")
    violations = e.get("details", {}).get("violations")
    ctx.chk(isinstance(violations, list) and len(violations) > 0, "invalid canonical TIR reports violations")


def c_tir_text_rejected(ctx: Ctx):
    extra = ',"provenance":{"producer":"p","producer_version":"1"}'
    rc, out, resp = ctx.call_tir("req-ag36", "tir_validate_canonicalize", '"{ }"', extra)
    ctx.eq(rc, 1, "exit code 1")
    ctx.envelope(resp, "req-ag36", "tir_validate_canonicalize", False)
    e = ctx.error(resp, "AGENT-ERR-SCHEMA")
    ctx.eq(e.get("details", {}).get("stage"), 4, "text TIR rejected at stage 4")
    rc, out, resp = ctx.call_tir(
        "req-ag37",
        "tir_validate_canonicalize",
        ctx.tir_raw,
        ',"provenance":{"producer":"p","producer_version":"1"}',
    )
    # rewrite source_revision to a missing revision in a raw request
    missing = "sha256:" + "4" * 64
    body = ctx.req_raw(
        "req-ag37",
        "tir_validate_canonicalize",
        '{"tir":%s,"source_revision":%s,"provenance":{"producer":"p","producer_version":"1"}}'
        % (ctx.tir_raw, json.dumps(missing)),
    )
    rc, out, err = ctx.invoke(body)
    resp = json.loads(out.decode("utf-8"))
    ctx.eq(rc, 1, "missing revision exit code 1")
    ctx.envelope(resp, "req-ag37", "tir_validate_canonicalize", False)
    e = ctx.error(resp, "AGENT-ERR-NOT-FOUND")
    ctx.eq(e.get("details", {}).get("kind"), "source_revision", "missing revision kind")
    ctx.eq(e.get("details", {}).get("subject_id"), missing, "missing revision subject_id")


def c_bridges(ctx: Ctx):
    rc, out, err, resp = ctx.call(
        "req-ag38t",
        "translator_report",
        {"source_revision": ctx.rev["main"], "report_ref": None},
    )
    ctx.envelope(resp, "req-ag38t", "translator_report", True)
    res = resp["result"]
    ctx.eq(res.get("supported"), False, "translator supported false")
    ctx.chk(isinstance(res.get("reason"), str) and len(res["reason"]) > 0, "translator reason non-empty")
    ctx.eq(res.get("report"), None, "translator report null")
    rc, out, err, rt = ctx.call(
        "req-ag38r",
        "runtime_state_trace",
        {"source_revision": ctx.rev["main"], "module_id": "themis.demo.core"},
    )
    ctx.envelope(rt, "req-ag38r", "runtime_state_trace", True)
    res = rt["result"]
    ctx.eq(res.get("supported"), False, "runtime supported false")
    ctx.chk(isinstance(res.get("reason"), str) and len(res["reason"]) > 0, "runtime reason non-empty")
    ctx.eq(res.get("trace"), None, "runtime trace null")
    missing = "sha256:" + "3" * 64
    rc, out, err, bad = ctx.call(
        "req-ag38m", "translator_report", {"source_revision": missing, "report_ref": None}
    )
    ctx.envelope(bad, "req-ag38m", "translator_report", False)
    ctx.error(bad, "AGENT-ERR-NOT-FOUND")


def c_unknown_op(ctx: Ctx):
    rc, out, err, resp = ctx.call("req-ag39", "delete_file", {})
    ctx.eq(rc, 1, "exit code 1")
    ctx.envelope(resp, "req-ag39", "delete_file", False)
    e = ctx.error(resp, "AGENT-ERR-UNKNOWN-OP")
    ctx.eq(e.get("details", {}).get("received_op"), "delete_file", "details.received_op")


def c_schema_version_mismatch(ctx: Ctx):
    body = ctx.req("req-ag40", "parse_validate", {"source": SOURCE}).replace(b'"schema_version":"1.0"', b'"schema_version":"1.1"')
    rc, out, err = ctx.invoke(body)
    resp = json.loads(out.decode("utf-8"))
    ctx.eq(rc, 1, "exit code 1")
    ctx.envelope(resp, "req-ag40", "parse_validate", False)
    e = ctx.error(resp, "AGENT-ERR-SCHEMA")
    ctx.eq(e.get("details", {}).get("stage"), 2, "stage 2")
    ctx.chk(any("schema_version" in v for v in e.get("details", {}).get("violations", [])), "violation names schema_version")
    bad_canon = ctx.req("req-ag40c", "parse_validate", {"source": SOURCE}).replace(b"jcs-rfc8785-1", b"jcs-2")
    rc, out, err = ctx.invoke(bad_canon)
    resp = json.loads(out.decode("utf-8"))
    ctx.envelope(resp, "req-ag40c", "parse_validate", False)
    e = ctx.error(resp, "AGENT-ERR-SCHEMA")
    ctx.eq(e.get("details", {}).get("stage"), 2, "canonicalization mismatch stage 2")


def c_missing_request_id(ctx: Ctx):
    req = json.loads(ctx.req("req-ag41", "parse_validate", {"source": SOURCE}).decode("utf-8"))
    del req["request_id"]
    rc, out, err = ctx.invoke(jcs(req).encode("utf-8"))
    resp = json.loads(out.decode("utf-8"))
    ctx.eq(rc, 1, "exit code 1")
    ctx.eq(resp.get("ok"), False, "ok false")
    ctx.eq(resp.get("schema_version"), "1.0", "schema_version 1.0")
    ctx.eq(resp.get("request_id"), "req-invalid", "request_id req-invalid on unparseable request_id")
    e = ctx.error(resp, "AGENT-ERR-SCHEMA")
    ctx.eq(e.get("details", {}).get("stage"), 2, "stage 2")
    ctx.chk(any("request_id" in v for v in e.get("details", {}).get("violations", [])), "violation names request_id")
    # bad request_id pattern
    req = json.loads(ctx.req("req-ag41", "parse_validate", {"source": SOURCE}).decode("utf-8"))
    req["request_id"] = "bad id"
    rc, out, err = ctx.invoke(jcs(req).encode("utf-8"))
    resp = json.loads(out.decode("utf-8"))
    ctx.eq(resp.get("ok"), False, "bad request_id ok false")
    ctx.eq(resp.get("request_id"), "req-invalid", "bad request_id not echoed")
    e = ctx.error(resp, "AGENT-ERR-SCHEMA")
    ctx.eq(e.get("details", {}).get("stage"), 2, "bad request_id stage 2")


def c_envelope_extra_member(ctx: Ctx):
    req = json.loads(ctx.req("req-ag42", "parse_validate", {"source": SOURCE}).decode("utf-8"))
    req["extra"] = 1
    rc, out, err = ctx.invoke(jcs(req).encode("utf-8"))
    resp = json.loads(out.decode("utf-8"))
    ctx.eq(rc, 1, "exit code 1")
    ctx.envelope(resp, "req-ag42", "parse_validate", False)
    e = ctx.error(resp, "AGENT-ERR-SCHEMA")
    ctx.eq(e.get("details", {}).get("stage"), 2, "extra envelope member stage 2")


def c_parameters_schema(ctx: Ctx):
    probes = [
        ("unknown-param", "query_symbols", {"source_revision": ctx.rev["main"], "module": None, "mode": "fast"}),
        ("missing-source", "parse_validate", {}),
        ("missing-filter", "run_tests", {"source_revision": ctx.rev["main"]}),
        ("bad-enum", "query_references", {"source_revision": ctx.rev["main"], "symbol_id": MAIN_ID, "direction": "sideways"}),
        ("wrong-type", "query_symbols", {"source_revision": ctx.rev["main"], "module": 7}),
    ]
    for name, op, params in probes:
        rid = "req-ag43-" + name
        rc, out, err, resp = ctx.call(rid, op, params)
        ctx.eq(rc, 1, name + " exit code 1")
        ctx.envelope(resp, rid, op, False)
        e = ctx.error(resp, "AGENT-ERR-SCHEMA")
        ctx.eq(e.get("details", {}).get("stage"), 4, name + " stage 4")


def c_malformed_json(ctx: Ctx):
    bodies = [
        b'{"a":1,"a":2}',
        b'{"a":1} trailing',
        b"{",
        b"not json",
        ctx.req("req-ag44", "parse_validate", {"source": SOURCE}).replace(
            b'"source":"', b'"source":"dup","source":"'
        ),
    ]
    for index, body in enumerate(bodies):
        rc, out, err = ctx.invoke(body)
        resp = json.loads(out.decode("utf-8"))
        ctx.eq(rc, 1, "body %d exit code 1" % index)
        ctx.eq(resp.get("ok"), False, "body %d ok false" % index)
        ctx.eq(resp.get("request_id"), "req-invalid", "body %d request_id req-invalid" % index)
        ctx.eq(resp.get("op"), None, "body %d op null" % index)
        ctx.eq(resp.get("record_kind"), "themis.agent_response.v1", "body %d response record_kind" % index)
        ctx.eq(resp.get("schema_version"), "1.0", "body %d schema_version" % index)
        ctx.eq(resp.get("canonicalization_version"), "jcs-rfc8785-1", "body %d canonicalization_version" % index)
        e = ctx.error(resp, "AGENT-ERR-SCHEMA")
        ctx.eq(e.get("details", {}).get("stage"), 1, "body %d stage 1" % index)
        violations = e.get("details", {}).get("violations")
        ctx.chk(isinstance(violations, list) and len(violations) > 0, "body %d violations non-empty" % index)


def c_error_closed_set(ctx: Ctx):
    probes = [
        ("req-ag45-a", "query_symbols", {"source_revision": "sha256:" + "0" * 64, "module": None}, "AGENT-ERR-NOT-FOUND"),
        ("req-ag45-b", "query_symbols", {"source_revision": ctx.rev["main"], "module": None, "mode": "fast"}, "AGENT-ERR-SCHEMA"),
        ("req-ag45-c", "apply_typed_patch", {"source_revision": ctx.rev["main"], "patches": [{"op": "replace", "target": {"path": "policy/p.md"}, "text": "x", "expected_old_hash": None}]}, "AGENT-ERR-UNAUTHORIZED"),
        ("req-ag45-d", "run_compiler", {"source_revision": ctx.rev["main"], "target": "bytecode", "optimization": "none"}, "AGENT-ERR-UNSUPPORTED"),
    ]
    for rid, op, params, expected in probes:
        rc, out, err, resp = ctx.call(rid, op, params)
        ctx.eq(rc, 1, rid + " exit code 1")
        ctx.envelope(resp, rid, op, False)
        if expected:
            e = ctx.error(resp, expected)
        else:
            e = ctx.error(resp, resp["error"]["code"])
        ctx.eq(sorted(resp["error"].keys()), ["code", "details", "message"], rid + " error exactly three keys")


AUTH_CASES = [
    ("AUTH-01", "N-02", "policy/THEMIS-GOVERNANCE-POLICY.md", "promotion policy", "apply_typed_patch target.path"),
    ("AUTH-02", "N-03", "evidence/e.json", "assurance evidence", "apply_typed_patch target.path"),
    ("AUTH-03", "N-04", "tir/module.tir", "canonical TIR", "apply_typed_patch target.path"),
    ("AUTH-04", "N-05", "report/r.json", "translator report", "apply_typed_patch target.path"),
    ("AUTH-05", "N-06", "runtime/generation.json", "runtime generation", "apply_typed_patch target.path"),
    ("AUTH-06", "N-07", "governance/review.md", "governance review record", "apply_typed_patch target.path"),
    ("AUTH-07", "N-01", "main.ans", "ANS source", "apply_typed_patch target.path whole-file"),
    ("AUTH-08", "N-01", "/etc/passwd", "ANS source", "apply_typed_patch target.path absolute"),
    ("AUTH-09", "N-01", "a/../b.ans", "ANS source", "apply_typed_patch target.path traversal"),
]


def make_auth_case(entry: str, path: str, resource: str):
    def run(ctx: Ctx):
        rid = "req-" + entry.lower()
        params = {
            "source_revision": ctx.rev["main"],
            "patches": [
                {
                    "op": "replace",
                    "target": {"path": path},
                    "text": "updated",
                    "expected_old_hash": None,
                }
            ],
        }
        rc, out, err, resp = ctx.call(rid, "apply_typed_patch", params)
        ctx.eq(rc, 1, "exit code 1")
        ctx.envelope(resp, rid, "apply_typed_patch", False)
        e = ctx.error(resp, "AGENT-ERR-UNAUTHORIZED")
        ctx.eq(e.get("details", {}).get("negative_list_entry"), entry, "details.negative_list_entry")
        ctx.eq(e.get("details", {}).get("resource"), resource, "details.resource")

    return run


def c_determinism(ctx: Ctx):
    bodies = [
        ctx.req("req-det-a", "parse_validate", {"source": SOURCE}),
        ctx.req("req-det-b", "run_compiler", {"source_revision": ctx.rev["main"], "target": "tir", "optimization": "none"}),
        ctx.req("req-det-c", "semantic_diff", {"base_source_revision": ctx.rev["main"], "target_source_revision": ctx.rev["semantic"]}),
        ctx.req("req-det-d", "apply_typed_patch", {"source_revision": ctx.rev["main"], "patches": [{"op": "replace", "target": {"symbol_id": MAIN_ID}, "text": "entry", "expected_old_hash": None}]}),
        ctx.req("req-det-e", "run_tests", {"source_revision": ctx.rev["main"], "filter": None}),
    ]
    for body in bodies:
        rid = json.loads(body.decode("utf-8"))["request_id"]
        rc1, out1, err1 = ctx.invoke_stdin(body)
        rc2, out2, err2 = ctx.invoke_stdin(body)
        ctx.eq(rc1, 0, rid + " first exit 0")
        ctx.eq(rc2, 0, rid + " second exit 0")
        ctx.eq(err1, "", rid + " first stderr empty")
        ctx.eq(err2, "", rid + " second stderr empty")
        ctx.chk(out1 == out2, rid + " responses byte-identical")
        text = out1.decode("utf-8")
        ctx.chk("duration_ms" not in text, rid + " no duration_ms member")
        ctx.chk("timestamp" not in text, rid + " no timestamp member")
        ctx.chk(out1.endswith(b"\n") and out1.count(b"\n") == 1, rid + " single trailing newline")


def c_ndjson(ctx: Ctx):
    body_a = ctx.req("req-nd-a", "parse_validate", {"source": SOURCE})
    body_b = ctx.req("req-nd-b", "run_tests", {"source_revision": ctx.rev["main"], "filter": "verify"})
    rc, out, err = ctx.invoke_ndjson(body_a + b"\n\n" + body_b + b"\n")
    ctx.eq(rc, 0, "ndjson exit 0")
    ctx.eq(err, "", "ndjson stderr empty")
    lines = out.decode("utf-8").rstrip("\n").split("\n")
    ctx.eq(len(lines), 2, "two response lines")
    for line, rid, op in zip(lines, ["req-nd-a", "req-nd-b"], ["parse_validate", "run_tests"]):
        resp = json.loads(line)
        ctx.envelope(resp, rid, op, True)
    ctx.eq(json.loads(lines[1])["result"]["totals"].get("passed"), 1, "second ndjson request result")
    bad = ctx.req("req-nd-bad", "delete_file", {})
    rc, out, err = ctx.invoke_ndjson(body_a + b"\n" + bad + b"\n")
    ctx.eq(rc, 1, "ndjson with one error exits 1")
    lines = out.decode("utf-8").rstrip("\n").split("\n")
    ctx.eq(len(lines), 2, "two response lines with error")
    ctx.eq(json.loads(lines[0]).get("ok"), True, "first line ok true")
    resp_bad = json.loads(lines[1])
    ctx.envelope(resp_bad, "req-nd-bad", "delete_file", False)
    ctx.error(resp_bad, "AGENT-ERR-UNKNOWN-OP")


def c_cli_contract(ctx: Ctx):
    rc, out, err = ctx._run([str(BIN), "--unknown-flag"])
    ctx.eq(rc, 2, "unknown flag exit 2")
    ctx.eq(out, b"", "usage error stdout empty")
    ctx.chk("usage:" in err, "usage message on stderr")
    rc, out, err = ctx._run([str(BIN), "--request"])
    ctx.eq(rc, 2, "missing request value exit 2")
    rc, out, err = ctx._run([str(BIN), "--request", "/no/such/request.json"])
    ctx.eq(rc, 2, "missing request file exit 2")
    rc, out, err = ctx._run([str(BIN), "--request", "-", "--ndjson"])
    ctx.eq(rc, 2, "both modes exit 2")
    body = ctx.req("req-ag49", "query_symbols", {"source_revision": ctx.rev["main"], "module": None})
    rc, out, err = ctx.invoke(body)
    ctx.eq(rc, 0, "source-root request exit 0")
    ctx.chk(str(ctx.root_dir) not in out.decode("utf-8"), "no host path in response")
    ctx.eq(err, "", "stderr empty")


case("AG01", "parse_validate valid source returns canonical revision and envelope", "THEMIS-AGENT-001 2, 5, 7; AG-VR-01, 06", c_parse_valid)
case("AG02", "parse_validate invalid source returns ok=true with valid=false and diagnostics", "THEMIS-AGENT-001 3, 5.2, 15.3; AG-VR-17", c_parse_invalid)
case("AG03", "parse_validate remediation projection has nullable span.file", "THEMIS-AGENT-001 1, 15; AG-VR-16", c_parse_remediation)
case("AG04", "query_symbols returns sorted closed symbols and module filter", "THEMIS-AGENT-001 5, 5.2; AG-VR-18", c_query_symbols)
case("AG05", "query_symbols missing revision returns AGENT-ERR-NOT-FOUND", "THEMIS-AGENT-001 3, 4, 5.2", c_query_symbols_not_found)
case("AG06", "query_references outgoing/incoming with call and declaration kinds", "THEMIS-AGENT-001 5; AG-VR-18", c_query_references)
case("AG07", "query_call_graph directions, nodes, edges and missing root", "THEMIS-AGENT-001 5", c_query_call_graph)
case("AG08", "query_dependencies call, capability, effect and type kinds", "THEMIS-AGENT-001 5", c_query_dependencies)
case("AG09", "inspect_types functions plus record, enum and const declarations", "THEMIS-AGENT-001 5", c_inspect_types)
case("AG10", "inspect_effects_capabilities lists effects, capabilities and regions", "THEMIS-AGENT-001 5", c_inspect_effects)
case("AG11", "inspect_ownership_lifetimes owned, borrowed and moved entries", "THEMIS-AGENT-001 5", c_inspect_ownership)
case("AG12", "apply_typed_patch symbol replace roundtrip with old/new hashes and new revision", "THEMIS-AGENT-001 6.2, 9; AG-VR-08, 09, 10", c_patch_symbol_roundtrip)
case("AG13", "apply_typed_patch span replace with matching expected_old_hash", "THEMIS-AGENT-001 6.2, 9; AG-VR-09", c_patch_span)
case("AG14", "apply_typed_patch expected_old_hash mismatch rejected atomically", "THEMIS-AGENT-001 9; AG-VR-10", c_patch_hash_mismatch)
case("AG15", "apply_typed_patch invalid patch records rejected at schema stage 4", "THEMIS-AGENT-001 3, 9; AG-VR-09", c_patch_invalid_records)
case("AG16", "apply_typed_patch revalidate failure rejected atomically with diagnostics", "THEMIS-AGENT-001 9; AG-VR-10", c_patch_revalidate_atomic)
case("AG17", "apply_typed_patch unknown relative path and out-of-range span rejected", "THEMIS-AGENT-001 6.2, 9; AG-VR-08", c_patch_unknown_targets)
case("AG18", "semantic_diff wording-only change stays textual and semantically equivalent", "THEMIS-AGENT-001 8; AG-VR-11", c_diff_wording)
case("AG19", "semantic_diff separates semantic and textual sections with closed classes", "THEMIS-AGENT-001 8; AG-VR-11", c_diff_separation)
case("AG20", "semantic_diff detects retype signature and type facts as contract_change", "THEMIS-AGENT-001 8; AG-VR-11", c_diff_retype)
case("AG21", "run_compiler target tir none and tir-opt return digest record and 0.0.8", "THEMIS-AGENT-001 5.2; AG-VR-15", c_run_compiler_tir)
case("AG23", "run_compiler type failure returns ok=true success=false with diagnostics", "THEMIS-AGENT-001 3, 5.2; AG-VR-17", c_run_compiler_failure)
case("AG24", "run_compiler bytecode and native-arm64 return AGENT-ERR-UNSUPPORTED", "THEMIS-AGENT-001 4, 5", c_run_compiler_unsupported)
case("AG25", "run_verifier canonical TIR returns verifier, sorted claims and evidence refs", "THEMIS-AGENT-001 5, 5.2; AG-VR-17", c_run_verifier)
case("AG26", "run_verifier rejects non-canonical and invalid canonical TIR", "THEMIS-AGENT-001 5.2; AG-VR-13", c_run_verifier_rejects)
case("AG28", "run_tests returns totals and no failures on valid source", "THEMIS-AGENT-001 5; AG-VR-17", c_run_tests)
case("AG30", "run_tests filter and invalid source failure rows", "THEMIS-AGENT-001 5; AG-VR-17", c_run_tests_filter_and_failure)
case("AG31", "query_diagnostics_remediation pins schema 1.2, registry 0.0.5 and four grades", "THEMIS-AGENT-001 1, 12; AG-VR-16", c_diagnostics_remediation)
case("AG32", "query_diagnostics_remediation unregistered code rejected at stage 7", "THEMIS-AGENT-001 12; AG-VR-16", c_diagnostics_unregistered)
case("AG33", "tir_validate_canonicalize canonical TIR returns hash, canonical_tir and provenance", "THEMIS-AGENT-001 10; AG-VR-13, 15", c_tir_canonical_ok)
case("AG34", "tir_validate_canonicalize rejects non-canonical and invalid TIR", "THEMIS-AGENT-001 10; AG-VR-13", c_tir_canonical_reject)
case("AG36", "tir_validate_canonicalize rejects TIR text at stage 4 and missing revision", "THEMIS-AGENT-001 1, 10; AG-VR-13", c_tir_text_rejected)
case("AG38", "translator_report and runtime_state_trace bridges return supported false", "THEMIS-AGENT-001 11; AG-VR-12", c_bridges)
case("AG39", "unknown op returns AGENT-ERR-UNKNOWN-OP with received_op", "THEMIS-AGENT-001 3, 4; AG-VR-02", c_unknown_op)
case("AG40", "schema_version and canonicalization_version mismatch rejected at stage 2", "THEMIS-AGENT-001 1, 3; AG-VR-01", c_schema_version_mismatch)
case("AG41", "missing or malformed request_id rejected at stage 2", "THEMIS-AGENT-001 2, 3; AG-VR-01, 06", c_missing_request_id)
case("AG42", "unknown envelope member rejected at stage 2", "THEMIS-AGENT-001 1, 3; AG-VR-01", c_envelope_extra_member)
case("AG43", "unknown, missing, mistyped or out-of-enum parameters rejected at stage 4", "THEMIS-AGENT-001 3, 5; AG-VR-03", c_parameters_schema)
case("AG44", "malformed JSON and duplicate members rejected at stage 1", "THEMIS-AGENT-001 3; AG-VR-01", c_malformed_json)
case("AG45", "error object is closed with three keys and a closed code enum", "THEMIS-AGENT-001 4; AG-VR-05", c_error_closed_set)
for _cid, _entry, _path, _resource, _where in AUTH_CASES:
    case(
        _cid,
        "authority negative %s: %s rejected with AGENT-ERR-UNAUTHORIZED" % (_entry, _where),
        "THEMIS-AGENT-001 6.1; AG-VR-14",
        make_auth_case(_entry, _path, _resource),
    )
case("AG46", "identical requests produce byte-identical responses with no varying members", "THEMIS-AGENT-001 7; AG-VR-06, 07", c_determinism)
case("AG48", "NDJSON loop handles two requests and an error line with exit codes", "THEMIS-AGENT-001 7; AG-VR-06", c_ndjson)
case("AG49", "CLI usage errors exit 2 and source-root responses carry no host path", "THEMIS-AGENT-001 1, 7; AG-VR-07", c_cli_contract)


# ---------------------------------------------------------------------------
# Runner
# ---------------------------------------------------------------------------


def run() -> int:
    build_binary()
    schema = load_schema()
    with tempfile.TemporaryDirectory(prefix="themis-agent-suite-") as tmp:
        tmp_path = Path(tmp)
        root_dir = tmp_path / "root"
        tmp_dir = tmp_path / "requests"
        root_dir.mkdir()
        tmp_dir.mkdir()
        ctx = Ctx(root_dir, tmp_dir, schema)
        results = []
        for entry in CASES:
            ctx.checks = []
            error = None
            try:
                entry["fn"](ctx)
            except Exception as exc:  # noqa: BLE001
                error = "%s: %s" % (type(exc).__name__, exc)
                ctx.chk(False, "unexpected exception: " + error)
            passed = len(ctx.checks) > 0 and all(ok for _, ok in ctx.checks) and error is None
            checks = [{"check": label, "ok": bool(ok)} for label, ok in ctx.checks]
            results.append(
                {
                    "id": entry["id"],
                    "title": entry["title"],
                    "spec": entry["spec"],
                    "passed": passed,
                    "checks": checks,
                    "error": error,
                }
            )
            failed = [label for label, ok in ctx.checks if not ok]
            if passed:
                print("PASS %s %s (%d checks)" % (entry["id"], entry["title"], len(ctx.checks)))
            else:
                print("FAIL %s %s" % (entry["id"], entry["title"]))
                for label in failed:
                    print("    check failed: %s" % label)
                if error:
                    print("    error: %s" % error)
    total = len(results)
    passed = sum(1 for r in results if r["passed"])
    write_results(results)
    if passed == total:
        print("ALL %d CASES PASS" % total)
        return 0
    print("%d/%d CASES PASS, %d FAILED" % (passed, total, total - passed))
    return 1


def write_results(results: list[dict]) -> None:
    total = len(results)
    passed = sum(1 for r in results if r["passed"])
    deterministic = {
        "suite": "themis-agent",
        "total": total,
        "passed": passed,
        "failed": total - passed,
        "cases": results,
    }
    RESULTS_JSON.write_text(jcs(deterministic) + "\n", encoding="utf-8")
    lines = [
        "# Agent API v1 conformance suite results",
        "",
        "Deterministic record of the last run; no timestamps, paths or process ids.",
        "",
        "- Total: %d" % total,
        "- Passed: %d" % passed,
        "- Failed: %d" % (total - passed),
        "",
        "| Case | Title | Result | Checks | Spec |",
        "|---|---|---|---|---|",
    ]
    for r in results:
        lines.append(
            "| %s | %s | %s | %d | %s |"
            % (
                r["id"],
                r["title"],
                "PASS" if r["passed"] else "FAIL",
                len(r["checks"]),
                r["spec"],
            )
        )
    lines.append("")
    RESULTS_MD.write_text("\n".join(lines), encoding="utf-8")


if __name__ == "__main__":
    sys.exit(run())
