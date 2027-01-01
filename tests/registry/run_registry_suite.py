#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""End-to-end conformance runner for tests/registry (THEMIS-REG-001).

Builds the released `themis-registry` binary and drives a real loopback
HTTP/1.1 server process over real sockets: publish, fetch, verify, yank, list,
info, health and shutdown, content-addressed blob integrity, SHA-256 and
content-hash tamper detection, authorization, read-only mode, body limits,
request-read timeouts, client transport timeouts and deterministic errors.

Runnable from any working directory with the Python 3 standard library only.
"""

from __future__ import annotations

import argparse
import hashlib
import http.client
import json
import os
import shutil
import socket
import struct
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path
from urllib.parse import urlparse

ROOT = Path(__file__).resolve().parent.parent.parent
HERE = Path(__file__).resolve().parent
EXAMPLE_PACKAGE = ROOT / "spec" / "packaging" / "example-package"

TOP_EXCLUDED = {
    "themis.manifest.json", "themis.lock.json", "themis.provenance.json",
    "reproducibility-report.json", "resolver-determinism-report.json",
}
TARGET = {
    "triple": "arm64-apple-macosx14.0.0",
    "abi_profile_version": "0.0.1",
    "cpu": "generic",
    "features": [],
}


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
    cmd = [
        find_cargo(), "build", "--release", "--manifest-path", str(manifest),
        "-p", package,
    ]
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


def digest_of_bytes(data: bytes) -> dict:
    return {
        "canonicalization_version": "jcs-rfc8785-1",
        "hash_algorithm": "sha-256",
        "digest": sha256_hex(data),
    }


def length_prefix(data) -> bytes:
    if isinstance(data, str):
        data = data.encode("ascii")
    return struct.pack(">I", len(data)) + data


def content_files(pkg_dir: Path) -> list[tuple[str, bytes]]:
    files = []
    for path in Path(pkg_dir).rglob("*"):
        if not path.is_file():
            continue
        rel = path.relative_to(pkg_dir).as_posix()
        if rel in TOP_EXCLUDED or rel.split("/")[0] == ".themis":
            continue
        if "/" not in rel and rel.startswith("."):
            continue
        files.append((rel, path.read_bytes()))
    files.sort(key=lambda item: item[0].encode("ascii"))
    return files


def content_hash_of_files(files: list[tuple[str, bytes]]) -> dict:
    h = hashlib.sha256()
    h.update(b"themis.package_content.v1")
    h.update(length_prefix("jcs-rfc8785-1"))
    h.update(length_prefix("sha-256"))
    h.update(struct.pack(">Q", len(files)))
    for rel, data in files:
        h.update(length_prefix(rel))
        h.update(struct.pack(">Q", len(data)))
        h.update(hashlib.sha256(data).digest())
    return {
        "canonicalization_version": "jcs-rfc8785-1",
        "hash_algorithm": "sha-256",
        "digest": h.hexdigest(),
    }


def content_hash(pkg_dir: Path) -> dict:
    return content_hash_of_files(content_files(pkg_dir))


def make_manifest(name: str, version: str, ch: dict, revision: str = "rev-test-1",
                  dependencies=None, capability_requirements=None, provenance=None) -> dict:
    return {
        "schema_version": "1.0",
        "record_kind": "package_manifest",
        "name": name,
        "version": version,
        "source_revision": revision,
        "content_hash": ch,
        "dependencies": sorted(dependencies or [], key=lambda dep: dep["name"].encode("ascii")),
        "targets": [TARGET],
        "capability_requirements": sorted(capability_requirements or []),
        "license": "Apache-2.0",
        "policy_metadata": None,
        "provenance": provenance,
    }


def write_package(root: Path, name: str, version: str, files: dict[str, bytes],
                  revision: str = "rev-test-1") -> tuple[Path, dict]:
    pkg_dir = root / "packages" / ("%s-%s" % (name, version))
    if pkg_dir.exists():
        shutil.rmtree(pkg_dir)
    for rel, data in files.items():
        target = pkg_dir / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    ch = content_hash(pkg_dir)
    manifest = make_manifest(name, version, ch, revision)
    # Authored manifests are pretty-printed: the registry must canonicalize.
    (pkg_dir / "themis.manifest.json").write_text(
        json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="ascii")
    return pkg_dir, manifest


def expected_blob(manifest: dict, pkg_dir: Path, provenance=None) -> tuple[dict, bytes, str]:
    files = content_files(pkg_dir)
    blob = {
        "schema_version": "1.0",
        "record_kind": "registry_package_blob",
        "name": manifest["name"],
        "version": manifest["version"],
        "content_hash": manifest["content_hash"],
        "manifest": manifest,
        "files": [{"path": rel, "content_hex": data.hex()} for rel, data in files],
        "provenance": provenance,
    }
    data = jcs_bytes(blob)
    return blob, data, sha256_hex(data)


def check(condition: bool, message: str) -> None:
    if not condition:
        raise AssertionError(message)


def check_error(result, code: str, label: str) -> None:
    rc, out, err = result
    check(rc == 1, "%s: expected exit 1, got %d (stderr %s)" % (label, rc, text(err)[:300]))
    check(("error[%s]" % code) in text(err), "%s: expected error[%s], got %s" % (label, code, text(err)[:300]))
    check(out.strip() == b"", "%s: expected empty stdout on error, got %r" % (label, out[:200]))


# ---------------------------------------------------------------------------
# Server process harness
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
                "server did not announce a listening URL; stdout=%r stderr=%r"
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
        raise AssertionError("server did not exit within %.1f seconds" % timeout)


# ---------------------------------------------------------------------------
# HTTP helpers
# ---------------------------------------------------------------------------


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


# ---------------------------------------------------------------------------
# Main suite
# ---------------------------------------------------------------------------


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--results-json", default=None)
    options = parser.parse_args()

    results: list[tuple[str, bool, str]] = []
    tmpdir = Path(tempfile.mkdtemp(prefix="themis-registry-suite-"))
    binary = build_binary(ROOT, "themis-registry", "themis-registry")
    state: dict = {}

    def reg(args: list, timeout: float = 30.0):
        return run([binary] + args, cwd=ROOT, timeout=timeout)

    def reg_json(args: list):
        rc, out, err = reg(args)
        check(rc == 0, "%s failed rc=%d stderr=%s" % (args[0], rc, text(err)[:300]))
        return json.loads(out.decode("utf-8")), out

    root = tmpdir / "registry"
    main_server = ServerProc(binary, [
        "serve", "--root", root, "--bind", "127.0.0.1:0",
        "--token", "secret-token", "--admin-token", "admin-token",
        "--max-body-bytes", "65536", "--request-timeout-ms", "5000",
        "--drain-timeout-ms", "3000",
    ])
    url = main_server.wait_ready()
    port = urlparse(url).port
    state["url"] = url
    state["port"] = port
    state["root"] = root

    # Shared fixtures.
    demo1_dir, demo1_manifest = write_package(tmpdir, "demo_lib", "1.0.0", {
        "src/lib.ans": b"export fn answer() -> Int do ret 42 end\n",
        "README.txt": b"demo_lib\n",
    })
    demo2_dir, demo2_manifest = write_package(tmpdir, "demo_lib", "1.2.0", {
        "src/lib.ans": b"export fn answer() -> Int do ret 43 end\n",
    })
    alpha_dir, alpha_manifest = write_package(tmpdir, "alpha", "0.1.0", {
        "src/main.ans": b"export fn main() -> Int do ret 0 end\n",
    }, revision="rev-alpha-1")
    state.update({
        "demo1_dir": demo1_dir, "demo1_manifest": demo1_manifest,
        "demo2_dir": demo2_dir, "demo2_manifest": demo2_manifest,
        "alpha_dir": alpha_dir, "alpha_manifest": alpha_manifest,
    })

    # ------------------------------------------------------------------
    # Group A: protocol, health, routing and deterministic errors
    # ------------------------------------------------------------------

    def t_health():
        record, out = reg_json(["health", "--registry", url])
        check(record["record_kind"] == "registry_health", "record_kind")
        check(record["schema_version"] == "1.0", "schema_version")
        check(record["status"] == "ok", "status")
        check(record["protocol"] == "themis-registry/1.0", "protocol")
        check(record["read_only"] is False, "read_only")
        status, _headers, body = http_call("GET", url + "/v1/health")
        check(status == 200, "health HTTP status %d" % status)
        check(body == jcs_bytes(record), "health body is not canonical JCS of the record")
        check(out == jcs_bytes(record) + b"\n", "CLI health stdout is not canonical JSON line")
        return "health 200 canonical, protocol themis-registry/1.0"

    def t_list_empty():
        record, _ = reg_json(["list", "--registry", url])
        check(record["record_kind"] == "registry_listing", "record_kind")
        check(record["packages"] == [], "fresh registry listing not empty: %r" % record["packages"])
        status, _, body = http_call("GET", url + "/v1/packages")
        check(status == 200 and body == jcs_bytes(record), "listing HTTP body mismatch")
        return "fresh registry lists no packages"

    def t_unknown_path():
        status, _, body = http_call("GET", url + "/v1/nope")
        check(status == 404, "unknown path status %d" % status)
        record = json.loads(body.decode())
        check(record["record_kind"] == "registry_error", "error record kind")
        check(record["code"] == "REG-ERR-NOT-FOUND", "code %r" % record["code"])
        check(body == jcs_bytes(record), "error body is not canonical")
        status2, _, body2 = http_call("GET", url + "/v1/nope")
        check((status2, body2) == (status, body), "repeated unknown path response differs")
        return "unknown path 404 REG-ERR-NOT-FOUND deterministic"

    def t_method_not_allowed():
        status, _, body = http_call("POST", url + "/v1/health", body=b"{}")
        check(status == 405, "POST health status %d" % status)
        record = json.loads(body.decode())
        check(record["code"] == "REG-ERR-METHOD", "code %r" % record["code"])
        status, _, body = http_call("DELETE", url + "/v1/packages")
        check(status == 405, "DELETE packages status %d" % status)
        check(json.loads(body.decode())["code"] == "REG-ERR-METHOD", "DELETE code")
        return "known paths with wrong methods return 405 REG-ERR-METHOD"

    def t_loopback_only_bind():
        rc, out, err = run([binary, "serve", "--root", tmpdir / "bad-bind",
                            "--bind", "0.0.0.0:0"], timeout=10)
        check(rc == 1, "non-loopback bind rc=%d" % rc)
        check("REG-ERR-BIND" in text(err), "non-loopback bind stderr %r" % text(err)[:200])
        check(b"listening" not in out, "non-loopback bind announced a listener")
        return "non-loopback bind refused with REG-ERR-BIND"

    def t_non_loopback_url():
        rc, out, err = reg(["health", "--registry", "http://example.com:7878", "--timeout-ms", "500"])
        check(rc == 2, "non-loopback URL rc=%d" % rc)
        check("REG-ERR-USAGE" in text(err), "non-loopback URL stderr %r" % text(err)[:200])
        rc, out, err = reg(["health", "--registry", "https://127.0.0.1:7878"])
        check(rc == 2 and "REG-ERR-USAGE" in text(err), "https URL must be a usage error")
        return "client refuses non-loopback and https registry URLs with REG-ERR-USAGE"

    def t_usage_errors():
        rc, out, err = reg(["bogus-command"])
        check(rc == 2 and "REG-ERR-USAGE" in text(err), "unknown command: rc=%d err=%s" % (rc, text(err)[:200]))
        rc, out, err = reg(["publish", "--registry", url])
        check(rc == 2 and "REG-ERR-USAGE" in text(err), "--package missing: rc=%d err=%s" % (rc, text(err)[:200]))
        rc, out, err = reg(["fetch", "--registry", url, "--name", "x", "--version", "1.0.0"])
        check(rc == 2 and "REG-ERR-USAGE" in text(err), "--out missing")
        rc, out, err = reg(["health", "--registry", url, "--bogus", "1"])
        check(rc == 2 and "REG-ERR-USAGE" in text(err), "unknown flag")
        return "usage errors exit 2 with REG-ERR-USAGE"

    # ------------------------------------------------------------------
    # Group B: publish, content-addressed blobs, fetch and integrity
    # ------------------------------------------------------------------

    def t_publish_creates_version():
        record, out = reg_json(["publish", "--registry", url, "--package", demo1_dir,
                                "--token", "secret-token"])
        check(record["record_kind"] == "registry_publish_result", "record_kind")
        check(record["created"] is True, "created must be true on first publish")
        package = record["package"]
        check(package["record_kind"] == "registry_package", "package record kind")
        check(package["name"] == "demo_lib" and package["version"] == "1.0.0", "package identity")
        check(package["content_hash"] == demo1_manifest["content_hash"], "content_hash echo")
        check(package["yanked"] is False and package["yank_reason"] is None, "yank fields")
        check(package["manifest"] == demo1_manifest, "manifest echo differs")
        check(out == jcs_bytes(record) + b"\n", "publish stdout is not canonical JSON line")
        # The server's stored blob is the independently reconstructed blob.
        blob, blob_bytes, blob_hash = expected_blob(demo1_manifest, demo1_dir)
        check(package["blob_hash"] == digest_of_bytes(blob_bytes), "blob_hash != sha256(canonical blob bytes)")
        state["demo1_blob"] = blob
        state["demo1_blob_bytes"] = blob_bytes
        state["demo1_blob_hash"] = blob_hash
        # GET package record and blob endpoint.
        status, _, body = http_call("GET", url + "/v1/packages/demo_lib/1.0.0")
        check(status == 200, "GET package status %d" % status)
        check(body == jcs_bytes(package), "GET package body is not canonical package record")
        status, _, body = http_call("GET", url + "/v1/blobs/sha-256/" + blob_hash)
        check(status == 200, "GET blob status %d" % status)
        check(body == blob_bytes, "GET blob bytes differ from independently built canonical blob")
        check(sha256_hex(body) == blob_hash, "blob bytes do not hash to blob_hash")
        # On-disk content address path and canonical index bytes.
        blob_path = root / "blobs" / "sha-256" / blob_hash[:2] / blob_hash
        check(blob_path.is_file(), "blob missing at content-addressed path %s" % blob_path)
        check(blob_path.read_bytes() == blob_bytes, "on-disk blob differs")
        index_bytes = (root / "index.json").read_bytes()
        index_record = json.loads(index_bytes.decode())
        check(index_bytes == jcs_bytes(index_record), "index.json is not canonical")
        check(index_record["record_kind"] == "registry_index", "index record kind")
        return "published demo_lib 1.0.0, blob content-addressed sha-256:%s" % blob_hash[:16]

    def t_publish_idempotent():
        rc, out, err = reg(["publish", "--registry", url, "--package", demo1_dir,
                            "--token", "secret-token"])
        check(rc == 0, "idempotent publish rc=%d stderr=%s" % (rc, text(err)[:200]))
        record = json.loads(out.decode())
        check(record["created"] is False, "second identical publish must report created false")
        check(record["package"]["blob_hash"] == digest_of_bytes(state["demo1_blob_bytes"]), "blob hash changed")
        listing, _ = reg_json(["info", "--registry", url, "--name", "demo_lib"])
        check([v["version"] for v in listing["versions"]] == ["1.0.0"], "idempotent publish duplicated a version")
        return "identical re-publish is an idempotent no-op (created false)"

    def t_fetch_roundtrip():
        out_dir = tmpdir / "fetched" / "demo_lib-1.0.0"
        record, out = reg_json(["fetch", "--registry", url, "--name", "demo_lib",
                                "--version", "1.0.0", "--out", out_dir])
        check(record["record_kind"] == "registry_package", "fetch stdout record kind")
        check(record["yanked"] is False, "fetched package marked yanked")
        manifest_bytes = (out_dir / "themis.manifest.json").read_bytes()
        check(manifest_bytes == jcs_bytes(demo1_manifest), "fetched manifest is not canonical JCS")
        check((out_dir / "src" / "lib.ans").read_bytes() == b"export fn answer() -> Int do ret 42 end\n", "file bytes differ")
        check((out_dir / "README.txt").read_bytes() == b"demo_lib\n", "second file bytes differ")
        recomputed = content_hash(out_dir)
        check(recomputed == demo1_manifest["content_hash"], "fetched content hash mismatch")
        check(not (out_dir / "themis.provenance.json").exists(), "provenance written for null provenance")
        return "fetch wrote manifest+content, recomputed content hash %s" % recomputed["digest"][:16]

    def t_fetch_nonempty_out_rejected():
        out_dir = tmpdir / "fetched" / "demo_lib-1.0.0"
        result = reg(["fetch", "--registry", url, "--name", "demo_lib",
                      "--version", "1.0.0", "--out", out_dir])
        check_error(result, "REG-ERR-IO", "fetch into non-empty directory")
        return "fetch into a non-empty directory fails REG-ERR-IO"

    def t_fetch_unknown_package():
        result = reg(["fetch", "--registry", url, "--name", "no_such_pkg",
                      "--version", "1.0.0", "--out", tmpdir / "fetched" / "missing"])
        check_error(result, "REG-ERR-NOT-FOUND", "fetch missing package")
        status, _, body = http_call("GET", url + "/v1/packages/no_such_pkg/1.0.0")
        check(status == 404, "missing package GET status %d" % status)
        check(json.loads(body.decode())["code"] == "REG-ERR-NOT-FOUND", "missing package code")
        # Deterministic error body across repeats.
        status2, _, body2 = http_call("GET", url + "/v1/packages/no_such_pkg/1.0.0")
        check((status2, body2) == (status, body), "repeated missing package error differs")
        return "missing package returns 404 REG-ERR-NOT-FOUND deterministically"

    def t_publish_version_immutable():
        dir2, _ = write_package(tmpdir, "demo_lib", "1.0.0", {
            "src/lib.ans": b"export fn answer() -> Int do ret 999 end\n",
        }, revision="rev-other")
        result = reg(["publish", "--registry", url, "--package", dir2, "--token", "secret-token"])
        check_error(result, "REG-ERR-VERSION-EXISTS", "conflicting re-publish")
        # The original version and blob are untouched.
        record, _ = reg_json(["info", "--registry", url, "--name", "demo_lib", "--version", "1.0.0"])
        check(record["content_hash"] == demo1_manifest["content_hash"], "original version changed")
        fetch_out = tmpdir / "fetched" / "still-original"
        reg_json(["fetch", "--registry", url, "--name", "demo_lib", "--version", "1.0.0",
                  "--out", fetch_out])
        check((fetch_out / "src" / "lib.ans").read_bytes().endswith(b"ret 42 end\n"), "original content was replaced")
        return "same name@version with different content is REG-ERR-VERSION-EXISTS"

    def t_publish_content_hash_mismatch():
        bad_dir, manifest = write_package(tmpdir, "bad_hash", "1.0.0", {"src/a.ans": b"a"})
        manifest["content_hash"]["digest"] = "0" * 64
        (bad_dir / "themis.manifest.json").write_text(
            json.dumps(manifest, indent=2, sort_keys=True), encoding="ascii")
        result = reg(["publish", "--registry", url, "--package", bad_dir, "--token", "secret-token"])
        check_error(result, "PKG-ERR-HASH-MISMATCH", "publish with wrong manifest content hash")
        status, _, _ = http_call("GET", url + "/v1/packages/bad_hash/1.0.0")
        check(status == 404, "mismatched package must not be published")
        return "local manifest content hash mismatch is PKG-ERR-HASH-MISMATCH and publishes nothing"

    def t_publish_schema_invalid():
        bad_dir = tmpdir / "packages" / "schema-bad"
        bad_dir.mkdir(parents=True, exist_ok=True)
        (bad_dir / "src").mkdir(exist_ok=True)
        (bad_dir / "src" / "a.ans").write_bytes(b"a")
        ch = content_hash(bad_dir)
        manifest = make_manifest("schema_bad", "1.0.0", ch)
        manifest["unexpected"] = True
        (bad_dir / "themis.manifest.json").write_text(json.dumps(manifest), encoding="ascii")
        result = reg(["publish", "--registry", url, "--package", bad_dir, "--token", "secret-token"])
        check_error(result, "PKG-ERR-SCHEMA", "publish manifest with unknown member")
        return "manifest with unknown member is PKG-ERR-SCHEMA"

    def t_publish_alg_rejected():
        bad_dir = tmpdir / "packages" / "blake3-bad"
        bad_dir.mkdir(parents=True, exist_ok=True)
        (bad_dir / "src").mkdir(exist_ok=True)
        (bad_dir / "src" / "a.ans").write_bytes(b"a")
        ch = content_hash(bad_dir)
        ch = dict(ch, hash_algorithm="blake3")
        manifest = make_manifest("blake3_bad", "1.0.0", ch)
        (bad_dir / "themis.manifest.json").write_text(json.dumps(manifest), encoding="ascii")
        result = reg(["publish", "--registry", url, "--package", bad_dir, "--token", "secret-token"])
        check_error(result, "REG-ERR-ALGORITHM", "publish blake3 content hash")
        return "blake3 content hash is refused with REG-ERR-ALGORITHM (sha-256 only)"

    def t_publish_requires_token():
        result = reg(["publish", "--registry", url, "--package", demo2_dir])
        check_error(result, "REG-ERR-UNAUTHORIZED", "publish without token")
        result = reg(["publish", "--registry", url, "--package", demo2_dir, "--token", "wrong-token"])
        check_error(result, "REG-ERR-UNAUTHORIZED", "publish with wrong token")
        status, _, _ = http_call("GET", url + "/v1/packages/demo_lib/1.2.0")
        check(status == 404, "unauthorized publish must not create a version")
        # Raw HTTP: missing Authorization header on PUT.
        blob, blob_bytes, _ = expected_blob(demo2_manifest, demo2_dir)
        status, _, body = http_call("PUT", url + "/v1/packages/demo_lib/1.2.0", body=blob_bytes)
        check(status == 401, "raw unauthorized PUT status %d" % status)
        check(json.loads(body.decode())["code"] == "REG-ERR-UNAUTHORIZED", "raw unauthorized code")
        return "publish without/with wrong bearer token is 401 REG-ERR-UNAUTHORIZED"

    def t_publish_path_mismatch():
        blob, blob_bytes, _ = expected_blob(demo2_manifest, demo2_dir)
        status, _, body = http_call("PUT", url + "/v1/packages/demo_lib/9.9.9", body=blob_bytes,
                                    headers={"Authorization": "Bearer secret-token"})
        check(status == 400, "path mismatch status %d" % status)
        record = json.loads(body.decode())
        check(record["code"] == "REG-ERR-PATH-MISMATCH", "path mismatch code %r" % record["code"])
        status, _, _ = http_call("GET", url + "/v1/packages/demo_lib/9.9.9")
        check(status == 404, "path mismatch must not publish")
        return "PUT path name@version disagreeing with blob is 400 REG-ERR-PATH-MISMATCH"

    def t_publish_noncanonical_rejected():
        blob, blob_bytes, _ = expected_blob(demo2_manifest, demo2_dir)
        pretty = json.dumps(blob, indent=2, sort_keys=True).encode("utf-8")
        status, _, body = http_call("PUT", url + "/v1/packages/demo_lib/1.2.0", body=pretty,
                                    headers={"Authorization": "Bearer secret-token"})
        check(status == 400, "non-canonical blob status %d" % status)
        check(json.loads(body.decode())["code"] == "REG-ERR-SCHEMA", "non-canonical blob code")
        return "non-canonical publish body is 400 REG-ERR-SCHEMA (blob bytes must be canonical JCS)"

    def t_publish_tampered_content_raw():
        blob, _, _ = expected_blob(demo2_manifest, demo2_dir)
        tampered = json.loads(json.dumps(blob))
        tampered["files"][0]["content_hex"] = b"tampered".hex()
        body = jcs_bytes(tampered)
        status, _, response = http_call("PUT", url + "/v1/packages/demo_lib/1.2.0", body=body,
                                        headers={"Authorization": "Bearer secret-token"})
        check(status == 422, "tampered content status %d" % status)
        record = json.loads(response.decode())
        check(record["code"] == "REG-ERR-HASH-MISMATCH", "tampered content code %r" % record["code"])
        check("recomputed content hash" in record["message"], "unexpected tamper message %r" % record["message"])
        return "server recomputes the content hash and refuses tampered files with REG-ERR-HASH-MISMATCH"

    def t_publish_second_version():
        record, _ = reg_json(["publish", "--registry", url, "--package", demo2_dir,
                              "--token", "secret-token"])
        check(record["created"] is True, "second version not created")
        check(record["package"]["version"] == "1.2.0", "second version mismatch")
        state["demo2_blob"] = expected_blob(demo2_manifest, demo2_dir)[0]
        state["demo2_blob_bytes"] = expected_blob(demo2_manifest, demo2_dir)[1]
        state["demo2_blob_hash"] = expected_blob(demo2_manifest, demo2_dir)[2]
        return "published demo_lib 1.2.0"

    def t_publish_provenance_roundtrip():
        source = tmpdir / "packages" / "demo_app-0.1.0"
        shutil.copytree(EXAMPLE_PACKAGE, source)
        manifest = json.loads((source / "themis.manifest.json").read_text(encoding="utf-8"))
        provenance = json.loads((source / "themis.provenance.json").read_text(encoding="utf-8"))
        provenance_bytes = jcs_bytes(provenance)
        check(manifest["provenance"] == digest_of_bytes(provenance_bytes),
              "seed manifest provenance hash does not match canonical provenance bytes")
        record, _ = reg_json(["publish", "--registry", url, "--package", source,
                              "--token", "secret-token"])
        package = record["package"]
        check(package["name"] == "demo_app" and package["version"] == "0.1.0", "provenance package identity")
        _, blob_bytes, blob_hash = expected_blob(manifest, source, provenance)
        check(package["blob_hash"] == digest_of_bytes(blob_bytes), "provenance blob hash mismatch")
        status, _, body = http_call("GET", url + "/v1/blobs/sha-256/" + blob_hash)
        check(status == 200 and body == blob_bytes, "provenance blob bytes differ")
        out_dir = tmpdir / "fetched" / "demo_app-0.1.0"
        fetched, _ = reg_json(["fetch", "--registry", url, "--name", "demo_app",
                               "--version", "0.1.0", "--out", out_dir])
        check((out_dir / "themis.provenance.json").read_bytes() == provenance_bytes,
              "fetched provenance is not canonical bytes")
        check((out_dir / "themis.manifest.json").read_bytes() == jcs_bytes(manifest),
              "fetched provenance manifest differs")
        check(content_hash(out_dir) == manifest["content_hash"], "fetched provenance package content hash mismatch")
        check(fetched["content_hash"] == manifest["content_hash"], "record content hash mismatch")
        return "published and fetched the seed package with bound provenance record"

    def t_provenance_tamper_rejected():
        source = tmpdir / "packages" / "demo_app-tampered"
        shutil.copytree(EXAMPLE_PACKAGE, source)
        provenance_path = source / "themis.provenance.json"
        provenance = json.loads(provenance_path.read_text(encoding="utf-8"))
        provenance["build_id"] = "PKG-BUILD-TAMPERED-0001"
        provenance_path.write_text(json.dumps(provenance), encoding="utf-8")
        result = reg(["publish", "--registry", url, "--package", source, "--token", "secret-token"])
        check_error(result, "PKG-ERR-HASH-MISMATCH", "publish tampered provenance")
        provenance_path.unlink()
        result = reg(["publish", "--registry", url, "--package", source, "--token", "secret-token"])
        check_error(result, "PKG-ERR-HASH-MISMATCH", "publish missing provenance file")
        status, _, _ = http_call("GET", url + "/v1/packages/demo_app/0.1.0")
        check(status == 404, "tampered provenance must not be published")
        return "provenance mismatch or missing file is PKG-ERR-HASH-MISMATCH and publishes nothing"

    def t_blob_tamper_detected():
        blob_hash = state["demo2_blob_hash"]
        blob_path = root / "blobs" / "sha-256" / blob_hash[:2] / blob_hash
        original = blob_path.read_bytes()
        check(original == state["demo2_blob_bytes"], "on-disk blob differs before tamper")
        blob_path.write_bytes(b"corrupted blob bytes")
        try:
            result = reg(["fetch", "--registry", url, "--name", "demo_lib",
                          "--version", "1.2.0", "--out", tmpdir / "fetched" / "tampered"])
            check_error(result, "REG-ERR-HASH-MISMATCH", "fetch tampered blob")
            status, _, body = http_call("GET", url + "/v1/blobs/sha-256/" + blob_hash)
            check(status == 422, "tampered blob GET status %d" % status)
            check(json.loads(body.decode())["code"] == "REG-ERR-HASH-MISMATCH", "tampered blob code")
            status, _, body = http_call("GET", url + "/v1/packages/demo_lib/1.2.0")
            check(status == 422, "tampered blob package GET status %d" % status)
            check(json.loads(body.decode())["code"] == "REG-ERR-HASH-MISMATCH", "tampered package code")
        finally:
            blob_path.write_bytes(original)
        # Restored blob verifies again.
        record, _ = reg_json(["verify", "--registry", url, "--name", "demo_lib", "--version", "1.2.0"])
        check(record["version"] == "1.2.0", "restored verify failed")
        return "tampered on-disk blob is REG-ERR-HASH-MISMATCH on fetch, blob and metadata routes; restore verifies"

    def t_verify():
        record, _ = reg_json(["verify", "--registry", url, "--name", "demo_lib", "--version", "1.0.0"])
        check(record["record_kind"] == "registry_package" and record["version"] == "1.0.0", "verify record")
        rc, out, err = reg(["verify", "--registry", url, "--name", "demo_lib"])
        check(rc == 0, "verify all versions rc=%d stderr=%s" % (rc, text(err)[:200]))
        lines = [json.loads(line) for line in out.decode().splitlines() if line.strip()]
        check([line["version"] for line in lines] == ["1.0.0", "1.2.0"], "verify-all output order %r" % [line["version"] for line in lines])
        return "verify checked one version and all versions in semver order"

    def t_publish_more_packages():
        record, _ = reg_json(["publish", "--registry", url, "--package", alpha_dir,
                              "--token", "secret-token"])
        check(record["created"] is True, "alpha not created")
        return "published alpha 0.1.0 for deterministic listing order"

    # ------------------------------------------------------------------
    # Group C: yank semantics and record conformance
    # ------------------------------------------------------------------

    def t_yank():
        record, out = reg_json(["yank", "--registry", url, "--name", "demo_lib",
                                "--version", "1.0.0", "--reason", "broken build",
                                "--source-revision", "rev-yank-1",
                                "--token", "secret-token"])
        check(record["record_kind"] == "registry_yank_result", "record_kind")
        check(record["already_yanked"] is False, "first yank should not be already_yanked")
        package = record["package"]
        check(package["yanked"] is True, "yanked flag")
        check(package["yank_reason"] == "broken build", "yank reason")
        check(out == jcs_bytes(record) + b"\n", "yank stdout is not canonical JSON line")
        return "yanked demo_lib 1.0.0 with reason and source revision"

    def t_yank_record_conformance():
        blob_hash = state["demo1_blob_hash"]
        blob_path = root / "blobs" / "sha-256" / blob_hash[:2] / blob_hash
        check(blob_path.is_file(), "yank deleted the blob")
        yanks_bytes = (root / "yanks.json").read_bytes()
        record = json.loads(yanks_bytes.decode())
        check(yanks_bytes == jcs_bytes(record), "yanks.json is not canonical")
        check(record == {
            "schema_version": "1.0",
            "record_kind": "package_yank_index",
            "entries": [{
                "schema_version": "1.0",
                "record_kind": "package_yank",
                "name": "demo_lib",
                "version": "1.0.0",
                "content_hash": demo1_manifest["content_hash"],
                "yanked": True,
                "reason": "broken build",
                "source_revision": "rev-yank-1",
            }],
        }, "yanks.json does not match themis.package_yank_index.v1: %r" % record)
        return "yanks.json is canonical and matches the THEMIS-PKG-001 yank index record"

    def t_yank_fetch_warns_and_succeeds():
        out_dir = tmpdir / "fetched" / "yanked"
        rc, out, err = reg(["fetch", "--registry", url, "--name", "demo_lib",
                            "--version", "1.0.0", "--out", out_dir])
        check(rc == 0, "fetch of yanked version rc=%d stderr=%s" % (rc, text(err)[:200]))
        check("warning[REG-WARN-YANKED]" in text(err), "missing yank warning: %r" % text(err))
        check("broken build" in text(err), "warning does not carry the reason")
        record = json.loads(out.decode())
        check(record["yanked"] is True and record["yank_reason"] == "broken build", "yanked record fields")
        check((out_dir / "src" / "lib.ans").read_bytes().endswith(b"ret 42 end\n"), "yanked content differs")
        return "fetch of a yanked version succeeds with REG-WARN-YANKED and does not delete the blob"

    def t_yank_listing():
        listing, _ = reg_json(["list", "--registry", url])
        packages = {item["name"]: item for item in listing["packages"]}
        check([item["name"] for item in listing["packages"]] == ["alpha", "demo_app", "demo_lib"],
              "listing package order %r" % [item["name"] for item in listing["packages"]])
        versions = packages["demo_lib"]["versions"]
        check([item["version"] for item in versions] == ["1.0.0", "1.2.0"], "version order")
        check(versions[0]["yanked"] is True and versions[0]["yank_reason"] == "broken build", "yanked listing entry")
        check(versions[1]["yanked"] is False and versions[1]["yank_reason"] is None, "current listing entry")
        package_list, _ = reg_json(["info", "--registry", url, "--name", "demo_lib"])
        check(package_list["record_kind"] == "registry_package_list", "package_list record kind")
        check(package_list["versions"] == versions, "package_list versions differ from listing")
        return "listing is sorted by package name and semver and reports yank state deterministically"

    def t_yank_idempotent_and_conflict():
        record, _ = reg_json(["yank", "--registry", url, "--name", "demo_lib",
                              "--version", "1.0.0", "--reason", "broken build",
                              "--source-revision", "rev-yank-1", "--token", "secret-token"])
        check(record["already_yanked"] is True, "repeated identical yank should be idempotent")
        result = reg(["yank", "--registry", url, "--name", "demo_lib", "--version", "1.0.0",
                      "--reason", "different reason", "--source-revision", "rev-yank-1",
                      "--token", "secret-token"])
        check_error(result, "REG-ERR-YANK-CONFLICT", "yank with different reason")
        result = reg(["yank", "--registry", url, "--name", "demo_lib", "--version", "1.0.0",
                      "--reason", "broken build", "--source-revision", "rev-yank-2",
                      "--token", "secret-token"])
        check_error(result, "REG-ERR-YANK-CONFLICT", "yank with different source revision")
        return "identical yank is idempotent; differing reason or source revision is REG-ERR-YANK-CONFLICT"

    def t_yank_errors():
        result = reg(["yank", "--registry", url, "--name", "demo_lib", "--version", "1.0.0",
                      "--reason", "x"])
        check_error(result, "REG-ERR-UNAUTHORIZED", "yank without token")
        result = reg(["yank", "--registry", url, "--name", "demo_lib",
                      "--version", "9.9.9", "--reason", "missing", "--token", "secret-token"])
        check_error(result, "REG-ERR-NOT-FOUND", "yank missing version")
        return "yank without token is 401; yank of a missing version is 404 REG-ERR-NOT-FOUND"

    def t_list_deterministic():
        rc1, out1, _ = reg(["list", "--registry", url])
        rc2, out2, _ = reg(["list", "--registry", url])
        check(rc1 == 0 and rc2 == 0, "list failed")
        check(out1 == out2, "list output differs across runs")
        record = json.loads(out1.decode())
        check(out1 == jcs_bytes(record) + b"\n", "list stdout is not canonical JSON line")
        return "list output byte-identical across runs, sha256=%s" % sha256_hex(out1)[:16]

    # ------------------------------------------------------------------
    # Group D: authorization, read-only, limits and transport timeouts
    # ------------------------------------------------------------------

    def t_read_only_server():
        ro = ServerProc(binary, [
            "serve", "--root", root, "--bind", "127.0.0.1:0",
            "--token", "secret-token", "--admin-token", "admin-token",
            "--read-only",
        ])
        ro_url = ro.wait_ready()
        try:
            record, _ = reg_json(["fetch", "--registry", ro_url, "--name", "demo_lib",
                                  "--version", "1.2.0", "--out", tmpdir / "fetched" / "read-only"])
            check(record["version"] == "1.2.0", "read-only fetch failed")
            health = json.loads(reg(["health", "--registry", ro_url])[1].decode())
            check(health["read_only"] is True, "read-only health flag")
            new_dir, _ = write_package(tmpdir, "readonly_pkg", "1.0.0", {"src/a.ans": b"a"})
            result = reg(["publish", "--registry", ro_url, "--package", new_dir,
                          "--token", "secret-token"])
            check_error(result, "REG-ERR-FORBIDDEN", "publish to read-only registry")
            result = reg(["yank", "--registry", ro_url, "--name", "demo_lib", "--version", "1.2.0",
                          "--reason", "nope", "--token", "secret-token"])
            check_error(result, "REG-ERR-FORBIDDEN", "yank on read-only registry")
            result = reg(["publish", "--registry", ro_url, "--package", new_dir])
            check_error(result, "REG-ERR-UNAUTHORIZED", "publish without token on read-only registry")
            # The main registry is unchanged.
            status, _, _ = http_call("GET", url + "/v1/packages/readonly_pkg/1.0.0")
            check(status == 404, "read-only server mutated shared store")
            shutdown, _ = reg_json(["shutdown", "--registry", ro_url, "--admin-token", "admin-token"])
            check(shutdown["status"] == "draining", "read-only shutdown")
            check(wait_for_exit(ro.proc) == 0, "read-only server exit code")
        finally:
            ro.stop()
        return "read-only server fetches but refuses publish/yank with 403 REG-ERR-FORBIDDEN"

    def t_body_limit():
        payload = (
            "PUT /v1/packages/demo_lib/2.0.0 HTTP/1.1\r\n"
            "Host: 127.0.0.1:%d\r\n"
            "Authorization: Bearer secret-token\r\n"
            "Content-Type: application/json\r\n"
            "Content-Length: 100000\r\n"
            "\r\n"
        ) % port
        status, body, record = raw_json(port, payload.encode("ascii"))
        check(status == 413, "oversized body status %d" % status)
        check(record["code"] == "REG-ERR-BODY-LIMIT", "oversized body code %r" % record["code"])
        check(record["record_kind"] == "registry_error", "error record kind")
        return "declared Content-Length above --max-body-bytes is 413 REG-ERR-BODY-LIMIT"

    def t_malformed_raw_request():
        payload = (
            "PUT /v1/packages/demo_lib/2.0.0 HTTP/1.1\r\n"
            "Host: 127.0.0.1:%d\r\n"
            "Authorization: Bearer secret-token\r\n"
            "Content-Type: application/json\r\n"
            "Content-Length: 5\r\n"
            "\r\n"
            "{bad!"
        ) % port
        status, body, record = raw_json(port, payload.encode("ascii"))
        check(status == 400, "malformed publish body status %d" % status)
        check(record["code"] == "REG-ERR-SCHEMA", "malformed body code %r" % record["code"])
        # Transfer-Encoding is explicitly unsupported.
        payload = (
            "POST /v1/packages/demo_lib/1.0.0/yank HTTP/1.1\r\n"
            "Host: 127.0.0.1:%d\r\n"
            "Transfer-Encoding: chunked\r\n"
            "\r\n"
            "0\r\n\r\n"
        ) % port
        status, body, record = raw_json(port, payload.encode("ascii"))
        check(status == 400 and record["code"] == "REG-ERR-SCHEMA", "chunked request: %d %r" % (status, record["code"]))
        return "malformed JSON and unsupported Transfer-Encoding are 400 REG-ERR-SCHEMA"

    def t_request_read_timeout():
        slow_root = tmpdir / "registry-timeout"
        slow = ServerProc(binary, [
            "serve", "--root", slow_root, "--bind", "127.0.0.1:0",
            "--admin-token", "admin-token", "--request-timeout-ms", "150",
            "--drain-timeout-ms", "2000",
        ])
        slow_url = slow.wait_ready()
        try:
            slow_port = urlparse(slow_url).port
            started = time.monotonic()
            data = raw_exchange(slow_port, b"GET /v1/health HTTP/1.1\r\n", timeout=5.0)
            elapsed = time.monotonic() - started
            status, _headers, body = parse_raw_response(data)
            record = json.loads(body.decode())
            check(status == 408, "slow request status %d" % status)
            check(record["code"] == "REG-ERR-TIMEOUT", "slow request code %r" % record["code"])
            check("request read timed out" in record["message"], "slow request message %r" % record["message"])
            check(elapsed < 3.0, "server did not time out promptly (%.2fs)" % elapsed)
            reg_json(["shutdown", "--registry", slow_url, "--admin-token", "admin-token"])
            check(wait_for_exit(slow.proc) == 0, "timeout server exit code")
        finally:
            slow.stop()
        return "server request-read deadline expired -> 408 REG-ERR-TIMEOUT"

    def t_client_transport_timeout():
        listener = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        listener.bind(("127.0.0.1", 0))
        listener.listen(1)
        blackhole_port = listener.getsockname()[1]
        try:
            started = time.monotonic()
            rc, out, err = reg(["health", "--registry", "http://127.0.0.1:%d" % blackhole_port,
                                "--timeout-ms", "150"])
            elapsed = time.monotonic() - started
            check(rc == 1, "blackhole health rc=%d" % rc)
            check("error[REG-ERR-TIMEOUT]" in text(err), "blackhole stderr %r" % text(err)[:200])
            check(elapsed < 3.0, "client timeout did not fire promptly (%.2fs)" % elapsed)
        finally:
            listener.close()
        return "client transport deadline -> REG-ERR-TIMEOUT for a non-responding listener"

    def t_client_connection_refused():
        probe = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        probe.bind(("127.0.0.1", 0))
        refused_port = probe.getsockname()[1]
        probe.close()
        rc, out, err = reg(["health", "--registry", "http://127.0.0.1:%d" % refused_port,
                            "--timeout-ms", "500"])
        check(rc == 1, "refused health rc=%d" % rc)
        check("error[REG-ERR-CONNECTION]" in text(err), "refused stderr %r" % text(err)[:200])
        return "connection refused -> REG-ERR-CONNECTION"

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
            rc, out, err = reg(["health", "--registry", "http://127.0.0.1:%d" % bad_port,
                                "--timeout-ms", "1000"])
            check(rc == 1, "protocol error rc=%d" % rc)
            check("error[REG-ERR-PROTOCOL]" in text(err), "protocol error stderr %r" % text(err)[:200])
        finally:
            thread.join(timeout=2)
            server.close()
        return "non-JSON 200 response -> REG-ERR-PROTOCOL"

    def t_tampered_index_store_error():
        tampered_root = tmpdir / "registry-tampered-index"
        shutil.copytree(root, tampered_root)
        index_path = tampered_root / "index.json"
        index_path.write_bytes(index_path.read_bytes() + b"\n")
        proc = subprocess.run(
            [str(binary), "serve", "--root", str(tampered_root), "--bind", "127.0.0.1:0"],
            capture_output=True, timeout=10,
        )
        check(proc.returncode == 1, "tampered index server rc=%d" % proc.returncode)
        check("REG-ERR-STORE" in text(proc.stderr), "tampered index stderr %r" % text(proc.stderr)[:200])
        check(b"listening" not in proc.stdout, "tampered index server announced a listener")
        return "non-canonical index.json fails closed at startup with REG-ERR-STORE"

    def t_graceful_shutdown():
        result = reg(["shutdown", "--registry", url, "--admin-token", "wrong-admin"])
        check_error(result, "REG-ERR-FORBIDDEN", "shutdown with wrong admin token")
        record, out = reg_json(["shutdown", "--registry", url, "--admin-token", "admin-token"])
        check(record["record_kind"] == "registry_shutdown", "shutdown record kind")
        check(record["status"] == "draining", "shutdown status")
        check(out == jcs_bytes(record) + b"\n", "shutdown stdout is not canonical JSON line")
        code = wait_for_exit(main_server.proc, timeout=8)
        check(code == 0, "registry server exit code %d" % code)
        rc, out, err = reg(["health", "--registry", url, "--timeout-ms", "500"])
        check(rc == 1 and "error[REG-ERR-CONNECTION]" in text(err), "health after shutdown: rc=%d err=%s" % (rc, text(err)[:200]))
        return "admin shutdown drains and exits 0; later requests fail REG-ERR-CONNECTION"

    # ------------------------------------------------------------------
    # Group E: review regressions (B1, B2, M1, m2, m4, m5, n1, n2)
    # ------------------------------------------------------------------

    def t_segmented_requests_and_expect():
        seg_root = tmpdir / "registry-segmented"
        seg = ServerProc(binary, [
            "serve", "--root", seg_root, "--bind", "127.0.0.1:0",
            "--token", "secret-token", "--admin-token", "admin-token",
            "--request-timeout-ms", "1200", "--max-body-bytes", "65536",
            "--drain-timeout-ms", "2000",
        ])
        seg_url = seg.wait_ready()
        seg_port = urlparse(seg_url).port
        try:
            host = "127.0.0.1:%d" % seg_port
            # 1. connect, wait, then send a complete request.
            sock = socket.create_connection(("127.0.0.1", seg_port), timeout=5)
            time.sleep(0.15)
            sock.sendall(("GET /v1/health HTTP/1.1\r\nHost: %s\r\nConnection: close\r\n\r\n" % host).encode())
            status, _headers, body = read_http_response(sock)
            sock.close()
            check(status == 200, "delayed full request status %d body %r" % (status, body[:160]))
            check(json.loads(body.decode())["status"] == "ok", "delayed health body")
            # 2. segmented head.
            sock = socket.create_connection(("127.0.0.1", seg_port), timeout=5)
            sock.sendall(("GET /v1/health HTTP/1.1\r\nHost: %s\r\n" % host).encode())
            time.sleep(0.12)
            sock.sendall(b"Connection: close\r\n\r\n")
            status, _headers, body = read_http_response(sock)
            sock.close()
            check(status == 200, "segmented head status %d body %r" % (status, body[:160]))
            # 3. segmented upload body in two writes.
            pkg_dir, manifest = write_package(tmpdir, "seg_pkg", "1.0.0", {"src/a.ans": b"a" * 1024})
            _blob, blob_bytes, _blob_hash = expected_blob(manifest, pkg_dir)
            head = (
                "PUT /v1/packages/seg_pkg/1.0.0 HTTP/1.1\r\n"
                "Host: %s\r\n"
                "Authorization: Bearer secret-token\r\n"
                "Content-Type: application/json\r\n"
                "Content-Length: %d\r\n"
                "Connection: close\r\n\r\n" % (host, len(blob_bytes))
            ).encode()
            sock = socket.create_connection(("127.0.0.1", seg_port), timeout=5)
            sock.sendall(head)
            time.sleep(0.1)
            half = len(blob_bytes) // 2
            sock.sendall(blob_bytes[:half])
            time.sleep(0.1)
            sock.sendall(blob_bytes[half:])
            status, _headers, body = read_http_response(sock)
            sock.close()
            check(status == 201, "segmented body publish status %d body %r" % (status, body[:160]))
            check(json.loads(body.decode())["created"] is True, "segmented publish created flag")
            # 4. Expect: 100-continue: the client waits for the interim response
            # before sending the body.
            pkg2_dir, manifest2 = write_package(tmpdir, "seg_pkg", "1.1.0", {"src/a.ans": b"b" * 2048})
            _blob2, blob2_bytes, blob2_hash = expected_blob(manifest2, pkg2_dir)
            head = (
                "PUT /v1/packages/seg_pkg/1.1.0 HTTP/1.1\r\n"
                "Host: %s\r\n"
                "Authorization: Bearer secret-token\r\n"
                "Content-Type: application/json\r\n"
                "Expect: 100-continue\r\n"
                "Content-Length: %d\r\n"
                "Connection: close\r\n\r\n" % (host, len(blob2_bytes))
            ).encode()
            sock = socket.create_connection(("127.0.0.1", seg_port), timeout=5)
            sock.sendall(head)
            status, _headers, body = read_http_response(sock)
            check(status == 100, "expected interim 100 Continue, got %d body %r" % (status, body[:160]))
            check(body == b"", "interim 100 Continue response carried a body")
            time.sleep(0.1)
            third = len(blob2_bytes) // 3
            sock.sendall(blob2_bytes[:third])
            time.sleep(0.05)
            sock.sendall(blob2_bytes[third:])
            status, _headers, body = read_http_response(sock)
            sock.close()
            check(status == 201, "expect-continue publish status %d body %r" % (status, body[:160]))
            check(json.loads(body.decode())["package"]["blob_hash"]["digest"] == blob2_hash,
                  "expect-continue publish blob hash mismatch")
            # 5. a 20 KiB body streamed over several writes.
            big_dir, big_manifest = write_package(tmpdir, "seg_pkg", "1.2.0", {
                "src/big.ans": bytes(range(256)) * 80,
            })
            _big_blob, big_bytes, big_hash = expected_blob(big_manifest, big_dir)
            check(len(big_bytes) > 20000, "streamed fixture too small: %d" % len(big_bytes))
            head = (
                "PUT /v1/packages/seg_pkg/1.2.0 HTTP/1.1\r\n"
                "Host: %s\r\n"
                "Authorization: Bearer secret-token\r\n"
                "Content-Type: application/json\r\n"
                "Content-Length: %d\r\n"
                "Connection: close\r\n\r\n" % (host, len(big_bytes))
            ).encode()
            sock = socket.create_connection(("127.0.0.1", seg_port), timeout=5)
            sock.sendall(head)
            offset = 0
            while offset < len(big_bytes):
                sock.sendall(big_bytes[offset:offset + 2048])
                offset += 2048
                time.sleep(0.02)
            status, _headers, body = read_http_response(sock)
            sock.close()
            check(status == 201, "streamed publish status %d body %r" % (status, body[:160]))
            # 6. retrieve the large blob: the response write must not truncate.
            sock = socket.create_connection(("127.0.0.1", seg_port), timeout=5)
            sock.sendall((
                "GET /v1/blobs/sha-256/%s HTTP/1.1\r\nHost: %s\r\nConnection: close\r\n\r\n"
                % (big_hash, host)
            ).encode())
            status, _headers, body = read_http_response(sock)
            sock.close()
            check(status == 200, "large blob response status %d" % status)
            check(body == big_bytes, "large blob response truncated or altered: %d vs %d" % (len(body), len(big_bytes)))
            check(sha256_hex(body) == big_hash, "large blob response digest mismatch")
            shutdown, _ = reg_json(["shutdown", "--registry", seg_url, "--admin-token", "admin-token"])
            check(shutdown["status"] == "draining", "segmented server shutdown")
            check(wait_for_exit(seg.proc) == 0, "segmented server exit code")
        finally:
            seg.stop()
        return ("delayed connect, segmented head, segmented body, Expect: 100-continue, "
                "20 KiB streamed upload and large blob response all served")

    def t_request_read_trickle_deadline():
        trickle_root = tmpdir / "registry-trickle"
        trickle = ServerProc(binary, [
            "serve", "--root", trickle_root, "--bind", "127.0.0.1:0",
            "--admin-token", "admin-token", "--request-timeout-ms", "400",
            "--drain-timeout-ms", "1000",
        ])
        trickle_url = trickle.wait_ready()
        trickle_port = urlparse(trickle_url).port
        try:
            host = "127.0.0.1:%d" % trickle_port
            # Idle connection: the deadline is a real wait, not an immediate error.
            sock = socket.create_connection(("127.0.0.1", trickle_port), timeout=5)
            started = time.monotonic()
            status, _headers, body = read_http_response(sock)
            elapsed = time.monotonic() - started
            sock.close()
            record = json.loads(body.decode())
            check(status == 408 and record["code"] == "REG-ERR-TIMEOUT",
                  "idle connection: %d %r" % (status, body[:140]))
            check(0.25 <= elapsed < 2.0, "idle request-read timeout elapsed %.2fs" % elapsed)
            # A second write part-way through the budget must not reset the
            # deadline: with a 400 ms total deadline and a write at 250 ms the
            # response must arrive by about 400 ms, not 650 ms.
            sock = socket.create_connection(("127.0.0.1", trickle_port), timeout=5)
            started = time.monotonic()
            sock.sendall(b"GET /v1/health HTTP/1.1\r\n")
            time.sleep(0.25)
            sock.sendall(("Host: %s\r\n" % host).encode())
            status, _headers, body = read_http_response(sock, timeout=3)
            elapsed = time.monotonic() - started
            sock.close()
            check(status == 408, "trickled head status %d" % status)
            check(json.loads(body.decode())["code"] == "REG-ERR-TIMEOUT", "trickled head code")
            check(elapsed < 0.58, "trickled head extended the request deadline (%.2fs)" % elapsed)
            shutdown, _ = reg_json(["shutdown", "--registry", trickle_url, "--admin-token", "admin-token"])
            check(shutdown["status"] == "draining", "trickle server shutdown")
            check(wait_for_exit(trickle.proc) == 0, "trickle server exit code")
        finally:
            trickle.stop()
        return "idle connection timed out at the 300 ms deadline; a trickled head did not extend it"

    def t_host_origin_policy():
        host = "127.0.0.1:%d" % port
        status, _body, record = raw_json_headers(port, "GET", "/v1/packages",
                                                 ["Host: evil.example", "Origin: https://evil.example"])
        check(status == 403 and record["code"] == "REG-ERR-FORBIDDEN",
              "hostile Host/Origin listing: %d %r" % (status, record))
        status, _body, record = raw_json_headers(port, "GET", "/v1/packages", ["Host: 127.0.0.1:1"])
        check(status == 403 and record["code"] == "REG-ERR-FORBIDDEN", "wrong Host port")
        status, _body, record = raw_json_headers(port, "GET", "/v1/packages", [])
        check(status == 400 and record["code"] == "REG-ERR-SCHEMA", "missing Host")
        status, _body, record = raw_json_headers(port, "GET", "/v1/packages", ["Host: localhost:%d" % port])
        check(status == 200 and record["record_kind"] == "registry_listing", "localhost Host accepted")
        status, _body, record = raw_json_headers(port, "GET", "/v1/packages",
                                                 ["Host: %s" % host, "Origin: http://127.0.0.1:%d" % port])
        check(status == 200, "same loopback Origin accepted")
        status, _body, record = raw_json_headers(port, "GET", "/v1/packages",
                                                 ["Host: %s" % host, "Origin: https://evil.example"])
        check(status == 403 and record["code"] == "REG-ERR-FORBIDDEN", "cross Origin refused")
        status, _body, record = raw_json_headers(port, "GET", "/v1/packages",
                                                 ["Host: %s" % host, "Origin: null"])
        check(status == 403 and record["code"] == "REG-ERR-FORBIDDEN", "null Origin refused")
        yank_body = jcs_bytes({
            "schema_version": "1.0", "record_kind": "registry_yank_request",
            "reason": "evil", "source_revision": None,
        })
        status, _body, record = raw_json_headers(
            port, "POST", "/v1/packages/demo_lib/1.2.0/yank",
            ["Host: evil.example", "Origin: https://evil.example", "Content-Type: application/json",
             "Authorization: Bearer secret-token"], yank_body)
        check(status == 403 and record["code"] == "REG-ERR-FORBIDDEN", "cross-origin yank refused")
        info, _ = reg_json(["info", "--registry", url, "--name", "demo_lib", "--version", "1.2.0"])
        check(info["yanked"] is False, "cross-origin yank mutated registry state")
        return ("hostile Host/Origin reads and mutations are 403 REG-ERR-FORBIDDEN; missing Host is "
                "REG-ERR-SCHEMA; localhost Host and same-port loopback Origin are accepted")

    def t_content_type_policy():
        host = "127.0.0.1:%d" % port
        yank_body = jcs_bytes({
            "schema_version": "1.0", "record_kind": "registry_yank_request",
            "reason": "ct", "source_revision": None,
        })
        status, _body, record = raw_json_headers(
            port, "POST", "/v1/packages/demo_lib/1.2.0/yank",
            ["Host: %s" % host, "Authorization: Bearer secret-token", "Content-Type: text/plain"],
            yank_body)
        check(status == 400 and record["code"] == "REG-ERR-SCHEMA",
              "text/plain yank: %d %r" % (status, record))
        check("Content-Type: application/json" in record["message"], "content-type message %r" % record["message"])
        status, _body, record = raw_json_headers(
            port, "POST", "/v1/packages/demo_lib/1.2.0/yank",
            ["Host: %s" % host, "Authorization: Bearer secret-token"], yank_body)
        check(status == 400 and record["code"] == "REG-ERR-SCHEMA", "missing Content-Type yank")
        info, _ = reg_json(["info", "--registry", url, "--name", "demo_lib", "--version", "1.2.0"])
        check(info["yanked"] is False, "non-JSON content-type yank mutated registry state")
        blob_bytes = state["demo1_blob_bytes"]
        status, _body, record = raw_json_headers(
            port, "PUT", "/v1/packages/demo_lib/1.0.0",
            ["Host: %s" % host, "Authorization: Bearer secret-token", "Content-Type: text/plain"],
            blob_bytes)
        check(status == 400 and record["code"] == "REG-ERR-SCHEMA", "text/plain publish refused")
        status, _body, record = raw_json_headers(
            port, "PUT", "/v1/packages/demo_lib/1.0.0",
            ["Host: %s" % host, "Authorization: Bearer secret-token",
             "Content-Type: application/json; charset=utf-8"],
            blob_bytes)
        check(status == 200 and record["created"] is False,
              "JSON with charset should be accepted: %d %r" % (status, record.get("created")))
        return "mutation bodies require application/json (charset parameters accepted); text/plain and missing types are 400 REG-ERR-SCHEMA"

    def t_deep_json_rejected():
        host = "127.0.0.1:%d" % port
        deep = b"[" * 30000 + b"]" * 30000
        headers = ["Host: %s" % host, "Authorization: Bearer secret-token", "Content-Type: application/json"]
        status, body, record = raw_json_headers(port, "POST", "/v1/packages/demo_lib/1.2.0/yank", headers, deep)
        check(status == 400, "deep yank status %d" % status)
        check(record["code"] == "REG-ERR-SCHEMA", "deep yank code %r" % record["code"])
        check("nesting depth" in record["message"], "deep yank message %r" % record["message"][:200])
        status2, body2, _record2 = raw_json_headers(port, "POST", "/v1/packages/demo_lib/1.2.0/yank", headers, deep)
        check((status2, body2) == (status, body), "deep JSON error is not deterministic")
        status, _body, record = raw_json_headers(
            port, "PUT", "/v1/packages/deep_pkg/1.0.0", headers, deep)
        check(status == 400 and record["code"] == "REG-ERR-SCHEMA", "deep publish refused")
        check("nesting depth" in record["message"], "deep publish message %r" % record["message"][:200])
        near = b"[" * 257 + b"]" * 257
        status, _body, record = raw_json_headers(port, "POST", "/v1/packages/demo_lib/1.2.0/yank", headers, near)
        check(status == 400 and record["code"] == "REG-ERR-SCHEMA" and "nesting depth" in record["message"],
              "depth 257 must be a nesting-depth parse error: %r" % record["message"][:200])
        boundary = b"[" * 256 + b"0" + b"]" * 256
        status, _body, record = raw_json_headers(port, "POST", "/v1/packages/demo_lib/1.2.0/yank", headers, boundary)
        check(status == 400 and record["code"] == "REG-ERR-SCHEMA", "depth 256 should parse and fail schema")
        check("nesting depth" not in record["message"] and "expected JSON object" in record["message"],
              "depth 256 boundary message %r" % record["message"][:200])
        health, _ = reg_json(["health", "--registry", url])
        check(health["status"] == "ok", "registry did not survive deeply nested JSON")
        # A deeply nested on-disk index fails closed at startup without aborting.
        deep_root = tmpdir / "registry-deep-state"
        deep_root.mkdir(parents=True, exist_ok=True)
        (deep_root / "index.json").write_bytes(deep)
        started = time.monotonic()
        proc = subprocess.run(
            [str(binary), "serve", "--root", str(deep_root), "--bind", "127.0.0.1:0"],
            capture_output=True, timeout=10)
        check(proc.returncode == 1, "deep index server rc=%d" % proc.returncode)
        check("REG-ERR-STORE" in text(proc.stderr), "deep index stderr %r" % text(proc.stderr)[:200])
        check(b"listening" not in proc.stdout, "deep index server announced a listener")
        check(time.monotonic() - started < 5.0, "deep state startup was slow")
        return ("30000-deep JSON is 400 REG-ERR-SCHEMA (nesting depth), depth 257 is rejected, "
                "depth 256 parses and fails the record schema, the server survives, deep index state fails startup with REG-ERR-STORE")

    def t_client_validates_name_version():
        listener = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        listener.bind(("127.0.0.1", 0))
        listener.listen(1)
        listener.settimeout(0.4)
        fake_port = listener.getsockname()[1]
        try:
            result = reg(["fetch", "--registry", "http://127.0.0.1:%d" % fake_port,
                          "--name", "demo\r\nX-Injected: 1", "--version", "1.0.0",
                          "--out", str(tmpdir / "fetched" / "inject")])
            check_error(result, "REG-ERR-SCHEMA", "invalid package name with CRLF")
            accepted = False
            try:
                conn, _ = listener.accept()
                conn.close()
                accepted = True
            except socket.timeout:
                pass
            check(not accepted, "client connected despite an invalid package name")
        finally:
            listener.close()
        result = reg(["fetch", "--registry", url, "--name", "demo_lib",
                      "--version", "1.0.0/../x", "--out", str(tmpdir / "fetched" / "badver")])
        check_error(result, "REG-ERR-SCHEMA", "invalid package version with path characters")
        result = reg(["info", "--registry", url, "--name", "../evil"])
        check_error(result, "REG-ERR-SCHEMA", "invalid package name with traversal")
        # A malicious package-list version must not reach the next request target.
        server = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        server.bind(("127.0.0.1", 0))
        server.listen(5)
        server.settimeout(0.6)
        server_port = server.getsockname()[1]
        seen: list[str] = []

        def fake_registry():
            while True:
                try:
                    conn, _ = server.accept()
                except socket.timeout:
                    break
                with conn:
                    data = b""
                    while b"\r\n\r\n" not in data:
                        chunk = conn.recv(4096)
                        if not chunk:
                            break
                        data += chunk
                    line = data.split(b"\r\n", 1)[0].decode("utf-8", errors="replace")
                    seen.append(line)
                    if line.endswith("GET /v1/packages/demo_lib HTTP/1.1"):
                        payload = {
                            "schema_version": "1.0",
                            "record_kind": "registry_package_list",
                            "name": "demo_lib",
                            "versions": [{
                                "version": "1.0.0\r\nX-Injected: 1",
                                "content_hash": demo1_manifest["content_hash"],
                                "blob_hash": digest_of_bytes(state["demo1_blob_bytes"]),
                                "yanked": False,
                                "yank_reason": None,
                            }],
                        }
                        body = jcs_bytes(payload)
                        conn.sendall(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: %d\r\nConnection: close\r\n\r\n" % len(body) + body)
                    else:
                        body = b'{"record_kind":"registry_error","schema_version":"1.0","code":"REG-ERR-NOT-FOUND","message":"no"}'
                        conn.sendall(b"HTTP/1.1 404 Not Found\r\nContent-Type: application/json\r\nContent-Length: %d\r\nConnection: close\r\n\r\n" % len(body) + body)

        thread = threading.Thread(target=fake_registry, daemon=True)
        thread.start()
        result = reg(["verify", "--registry", "http://127.0.0.1:%d" % server_port,
                      "--name", "demo_lib"])
        thread.join(timeout=2)
        server.close()
        check_error(result, "REG-ERR-PROTOCOL", "malicious package-list version")
        check(len(seen) == 1, "client issued a follow-up request for a malicious version: %r" % seen)
        return "client rejects invalid names/versions before connecting; a malicious package-list version is rejected without a follow-up request"

    def t_duration_bounds():
        tmp_root = tmpdir / "registry-duration"
        rc, out, err = run([binary, "serve", "--root", tmp_root, "--bind", "127.0.0.1:0",
                            "--request-timeout-ms", "3600001"], timeout=10)
        check(rc == 2 and "REG-ERR-USAGE" in text(err), "request-timeout above bound: rc=%d err=%s" % (rc, text(err)[:200]))
        rc, out, err = run([binary, "serve", "--root", tmp_root, "--bind", "127.0.0.1:0",
                            "--drain-timeout-ms", "9223372036854775808"], timeout=10)
        check(rc == 2 and "REG-ERR-USAGE" in text(err), "drain above i64 max: rc=%d err=%s" % (rc, text(err)[:200]))
        rc, out, err = reg(["health", "--registry", url, "--timeout-ms", "3600001"])
        check(rc == 2 and "REG-ERR-USAGE" in text(err), "client timeout above bound: rc=%d err=%s" % (rc, text(err)[:200]))
        # i64::MAX drain is accepted, echoed without wrapping and the server exits promptly.
        max_root = tmpdir / "registry-max-drain"
        max_server = ServerProc(binary, [
            "serve", "--root", max_root, "--bind", "127.0.0.1:0",
            "--admin-token", "admin-token", "--drain-timeout-ms", "9223372036854775807",
        ])
        max_url = max_server.wait_ready()
        try:
            shutdown, _ = reg_json(["shutdown", "--registry", max_url, "--admin-token", "admin-token"])
            check(shutdown["drain_timeout_ms"] == 9223372036854775807,
                  "drain_timeout_ms echo %r" % shutdown["drain_timeout_ms"])
            check(wait_for_exit(max_server.proc, timeout=5) == 0, "max drain server exit code")
        finally:
            max_server.stop()
        return "timeouts above 3,600,000 ms and drain above i64::MAX are usage errors; i64::MAX drain echoes exactly and exits"

    def t_oversized_state_rejected():
        big_root = tmpdir / "registry-big-state"
        big_root.mkdir(parents=True, exist_ok=True)
        with open(big_root / "index.json", "wb") as handle:
            handle.truncate(17 * 1024 * 1024)
        started = time.monotonic()
        proc = subprocess.run(
            [str(binary), "serve", "--root", str(big_root), "--bind", "127.0.0.1:0"],
            capture_output=True, timeout=10)
        elapsed = time.monotonic() - started
        check(proc.returncode == 1, "oversized state rc=%d" % proc.returncode)
        check("REG-ERR-STORE" in text(proc.stderr), "oversized state stderr %r" % text(proc.stderr)[:200])
        check(b"listening" not in proc.stdout, "oversized state server announced a listener")
        check(elapsed < 5.0, "oversized state check took %.2fs" % elapsed)
        return "17 MiB sparse index.json is rejected by the length bound with REG-ERR-STORE before announcement"

    def t_oversized_blob_rejected():
        blob_hash = state["demo2_blob_hash"]
        blob_path = root / "blobs" / "sha-256" / blob_hash[:2] / blob_hash
        original = blob_path.read_bytes()
        try:
            with open(blob_path, "r+b") as handle:
                handle.truncate(300 * 1024 * 1024)
            result = reg(["fetch", "--registry", url, "--name", "demo_lib",
                          "--version", "1.2.0", "--out", str(tmpdir / "fetched" / "oversized")])
            check_error(result, "REG-ERR-HASH-MISMATCH", "oversized blob fetch")
            status, _, body = http_call("GET", url + "/v1/blobs/sha-256/" + blob_hash)
            check(status == 422 and json.loads(body.decode())["code"] == "REG-ERR-HASH-MISMATCH",
                  "oversized blob route status %d" % status)
        finally:
            blob_path.write_bytes(original)
        record, _ = reg_json(["verify", "--registry", url, "--name", "demo_lib", "--version", "1.2.0"])
        check(record["version"] == "1.2.0", "restored oversized blob does not verify")
        return "300 MiB sparse blob is refused by the read bound as REG-ERR-HASH-MISMATCH; restore verifies"

    def t_header_strictness():
        host = "127.0.0.1:%d" % port
        cases = [
            ("Content-Length: +5", ["Host: %s" % host, "Content-Length: +5"], "plus-signed Content-Length"),
            ("duplicate Content-Length", ["Host: %s" % host, "Content-Length: 5", "Content-Length: 5"], "duplicate Content-Length"),
            ("whitespace before colon", ["Host: %s" % host, "Content-Length : 5"], "whitespace before colon"),
        ]
        for label, headers, _name in cases:
            status, _body, record = raw_json_headers(port, "POST", "/v1/packages/demo_lib/1.2.0/yank", headers)
            check(status == 400 and record["code"] == "REG-ERR-SCHEMA",
                  "%s: %d %r" % (label, status, record))
        # A head above 8192 bytes is rejected without reading unbounded input.
        # Send exactly 8196 bytes so the server's bounded read consumes the
        # whole write before it closes; the error is then readable without a
        # reset on the loopback socket.
        prefix = ("GET /v1/health HTTP/1.1\r\nHost: %s\r\nX-Pad: " % host)
        oversized = (prefix + "a" * (8196 - len(prefix))).encode()
        check(len(oversized) == 8196, "oversized head fixture length")
        status, _body, record = raw_json(port, oversized)
        check(status == 400 and record["code"] == "REG-ERR-SCHEMA", "oversized head: %d %r" % (status, record))
        health, _ = reg_json(["health", "--registry", url])
        check(health["status"] == "ok", "registry did not survive malformed headers")
        return "signed/duplicate/space-before-colon Content-Length and an oversized head are 400 REG-ERR-SCHEMA"

    # ------------------------------------------------------------------
    # Group F: bounded connection admission and overload backpressure
    # ------------------------------------------------------------------

    def t_connection_limit_overload():
        limit_root = tmpdir / "registry-limit-overload"
        server = ServerProc(binary, [
            "serve", "--root", limit_root, "--bind", "127.0.0.1:0",
            "--admin-token", "admin-token", "--max-connections", "2",
            "--request-timeout-ms", "3000", "--response-timeout-ms", "1000",
            "--drain-timeout-ms", "1000",
        ])
        limit_url = server.wait_ready()
        limit_port = urlparse(limit_url).port
        host = "127.0.0.1:%d" % limit_port
        slow: list[socket.socket] = []
        try:
            health, _ = reg_json(["health", "--registry", limit_url])
            check(health["status"] == "ok", "baseline health on limited server")
            # Occupy both handler slots with incomplete requests.
            for _ in range(2):
                sock = socket.create_connection(("127.0.0.1", limit_port), timeout=5)
                sock.sendall(b"GET /v1/health HTTP/1.1\r\n")
                slow.append(sock)
            time.sleep(0.15)
            status, headers, body = raw_get_health(limit_port, host)
            check(status == 503, "overload status %d body %r" % (status, body[:160]))
            check(headers.get("retry-after") == "1",
                  "overload Retry-After %r" % headers.get("retry-after"))
            check(headers.get("connection", "").lower() == "close",
                  "overload Connection %r" % headers.get("connection"))
            record = json.loads(body.decode())
            check(record["schema_version"] == "1.0" and record["record_kind"] == "registry_error",
                  "overload record envelope %r" % record)
            check(record["code"] == "REG-ERR-OVERLOADED", "overload code %r" % record["code"])
            check("registry connection limit 2 reached" in record["message"],
                  "overload message %r" % record["message"])
            check(body == jcs_bytes(record), "overload body is not canonical")
            # The same overload response repeats deterministically while the
            # two handler slots remain occupied.
            status2, headers2, body2 = raw_get_health(limit_port, host)
            check((status2, headers2.get("retry-after"), body2) == (status, headers.get("retry-after"), body),
                  "repeated overload response differs")
            # Closing the held sockets releases both handler slots.
            for sock in slow:
                sock.close()
            slow = []
            deadline = time.monotonic() + 3.0
            recovered = False
            while time.monotonic() < deadline:
                try:
                    status, _headers, _body = raw_get_health(limit_port, host)
                except OSError:
                    status = 0
                if status == 200:
                    recovered = True
                    break
                time.sleep(0.03)
            check(recovered, "server did not recover after connection slots were released")
            shutdown, _ = reg_json(["shutdown", "--registry", limit_url, "--admin-token", "admin-token"])
            check(shutdown["status"] == "draining", "limited server shutdown")
            check(wait_for_exit(server.proc) == 0, "limited server exit code")
        finally:
            for sock in slow:
                try:
                    sock.close()
                except OSError:
                    pass
            server.stop()
        return ("with --max-connections 2 and both handlers occupied, a third request receives 503 "
                "REG-ERR-OVERLOADED with Retry-After: 1 and a canonical error record, deterministically; "
                "the server recovers when slots are released and shuts down cleanly")

    def t_connection_limit_burst():
        burst_root = tmpdir / "registry-limit-burst"
        server = ServerProc(binary, [
            "serve", "--root", burst_root, "--bind", "127.0.0.1:0",
            "--admin-token", "admin-token", "--max-connections", "2",
            "--request-timeout-ms", "3000", "--response-timeout-ms", "1000",
            "--drain-timeout-ms", "1000",
        ])
        burst_url = server.wait_ready()
        burst_port = urlparse(burst_url).port
        host = "127.0.0.1:%d" % burst_port
        slow: list[socket.socket] = []
        try:
            for _ in range(2):
                sock = socket.create_connection(("127.0.0.1", burst_port), timeout=5)
                sock.sendall(b"GET /v1/health HTTP/1.1\r\n")
                slow.append(sock)
            time.sleep(0.15)
            # 16 concurrent clients arrive while both handler slots are held.
            # They must be rejected on the accept path without growing the
            # active handler set beyond the cap.
            results: list[tuple[int, dict, bytes]] = []
            errors: list[str] = []
            lock = threading.Lock()

            def overload_client():
                try:
                    status, headers, body = raw_get_health(burst_port, host)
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
                check(record["code"] == "REG-ERR-OVERLOADED", "burst code %r" % record["code"])
                check(body == jcs_bytes(record), "burst overload body is not canonical")
            for sock in slow:
                sock.close()
            slow = []
            deadline = time.monotonic() + 3.0
            recovered = False
            while time.monotonic() < deadline:
                try:
                    status, _headers, _body = raw_get_health(burst_port, host)
                except OSError:
                    status = 0
                if status == 200:
                    recovered = True
                    break
                time.sleep(0.03)
            check(recovered, "server did not recover after burst")
            shutdown, _ = reg_json(["shutdown", "--registry", burst_url, "--admin-token", "admin-token"])
            check(shutdown["status"] == "draining", "burst server shutdown")
            check(wait_for_exit(server.proc) == 0, "burst server exit code")
        finally:
            for sock in slow:
                try:
                    sock.close()
                except OSError:
                    pass
            server.stop()
        return ("16 concurrent over-limit clients were all rejected 503 REG-ERR-OVERLOADED with "
                "Retry-After: 1 while both handler slots were held; the server recovered after the slots were released")

    def t_connection_limit_bounds():
        for value in ("0", "4097", "many"):
            rc, out, err = run(
                [binary, "serve", "--root", tmpdir / "registry-limit-bad",
                 "--bind", "127.0.0.1:0", "--max-connections", value],
                timeout=10,
            )
            check(rc == 2 and "REG-ERR-USAGE" in text(err),
                  "--max-connections %s: rc=%d stderr=%r" % (value, rc, text(err)[:200]))
        # A limit of one is valid and serves a request.
        one = ServerProc(binary, [
            "serve", "--root", tmpdir / "registry-limit-one", "--bind", "127.0.0.1:0",
            "--admin-token", "admin-token", "--max-connections", "1",
            "--drain-timeout-ms", "1000",
        ])
        one_url = one.wait_ready()
        try:
            health, _ = reg_json(["health", "--registry", one_url])
            check(health["status"] == "ok", "max-connections 1 health")
            shutdown, _ = reg_json(["shutdown", "--registry", one_url, "--admin-token", "admin-token"])
            check(shutdown["status"] == "draining", "max-connections 1 shutdown")
            check(wait_for_exit(one.proc) == 0, "max-connections 1 exit code")
        finally:
            one.stop()
        return ("--max-connections 0, 4097 and a non-integer are usage errors; a limit of 1 starts, serves health and shuts down")

    cases = [
        ("registry_health_ok", "protocol", t_health),
        ("registry_list_empty", "protocol", t_list_empty),
        ("registry_unknown_path_404", "protocol", t_unknown_path),
        ("registry_method_not_allowed", "protocol", t_method_not_allowed),
        ("registry_loopback_bind_refused", "authority", t_loopback_only_bind),
        ("registry_non_loopback_url_rejected", "authority", t_non_loopback_url),
        ("registry_usage_errors", "protocol", t_usage_errors),
        ("registry_publish_creates_version", "publish", t_publish_creates_version),
        ("registry_publish_idempotent", "publish", t_publish_idempotent),
        ("registry_publish_requires_token", "authority", t_publish_requires_token),
        ("registry_publish_path_mismatch", "publish", t_publish_path_mismatch),
        ("registry_publish_noncanonical_blob_rejected", "integrity", t_publish_noncanonical_rejected),
        ("registry_publish_tampered_content_raw", "integrity", t_publish_tampered_content_raw),
        ("registry_publish_content_hash_mismatch_local", "integrity", t_publish_content_hash_mismatch),
        ("registry_publish_manifest_schema_invalid", "publish", t_publish_schema_invalid),
        ("registry_publish_blake3_rejected", "publish", t_publish_alg_rejected),
        ("registry_publish_second_version", "publish", t_publish_second_version),
        ("registry_publish_version_immutable", "publish", t_publish_version_immutable),
        ("registry_fetch_roundtrip", "fetch", t_fetch_roundtrip),
        ("registry_fetch_nonempty_out_rejected", "fetch", t_fetch_nonempty_out_rejected),
        ("registry_fetch_unknown_package", "fetch", t_fetch_unknown_package),
        ("registry_provenance_tamper_rejected", "provenance", t_provenance_tamper_rejected),
        ("registry_publish_provenance_roundtrip", "provenance", t_publish_provenance_roundtrip),
        ("registry_blob_tamper_detected", "integrity", t_blob_tamper_detected),
        ("registry_verify_versions", "fetch", t_verify),
        ("registry_publish_more_packages", "publish", t_publish_more_packages),
        ("registry_yank_hides_and_preserves_blob", "yank", t_yank),
        ("registry_yank_index_record_conformance", "yank", t_yank_record_conformance),
        ("registry_yank_fetch_warns_and_succeeds", "yank", t_yank_fetch_warns_and_succeeds),
        ("registry_yank_listing_state", "yank", t_yank_listing),
        ("registry_yank_idempotent_and_conflict", "yank", t_yank_idempotent_and_conflict),
        ("registry_yank_errors", "yank", t_yank_errors),
        ("registry_list_deterministic", "fetch", t_list_deterministic),
        ("registry_read_only_mode", "authority", t_read_only_server),
        ("registry_body_limit", "limits", t_body_limit),
        ("registry_malformed_raw_request", "limits", t_malformed_raw_request),
        ("registry_request_read_timeout", "timeouts", t_request_read_timeout),
        ("registry_client_transport_timeout", "timeouts", t_client_transport_timeout),
        ("registry_client_connection_refused", "timeouts", t_client_connection_refused),
        ("registry_client_protocol_error", "protocol", t_client_protocol_error),
        ("registry_tampered_index_store_error", "integrity", t_tampered_index_store_error),
        ("registry_segmented_requests_and_expect", "transport", t_segmented_requests_and_expect),
        ("registry_request_read_trickle_deadline", "timeouts", t_request_read_trickle_deadline),
        ("registry_host_origin_policy", "authority", t_host_origin_policy),
        ("registry_content_type_policy", "authority", t_content_type_policy),
        ("registry_deep_json_rejected", "limits", t_deep_json_rejected),
        ("registry_client_validates_name_version", "security", t_client_validates_name_version),
        ("registry_duration_bounds", "limits", t_duration_bounds),
        ("registry_oversized_state_rejected", "limits", t_oversized_state_rejected),
        ("registry_oversized_blob_rejected", "limits", t_oversized_blob_rejected),
        ("registry_header_strictness", "limits", t_header_strictness),
        ("registry_connection_limit_overload", "connections", t_connection_limit_overload),
        ("registry_connection_limit_burst", "connections", t_connection_limit_burst),
        ("registry_connection_limit_bounds", "connections", t_connection_limit_bounds),
        ("registry_graceful_shutdown", "protocol", t_graceful_shutdown),
    ]

    try:
        for name, group, fn in cases:
            try:
                detail = fn() or ""
                results.append((name, True, detail))
            except Exception as exc:  # noqa: BLE001
                results.append((name, False, "%s: %s" % (type(exc).__name__, exc)))
        passed = sum(1 for _, ok, _ in results if ok)
        for name, ok, detail in results:
            print("%s %-48s %s" % ("PASS" if ok else "FAIL", name, detail))
        print("SUMMARY: %d/%d registry cases pass" % (passed, len(results)))
        if options.results_json:
            payload = {
                "suite": "registry",
                "spec": "spec/registry/themis-registry.md",
                "date": "2027-01-01",
                "command": "python3 tests/registry/run_registry_suite.py --results-json tests/registry/RESULTS.json",
                "cases_total": len(results),
                "cases_passed": passed,
                "cases_failed": len(results) - passed,
                "cases": [
                    {"name": name, "group": group, "result": "PASS" if ok else "FAIL", "evidence": detail}
                    for (name, group, _fn), (_, ok, detail) in zip(cases, results)
                ],
            }
            Path(options.results_json).write_text(
                json.dumps(payload, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        if passed != len(results):
            print("FAILED %d registry cases" % (len(results) - passed))
            return 1
        print("ALL %d REGISTRY CASES PASS" % len(results))
        return 0
    finally:
        if main_server.proc.poll() is None:
            main_server.stop()
        shutil.rmtree(tmpdir, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
