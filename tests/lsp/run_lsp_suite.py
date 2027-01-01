# SPDX-License-Identifier: Apache-2.0
"""Independent stdio JSON-RPC conformance suite for themis-lsp.

Run from any directory:

    python3 tests/lsp/run_lsp_suite.py

The suite spawns compiler/target/debug/themis-lsp (building it first when the
binary is missing), speaks JSON-RPC 2.0 over its stdio pipes with its own
Content-Length framing client, and compares observed diagnostics with
`themis-check --json` on the same file.  It writes deterministic RESULTS.json
and RESULTS.md next to this script (no timestamps, no absolute paths).

ASCII only, Python standard library only.
"""

from __future__ import annotations

import json
import os
import queue
import shutil
import subprocess
import sys
import tempfile
import threading
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
LSP_BIN = ROOT / "compiler" / "target" / "debug" / "themis-lsp"
CHECK_BIN = ROOT / "compiler" / "target" / "debug" / "themis-check"
PARSE_BIN = ROOT / "compiler" / "target" / "debug" / "themis-parse"
FRAME_TIMEOUT = 3.0
SILENT_WAIT = 2.0
SEVERITY_TO_LSP = {"error": 1, "warning": 2, "info": 3, "hint": 4}

TMP_ROOT = ""

VALID_TEXT = """module M id "diag.fixture" generation 1 aliasing tree_borrows do
  fn f () -> Int effects none do
    ret 1
  end
end
"""

SYN_TEXT = """module M id "diag.fixture" generation 1 aliasing tree_borrows do
  fn f () -> Int effects none do
    let x = )
    ret 0
  end
end
"""

TYP_TEXT = """module M id "diag.fixture" generation 1 aliasing tree_borrows do
  fn f () -> Int effects none do
    let x: Int = true
    ret x
  end
end
"""

MULTI_TEXT = """module M id "diag.fixture" generation 1 aliasing tree_borrows do
  fn f () -> Int effects none do
    let a: Int = true
    let b: Bool = 1
    let c: Bool = 2
    ret a
  end
end
"""

DUP_TEXT = """module m id "themis.ty.negative.typ_duplicate_decl" generation 1 aliasing tree_borrows do
  fn same () -> Int effects none do
    ret 1
  end
  fn same () -> Int effects none do
    ret 2
  end
end
"""

NONASCII_TEXT = """module M id "diag.fixture" generation 1 aliasing tree_borrows do
  fn f () -> Int effects none do
    ret \u00e9
  end
end
"""

CALC_TEXT = """module Calc id "lsp.calc" generation 1 aliasing tree_borrows do
  record point { x: Int, y: Int }
  enum color { red, green, blue }
  enum outcome { good(Int), bad }
  const limit: Int = 10 budget 30
  capability net
  grant net at boundary main
  trait showable do
    fn show (v: Int) -> Int effects none
  end
  impl showable for Int do
    fn show (v: Int) -> Int effects none do
      ret v
    end
  end
  fn combine (a: Int, b: Int) -> Int effects none do
    let total: Int = a add b
    ret total
  end
  fn use_all (p: point, c: color) -> Int effects none do
    let here: point = p
    let n: Int = here.x
    let m: Int = limit
    ret combine(n, m)
  end
  fn paint () -> color effects none do
    ret green
  end
  fn classify (c: color) -> Int effects none do
    ret match c { red -> 1, green -> 2, blue -> 3 }
  end
  fn unwrap_or (r: outcome) -> Int effects none do
    ret match r { good(v) -> v, bad -> 0 }
  end
  fn size (t: Text) -> Int effects none do
    ret text_len(t)
  end
end
"""

BROKEN_TEXT = """module Broken id "lsp.broken" generation 1 aliasing tree_borrows do
  fn combine (a: Int, b: Int) -> Int effects none do
    let sum: Int = a add b
    ret sum
  end
  fn main () -> Int effects none do
    let ready: Int = 1
    ret combine(ready, 2
  end
  fn tail () -> Int effects none do
    let only_here: Int = 1
    ret onl
  end
end
"""

TRUNCATED_TEXT = """module Cut id "lsp.cut" generation 1 aliasing tree_borrows do
  fn work (x: Int) -> Int effects none do
    let partial: Int = x
    ret partial"""

DOT_TEXT = """module Dot id "lsp.dot" generation 1 aliasing tree_borrows do
  fn f () -> Int effects none do
    ret nope.
  end
end
"""

RENAME_V1 = """module Rename id "lsp.rename" generation 1 aliasing tree_borrows do
  fn old_fn (x: Int) -> Int effects none do
    ret x
  end
end
"""

RENAME_V2 = """module Rename id "lsp.rename" generation 1 aliasing tree_borrows do
  fn new_fn (y: Int) -> Int effects none do
    ret y
  end
end
"""

# Built from escape sequences so this runner stays ASCII-only.
UNICODE_TEXT = """module Uni id "lsp.uni" generation 1 aliasing tree_borrows do
  fn combine (a: Int, b: Int) -> Int effects none do
    ret a add b
  end
  fn main () -> Int effects none do
    let msg: Text = "h\u00e9llo \U0001F600"
    ret combine(text_len("\U0001F600"), combine(1, 2))
  end
  fn tail () -> Int effects none do
    let total: Int = 7
    ret "\U0001F600\U0001F600" t
  end
end
"""

WS_MAIN_TEXT = """module WsMain id "lsp.ws.main" generation 1 aliasing tree_borrows do
  fn alpha_helper (x: Int) -> Int effects none do
    ret x
  end
end
"""

WS_UTIL_TEXT = """module WsLib id "lsp.ws.lib" generation 1 aliasing tree_borrows do
  record beta_thing { field_one: Int }
  fn beta_helper (v: beta_thing) -> Int effects none do
    ret v.field_one
  end
end
"""

WS_IGNORED_TEXT = """module Ignored id "lsp.ws.ignored" generation 1 aliasing tree_borrows do
  fn ignored_target_fn () -> Int effects none do
    ret 1
  end
end
"""

WS_OPEN_INSERT = """  fn gamma_open () -> Int effects none do
    ret 3
  end
"""


def sized_source(module_name: str, fn_name: str, size: int) -> str:
    """Valid module source padded with a leading comment to exactly `size` ASCII bytes."""
    body = (
        'module %s id "lsp.budget.%s" generation 1 aliasing tree_borrows do\n'
        "  fn %s () -> Int effects none do\n"
        "    ret 0\n"
        "  end\n"
        "end\n"
    ) % (module_name, module_name, fn_name)
    pad = size - len(body) - 4
    if pad < 0:
        raise ValueError("size %d too small for source of %d bytes" % (size, len(body)))
    source = "// " + "x" * pad + "\n" + body
    if len(source) != size:
        raise AssertionError("sized_source length %d != %d" % (len(source), size))
    return source

LSP_SYMBOL_KINDS = {
    "module": 2,
    "fn": 12,
    "record": 23,
    "enum": 10,
    "trait": 11,
    "impl": 5,
    "capability": 19,
    "grant": 7,
    "const": 14,
    "generic_param": 26,
    "param": 13,
    "field": 8,
    "variant": 22,
    "local": 13,
}

FIXTURE_TEXT = {
    "valid": VALID_TEXT,
    "syn": SYN_TEXT,
    "typ": TYP_TEXT,
    "multi": MULTI_TEXT,
    "dup": DUP_TEXT,
    "nonascii": NONASCII_TEXT,
    "space": VALID_TEXT,
    "empty": "",
    "calc": CALC_TEXT,
    "broken": BROKEN_TEXT,
    "truncated": TRUNCATED_TEXT,
    "dot": DOT_TEXT,
    "rename": RENAME_V1,
    "unicode": UNICODE_TEXT,
}


def sanitize(value) -> str:
    text = str(value)
    for prefix, token in (
        (TMP_ROOT, "<tmp>"),
        (str(ROOT), "<repo>"),
        (str(Path.home()), "<home>"),
    ):
        if prefix and prefix not in (".", "/"):
            text = text.replace(prefix, token)
    return text


def brief(value) -> str:
    try:
        text = json.dumps(value, separators=(",", ":"), sort_keys=True)
    except Exception:
        text = repr(value)
    if len(text) > 240:
        text = text[:240] + "..."
    return text


def find_cargo() -> str:
    found = shutil.which("cargo")
    if found:
        return found
    fallback = Path.home() / ".cargo" / "bin" / "cargo"
    if fallback.exists():
        return str(fallback)
    raise SystemExit("FAIL: cargo not found on PATH or in ~/.cargo/bin")


def source_newer_than(binary: Path, crate_dirs) -> bool:
    if not binary.exists():
        return True
    binary_mtime = binary.stat().st_mtime
    for crate_dir in crate_dirs:
        base = ROOT / "compiler" / "crates" / crate_dir
        if not base.exists():
            continue
        for path in base.rglob("*"):
            if path.is_file() and path.suffix in (".rs", ".toml") and "target" not in path.parts:
                if path.stat().st_mtime > binary_mtime:
                    return True
    return False


def ensure_binaries() -> None:
    manifest = str(ROOT / "compiler" / "Cargo.toml")
    lsp_sources = ("lsp", "parser", "lexer", "typeck", "tir")
    check_sources = ("typeck", "parser", "lexer", "tir")
    parse_sources = ("parser", "lexer")
    jobs = []
    if source_newer_than(LSP_BIN, lsp_sources):
        jobs.append(["-p", "themis-lsp", "--bin", "themis-lsp"])
    if source_newer_than(CHECK_BIN, check_sources):
        jobs.append(["-p", "themis-typeck", "--bin", "themis-check"])
    if source_newer_than(PARSE_BIN, parse_sources):
        jobs.append(["-p", "themis-parser", "--bin", "themis-parse"])
    for job in jobs:
        cmd = [find_cargo(), "build", "-q", "--manifest-path", manifest] + job
        proc = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True, timeout=1800)
        if proc.returncode != 0:
            sys.stdout.write(proc.stdout)
            sys.stderr.write(proc.stderr)
            raise SystemExit("FAIL: cargo build %s failed (rc=%d)" % (" ".join(job), proc.returncode))


class Rec:
    def __init__(self) -> None:
        self.checks = []
        self.notes = []
        self.deviations = []

    def ok(self, name: str, condition: bool, detail=None) -> bool:
        entry = {"check": name, "ok": bool(condition)}
        if detail is not None:
            entry["detail"] = sanitize(detail if isinstance(detail, str) else brief(detail))
        self.checks.append(entry)
        return bool(condition)

    def note(self, text: str) -> None:
        self.notes.append(sanitize(text))

    def dev(self, items) -> None:
        for item in items:
            text = sanitize(item)
            if text not in self.deviations:
                self.deviations.append(text)


def frame_bytes(message) -> bytes:
    body = json.dumps(message, separators=(",", ":"), ensure_ascii=False).encode("utf-8")
    return b"Content-Length: %d\r\n\r\n" % len(body) + body


def req(req_id, method: str, params=None) -> dict:
    message = {"jsonrpc": "2.0", "id": req_id, "method": method}
    if params is not None:
        message["params"] = params
    return message


def notif(method: str, params=None) -> dict:
    message = {"jsonrpc": "2.0", "method": method}
    if params is not None:
        message["params"] = params
    return message


def did_open(uri: str, version: int, text: str) -> dict:
    return notif(
        "textDocument/didOpen",
        {
            "textDocument": {
                "uri": uri,
                "languageId": "themis",
                "version": version,
                "text": text,
            }
        },
    )


def did_change(uri: str, version: int, text: str) -> dict:
    return notif(
        "textDocument/didChange",
        {
            "textDocument": {"uri": uri, "version": version},
            "contentChanges": [{"text": text}],
        },
    )


def did_close(uri: str) -> dict:
    return notif("textDocument/didClose", {"textDocument": {"uri": uri}})


def path_to_uri(path: str) -> str:
    if path.startswith("file://"):
        return path
    out = "file://"
    for byte in path.encode("utf-8"):
        printable = (
            48 <= byte <= 57 or 65 <= byte <= 90 or 97 <= byte <= 122 or byte in b"-._~/"
        )
        out += chr(byte) if printable else "%%%02X" % byte
    return out


def lsp_range(span: dict) -> dict:
    return {
        "start": {
            "line": span["start_line"] - 1,
            "character": span["start_col"] - 1,
        },
        "end": {
            "line": span["end_line"] - 1,
            "character": span["end_col"] - 1,
        },
    }


def byte_offset(text: str, needle: str, occurrence: int = 0) -> int:
    """Character index of the `occurrence`-th occurrence of `needle`."""
    pos = -1
    for _ in range(occurrence + 1):
        pos = text.find(needle, pos + 1)
        if pos < 0:
            raise AssertionError("needle %r occurrence %d not found" % (needle, occurrence))
    return pos


def utf16_position(text: str, offset: int) -> dict:
    """LSP position of a Python character index, counting UTF-16 code units."""
    before = text[:offset]
    line = before.count("\n")
    line_start = before.rfind("\n") + 1
    segment = before[line_start:]
    character = len(segment.encode("utf-16-le")) // 2
    return {"line": line, "character": character}


def utf16_range(text: str, start: int, end: int) -> dict:
    return {"start": utf16_position(text, start), "end": utf16_position(text, end)}


def token_range(text: str, needle: str, occurrence: int = 0, name: str = None) -> dict:
    """UTF-16 range of `name` inside the `occurrence`-th `needle`."""
    needle_start = byte_offset(text, needle, occurrence)
    name = name or needle
    relative = needle.index(name)
    start = needle_start + relative
    return utf16_range(text, start, start + len(name))


def range_key(value: dict) -> tuple:
    return (value["start"]["line"], value["start"]["character"])


def range_contains(outer, inner) -> bool:
    if not isinstance(outer, dict) or not isinstance(inner, dict):
        return False
    def pos(value):
        return (value.get("line"), value.get("character"))
    return pos(outer.get("start")) <= pos(inner.get("start")) and pos(inner.get("end")) <= pos(outer.get("end"))


def flatten_document_symbols(nodes, parent_id=None, depth=0) -> list:
    """Pre-order flatten of DocumentSymbol[] with parent symbol ids."""
    out = []
    for node in nodes or []:
        data = node.get("data") if isinstance(node, dict) else None
        data = data if isinstance(data, dict) else {}
        out.append({"node": node, "parent_id": parent_id, "depth": depth, "data": data})
        out.extend(flatten_document_symbols(node.get("children") if isinstance(node, dict) else [], data.get("symbolId"), depth + 1))
    return out


def parse_symbols(path: Path) -> list:
    proc = subprocess.run(
        [str(PARSE_BIN), "--json", str(path)],
        cwd=str(ROOT),
        capture_output=True,
        text=True,
        timeout=60,
    )
    if proc.returncode != 0:
        raise AssertionError("themis-parse failed rc=%d: %s" % (proc.returncode, proc.stderr.strip()[:200]))
    document = json.loads(proc.stdout)
    if not document.get("ok"):
        raise AssertionError("themis-parse reported ok=false for %s" % path.name)
    symbols = document.get("symbols")
    if not isinstance(symbols, list):
        raise AssertionError("themis-parse --json has no symbols list")
    return symbols


def project(diag: dict) -> dict:
    projected = {
        "range": lsp_range(diag["span"]),
        "severity": SEVERITY_TO_LSP.get(diag.get("severity"), 1),
        "code": diag.get("code"),
        "source": "themis-lang",
        "message": diag.get("rendered"),
        "data": diag,
    }
    related = diag.get("related") or []
    if related:
        items = []
        for rel in related:
            rel_code = rel.get("code") if isinstance(rel, dict) and isinstance(rel.get("code"), str) else diag.get("code")
            items.append(
                {
                    "location": {
                        "uri": path_to_uri(rel.get("file", "")),
                        "range": lsp_range(rel),
                    },
                    "message": "related: " + str(rel_code),
                }
            )
        projected["relatedInformation"] = items
    return projected


def projection_deviations(diag) -> list:
    if not isinstance(diag, dict):
        return ["diagnostic is not an object"]
    devs = []
    allowed = {"range", "severity", "code", "source", "message", "data", "relatedInformation"}
    extra = sorted(set(diag) - allowed)
    if extra:
        devs.append("unexpected fields: %s" % ",".join(extra))
    for key in ("range", "severity", "code", "source", "message", "data"):
        if key not in diag:
            devs.append("missing field %s" % key)
    if devs:
        return devs
    data = diag["data"]
    if not isinstance(data, dict):
        return ["data is not an object"]
    if data.get("schema_version") != "1.2":
        devs.append("data.schema_version is %r, expected 1.2" % data.get("schema_version"))
    span = data.get("span")
    if not isinstance(span, dict) or not all(
        key in span for key in ("start_line", "start_col", "end_line", "end_col")
    ):
        devs.append("data.span is incomplete")
    elif diag["range"] != lsp_range(span):
        devs.append("range does not equal zero-based projection of data.span")
    severity = data.get("severity")
    if severity not in SEVERITY_TO_LSP:
        devs.append("data.severity %r is not error/warning/info/hint" % severity)
    elif diag["severity"] != SEVERITY_TO_LSP[severity]:
        devs.append("severity does not match data.severity mapping")
    if diag["code"] != data.get("code"):
        devs.append("code does not equal data.code")
    if diag["message"] != data.get("rendered"):
        devs.append("message does not equal data.rendered")
    if diag["source"] != "themis-lang":
        devs.append("source is not themis-lang")
    related = data.get("related") or []
    if related:
        info = diag.get("relatedInformation")
        if not isinstance(info, list) or len(info) != len(related):
            devs.append("relatedInformation does not match data.related entries")
        else:
            for index, (item, rel) in enumerate(zip(info, related)):
                rel_code = rel.get("code") if isinstance(rel, dict) and isinstance(rel.get("code"), str) else data.get("code")
                expected = {
                    "location": {
                        "uri": path_to_uri(rel.get("file", "")),
                        "range": lsp_range(rel),
                    },
                    "message": "related: " + str(rel_code),
                }
                if item != expected:
                    devs.append("relatedInformation[%d] deviates from data.related" % index)
    elif "relatedInformation" in diag:
        devs.append("relatedInformation present while data.related is empty")
    return devs


class Lsp:
    def __init__(self) -> None:
        self.proc = subprocess.Popen(
            [str(LSP_BIN)],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            cwd=str(ROOT),
        )
        self.frames = queue.Queue()
        self.bad_frames = []
        self.stderr_text = ""
        self._stdout_thread = threading.Thread(target=self._read_stdout, daemon=True)
        self._stderr_thread = threading.Thread(target=self._read_stderr, daemon=True)
        self._stdout_thread.start()
        self._stderr_thread.start()

    def _read_stdout(self) -> None:
        stream = self.proc.stdout
        try:
            while True:
                headers = {}
                complete = False
                for _ in range(64):
                    line = stream.readline()
                    if not line:
                        return
                    if line in (b"\n", b"\r\n"):
                        complete = True
                        break
                    text = line.decode("ascii", errors="replace").strip()
                    if ":" in text:
                        name, value = text.split(":", 1)
                        headers[name.strip().lower()] = value.strip()
                if not complete:
                    self.bad_frames.append("more than 64 header lines from server")
                    return
                length = headers.get("content-length")
                if length is None or not length.isdigit():
                    self.bad_frames.append("missing or invalid Content-Length from server")
                    return
                size = int(length)
                body = b""
                while len(body) < size:
                    chunk = stream.read(size - len(body))
                    if not chunk:
                        return
                    body += chunk
                try:
                    message = json.loads(body.decode("utf-8"))
                except Exception as exc:
                    self.bad_frames.append("invalid JSON from server: %s" % exc)
                    continue
                self.frames.put(message)
        except Exception as exc:
            self.bad_frames.append("stdout reader error: %s" % exc)

    def _read_stderr(self) -> None:
        try:
            for line in self.proc.stderr:
                self.stderr_text += line.decode("utf-8", errors="replace")
        except Exception:
            pass

    def write_bytes(self, data: bytes) -> None:
        if self.proc.stdin is None or self.proc.stdin.closed:
            raise AssertionError("stdin is closed")
        self.proc.stdin.write(data)
        self.proc.stdin.flush()

    def send(self, message) -> None:
        self.write_bytes(frame_bytes(message))

    def send_batch(self, messages) -> None:
        self.write_bytes(b"".join(frame_bytes(message) for message in messages))

    def send_raw_body(self, body: bytes, include_length: bool = True, extra_headers: bytes = b"") -> None:
        if include_length:
            data = b"Content-Length: %d\r\n" % len(body) + extra_headers + b"\r\n" + body
        else:
            data = extra_headers + b"\r\n" + body
        self.write_bytes(data)

    def next_frame(self, timeout: float = FRAME_TIMEOUT):
        try:
            return self.frames.get(timeout=timeout)
        except queue.Empty:
            return None

    def expect_silent(self, seconds: float = SILENT_WAIT):
        frame = self.next_frame(seconds)
        if frame is not None:
            self.frames.put(frame)
        return frame

    def wait_exit(self, timeout: float = 4.0):
        try:
            code = self.proc.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            self.proc.wait()
            code = None
        self._stdout_thread.join(timeout=1.0)
        self._stderr_thread.join(timeout=1.0)
        return code

    def close(self, timeout: float = 3.0):
        try:
            if self.proc.stdin and not self.proc.stdin.closed:
                self.proc.stdin.close()
        except Exception:
            pass
        return self.wait_exit(timeout)


def initialize(lsp: Lsp, req_id: int = 1, root_uri=None) -> dict:
    lsp.send(
        req(
            req_id,
            "initialize",
            {
                "processId": None,
                "rootUri": root_uri,
                "capabilities": {},
                "clientInfo": {"name": "themis-lsp-conformance", "version": "0.0.1"},
            },
        )
    )
    return read_response(lsp, req_id)


def read_response(lsp: Lsp, req_id, timeout: float = FRAME_TIMEOUT) -> dict:
    frame = lsp.next_frame(timeout)
    if frame is None:
        raise AssertionError("no response for request %r within %.0fs" % (req_id, timeout))
    if "id" not in frame or frame.get("id") != req_id:
        raise AssertionError("expected response id %r, got %s" % (req_id, brief(frame)))
    return frame


def request(lsp: Lsp, req_id, method: str, params=None, timeout: float = FRAME_TIMEOUT) -> dict:
    lsp.send(req(req_id, method, params))
    return read_response(lsp, req_id, timeout)


def pos_params(uri: str, text: str, offset: int) -> dict:
    return {"textDocument": {"uri": uri}, "position": utf16_position(text, offset)}


def open_doc(lsp: Lsp, uri: str, text: str, version: int = 1, expect_clean: bool = False) -> dict:
    lsp.send(did_open(uri, version, text))
    params = read_publish(lsp)
    if expect_clean and params.get("diagnostics") != []:
        raise AssertionError("expected clean diagnostics for %s, got %s" % (uri, code_list(params.get("diagnostics") or [])))
    return params


def read_publish(lsp: Lsp, timeout: float = FRAME_TIMEOUT) -> dict:
    frame = lsp.next_frame(timeout)
    if frame is None:
        raise AssertionError("no frame within %.0fs, expected publishDiagnostics" % timeout)
    if frame.get("jsonrpc") != "2.0" or frame.get("method") != "textDocument/publishDiagnostics":
        raise AssertionError("expected publishDiagnostics envelope, got %s" % brief(frame))
    params = frame.get("params")
    if not isinstance(params, dict) or not isinstance(params.get("diagnostics"), list):
        raise AssertionError("malformed publishDiagnostics params: %s" % brief(frame))
    return params


def error_code(frame: dict):
    error = frame.get("error")
    if isinstance(error, dict):
        return error.get("code")
    return None


def open_session(rec=None) -> Lsp:
    lsp = Lsp()
    initialize(lsp)
    lsp.send(notif("initialized"))
    return lsp


def check_diagnostics(path: Path) -> list:
    proc = subprocess.run(
        [str(CHECK_BIN), "--json", str(path)],
        cwd=str(ROOT),
        capture_output=True,
        text=True,
        timeout=60,
    )
    if proc.returncode != 0:
        raise AssertionError("themis-check failed rc=%d: %s" % (proc.returncode, proc.stderr.strip()[:200]))
    document = json.loads(proc.stdout)
    diagnostics = document.get("diagnostics")
    if not isinstance(diagnostics, list):
        raise AssertionError("themis-check --json has no diagnostics list")
    return diagnostics


def record_projection(rec: Rec, label: str, diagnostics: list) -> None:
    problems = []
    for diag in diagnostics:
        problems.extend(projection_deviations(diag))
    rec.dev(problems)
    rec.ok("%s: section 6.2 field mapping" % label, not problems, "; ".join(problems) if problems else None)


def record_parity(rec: Rec, label: str, lsp_diagnostics: list, path: Path) -> None:
    internal = check_diagnostics(path)
    expected = [project(diag) for diag in internal]
    rec.ok(
        "%s: diagnostics equal themis-check --json projection" % label,
        lsp_diagnostics == expected,
        "server=%s check=%s" % (brief(lsp_diagnostics), brief(expected)),
    )


def code_list(diagnostics: list) -> str:
    return json.dumps([[d.get("code"), d.get("severity")] for d in diagnostics])


def fetch_diagnostics(env: dict, key: str, version: int = 1) -> list:
    lsp = Lsp()
    try:
        initialize(lsp)
        lsp.send(notif("initialized"))
        lsp.send(did_open(env["uris"][key], version, env["texts"][key]))
        return read_publish(lsp)["diagnostics"]
    finally:
        lsp.close()


def case_c01(env, rec: Rec) -> None:
    lsp = Lsp()
    try:
        frame = initialize(lsp)
        rec.ok("initialize response jsonrpc 2.0", frame.get("jsonrpc") == "2.0")
        rec.ok("initialize response echoes id 1", frame.get("id") == 1)
        result = frame.get("result")
        rec.ok("initialize result is object", isinstance(result, dict))
        result = result if isinstance(result, dict) else {}
        capabilities = result.get("capabilities")
        sync = capabilities.get("textDocumentSync") if isinstance(capabilities, dict) else None
        rec.ok("capabilities.textDocumentSync is 1 (Full)", sync == 1 and not isinstance(sync, bool), "observed=%r" % (sync,))
        rec.ok(
            "serverInfo is name themis-lsp version 0.0.1",
            result.get("serverInfo") == {"name": "themis-lsp", "version": "0.0.1"},
            result.get("serverInfo"),
        )
        rec.note("serverInfo=%s" % brief(result.get("serverInfo")))
    finally:
        lsp.close()


def case_c02(env, rec: Rec) -> None:
    lsp = Lsp()
    try:
        frame = initialize(lsp)
        rec.ok("initialize before initialized", frame.get("result") is not None)
        lsp.send(notif("initialized"))
        extra = lsp.expect_silent(SILENT_WAIT)
        rec.ok("initialized emits no frame within %.0fs" % SILENT_WAIT, extra is None, brief(extra) if extra else None)
    finally:
        lsp.close()


def case_c03(env, rec: Rec) -> None:
    uri = env["uris"]["valid"]
    lsp = open_session()
    try:
        lsp.send(did_open(uri, 1, VALID_TEXT))
        params = read_publish(lsp)
        rec.ok("publish uri matches opened uri", params.get("uri") == uri)
        rec.ok("publish version matches didOpen version 1", params.get("version") == 1, "observed=%r" % (params.get("version"),))
        rec.ok("valid program publishes empty diagnostics", params.get("diagnostics") == [], code_list(params.get("diagnostics") or []))
    finally:
        lsp.close()


def case_c04(env, rec: Rec) -> None:
    uri = env["uris"]["syn"]
    lsp = open_session()
    try:
        lsp.send(did_open(uri, 1, SYN_TEXT))
        params = read_publish(lsp)
        diagnostics = params.get("diagnostics") or []
        rec.ok("syntax error publishes at least one diagnostic", len(diagnostics) >= 1, len(diagnostics))
        rec.ok(
            "every diagnostic code is SYN-*",
            all(isinstance(d.get("code"), str) and d["code"].startswith("SYN-") for d in diagnostics),
            code_list(diagnostics),
        )
        rec.ok("every diagnostic severity is 1", all(d.get("severity") == 1 for d in diagnostics))
        rec.ok("every diagnostic source is themis-lang", all(d.get("source") == "themis-lang" for d in diagnostics))
        first_range = diagnostics[0].get("range") if diagnostics else None
        rec.ok(
            "first syntax range is zero-based line 2 character 12",
            first_range == {"start": {"line": 2, "character": 12}, "end": {"line": 2, "character": 12}},
            first_range,
        )
        record_projection(rec, "syntax diagnostics", diagnostics)
        record_parity(rec, "syntax diagnostics", diagnostics, env["files"]["syn"])
        rec.note("syntax codes=%s" % code_list(diagnostics))
    finally:
        lsp.close()


def case_c05(env, rec: Rec) -> None:
    uri = env["uris"]["typ"]
    lsp = open_session()
    try:
        lsp.send(did_open(uri, 1, TYP_TEXT))
        params = read_publish(lsp)
        diagnostics = params.get("diagnostics") or []
        rec.ok("type error publishes at least one diagnostic", len(diagnostics) >= 1, len(diagnostics))
        rec.ok(
            "every diagnostic code is TYP-*",
            all(isinstance(d.get("code"), str) and d["code"].startswith("TYP-") for d in diagnostics),
            code_list(diagnostics),
        )
        first_range = diagnostics[0].get("range") if diagnostics else None
        rec.ok(
            "first type range is zero-based line 2 character 17 to 21",
            first_range
            == {"start": {"line": 2, "character": 17}, "end": {"line": 2, "character": 21}},
            first_range,
        )
        record_projection(rec, "type diagnostics", diagnostics)
        record_parity(rec, "type diagnostics", diagnostics, env["files"]["typ"])
        rec.note("type codes=%s" % code_list(diagnostics))
    finally:
        lsp.close()


def case_c06(env, rec: Rec) -> None:
    uri = env["uris"]["syn"]
    lsp = open_session()
    try:
        lsp.send(did_open(uri, 1, SYN_TEXT))
        first = read_publish(lsp)
        rec.ok("didOpen error publishes diagnostics", len(first.get("diagnostics") or []) >= 1)
        lsp.send(did_change(uri, 2, VALID_TEXT))
        second = read_publish(lsp)
        rec.ok("didChange fix publishes version 2", second.get("version") == 2, "observed=%r" % (second.get("version"),))
        rec.ok("didChange fix clears diagnostics", second.get("diagnostics") == [], code_list(second.get("diagnostics") or []))
    finally:
        lsp.close()


def case_c07(env, rec: Rec) -> None:
    uri = env["uris"]["valid"]
    lsp = open_session()
    try:
        lsp.send(did_open(uri, 1, VALID_TEXT))
        first = read_publish(lsp)
        rec.ok("valid didOpen publishes empty diagnostics", first.get("diagnostics") == [])
        lsp.send(did_change(uri, 2, TYP_TEXT))
        second = read_publish(lsp)
        diagnostics = second.get("diagnostics") or []
        rec.ok("didChange introducing error publishes version 2", second.get("version") == 2)
        rec.ok(
            "didChange introducing error republishes TYP-* diagnostics",
            len(diagnostics) >= 1 and all(str(d.get("code", "")).startswith("TYP-") for d in diagnostics),
            code_list(diagnostics),
        )
    finally:
        lsp.close()


def case_c08(env, rec: Rec) -> None:
    uri = env["uris"]["syn"]
    lsp = open_session()
    try:
        lsp.send(did_open(uri, 1, SYN_TEXT))
        first = read_publish(lsp)
        rec.ok("didOpen error before close", len(first.get("diagnostics") or []) >= 1)
        lsp.send(did_close(uri))
        closed = read_publish(lsp)
        rec.ok("didClose publishes for the same uri", closed.get("uri") == uri)
        rec.ok("didClose publishes empty diagnostics", closed.get("diagnostics") == [], code_list(closed.get("diagnostics") or []))
        rec.note("didClose publish version observed=%r" % (closed.get("version"),))
        lsp.send(did_change(uri, 2, SYN_TEXT))
        extra = lsp.expect_silent(SILENT_WAIT)
        rec.ok("didChange after didClose emits no frame within %.0fs" % SILENT_WAIT, extra is None, brief(extra) if extra else None)
        lsp.send(req(42, "textDocument/unknownProbe"))
        probe = read_response(lsp, 42)
        rec.ok("server still answers requests after ignored didChange", error_code(probe) == -32601)
    finally:
        lsp.close()


def case_c09(env, rec: Rec) -> None:
    uri_a = env["uris"]["syn"]
    uri_b = env["uris"]["valid"]
    lsp = open_session()
    try:
        lsp.send(did_open(uri_a, 1, SYN_TEXT))
        pub_a = read_publish(lsp)
        rec.ok(
            "first uri publishes its own SYN-* diagnostics",
            pub_a.get("uri") == uri_a
            and len(pub_a.get("diagnostics") or []) >= 1
            and all(str(d.get("code", "")).startswith("SYN-") for d in pub_a.get("diagnostics") or []),
            code_list(pub_a.get("diagnostics") or []),
        )
        lsp.send(did_open(uri_b, 1, VALID_TEXT))
        pub_b = read_publish(lsp)
        rec.ok(
            "second uri publishes clean diagnostics independently",
            pub_b.get("uri") == uri_b and pub_b.get("diagnostics") == [],
            "uri_matches=%r diags=%s" % (pub_b.get("uri") == uri_b, code_list(pub_b.get("diagnostics") or [])),
        )
        lsp.send(did_change(uri_a, 2, TYP_TEXT))
        pub_a2 = read_publish(lsp)
        rec.ok(
            "changing first uri publishes only for first uri",
            pub_a2.get("uri") == uri_a and pub_a2.get("version") == 2 and len(pub_a2.get("diagnostics") or []) >= 1,
            code_list(pub_a2.get("diagnostics") or []),
        )
        lsp.send(did_change(uri_b, 2, TYP_TEXT))
        pub_b2 = read_publish(lsp)
        rec.ok(
            "second uri later publishes its own TYP-* diagnostics",
            pub_b2.get("uri") == uri_b and pub_b2.get("version") == 2 and len(pub_b2.get("diagnostics") or []) >= 1,
            code_list(pub_b2.get("diagnostics") or []),
        )
        extra = lsp.expect_silent(1.0)
        rec.ok("no cross-uri frames leak after independent changes", extra is None, brief(extra) if extra else None)
    finally:
        lsp.close()


def case_c10(env, rec: Rec) -> None:
    uri = env["uris"]["empty"]
    lsp = open_session()
    try:
        lsp.send(did_open(uri, 1, ""))
        params = read_publish(lsp)
        diagnostics = params.get("diagnostics") or []
        rec.ok("empty text publishes a valid diagnostics envelope", isinstance(diagnostics, list) and params.get("uri") == uri)
        record_projection(rec, "empty text diagnostics", diagnostics)
        rec.note("empty text codes=%s" % code_list(diagnostics))
        lsp.send(req(5, "textDocument/unknownProbe"))
        probe = read_response(lsp, 5)
        rec.ok("server alive after empty text", error_code(probe) == -32601)
    finally:
        lsp.close()


def case_c11(env, rec: Rec) -> None:
    uri = env["uris"]["nonascii"]
    lsp = open_session()
    try:
        lsp.send(did_open(uri, 1, NONASCII_TEXT))
        params = read_publish(lsp)
        diagnostics = params.get("diagnostics") or []
        rec.ok("non-ASCII text publishes a valid envelope", isinstance(diagnostics, list) and params.get("uri") == uri)
        record_projection(rec, "non-ASCII diagnostics", diagnostics)
        rec.note("non-ASCII diagnostic count=%d codes=%s" % (len(diagnostics), code_list(diagnostics)))
        lsp.send(req(6, "textDocument/unknownProbe"))
        probe = read_response(lsp, 6)
        rec.ok("server alive after non-ASCII text", error_code(probe) == -32601)
    finally:
        lsp.close()


def case_c12(env, rec: Rec) -> None:
    uri = env["uris"]["space"]
    lsp = open_session()
    try:
        rec.ok("fixture uri is percent-encoded with %20", "%20" in uri and " " not in uri)
        lsp.send(did_open(uri, 1, VALID_TEXT))
        params = read_publish(lsp)
        rec.ok("publish uri equals percent-encoded uri", params.get("uri") == uri)
        rec.ok("percent-encoded uri publishes clean diagnostics", params.get("diagnostics") == [])
    finally:
        lsp.close()


def case_c13(env, rec: Rec) -> None:
    lsp = open_session()
    try:
        lsp.send(req(11, "textDocument/doesNotExist"))
        frame = read_response(lsp, 11)
        rec.ok("unknown request returns error -32601", error_code(frame) == -32601, error_code(frame))
        rec.ok("error response keeps jsonrpc 2.0 and id", frame.get("jsonrpc") == "2.0" and frame.get("id") == 11)
    finally:
        lsp.close()


def case_c14(env, rec: Rec) -> None:
    lsp = open_session()
    try:
        lsp.send(notif("workspace/unknownNotification", {"payload": 1}))
        extra = lsp.expect_silent(SILENT_WAIT)
        rec.ok("unknown notification emits no response within %.0fs" % SILENT_WAIT, extra is None, brief(extra) if extra else None)
        lsp.send(req(12, "textDocument/doesNotExist"))
        frame = read_response(lsp, 12)
        rec.ok("next request answered after unknown notification", error_code(frame) == -32601, error_code(frame))
    finally:
        lsp.close()


def case_c15(env, rec: Rec) -> None:
    lsp = open_session()
    try:
        lsp.send_raw_body(b"{ ]")
        frame = lsp.next_frame(FRAME_TIMEOUT)
        if frame is None:
            raise AssertionError("no parse error response within %.0fs" % FRAME_TIMEOUT)
        rec.ok("malformed JSON body returns error -32700", error_code(frame) == -32700, error_code(frame))
        rec.ok("parse error id is null", "id" in frame and frame.get("id") is None)
        rec.ok("parse error response has jsonrpc 2.0", frame.get("jsonrpc") == "2.0")
        lsp.send(req(13, "textDocument/doesNotExist"))
        probe = read_response(lsp, 13)
        rec.ok("server alive after malformed JSON body", error_code(probe) == -32601)
    finally:
        lsp.close()


def case_c16(env, rec: Rec) -> None:
    lsp = Lsp()
    try:
        lsp.send_raw_body(b"{}", include_length=False, extra_headers=b"Content-Type: application/json\r\n")
        code = lsp.wait_exit(3.0)
        rec.ok("frame without Content-Length does not hang", code is not None, "rc=%r" % (code,))
        rec.ok("frame without Content-Length exits nonzero (crate behavior rc=1)", code == 1, "rc=%r" % (code,))
        rec.ok(
            "stderr reports missing Content-Length header",
            "missing Content-Length header" in lsp.stderr_text,
            lsp.stderr_text.strip()[:200],
        )
        rec.ok("no protocol frame written for missing Content-Length", lsp.frames.empty() and not lsp.bad_frames)
        rec.note("missing Content-Length: exit code 1, stderr logs frame error")
    finally:
        lsp.close()


def case_c17(env, rec: Rec) -> None:
    lsp = Lsp()
    try:
        lsp.send(
            req(
                1,
                "textDocument/hover",
                {
                    "textDocument": {"uri": env["uris"]["valid"]},
                    "position": {"line": 0, "character": 0},
                },
            )
        )
        frame = read_response(lsp, 1)
        rec.ok("request before initialize returns error -32002", error_code(frame) == -32002, error_code(frame))
        rec.ok("server-not-initialized error keeps request id", frame.get("id") == 1)
    finally:
        lsp.close()


def case_c18(env, rec: Rec) -> None:
    lsp = Lsp()
    try:
        first = initialize(lsp)
        rec.ok("first initialize succeeds", isinstance(first.get("result"), dict))
        lsp.send(req(2, "initialize", {"processId": None, "capabilities": {}}))
        second = read_response(lsp, 2)
        rec.ok("second initialize returns error -32600", error_code(second) == -32600, error_code(second))
    finally:
        lsp.close()


def case_c19(env, rec: Rec) -> None:
    lsp = Lsp()
    try:
        initialize(lsp)
        lsp.send(req(2, "shutdown"))
        frame = read_response(lsp, 2)
        rec.ok("shutdown returns result null", "result" in frame and frame.get("result") is None and "error" not in frame, brief(frame))
        lsp.send(notif("exit"))
        code = lsp.wait_exit(3.0)
        rec.ok("exit after shutdown returns rc 0", code == 0, "rc=%r" % (code,))
    finally:
        lsp.close()


def case_c20(env, rec: Rec) -> None:
    lsp = Lsp()
    try:
        lsp.send(notif("exit"))
        code = lsp.wait_exit(3.0)
        rec.ok("exit without shutdown returns rc 1", code == 1, "rc=%r" % (code,))
        rec.ok("exit without shutdown writes no protocol frame", lsp.frames.empty() and not lsp.bad_frames)
    finally:
        lsp.close()


def case_c21(env, rec: Rec) -> None:
    lsp = Lsp()
    try:
        first = req(1, "initialize", {"processId": None, "capabilities": {}})
        second = req(2, "shutdown")
        lsp.send_batch([first, second])
        frame_one = read_response(lsp, 1)
        result = frame_one.get("result")
        capabilities = result.get("capabilities") if isinstance(result, dict) else None
        rec.ok(
            "first pipelined response is initialize result",
            isinstance(capabilities, dict) and capabilities.get("textDocumentSync") == 1,
            brief(frame_one),
        )
        frame_two = read_response(lsp, 2)
        rec.ok(
            "second pipelined response is shutdown null",
            "result" in frame_two and frame_two.get("result") is None and "error" not in frame_two,
            brief(frame_two),
        )
        lsp.send(notif("exit"))
        code = lsp.wait_exit(3.0)
        rec.ok("pipelined session exits rc 0", code == 0, "rc=%r" % (code,))
        rec.ok("pipelined write produces exactly two responses", lsp.frames.empty(), brief(list(lsp.frames.queue)) if not lsp.frames.empty() else None)
    finally:
        lsp.close()


def case_c22(env, rec: Rec) -> None:
    diagnostics_one = fetch_diagnostics(env, "multi")
    diagnostics_two = fetch_diagnostics(env, "multi")
    rec.ok("multi-error file yields many diagnostics", len(diagnostics_one) >= 2, len(diagnostics_one))
    rec.ok(
        "all multi-error diagnostics are TYP-*",
        all(str(d.get("code", "")).startswith("TYP-") for d in diagnostics_one),
        code_list(diagnostics_one),
    )
    record_projection(rec, "multi-error diagnostics", diagnostics_one)
    record_parity(rec, "multi-error diagnostics", diagnostics_one, env["files"]["multi"])
    rec.ok("diagnostic order stable across two server runs", diagnostics_one == diagnostics_two, "run1=%s run2=%s" % (code_list(diagnostics_one), code_list(diagnostics_two)))
    ordered = [[d.get("code"), d["range"]["start"]["line"], d["range"]["start"]["character"]] for d in diagnostics_one]
    rec.note("ordered diagnostics=%s" % brief(ordered))


def case_c23(env, rec: Rec) -> None:
    lsp = Lsp()
    try:
        lsp.send_raw_body(b'{"jsonrpc":"2.0","id":1.5,"method":"shutdown"}')
        frame = lsp.next_frame(FRAME_TIMEOUT)
        if frame is None:
            raise AssertionError("no response for float JSON body within %.0fs" % FRAME_TIMEOUT)
        rec.ok("valid JSON with float number returns error -32700", error_code(frame) == -32700, error_code(frame))
        rec.ok("float parse error id is null", "id" in frame and frame.get("id") is None)
        rec.ok("float parse error response has jsonrpc 2.0", frame.get("jsonrpc") == "2.0")
        lsp.send(req(2, "initialize", {"processId": None, "capabilities": {}}))
        probe = read_response(lsp, 2)
        result = probe.get("result")
        rec.ok(
            "server alive after float JSON body",
            isinstance(result, dict) and result.get("serverInfo") == {"name": "themis-lsp", "version": "0.0.1"},
            brief(probe),
        )
        rec.note("valid JSON with float number id 1.5 rejected as -32700 with id null")
    finally:
        lsp.close()


def case_c24(env, rec: Rec) -> None:
    uri = env["uris"]["dup"]
    lsp = open_session()
    try:
        lsp.send(did_open(uri, 1, DUP_TEXT))
        params = read_publish(lsp)
        diagnostics = params.get("diagnostics") or []
        rec.ok("duplicate declaration publishes one diagnostic", len(diagnostics) == 1, len(diagnostics))
        if len(diagnostics) != 1:
            raise AssertionError("expected one TYP-DUPLICATE-DECL diagnostic, got %s" % code_list(diagnostics))
        diag = diagnostics[0]
        rec.ok("diagnostic code is TYP-DUPLICATE-DECL", diag.get("code") == "TYP-DUPLICATE-DECL")
        rec.ok(
            "primary range is zero-based line 4 character 5 to 9",
            diag.get("range") == {"start": {"line": 4, "character": 5}, "end": {"line": 4, "character": 9}},
            diag.get("range"),
        )
        related_info = diag.get("relatedInformation")
        rec.ok("relatedInformation present with one entry", isinstance(related_info, list) and len(related_info) == 1, brief(related_info))
        if isinstance(related_info, list) and len(related_info) == 1:
            entry = related_info[0]
            rec.ok(
                "relatedInformation range is zero-based line 1 character 5 to 9",
                isinstance(entry.get("location"), dict)
                and entry["location"].get("range")
                == {"start": {"line": 1, "character": 5}, "end": {"line": 1, "character": 9}},
                brief(entry),
            )
            rec.ok("relatedInformation message is 'related: TYP-DUPLICATE-DECL'", entry.get("message") == "related: TYP-DUPLICATE-DECL")
        record_projection(rec, "duplicate declaration diagnostics", diagnostics)
        record_parity(rec, "duplicate declaration diagnostics", diagnostics, env["files"]["dup"])
        rec.note("relatedInformation codes=%s" % code_list(diagnostics))
    finally:
        lsp.close()


def case_c25(env, rec: Rec) -> None:
    lsp = Lsp()
    try:
        frame = initialize(lsp)
        result = frame.get("result") if isinstance(frame.get("result"), dict) else {}
        capabilities = result.get("capabilities") if isinstance(result.get("capabilities"), dict) else {}
        sync = capabilities.get("textDocumentSync")
        rec.ok(
            "textDocumentSync stays 1 (Full)",
            sync == 1 and not isinstance(sync, bool),
            "observed=%r" % (sync,),
        )
        provider = capabilities.get("completionProvider")
        rec.ok(
            "completionProvider advertises . and : triggers with resolveProvider false",
            isinstance(provider, dict)
            and provider.get("triggerCharacters") == [".", ":"]
            and provider.get("resolveProvider") is False,
            provider,
        )
        for key in (
            "definitionProvider",
            "referencesProvider",
            "documentSymbolProvider",
            "hoverProvider",
            "workspaceSymbolProvider",
        ):
            rec.ok("%s is true" % key, capabilities.get(key) is True, capabilities.get(key))
        rec.ok(
            "positionEncoding is utf-16",
            capabilities.get("positionEncoding") == "utf-16",
            capabilities.get("positionEncoding"),
        )
        rec.ok(
            "serverInfo is unchanged",
            result.get("serverInfo") == {"name": "themis-lsp", "version": "0.0.1"},
            result.get("serverInfo"),
        )
        rec.note("capability keys=%s" % ",".join(sorted(capabilities.keys())))
    finally:
        lsp.close()


def case_c26(env, rec: Rec) -> None:
    uri = env["uris"]["calc"]
    lsp = open_session()
    try:
        open_doc(lsp, uri, CALC_TEXT, expect_clean=True)
        frame = request(lsp, 20, "textDocument/documentSymbol", {"textDocument": {"uri": uri}})
        roots = frame.get("result")
        rec.ok("documentSymbol returns one root array", isinstance(roots, list) and len(roots) == 1, brief(roots))
        flat = flatten_document_symbols(roots or [])
        compiler = parse_symbols(env["files"]["calc"])
        rec.ok(
            "documentSymbol symbol count equals themis-parse symbols",
            len(flat) == len(compiler),
            "lsp=%d parse=%d" % (len(flat), len(compiler)),
        )
        rec.ok(
            "flattened symbol ids equal themis-parse order",
            [entry["data"].get("symbolId") for entry in flat] == [symbol["id"] for symbol in compiler],
            brief([entry["data"].get("symbolId") for entry in flat][:6]),
        )
        names_match = True
        kinds_match = True
        ranges_match = True
        parents_match = True
        origins_match = True
        for entry, symbol in zip(flat, compiler):
            node = entry["node"]
            expected_range = utf16_range(CALC_TEXT, symbol["span"]["start_byte"], symbol["span"]["end_byte"])
            if node.get("name") != symbol["name"]:
                names_match = False
            if entry["data"].get("compilerKind") != symbol["kind"] or node.get("kind") != LSP_SYMBOL_KINDS.get(symbol["kind"]):
                kinds_match = False
            if node.get("selectionRange") != expected_range:
                ranges_match = False
            if entry["parent_id"] != symbol.get("parent"):
                parents_match = False
            if entry["data"].get("origin") != "compiler":
                origins_match = False
        rec.ok("documentSymbol names and kinds map from compiler symbols", names_match and kinds_match)
        rec.ok("selectionRange equals UTF-16 mapping of the compiler symbol span", ranges_match)
        rec.ok("documentSymbol parent links equal compiler parent ids", parents_match)
        rec.ok("every clean-document symbol carries compiler origin", origins_match)
        rec.ok(
            "every symbol range contains its selectionRange",
            all(range_contains(entry["node"].get("range"), entry["node"].get("selectionRange")) for entry in flat),
        )
        combine_entry = next(
            (entry for entry in flat if entry["data"].get("symbolId") == "lsp.calc/fn#0"), None
        )
        combine_start = byte_offset(CALC_TEXT, "fn combine")
        combine_end = byte_offset(CALC_TEXT, "ret total") + len("ret total\n  end")
        rec.ok(
            "fn combine full range spans the declaration",
            combine_entry is not None
            and combine_entry["node"].get("range") == utf16_range(CALC_TEXT, combine_start, combine_end),
            combine_entry["node"].get("range") if combine_entry else None,
        )
        rec.ok(
            "fn combine detail is the normalized signature",
            combine_entry is not None
            and combine_entry["node"].get("detail") == "fn combine (a: Int, b: Int) -> Int effects none",
            combine_entry["node"].get("detail") if combine_entry else None,
        )
        rec.ok(
            "fn combine selectionRange is the UTF-16 name range",
            combine_entry is not None
            and combine_entry["node"].get("selectionRange") == utf16_range(CALC_TEXT, combine_start + 3, combine_start + 10),
            combine_entry["node"].get("selectionRange") if combine_entry else None,
        )
        kinds = {symbol["kind"]: entry["node"].get("kind") for symbol, entry in zip(compiler, flat)}
        rec.ok(
            "kind mapping covers module/fn/record/field/variant/enum/trait/impl/capability/grant/const/param/local",
            all(kinds.get(kind) == value for kind, value in LSP_SYMBOL_KINDS.items() if kind in kinds),
            kinds,
        )
        rec.note("documentSymbol symbols=%d; ids/order equal themis-parse --json symbols" % len(flat))
    finally:
        lsp.close()
    empty_uri = env["uris"]["empty"]
    lsp = open_session()
    try:
        open_doc(lsp, empty_uri, "")
        frame = request(lsp, 21, "textDocument/documentSymbol", {"textDocument": {"uri": empty_uri}})
        rec.ok("empty document documentSymbol returns an empty array", frame.get("result") == [], frame.get("result"))
    finally:
        lsp.close()


def case_c27(env, rec: Rec) -> None:
    uri = env["uris"]["calc"]
    lsp = open_session()
    try:
        open_doc(lsp, uri, CALC_TEXT, expect_clean=True)
        call = byte_offset(CALC_TEXT, "ret combine(n, m)") + len("ret ")
        frame = request(lsp, 30, "textDocument/completion", pos_params(uri, CALC_TEXT, call))
        result = frame.get("result") if isinstance(frame.get("result"), dict) else {}
        items = result.get("items") if isinstance(result.get("items"), list) else []
        labels = [item.get("label") for item in items]
        by_label = {item.get("label"): item for item in items}
        rec.ok(
            "completion returns CompletionList with isIncomplete false",
            result.get("isIncomplete") is False and isinstance(items, list) and len(items) > 20,
            "isIncomplete=%r items=%d" % (result.get("isIncomplete"), len(items)),
        )
        for expected in ("n", "here", "m", "p", "combine", "point", "green", "text_len", "ret"):
            rec.ok("completion in use_all includes %s" % expected, expected in labels, labels[:20])
        rec.ok(
            "completion in use_all excludes combine's local total",
            "total" not in labels,
            [label for label in labels if label == "total"],
        )
        rec.ok("local n is CompletionItemKind 6 (Variable)", by_label["n"].get("kind") == 6, by_label["n"].get("kind"))
        rec.ok("combine is CompletionItemKind 3 (Function)", by_label["combine"].get("kind") == 3, by_label["combine"].get("kind"))
        rec.ok("point is CompletionItemKind 22 (Struct)", by_label["point"].get("kind") == 22, by_label["point"].get("kind"))
        rec.ok("green is CompletionItemKind 20 (EnumMember)", by_label["green"].get("kind") == 20, by_label["green"].get("kind"))
        rec.ok("text_len is CompletionItemKind 3 (Function)", by_label["text_len"].get("kind") == 3, by_label["text_len"].get("kind"))
        rec.ok("ret is CompletionItemKind 14 (Keyword)", by_label["ret"].get("kind") == 14, by_label["ret"].get("kind"))
        rec.ok(
            "candidates order locals < module symbols < builtins < keywords",
            labels.index("n") < labels.index("combine") < labels.index("text_len") < labels.index("ret"),
            [labels.index(label) for label in ("n", "combine", "text_len", "ret")],
        )
        rec.ok(
            "sortText carries the priority prefix",
            by_label["n"].get("sortText", "").startswith("0")
            and by_label["combine"].get("sortText", "").startswith("1")
            and by_label["text_len"].get("sortText", "").startswith("2")
            and by_label["ret"].get("sortText", "").startswith("3"),
            [by_label[label].get("sortText") for label in ("n", "combine", "text_len", "ret")],
        )
        rec.ok(
            "completion item detail carries the declaration signature",
            by_label["combine"].get("detail") == "fn combine (a: Int, b: Int) -> Int effects none",
            by_label["combine"].get("detail"),
        )
        end_of_combine = call + len("combine")
        frame = request(lsp, 31, "textDocument/completion", pos_params(uri, CALC_TEXT, end_of_combine))
        labels = [item.get("label") for item in (frame.get("result") or {}).get("items") or []]
        rec.ok("prefix 'combine' filters to the combine declaration", labels == ["combine"], labels)
        body = byte_offset(CALC_TEXT, "ret total") + len("ret ")
        frame = request(lsp, 32, "textDocument/completion", pos_params(uri, CALC_TEXT, body))
        labels = [item.get("label") for item in (frame.get("result") or {}).get("items") or []]
        rec.ok(
            "completion in combine includes total/a/b/combine and excludes n",
            all(label in labels for label in ("total", "a", "b", "combine")) and "n" not in labels,
            labels[:20],
        )
        after_dot = byte_offset(CALC_TEXT, "let n: Int = here.") + len("let n: Int = here.")
        frame = request(lsp, 33, "textDocument/completion", pos_params(uri, CALC_TEXT, after_dot))
        members = (frame.get("result") or {}).get("items") or []
        rec.ok(
            "member completion after here. returns record fields x and y in declaration order",
            [item.get("label") for item in members] == ["x", "y"],
            [item.get("label") for item in members],
        )
        rec.ok(
            "member field items are Field kind 5 with typed detail",
            all(item.get("kind") == 5 for item in members)
            and [item.get("detail") for item in members] == ["x: Int", "y: Int"],
            [(item.get("kind"), item.get("detail")) for item in members],
        )
        frame = request(lsp, 34, "textDocument/completion", pos_params(uri, CALC_TEXT, call))
        rec.ok("completion is deterministic across requests", (frame.get("result") or {}).get("items") == items)
        dot_uri = env["uris"]["dot"]
        open_doc(lsp, dot_uri, DOT_TEXT)
        after_dot = byte_offset(DOT_TEXT, "ret nope.") + len("ret nope.")
        frame = request(lsp, 35, "textDocument/completion", pos_params(dot_uri, DOT_TEXT, after_dot))
        rec.ok(
            "member completion on an unresolved base returns an empty list",
            isinstance(frame.get("result"), dict) and frame["result"].get("items") == [],
            frame.get("result"),
        )
        rec.note("completion kinds n=6 combine=3 point=22 green=20 text_len=3 ret=14; member fields x/y")
    finally:
        lsp.close()


def case_c28(env, rec: Rec) -> None:
    uri = env["uris"]["calc"]
    lsp = open_session()
    try:
        open_doc(lsp, uri, CALC_TEXT, expect_clean=True)

        def expect_definition(req_id: int, offset: int, expected_range: dict, label: str) -> None:
            frame = request(lsp, req_id, "textDocument/definition", pos_params(uri, CALC_TEXT, offset))
            result = frame.get("result")
            ok = isinstance(result, dict) and result.get("uri") == uri and result.get("range") == expected_range
            rec.ok(label, ok, result)

        call = byte_offset(CALC_TEXT, "ret combine(n, m)") + len("ret ")
        expect_definition(40, call, token_range(CALC_TEXT, "fn combine", 0, "combine"), "definition on combine call resolves to fn declaration")
        n_use = byte_offset(CALC_TEXT, "ret combine(n, m)") + len("ret combine(")
        expect_definition(41, n_use, token_range(CALC_TEXT, "let n: Int", 0, "n"), "definition on local n use resolves to let binding")
        x_use = byte_offset(CALC_TEXT, "let n: Int = here.x") + len("let n: Int = here.")
        expect_definition(42, x_use, token_range(CALC_TEXT, "record point { x: Int", 0, "x"), "definition on field x resolves through base type point")
        point_use = byte_offset(CALC_TEXT, "let here: point = p") + len("let here: ")
        expect_definition(43, point_use, token_range(CALC_TEXT, "record point", 0, "point"), "definition on type annotation point resolves to record")
        limit_use = byte_offset(CALC_TEXT, "let m: Int = limit") + len("let m: Int = ")
        expect_definition(44, limit_use, token_range(CALC_TEXT, "const limit", 0, "limit"), "definition on const limit resolves to const declaration")
        green_use = byte_offset(CALC_TEXT, "ret green") + len("ret ")
        expect_definition(45, green_use, token_range(CALC_TEXT, "enum color { red, green", 0, "green"), "definition on variant green resolves to enum variant")
        impl_trait = byte_offset(CALC_TEXT, "impl showable for Int") + len("impl ")
        expect_definition(46, impl_trait, token_range(CALC_TEXT, "trait showable", 0, "showable"), "definition on impl header trait name resolves to trait")
        grant_cap = byte_offset(CALC_TEXT, "grant net at boundary main") + len("grant ")
        expect_definition(47, grant_cap, token_range(CALC_TEXT, "capability net", 0, "net"), "definition on grant capability resolves to capability declaration")
        frame = request(lsp, 48, "textDocument/definition", pos_params(uri, CALC_TEXT, 0))
        rec.ok("definition on whitespace returns null", "result" in frame and frame.get("result") is None, frame.get("result"))
        dot_uri = env["uris"]["dot"]
        open_doc(lsp, dot_uri, DOT_TEXT)
        unknown = byte_offset(DOT_TEXT, "ret nope.") + len("ret ")
        frame = request(lsp, 49, "textDocument/definition", pos_params(dot_uri, DOT_TEXT, unknown))
        rec.ok("definition on an unknown identifier returns null", "result" in frame and frame.get("result") is None, frame.get("result"))
        rec.note("definition resolved fn, local, field, record type, const, variant, trait (impl header), capability (grant)")
    finally:
        lsp.close()


def case_c29(env, rec: Rec) -> None:
    uri = env["uris"]["calc"]
    lsp = open_session()
    try:
        open_doc(lsp, uri, CALC_TEXT, expect_clean=True)

        def refs(req_id: int, offset: int, include):
            params = pos_params(uri, CALC_TEXT, offset)
            if include is not None:
                params["context"] = {"includeDeclaration": include}
            return request(lsp, req_id, "textDocument/references", params).get("result")

        def ranges_of(result):
            return [location.get("range") for location in (result or [])]

        def sorted_ranges(ranges):
            return sorted(ranges, key=range_key)

        call = byte_offset(CALC_TEXT, "ret combine(n, m)") + len("ret ")
        declaration = token_range(CALC_TEXT, "fn combine", 0, "combine")
        use = utf16_range(CALC_TEXT, call, call + len("combine"))
        result = refs(50, call, True)
        rec.ok("references combine includeDeclaration true -> decl then use", ranges_of(result) == [declaration, use], ranges_of(result))
        rec.ok("references locations carry the document uri", all(location.get("uri") == uri for location in (result or [])))
        result = refs(51, call, False)
        rec.ok("references combine includeDeclaration false omits the declaration", ranges_of(result) == [use], ranges_of(result))
        n_use = byte_offset(CALC_TEXT, "ret combine(n, m)") + len("ret combine(")
        n_decl = token_range(CALC_TEXT, "let n: Int", 0, "n")
        n_use_range = utf16_range(CALC_TEXT, n_use, n_use + 1)
        result = refs(52, n_use, True)
        rec.ok("references local n -> declaration and use", ranges_of(result) == sorted_ranges([n_decl, n_use_range]), ranges_of(result))
        x_use = byte_offset(CALC_TEXT, "let n: Int = here.x") + len("let n: Int = here.")
        x_decl = token_range(CALC_TEXT, "record point { x: Int", 0, "x")
        x_use_range = utf16_range(CALC_TEXT, x_use, x_use + 1)
        result = refs(53, x_use, True)
        rec.ok("references field x -> field declaration and member use", ranges_of(result) == sorted_ranges([x_decl, x_use_range]), ranges_of(result))
        a_use = byte_offset(CALC_TEXT, "let total: Int = a add b") + len("let total: Int = ")
        a_decl = token_range(CALC_TEXT, "fn combine (a: Int", 0, "a")
        a_use_range = utf16_range(CALC_TEXT, a_use, a_use + 1)
        result = refs(54, a_use, True)
        rec.ok("references parameter a -> declaration and body use", ranges_of(result) == sorted_ranges([a_decl, a_use_range]), ranges_of(result))
        green_decl = token_range(CALC_TEXT, "enum color { red, green", 0, "green")
        paint_use = byte_offset(CALC_TEXT, "ret green") + len("ret ")
        paint_use_range = utf16_range(CALC_TEXT, paint_use, paint_use + len("green"))
        classify_use = byte_offset(CALC_TEXT, "ret match c { red -> 1, green") + len("ret match c { red -> 1, ")
        classify_use_range = utf16_range(CALC_TEXT, classify_use, classify_use + len("green"))
        result = refs(55, paint_use, True)
        rec.ok(
            "references variant green -> declaration plus paint and classify uses",
            ranges_of(result) == sorted_ranges([green_decl, paint_use_range, classify_use_range]),
            ranges_of(result),
        )
        result = refs(56, paint_use, False)
        rec.ok("references variant green without declaration -> two uses", ranges_of(result) == sorted_ranges([paint_use_range, classify_use_range]), ranges_of(result))
        trait_decl = token_range(CALC_TEXT, "trait showable", 0, "showable")
        impl_ref_start = byte_offset(CALC_TEXT, "impl showable") + len("impl ")
        impl_ref = utf16_range(CALC_TEXT, impl_ref_start, impl_ref_start + len("showable"))
        trait_cursor = byte_offset(CALC_TEXT, "trait showable") + len("trait ")
        result = refs(57, trait_cursor, True)
        rec.ok("references trait showable include the impl header reference", ranges_of(result) == sorted_ranges([trait_decl, impl_ref]), ranges_of(result))
        result = refs(58, trait_cursor, False)
        rec.ok("references trait showable without declaration -> impl header only", ranges_of(result) == [impl_ref], ranges_of(result))
        arm = byte_offset(CALC_TEXT, "good(v) -> v")
        bind_decl = utf16_range(CALC_TEXT, arm + 5, arm + 6)
        bind_use_start = arm + len("good(v) -> ")
        bind_use = utf16_range(CALC_TEXT, bind_use_start, bind_use_start + 1)
        result = refs(59, bind_use_start, True)
        rec.ok("references pattern binding v -> binding declaration and arm use", ranges_of(result) == sorted_ranges([bind_decl, bind_use]), ranges_of(result))
        result = refs(60, bind_use_start, False)
        rec.ok("references pattern binding v without declaration -> arm use only", ranges_of(result) == [bind_use], ranges_of(result))
        impl_fn = byte_offset(CALC_TEXT, "fn show (v: Int) -> Int effects none do", 0)
        impl_param = utf16_range(CALC_TEXT, impl_fn + len("fn show ("), impl_fn + len("fn show (") + 1)
        impl_ret = byte_offset(CALC_TEXT, "ret v") + len("ret ")
        impl_ret_range = utf16_range(CALC_TEXT, impl_ret, impl_ret + 1)
        result = refs(61, impl_fn + len("fn show ("), True)
        rec.ok(
            "impl method parameter v is separate from trait signature and match binding",
            ranges_of(result) == sorted_ranges([impl_param, impl_ret_range]),
            ranges_of(result),
        )
        builtin = byte_offset(CALC_TEXT, "ret text_len(t)") + len("ret ")
        result = refs(62, builtin, True)
        rec.ok(
            "references builtin text_len returns its use",
            ranges_of(result) == [utf16_range(CALC_TEXT, builtin, builtin + len("text_len"))],
            ranges_of(result),
        )
        frame = request(lsp, 63, "textDocument/references", pos_params(uri, CALC_TEXT, 0))
        rec.ok("references on whitespace returns null", "result" in frame and frame.get("result") is None, frame.get("result"))
        dot_uri = env["uris"]["dot"]
        open_doc(lsp, dot_uri, DOT_TEXT)
        unknown = byte_offset(DOT_TEXT, "ret nope.") + len("ret ")
        frame = request(
            lsp,
            64,
            "textDocument/references",
            {"textDocument": {"uri": dot_uri}, "position": utf16_position(DOT_TEXT, unknown), "context": {"includeDeclaration": True}},
        )
        rec.ok("references on an unknown identifier returns an empty array", frame.get("result") == [], frame.get("result"))
        rec.note("references checked fn, local, field, param, variant, trait, binding, impl method param and builtin")
    finally:
        lsp.close()


def case_c30(env, rec: Rec) -> None:
    uri = env["uris"]["calc"]
    lsp = open_session()
    try:
        open_doc(lsp, uri, CALC_TEXT, expect_clean=True)

        def hover_at(req_id: int, offset: int) -> dict:
            return request(lsp, req_id, "textDocument/hover", pos_params(uri, CALC_TEXT, offset))

        def value_and_range(frame: dict):
            result = frame.get("result") if isinstance(frame.get("result"), dict) else {}
            contents = result.get("contents") if isinstance(result.get("contents"), dict) else {}
            return contents.get("value"), result.get("range"), contents.get("kind")

        call = byte_offset(CALC_TEXT, "ret combine(n, m)") + len("ret ")
        value, rng, kind = value_and_range(hover_at(70, call))
        rec.ok("hover contents are markdown", kind == "markdown", kind)
        rec.ok(
            "hover on combine shows the normalized fn signature",
            value is not None and "```themis\nfn combine (a: Int, b: Int) -> Int effects none\n```" in value,
            value,
        )
        rec.ok(
            "hover on combine names the compiler symbol id",
            value is not None and "kind: fn; symbol: lsp.calc/fn#0" in value,
            value,
        )
        rec.ok("hover range is the UTF-16 token range", rng == utf16_range(CALC_TEXT, call, call + len("combine")), rng)
        n_use = byte_offset(CALC_TEXT, "ret combine(n, m)") + len("ret combine(")
        value, rng, _ = value_and_range(hover_at(71, n_use))
        rec.ok(
            "hover on local n shows typed let detail and symbol id",
            value is not None and "let n: Int" in value and "kind: local; symbol: lsp.calc/fn#1/local#1" in value,
            value,
        )
        x_use = byte_offset(CALC_TEXT, "let n: Int = here.x") + len("let n: Int = here.")
        value, rng, _ = value_and_range(hover_at(72, x_use))
        rec.ok(
            "hover on field x shows field detail and symbol id",
            value is not None and "x: Int" in value and "kind: field; symbol: lsp.calc/record#0/field#0" in value,
            value,
        )
        limit_use = byte_offset(CALC_TEXT, "let m: Int = limit") + len("let m: Int = ")
        value, rng, _ = value_and_range(hover_at(73, limit_use))
        rec.ok(
            "hover on const limit shows const detail and symbol id",
            value is not None and "const limit: Int" in value and "kind: const; symbol: lsp.calc/const#0" in value,
            value,
        )
        a_use = byte_offset(CALC_TEXT, "let total: Int = a add b") + len("let total: Int = ")
        value, rng, _ = value_and_range(hover_at(74, a_use))
        rec.ok(
            "hover on param a shows param detail and symbol id",
            value is not None and "a: Int" in value and "kind: param; symbol: lsp.calc/fn#0/param#0" in value,
            value,
        )
        green_use = byte_offset(CALC_TEXT, "ret green") + len("ret ")
        value, rng, _ = value_and_range(hover_at(75, green_use))
        rec.ok(
            "hover on variant green shows variant detail and symbol id",
            value is not None
            and "```themis\ngreen\n```" in value
            and "kind: variant; symbol: lsp.calc/enum#0/variant#1" in value,
            value,
        )
        arm = byte_offset(CALC_TEXT, "good(v) -> v")
        arm_use = arm + len("good(v) -> ")
        value, rng, _ = value_and_range(hover_at(76, arm_use))
        rec.ok(
            "hover on pattern binding v shows typed let without a compiler symbol id",
            value is not None and "let v: Int" in value and "kind: local" in value and "symbol:" not in value,
            value,
        )
        builtin = byte_offset(CALC_TEXT, "ret text_len(t)") + len("ret ")
        value, rng, _ = value_and_range(hover_at(77, builtin))
        rec.ok(
            "hover on builtin text_len shows its signature",
            value is not None and "```themis\nfn text_len(Text) -> Int\n```" in value and "kind: builtin" in value,
            value,
        )
        rec.ok("hover range on builtin is the token range", rng == utf16_range(CALC_TEXT, builtin, builtin + len("text_len")), rng)
        frame = request(lsp, 78, "textDocument/hover", pos_params(uri, CALC_TEXT, 0))
        rec.ok("hover on whitespace returns null", "result" in frame and frame.get("result") is None, frame.get("result"))
        dot_uri = env["uris"]["dot"]
        open_doc(lsp, dot_uri, DOT_TEXT)
        unknown = byte_offset(DOT_TEXT, "ret nope.") + len("ret ")
        frame = request(lsp, 79, "textDocument/hover", pos_params(dot_uri, DOT_TEXT, unknown))
        rec.ok("hover on an unknown identifier returns null", "result" in frame and frame.get("result") is None, frame.get("result"))
        rec.note("hover checked fn, local, field, const, param, variant, typed pattern binding and builtin")
    finally:
        lsp.close()


def case_c31(env, rec: Rec) -> None:
    uri = env["uris"]["unicode"]
    lsp = open_session()
    try:
        params = open_doc(lsp, uri, UNICODE_TEXT)
        diagnostics = params.get("diagnostics") or []
        rec.ok(
            "non-ASCII fixture still publishes SYN-* diagnostics",
            len(diagnostics) >= 1 and all(str(item.get("code", "")).startswith("SYN-") for item in diagnostics),
            code_list(diagnostics),
        )
        decl = byte_offset(UNICODE_TEXT, "combine", 0)
        inner = byte_offset(UNICODE_TEXT, "combine", 2)
        outer = byte_offset(UNICODE_TEXT, "combine", 1)
        line_start = UNICODE_TEXT.rfind("\n", 0, inner) + 1
        prefix = UNICODE_TEXT[line_start:inner]
        byte_column = len(prefix.encode("utf-8"))
        utf16_column = utf16_position(UNICODE_TEXT, inner)["character"]
        rec.ok(
            "fixture exercises a UTF-16/byte column difference before the inner call",
            byte_column - utf16_column == 2 and byte_column != utf16_column,
            "byte_col=%d utf16_col=%d" % (byte_column, utf16_column),
        )
        decl_range = utf16_range(UNICODE_TEXT, decl, decl + len("combine"))
        inner_range = utf16_range(UNICODE_TEXT, inner, inner + len("combine"))
        frame = request(lsp, 80, "textDocument/definition", pos_params(uri, UNICODE_TEXT, inner))
        result = frame.get("result") if isinstance(frame.get("result"), dict) else {}
        rec.ok(
            "definition after a surrogate pair maps the UTF-16 position to the right token",
            result.get("uri") == uri and result.get("range") == decl_range,
            result,
        )
        rec.ok(
            "inner call range uses the UTF-16 character, not the byte column",
            inner_range.get("start", {}).get("character") == utf16_column and byte_column != utf16_column,
            inner_range,
        )
        frame = request(lsp, 81, "textDocument/hover", pos_params(uri, UNICODE_TEXT, inner))
        result = frame.get("result") if isinstance(frame.get("result"), dict) else {}
        contents = result.get("contents") if isinstance(result.get("contents"), dict) else {}
        value = contents.get("value")
        rec.ok(
            "hover after a surrogate pair returns the fn signature with UTF-16 range",
            value is not None and "fn combine (a: Int, b: Int) -> Int effects none" in value and result.get("range") == inner_range,
            "%r range=%r" % (value, result.get("range")),
        )
        frame = request(
            lsp,
            82,
            "textDocument/references",
            {"textDocument": {"uri": uri}, "position": utf16_position(UNICODE_TEXT, inner), "context": {"includeDeclaration": True}},
        )
        locations = frame.get("result") or []
        expected = sorted(
            [
                decl_range,
                utf16_range(UNICODE_TEXT, outer, outer + len("combine")),
                inner_range,
            ],
            key=range_key,
        )
        rec.ok(
            "references on a surrogate-pair line return UTF-16 ranges for decl and both calls",
            [location.get("range") for location in locations] == expected,
            [location.get("range") for location in locations],
        )
        frame = request(
            lsp,
            83,
            "textDocument/references",
            {"textDocument": {"uri": uri}, "position": utf16_position(UNICODE_TEXT, inner), "context": {"includeDeclaration": False}},
        )
        rec.ok("references without declaration returns the two call uses", len(frame.get("result") or []) == 2, frame.get("result"))
        tail_line = '    ret "' + "\U0001F600" * 2 + '" t'
        tail_start = UNICODE_TEXT.index(tail_line)
        cursor = tail_start + len(tail_line)
        frame = request(lsp, 84, "textDocument/completion", pos_params(uri, UNICODE_TEXT, cursor))
        items = (frame.get("result") or {}).get("items") or []
        labels = [item.get("label") for item in items]
        rec.ok(
            "completion position after two surrogate pairs filters by prefix t",
            "total" in labels
            and "text_len" in labels
            and "combine" not in labels
            and all(str(label).lower().startswith("t") for label in labels),
            labels[:25],
        )
        rec.note(
            "UTF-16: inner combine starts at character %d (byte column %d); ranges use UTF-16" % (utf16_column, byte_column)
        )
    finally:
        lsp.close()


def case_c32(env, rec: Rec) -> None:
    uri = env["uris"]["broken"]
    lsp = open_session()
    try:
        params = open_doc(lsp, uri, BROKEN_TEXT)
        diagnostics = params.get("diagnostics") or []
        rec.ok(
            "incomplete source still publishes SYN-* diagnostics",
            len(diagnostics) >= 1 and all(str(item.get("code", "")).startswith("SYN-") for item in diagnostics),
            code_list(diagnostics),
        )
        frame = request(lsp, 90, "textDocument/documentSymbol", {"textDocument": {"uri": uri}})
        flat = flatten_document_symbols(frame.get("result") or [])
        names = [entry["node"].get("name") for entry in flat]
        kinds = [entry["data"].get("compilerKind") for entry in flat]
        rec.ok(
            "tolerant documentSymbol recovers module, functions, params and locals",
            names == ["Broken", "combine", "a", "b", "sum", "main", "ready", "tail", "only_here"],
            names,
        )
        rec.ok(
            "tolerant documentSymbol kinds follow the declaration structure",
            kinds == ["module", "fn", "param", "param", "local", "fn", "local", "fn", "local"],
            kinds,
        )
        rec.ok(
            "tolerant symbols carry origin tolerant and null symbolId",
            all(entry["data"].get("origin") == "tolerant" and entry["data"].get("symbolId") is None for entry in flat),
        )
        rec.ok(
            "tolerant symbol ranges are valid UTF-16 ranges containing selectionRange",
            all(range_contains(entry["node"].get("range"), entry["node"].get("selectionRange")) for entry in flat),
        )
        onl_end = byte_offset(BROKEN_TEXT, "ret onl") + len("ret onl")
        frame = request(lsp, 91, "textDocument/completion", pos_params(uri, BROKEN_TEXT, onl_end))
        labels = [item.get("label") for item in (frame.get("result") or {}).get("items") or []]
        rec.ok("completion in tolerant tail scope returns only only_here", labels == ["only_here"], labels)
        call_prefix = byte_offset(BROKEN_TEXT, "ret combine(ready, 2") + len("ret ")
        frame = request(lsp, 92, "textDocument/completion", pos_params(uri, BROKEN_TEXT, call_prefix))
        labels = [item.get("label") for item in (frame.get("result") or {}).get("items") or []]
        rec.ok(
            "completion in tolerant main scope includes combine and ready",
            "combine" in labels and "ready" in labels,
            labels[:20],
        )
        rec.ok(
            "completion in tolerant main scope excludes add's local sum and tail's local only_here",
            "sum" not in labels and "only_here" not in labels,
            [label for label in labels if label in ("sum", "only_here")],
        )
        combine_use = byte_offset(BROKEN_TEXT, "ret combine(ready, 2") + len("ret ")
        frame = request(lsp, 93, "textDocument/definition", pos_params(uri, BROKEN_TEXT, combine_use))
        result = frame.get("result") if isinstance(frame.get("result"), dict) else {}
        rec.ok(
            "tolerant definition on combine resolves to the fn declaration",
            result.get("uri") == uri and result.get("range") == token_range(BROKEN_TEXT, "fn combine", 0, "combine"),
            result,
        )
        sum_use = byte_offset(BROKEN_TEXT, "ret sum") + len("ret ")
        frame = request(lsp, 94, "textDocument/hover", pos_params(uri, BROKEN_TEXT, sum_use))
        value = ((frame.get("result") or {}).get("contents") or {}).get("value")
        rec.ok(
            "tolerant hover on sum shows let detail and local kind",
            value is not None and "let sum: Int" in value and "kind: local" in value and "symbol:" not in value,
            value,
        )
        frame = request(
            lsp,
            95,
            "textDocument/references",
            {"textDocument": {"uri": uri}, "position": utf16_position(BROKEN_TEXT, sum_use), "context": {"includeDeclaration": True}},
        )
        ranges = [location.get("range") for location in (frame.get("result") or [])]
        expected = sorted(
            [
                token_range(BROKEN_TEXT, "let sum: Int", 0, "sum"),
                utf16_range(BROKEN_TEXT, sum_use, sum_use + len("sum")),
            ],
            key=range_key,
        )
        rec.ok("tolerant references on sum -> declaration and use", ranges == expected, ranges)
        truncated_uri = env["uris"]["truncated"]
        open_doc(lsp, truncated_uri, TRUNCATED_TEXT)
        frame = request(lsp, 96, "textDocument/documentSymbol", {"textDocument": {"uri": truncated_uri}})
        flat = flatten_document_symbols(frame.get("result") or [])
        rec.ok(
            "truncated source recovers module, fn, param and local",
            [entry["node"].get("name") for entry in flat] == ["Cut", "work", "x", "partial"],
            [entry["node"].get("name") for entry in flat],
        )
        cursor = byte_offset(TRUNCATED_TEXT, "ret partial") + len("ret partial")
        frame = request(lsp, 97, "textDocument/completion", pos_params(truncated_uri, TRUNCATED_TEXT, cursor))
        labels = [item.get("label") for item in (frame.get("result") or {}).get("items") or []]
        rec.ok("completion at EOF of a truncated document suggests partial", labels == ["partial"], labels)
        frame = request(lsp, 98, "textDocument/definition", pos_params(truncated_uri, TRUNCATED_TEXT, cursor))
        result = frame.get("result") if isinstance(frame.get("result"), dict) else {}
        rec.ok(
            "definition at EOF resolves the truncated local",
            result.get("range") == token_range(TRUNCATED_TEXT, "let partial: Int", 0, "partial"),
            result,
        )
        rec.note("tolerant fixture documentSymbol names=%s" % ",".join(names))
    finally:
        lsp.close()


def case_c33(env, rec: Rec) -> None:
    ws = env["ws"]
    lsp = Lsp()
    try:
        frame = initialize(lsp, root_uri=ws["root_uri"])
        rec.ok("initialize with rootUri succeeds", isinstance(frame.get("result"), dict))
        lsp.send(notif("initialized"))
        open_doc(lsp, ws["main_uri"], ws["overlay"])
        result = request(lsp, 100, "workspace/symbol", {"query": "helper"}).get("result")
        items = result if isinstance(result, list) else []
        rec.ok("workspace/symbol returns a SymbolInformation array", isinstance(result, list), type(result).__name__)
        rec.ok(
            "workspace query 'helper' finds alpha_helper and beta_helper",
            sorted(item.get("name") for item in items) == ["alpha_helper", "beta_helper"],
            [item.get("name") for item in items],
        )
        rec.ok(
            "workspace results are ordered by uri then start position",
            [(item.get("location", {}).get("uri"), range_key(item.get("location", {}).get("range"))) for item in items]
            == sorted(
                (item.get("location", {}).get("uri"), range_key(item.get("location", {}).get("range")))
                for item in items
            ),
            [item.get("name") for item in items],
        )
        rec.ok(
            "workspace symbols carry kind, location uri/range and containerName",
            all(
                isinstance(item.get("kind"), int)
                and isinstance(item.get("location"), dict)
                and item["location"].get("uri")
                and isinstance(item["location"].get("range"), dict)
                and item.get("containerName")
                for item in items
            ),
            items[:2],
        )
        alpha = next(item for item in items if item.get("name") == "alpha_helper")
        beta = next(item for item in items if item.get("name") == "beta_helper")
        alpha_start = byte_offset(ws["overlay"], "alpha_helper")
        rec.ok(
            "alpha_helper location uri is the open main overlay uri",
            alpha.get("location", {}).get("uri") == ws["main_uri"],
            alpha.get("location", {}).get("uri"),
        )
        rec.ok("alpha_helper kind is Function 12", alpha.get("kind") == 12, alpha.get("kind"))
        rec.ok("alpha_helper containerName is WsMain", alpha.get("containerName") == "WsMain", alpha.get("containerName"))
        rec.ok(
            "alpha_helper range is the UTF-16 name range in the overlay text",
            alpha.get("location", {}).get("range")
            == utf16_range(ws["overlay"], alpha_start, alpha_start + len("alpha_helper")),
            alpha.get("location", {}).get("range"),
        )
        rec.ok(
            "beta_helper comes from the nested lib/util.themis file",
            beta.get("location", {}).get("uri") == ws["util_uri"] and beta.get("containerName") == "WsLib",
            beta,
        )
        rec.ok(
            "beta_helper range matches the lib file source",
            beta.get("location", {}).get("range") == token_range(WS_UTIL_TEXT, "fn beta_helper", 0, "beta_helper"),
            beta.get("location", {}).get("range"),
        )
        result = request(lsp, 101, "workspace/symbol", {"query": "gamma"}).get("result") or []
        rec.ok(
            "workspace/symbol sees the unsaved didOpen overlay declaration gamma_open",
            [item.get("name") for item in result] == ["gamma_open"]
            and result[0].get("location", {}).get("uri") == ws["main_uri"],
            result,
        )
        result = request(lsp, 102, "workspace/symbol", {"query": "ignored_target"}).get("result")
        rec.ok("workspace walk skips target directories", result == [], result)
        result = request(lsp, 103, "workspace/symbol", {"query": "field_one"}).get("result") or []
        rec.ok(
            "workspace query finds a nested record field with container beta_thing",
            [item.get("name") for item in result] == ["field_one"]
            and result[0].get("kind") == 8
            and result[0].get("containerName") == "beta_thing",
            result,
        )
        result = request(lsp, 104, "workspace/symbol", {"query": "Ws"}).get("result") or []
        names = [item.get("name") for item in result]
        rec.ok(
            "workspace query is a case-insensitive substring match and includes module symbols",
            "WsMain" in names and "WsLib" in names,
            names,
        )
        result = request(lsp, 105, "workspace/symbol", {"query": "zzz_no_such_symbol"}).get("result")
        rec.ok("workspace query miss returns an empty array", result == [], result)
        again = request(lsp, 106, "workspace/symbol", {"query": "helper"}).get("result")
        rec.ok("workspace/symbol is deterministic across calls", again == items, again)
        result = request(lsp, 107, "workspace/symbol", {"query": ""}).get("result") or []
        all_names = [item.get("name") for item in result]
        rec.ok(
            "empty workspace query includes module, record, fn and field symbols",
            all(name in all_names for name in ("WsMain", "WsLib", "alpha_helper", "beta_helper", "beta_thing", "field_one", "gamma_open")),
            all_names[:20],
        )
        rec.note("workspace symbols under rootUri; target/ skipped; didOpen overlay visible")
    finally:
        lsp.close()


def case_c34(env, rec: Rec) -> None:
    uri = env["uris"]["rename"]
    lsp = open_session()
    try:
        open_doc(lsp, uri, RENAME_V1)
        frame = request(lsp, 110, "textDocument/documentSymbol", {"textDocument": {"uri": uri}})
        names = [entry["node"].get("name") for entry in flatten_document_symbols(frame.get("result") or [])]
        rec.ok("v1 documentSymbol lists Rename, old_fn and local x", names == ["Rename", "old_fn", "x"], names)
        cursor = byte_offset(RENAME_V1, "ret x") + len("ret ")
        frame = request(lsp, 111, "textDocument/completion", pos_params(uri, RENAME_V1, cursor))
        labels = [item.get("label") for item in (frame.get("result") or {}).get("items") or []]
        rec.ok(
            "v1 completion includes old_fn and x and excludes new_fn",
            "old_fn" in labels and "x" in labels and "new_fn" not in labels,
            labels[:15],
        )
        frame = request(lsp, 112, "textDocument/definition", pos_params(uri, RENAME_V1, cursor))
        rec.ok(
            "v1 definition on x resolves to old_fn's parameter",
            (frame.get("result") or {}).get("range") == token_range(RENAME_V1, "fn old_fn (x: Int", 0, "x"),
            frame.get("result"),
        )
        lsp.send(did_change(uri, 2, RENAME_V2))
        published = read_publish(lsp)
        rec.ok(
            "didChange publishes version 2 with clean diagnostics",
            published.get("version") == 2 and published.get("diagnostics") == [],
            published,
        )
        frame = request(lsp, 113, "textDocument/documentSymbol", {"textDocument": {"uri": uri}})
        names = [entry["node"].get("name") for entry in flatten_document_symbols(frame.get("result") or [])]
        rec.ok("v2 documentSymbol lists Rename, new_fn and local y only", names == ["Rename", "new_fn", "y"], names)
        cursor = byte_offset(RENAME_V2, "ret y") + len("ret ")
        frame = request(lsp, 114, "textDocument/completion", pos_params(uri, RENAME_V2, cursor))
        labels = [item.get("label") for item in (frame.get("result") or {}).get("items") or []]
        rec.ok(
            "v2 completion includes new_fn and y and excludes old_fn and x",
            "new_fn" in labels and "y" in labels and "old_fn" not in labels and "x" not in labels,
            labels[:15],
        )
        end_of_y = byte_offset(RENAME_V2, "ret y") + len("ret y")
        frame = request(lsp, 115, "textDocument/definition", pos_params(uri, RENAME_V2, end_of_y))
        rec.ok(
            "v2 definition on y resolves to new_fn's parameter",
            (frame.get("result") or {}).get("range") == token_range(RENAME_V2, "fn new_fn (y: Int", 0, "y"),
            frame.get("result"),
        )
        frame = request(lsp, 116, "textDocument/hover", pos_params(uri, RENAME_V2, end_of_y))
        value = ((frame.get("result") or {}).get("contents") or {}).get("value") or ""
        rec.ok("v2 hover on y shows y: Int", "y: Int" in value, value)
        frame = request(
            lsp,
            117,
            "textDocument/references",
            {"textDocument": {"uri": uri}, "position": utf16_position(RENAME_V2, end_of_y), "context": {"includeDeclaration": True}},
        )
        ranges = [location.get("range") for location in (frame.get("result") or [])]
        expected = sorted(
            [
                token_range(RENAME_V2, "fn new_fn (y: Int", 0, "y"),
                utf16_range(RENAME_V2, end_of_y - 1, end_of_y),
            ],
            key=range_key,
        )
        rec.ok("v2 references for y reflect the new text only", ranges == expected, ranges)
        rec.note("analysis cache invalidated on full-sync didChange: old_fn/x -> new_fn/y")
    finally:
        lsp.close()


def case_c35(env, rec: Rec) -> None:
    calc_uri = env["uris"]["calc"]
    missing_uri = env["uris"]["missing"]
    lsp = open_session()
    try:
        open_doc(lsp, calc_uri, CALC_TEXT, expect_clean=True)
        frame = request(lsp, 120, "textDocument/completion", {"textDocument": {"uri": calc_uri}})
        rec.ok("completion missing position returns -32602", error_code(frame) == -32602, error_code(frame))
        frame = request(
            lsp,
            121,
            "textDocument/hover",
            {"textDocument": {"uri": calc_uri}, "position": {"line": -1, "character": 0}},
        )
        rec.ok("hover with negative line returns -32602", error_code(frame) == -32602, error_code(frame))
        frame = request(lsp, 122, "textDocument/definition", {"position": {"line": 0, "character": 0}})
        rec.ok("definition missing textDocument returns -32602", error_code(frame) == -32602, error_code(frame))
        frame = request(
            lsp,
            123,
            "textDocument/references",
            {"textDocument": {"uri": calc_uri}, "position": {"line": "x", "character": 0}},
        )
        rec.ok("references with a non-integer line returns -32602", error_code(frame) == -32602, error_code(frame))
        call = byte_offset(CALC_TEXT, "ret combine(n, m)") + len("ret ")
        frame = request(
            lsp,
            124,
            "textDocument/references",
            {"textDocument": {"uri": calc_uri}, "position": utf16_position(CALC_TEXT, call)},
        )
        ranges = [location.get("range") for location in (frame.get("result") or [])]
        expected = sorted(
            [
                token_range(CALC_TEXT, "fn combine", 0, "combine"),
                utf16_range(CALC_TEXT, call, call + len("combine")),
            ],
            key=range_key,
        )
        rec.ok("references without context defaults includeDeclaration to true", ranges == expected, ranges)
        for req_id, method, params in (
            (125, "textDocument/definition", {"textDocument": {"uri": missing_uri}, "position": {"line": 0, "character": 0}}),
            (126, "textDocument/hover", {"textDocument": {"uri": missing_uri}, "position": {"line": 0, "character": 0}}),
            (127, "textDocument/references", {"textDocument": {"uri": missing_uri}, "position": {"line": 0, "character": 0}}),
            (128, "textDocument/completion", {"textDocument": {"uri": missing_uri}, "position": {"line": 0, "character": 0}}),
            (129, "textDocument/documentSymbol", {"textDocument": {"uri": missing_uri}}),
        ):
            frame = request(lsp, req_id, method, params)
            rec.ok("%s on a missing file uri returns null" % method, "result" in frame and frame.get("result") is None, frame.get("result"))
        frame = request(lsp, 130, "workspace/symbol", {"query": "combine"})
        items = frame.get("result") or []
        rec.ok(
            "workspace/symbol with no roots still indexes open documents",
            any(item.get("name") == "combine" and item.get("location", {}).get("uri") == calc_uri for item in items),
            [item.get("name") for item in items],
        )
        frame = request(lsp, 131, "workspace/symbol")
        rec.ok("workspace/symbol without params returns an array", isinstance(frame.get("result"), list), type(frame.get("result")).__name__)
        frame = request(lsp, 132, "textDocument/doesNotExist")
        rec.ok("unknown method still returns -32601", error_code(frame) == -32601, error_code(frame))
        lsp.send(req(133, "shutdown"))
        frame = read_response(lsp, 133)
        rec.ok(
            "shutdown still returns null after navigation requests",
            "result" in frame and frame.get("result") is None and "error" not in frame,
            brief(frame),
        )
        lsp.send(notif("exit"))
        code = lsp.wait_exit(3.0)
        rec.ok("exit after a navigation session returns rc 0", code == 0, "rc=%r" % (code,))
        rec.note("invalid params -32602; missing file null results; default includeDeclaration; shutdown/exit intact")
    finally:
        lsp.close()


def case_c36(env, rec: Rec) -> None:
    lsp = Lsp()
    try:
        initialize(lsp)
        # 200 nested arrays are within themis_tir::parse_json_strict's 256-level
        # depth limit: the body parses and is rejected as a non-object request.
        lsp.send_raw_body(b"[" * 200 + b"]" * 200)
        frame = lsp.next_frame(FRAME_TIMEOUT)
        rec.ok(
            "200-deep JSON array parses and yields -32600 Invalid Request",
            frame is not None and error_code(frame) == -32600 and frame.get("id") is None,
            brief(frame) if frame else "no frame",
        )
        # 300 nested arrays exceed the 256-level limit: parse error, not a crash.
        lsp.send_raw_body(b"[" * 300 + b"]" * 300)
        frame = lsp.next_frame(FRAME_TIMEOUT)
        rec.ok(
            "300-deep JSON array exceeds the 256-level parser limit and yields -32700",
            frame is not None and error_code(frame) == -32700 and frame.get("id") is None,
            brief(frame) if frame else "no frame",
        )
        rec.ok(
            "depth-limit parse error response has jsonrpc 2.0",
            frame is not None and frame.get("jsonrpc") == "2.0",
            frame.get("jsonrpc") if frame else None,
        )
        # Review B2 reproduction: one valid Content-Length frame whose body is
        # 30000 opening brackets (no closing brackets). Parsing must stop at
        # the depth limit and answer -32700; the process must stay alive.
        lsp.send_raw_body(b"[" * 30000)
        frame = lsp.next_frame(FRAME_TIMEOUT)
        rec.ok(
            "valid frame with a 30k-deep '[' body yields -32700 with id null",
            frame is not None and error_code(frame) == -32700 and frame.get("id") is None,
            brief(frame) if frame else "no frame",
        )
        rec.ok("server process is still running after deep JSON frames", lsp.proc.poll() is None, "poll=%r" % (lsp.proc.poll(),))
        lsp.send(req(2, "textDocument/doesNotExist"))
        probe = read_response(lsp, 2)
        rec.ok("server answers a request after deep JSON frames", error_code(probe) == -32601, error_code(probe))
        # Existing strict-JSON profile (C23) is unchanged.
        lsp.send_raw_body(b'{"jsonrpc":"2.0","id":1.5,"method":"shutdown"}')
        frame = lsp.next_frame(FRAME_TIMEOUT)
        rec.ok(
            "existing float rejection (-32700, id null) is unchanged",
            frame is not None and error_code(frame) == -32700 and frame.get("id") is None,
            brief(frame) if frame else "no frame",
        )
        lsp.send(req(3, "shutdown"))
        frame = read_response(lsp, 3)
        rec.ok(
            "shutdown still returns null after deep JSON frames",
            "result" in frame and frame.get("result") is None and "error" not in frame,
            brief(frame),
        )
        lsp.send(notif("exit"))
        code = lsp.wait_exit(3.0)
        rec.ok("exit after deep JSON frames returns rc 0 (no SIGABRT)", code == 0, "rc=%r" % (code,))
        rec.ok(
            "stderr shows no stack overflow",
            "overflowed its stack" not in lsp.stderr_text and "SIGABRT" not in lsp.stderr_text,
            lsp.stderr_text.strip()[:200],
        )
        rec.note("deep JSON: 200-deep -> -32600; 300-deep and 30000-deep -> -32700 id null; process alive")
    finally:
        lsp.close()


def case_c37(env, rec: Rec) -> None:
    links = env["ws_links"]
    rec.ok(
        "symlink fixtures were created",
        links.get("ok") is True,
        None if links.get("ok") else "os.symlink unavailable",
    )
    if not links.get("ok"):
        return
    lsp = Lsp()
    try:
        frame = initialize(lsp, root_uri=links["root_uri"])
        rec.ok("initialize with the symlink-fixture rootUri succeeds", isinstance(frame.get("result"), dict))
        lsp.send(notif("initialized"))
        frame = request(lsp, 140, "workspace/symbol", {"query": ""})
        result = frame.get("result") or []
        names = [item.get("name") for item in result]
        rec.ok(
            "normal indexing still finds real files inside the root",
            "inside_fn" in names and "LinkInside" in names,
            names,
        )
        rec.ok(
            "symlinked directory and file outside the root are not followed",
            "secret_outside_fn" not in names and "LinkOutside" not in names,
            names,
        )
        uris = [item.get("location", {}).get("uri") for item in result]
        rec.ok(
            "no workspace symbol location points outside the configured root",
            all(str(uri).startswith(links["root_uri"]) for uri in uris),
            uris[:5],
        )
        frame = request(lsp, 141, "workspace/symbol", {"query": "secret"})
        rec.ok("query for the outside function returns no symbols", frame.get("result") == [], frame.get("result"))
        frame = request(lsp, 142, "workspace/symbol", {"query": "outside"})
        rec.ok("query for the outside module returns no symbols", frame.get("result") == [], frame.get("result"))
        frame = request(lsp, 143, "workspace/symbol", {"query": "inside_fn"})
        items = frame.get("result") or []
        rec.ok(
            "real in-root symbols remain queryable",
            [item.get("name") for item in items] == ["inside_fn"],
            [item.get("name") for item in items],
        )
    finally:
        lsp.close()
    # The configured root itself may be a symlink; it is canonicalized and followed.
    lsp = Lsp()
    try:
        frame = initialize(lsp, root_uri=links["root_link_uri"])
        rec.ok("initialize with a symlinked root succeeds", isinstance(frame.get("result"), dict))
        lsp.send(notif("initialized"))
        frame = request(lsp, 144, "workspace/symbol", {"query": "inside_fn"})
        result = frame.get("result") or []
        rec.ok(
            "a configured root that is itself a symlink is followed and indexed",
            [item.get("name") for item in result] == ["inside_fn"],
            [item.get("name") for item in result],
        )
        frame = request(lsp, 145, "workspace/symbol", {"query": "secret"})
        rec.ok("symlinks nested under a symlinked root are still skipped", frame.get("result") == [], frame.get("result"))
        rec.note("symlink policy: links inside roots skipped; configured root may be a symlink; outside symbols never indexed")
    finally:
        lsp.close()


def case_c38(env, rec: Rec) -> None:
    budget = env["ws_budget"]
    lsp = Lsp()
    try:
        frame = initialize(lsp, root_uri=budget["root_uri"])
        rec.ok("initialize with the budget workspace rootUri succeeds", isinstance(frame.get("result"), dict))
        lsp.send(notif("initialized"))
        frame = request(lsp, 150, "workspace/symbol", {"query": "budget_fn"})
        items = frame.get("result") or []
        names = [item.get("name") for item in items]
        included = ["budget_fn_%02d" % index for index in range(16)]
        rec.ok("16 one-MiB files fit the 16 MiB total-bytes budget and are indexed", names == included, names)
        rec.ok("the 17th one-MiB file is excluded by the total-bytes budget", "budget_fn_16" not in names, names)
        rec.ok(
            "budget-limited results are ordered by uri and range start",
            [(item["location"]["uri"], range_key(item["location"]["range"])) for item in items]
            == sorted((item["location"]["uri"], range_key(item["location"]["range"])) for item in items),
            [item.get("name") for item in items[:3]],
        )
        again = request(lsp, 151, "workspace/symbol", {"query": "budget_fn"}).get("result")
        rec.ok("budget-limited workspace result is deterministic across calls", again == items)
        probe = request(lsp, 152, "textDocument/doesNotExist")
        rec.ok("server still answers after budget-limited workspace indexing", error_code(probe) == -32601, error_code(probe))
    finally:
        lsp.close()
    lsp = Lsp()
    try:
        initialize(lsp, root_uri=budget["oversize_root_uri"])
        lsp.send(notif("initialized"))
        frame = request(lsp, 153, "workspace/symbol", {"query": "fn"})
        names = [item.get("name") for item in (frame.get("result") or [])]
        rec.ok("normal small file is indexed beside an oversized file", names == ["small_fn"], names)
        frame = request(lsp, 154, "workspace/symbol", {"query": "big_fn"})
        rec.ok("file larger than 1 MiB is skipped before being read or parsed", frame.get("result") == [], frame.get("result"))
        rec.note("workspace budget: 16 MiB total bytes (16 x 1 MiB indexed, 17th excluded); files over 1 MiB skipped")
    finally:
        lsp.close()


CASES = [
    ("C01", "initialize capabilities textDocumentSync and serverInfo", case_c01),
    ("C02", "initialized notification emits no frame", case_c02),
    ("C03", "didOpen valid program publishes empty diagnostics with version", case_c03),
    ("C04", "didOpen syntax error publishes SYN-* with zero-based range and themis-check parity", case_c04),
    ("C05", "didOpen type error publishes TYP-* with range parity", case_c05),
    ("C06", "didChange fixing source clears diagnostics", case_c06),
    ("C07", "didChange introducing error republishes diagnostics", case_c07),
    ("C08", "didClose publishes empty array, didChange after didClose is silent", case_c08),
    ("C09", "two open uris stay independent", case_c09),
    ("C10", "empty text does not crash and publishes a valid envelope", case_c10),
    ("C11", "non-ASCII text keeps server alive with valid envelope", case_c11),
    ("C12", "percent-encoded space uri round-trips through publishDiagnostics", case_c12),
    ("C13", "unknown request method returns -32601", case_c13),
    ("C14", "unknown notification is ignored and next request is answered", case_c14),
    ("C15", "malformed JSON body returns -32700 id null and server stays alive", case_c15),
    ("C16", "frame without Content-Length exits rc 1 instead of hanging", case_c16),
    ("C17", "request before initialize returns -32002", case_c17),
    ("C18", "second initialize returns -32600", case_c18),
    ("C19", "shutdown returns null then exit returns rc 0", case_c19),
    ("C20", "exit without shutdown returns rc 1", case_c20),
    ("C21", "two pipelined frames produce two responses in order", case_c21),
    ("C22", "multi-error file keeps diagnostic count and order stable across runs", case_c22),
    ("C23", "valid JSON with float number returns -32700 id null and server stays alive", case_c23),
    ("C24", "relatedInformation projects related span per section 6.2", case_c24),
    ("C25", "initialize advertises completion/navigation providers and UTF-16 position encoding", case_c25),
    ("C26", "documentSymbol hierarchy and ranges match themis-parse --json symbols", case_c26),
    ("C27", "completion scope, prefix filtering, member fields, builtins and keywords", case_c27),
    ("C28", "definition resolves fn, local, field, type, const, variant, trait and capability", case_c28),
    ("C29", "references cover declarations and uses with includeDeclaration control", case_c29),
    ("C30", "hover shows signatures, typed locals, bindings, builtins and symbol ids", case_c30),
    ("C31", "UTF-16 position mapping across surrogate pairs for definition/hover/references/completion", case_c31),
    ("C32", "tolerant parsing of incomplete and truncated source keeps editor features alive", case_c32),
    ("C33", "workspace/symbol indexes rootUri recursively, skips target/, and overlays open documents", case_c33),
    ("C34", "didChange reindexes symbols and invalidates the analysis cache", case_c34),
    ("C35", "invalid params, missing files, default reference context and lifecycle remain intact", case_c35),
    ("C36", "deep JSON nesting returns -32700 without crashing and keeps existing strict-JSON behaviour", case_c36),
    ("C37", "workspace/symbol never follows symlinked dirs or files outside the root; configured root symlink is allowed", case_c37),
    ("C38", "workspace/symbol enforces the 16 MiB total-bytes budget and the 1 MiB per-file cap", case_c38),
]


def run_case(case_id: str, title: str, function, env: dict) -> dict:
    rec = Rec()
    error = None
    try:
        function(env, rec)
    except Exception as exc:
        error = "%s: %s" % (type(exc).__name__, exc)
    passed = error is None and bool(rec.checks) and all(check["ok"] for check in rec.checks)
    if not passed and not rec.checks:
        rec.ok("case produced checks", False, error or "no checks recorded")
    entry = {
        "id": case_id,
        "title": title,
        "status": "PASS" if passed else "FAIL",
        "checks": rec.checks,
        "notes": rec.notes,
        "deviations": rec.deviations,
    }
    if error is not None:
        entry["error"] = sanitize(error)
    return entry


def write_results(entries: list) -> dict:
    passed = sum(1 for entry in entries if entry["status"] == "PASS")
    total = len(entries)
    deviations = []
    for entry in entries:
        for item in entry["deviations"]:
            deviations.append("%s: %s" % (entry["id"], item))
    results = {
        "suite": "themis-lsp independent stdio JSON-RPC conformance suite",
        "server": {"name": "themis-lsp", "version": "0.0.1"},
        "command": "python3 tests/lsp/run_lsp_suite.py",
        "editor_features": {
            "methods": [
                "textDocument/completion",
                "textDocument/definition",
                "textDocument/references",
                "textDocument/documentSymbol",
                "textDocument/hover",
                "workspace/symbol",
            ],
            "position_encoding": "utf-16",
            "document_symbol_reference": "themis-parse --json symbols",
            "workspace_symlink_policy": "symlinks inside roots skipped; configured root may be a symlink and is canonicalized",
            "workspace_total_bytes_budget": 16 * 1024 * 1024,
            "workspace_file_bytes_budget": 1024 * 1024,
            "json_nesting_depth_limit": 256,
            "case_range": "C25-C38",
        },
        "summary": {"total": total, "passed": passed, "failed": total - passed},
        "cases": entries,
        "spec_alignment": {
            "reference": "spec/diagnostics/themis-diagnostics-registry.md section 6.2",
            "deviations": deviations,
        },
    }
    (HERE / "RESULTS.json").write_text(json.dumps(results, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    verdict = "ALL %d CASES PASS" % total if passed == total else "%d/%d CASES PASS, %d FAILED" % (passed, total, total - passed)
    lines = [
        "# themis-lsp conformance results",
        "",
        "## Recorded run",
        "",
        "- Command: `python3 tests/lsp/run_lsp_suite.py`",
        "- Server under test: `themis-lsp` version `0.0.1`",
        "- Diagnostic mapping reference: `spec/diagnostics/themis-diagnostics-registry.md` section 6.2",
        "- Editor features under test: completion, definition, references, documentSymbol, hover, workspace/symbol (C25-C38)",
        "- Workspace policy: symlinks inside roots skipped, canonical root containment, 16 MiB total-bytes budget, 1 MiB per-file cap (C37, C38)",
        "- JSON nesting bound: 256 levels in `themis_tir::parse_json_strict`; deeper bodies return -32700 with id null (C36)",
        "- Position encoding for navigation ranges: UTF-16 code units; diagnostics keep the section 6.2 zero-based span projection",
        "- Document symbol parity reference: `themis-parse --json` symbols",
        "",
        "## Summary",
        "",
        "- Total cases: %d" % total,
        "- Passed: %d" % passed,
        "- Failed: %d" % (total - passed),
        "- Spec alignment deviations: %d" % len(deviations),
        "- Verdict: %s" % verdict,
        "",
        "## Case results",
        "",
        "| Case | Description | Result | Checks | Evidence |",
        "|---|---|---|---|---|",
    ]
    for entry in entries:
        checks_ok = sum(1 for check in entry["checks"] if check["ok"])
        checks_total = len(entry["checks"])
        evidence = "; ".join(entry["notes"])
        if entry.get("error"):
            evidence = (evidence + "; " if evidence else "") + "error: " + entry["error"]
        evidence = evidence.replace("|", "\\|").replace("\n", " ")
        lines.append(
            "| %s | %s | %s | %d/%d | %s |"
            % (entry["id"], entry["title"].replace("|", "\\|"), entry["status"], checks_ok, checks_total, evidence)
        )
    lines += [
        "",
        "## Editor feature coverage",
        "",
        "| Feature | Cases |",
        "|---|---|",
        "| initialize capabilities and UTF-16 position encoding | C25 |",
        "| `textDocument/documentSymbol` (hierarchy, ranges, compiler symbol parity) | C26, C32, C34 |",
        "| `textDocument/completion` (scope, prefix, member fields, builtins, keywords) | C27, C31, C32, C34 |",
        "| `textDocument/definition` | C28, C31, C32, C34 |",
        "| `textDocument/references` | C29, C31, C32, C34, C35 |",
        "| `textDocument/hover` | C30, C32, C34 |",
        "| `workspace/symbol` and rootUri workspace index | C33, C35 |",
        "| tolerant parsing of incomplete/truncated source | C31, C32 |",
        "| didChange reindex and cache invalidation | C34 |",
        "| error handling and lifecycle with navigation methods | C35 |",
        "| deep JSON nesting limit (256 levels) -> -32700, process survives | C36 |",
        "| workspace symlink containment (dir/file escape, configured root symlink) | C37 |",
        "| workspace total-bytes and per-file budgets | C38 |",
        "",
        "## Spec alignment",
        "",
        "Every diagnostic observed by the suite is validated against section 6.2 of the diagnostics registry:",
        "zero-based range, severity number, code, source, message, data, and relatedInformation.",
        "",
    ]
    if deviations:
        lines.append("Deviations:")
        lines.extend("- " + item for item in deviations)
    else:
        lines.append("Deviations: none.")
    lines.append("")
    (HERE / "RESULTS.md").write_text("\n".join(lines), encoding="utf-8")
    return results


def main() -> int:
    global TMP_ROOT
    ensure_binaries()
    temp = Path(tempfile.mkdtemp(prefix="themis-lsp-suite-"))
    TMP_ROOT = str(temp)
    env = {"texts": dict(FIXTURE_TEXT), "files": {}, "uris": {}}
    names = {
        "valid": "valid.themis",
        "syn": "syn.themis",
        "typ": "typ.themis",
        "multi": "multi.themis",
        "dup": "dup.themis",
        "nonascii": "nonascii.themis",
        "space": "with space.themis",
        "empty": "empty.themis",
        "calc": "calc.themis",
        "broken": "broken.themis",
        "truncated": "truncated.themis",
        "dot": "dot.themis",
        "rename": "rename.themis",
        "unicode": "unicode.themis",
    }
    try:
        for key, filename in names.items():
            path = temp / filename
            path.write_text(FIXTURE_TEXT[key], encoding="utf-8")
            env["files"][key] = path
            env["uris"][key] = path_to_uri(str(path))
        env["uris"]["missing"] = path_to_uri(str(temp / "missing.themis"))
        ws_root = temp / "workspace"
        ws_lib = ws_root / "lib"
        ws_target = ws_root / "target"
        ws_lib.mkdir(parents=True)
        ws_target.mkdir(parents=True)
        ws_main = ws_root / "main.themis"
        ws_util = ws_lib / "util.themis"
        ws_ignored = ws_target / "ignored.themis"
        ws_main.write_text(WS_MAIN_TEXT, encoding="utf-8")
        ws_util.write_text(WS_UTIL_TEXT, encoding="utf-8")
        ws_ignored.write_text(WS_IGNORED_TEXT, encoding="utf-8")
        env["ws"] = {
            "root_uri": path_to_uri(str(ws_root)),
            "main_uri": path_to_uri(str(ws_main)),
            "util_uri": path_to_uri(str(ws_util)),
            "overlay": WS_MAIN_TEXT.replace("  fn alpha_helper", WS_OPEN_INSERT + "  fn alpha_helper"),
        }
        # Symlink containment fixtures: outside/ holds a .themis file that the
        # workspace reaches only through a directory symlink and a file symlink.
        link_base = temp / "linkbase"
        link_root = link_base / "workspace"
        link_outside = link_base / "outside"
        link_root.mkdir(parents=True)
        link_outside.mkdir(parents=True)
        (link_root / "inside.themis").write_text(
            'module LinkInside id "lsp.link.inside" generation 1 aliasing tree_borrows do\n'
            "  fn inside_fn () -> Int effects none do\n"
            "    ret 0\n"
            "  end\n"
            "end\n",
            encoding="utf-8",
        )
        (link_outside / "outside.themis").write_text(
            'module LinkOutside id "lsp.link.outside" generation 1 aliasing tree_borrows do\n'
            "  fn secret_outside_fn () -> Int effects none do\n"
            "    ret 0\n"
            "  end\n"
            "end\n",
            encoding="utf-8",
        )
        root_link = link_base / "root_link"
        links_ok = True
        try:
            os.symlink(str(link_outside), str(link_root / "linked"))
            os.symlink(str(link_outside / "outside.themis"), str(link_root / "filelink.themis"))
            os.symlink(str(link_root), str(root_link))
        except OSError:
            links_ok = False
        env["ws_links"] = {
            "ok": links_ok,
            "root_uri": path_to_uri(str(link_root)),
            "root_link_uri": path_to_uri(str(root_link)),
        }
        # Budget fixtures: 17 files of exactly 1 MiB each; the public total
        # budget is 16 MiB, so 16 are indexed and the 17th is excluded.
        budget_root = temp / "budget_workspace"
        budget_root.mkdir()
        for index in range(17):
            (budget_root / ("budget_%02d.themis" % index)).write_text(
                sized_source("B%02d" % index, "budget_fn_%02d" % index, 1024 * 1024),
                encoding="utf-8",
            )
        oversize_root = temp / "oversize_workspace"
        oversize_root.mkdir()
        (oversize_root / "small.themis").write_text(
            'module Small id "lsp.budget.small" generation 1 aliasing tree_borrows do\n'
            "  fn small_fn () -> Int effects none do\n"
            "    ret 0\n"
            "  end\n"
            "end\n",
            encoding="utf-8",
        )
        (oversize_root / "big.themis").write_text(
            sized_source("Big", "big_fn", 1024 * 1024 + 1),
            encoding="utf-8",
        )
        env["ws_budget"] = {
            "root_uri": path_to_uri(str(budget_root)),
            "oversize_root_uri": path_to_uri(str(oversize_root)),
        }
        entries = [run_case(case_id, title, function, env) for case_id, title, function in CASES]
        results = write_results(entries)
        for entry in entries:
            print("%s %s  %s" % (entry["id"], entry["status"], entry["title"]))
        summary = results["summary"]
        if summary["failed"] == 0:
            print("ALL %d CASES PASS" % summary["total"])
            return 0
        print("%d/%d CASES PASS, %d FAILED" % (summary["passed"], summary["total"], summary["failed"]))
        return 1
    finally:
        shutil.rmtree(temp, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
