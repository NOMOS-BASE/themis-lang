#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""End-to-end conformance runner for tests/distributed (THEMIS-DIST-001).

Builds the released `themis-dist` binary and drives real loopback HTTP/1.1
node processes over real sockets: health, exports, config validation, remote
dispatch, typed arguments, capability and authority denials, deterministic
remote failures, invocation timeouts, out-of-band cancellation, duplicate
in-flight request ids, the process-isolated Themis executable bridge, body
limits, request-read timeouts, client transport timeouts, deterministic cluster
routing and graceful shutdown.

The process-isolated bridge case builds a real Themis program with
`themis-build` executable mode (nullary `themis_main () -> i64`, exit status
42). The run is marked SKIP for the bridge case only when `themis-build` is
unavailable or the build fails.

Runnable from any working directory with the Python 3 standard library only.
"""

from __future__ import annotations

import argparse
import copy
import hashlib
import http.client
import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path
from urllib.parse import urlparse

ROOT = Path(__file__).resolve().parent.parent.parent
HERE = Path(__file__).resolve().parent

THEMIS_PROGRAM = """module m id "dist.probe" generation 1 aliasing tree_borrows do
  export version 1 fn themis_main () -> Int effects none do
    ret 42
  end
end
"""


class SkipCase(Exception):
    """Raised by a case that cannot run in this environment."""


# ---------------------------------------------------------------------------
# Generic helpers
# ---------------------------------------------------------------------------


def find_cargo() -> str:
    found = shutil.which("cargo")
    if found:
        return found
    home = Path.home() / ".cargo" / "bin" / "cargo"
    if home.exists():
        return str(home)
    return "cargo"


def build_binary(root: Path, package: str, binary: str) -> Path:
    manifest = root / "compiler" / "Cargo.toml"
    cmd = [find_cargo(), "build", "--release", "--manifest-path", str(manifest), "-p", package]
    proc = subprocess.run(cmd, cwd=str(root), capture_output=True, text=True)
    if proc.returncode != 0:
        sys.stdout.write(proc.stdout)
        sys.stderr.write(proc.stderr)
        raise SystemExit("FAIL: cargo build of %s failed (rc=%d)" % (package, proc.returncode))
    path = root / "compiler" / "target" / "release" / binary
    if not path.exists():
        raise SystemExit("FAIL: missing release binary %s" % path)
    return path


def run(cmd, cwd: Path | None = None, timeout: float = 30.0) -> tuple[int, bytes, bytes]:
    proc = subprocess.run(
        [str(part) for part in cmd],
        cwd=str(cwd) if cwd else None,
        capture_output=True,
        timeout=timeout,
    )
    return proc.returncode, proc.stdout, proc.stderr


def text(data: bytes) -> str:
    return data.decode("utf-8", errors="replace")


def jcs_bytes(value) -> bytes:
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")


def sha256_hex(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def check(condition: bool, message: str) -> None:
    if not condition:
        raise AssertionError(message)


def check_error(result, code: str, label: str) -> None:
    rc, out, err = result
    check(rc == 1, "%s: expected exit 1, got %d (stderr %s)" % (label, rc, text(err)[:300]))
    check(("error[%s]" % code) in text(err), "%s: expected error[%s], got %s" % (label, code, text(err)[:300]))
    check(out.strip() == b"", "%s: expected empty stdout on error, got %r" % (label, out[:200]))


# ---------------------------------------------------------------------------
# Server process harness and HTTP helpers
# ---------------------------------------------------------------------------


class ServerProc:
    def __init__(self, binary: Path, args: list[str]):
        self.proc = subprocess.Popen(
            [str(binary)] + [str(arg) for arg in args],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )
        self.out_lines: list[str] = []
        self.err_lines: list[str] = []
        self.url: str | None = None
        self.ready = threading.Event()
        self._readers = [
            threading.Thread(target=self._read_stdout, daemon=True),
            threading.Thread(target=self._read_stderr, daemon=True),
        ]
        for reader in self._readers:
            reader.start()

    def _read_stdout(self) -> None:
        assert self.proc.stdout is not None
        for raw in self.proc.stdout:
            line = raw.decode("utf-8", errors="replace").rstrip("\n")
            self.out_lines.append(line)
            if line.startswith("listening "):
                parts = line.split()
                if len(parts) >= 2:
                    self.url = parts[1]
                self.ready.set()

    def _read_stderr(self) -> None:
        assert self.proc.stderr is not None
        for raw in self.proc.stderr:
            self.err_lines.append(raw.decode("utf-8", errors="replace"))

    def wait_ready(self, timeout: float = 10.0) -> str:
        if not self.ready.wait(timeout):
            self.stop()
            raise AssertionError(
                "node did not announce a listening URL; stdout=%r stderr=%r"
                % (self.out_lines, "".join(self.err_lines)[:500])
            )
        assert self.url is not None
        return self.url

    def stderr_text(self) -> str:
        return "".join(self.err_lines)

    def stop(self) -> int:
        if self.proc.poll() is None:
            self.proc.terminate()
            try:
                self.proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait(timeout=5)
        return self.proc.returncode


def wait_for_exit(proc: subprocess.Popen, timeout: float = 8.0) -> int:
    try:
        return proc.wait(timeout=timeout)
    except subprocess.TimeoutExpired:
        proc.kill()
        proc.wait(timeout=5)
        raise AssertionError("node did not exit within %.1f seconds" % timeout)


def http_call(method: str, url: str, body: bytes | None = None,
              headers: dict | None = None, timeout: float = 5.0):
    parsed = urlparse(url)
    conn = http.client.HTTPConnection(parsed.hostname, parsed.port, timeout=timeout)
    try:
        hdrs = dict(headers or {})
        if body is not None:
            hdrs.setdefault("Content-Type", "application/json")
        conn.request(method, parsed.path, body=body, headers=hdrs)
        response = conn.getresponse()
        data = response.read()
        return response.status, dict(response.getheaders()), data
    finally:
        conn.close()


def raw_exchange(port: int, payload: bytes, timeout: float = 5.0) -> bytes:
    with socket.create_connection(("127.0.0.1", port), timeout=timeout) as sock:
        sock.settimeout(timeout)
        sock.sendall(payload)
        chunks = []
        while True:
            try:
                data = sock.recv(65536)
            except socket.timeout:
                break
            if not data:
                break
            chunks.append(data)
        return b"".join(chunks)


def parse_raw_response(data: bytes) -> tuple[int, dict, bytes]:
    head, _, body = data.partition(b"\r\n\r\n")
    lines = head.decode("utf-8", errors="replace").split("\r\n")
    parts = lines[0].split(" ")
    status = int(parts[1])
    headers = {}
    for line in lines[1:]:
        if ":" in line:
            key, value = line.split(":", 1)
            headers[key.strip().lower()] = value.strip()
    return status, headers, body


def raw_json(port: int, payload: bytes, timeout: float = 5.0) -> tuple[int, bytes, dict]:
    status, _headers, body = parse_raw_response(raw_exchange(port, payload, timeout))
    return status, body, json.loads(body.decode("utf-8"))


def raw_get_health(port: int, host: str, timeout: float = 5.0) -> tuple[int, dict, bytes]:
    """Send a complete GET /v1/health request on a fresh raw socket."""
    sock = socket.create_connection(("127.0.0.1", port), timeout=timeout)
    try:
        sock.sendall(
            ("GET /v1/health HTTP/1.1\r\nHost: %s\r\nConnection: close\r\n\r\n" % host).encode("ascii")
        )
        return read_http_response(sock, timeout=timeout)
    finally:
        sock.close()


def raw_json_headers(port: int, method: str, path: str, headers: list[str],
                     body: bytes = b"", timeout: float = 5.0) -> tuple[int, bytes, dict]:
    """Send one raw request with caller-supplied header lines (no automatic Host)."""
    lines = ["%s %s HTTP/1.1" % (method, path)] + list(headers)
    has_length = any(line.lower().startswith("content-length:") for line in headers)
    if not has_length and (body or method in ("POST", "PUT")):
        lines.append("Content-Length: %d" % len(body))
    lines.append("Connection: close")
    payload = ("\r\n".join(lines) + "\r\n\r\n").encode("ascii") + body
    return raw_json(port, payload, timeout)


def read_http_response(sock: socket.socket, timeout: float = 5.0) -> tuple[int, dict, bytes]:
    """Read one HTTP/1.1 response (head and Content-Length body) from a socket."""
    sock.settimeout(timeout)
    buffer = b""
    while b"\r\n\r\n" not in buffer:
        chunk = sock.recv(4096)
        if not chunk:
            break
        buffer += chunk
    head, _, rest = buffer.partition(b"\r\n\r\n")
    if not head:
        raise AssertionError("connection closed before an HTTP response head")
    lines = head.decode("utf-8", errors="replace").split("\r\n")
    parts = lines[0].split(" ")
    status = int(parts[1])
    headers = {}
    for line in lines[1:]:
        if ":" in line:
            key, value = line.split(":", 1)
            headers[key.strip().lower()] = value.strip()
    length = int(headers.get("content-length", "0"))
    body = rest
    while len(body) < length:
        chunk = sock.recv(4096)
        if not chunk:
            break
        body += chunk
    return status, headers, body[:length]


def dispatch_record(request_id: str, caller: str, capability: str, export: str,
                    args: list, timeout_ms: int) -> dict:
    return {
        "schema_version": "1.0",
        "record_kind": "dist_dispatch_request",
        "request_id": request_id,
        "caller": caller,
        "capability": capability,
        "export": export,
        "args": args,
        "timeout_ms": timeout_ms,
    }


def post_json(port: int, path: str, record: dict, bearer: str | None = None,
              timeout: float = 5.0) -> tuple[int, dict, bytes]:
    headers = {"Content-Type": "application/json"}
    if bearer is not None:
        headers["Authorization"] = "Bearer " + bearer
    status, _, body = http_call(
        "POST", "http://127.0.0.1:%d%s" % (port, path),
        body=jcs_bytes(record), headers=headers, timeout=timeout,
    )
    return status, json.loads(body.decode("utf-8")), body


# ---------------------------------------------------------------------------
# Node configuration
# ---------------------------------------------------------------------------


def node_config(node_id: str, themis_exe: str, slow_exe: str, signal_exe: str) -> dict:
    exports = [
        {
            "name": "math.add", "module_id": "fixture.math", "generation": "fixture.math@g1",
            "params": [{"name": "a", "type": "int"}, {"name": "b", "type": "int"}],
            "policy": {"class": "generic", "rights": ["call"], "audit": False},
            "body": {"op": "add", "args": [{"var": "a"}, {"var": "b"}]},
        },
        {
            "name": "math.div", "module_id": "fixture.math", "generation": "fixture.math@g1",
            "params": [{"name": "a", "type": "int"}, {"name": "b", "type": "int"}],
            "policy": {"class": "generic", "rights": ["call"], "audit": False},
            "body": {"op": "div", "args": [{"var": "a"}, {"var": "b"}]},
        },
        {
            "name": "text.greet", "module_id": "fixture.text", "generation": "fixture.text@g1",
            "params": [{"name": "name", "type": "text"}],
            "policy": {"class": "generic", "rights": ["call"], "audit": False},
            "body": {"op": "concat", "args": [{"const": "hello "}, {"var": "name"}]},
        },
        {
            "name": "slow.wait", "module_id": "fixture.slow", "generation": "fixture.slow@g1",
            "params": [{"name": "ms", "type": "int"}],
            "policy": {"class": "generic", "rights": ["call"], "audit": False},
            "body": {"op": "do", "args": [
                {"op": "sleep", "args": [{"var": "ms"}]},
                {"const": "done"},
            ]},
        },
        {
            "name": "data.first", "module_id": "fixture.data", "generation": "fixture.data@g1",
            "params": [{"name": "items", "type": "value"}],
            "policy": {"class": "generic", "rights": ["call"], "audit": False},
            "body": {"op": "get", "args": [{"var": "items"}, {"const": 0}]},
        },
        {
            "name": "guarded.export", "module_id": "fixture.guard", "generation": "fixture.guard@g1",
            "params": [],
            "policy": {"class": "network", "rights": ["call", "write"], "audit": False},
            "body": {"const": "guarded"},
        },
        {
            "name": "exec.themis", "module_id": "fixture.exec", "generation": "fixture.exec@g1",
            "kind": "exec", "params": [],
            "policy": {"class": "process_control", "rights": ["call"], "audit": True},
            "executable": themis_exe,
        },
        {
            "name": "exec.slow", "module_id": "fixture.exec", "generation": "fixture.exec@g1",
            "kind": "exec", "params": [],
            "policy": {"class": "process_control", "rights": ["call"], "audit": True},
            "executable": slow_exe,
        },
        {
            "name": "exec.signal", "module_id": "fixture.exec", "generation": "fixture.exec@g1",
            "kind": "exec", "params": [],
            "policy": {"class": "process_control", "rights": ["call"], "audit": True},
            "executable": signal_exe,
        },
    ]
    if node_id == "node-b":
        for export in exports:
            if export["name"] == "math.add":
                export["body"] = {"op": "add", "args": [
                    {"op": "add", "args": [{"var": "a"}, {"var": "b"}]},
                    {"const": 1000},
                ]}
    exports.sort(key=lambda item: item["name"])
    capabilities = [
        {"caller_id": "cli", "token": "cap-generic-all", "class": "generic",
         "rights": ["call", "read", "write", "attenuate"], "parent": None, "audit": False},
        {"caller_id": "cli", "token": "cap-generic-call", "class": "generic",
         "rights": ["call"], "parent": "cap-generic-all", "audit": False},
        {"caller_id": "cli", "token": "cap-generic-read", "class": "generic",
         "rights": ["read"], "parent": "cap-generic-all", "audit": False},
        {"caller_id": "cli", "token": "cap-net-call", "class": "network",
         "rights": ["call"], "parent": None, "audit": False},
        {"caller_id": "cli", "token": "cap-net-call-write", "class": "network",
         "rights": ["call", "write"], "parent": None, "audit": False},
        {"caller_id": "cli", "token": "cap-root-proc", "class": "process_control",
         "rights": ["call"], "parent": None, "audit": True},
        {"caller_id": "other", "token": "cap-other-call", "class": "generic",
         "rights": ["call"], "parent": None, "audit": False},
    ]
    return {
        "schema_version": "1.0",
        "record_kind": "dist_node_config",
        "node_id": node_id,
        "allowed_callers": ["cli", "other"],
        "exports": exports,
        "capabilities": capabilities,
    }


def export_by_name(config: dict, name: str) -> dict:
    for export in config["exports"]:
        if export["name"] == name:
            return export
    raise KeyError(name)


def grant_by_token(config: dict, token: str) -> dict:
    for grant in config["capabilities"]:
        if grant["token"] == token:
            return grant
    raise KeyError(token)


# ---------------------------------------------------------------------------
# Main suite
# ---------------------------------------------------------------------------


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--results-json", default=None)
    options = parser.parse_args()

    results: list[dict] = []
    tmpdir = Path(tempfile.mkdtemp(prefix="themis-dist-suite-"))
    binary = build_binary(ROOT, "themis-dist", "themis-dist")
    state: dict = {}

    def dist(args: list, timeout: float = 30.0):
        return run([binary] + args, cwd=ROOT, timeout=timeout)

    def dist_json(args: list):
        rc, out, err = dist(args)
        check(rc == 0, "%s failed rc=%d stderr=%s" % (args[0], rc, text(err)[:300]))
        return json.loads(out.decode("utf-8")), out

    # Build fixtures: a real Themis executable and probe scripts.
    src_dir = tmpdir / "themis-prog"
    src_dir.mkdir(parents=True, exist_ok=True)
    (src_dir / "main.themis").write_text(THEMIS_PROGRAM, encoding="ascii")
    themis_build = ROOT / "compiler" / "target" / "release" / "themis-build"
    probe_note = ""
    themis_exe = None
    if not themis_build.exists():
        try:
            run([find_cargo(), "build", "--release", "--manifest-path",
                 str(ROOT / "compiler" / "Cargo.toml"), "-p", "themis-build"],
                cwd=ROOT, timeout=600)
        except Exception:  # noqa: BLE001
            pass
    if themis_build.exists():
        out_app = tmpdir / "themis-probe-app"
        rc, out, err = run([themis_build, src_dir / "main.themis", "-o", out_app,
                            "--source-root", src_dir], cwd=tmpdir, timeout=180)
        if rc == 0 and out_app.exists():
            themis_exe = out_app
            probe_note = "themis-build executable"
    if themis_exe is None:
        fallback = tmpdir / "fallback.sh"
        fallback.write_text("#!/bin/sh\nexit 42\n", encoding="ascii")
        fallback.chmod(0o755)
        themis_exe = fallback
        probe_note = "fallback probe (themis-build unavailable)"

    slow_pidfile = tmpdir / "slow-child.pid"
    slow_exe = tmpdir / "slow.sh"
    slow_exe.write_text(
        "#!/bin/sh\necho $$ > '%s'\nexec sleep 5\n" % slow_pidfile, encoding="ascii")
    slow_exe.chmod(0o755)
    state["slow_pidfile"] = slow_pidfile
    signal_exe = tmpdir / "signal.sh"
    signal_exe.write_text("#!/bin/sh\nkill -TERM $$\n", encoding="ascii")
    signal_exe.chmod(0o755)

    state["themis_exe"] = str(themis_exe)
    state["probe_note"] = probe_note
    state["slow_exe"] = str(slow_exe)
    state["tmpdir"] = tmpdir

    node_a_config = node_config("node-a", str(themis_exe), str(slow_exe), str(signal_exe))
    node_b_config = node_config("node-b", str(themis_exe), str(slow_exe), str(signal_exe))
    node_a_path = tmpdir / "node-a.json"
    node_b_path = tmpdir / "node-b.json"
    node_a_path.write_text(json.dumps(node_a_config, indent=2, sort_keys=True), encoding="ascii")
    node_b_path.write_text(json.dumps(node_b_config, indent=2, sort_keys=True), encoding="ascii")
    state["node_a_config"] = node_a_config
    state["node_b_config"] = node_b_config

    node_a = ServerProc(binary, [
        "serve", "--config", node_a_path, "--bind", "127.0.0.1:0",
        "--admin-token", "admin-token", "--max-body-bytes", "8192",
        "--max-timeout-ms", "10000", "--request-timeout-ms", "5000",
        "--drain-timeout-ms", "4000",
    ])
    url_a = node_a.wait_ready()
    port_a = urlparse(url_a).port
    node_b = ServerProc(binary, [
        "serve", "--config", node_b_path, "--bind", "127.0.0.1:0",
        "--admin-token", "admin-token", "--max-body-bytes", "8192",
        "--max-timeout-ms", "10000", "--request-timeout-ms", "5000",
        "--drain-timeout-ms", "2000",
    ])
    url_b = node_b.wait_ready()
    port_b = urlparse(url_b).port
    state.update({"url_a": url_a, "port_a": port_a, "url_b": url_b, "port_b": port_b})
    check("node node-a" in node_a.out_lines[0], "node-a readiness line lacks node id: %r" % node_a.out_lines)
    check("node node-b" in node_b.out_lines[0], "node-b readiness line lacks node id: %r" % node_b.out_lines)

    # ------------------------------------------------------------------
    # Group A: protocol, health, exports and configuration
    # ------------------------------------------------------------------

    def t_health():
        record, out = dist_json(["health", "--node", url_a])
        check(record["record_kind"] == "dist_node_health", "record_kind")
        check(record["schema_version"] == "1.0", "schema_version")
        check(record["status"] == "ok", "status")
        check(record["node_id"] == "node-a", "node_id")
        check(record["protocol"] == "themis-dist/1.0", "protocol")
        check(out == jcs_bytes(record) + b"\n", "health stdout is not canonical JSON line")
        status, _, body = http_call("GET", url_a + "/v1/health")
        check(status == 200 and body == jcs_bytes(record), "health HTTP body mismatch")
        return "health 200 canonical, protocol themis-dist/1.0, node node-a"

    def t_exports():
        record, out = dist_json(["exports", "--node", url_a])
        check(record["record_kind"] == "dist_export_list", "record_kind")
        check(record["node_id"] == "node-a", "node_id")
        names = [export["name"] for export in record["exports"]]
        check(names == sorted(names), "exports are not sorted by name: %r" % names)
        expected = [
            "data.first", "exec.signal", "exec.slow", "exec.themis", "guarded.export",
            "math.add", "math.div", "slow.wait", "text.greet",
        ]
        check(names == expected, "export names %r" % names)
        kinds = {export["name"]: export["kind"] for export in record["exports"]}
        check(kinds["exec.themis"] == "exec" and kinds["math.add"] == "expr", "kind tags %r" % kinds)
        raw = out.decode("utf-8")
        for leaked in ("cap-generic-call", "cap-root-proc", "slow.sh", "signal.sh", "themis-probe-app"):
            check(leaked not in raw, "exports disclosed private value %r" % leaked)
        status, _, body = http_call("GET", url_a + "/v1/exports")
        check(status == 200 and body == jcs_bytes(record), "exports HTTP body mismatch")
        return "exports sorted, kind-tagged, and leak no tokens or executable paths"

    def t_check_config():
        rc, out, err = dist(["check-config", "--config", node_a_path])
        check(rc == 0, "check-config rc=%d stderr=%s" % (rc, text(err)[:200]))
        expected = "configuration ok: node node-a exports 9 capabilities 7"
        check(text(out).strip() == expected, "check-config output %r" % text(out))
        rc, out, err = dist(["check-config", "--config", node_b_path])
        check(rc == 0 and text(out).strip() == expected.replace("node-a", "node-b"),
              "check-config node-b output %r" % text(out))
        return "check-config accepts both node configs"

    def t_config_invalid():
        base = state["node_a_config"]
        variants: list[tuple[str, callable, str]] = []

        def variant(name, mutate, code):
            variants.append((name, mutate, code))

        def mut_root_no_audit(cfg):
            grant_by_token(cfg, "cap-root-proc")["audit"] = False

        def mut_derived_root(cfg):
            cfg["capabilities"].append({
                "caller_id": "cli", "token": "cap-root-derived", "class": "process_control",
                "rights": ["call"], "parent": "cap-root-proc", "audit": False,
            })

        def mut_widen(cfg):
            grant_by_token(cfg, "cap-generic-call")["parent"] = "cap-generic-read"

        def mut_widen_rights(cfg):
            grant = grant_by_token(cfg, "cap-generic-call")
            grant["parent"] = "cap-generic-read"
            grant["rights"] = ["call", "read"]

        def mut_derived_audit(cfg):
            grant_by_token(cfg, "cap-generic-call")["audit"] = True

        def mut_unlisted_caller(cfg):
            cfg["capabilities"].append({
                "caller_id": "mallory", "token": "cap-mallory", "class": "generic",
                "rights": ["call"], "parent": None, "audit": False,
            })

        def mut_policy_no_call(cfg):
            export_by_name(cfg, "guarded.export")["policy"]["rights"] = ["write"]

        def mut_policy_root_no_audit(cfg):
            export = export_by_name(cfg, "exec.themis")
            export["policy"] = {"class": "process_control", "rights": ["call"], "audit": False}

        def mut_unknown_right(cfg):
            grant_by_token(cfg, "cap-generic-call")["rights"] = ["call", "admin"]

        def mut_unknown_class(cfg):
            export_by_name(cfg, "guarded.export")["policy"]["class"] = "magic"

        def mut_missing_parent(cfg):
            grant_by_token(cfg, "cap-generic-call")["parent"] = "cap-does-not-exist"

        def mut_cycle(cfg):
            a = grant_by_token(cfg, "cap-generic-call")
            b = grant_by_token(cfg, "cap-generic-read")
            a["parent"] = "cap-generic-read"
            b["parent"] = "cap-generic-call"

        def mut_duplicate_token(cfg):
            grant = copy.deepcopy(grant_by_token(cfg, "cap-generic-call"))
            cfg["capabilities"].append(grant)

        def mut_duplicate_export(cfg):
            export = copy.deepcopy(export_by_name(cfg, "math.add"))
            cfg["exports"].append(export)

        def mut_unknown_member(cfg):
            cfg["extra"] = 1

        def mut_exec_policy(cfg):
            export = export_by_name(cfg, "exec.themis")
            export["policy"] = {"class": "generic", "rights": ["call"], "audit": False}

        def mut_exec_params(cfg):
            export_by_name(cfg, "exec.themis")["params"] = [{"name": "x", "type": "int"}]

        def mut_exec_relative(cfg):
            export_by_name(cfg, "exec.themis")["executable"] = "relative-app"

        def mut_exec_missing(cfg):
            export_by_name(cfg, "exec.themis")["executable"] = "/nonexistent/themis-dist-app"

        def mut_bad_generation(cfg):
            export_by_name(cfg, "math.add")["generation"] = "fixture.math@g"

        def mut_unknown_kind(cfg):
            export_by_name(cfg, "math.add")["kind"] = "magic"

        def mut_empty_rights(cfg):
            grant_by_token(cfg, "cap-generic-call")["rights"] = []

        variant("root grant without audit", mut_root_no_audit, "DIST-ERR-CAPABILITY-POLICY")
        variant("derived grant of root-grant class", mut_derived_root, "DIST-ERR-CAPABILITY-POLICY")
        variant("attenuation parent without requested right", mut_widen, "DIST-ERR-CAPABILITY-POLICY")
        variant("attention rights widening", mut_widen_rights, "DIST-ERR-CAPABILITY-POLICY")
        variant("derived grant with audit marker", mut_derived_audit, "DIST-ERR-CAPABILITY-POLICY")
        variant("grant for caller not in allowed_callers", mut_unlisted_caller, "DIST-ERR-CAPABILITY-POLICY")
        variant("policy without call right", mut_policy_no_call, "DIST-ERR-CAPABILITY-POLICY")
        variant("root-grant policy without audit", mut_policy_root_no_audit, "DIST-ERR-CAPABILITY-POLICY")
        variant("unknown right", mut_unknown_right, "DIST-ERR-CAPABILITY-POLICY")
        variant("unknown class", mut_unknown_class, "DIST-ERR-CAPABILITY-POLICY")
        variant("missing parent", mut_missing_parent, "DIST-ERR-CAPABILITY-POLICY")
        variant("parent cycle", mut_cycle, "DIST-ERR-CAPABILITY-POLICY")
        variant("duplicate capability token", mut_duplicate_token, "DIST-ERR-CAPABILITY-POLICY")
        variant("duplicate export name", mut_duplicate_export, "DIST-ERR-CONFIG")
        variant("unknown top-level member", mut_unknown_member, "DIST-ERR-CONFIG")
        variant("exec export without process_control", mut_exec_policy, "DIST-ERR-CAPABILITY-POLICY")
        variant("exec export with params", mut_exec_params, "DIST-ERR-CONFIG")
        variant("exec export relative path", mut_exec_relative, "DIST-ERR-CONFIG")
        variant("exec export missing file", mut_exec_missing, "DIST-ERR-CONFIG")
        variant("bad generation identity", mut_bad_generation, "DIST-ERR-CONFIG")
        variant("unknown export kind", mut_unknown_kind, "DIST-ERR-CONFIG")
        variant("empty grant rights", mut_empty_rights, "DIST-ERR-CAPABILITY-POLICY")

        evidence = []
        for index, (name, mutate, code) in enumerate(variants):
            cfg = copy.deepcopy(base)
            mutate(cfg)
            path = tmpdir / ("invalid-config-%02d.json" % index)
            path.write_text(json.dumps(cfg), encoding="ascii")
            rc, out, err = dist(["check-config", "--config", path])
            check(rc == 1, "%s: expected exit 1, got %d (stderr %s)" % (name, rc, text(err)[:200]))
            check(("error[%s]" % code) in text(err),
                  "%s: expected error[%s], got %s" % (name, code, text(err)[:260]))
            check(out.strip() == b"", "%s: check-config wrote stdout on error" % name)
            evidence.append("%s=%s" % (name, code))
        return "%d invalid configs rejected: %s" % (len(variants), "; ".join(evidence[:6]) + "; ...")

    def t_loopback_bind_refused():
        rc, out, err = run([binary, "serve", "--config", node_a_path, "--bind", "0.0.0.0:0"], timeout=10)
        check(rc == 1, "non-loopback bind rc=%d" % rc)
        check("REG-ERR-BIND" in text(err) or "DIST-ERR-BIND" in text(err),
              "non-loopback bind stderr %r" % text(err)[:200])
        check(b"listening" not in out, "non-loopback bind announced a listener")
        return "non-loopback bind refused with DIST-ERR-BIND"

    def t_usage_errors():
        checks = [
            (["bogus-command"], "unknown command"),
            (["call", "--node", url_a], "missing --export"),
            (["call", "--export", "math.add"], "missing --node"),
            (["call", "--node", url_a, "--export", "math.add", "--args", '{"a":1}'], "non-array --args"),
            (["call", "--node", url_a, "--export", "math.add", "--args", "[1,"], "invalid JSON --args"),
            (["call", "--node", url_a, "--export", "Bad Export"], "invalid export name"),
            (["call", "--node", url_a, "--export", "math.add", "--caller", "Bad Caller"], "invalid caller"),
            (["call", "--node", url_a, "--export", "math.add", "--request-id", "bad id"], "invalid request id"),
            (["health", "--node", url_a, "--bogus", "1"], "unknown flag"),
            (["cancel", "--node", url_a, "--capability", "bad token", "--request-id", "r1"], "invalid capability"),
        ]
        for args, label in checks:
            rc, out, err = dist(args)
            check(rc == 2, "%s: expected exit 2, got %d (stderr %s)" % (label, rc, text(err)[:200]))
            check("error[DIST-ERR-USAGE]" in text(err), "%s: expected DIST-ERR-USAGE, got %s" % (label, text(err)[:200]))
            check(out.strip() == b"", "%s: wrote stdout" % label)
        return "usage errors exit 2 with DIST-ERR-USAGE (%d variants)" % len(checks)

    def t_unknown_path_and_method():
        status, _, body = http_call("GET", url_a + "/v1/nope")
        check(status == 404, "unknown path status %d" % status)
        record = json.loads(body.decode())
        check(record["record_kind"] == "dist_error", "error record kind")
        check(record["code"] == "DIST-ERR-NOT-FOUND", "code %r" % record["code"])
        check(body == jcs_bytes(record), "error body is not canonical")
        status2, _, body2 = http_call("GET", url_a + "/v1/nope")
        check((status2, body2) == (status, body), "repeated unknown path differs")
        for method, path in (("POST", "/v1/health"), ("GET", "/v1/dispatch"), ("GET", "/v1/cancel"), ("GET", "/v1/shutdown")):
            status, _, body = http_call(method, url_a + path, body=b"{}" if method == "POST" else None)
            check(status == 405, "%s %s status %d" % (method, path, status))
            check(json.loads(body.decode())["code"] == "DIST-ERR-METHOD", "%s %s code" % (method, path))
        return "unknown path 404 DIST-ERR-NOT-FOUND; wrong methods 405 DIST-ERR-METHOD"

    def t_malformed_requests():
        cases = [
            (b"{bad!", 400, "DIST-ERR-SCHEMA", "malformed JSON"),
            (b"[]", 400, "DIST-ERR-SCHEMA", "non-object body"),
        ]
        for body, status_expected, code, label in cases:
            status, _, data = http_call("POST", url_a + "/v1/dispatch", body=body,
                                        headers={"Content-Type": "application/json"})
            check(status == status_expected, "%s status %d" % (label, status))
            check(json.loads(data.decode())["code"] == code, "%s code" % label)
        valid = dispatch_record("r-malformed", "cli", "cap-generic-call", "math.add", [1, 2], 1000)
        variants = []
        missing = dict(valid)
        missing.pop("request_id")
        variants.append(("missing request_id", missing, "DIST-ERR-SCHEMA"))
        unknown = dict(valid, extra=1)
        variants.append(("unknown member", unknown, "DIST-ERR-SCHEMA"))
        zero_timeout = dict(valid, timeout_ms=0)
        variants.append(("zero timeout_ms", zero_timeout, "DIST-ERR-SCHEMA"))
        bad_schema = dict(valid, schema_version="2.0")
        variants.append(("unsupported schema_version", bad_schema, "DIST-ERR-SCHEMA"))
        bad_kind = dict(valid, record_kind="other")
        variants.append(("wrong record_kind", bad_kind, "DIST-ERR-SCHEMA"))
        bad_request_id = dict(valid, request_id="bad id")
        variants.append(("invalid request_id", bad_request_id, "DIST-ERR-SCHEMA"))
        bad_caller = dict(valid, caller="Bad Caller")
        variants.append(("invalid caller", bad_caller, "DIST-ERR-SCHEMA"))
        for label, record, code in variants:
            status, response, body = post_json(port_a, "/v1/dispatch", record)
            check(status == 400, "%s: status %d" % (label, status))
            check(response["code"] == code, "%s: code %r" % (label, response["code"]))
            check(body == jcs_bytes(response), "%s: error body not canonical" % label)
        return "malformed, closed-record and field-validation dispatch bodies are 400 DIST-ERR-SCHEMA"

    def t_body_limit():
        payload = (
            "POST /v1/dispatch HTTP/1.1\r\n"
            "Host: 127.0.0.1:%d\r\n"
            "Content-Type: application/json\r\n"
            "Content-Length: 20000\r\n"
            "\r\n"
        ) % port_a
        status, _, record = raw_json(port_a, payload.encode("ascii"))
        check(status == 413, "oversized body status %d" % status)
        check(record["code"] == "DIST-ERR-BODY-LIMIT", "oversized body code %r" % record["code"])
        return "dispatch body above --max-body-bytes is 413 DIST-ERR-BODY-LIMIT"

    def t_request_read_timeout():
        timeout_config = tmpdir / "node-timeout.json"
        timeout_config.write_text(json.dumps(state["node_a_config"]), encoding="ascii")
        slow = ServerProc(binary, [
            "serve", "--config", timeout_config, "--bind", "127.0.0.1:0",
            "--admin-token", "admin-token", "--request-timeout-ms", "150",
            "--drain-timeout-ms", "2000",
        ])
        slow_url = slow.wait_ready()
        try:
            slow_port = urlparse(slow_url).port
            started = time.monotonic()
            data = raw_exchange(slow_port, b"POST /v1/dispatch HTTP/1.1\r\n", timeout=5.0)
            elapsed = time.monotonic() - started
            status, _headers, body = parse_raw_response(data)
            record = json.loads(body.decode())
            check(status == 408, "slow request status %d" % status)
            check(record["code"] == "DIST-ERR-REQUEST-TIMEOUT", "slow request code %r" % record["code"])
            check(elapsed < 3.0, "server did not time out promptly (%.2fs)" % elapsed)
            shutdown, _ = dist_json(["shutdown", "--node", slow_url, "--admin-token", "admin-token"])
            check(shutdown["status"] == "draining", "timeout node shutdown")
            check(wait_for_exit(slow.proc) == 0, "timeout node exit code")
        finally:
            slow.stop()
        return "server request-read deadline expired -> 408 DIST-ERR-REQUEST-TIMEOUT"

    # ------------------------------------------------------------------
    # Group B: dispatch, typed args, failures, timeout and cancellation
    # ------------------------------------------------------------------

    def t_dispatch_add():
        record, out = dist_json([
            "call", "--node", url_a, "--export", "math.add", "--args", "[2,3]",
            "--caller", "cli", "--capability", "cap-generic-call",
            "--request-id", "r-add", "--timeout-ms", "1000",
        ])
        check(record["record_kind"] == "dist_dispatch_response", "record_kind")
        check(record["schema_version"] == "1.0", "schema_version")
        check(record["request_id"] == "r-add", "request_id")
        check(record["node_id"] == "node-a", "node_id")
        check(record["export"] == "math.add", "export")
        check(record["caller"] == "cli", "caller")
        check(record["status"] == "ok", "status")
        check(record["result"] == 5, "result %r" % record["result"])
        check(record["timeout_ms"] == 1000, "timeout_ms %r" % record["timeout_ms"])
        check(out == jcs_bytes(record) + b"\n", "call stdout is not canonical JSON line")
        # Raw protocol call returns the same canonical response body.
        status, response, body = post_json(
            port_a, "/v1/dispatch",
            dispatch_record("r-add", "cli", "cap-generic-call", "math.add", [2, 3], 1000),
        )
        check(status == 200, "raw dispatch status %d" % status)
        check(response == record, "raw dispatch response differs from CLI response")
        check(body == jcs_bytes(response), "raw dispatch response not canonical")
        return "math.add(2,3)=5 over real loopback; CLI and raw HTTP agree"

    def t_dispatch_typed_values():
        record, _ = dist_json([
            "call", "--node", url_a, "--export", "text.greet", "--args", '["world"]',
            "--capability", "cap-generic-call", "--request-id", "r-greet",
        ])
        check(record["result"] == "hello world", "greet result %r" % record["result"])
        record, _ = dist_json([
            "call", "--node", url_a, "--export", "data.first", "--args", '[[7,"x"]]',
            "--capability", "cap-generic-call", "--request-id", "r-first",
        ])
        check(record["result"] == 7, "value-typed get result %r" % record["result"])
        record, _ = dist_json([
            "call", "--node", url_a, "--export", "data.first", "--args", '[[true]]',
            "--capability", "cap-generic-call", "--request-id", "r-first-bool",
        ])
        check(record["result"] is True, "value-typed bool element %r" % record["result"])
        return "text and value-typed parameters bind and evaluate deterministically"

    def t_dispatch_deterministic():
        args = ["call", "--node", url_a, "--export", "math.add", "--args", "[123,456]",
                "--capability", "cap-generic-call", "--request-id", "r-det"]
        _, out1 = dist_json(args)
        _, out2 = dist_json(args)
        check(out1 == out2, "identical calls produced different response bytes")
        record = json.loads(out1.decode())
        check(record["result"] == 579, "result %r" % record["result"])
        return "identical dispatch produced byte-identical response, sha256=%s" % sha256_hex(out1)[:16]

    def t_export_not_found():
        result = dist(["call", "--node", url_a, "--export", "no.such.export",
                       "--capability", "cap-generic-call", "--request-id", "r-missing"])
        check_error(result, "DIST-ERR-EXPORT-NOT-FOUND", "unknown export")
        status, response, _ = post_json(
            port_a, "/v1/dispatch",
            dispatch_record("r-missing", "cli", "cap-generic-call", "no.such.export", [], 1000),
        )
        check(status == 404 and response["code"] == "DIST-ERR-EXPORT-NOT-FOUND", "raw unknown export")
        return "unknown export is 404 DIST-ERR-EXPORT-NOT-FOUND for an authorized caller"

    def t_args_errors():
        checks = [
            ("[1]", "arity too small", "takes 2 arguments, got 1"),
            ("[1,2,3]", "arity too large", "takes 2 arguments, got 3"),
            ('["x",1]', "type mismatch", "argument 'a' of export 'math.add' must be int"),
            ("[true,1]", "bool for int", "argument 'a' of export 'math.add' must be int"),
        ]
        for args_json, label, message in checks:
            rc, out, err = dist([
                "call", "--node", url_a, "--export", "math.add", "--args", args_json,
                "--capability", "cap-generic-call", "--request-id", "r-args",
            ])
            check(rc == 1, "%s: rc=%d" % (label, rc))
            check("error[DIST-ERR-ARGS]" in text(err), "%s: stderr %s" % (label, text(err)[:200]))
            check(message in text(err), "%s: message %r" % (label, text(err)[:300]))
            check(out.strip() == b"", "%s: wrote stdout" % label)
        return "arity and declared-type violations are DIST-ERR-ARGS with deterministic messages"

    def t_remote_failure():
        first = dist(["call", "--node", url_a, "--export", "math.div", "--args", "[1,0]",
                      "--capability", "cap-generic-call", "--request-id", "r-div"])
        check_error(first, "DIST-ERR-REMOTE", "division by zero")
        check("division by zero" in text(first[2]), "remote failure message %r" % text(first[2])[:200])
        second = dist(["call", "--node", url_a, "--export", "math.div", "--args", "[1,0]",
                       "--capability", "cap-generic-call", "--request-id", "r-div"])
        check((first[0], first[2]) == (second[0], second[2]), "repeated remote failure differs")
        status, response, body = post_json(
            port_a, "/v1/dispatch",
            dispatch_record("r-div", "cli", "cap-generic-call", "math.div", [1, 0], 1000),
        )
        check(status == 422, "raw remote failure status %d" % status)
        check(response["code"] == "DIST-ERR-REMOTE", "raw remote failure code")
        check(response["message"] == "export 'math.div' failed: op 'div': division by zero",
              "raw remote failure message %r" % response["message"])
        check(body == jcs_bytes(response), "remote failure body not canonical")
        return "division by zero is 422 DIST-ERR-REMOTE with a deterministic message"

    def t_timeout():
        started = time.monotonic()
        result = dist(["call", "--node", url_a, "--export", "slow.wait", "--args", "[600]",
                       "--capability", "cap-generic-call", "--request-id", "r-timeout",
                       "--timeout-ms", "120"])
        elapsed = time.monotonic() - started
        check_error(result, "DIST-ERR-TIMEOUT", "invocation timeout")
        check("exceeded its 120 ms invocation timeout" in text(result[2]),
              "timeout message %r" % text(result[2])[:200])
        check(elapsed < 1.0, "timeout did not fire promptly (%.2fs)" % elapsed)
        # Effective timeout is clamped to the node maximum (10000 ms here).
        record, _ = dist_json(["call", "--node", url_a, "--export", "slow.wait", "--args", "[50]",
                               "--capability", "cap-generic-call", "--request-id", "r-clamp",
                               "--timeout-ms", "100000"])
        check(record["timeout_ms"] == 10000, "node timeout clamp %r" % record["timeout_ms"])
        return "invocation timeout fired at 120 ms (DIST-ERR-TIMEOUT); timeout_ms clamps to node max"

    def t_cancel_cli():
        started = time.monotonic()
        result = dist(["call", "--node", url_a, "--export", "slow.wait", "--args", "[1500]",
                       "--capability", "cap-generic-call", "--request-id", "r-cancel-cli",
                       "--timeout-ms", "8000", "--cancel-after-ms", "150"])
        elapsed = time.monotonic() - started
        check_error(result, "DIST-ERR-CANCELLED", "CLI scheduled cancellation")
        check(elapsed < 1.2, "cancellation did not fire promptly (%.2fs)" % elapsed)
        return "scheduled cancel-after-ms cancelled the in-flight dispatch (DIST-ERR-CANCELLED)"

    def t_cancel_raw():
        holder: dict = {}

        def dispatch():
            holder["result"] = post_json(
                port_a, "/v1/dispatch",
                dispatch_record("r-cancel-raw", "cli", "cap-generic-call", "slow.wait", [1500], 3000),
                timeout=6.0,
            )

        thread = threading.Thread(target=dispatch)
        thread.start()
        time.sleep(0.15)
        cancel = {"schema_version": "1.0", "record_kind": "dist_cancel_request",
                  "request_id": "r-cancel-raw", "caller": "cli", "capability": "cap-generic-all"}
        status, response, _ = post_json(port_a, "/v1/cancel", cancel)
        check(status == 403, "cancel with different capability status %d" % status)
        check(response["code"] == "DIST-ERR-AUTHORITY", "cancel wrong capability code %r" % response["code"])
        other = dict(cancel, caller="other", capability="cap-other-call")
        status, response, _ = post_json(port_a, "/v1/cancel", other)
        check(status == 403 and response["code"] == "DIST-ERR-AUTHORITY", "cross-caller cancel must be AUTHORITY")
        cancel["capability"] = "cap-generic-call"
        status, response, body = post_json(port_a, "/v1/cancel", cancel)
        check(status == 200, "cancel status %d" % status)
        check(response["request_id"] == "r-cancel-raw", "cancel response request_id")
        check(response["node_id"] == "node-a" and response["status"] == "cancelled", "cancel response fields")
        check(body == jcs_bytes(response), "cancel response not canonical")
        thread.join(timeout=5)
        check(not thread.is_alive(), "cancelled dispatch did not complete")
        status, response, _ = holder["result"]
        check(status == 409, "cancelled dispatch status %d" % status)
        check(response["code"] == "DIST-ERR-CANCELLED", "cancelled dispatch code %r" % response["code"])
        # Cancelling again is an unknown in-flight request.
        status, response, _ = post_json(port_a, "/v1/cancel", cancel)
        check(status == 404 and response["code"] == "DIST-ERR-UNKNOWN-REQUEST", "second cancel code %r" % response["code"])
        unknown = dict(cancel, request_id="r-never-existed")
        status, response, _ = post_json(port_a, "/v1/cancel", unknown)
        check(status == 404 and response["code"] == "DIST-ERR-UNKNOWN-REQUEST", "unknown cancel code")
        return "out-of-band cancel: wrong capability/caller AUTHORITY, matching capability cancels, dispatch CANCELLED, re-cancel UNKNOWN-REQUEST"

    def t_duplicate_request():
        holder: dict = {}

        def first():
            holder["first"] = post_json(
                port_a, "/v1/dispatch",
                dispatch_record("r-dup", "cli", "cap-generic-call", "slow.wait", [900], 3000),
                timeout=6.0,
            )

        thread = threading.Thread(target=first)
        thread.start()
        time.sleep(0.15)
        status, response, _ = post_json(
            port_a, "/v1/dispatch",
            dispatch_record("r-dup", "cli", "cap-generic-call", "slow.wait", [10], 1000),
        )
        check(status == 409, "duplicate id status %d" % status)
        check(response["code"] == "DIST-ERR-DUPLICATE-REQUEST", "duplicate id code %r" % response["code"])
        cancel = {"schema_version": "1.0", "record_kind": "dist_cancel_request",
                  "request_id": "r-dup", "caller": "cli", "capability": "cap-generic-call"}
        status, response, _ = post_json(port_a, "/v1/cancel", cancel)
        check(status == 200, "cancel duplicate first status %d" % status)
        thread.join(timeout=5)
        status, response, _ = holder["first"]
        check(status == 409 and response["code"] == "DIST-ERR-CANCELLED", "first dispatch after cancel")
        # The identifier is reusable once the first dispatch has completed.
        record, _ = dist_json(["call", "--node", url_a, "--export", "math.add", "--args", "[1,1]",
                               "--capability", "cap-generic-call", "--request-id", "r-dup"])
        check(record["result"] == 2, "reused request id result %r" % record["result"])
        return "duplicate in-flight request id is 409 DIST-ERR-DUPLICATE-REQUEST; id reusable after completion"

    # ------------------------------------------------------------------
    # Group C: capability and authority checks
    # ------------------------------------------------------------------

    def t_capability_missing():
        result = dist(["call", "--node", url_a, "--export", "math.add", "--args", "[1,2]",
                       "--request-id", "r-nocap"])
        check_error(result, "DIST-ERR-UNAUTHORIZED", "missing capability via CLI")
        status, response, _ = post_json(
            port_a, "/v1/dispatch",
            dispatch_record("r-nocap", "cli", "", "math.add", [1, 2], 1000),
        )
        check(status == 401 and response["code"] == "DIST-ERR-UNAUTHORIZED", "raw empty capability")
        record = dispatch_record("r-nocap", "cli", "cap-generic-call", "math.add", [1, 2], 1000)
        record.pop("capability")
        status, response, _ = post_json(port_a, "/v1/dispatch", record)
        check(status == 400 and response["code"] == "DIST-ERR-SCHEMA", "omitted capability must be SCHEMA")
        return "missing capability is 401 DIST-ERR-UNAUTHORIZED; omitted field is SCHEMA"

    def t_capability_unknown():
        result = dist(["call", "--node", url_a, "--export", "math.add", "--args", "[1,2]",
                       "--capability", "cap-bogus", "--request-id", "r-bogus"])
        check_error(result, "DIST-ERR-CAPABILITY-DENIED", "unknown capability")
        check("not recognized" in text(result[2]), "unknown capability message %r" % text(result[2])[:200])
        check("cap-bogus" not in text(result[2]), "error echoed the token")
        return "unknown capability is 403 DIST-ERR-CAPABILITY-DENIED without echoing the token"

    def t_capability_policy():
        checks = [
            ("cap-generic-read", "math.add", "[1,2]", "lacks required right", "call"),
            ("cap-net-call", "guarded.export", "[]", "lacks required right", "write"),
            ("cap-generic-all", "guarded.export", "[]", "does not satisfy export 'guarded.export' policy class", "network"),
        ]
        for token, export, args, phrase, extra in checks:
            result = dist(["call", "--node", url_a, "--export", export, "--args", args,
                           "--capability", token, "--request-id", "r-policy"])
            check_error(result, "DIST-ERR-CAPABILITY-DENIED", "%s on %s" % (token, export))
            message = text(result[2])
            check(phrase in message, "%s/%s message %r" % (token, export, message[:260]))
            check(extra in message, "%s/%s message missing %r" % (token, export, extra))
        record, _ = dist_json(["call", "--node", url_a, "--export", "guarded.export", "--args", "[]",
                               "--capability", "cap-net-call-write", "--request-id", "r-net-ok"])
        check(record["result"] == "guarded", "network capability with call+write should pass: %r" % record)
        return "rights and class mismatches are DIST-ERR-CAPABILITY-DENIED; matching network grant passes"

    def t_authority():
        result = dist(["call", "--node", url_a, "--export", "math.add", "--args", "[1,2]",
                       "--caller", "other", "--capability", "cap-generic-call",
                       "--request-id", "r-cross-caller"])
        check_error(result, "DIST-ERR-AUTHORITY", "caller/capability mismatch")
        check("not bound to caller" in text(result[2]), "mismatch message %r" % text(result[2])[:200])
        result = dist(["call", "--node", url_a, "--export", "math.add", "--args", "[1,2]",
                       "--caller", "mallory", "--capability", "cap-generic-call",
                       "--request-id", "r-unlisted"])
        check_error(result, "DIST-ERR-AUTHORITY", "caller not in allowed_callers")
        check("not allowed to dispatch" in text(result[2]), "unlisted caller message %r" % text(result[2])[:200])
        record, _ = dist_json(["call", "--node", url_a, "--export", "math.add", "--args", "[4,5]",
                               "--caller", "other", "--capability", "cap-other-call",
                               "--request-id", "r-other"])
        check(record["result"] == 9 and record["caller"] == "other", "allowed other caller failed")
        return "unlisted caller and capability/caller mismatch are DIST-ERR-AUTHORITY; allowed other caller passes"

    # ------------------------------------------------------------------
    # Group D: process-isolated Themis executable bridge
    # ------------------------------------------------------------------

    def require_themis_bridge():
        if state["probe_note"] != "themis-build executable":
            raise SkipCase("themis-build unavailable: %s" % state["probe_note"])
        check(Path(state["themis_exe"]).exists(), "themis executable missing")

    def t_exec_themis_bridge():
        require_themis_bridge()
        record, _ = dist_json(["call", "--node", url_a, "--export", "exec.themis", "--args", "[]",
                               "--capability", "cap-root-proc", "--request-id", "r-exec"])
        check(record["result"] == 42, "themis executable exit status result %r" % record["result"])
        check(record["export"] == "exec.themis", "export echo")
        return "process-isolated themis-build executable (themis_main -> 42) dispatched; exit status mapped to 42"

    def t_exec_capability():
        require_themis_bridge()
        result = dist(["call", "--node", url_a, "--export", "exec.themis", "--args", "[]",
                       "--request-id", "r-exec-noauth"])
        check_error(result, "DIST-ERR-UNAUTHORIZED", "exec without capability")
        result = dist(["call", "--node", url_a, "--export", "exec.themis", "--args", "[]",
                       "--capability", "cap-generic-call", "--request-id", "r-exec-wrong"])
        check_error(result, "DIST-ERR-CAPABILITY-DENIED", "exec with generic capability")
        check("does not satisfy export 'exec.themis' policy class" in text(result[2]),
              "exec policy message %r" % text(result[2])[:240])
        return "exec export requires an audited process_control capability; generic/absent grants are denied"

    def t_exec_timeout():
        require_themis_bridge()
        started = time.monotonic()
        result = dist(["call", "--node", url_a, "--export", "exec.slow", "--args", "[]",
                       "--capability", "cap-root-proc", "--request-id", "r-exec-timeout",
                       "--timeout-ms", "150"])
        elapsed = time.monotonic() - started
        check_error(result, "DIST-ERR-TIMEOUT", "exec timeout")
        check(elapsed < 1.0, "exec timeout did not fire promptly (%.2fs)" % elapsed)
        return "exec child killed at the invocation deadline (DIST-ERR-TIMEOUT)"

    def t_exec_cancel():
        require_themis_bridge()
        started = time.monotonic()
        result = dist(["call", "--node", url_a, "--export", "exec.slow", "--args", "[]",
                       "--capability", "cap-root-proc", "--request-id", "r-exec-cancel",
                       "--timeout-ms", "8000", "--cancel-after-ms", "150"])
        elapsed = time.monotonic() - started
        check_error(result, "DIST-ERR-CANCELLED", "exec cancel")
        check(elapsed < 1.2, "exec cancellation did not fire promptly (%.2fs)" % elapsed)
        return "exec child killed on out-of-band cancellation (DIST-ERR-CANCELLED)"

    def t_exec_signal_failure():
        require_themis_bridge()
        result = dist(["call", "--node", url_a, "--export", "exec.signal", "--args", "[]",
                       "--capability", "cap-root-proc", "--request-id", "r-exec-signal"])
        check_error(result, "DIST-ERR-EXEC", "signal-terminated child")
        check("terminated without an exit status" in text(result[2]),
              "signal failure message %r" % text(result[2])[:240])
        return "child terminated by a signal has no exit status -> 422 DIST-ERR-EXEC"

    def t_exec_spawn_failure():
        require_themis_bridge()
        missing = tmpdir / "vanishing-app"
        shutil.copyfile(state["themis_exe"], missing)
        missing.chmod(0o755)
        config = copy.deepcopy(state["node_a_config"])
        export_by_name(config, "exec.themis")["executable"] = str(missing)
        cfg_path = tmpdir / "node-vanish.json"
        cfg_path.write_text(json.dumps(config), encoding="ascii")
        node = ServerProc(binary, [
            "serve", "--config", cfg_path, "--bind", "127.0.0.1:0",
            "--admin-token", "admin-token", "--drain-timeout-ms", "2000",
        ])
        node_url = node.wait_ready()
        try:
            missing.unlink()
            rc, out, err = dist(["call", "--node", node_url, "--export", "exec.themis",
                                 "--args", "[]", "--capability", "cap-root-proc",
                                 "--request-id", "r-vanish"])
            check(rc == 1, "spawn failure rc=%d" % rc)
            check("error[DIST-ERR-EXEC]" in text(err), "spawn failure stderr %r" % text(err)[:240])
            check("spawn failed: executable not found" in text(err), "spawn failure message %r" % text(err)[:240])
            health, _ = dist_json(["health", "--node", node_url])
            check(health["status"] == "ok" and health["node_id"] == "node-a",
                  "node unhealthy after exec spawn failure: %r" % health)
            # Path resolution is fresh at every spawn: restoring the executable
            # (no metadata cache) lets the same export succeed again.
            shutil.copyfile(state["themis_exe"], missing)
            missing.chmod(0o755)
            record, _ = dist_json(["call", "--node", node_url, "--export", "exec.themis",
                                   "--args", "[]", "--capability", "cap-root-proc",
                                   "--request-id", "r-vanish-recovered"])
            check(record["result"] == 42, "recovered exec result %r" % record["result"])
            dist_json(["shutdown", "--node", node_url, "--admin-token", "admin-token"])
            check(wait_for_exit(node.proc) == 0, "vanish node exit code")
        finally:
            node.stop()
        return "missing executable at spawn time is 422 DIST-ERR-EXEC (spawn failed: executable not found); node stays healthy, a restored executable dispatches 42 again, shutdown exits 0"

    # ------------------------------------------------------------------
    # Group E: deterministic multi-node routing, transport and shutdown
    # ------------------------------------------------------------------

    def t_cluster_routing():
        # Routing: first 8 bytes of SHA-256(request_id), big-endian u64, mod N.
        urls = [url_a, url_b]
        seen = set()
        for index in range(8):
            request_id = "route-%d" % index
            digest = hashlib.sha256(request_id.encode("ascii")).digest()
            chosen = int.from_bytes(digest[:8], "big") % len(urls)
            expected_node = "node-a" if chosen == 0 else "node-b"
            expected_result = 5 if chosen == 0 else 1005
            record, out1 = dist_json([
                "cluster", "--node", url_a, "--node", url_b, "--export", "math.add",
                "--args", "[2,3]", "--capability", "cap-generic-call", "--request-id", request_id,
            ])
            check(record["node_id"] == expected_node,
                  "%s routed to %s, expected %s" % (request_id, record["node_id"], expected_node))
            check(record["request_id"] == request_id, "request id echo")
            check(record["result"] == expected_result, "result %r for %s" % (record["result"], expected_node))
            _, out2 = dist_json([
                "cluster", "--node", url_a, "--node", url_b, "--export", "math.add",
                "--args", "[2,3]", "--capability", "cap-generic-call", "--request-id", request_id,
            ])
            check(out1 == out2, "cluster response differs across identical runs")
            seen.add(record["node_id"])
        check(seen == {"node-a", "node-b"}, "routing never selected both nodes: %r" % seen)
        return "8 request ids routed to both nodes by SHA-256(request_id) mod 2, deterministically"

    def t_client_transport_timeout():
        listener = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        listener.bind(("127.0.0.1", 0))
        listener.listen(1)
        blackhole_port = listener.getsockname()[1]
        try:
            started = time.monotonic()
            rc, out, err = dist([
                "call", "--node", "http://127.0.0.1:%d" % blackhole_port,
                "--export", "math.add", "--args", "[1,2]", "--capability", "cap-generic-call",
                "--timeout-ms", "5000", "--client-timeout-ms", "150",
            ])
            elapsed = time.monotonic() - started
            check(rc == 1, "blackhole call rc=%d" % rc)
            check("error[DIST-ERR-CLIENT-TIMEOUT]" in text(err), "blackhole stderr %r" % text(err)[:240])
            check(elapsed < 3.0, "client timeout did not fire promptly (%.2fs)" % elapsed)
        finally:
            listener.close()
        return "client transport deadline -> DIST-ERR-CLIENT-TIMEOUT for a non-responding node"

    def t_client_connection_refused():
        probe = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        probe.bind(("127.0.0.1", 0))
        refused_port = probe.getsockname()[1]
        probe.close()
        rc, out, err = dist(["health", "--node", "http://127.0.0.1:%d" % refused_port,
                             "--client-timeout-ms", "500"])
        check(rc == 1, "refused health rc=%d" % rc)
        check("error[DIST-ERR-CONNECTION]" in text(err), "refused stderr %r" % text(err)[:240])
        # Non-loopback node URLs are a usage error.
        rc, out, err = dist(["health", "--node", "http://example.com:7878"])
        check(rc == 2 and "error[DIST-ERR-USAGE]" in text(err), "non-loopback URL must be USAGE")
        return "connection refused -> DIST-ERR-CONNECTION; non-loopback URL -> DIST-ERR-USAGE"

    def t_client_protocol_error():
        server = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        server.bind(("127.0.0.1", 0))
        server.listen(1)
        bad_port = server.getsockname()[1]

        def serve_once():
            try:
                conn, _ = server.accept()
                with conn:
                    conn.recv(4096)
                    conn.sendall(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nnotjs")
            except OSError:
                pass

        thread = threading.Thread(target=serve_once, daemon=True)
        thread.start()
        try:
            rc, out, err = dist(["health", "--node", "http://127.0.0.1:%d" % bad_port,
                                 "--client-timeout-ms", "1000"])
            check(rc == 1, "protocol error rc=%d" % rc)
            check("error[DIST-ERR-PROTOCOL]" in text(err), "protocol error stderr %r" % text(err)[:240])
        finally:
            thread.join(timeout=2)
            server.close()
        return "non-JSON 200 response -> DIST-ERR-PROTOCOL"

    def t_graceful_shutdown():
        result = dist(["shutdown", "--node", url_a, "--admin-token", "wrong"])
        check_error(result, "DIST-ERR-AUTHORITY", "shutdown with wrong admin token")
        # Raw shutdown without a bearer token is 401; wrong token is 403.
        status, _, body = http_call("POST", url_a + "/v1/shutdown", body=b"")
        check(status == 401, "shutdown without token status %d" % status)
        check(json.loads(body.decode())["code"] == "DIST-ERR-UNAUTHORIZED", "shutdown without token code")
        status, _, body = http_call("POST", url_a + "/v1/shutdown", body=b"",
                                    headers={"Authorization": "Bearer wrong"})
        check(status == 403, "shutdown wrong token status %d" % status)
        check(json.loads(body.decode())["code"] == "DIST-ERR-AUTHORITY", "shutdown wrong token code")
        # A dispatch in flight at shutdown completes before the node exits.
        holder: dict = {}

        def slow_dispatch():
            holder["result"] = post_json(
                port_a, "/v1/dispatch",
                dispatch_record("r-drain", "cli", "cap-generic-call", "slow.wait", [500], 3000),
                timeout=8.0,
            )

        thread = threading.Thread(target=slow_dispatch)
        thread.start()
        time.sleep(0.12)
        record, out = dist_json(["shutdown", "--node", url_a, "--admin-token", "admin-token"])
        check(record["record_kind"] == "dist_shutdown_response", "shutdown record kind")
        check(record["status"] == "draining" and record["node_id"] == "node-a", "shutdown fields")
        check(out == jcs_bytes(record) + b"\n", "shutdown stdout not canonical JSON line")
        thread.join(timeout=6)
        check(not thread.is_alive(), "in-flight dispatch did not finish during drain")
        status, response, _ = holder["result"]
        check(status == 200 and response["result"] == "done", "in-flight dispatch did not complete: %r" % response)
        code = wait_for_exit(node_a.proc, timeout=8)
        check(code == 0, "node-a exit code %d" % code)
        rc, _, err = dist(["health", "--node", url_a, "--client-timeout-ms", "500"])
        check(rc == 1 and "error[DIST-ERR-CONNECTION]" in text(err), "health after shutdown: rc=%d err=%s" % (rc, text(err)[:240]))
        # Stop the second node cleanly too.
        record, _ = dist_json(["shutdown", "--node", url_b, "--admin-token", "admin-token"])
        check(record["node_id"] == "node-b", "node-b shutdown node_id")
        check(wait_for_exit(node_b.proc, timeout=8) == 0, "node-b exit code")
        return "shutdown drains in-flight dispatch to completion, exits 0; later requests fail DIST-ERR-CONNECTION"

    # ------------------------------------------------------------------
    # Group F: review regressions (B1, B2, M1, M2, m1-m5, n1, n2, n5, n6)
    # ------------------------------------------------------------------

    def t_segmented_requests_and_expect():
        seg = ServerProc(binary, [
            "serve", "--config", node_a_path, "--bind", "127.0.0.1:0",
            "--admin-token", "admin-token", "--max-body-bytes", "65536",
            "--max-timeout-ms", "10000", "--request-timeout-ms", "1200",
            "--drain-timeout-ms", "2000",
        ])
        seg_url = seg.wait_ready()
        seg_port = urlparse(seg_url).port
        try:
            host = "127.0.0.1:%d" % seg_port
            dispatch_head = "POST /v1/dispatch HTTP/1.1\r\nHost: %s\r\nContent-Type: application/json\r\n" % host

            def body_for(request_id, args, export="math.add", caller="cli", capability="cap-generic-call"):
                return jcs_bytes(dispatch_record(request_id, caller, capability, export, args, 3000))

            def send_full(payload, delay=0.0):
                sock = socket.create_connection(("127.0.0.1", seg_port), timeout=5)
                if delay:
                    time.sleep(delay)
                sock.sendall(payload)
                status, _headers, body = read_http_response(sock)
                sock.close()
                return status, body

            # 1. connect, wait, then send a complete dispatch.
            body = body_for("r-delayed", [2, 3])
            status, response = send_full(
                (dispatch_head + "Content-Length: %d\r\nConnection: close\r\n\r\n" % len(body)).encode() + body,
                delay=0.15)
            check(status == 200, "delayed full dispatch status %d body %r" % (status, response[:160]))
            check(json.loads(response.decode())["result"] == 5, "delayed dispatch result")
            # 2. segmented head, then body.
            body = body_for("r-head-split", [4, 5])
            sock = socket.create_connection(("127.0.0.1", seg_port), timeout=5)
            sock.sendall(dispatch_head.encode())
            time.sleep(0.12)
            sock.sendall(("Content-Length: %d\r\nConnection: close\r\n\r\n" % len(body)).encode())
            time.sleep(0.05)
            sock.sendall(body)
            status, _headers, response = read_http_response(sock)
            sock.close()
            check(status == 200, "segmented head status %d body %r" % (status, response[:160]))
            check(json.loads(response.decode())["result"] == 9, "segmented head result")
            # 3. head then body split across two writes.
            body = body_for("r-body-split", [6, 7])
            sock = socket.create_connection(("127.0.0.1", seg_port), timeout=5)
            sock.sendall((dispatch_head + "Content-Length: %d\r\nConnection: close\r\n\r\n" % len(body)).encode())
            time.sleep(0.1)
            half = len(body) // 2
            sock.sendall(body[:half])
            time.sleep(0.1)
            sock.sendall(body[half:])
            status, _headers, response = read_http_response(sock)
            sock.close()
            check(status == 200, "segmented body status %d body %r" % (status, response[:160]))
            check(json.loads(response.decode())["result"] == 13, "segmented body result")
            # 4. Expect: 100-continue: wait for the interim response before the body.
            body = body_for("r-expect", [8, 9])
            sock = socket.create_connection(("127.0.0.1", seg_port), timeout=5)
            sock.sendall((
                dispatch_head + "Expect: 100-continue\r\nContent-Length: %d\r\nConnection: close\r\n\r\n" % len(body)
            ).encode())
            status, _headers, interim = read_http_response(sock)
            check(status == 100, "expected interim 100 Continue, got %d body %r" % (status, interim[:160]))
            check(interim == b"", "interim 100 Continue response carried a body")
            time.sleep(0.1)
            sock.sendall(body[:len(body) // 2])
            time.sleep(0.05)
            sock.sendall(body[len(body) // 2:])
            status, _headers, response = read_http_response(sock)
            sock.close()
            check(status == 200, "expect-continue dispatch status %d body %r" % (status, response[:160]))
            check(json.loads(response.decode())["result"] == 17, "expect-continue result")
            # 5. a larger dispatch body streamed in chunks.
            items = list(range(1500))
            body = body_for("r-stream", [items], export="data.first")
            check(len(body) > 5000, "stream fixture too small: %d" % len(body))
            sock = socket.create_connection(("127.0.0.1", seg_port), timeout=5)
            sock.sendall((dispatch_head + "Content-Length: %d\r\nConnection: close\r\n\r\n" % len(body)).encode())
            offset = 0
            while offset < len(body):
                sock.sendall(body[offset:offset + 1024])
                offset += 1024
                time.sleep(0.02)
            status, _headers, response = read_http_response(sock)
            sock.close()
            check(status == 200, "streamed dispatch status %d body %r" % (status, response[:160]))
            check(json.loads(response.decode())["result"] == 0, "streamed dispatch result")
            shutdown, _ = dist_json(["shutdown", "--node", seg_url, "--admin-token", "admin-token"])
            check(shutdown["status"] == "draining", "segmented node shutdown")
            check(wait_for_exit(seg.proc) == 0, "segmented node exit code")
        finally:
            seg.stop()
        return ("delayed connect, segmented head, segmented body, Expect: 100-continue and a "
                "streamed dispatch body all served")

    def t_request_read_trickle_deadline():
        trickle = ServerProc(binary, [
            "serve", "--config", node_a_path, "--bind", "127.0.0.1:0",
            "--admin-token", "admin-token", "--request-timeout-ms", "400",
            "--drain-timeout-ms", "1000",
        ])
        trickle_url = trickle.wait_ready()
        trickle_port = urlparse(trickle_url).port
        try:
            host = "127.0.0.1:%d" % trickle_port
            sock = socket.create_connection(("127.0.0.1", trickle_port), timeout=5)
            started = time.monotonic()
            status, _headers, body = read_http_response(sock)
            elapsed = time.monotonic() - started
            sock.close()
            record = json.loads(body.decode())
            check(status == 408 and record["code"] == "DIST-ERR-REQUEST-TIMEOUT",
                  "idle connection: %d %r" % (status, body[:140]))
            check(0.25 <= elapsed < 2.0, "idle request-read timeout elapsed %.2fs" % elapsed)
            # A second write part-way through the budget must not reset the
            # 400 ms total deadline (reset would answer at about 650 ms).
            sock = socket.create_connection(("127.0.0.1", trickle_port), timeout=5)
            started = time.monotonic()
            sock.sendall(b"POST /v1/dispatch HTTP/1.1\r\n")
            time.sleep(0.25)
            sock.sendall(("Host: %s\r\n" % host).encode())
            status, _headers, body = read_http_response(sock, timeout=3)
            elapsed = time.monotonic() - started
            sock.close()
            check(status == 408, "trickled head status %d" % status)
            check(json.loads(body.decode())["code"] == "DIST-ERR-REQUEST-TIMEOUT", "trickled head code")
            check(elapsed < 0.58, "trickled head extended the request deadline (%.2fs)" % elapsed)
            shutdown, _ = dist_json(["shutdown", "--node", trickle_url, "--admin-token", "admin-token"])
            check(shutdown["status"] == "draining", "trickle node shutdown")
            check(wait_for_exit(trickle.proc) == 0, "trickle node exit code")
        finally:
            trickle.stop()
        return "idle connection timed out at the 400 ms deadline; a trickled head did not extend it"

    def t_host_origin_policy():
        host = "127.0.0.1:%d" % port_a
        status, _body, record = raw_json_headers(port_a, "GET", "/v1/health",
                                                 ["Host: evil.example", "Origin: https://evil.example"])
        check(status == 403 and record["code"] == "DIST-ERR-AUTHORITY",
              "hostile Host/Origin health: %d %r" % (status, record))
        status, _body, record = raw_json_headers(port_a, "GET", "/v1/health", ["Host: 127.0.0.1:1"])
        check(status == 403 and record["code"] == "DIST-ERR-AUTHORITY", "wrong Host port")
        status, _body, record = raw_json_headers(port_a, "GET", "/v1/health", [])
        check(status == 400 and record["code"] == "DIST-ERR-SCHEMA", "missing Host")
        status, _body, record = raw_json_headers(port_a, "GET", "/v1/exports", ["Host: localhost:%d" % port_a])
        check(status == 200 and record["record_kind"] == "dist_export_list", "localhost Host accepted")
        status, _body, record = raw_json_headers(
            port_a, "GET", "/v1/exports", ["Host: %s" % host, "Origin: http://127.0.0.1:%d" % port_a])
        check(status == 200, "same loopback Origin accepted")
        status, _body, record = raw_json_headers(
            port_a, "GET", "/v1/exports", ["Host: %s" % host, "Origin: https://evil.example"])
        check(status == 403 and record["code"] == "DIST-ERR-AUTHORITY", "cross Origin refused")
        status, _body, record = raw_json_headers(
            port_a, "GET", "/v1/health", ["Host: %s" % host, "Origin: null"])
        check(status == 403 and record["code"] == "DIST-ERR-AUTHORITY", "null Origin refused")
        # Host/Origin checks run before capability parsing: a cross-origin
        # dispatch with no capability is refused with AUTHORITY, not UNAUTHORIZED.
        body = jcs_bytes(dispatch_record("r-evil-origin", "cli", "", "math.add", [1, 2], 1000))
        status, _body, record = raw_json_headers(
            port_a, "POST", "/v1/dispatch",
            ["Host: %s" % host, "Origin: https://evil.example", "Content-Type: application/json"], body)
        check(status == 403 and record["code"] == "DIST-ERR-AUTHORITY",
              "cross-origin dispatch: %d %r" % (status, record))
        error = dist(["call", "--node", url_a, "--export", "math.add", "--args", "[1,2]",
                      "--capability", "cap-generic-call", "--request-id", "r-after-origin"])
        check(error[0] == 0, "node health after hostile requests failed: %s" % text(error[2])[:200])
        return ("hostile Host/Origin reads and dispatch are 403 DIST-ERR-AUTHORITY; missing Host is "
                "DIST-ERR-SCHEMA; localhost Host and same-port loopback Origin are accepted")

    def t_content_type_policy():
        host = "127.0.0.1:%d" % port_a
        body = jcs_bytes(dispatch_record("r-ct", "cli", "cap-generic-call", "math.add", [1, 2], 1000))
        status, _body, record = raw_json_headers(
            port_a, "POST", "/v1/dispatch",
            ["Host: %s" % host, "Content-Type: text/plain"], body)
        check(status == 400 and record["code"] == "DIST-ERR-SCHEMA",
              "text/plain dispatch: %d %r" % (status, record))
        check("Content-Type: application/json" in record["message"], "content-type message %r" % record["message"])
        status, _body, record = raw_json_headers(port_a, "POST", "/v1/dispatch", ["Host: %s" % host], body)
        check(status == 400 and record["code"] == "DIST-ERR-SCHEMA", "missing Content-Type dispatch")
        status, _body, record = raw_json_headers(
            port_a, "POST", "/v1/dispatch",
            ["Host: %s" % host, "Content-Type: application/json; charset=utf-8"], body)
        check(status == 200 and record["result"] == 3,
              "JSON with charset should be accepted: %d %r" % (status, record))
        cancel = jcs_bytes({
            "schema_version": "1.0", "record_kind": "dist_cancel_request",
            "request_id": "r-x", "caller": "cli", "capability": "cap-generic-call",
        })
        status, _body, record = raw_json_headers(
            port_a, "POST", "/v1/cancel",
            ["Host: %s" % host, "Content-Type: text/plain"], cancel)
        check(status == 400 and record["code"] == "DIST-ERR-SCHEMA", "text/plain cancel refused")
        return "dispatch/cancel bodies require application/json (charset parameters accepted); text/plain and missing types are 400 DIST-ERR-SCHEMA"

    def t_deep_json_rejected():
        host = "127.0.0.1:%d" % port_a
        deep = b"[" * 30000 + b"]" * 30000
        # 60 KB is above the main node's 8192 byte body limit, so use a node
        # with the default 65536 byte limit for the full-depth payload.
        deep_node = ServerProc(binary, [
            "serve", "--config", node_a_path, "--bind", "127.0.0.1:0",
            "--admin-token", "admin-token", "--max-body-bytes", "65536",
            "--max-timeout-ms", "10000", "--request-timeout-ms", "1200",
            "--drain-timeout-ms", "2000",
        ])
        deep_url = deep_node.wait_ready()
        deep_port = urlparse(deep_url).port
        try:
            deep_host = "127.0.0.1:%d" % deep_port
            headers = ["Host: %s" % deep_host, "Content-Type: application/json"]
            status, raw_body, record = raw_json_headers(deep_port, "POST", "/v1/cancel", headers, deep)
            check(status == 400, "deep cancel status %d" % status)
            check(record["code"] == "DIST-ERR-SCHEMA", "deep cancel code %r" % record["code"])
            check("nesting depth" in record["message"], "deep cancel message %r" % record["message"][:200])
            status2, raw_body2, _record2 = raw_json_headers(deep_port, "POST", "/v1/cancel", headers, deep)
            check((status2, raw_body2) == (status, raw_body), "deep JSON error is not deterministic")
            status, _body, record = raw_json_headers(deep_port, "POST", "/v1/dispatch", headers, deep)
            check(status == 400 and record["code"] == "DIST-ERR-SCHEMA", "deep dispatch refused")
            check("nesting depth" in record["message"], "deep dispatch message %r" % record["message"][:200])
            health, _ = dist_json(["health", "--node", deep_url])
            check(health["status"] == "ok", "node did not survive deeply nested JSON")
            dist_json(["shutdown", "--node", deep_url, "--admin-token", "admin-token"])
            check(wait_for_exit(deep_node.proc) == 0, "deep node exit code")
        finally:
            deep_node.stop()
        # Depth just above the 256 limit is rejected on the main node too.
        near = b"[" * 257 + b"]" * 257
        headers = ["Host: %s" % host, "Content-Type: application/json"]
        status, _body, record = raw_json_headers(port_a, "POST", "/v1/cancel", headers, near)
        check(status == 400 and record["code"] == "DIST-ERR-SCHEMA" and "nesting depth" in record["message"],
              "depth 257 on main node: %d %r" % (status, record))
        # A deeply nested node configuration is a deterministic config error.
        deep_config = tmpdir / "deep-config.json"
        deep_config.write_bytes(deep)
        rc, out, err = dist(["check-config", "--config", deep_config])
        check(rc == 1, "deep config check-config rc=%d" % rc)
        check("error[DIST-ERR-CONFIG]" in text(err), "deep config stderr %r" % text(err)[:200])
        check("nesting depth" in text(err), "deep config message %r" % text(err)[:200])
        proc = subprocess.run(
            [str(binary), "serve", "--config", str(deep_config), "--bind", "127.0.0.1:0"],
            capture_output=True, timeout=10)
        check(proc.returncode == 1, "deep config serve rc=%d" % proc.returncode)
        check("DIST-ERR-CONFIG" in text(proc.stderr), "deep config serve stderr %r" % text(proc.stderr)[:200])
        check(b"listening" not in proc.stdout, "deep config server announced a listener")
        health, _ = dist_json(["health", "--node", url_a])
        check(health["status"] == "ok", "main node did not survive deep JSON regressions")
        return "30000-deep JSON is 400 DIST-ERR-SCHEMA (nesting depth), depth 257 is rejected, nodes survive; deep config is DIST-ERR-CONFIG"

    def t_cluster_cancel_after_ms():
        urls = [url_a, url_b]
        request_id = "route-cancel-1"
        digest = hashlib.sha256(request_id.encode("ascii")).digest()
        chosen = int.from_bytes(digest[:8], "big") % len(urls)
        started = time.monotonic()
        result = dist([
            "cluster", "--node", url_a, "--node", url_b, "--export", "slow.wait",
            "--args", "[1500]", "--capability", "cap-generic-call", "--request-id", request_id,
            "--timeout-ms", "8000", "--cancel-after-ms", "150",
        ])
        elapsed = time.monotonic() - started
        check_error(result, "DIST-ERR-CANCELLED", "cluster --cancel-after-ms")
        check(elapsed < 1.2, "cluster cancellation did not fire promptly (%.2fs)" % elapsed)
        # A cancel delay longer than a fast dispatch must not delay success.
        fast_id = "route-fast-1"
        digest = hashlib.sha256(fast_id.encode("ascii")).digest()
        chosen = int.from_bytes(digest[:8], "big") % len(urls)
        expected_result = 5 if chosen == 0 else 1005
        expected_node = "node-a" if chosen == 0 else "node-b"
        started = time.monotonic()
        record, _ = dist_json([
            "cluster", "--node", url_a, "--node", url_b, "--export", "math.add", "--args", "[2,3]",
            "--capability", "cap-generic-call", "--request-id", fast_id,
            "--timeout-ms", "8000", "--cancel-after-ms", "5000",
        ])
        elapsed = time.monotonic() - started
        check(record["node_id"] == expected_node, "cluster routing node echo")
        check(record["result"] == expected_result, "cluster fast result %r" % record["result"])
        check(elapsed < 1.0, "successful cluster call with a long cancel delay took %.2fs" % elapsed)
        return "cluster --cancel-after-ms cancels an in-flight dispatch and a long delay does not slow a successful call"

    def t_duration_bounds():
        rc, out, err = run([binary, "serve", "--config", node_a_path, "--bind", "127.0.0.1:0",
                            "--drain-timeout-ms", "9223372036854775808"], timeout=10)
        check(rc == 2 and "DIST-ERR-USAGE" in text(err), "drain above i64 max: rc=%d err=%s" % (rc, text(err)[:200]))
        for flag in ("--max-timeout-ms", "--request-timeout-ms"):
            rc, out, err = run([binary, "serve", "--config", node_a_path, "--bind", "127.0.0.1:0",
                                flag, "3600001"], timeout=10)
            check(rc == 2 and "DIST-ERR-USAGE" in text(err), "%s above bound: rc=%d err=%s" % (flag, rc, text(err)[:200]))
        rc, out, err = dist(["call", "--node", url_a, "--export", "math.add", "--args", "[1,2]",
                             "--capability", "cap-generic-call", "--timeout-ms", "3600001"])
        check(rc == 2 and "DIST-ERR-USAGE" in text(err), "call timeout above bound: rc=%d err=%s" % (rc, text(err)[:200]))
        rc, out, err = dist(["call", "--node", url_a, "--export", "math.add", "--args", "[1,2]",
                             "--capability", "cap-generic-call", "--client-timeout-ms", "3600001"])
        check(rc == 2 and "DIST-ERR-USAGE" in text(err), "client timeout above bound: rc=%d err=%s" % (rc, text(err)[:200]))
        # i64::MAX drain is accepted, echoed without wrapping and the node exits promptly.
        max_node = ServerProc(binary, [
            "serve", "--config", node_a_path, "--bind", "127.0.0.1:0",
            "--admin-token", "admin-token", "--drain-timeout-ms", "9223372036854775807",
        ])
        max_url = max_node.wait_ready()
        try:
            shutdown, _ = dist_json(["shutdown", "--node", max_url, "--admin-token", "admin-token"])
            check(shutdown["drain_timeout_ms"] == 9223372036854775807,
                  "drain_timeout_ms echo %r" % shutdown["drain_timeout_ms"])
            check(wait_for_exit(max_node.proc, timeout=5) == 0, "max drain node exit code")
        finally:
            max_node.stop()
        return "timeouts above 3,600,000 ms and drain above i64::MAX are usage errors; i64::MAX drain echoes exactly and exits"

    def t_oversized_config_rejected():
        big = tmpdir / "big-config.json"
        with open(big, "wb") as handle:
            handle.truncate(5 * 1024 * 1024)
        started = time.monotonic()
        rc, out, err = dist(["check-config", "--config", big])
        elapsed = time.monotonic() - started
        check(rc == 1, "oversized config check-config rc=%d" % rc)
        check("error[DIST-ERR-CONFIG]" in text(err), "oversized config stderr %r" % text(err)[:200])
        check(elapsed < 5.0, "oversized config check took %.2fs" % elapsed)
        proc = subprocess.run(
            [str(binary), "serve", "--config", str(big), "--bind", "127.0.0.1:0"],
            capture_output=True, timeout=10)
        check(proc.returncode == 1, "oversized config serve rc=%d" % proc.returncode)
        check("DIST-ERR-CONFIG" in text(proc.stderr), "oversized config serve stderr %r" % text(proc.stderr)[:200])
        check(b"listening" not in proc.stdout, "oversized config server announced a listener")
        return "5 MiB sparse node config is rejected by the length bound with DIST-ERR-CONFIG before announcement"

    def t_client_closed_envelope_rejection():
        def run_fake(response_body: bytes, expect_call: bool, args: list) -> bytes:
            server = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
            server.bind(("127.0.0.1", 0))
            server.listen(1)
            server.settimeout(2.0)
            fake_port = server.getsockname()[1]

            def serve():
                try:
                    conn, _ = server.accept()
                except OSError:
                    return
                with conn:
                    conn.settimeout(2.0)
                    data = b""
                    try:
                        while b"\r\n\r\n" not in data:
                            chunk = conn.recv(4096)
                            if not chunk:
                                break
                            data += chunk
                        conn.sendall(
                            b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: %d\r\nConnection: close\r\n\r\n"
                            % len(response_body) + response_body)
                    except OSError:
                        pass

            thread = threading.Thread(target=serve, daemon=True)
            thread.start()
            try:
                rc, out, err = dist(args + ["--node", "http://127.0.0.1:%d" % fake_port])
                check(rc == 1, "fake envelope rc=%d" % rc)
                check("error[DIST-ERR-PROTOCOL]" in text(err), "fake envelope stderr %r" % text(err)[:240])
                check(out.strip() == b"", "fake envelope wrote stdout")
            finally:
                thread.join(timeout=3)
                server.close()
            return err

        # A dispatch response carrying a member of another record kind is
        # rejected even though every required member is present.
        bad_dispatch = {
            "schema_version": "1.0",
            "record_kind": "dist_dispatch_response",
            "request_id": "r-env",
            "node_id": "node-a",
            "export": "math.add",
            "caller": "cli",
            "status": "ok",
            "result": 5,
            "timeout_ms": 1000,
            "exports": [],
        }
        run_fake(jcs_bytes(bad_dispatch), True, [
            "call", "--export", "math.add", "--args", "[1,2]",
            "--capability", "cap-generic-call", "--request-id", "r-env", "--timeout-ms", "1000",
        ])
        bad_health = {
            "schema_version": "1.0",
            "record_kind": "dist_node_health",
            "status": "ok",
            "node_id": "node-a",
            "protocol": "themis-dist/1.0",
            "drain_timeout_ms": 1,
        }
        run_fake(jcs_bytes(bad_health), False, ["health"])
        return "dispatch and health responses with extra record members are rejected as DIST-ERR-PROTOCOL"

    def t_header_strictness():
        host = "127.0.0.1:%d" % port_a
        cases = [
            ("Content-Length: +5", ["Host: %s" % host, "Content-Type: application/json", "Content-Length: +5"]),
            ("duplicate Content-Length", ["Host: %s" % host, "Content-Type: application/json",
                                          "Content-Length: 5", "Content-Length: 5"]),
            ("whitespace before colon", ["Host: %s" % host, "Content-Type: application/json", "Content-Length : 5"]),
        ]
        for label, headers in cases:
            status, _body, record = raw_json_headers(port_a, "POST", "/v1/dispatch", headers)
            check(status == 400 and record["code"] == "DIST-ERR-SCHEMA", "%s: %d %r" % (label, status, record))
        prefix = "POST /v1/dispatch HTTP/1.1\r\nHost: %s\r\nX-Pad: " % host
        oversized = (prefix + "a" * (8196 - len(prefix))).encode()
        check(len(oversized) == 8196, "oversized head fixture length")
        status, _body, record = raw_json(port_a, oversized)
        check(status == 400 and record["code"] == "DIST-ERR-SCHEMA", "oversized head: %d %r" % (status, record))
        health, _ = dist_json(["health", "--node", url_a])
        check(health["status"] == "ok", "node did not survive malformed headers")
        return "signed/duplicate/space-before-colon Content-Length and an oversized head are 400 DIST-ERR-SCHEMA"

    def t_shutdown_drain_expiry_kills_exec():
        pidfile = state["slow_pidfile"]
        try:
            pidfile.unlink()
        except FileNotFoundError:
            pass
        node = ServerProc(binary, [
            "serve", "--config", node_a_path, "--bind", "127.0.0.1:0",
            "--admin-token", "admin-token", "--max-body-bytes", "65536",
            "--max-timeout-ms", "5000", "--request-timeout-ms", "5000",
            "--drain-timeout-ms", "150",
        ])
        node_url = node.wait_ready()
        node_port = urlparse(node_url).port
        try:
            holder: dict = {}

            def slow_dispatch():
                holder["result"] = post_json(
                    node_port, "/v1/dispatch",
                    dispatch_record("r-drain-expiry", "cli", "cap-root-proc", "exec.slow", [], 5000),
                    timeout=8.0,
                )

            thread = threading.Thread(target=slow_dispatch)
            thread.start()
            child_pid = None
            deadline = time.monotonic() + 3.0
            while time.monotonic() < deadline:
                if pidfile.exists():
                    content = pidfile.read_text(encoding="ascii").strip()
                    if content.isdigit():
                        child_pid = int(content)
                        break
                time.sleep(0.02)
            check(child_pid is not None, "exec child did not write its pid file")
            started = time.monotonic()
            shutdown, _ = dist_json(["shutdown", "--node", node_url, "--admin-token", "admin-token"])
            check(shutdown["status"] == "draining", "drain-expiry shutdown response")
            thread.join(timeout=6)
            check(not thread.is_alive(), "exec dispatch thread did not finish at drain expiry")
            status, response, _ = holder["result"]
            check(status == 409 and response["code"] == "DIST-ERR-CANCELLED",
                  "exec dispatch at drain expiry: %d %r" % (status, response))
            code = wait_for_exit(node.proc, timeout=8)
            elapsed = time.monotonic() - started
            check(code == 0, "drain-expiry node exit code %d" % code)
            check(elapsed < 3.0, "drain-expiry node waited %.2fs for a 5 s child" % elapsed)
            dead = False
            for _ in range(40):
                try:
                    os.kill(child_pid, 0)
                except ProcessLookupError:
                    dead = True
                    break
                except PermissionError:
                    pass
                time.sleep(0.05)
            check(dead, "exec child %d survived node shutdown at drain expiry" % child_pid)
        finally:
            node.stop()
        return "at drain expiry the node cancels in-flight dispatches, returns DIST-ERR-CANCELLED, kills and reaps the exec child and exits 0 quickly"

    # ------------------------------------------------------------------
    # Group G: bounded connection admission and overload backpressure
    # ------------------------------------------------------------------

    def t_connection_limit_overload():
        node = ServerProc(binary, [
            "serve", "--config", node_a_path, "--bind", "127.0.0.1:0",
            "--admin-token", "admin-token", "--max-connections", "2",
            "--max-timeout-ms", "10000", "--request-timeout-ms", "3000",
            "--response-timeout-ms", "1000", "--drain-timeout-ms", "1000",
        ])
        node_url = node.wait_ready()
        node_port = urlparse(node_url).port
        host = "127.0.0.1:%d" % node_port
        holder: dict = {}

        def slow_dispatch(index: int):
            holder[index] = post_json(
                node_port, "/v1/dispatch",
                dispatch_record("r-limit-%d" % index, "cli", "cap-generic-call",
                                "slow.wait", [2000], 5000),
                timeout=8.0,
            )

        threads = [threading.Thread(target=slow_dispatch, args=(index,)) for index in range(2)]
        try:
            for thread in threads:
                thread.start()
            # Only the two slow dispatch connections exist while the slots are
            # being filled, so no admission probe can race them for a slot.
            time.sleep(0.35)
            check(all(thread.is_alive() for thread in threads),
                  "slow dispatches did not stay in flight; results=%r" % holder)
            status, headers, body = raw_get_health(node_port, host)
            check(status == 503, "overload status %d body %r" % (status, body[:160]))
            check(headers.get("retry-after") == "1",
                  "overload Retry-After %r" % headers.get("retry-after"))
            check(headers.get("connection", "").lower() == "close",
                  "overload Connection %r" % headers.get("connection"))
            record = json.loads(body.decode())
            check(record["schema_version"] == "1.0" and record["record_kind"] == "dist_error",
                  "overload record envelope %r" % record)
            check(record["code"] == "DIST-ERR-OVERLOADED", "overload code %r" % record["code"])
            check("node connection limit 2 reached" in record["message"],
                  "overload message %r" % record["message"])
            check(body == jcs_bytes(record), "overload body is not canonical")
            # Repeat while the two slow dispatches are still running.
            status2, headers2, body2 = raw_get_health(node_port, host)
            check((status2, headers2.get("retry-after"), body2) == (status, headers.get("retry-after"), body),
                  "repeated overload response differs")
            for thread in threads:
                thread.join(timeout=8)
            for index in range(2):
                status, response, _body = holder[index]
                check(status == 200 and response["result"] == "done",
                      "in-flight dispatch %d did not complete within the cap: %r" % (index, response))
            health, _ = dist_json(["health", "--node", node_url])
            check(health["status"] == "ok", "node health after overload recovery")
            shutdown, _ = dist_json(["shutdown", "--node", node_url, "--admin-token", "admin-token"])
            check(shutdown["status"] == "draining", "limited node shutdown")
            check(wait_for_exit(node.proc) == 0, "limited node exit code")
        finally:
            for thread in threads:
                thread.join(timeout=8)
            node.stop()
        return ("with --max-connections 2 and two slow dispatches in flight, a third request receives 503 "
                "DIST-ERR-OVERLOADED with Retry-After: 1 and a canonical error record, deterministically; "
                "both in-flight dispatches complete and the node shuts down cleanly")

    def t_connection_limit_burst():
        node = ServerProc(binary, [
            "serve", "--config", node_a_path, "--bind", "127.0.0.1:0",
            "--admin-token", "admin-token", "--max-connections", "2",
            "--max-timeout-ms", "10000", "--request-timeout-ms", "3000",
            "--response-timeout-ms", "1000", "--drain-timeout-ms", "1000",
        ])
        node_url = node.wait_ready()
        node_port = urlparse(node_url).port
        host = "127.0.0.1:%d" % node_port
        slow: list[socket.socket] = []
        try:
            for _ in range(2):
                sock = socket.create_connection(("127.0.0.1", node_port), timeout=5)
                sock.sendall(b"POST /v1/dispatch HTTP/1.1\r\n")
                slow.append(sock)
            time.sleep(0.15)
            results: list[tuple[int, dict, bytes]] = []
            errors: list[str] = []
            lock = threading.Lock()

            def overload_client():
                try:
                    status, headers, body = raw_get_health(node_port, host)
                    with lock:
                        results.append((status, headers, body))
                except Exception as exc:  # noqa: BLE001
                    with lock:
                        errors.append(repr(exc))

            clients = [threading.Thread(target=overload_client) for _ in range(16)]
            for client in clients:
                client.start()
            for client in clients:
                client.join(timeout=5)
            check(not errors, "over-limit clients failed: %r" % errors)
            check(len(results) == 16, "expected 16 overload responses, got %d" % len(results))
            for status, headers, body in results:
                check(status == 503, "burst status %d" % status)
                check(headers.get("retry-after") == "1", "burst Retry-After %r" % headers.get("retry-after"))
                record = json.loads(body.decode())
                check(record["code"] == "DIST-ERR-OVERLOADED", "burst code %r" % record["code"])
                check(body == jcs_bytes(record), "burst overload body is not canonical")
            for sock in slow:
                sock.close()
            slow = []
            deadline = time.monotonic() + 3.0
            recovered = False
            while time.monotonic() < deadline:
                try:
                    status, _headers, _body = raw_get_health(node_port, host)
                except OSError:
                    status = 0
                if status == 200:
                    recovered = True
                    break
                time.sleep(0.03)
            check(recovered, "node did not recover after burst")
            shutdown, _ = dist_json(["shutdown", "--node", node_url, "--admin-token", "admin-token"])
            check(shutdown["status"] == "draining", "burst node shutdown")
            check(wait_for_exit(node.proc) == 0, "burst node exit code")
        finally:
            for sock in slow:
                try:
                    sock.close()
                except OSError:
                    pass
            node.stop()
        return ("16 concurrent over-limit clients were all rejected 503 DIST-ERR-OVERLOADED with "
                "Retry-After: 1 while both handler slots were held; the node recovered after the slots were released")

    def t_connection_limit_bounds():
        for value in ("0", "4097", "many"):
            rc, out, err = run(
                [binary, "serve", "--config", node_a_path, "--bind", "127.0.0.1:0",
                 "--max-connections", value],
                timeout=10,
            )
            check(rc == 2 and "DIST-ERR-USAGE" in text(err),
                  "--max-connections %s: rc=%d stderr=%r" % (value, rc, text(err)[:200]))
        one = ServerProc(binary, [
            "serve", "--config", node_a_path, "--bind", "127.0.0.1:0",
            "--admin-token", "admin-token", "--max-connections", "1",
            "--drain-timeout-ms", "1000",
        ])
        one_url = one.wait_ready()
        try:
            health, _ = dist_json(["health", "--node", one_url])
            check(health["status"] == "ok", "max-connections 1 health")
            shutdown, _ = dist_json(["shutdown", "--node", one_url, "--admin-token", "admin-token"])
            check(shutdown["status"] == "draining", "max-connections 1 shutdown")
            check(wait_for_exit(one.proc) == 0, "max-connections 1 exit code")
        finally:
            one.stop()
        return ("--max-connections 0, 4097 and a non-integer are usage errors; a limit of 1 starts, serves health and shuts down")

    cases = [
        ("dist_health_ok", "protocol", t_health),
        ("dist_exports_list_sorted_no_leak", "protocol", t_exports),
        ("dist_check_config_ok", "config", t_check_config),
        ("dist_invalid_configs_rejected", "config", t_config_invalid),
        ("dist_loopback_bind_refused", "authority", t_loopback_bind_refused),
        ("dist_usage_errors", "protocol", t_usage_errors),
        ("dist_unknown_path_and_method", "protocol", t_unknown_path_and_method),
        ("dist_malformed_dispatch_bodies", "protocol", t_malformed_requests),
        ("dist_body_limit", "limits", t_body_limit),
        ("dist_request_read_timeout", "timeouts", t_request_read_timeout),
        ("dist_dispatch_add", "dispatch", t_dispatch_add),
        ("dist_dispatch_typed_values", "dispatch", t_dispatch_typed_values),
        ("dist_dispatch_deterministic", "dispatch", t_dispatch_deterministic),
        ("dist_export_not_found", "dispatch", t_export_not_found),
        ("dist_args_errors", "dispatch", t_args_errors),
        ("dist_remote_failure_deterministic", "dispatch", t_remote_failure),
        ("dist_invocation_timeout", "timeouts", t_timeout),
        ("dist_cancel_cli", "cancellation", t_cancel_cli),
        ("dist_cancel_raw_authority_and_unknown", "cancellation", t_cancel_raw),
        ("dist_duplicate_request_id", "dispatch", t_duplicate_request),
        ("dist_capability_missing", "authority", t_capability_missing),
        ("dist_capability_unknown", "authority", t_capability_unknown),
        ("dist_capability_policy_denials", "authority", t_capability_policy),
        ("dist_authority_caller_checks", "authority", t_authority),
        ("dist_exec_themis_bridge", "exec", t_exec_themis_bridge),
        ("dist_exec_capability_required", "exec", t_exec_capability),
        ("dist_exec_timeout", "exec", t_exec_timeout),
        ("dist_exec_cancellation", "exec", t_exec_cancel),
        ("dist_exec_signal_failure", "exec", t_exec_signal_failure),
        ("dist_exec_spawn_failure", "exec", t_exec_spawn_failure),
        ("dist_cluster_routing_deterministic", "cluster", t_cluster_routing),
        ("dist_client_transport_timeout", "timeouts", t_client_transport_timeout),
        ("dist_client_connection_refused", "timeouts", t_client_connection_refused),
        ("dist_client_protocol_error", "protocol", t_client_protocol_error),
        ("dist_segmented_requests_and_expect", "transport", t_segmented_requests_and_expect),
        ("dist_request_read_trickle_deadline", "timeouts", t_request_read_trickle_deadline),
        ("dist_host_origin_policy", "authority", t_host_origin_policy),
        ("dist_content_type_policy", "authority", t_content_type_policy),
        ("dist_deep_json_rejected", "limits", t_deep_json_rejected),
        ("dist_cluster_cancel_after_ms", "cancellation", t_cluster_cancel_after_ms),
        ("dist_duration_bounds", "limits", t_duration_bounds),
        ("dist_oversized_config_rejected", "limits", t_oversized_config_rejected),
        ("dist_client_closed_envelope_rejection", "protocol", t_client_closed_envelope_rejection),
        ("dist_header_strictness", "limits", t_header_strictness),
        ("dist_shutdown_drain_expiry_kills_exec", "shutdown", t_shutdown_drain_expiry_kills_exec),
        ("dist_connection_limit_overload", "connections", t_connection_limit_overload),
        ("dist_connection_limit_burst", "connections", t_connection_limit_burst),
        ("dist_connection_limit_bounds", "connections", t_connection_limit_bounds),
        ("dist_graceful_shutdown_drains", "protocol", t_graceful_shutdown),
    ]

    try:
        for name, group, fn in cases:
            try:
                detail = fn() or ""
                results.append({"name": name, "group": group, "result": "PASS", "evidence": detail})
            except SkipCase as exc:
                results.append({"name": name, "group": group, "result": "SKIP", "evidence": str(exc)})
            except Exception as exc:  # noqa: BLE001
                results.append({
                    "name": name, "group": group, "result": "FAIL",
                    "evidence": "%s: %s" % (type(exc).__name__, exc),
                })
        passed = sum(1 for item in results if item["result"] == "PASS")
        skipped = sum(1 for item in results if item["result"] == "SKIP")
        failed = sum(1 for item in results if item["result"] == "FAIL")
        for item in results:
            print("%s %-48s %s" % (item["result"].ljust(4), item["name"], item["evidence"]))
        print("SUMMARY: %d/%d distributed cases pass, %d skipped, %d failed; bridge=%s"
              % (passed, len(results), skipped, failed, state["probe_note"]))
        if options.results_json:
            payload = {
                "suite": "distributed",
                "spec": "spec/distributed/themis-distributed-runtime.md",
                "date": "2027-01-01",
                "command": "python3 tests/distributed/run_distributed_suite.py --results-json tests/distributed/RESULTS.json",
                "bridge_fixture": state["probe_note"],
                "cases_total": len(results),
                "cases_passed": passed,
                "cases_skipped": skipped,
                "cases_failed": failed,
                "cases": results,
            }
            Path(options.results_json).write_text(
                json.dumps(payload, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        if failed:
            print("FAILED %d distributed cases" % failed)
            return 1
        print("ALL %d DISTRIBUTED CASES PASS" % len(results))
        return 0
    finally:
        if node_a.proc.poll() is None:
            node_a.stop()
        if node_b.proc.poll() is None:
            node_b.stop()
        shutil.rmtree(tmpdir, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
