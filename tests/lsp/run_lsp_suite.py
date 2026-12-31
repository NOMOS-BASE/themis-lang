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

FIXTURE_TEXT = {
    "valid": VALID_TEXT,
    "syn": SYN_TEXT,
    "typ": TYP_TEXT,
    "multi": MULTI_TEXT,
    "dup": DUP_TEXT,
    "nonascii": NONASCII_TEXT,
    "space": VALID_TEXT,
    "empty": "",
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


def ensure_binaries() -> None:
    manifest = str(ROOT / "compiler" / "Cargo.toml")
    jobs = []
    if not LSP_BIN.exists():
        jobs.append(["-p", "themis-lsp", "--bin", "themis-lsp"])
    if not CHECK_BIN.exists():
        jobs.append(["-p", "themis-typeck", "--bin", "themis-check"])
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


def initialize(lsp: Lsp, req_id: int = 1) -> dict:
    lsp.send(
        req(
            req_id,
            "initialize",
            {
                "processId": None,
                "rootUri": None,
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
    }
    try:
        for key, filename in names.items():
            path = temp / filename
            path.write_text(FIXTURE_TEXT[key], encoding="utf-8")
            env["files"][key] = path
            env["uris"][key] = path_to_uri(str(path))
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
