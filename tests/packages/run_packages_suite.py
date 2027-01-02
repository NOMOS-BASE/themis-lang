#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Conformance runner for tests/packages (WP-20).

Exercises the released themis-pkg binary against tracked package fixtures for
deterministic MVS resolution, lock records, store immutability, yank handling,
build provenance, reproducibility, package module tables and the seed evidence
records of THEMIS-PKG-001 (artifact version 0.1.1).

Runnable from any working directory with python3 standard library only.
"""

from __future__ import annotations

import copy
import hashlib
import json
import re
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
FIX = Path(__file__).resolve().parent / "fixtures"
PKG_FIX = FIX / "packages"
MOD_FIX = FIX / "modules"
ROOT_SRC = FIX / "root" / "src"
EXAMPLE_PACKAGE = ROOT / "spec" / "packaging" / "example-package"
EXAMPLE_EVIDENCE = ROOT / "spec" / "packaging" / "example-evidence"
EXAMPLE_MODULE_PACKAGE = ROOT / "spec" / "packaging" / "example-module-package"
EXAMPLE_MODULE_TABLE = (
    ROOT / "spec" / "packaging" / "example-module-evidence" / "module-table.json"
)

HEX64_RE = re.compile(r"^[0-9a-f]{64}$")
SEMVER_RE = re.compile(r"^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$")
BUILD_ID_RE = re.compile(r"^PKG-BUILD-[A-Z0-9][A-Z0-9-]*$")
REPORT_ID_RE = re.compile(r"^PKG-REPRO-[A-Z0-9][A-Z0-9-]*$")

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
TIE_BREAK = "max-lower-bound-smallest-available-ascending-name"


def find_cargo() -> str:
    found = shutil.which("cargo")
    if found:
        return found
    home = Path.home() / ".cargo" / "bin" / "cargo"
    if home.exists():
        return str(home)
    return "cargo"


def build_binary(root: Path) -> Path:
    manifest = root / "compiler" / "Cargo.toml"
    cmd = [
        find_cargo(), "build", "--release", "--manifest-path", str(manifest),
        "-p", "themis-pkg",
    ]
    proc = subprocess.run(cmd, cwd=str(root), capture_output=True, text=True)
    if proc.returncode != 0:
        sys.stdout.write(proc.stdout)
        sys.stderr.write(proc.stderr)
        raise SystemExit("FAIL: cargo build failed (rc=%d)" % proc.returncode)
    binary = root / "compiler" / "target" / "release" / "themis-pkg"
    if not binary.exists():
        raise SystemExit("FAIL: missing release binary %s" % binary)
    return binary


def build_compiler_binary(root: Path) -> Path:
    """Build the release themis-build driver used by the package build cases."""
    manifest = root / "compiler" / "Cargo.toml"
    cmd = [
        find_cargo(), "build", "--release", "--manifest-path", str(manifest),
        "-p", "themis-llvm", "--bin", "themis-build",
    ]
    proc = subprocess.run(cmd, cwd=str(root), capture_output=True, text=True)
    if proc.returncode != 0:
        sys.stdout.write(proc.stdout)
        sys.stderr.write(proc.stderr)
        raise SystemExit("FAIL: cargo build of themis-build failed (rc=%d)" % proc.returncode)
    binary = root / "compiler" / "target" / "release" / "themis-build"
    if not binary.exists():
        raise SystemExit("FAIL: missing release binary %s" % binary)
    return binary


def run(cmd, cwd: Path | None = None) -> tuple[int, bytes, bytes]:
    proc = subprocess.run(cmd, cwd=str(cwd) if cwd else None, capture_output=True)
    return proc.returncode, proc.stdout, proc.stderr


def text(data: bytes) -> str:
    return data.decode("utf-8", errors="replace")


def jcs_bytes(value) -> bytes:
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")


def sha256_hex(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def digest_of_bytes(data: bytes):
    return {
        "canonicalization_version": "jcs-rfc8785-1",
        "hash_algorithm": "sha-256",
        "digest": sha256_hex(data),
    }


def length_prefix(data) -> bytes:
    if isinstance(data, str):
        data = data.encode("ascii")
    return struct.pack(">I", len(data)) + data


def content_hash(pkg_dir: Path):
    files = []
    for path in Path(pkg_dir).rglob("*"):
        if not path.is_file():
            continue
        rel = path.relative_to(pkg_dir).as_posix()
        if rel in TOP_EXCLUDED or rel.split("/")[0] == ".themis":
            continue
        files.append((rel, path.read_bytes()))
    files.sort(key=lambda item: item[0].encode("ascii"))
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


def manifest_body_hash(manifest):
    body = copy.deepcopy(manifest)
    body.pop("provenance", None)
    return digest_of_bytes(jcs_bytes(body))


def verify_digest(value, ctx: str, jcs_required: bool = True) -> None:
    if not isinstance(value, dict):
        raise AssertionError("%s: digest record expected, got %r" % (ctx, type(value).__name__))
    if set(value) != {"canonicalization_version", "hash_algorithm", "digest"}:
        raise AssertionError("%s: digest record keys %s" % (ctx, sorted(value)))
    if jcs_required and value["canonicalization_version"] != "jcs-rfc8785-1":
        raise AssertionError("%s: canonicalization_version %r" % (ctx, value["canonicalization_version"]))
    if value["hash_algorithm"] != "sha-256":
        raise AssertionError("%s: hash_algorithm %r" % (ctx, value["hash_algorithm"]))
    if not (isinstance(value["digest"], str) and HEX64_RE.match(value["digest"])):
        raise AssertionError("%s: digest is not 64 lowercase hex characters" % ctx)


def walk_check_digest_records(value, ctx: str = "record") -> None:
    if isinstance(value, dict):
        if "digest" in value and isinstance(value["digest"], str):
            verify_digest(value, ctx)
        for key, item in value.items():
            if key.endswith("_hash") and isinstance(item, str):
                raise AssertionError("%s.%s: bare digest string rejected" % (ctx, key))
            if key in ("manifest_hash", "lock_hash", "content_hash"):
                verify_digest(item, "%s.%s" % (ctx, key))
            walk_check_digest_records(item, "%s.%s" % (ctx, key))
    elif isinstance(value, list):
        for index, item in enumerate(value):
            walk_check_digest_records(item, "%s[%d]" % (ctx, index))


def load_fixture_manifest(name: str):
    return json.loads((PKG_FIX / name / "themis.manifest.json").read_text(encoding="ascii"))


def fixture_digest(name: str) -> str:
    return load_fixture_manifest(name)["content_hash"]["digest"]


def fixture_locator(name: str) -> str:
    return "sha-256:" + fixture_digest(name)


def store_dep(name: str, requirement: str, digest: str):
    return {
        "name": name,
        "requirement": requirement,
        "source": {"kind": "store", "locator": "sha-256:" + digest},
    }


def local_dep(name: str, requirement: str, locator: str):
    return {
        "name": name,
        "requirement": requirement,
        "source": {"kind": "local_path", "locator": locator},
    }


def make_manifest(name: str, version: str, deps, ch, revision: str):
    return {
        "schema_version": "1.0",
        "record_kind": "package_manifest",
        "name": name,
        "version": version,
        "source_revision": revision,
        "content_hash": ch,
        "dependencies": sorted(deps, key=lambda dep: dep["name"].encode("ascii")),
        "targets": [TARGET],
        "capability_requirements": [],
        "license": "Apache-2.0",
        "policy_metadata": None,
        "provenance": None,
    }


def make_module_manifest(name: str, version: str, deps, ch, revision: str, modules):
    manifest = make_manifest(name, version, deps, ch, revision)
    manifest["schema_version"] = "1.1"
    if modules is not None:
        manifest["modules"] = [
            {"id": module_id, "path": path} for module_id, path in modules
        ]
    return manifest


def module_table_hash(record):
    """Recompute the module table digest from its canonical projection."""
    projection = copy.deepcopy(record)
    projection.pop("table_hash", None)
    for module in projection.get("modules", []):
        module.pop("resolved_path", None)
    return digest_of_bytes(jcs_bytes(projection))


def validate_module_table_record(record, tag: str = "module_table") -> None:
    expected_keys = {
        "schema_version", "record_kind", "build_profile", "root",
        "lock_hash", "modules", "table_hash",
    }
    if not isinstance(record, dict) or set(record) != expected_keys:
        raise AssertionError("%s: keys %s" % (tag, sorted(record) if isinstance(record, dict) else type(record).__name__))
    if record["schema_version"] != "themis.package_module_table.v1":
        raise AssertionError("%s: schema_version %r" % (tag, record["schema_version"]))
    if record["record_kind"] != "package_module_table":
        raise AssertionError("%s: record_kind %r" % (tag, record["record_kind"]))
    if record["build_profile"] not in ("release", "development"):
        raise AssertionError("%s: build_profile %r" % (tag, record["build_profile"]))
    root = record["root"]
    if not isinstance(root, dict) or set(root) != {"name", "version", "manifest_hash", "content_hash"}:
        raise AssertionError("%s: root keys %s" % (tag, sorted(root) if isinstance(root, dict) else type(root).__name__))
    if not isinstance(root["name"], str) or not root["name"]:
        raise AssertionError("%s: root name" % tag)
    if not (isinstance(root["version"], str) and SEMVER_RE.match(root["version"])):
        raise AssertionError("%s: root version %r" % (tag, root["version"]))
    verify_digest(root["manifest_hash"], tag + ".root.manifest_hash")
    verify_digest(root["content_hash"], tag + ".root.content_hash")
    verify_digest(record["lock_hash"], tag + ".lock_hash")
    verify_digest(record["table_hash"], tag + ".table_hash")
    modules = record["modules"]
    if not isinstance(modules, list):
        raise AssertionError("%s: modules must be a list" % tag)
    module_keys = {
        "module_id", "package", "version", "content_hash", "source_kind",
        "source_locator", "path", "resolved_path",
    }
    ids = []
    for index, module in enumerate(modules):
        ctx = "%s.modules[%d]" % (tag, index)
        if not isinstance(module, dict) or set(module) != module_keys:
            raise AssertionError("%s: keys %s" % (ctx, sorted(module) if isinstance(module, dict) else type(module).__name__))
        if not isinstance(module["module_id"], str) or not module["module_id"]:
            raise AssertionError("%s: module_id" % ctx)
        if not isinstance(module["package"], str) or not module["package"]:
            raise AssertionError("%s: package" % ctx)
        if not (isinstance(module["version"], str) and SEMVER_RE.match(module["version"])):
            raise AssertionError("%s: version %r" % (ctx, module["version"]))
        verify_digest(module["content_hash"], ctx + ".content_hash")
        if module["source_kind"] not in ("store", "local_path"):
            raise AssertionError("%s: source_kind %r" % (ctx, module["source_kind"]))
        if not isinstance(module["source_locator"], str) or not module["source_locator"]:
            raise AssertionError("%s: source_locator" % ctx)
        path = module["path"]
        if not isinstance(path, str) or not path.isascii() or path.startswith("/") or "\\" in path:
            raise AssertionError("%s: path %r" % (ctx, path))
        if any(part in ("", ".", "..") for part in path.split("/")):
            raise AssertionError("%s: path segments %r" % (ctx, path))
        if not isinstance(module["resolved_path"], str) or not module["resolved_path"]:
            raise AssertionError("%s: resolved_path" % ctx)
        ids.append(module["module_id"])
    if ids != sorted(ids) or len(ids) != len(set(ids)):
        raise AssertionError("%s: module IDs not sorted uniquely: %s" % (tag, ids))
    expected = module_table_hash(record)
    if record["table_hash"] != expected:
        raise AssertionError("%s: table_hash %s != recomputed %s" % (
            tag, record["table_hash"], expected
        ))


def main() -> int:
    binary = build_binary(ROOT)
    build_bin = build_compiler_binary(ROOT)
    tmpdir = Path(tempfile.mkdtemp(prefix="packages-suite-"))
    results: list[tuple[str, bool, str]] = []
    state: dict = {}

    def assert_true(condition, message):
        if not condition:
            raise AssertionError(message)

    def stage_root(tag: str, deps, name: str = "cert_root", version: str = "1.0.0"):
        directory = tmpdir / "cases" / tag
        if directory.exists():
            shutil.rmtree(directory)
        (directory / "src").mkdir(parents=True)
        for source in sorted(ROOT_SRC.iterdir()):
            if source.is_file():
                shutil.copy2(source, directory / "src" / source.name)
        ch = content_hash(directory)
        revision = "rev-%s-%s" % (name.replace("_", "-"), version.replace(".", "-"))
        manifest = make_manifest(name, version, deps, ch, revision)
        (directory / "themis.manifest.json").write_text(
            json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="ascii"
        )
        return directory, manifest

    def pkg_cmd(args):
        return [str(binary), *args]

    def add_package(package_dir: Path, store: Path):
        return run(pkg_cmd(["add", "--package", str(package_dir), "--store", str(store)]), cwd=ROOT)

    def resolve(root_dir: Path, lock_out: Path, store: Path, profile: str, extra=(), root_base: Path | None = None):
        cmd = pkg_cmd([
            "resolve", "--manifest", str(root_dir / "themis.manifest.json"),
            "--lock-out", str(lock_out), "--store", str(store),
            "--profile", profile, "--root-dir", str(root_base or root_dir), *extra,
        ])
        return run(cmd, cwd=ROOT)

    def verify(root_dir: Path, lock_path: Path, store: Path, profile: str, extra=()):
        cmd = pkg_cmd([
            "verify-lock", "--manifest", str(root_dir / "themis.manifest.json"),
            "--lock", str(lock_path), "--store", str(store),
            "--profile", profile, *extra,
        ])
        return run(cmd, cwd=ROOT)

    def module_table(manifest_path: Path, lock_path: Path, target_store: Path, root_dir: Path, profile: str | None = None, extra=()):
        cmd = pkg_cmd([
            "module-table", str(manifest_path), "--lock", str(lock_path),
            "--store", str(target_store), "--root-dir", str(root_dir), "--json",
        ])
        if profile is not None:
            cmd += ["--profile", profile]
        cmd += list(extra)
        return run(cmd, cwd=ROOT)

    def parse_module_output(out: bytes):
        raw = out.strip()
        record = json.loads(raw.decode("utf-8"))
        assert_true(raw == jcs_bytes(record), "module table output is not canonical JCS")
        validate_module_table_record(record)
        return record

    def stage_module_root(tag: str, modules, deps=(), files=None, schema: str = "1.1"):
        directory = tmpdir / "cases" / tag
        if directory.exists():
            shutil.rmtree(directory)
        default_files = {
            "src/main.themis": (
                "module app id \"app.main\" generation 1 aliasing tree_borrows do\n"
                "  export version 1 fn themis_main () -> Int effects none do\n"
                "    ret 0\n"
                "  end\n"
                "end\n"
            ),
            "src/extra.themis": (
                "module extra id \"app.extra\" generation 1 aliasing tree_borrows do\n"
                "end\n"
            ),
        }
        for rel, content in (files if files is not None else default_files).items():
            path = directory / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(content, encoding="ascii")
        ch = content_hash(directory)
        revision = "rev-%s-0-1-0" % tag.replace("_", "-")
        if schema == "1.0":
            manifest = make_manifest("mod_case_root", "0.1.0", list(deps), ch, revision)
        else:
            manifest = make_module_manifest("mod_case_root", "0.1.0", list(deps), ch, revision, modules)
        (directory / "themis.manifest.json").write_text(
            json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="ascii"
        )
        return directory, manifest

    def stage_store_package(tag: str, name: str, version: str, deps, files, modules):
        directory = tmpdir / "cases" / tag
        if directory.exists():
            shutil.rmtree(directory)
        for rel, content in files.items():
            path = directory / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(content, encoding="ascii")
        ch = content_hash(directory)
        revision = "rev-%s-%s" % (name.replace("_", "-"), version.replace(".", "-"))
        manifest = make_module_manifest(name, version, list(deps), ch, revision, modules)
        (directory / "themis.manifest.json").write_text(
            json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="ascii"
        )
        rc, out, err = add_package(directory, store)
        assert_true(rc == 0, "cannot add %s: %s" % (tag, text(err)[:200]))
        return directory, manifest

    def prepare_store() -> Path:
        store = tmpdir / "store"
        for package_dir in sorted(PKG_FIX.iterdir()):
            if not package_dir.is_dir():
                continue
            rc, out, err = add_package(package_dir, store)
            if rc != 0:
                raise SystemExit("FAIL: cannot add fixture %s: %s" % (package_dir.name, text(err)))
        return store

    try:
        store = prepare_store()
        state["store"] = store

        # Base release root: exact pin on lib_c 1.2.0 (also used by yank cases).
        base_dir, base_manifest = stage_root(
            "base_release", [store_dep("lib_c", "=1.2.0", fixture_digest("lib_c_120"))]
        )
        base_lock = base_dir / "themis.lock.json"
        base_resolve = resolve(base_dir, base_lock, store, "release")
        state["base_dir"] = base_dir
        state["base_manifest"] = base_manifest
        state["base_lock"] = base_lock
        state["base_resolve"] = base_resolve

        # MVS max-lower-bound scenario: root depends on pkg_x, pkg_y, pkg_z.
        max_dir, max_manifest = stage_root(
            "mvs_max",
            [
                store_dep("pkg_x", "=1.0.0", fixture_digest("pkg_x_100")),
                store_dep("pkg_y", "=1.0.0", fixture_digest("pkg_y_100")),
                store_dep("pkg_z", "=1.0.0", fixture_digest("pkg_z_100")),
            ],
        )
        max_lock_a = tmpdir / "locks" / "max-a.json"
        max_lock_b = tmpdir / "locks" / "max-b.json"
        (tmpdir / "locks").mkdir(parents=True, exist_ok=True)
        max_resolve_a = resolve(max_dir, max_lock_a, store, "release")
        max_resolve_b = resolve(max_dir, max_lock_b, store, "release")
        state["max_dir"] = max_dir
        state["max_manifest"] = max_manifest
        state["max_lock_a"] = max_lock_a
        state["max_lock_b"] = max_lock_b
        state["max_resolve_a"] = max_resolve_a
        state["max_resolve_b"] = max_resolve_b

        def pinned_versions(lock_path: Path):
            record = json.loads(lock_path.read_text(encoding="utf-8"))
            return {pin["name"]: pin["version"] for pin in record["pins"]}

        def t01():
            rc, out, err = state["max_resolve_a"]
            assert_true(rc == 0, "resolve exit %d; stderr=%s" % (rc, text(err)[:200]))
            assert_true(state["max_lock_a"].exists(), "lock file not written")
            assert_true("resolved 4 pin(s)" in text(out), "stdout %r" % text(out)[:200])
            return "release resolve exit 0, 4 pins"

        def t02():
            assert_true(state["max_resolve_b"][0] == 0, "second resolve failed")
            data_a = state["max_lock_a"].read_bytes()
            data_b = state["max_lock_b"].read_bytes()
            assert_true(data_a == data_b, "lock bytes differ between two resolves")
            return "lock byte-identical across two resolves, sha256=%s" % sha256_hex(data_a)

        def t03():
            record = json.loads(state["max_lock_a"].read_text(encoding="utf-8"))
            resolver = record["resolver"]
            assert_true(set(resolver) == {"identity", "version", "policy", "tie_break"}, "resolver keys %s" % sorted(resolver))
            assert_true(resolver["identity"] == "themis-pkg-resolver", "identity %r" % resolver["identity"])
            assert_true(resolver["version"] == "0.1.0", "version %r" % resolver["version"])
            assert_true(resolver["policy"] == "mvs", "policy %r" % resolver["policy"])
            assert_true(resolver["tie_break"] == TIE_BREAK, "tie_break %r" % resolver["tie_break"])
            return "resolver identity=themis-pkg-resolver version=0.1.0 policy=mvs tie_break fixed"

        def t04():
            data = state["max_lock_a"].read_bytes()
            record = json.loads(data.decode("utf-8"))
            assert_true(jcs_bytes(record) == data, "lock bytes are not canonical JCS form")
            return "lock bytes are canonical"

        def t05():
            record = json.loads(state["max_lock_a"].read_text(encoding="utf-8"))
            manifest = state["max_manifest"]
            root = record["root"]
            assert_true(set(root) == {"name", "version", "manifest_hash"}, "root keys")
            assert_true(root["name"] == manifest["name"], "root name")
            assert_true(root["version"] == manifest["version"], "root version")
            expected = manifest_body_hash(manifest)
            assert_true(root["manifest_hash"] == expected, "root.manifest_hash mismatch")
            assert_true(record["source_revision"] == manifest["source_revision"], "source_revision mismatch")
            assert_true(record["build_profile"] == "release", "build_profile %r" % record["build_profile"])
            return "lock binds manifest body hash %s" % expected["digest"][:16]

        def t06():
            record = json.loads(state["max_lock_a"].read_text(encoding="utf-8"))
            pins = record["pins"]
            names = [pin["name"] for pin in pins]
            assert_true(names == sorted(names) and len(names) == len(set(names)), "pins not sorted ascending")
            assert_true(names == ["lib_c", "pkg_x", "pkg_y", "pkg_z"], "pin names %s" % names)
            for pin in pins:
                assert_true(
                    set(pin) == {"name", "version", "content_hash", "source", "yank_status"},
                    "pin keys %s" % sorted(pin),
                )
                assert_true(SEMVER_RE.match(pin["version"]), "pin version %r" % pin["version"])
                verify_digest(pin["content_hash"], "pin." + pin["name"])
                source = pin["source"]
                assert_true(set(source) == {"kind", "locator"}, "pin source keys")
                assert_true(source["kind"] == "store", "pin source kind")
                assert_true(source["locator"] == "sha-256:" + pin["content_hash"]["digest"], "pin locator != digest")
                assert_true(pin["yank_status"] == "current", "pin yank_status")
            return "pins exact, sorted, store-keyed"

        def t07():
            assert_true(state["max_resolve_a"][0] == 0, "max scenario resolve failed")
            pins = pinned_versions(state["max_lock_a"])
            assert_true(pins.get("lib_c") == "1.2.0", "lib_c pin %r != 1.2.0 (max lower bound)" % pins.get("lib_c"))
            return "max lower bound 1.2.0 selected from available 1.0.0/1.2.0/1.4.0"

        def t08():
            directory, _ = stage_root(
                "mvs_smallest",
                [
                    store_dep("pkg_w1", "=1.0.0", fixture_digest("pkg_w1_100")),
                    store_dep("pkg_w2", "=1.0.0", fixture_digest("pkg_w2_100")),
                ],
            )
            lock = directory / "themis.lock.json"
            rc, out, err = resolve(directory, lock, store, "release")
            assert_true(rc == 0, "resolve exit %d: %s" % (rc, text(err)[:200]))
            pins = pinned_versions(lock)
            assert_true(pins.get("lib_c") == "1.0.0", "lib_c pin %r != 1.0.0" % pins.get("lib_c"))
            return "smallest available 1.0.0 selected from 1.0.0/1.1.0"

        def t09():
            rc, out, err = state["base_resolve"]
            assert_true(rc == 0, "resolve exit %d: %s" % (rc, text(err)[:200]))
            pins = pinned_versions(state["base_lock"])
            assert_true(pins == {"lib_c": "1.2.0"}, "pins %r" % pins)
            return "exact requirement =1.2.0 pinned 1.2.0"

        def t10():
            directory, _ = stage_root(
                "mvs_exact_conflict",
                [
                    store_dep("pkg_e1", "=1.0.0", fixture_digest("pkg_e1_100")),
                    store_dep("pkg_e2", "=1.0.0", fixture_digest("pkg_e2_100")),
                ],
            )
            rc, out, err = resolve(directory, directory / "themis.lock.json", store, "release")
            assert_true(rc == 1, "exit %d != 1" % rc)
            assert_true("PKG-ERR-MVS-CONFLICT" in text(err), "stderr lacks PKG-ERR-MVS-CONFLICT")
            return "distinct exact requirements rejected with PKG-ERR-MVS-CONFLICT"

        def t11():
            directory, _ = stage_root(
                "mvs_zero_major",
                [
                    store_dep("pkg_0x", "=1.0.0", fixture_digest("pkg_0x_100")),
                    store_dep("pkg_0x2", "=1.0.0", fixture_digest("pkg_0x2_100")),
                ],
            )
            lock = directory / "themis.lock.json"
            rc, out, err = resolve(directory, lock, store, "release")
            assert_true(rc == 0, "resolve exit %d: %s" % (rc, text(err)[:200]))
            pins = pinned_versions(lock)
            assert_true(pins.get("lib_c") == "0.2.5", "lib_c pin %r != 0.2.5" % pins.get("lib_c"))
            return "^0.2.0 upper bound rejected 0.3.0 and selected 0.2.5"

        def t12():
            directory, _ = stage_root(
                "mvs_zero_major_conflict",
                [store_dep("lib_c", "^0.2.0", fixture_digest("lib_c_030"))],
            )
            rc, out, err = resolve(directory, directory / "themis.lock.json", store, "release")
            assert_true(rc == 1, "exit %d != 1" % rc)
            assert_true("PKG-ERR-MVS-CONFLICT" in text(err), "stderr lacks PKG-ERR-MVS-CONFLICT")
            return "^0.2.0 with only 0.3.0 available rejected"

        def t13():
            directory, _ = stage_root(
                "mvs_ambiguous",
                [
                    store_dep("pkg_e1", "=1.0.0", fixture_digest("pkg_e1_100")),
                    store_dep("pkg_amb", "=1.0.0", fixture_digest("pkg_amb_100")),
                ],
            )
            rc, out, err = resolve(directory, directory / "themis.lock.json", store, "release")
            assert_true(rc == 1, "exit %d != 1" % rc)
            assert_true("PKG-ERR-AMBIGUOUS-SOURCE" in text(err), "stderr lacks PKG-ERR-AMBIGUOUS-SOURCE")
            return "same name+version with different content_hash rejected"

        def t14():
            rc, out, err = verify(state["max_dir"], state["max_lock_a"], store, "release")
            assert_true(rc == 0, "exit %d; stderr=%s" % (rc, text(err)[:200]))
            assert_true("verify-lock: OK (4 pin(s), profile release)" in text(out), "stdout %r" % text(out))
            return "verify-lock release OK with 4 pins"

        def t15():
            directory = tmpdir / "cases" / "verify_content_mismatch"
            if directory.exists():
                shutil.rmtree(directory)
            shutil.copytree(state["max_dir"], directory)
            lock = state["max_lock_a"]
            content = directory / "src" / "main.ans"
            content.write_text(content.read_text(encoding="ascii") + "// changed\n", encoding="ascii")
            rc, out, err = verify(directory, lock, store, "release")
            assert_true(rc == 1, "exit %d != 1" % rc)
            assert_true("PKG-ERR-HASH-MISMATCH" in text(err), "stderr lacks PKG-ERR-HASH-MISMATCH")
            return "content mutation rejected with PKG-ERR-HASH-MISMATCH"

        def t16():
            bad_store = tmpdir / "store_tampered"
            if bad_store.exists():
                shutil.rmtree(bad_store)
            shutil.copytree(store, bad_store)
            digest = fixture_digest("lib_c_120")
            entry_file = bad_store / "sha-256" / digest[:2] / digest / "content" / "src" / "lib.ans"
            assert_true(entry_file.exists(), "store entry file missing")
            entry_file.write_text(entry_file.read_text(encoding="ascii") + "// tampered\n", encoding="ascii")
            rc, out, err = verify(state["base_dir"], state["base_lock"], bad_store, "release")
            assert_true(rc == 1, "exit %d != 1" % rc)
            assert_true("PKG-ERR-HASH-MISMATCH" in text(err), "stderr lacks PKG-ERR-HASH-MISMATCH")
            return "tampered store entry rejected with PKG-ERR-HASH-MISMATCH"

        def stage_local(tag: str):
            base = tmpdir / "cases" / tag
            if base.exists():
                shutil.rmtree(base)
            root = base / "root"
            (root / "src").mkdir(parents=True)
            for source in sorted(ROOT_SRC.iterdir()):
                if source.is_file():
                    shutil.copy2(source, root / "src" / source.name)
            manifest = make_manifest(
                "cert_root", "1.0.0", [local_dep("lib_c", "^1.0.0", "local_lib")],
                content_hash(root), "rev-cert-root-1-0-0",
            )
            (root / "themis.manifest.json").write_text(
                json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="ascii"
            )
            shutil.copytree(PKG_FIX / "lib_c_100", base / "local_lib")
            return base, root

        def t17():
            base, root = stage_local("resolve_local_mismatch")
            dep_file = base / "local_lib" / "src" / "lib.ans"
            dep_file.write_text(dep_file.read_text(encoding="ascii") + "// drift\n", encoding="ascii")
            lock = tmpdir / "locks" / "local-mismatch.lock.json"
            rc, out, err = resolve(root, lock, store, "development", root_base=base)
            assert_true(rc == 1, "exit %d != 1" % rc)
            assert_true("PKG-ERR-HASH-MISMATCH" in text(err), "stderr lacks PKG-ERR-HASH-MISMATCH")
            return "local_path content drift rejected with PKG-ERR-HASH-MISMATCH"

        def t18():
            base, root = stage_local("release_mutable")
            lock = tmpdir / "locks" / "release-mutable.lock.json"
            rc, out, err = resolve(root, lock, store, "release")
            assert_true(rc == 1, "exit %d != 1" % rc)
            assert_true("PKG-ERR-MUTABLE-DEP" in text(err), "stderr lacks PKG-ERR-MUTABLE-DEP")
            return "release resolve with local_path dependency rejected"

        def t19():
            base, root = stage_local("development_local")
            lock = tmpdir / "locks" / "development-local.lock.json"
            rc, out, err = resolve(root, lock, store, "development", root_base=base)
            assert_true(rc == 0, "exit %d: %s" % (rc, text(err)[:200]))
            record = json.loads(lock.read_text(encoding="utf-8"))
            assert_true(record["build_profile"] == "development", "build_profile")
            pins = {pin["name"]: pin for pin in record["pins"]}
            assert_true(pins["lib_c"]["version"] == "1.0.0", "lib_c version %r" % pins["lib_c"]["version"])
            assert_true(pins["lib_c"]["source"]["kind"] == "local_path", "source kind")
            return "development resolve accepts local_path pin lib_c 1.0.0"

        def t20():
            directory, _ = stage_root(
                "lock_dev_profile",
                [
                    store_dep("pkg_x", "=1.0.0", fixture_digest("pkg_x_100")),
                    store_dep("pkg_y", "=1.0.0", fixture_digest("pkg_y_100")),
                    store_dep("pkg_z", "=1.0.0", fixture_digest("pkg_z_100")),
                ],
            )
            lock = directory / "themis.lock.json"
            rc, out, err = resolve(directory, lock, store, "development")
            assert_true(rc == 0, "development resolve failed: %s" % text(err)[:200])
            record = json.loads(lock.read_text(encoding="utf-8"))
            assert_true(record["build_profile"] == "development", "lock build_profile")
            rc, out, err = verify(directory, lock, store, "release")
            assert_true(rc == 1, "release verify exit %d != 1" % rc)
            assert_true("PKG-ERR-UNPINNED-DEP" in text(err), "stderr lacks PKG-ERR-UNPINNED-DEP")
            return "release build rejects development lock with PKG-ERR-UNPINNED-DEP"

        def t21():
            record = json.loads(state["max_lock_a"].read_text(encoding="utf-8"))
            record["pins"] = [pin for pin in record["pins"] if pin["name"] != "lib_c"]
            lock = tmpdir / "locks" / "lock-unpinned.json"
            lock.write_bytes(jcs_bytes(record))
            rc, out, err = verify(state["max_dir"], lock, store, "release")
            assert_true(rc == 1, "exit %d != 1" % rc)
            assert_true("PKG-ERR-UNPINNED-DEP" in text(err), "stderr lacks PKG-ERR-UNPINNED-DEP")
            return "dependency absent from pins rejected with PKG-ERR-UNPINNED-DEP"

        def t22():
            directory, _ = stage_root(
                "lock_stale",
                [
                    store_dep("pkg_x", "=1.0.0", fixture_digest("pkg_x_100")),
                    store_dep("pkg_y", "=1.0.0", fixture_digest("pkg_y_100")),
                    store_dep("pkg_z", "=1.0.0", fixture_digest("pkg_z_100")),
                ],
            )
            lock = directory / "themis.lock.json"
            rc, out, err = resolve(directory, lock, store, "release")
            assert_true(rc == 0, "resolve failed: %s" % text(err)[:200])
            manifest = json.loads((directory / "themis.manifest.json").read_text(encoding="utf-8"))
            manifest["dependencies"] = [dep for dep in manifest["dependencies"] if dep["name"] != "pkg_z"]
            (directory / "themis.manifest.json").write_text(
                json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="ascii"
            )
            rc, out, err = verify(directory, lock, store, "release")
            assert_true(rc == 1, "exit %d != 1" % rc)
            assert_true("PKG-ERR-LOCK-STALE" in text(err), "stderr lacks PKG-ERR-LOCK-STALE")
            return "changed manifest without lock regeneration rejected with PKG-ERR-LOCK-STALE"

        # Yank scenarios use a copied store with yanks.json.
        yank_store = tmpdir / "store_yank"
        shutil.copytree(store, yank_store)
        yank_index = {
            "schema_version": "1.0",
            "record_kind": "package_yank_index",
            "entries": [
                {
                    "schema_version": "1.0",
                    "record_kind": "package_yank",
                    "name": "lib_c",
                    "version": "1.2.0",
                    "content_hash": load_fixture_manifest("lib_c_120")["content_hash"],
                    "yanked": True,
                    "reason": "quality regression",
                    "source_revision": "rev-yank-0001",
                }
            ],
        }
        (yank_store / "yanks.json").write_text(
            json.dumps(yank_index, indent=2, sort_keys=True) + "\n", encoding="ascii"
        )
        state["yank_store"] = yank_store

        def t23():
            directory, _ = stage_root(
                "yank_exact_new",
                [store_dep("lib_c", "=1.2.0", fixture_digest("lib_c_120"))],
            )
            rc, out, err = resolve(directory, directory / "themis.lock.json", yank_store, "release")
            assert_true(rc == 1, "exit %d != 1" % rc)
            assert_true("PKG-ERR-YANKED-EXACT" in text(err), "stderr lacks PKG-ERR-YANKED-EXACT")
            return "exact requirement on yanked version rejected for a new resolution"

        def t24():
            rc, out, err = verify(state["base_dir"], state["base_lock"], yank_store, "release")
            assert_true(rc == 0, "exit %d; stderr=%s" % (rc, text(err)[:200]))
            assert_true("warning[PKG-WARN-YANKED-PIN]" in text(err), "stderr lacks PKG-WARN-YANKED-PIN")
            assert_true("verify-lock: OK" in text(out), "stdout lacks verify-lock OK")
            return "existing lock pin to yanked version warns and resolves (exit 0)"

        def t25():
            directory = tmpdir / "cases" / "yank_existing_resolve"
            if directory.exists():
                shutil.rmtree(directory)
            shutil.copytree(state["base_dir"], directory)
            lock = directory / "themis.lock.json"
            # Regenerate the lock in place with the yank index present; the existing pin is kept.
            rc, out, err = resolve(directory, lock, yank_store, "release")
            assert_true(rc == 0, "exit %d; stderr=%s" % (rc, text(err)[:200]))
            assert_true("warning[PKG-WARN-YANKED-PIN]" in text(err), "stderr lacks PKG-WARN-YANKED-PIN")
            record = json.loads(lock.read_text(encoding="utf-8"))
            pin = {p["name"]: p for p in record["pins"]}["lib_c"]
            assert_true(pin["yank_status"] == "yanked", "pin yank_status %r" % pin["yank_status"])
            return "resolve with existing lock keeps yanked pin, emits warning, exit 0"

        def t26():
            directory, _ = stage_root(
                "yank_caret",
                [
                    store_dep("pkg_y", "=1.0.0", fixture_digest("pkg_y_100")),
                    store_dep("pkg_z", "=1.0.0", fixture_digest("pkg_z_100")),
                ],
            )
            lock = directory / "themis.lock.json"
            rc, out, err = resolve(directory, lock, yank_store, "release")
            assert_true(rc == 0, "exit %d; stderr=%s" % (rc, text(err)[:200]))
            record = json.loads(lock.read_text(encoding="utf-8"))
            pin = {p["name"]: p for p in record["pins"]}["lib_c"]
            assert_true(pin["version"] == "1.4.0", "caret resolution selected %r instead of 1.4.0" % pin["version"])
            assert_true(pin["yank_status"] == "current", "pin yank_status %r" % pin["yank_status"])
            return "yanked 1.2.0 hidden from new caret resolution; next available 1.4.0 selected"

        def fresh_store(name: str) -> Path:
            directory = tmpdir / name
            if directory.exists():
                shutil.rmtree(directory)
            return directory

        def t27():
            fresh = fresh_store("store_layout")
            package_dir = PKG_FIX / "lib_c_120"
            rc, out, err = add_package(package_dir, fresh)
            assert_true(rc == 0, "add exit %d: %s" % (rc, text(err)[:200]))
            digest = fixture_digest("lib_c_120")
            expected_loc = "stored sha-256:%s at sha-256/%s/%s" % (digest, digest[:2], digest)
            assert_true(expected_loc in text(out), "stdout %r" % text(out))
            entry = fresh / "sha-256" / digest[:2] / digest
            assert_true(entry.is_dir(), "entry directory missing")
            manifest_bytes = (entry / "manifest.json").read_bytes()
            manifest = json.loads(manifest_bytes.decode("utf-8"))
            assert_true(jcs_bytes(manifest) == manifest_bytes, "store manifest.json is not canonical")
            content_file = entry / "content" / "src" / "lib.ans"
            assert_true(content_file.exists(), "store content file missing")
            assert_true(
                content_file.read_bytes() == (package_dir / "src" / "lib.ans").read_bytes(),
                "store content differs from package content",
            )
            assert_true(not (entry / "provenance.json").exists(), "unexpected provenance.json")
            return "entry at sha-256/%s/%s with canonical manifest and content" % (digest[:2], digest[:8])

        def t28():
            fresh = fresh_store("store_idempotent")
            package_dir = PKG_FIX / "lib_c_120"
            rc, out, err = add_package(package_dir, fresh)
            assert_true(rc == 0, "first add failed")
            rc, out, err = add_package(package_dir, fresh)
            assert_true(rc == 0, "second add exit %d: %s" % (rc, text(err)[:200]))
            assert_true(text(out).startswith("unchanged "), "second add stdout %r" % text(out))
            return "identical re-add is an unchanged no-op"

        def t29():
            fresh = fresh_store("store_immutable")
            package_dir = PKG_FIX / "lib_c_120"
            rc, out, err = add_package(package_dir, fresh)
            assert_true(rc == 0, "first add failed")
            digest = fixture_digest("lib_c_120")
            entry_file = fresh / "sha-256" / digest[:2] / digest / "content" / "src" / "lib.ans"
            entry_file.write_text(entry_file.read_text(encoding="ascii") + "// overwrite\n", encoding="ascii")
            rc, out, err = add_package(package_dir, fresh)
            assert_true(rc == 1, "exit %d != 1" % rc)
            assert_true("PKG-ERR-STORE-IMMUTABLE" in text(err), "stderr lacks PKG-ERR-STORE-IMMUTABLE")
            return "overwrite attempt on existing store entry rejected"

        # Provenance records on the resolved base release package.
        base_dir = state["base_dir"]
        prov1 = tmpdir / "prov1.json"
        prov2 = tmpdir / "prov2.json"
        prov_cmd = pkg_cmd([
            "build-provenance", "--package", str(base_dir), "--out", str(prov1),
            "--build-id", "PKG-BUILD-QA-01", "--profile", "release",
            "--source-date-epoch", "1700000000", "--artifact", "src/main.ans",
        ])
        prov_run1 = run(prov_cmd, cwd=ROOT)
        state["prov1"] = prov1
        state["prov_run1"] = prov_run1

        def prov_record():
            assert_true(state["prov_run1"][0] == 0, "build-provenance exit %d: %s" % (
                state["prov_run1"][0], text(state["prov_run1"][2])[:200]
            ))
            return json.loads(state["prov1"].read_text(encoding="utf-8"))

        def t30():
            record = prov_record()
            expected_keys = {
                "schema_version", "record_kind", "build_id", "build_profile", "builder",
                "recipe", "toolchain", "inputs", "outputs", "target",
                "source_date_epoch", "recorded_at", "reproducible", "attestation",
            }
            assert_true(set(record) == expected_keys, "provenance keys %s" % sorted(record))
            assert_true(record["schema_version"] == "1.0", "schema_version")
            assert_true(record["record_kind"] == "package_build_provenance", "record_kind")
            assert_true(record["build_id"] == "PKG-BUILD-QA-01", "build_id")
            assert_true(record["build_profile"] == "release", "build_profile")
            builder = record["builder"]
            assert_true(set(builder) == {"name", "version"}, "builder keys")
            assert_true(builder["name"] == "themis-pkg" and builder["version"], "builder identity")
            recipe = record["recipe"]
            assert_true(set(recipe) == {"recipe_id", "recipe_version", "commands"}, "recipe keys")
            assert_true(recipe["recipe_id"] and recipe["recipe_version"], "recipe ids")
            assert_true(isinstance(recipe["commands"], list) and len(recipe["commands"]) > 0, "recipe commands")
            assert_true(all(isinstance(c, str) and c and not c.startswith("/") for c in recipe["commands"]), "command form")
            toolchain = record["toolchain"]
            assert_true(set(toolchain) == {"llvm_pin", "llvm_build", "seed_compiler", "host", "target_profile"}, "toolchain keys")
            assert_true(toolchain["llvm_pin"] == "21.0.0", "llvm_pin %r" % toolchain["llvm_pin"])
            assert_true(toolchain["llvm_build"] == "clang-2100.5.3.3", "llvm_build %r" % toolchain["llvm_build"])
            seed = toolchain["seed_compiler"]
            assert_true(set(seed) == {"identity", "version", "minimum_version"}, "seed keys")
            assert_true(seed["identity"] == "rustc", "seed identity %r" % seed["identity"])
            assert_true(seed["version"].startswith("1.101.0"), "seed version %r" % seed["version"])
            assert_true(seed["minimum_version"] == "1.101.0", "seed minimum %r" % seed["minimum_version"])
            host = toolchain["host"]
            assert_true(set(host) == {"os", "os_version", "architecture", "host_toolchain"}, "host keys")
            assert_true(host["os"] == "macOS", "host os %r" % host["os"])
            assert_true(host["architecture"] == "arm64", "host arch %r" % host["architecture"])
            assert_true(host["os_version"], "host os_version")
            assert_true("Apple clang 21.0.0" in host["host_toolchain"], "host toolchain")
            target_profile = toolchain["target_profile"]
            assert_true(target_profile["triple"] == TARGET["triple"], "target_profile triple")
            assert_true(target_profile["abi_profile_version"] == "0.0.1", "target_profile abi")
            assert_true(set(record["inputs"]) == {"manifest_hash", "lock_hash", "source_revision", "input_artifacts"}, "inputs keys")
            assert_true(set(record["outputs"]) == {"content_hash", "artifacts"}, "outputs keys")
            assert_true(record["target"] == {"triple": TARGET["triple"], "abi_profile_version": "0.0.1"}, "target")
            assert_true(record["source_date_epoch"] == 1700000000, "source_date_epoch %r" % record["source_date_epoch"])
            assert_true(record["recorded_at"] is None, "recorded_at %r" % record["recorded_at"])
            assert_true(record["reproducible"] is True, "reproducible")
            assert_true(record["attestation"] is None, "attestation")
            return "builder, recipe, clang 21.0.0, seed compiler, inputs/outputs, epoch all present"

        def t31():
            record = prov_record()
            manifest = state["base_manifest"]
            inputs = record["inputs"]
            assert_true(inputs["manifest_hash"] == manifest_body_hash(manifest), "manifest_hash binding")
            lock_bytes = state["base_lock"].read_bytes()
            assert_true(inputs["lock_hash"] == digest_of_bytes(lock_bytes), "lock_hash binding")
            assert_true(inputs["source_revision"] == manifest["source_revision"], "source_revision binding")
            input_artifacts = inputs["input_artifacts"]
            paths = [entry["path"] for entry in input_artifacts]
            assert_true(paths == sorted(paths) and len(paths) == len(set(paths)), "input_artifacts not sorted")
            by_path = {entry["path"]: entry for entry in input_artifacts}
            assert_true("themis.lock.json" in by_path, "input_artifacts lacks lock")
            assert_true(by_path["themis.lock.json"]["digest"] == inputs["lock_hash"], "lock artifact digest")
            main_digest = digest_of_bytes((base_dir / "src" / "main.ans").read_bytes())
            assert_true(by_path["src/main.ans"]["digest"] == main_digest, "source artifact digest")
            outputs = record["outputs"]
            assert_true(outputs["content_hash"] == manifest["content_hash"], "outputs.content_hash binding")
            out_paths = [entry["path"] for entry in outputs["artifacts"]]
            assert_true(out_paths == sorted(out_paths) and len(out_paths) == len(set(out_paths)), "outputs.artifacts not sorted")
            out_by_path = {entry["path"]: entry for entry in outputs["artifacts"]}
            assert_true(out_by_path["src/main.ans"]["digest"] == main_digest, "output artifact digest")
            return "provenance binds manifest, lock, inputs and output content hash"

        def t32():
            prov_record()
            prov_cmd2 = pkg_cmd([
                "build-provenance", "--package", str(base_dir), "--out", str(prov2),
                "--build-id", "PKG-BUILD-QA-01", "--profile", "release",
                "--source-date-epoch", "1700000000", "--artifact", "src/main.ans",
            ])
            rc, out, err = run(prov_cmd2, cwd=ROOT)
            assert_true(rc == 0, "second build-provenance failed: %s" % text(err)[:200])
            data1 = state["prov1"].read_bytes()
            data2 = prov2.read_bytes()
            assert_true(data1 == data2, "provenance bytes differ between identical runs")
            return "provenance byte-identical across two runs, sha256=%s" % sha256_hex(data1)

        def t33():
            record = prov_record()
            walk_check_digest_records(record, "provenance")
            assert_true(
                isinstance(record["inputs"]["manifest_hash"], dict)
                and isinstance(record["inputs"]["lock_hash"], dict)
                and isinstance(record["outputs"]["content_hash"], dict),
                "hash fields must be digest records, not bare strings",
            )
            return "all digest records are 3-member objects; no bare digest strings"

        def t34():
            directory = tmpdir / "cases" / "bare_digest_manifest"
            if directory.exists():
                shutil.rmtree(directory)
            shutil.copytree(state["base_dir"], directory)
            manifest_path = directory / "themis.manifest.json"
            manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
            manifest["content_hash"] = manifest["content_hash"]["digest"]
            manifest_path.write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="ascii")
            rc, out, err = verify(directory, directory / "themis.lock.json", store, "release")
            assert_true(rc == 1, "exit %d != 1" % rc)
            assert_true("PKG-ERR-BARE-DIGEST" in text(err), "stderr lacks PKG-ERR-BARE-DIGEST")
            return "bare digest in manifest content_hash rejected"

        def t35():
            directory = tmpdir / "cases" / "bare_digest_lock"
            if directory.exists():
                shutil.rmtree(directory)
            shutil.copytree(state["base_dir"], directory)
            lock_path = directory / "themis.lock.json"
            lock = json.loads(lock_path.read_text(encoding="utf-8"))
            lock["root"]["manifest_hash"] = lock["root"]["manifest_hash"]["digest"]
            lock_path.write_bytes(jcs_bytes(lock))
            rc, out, err = verify(directory, lock_path, store, "release")
            assert_true(rc == 1, "exit %d != 1" % rc)
            assert_true("PKG-ERR-BARE-DIGEST" in text(err), "stderr lacks PKG-ERR-BARE-DIGEST")
            return "bare digest in lock root.manifest_hash rejected"

        # Reproducibility report.
        repro1 = tmpdir / "repro1.json"
        repro2 = tmpdir / "repro2.json"
        repro_cmd = pkg_cmd([
            "repro", "--package", str(base_dir), "--out", str(repro1),
            "--report-id", "PKG-REPRO-QA-01", "--profile", "release",
            "--source-date-epoch", "1700000000",
        ])
        repro_run1 = run(repro_cmd, cwd=ROOT)
        state["repro1"] = repro1
        state["repro_run1"] = repro_run1

        def repro_report():
            assert_true(state["repro_run1"][0] == 0, "repro exit %d: %s" % (
                state["repro_run1"][0], text(state["repro_run1"][2])[:200]
            ))
            return json.loads(state["repro1"].read_text(encoding="utf-8"))

        def t36():
            report = repro_report()
            assert_true("result identical" in text(state["repro_run1"][1]), "stdout lacks result identical")
            builds = report["builds"]
            assert_true(len(builds) == 2, "builds count %d" % len(builds))
            assert_true(builds[0]["content_hash"] == builds[1]["content_hash"], "build content hashes differ")
            assert_true(builds[0]["content_hash"] == state["base_manifest"]["content_hash"], "content hash != manifest")
            assert_true(report["result"] == "identical", "report result %r" % report["result"])
            return "two builds equal content_hash %s" % builds[0]["content_hash"]["digest"][:16]

        def t37():
            report = repro_report()
            expected_keys = {
                "schema_version", "record_kind", "report_id", "manifest_hash", "lock_hash",
                "source_date_epoch", "build_profile", "builds", "rule", "result",
            }
            assert_true(set(report) == expected_keys, "report keys %s" % sorted(report))
            assert_true(report["schema_version"] == "1.0", "schema_version")
            assert_true(report["record_kind"] == "reproducibility_report", "record_kind")
            assert_true(REPORT_ID_RE.match(report["report_id"]), "report_id %r" % report["report_id"])
            assert_true(report["manifest_hash"] == manifest_body_hash(state["base_manifest"]), "manifest_hash")
            assert_true(report["lock_hash"] == digest_of_bytes(state["base_lock"].read_bytes()), "lock_hash")
            assert_true(report["source_date_epoch"] == 1700000000, "source_date_epoch %r" % report["source_date_epoch"])
            assert_true(report["build_profile"] == "release", "build_profile")
            assert_true(report["rule"] == "identical-inputs-equal-content-hash", "rule %r" % report["rule"])
            assert_true(report["result"] == "identical", "result")
            for build in report["builds"]:
                assert_true(
                    set(build) == {
                        "build_id", "builder_identity", "builder_version",
                        "content_hash", "provenance_hash",
                    },
                    "build keys %s" % sorted(build),
                )
                assert_true(BUILD_ID_RE.match(build["build_id"]), "build_id %r" % build["build_id"])
                assert_true(build["builder_identity"] and build["builder_version"], "builder fields")
                verify_digest(build["content_hash"], "build.content_hash")
                verify_digest(build["provenance_hash"], "build.provenance_hash")
            return "reproducibility report fields valid and bound to manifest/lock"

        def t38():
            repro_report()
            repro_cmd2 = pkg_cmd([
                "repro", "--package", str(base_dir), "--out", str(repro2),
                "--report-id", "PKG-REPRO-QA-01", "--profile", "release",
                "--source-date-epoch", "1700000000",
            ])
            rc, out, err = run(repro_cmd2, cwd=ROOT)
            assert_true(rc == 0, "second repro failed: %s" % text(err)[:200])
            data1 = state["repro1"].read_bytes()
            data2 = repro2.read_bytes()
            assert_true(data1 == data2, "repro report bytes differ between identical runs")
            return "repro report byte-identical across two runs, sha256=%s" % sha256_hex(data1)

        def t39():
            path = EXAMPLE_EVIDENCE / "reproducibility-report.json"
            report = json.loads(path.read_text(encoding="utf-8"))
            expected_keys = {
                "schema_version", "record_kind", "report_id", "manifest_hash", "lock_hash",
                "source_date_epoch", "build_profile", "builds", "rule", "result",
            }
            assert_true(set(report) == expected_keys, "seed report keys %s" % sorted(report))
            assert_true(report["result"] == "identical", "seed result %r" % report["result"])
            assert_true(report["rule"] == "identical-inputs-equal-content-hash", "seed rule")
            assert_true(len(report["builds"]) == 2, "seed builds count")
            hashes = [build["content_hash"] for build in report["builds"]]
            for hash_record in hashes:
                verify_digest(hash_record, "seed.build.content_hash")
            assert_true(hashes[0] == hashes[1], "seed builds content_hash differ")
            verify_digest(report["manifest_hash"], "seed.manifest_hash")
            verify_digest(report["lock_hash"], "seed.lock_hash")
            return "example-evidence reproducibility report identical with equal content hash"

        def t40():
            lock_path = EXAMPLE_PACKAGE / "themis.lock.json"
            data = lock_path.read_bytes()
            record = json.loads(data.decode("utf-8"))
            assert_true(jcs_bytes(record) == data, "seed lock bytes are not canonical")
            resolver = record["resolver"]
            assert_true(resolver["policy"] == "mvs", "seed resolver policy")
            assert_true(resolver["tie_break"] == TIE_BREAK, "seed tie_break")
            assert_true(resolver["identity"] and resolver["version"], "seed resolver identity/version")
            names = [pin["name"] for pin in record["pins"]]
            assert_true(names == sorted(names), "seed pins not sorted")
            assert_true(record["build_profile"] == "release", "seed lock build_profile")
            manifest = json.loads((EXAMPLE_PACKAGE / "themis.manifest.json").read_text(encoding="utf-8"))
            assert_true(record["root"]["manifest_hash"] == manifest_body_hash(manifest), "seed lock root manifest hash")
            assert_true(record["source_revision"] == manifest["source_revision"], "seed source_revision")
            return "example-package lock canonical, resolver echo and root binding valid"

        def t41():
            manifest = json.loads((EXAMPLE_PACKAGE / "themis.manifest.json").read_text(encoding="utf-8"))
            recomputed = content_hash(EXAMPLE_PACKAGE)
            assert_true(manifest["content_hash"] == recomputed, "seed package content_hash != recomputed")
            return "seed package content hash recomputed %s" % recomputed["digest"][:16]

        def t42():
            base = tmpdir / "cases" / "module_single"
            if base.exists():
                shutil.rmtree(base)
            shutil.copytree(MOD_FIX / "single", base)
            lock = base / "themis.lock.json"
            rc, out, err = resolve(base, lock, store, "release")
            assert_true(rc == 0, "resolve exit %d: %s" % (rc, text(err)[:200]))
            rc, out, err = module_table(base / "themis.manifest.json", lock, store, base)
            assert_true(rc == 0, "module-table exit %d: %s" % (rc, text(err)[:300]))
            record = parse_module_output(out)
            state["module_single_base"] = base
            state["module_single_stdout"] = out
            state["module_single_record"] = record
            ids = [module["module_id"] for module in record["modules"]]
            assert_true(ids == ["app.alpha", "app.main"], "module ids %s" % ids)
            manifest = json.loads((base / "themis.manifest.json").read_text(encoding="utf-8"))
            assert_true(record["root"] == {
                "name": "mod_app",
                "version": "0.1.0",
                "manifest_hash": manifest_body_hash(manifest),
                "content_hash": manifest["content_hash"],
            }, "root record %s" % record["root"])
            assert_true(record["lock_hash"] == digest_of_bytes(lock.read_bytes()), "lock_hash binding")
            main = {module["module_id"]: module for module in record["modules"]}["app.main"]
            assert_true(main["package"] == "mod_app", "package")
            assert_true(main["version"] == "0.1.0", "version")
            assert_true(main["content_hash"] == manifest["content_hash"], "content hash")
            assert_true(main["source_kind"] == "local_path", "source kind")
            assert_true(main["source_locator"] == ".", "root source locator")
            assert_true(main["path"] == "src/main.themis", "package-relative path")
            assert_true(main["resolved_path"] == str(base / "src" / "main.themis"), "resolved path %r" % main["resolved_path"])
            return "single package modules %s with table_hash %s" % (",".join(ids), record["table_hash"]["digest"][:16])

        def t43():
            base = state["module_single_base"]
            lock = base / "themis.lock.json"
            rc, out, err = module_table(base / "themis.manifest.json", lock, store, base)
            assert_true(rc == 0, "second module-table exit %d: %s" % (rc, text(err)[:200]))
            assert_true(out == state["module_single_stdout"], "module table bytes differ between runs")
            record = state["module_single_record"]
            other = tmpdir / "cases" / "module_single_copy"
            if other.exists():
                shutil.rmtree(other)
            shutil.copytree(MOD_FIX / "single", other)
            other_lock = other / "themis.lock.json"
            rc, out, err = resolve(other, other_lock, store, "release")
            assert_true(rc == 0, "copy resolve exit %d: %s" % (rc, text(err)[:200]))
            rc, out, err = module_table(other / "themis.manifest.json", other_lock, store, other)
            assert_true(rc == 0, "copy module-table exit %d: %s" % (rc, text(err)[:300]))
            other_record = parse_module_output(out)
            assert_true(other_record["table_hash"] == record["table_hash"], "table hash is not portable")
            assert_true(
                other_record["modules"][0]["resolved_path"] != record["modules"][0]["resolved_path"],
                "resolved paths should differ across roots",
            )
            assert_true(out != state["module_single_stdout"], "resolved path should make bytes differ")
            projections = []
            for item in (record, other_record):
                projection = copy.deepcopy(item)
                projection.pop("table_hash")
                for module in projection["modules"]:
                    module.pop("resolved_path")
                projections.append(jcs_bytes(projection))
            assert_true(projections[0] == projections[1], "portable projection differs")
            return "table bytes deterministic; digest %s portable across roots" % record["table_hash"]["digest"][:16]

        def t44():
            base = tmpdir / "cases" / "module_mvs"
            if base.exists():
                shutil.rmtree(base)
            shutil.copytree(MOD_FIX / "mvs_root", base)
            lock = base / "themis.lock.json"
            rc, out, err = resolve(base, lock, store, "release")
            assert_true(rc == 0, "resolve exit %d: %s" % (rc, text(err)[:300]))
            pins = pinned_versions(lock)
            expected_pins = {"mod_alpha": "1.0.0", "mod_core": "1.0.0", "mod_lib": "1.2.0"}
            assert_true(pins == expected_pins, "pins %r != %r" % (pins, expected_pins))
            rc, out, err = module_table(base / "themis.manifest.json", lock, store, base)
            assert_true(rc == 0, "module-table exit %d: %s" % (rc, text(err)[:300]))
            record = parse_module_output(out)
            state["module_mvs_base"] = base
            state["module_mvs_lock"] = lock
            ids = [module["module_id"] for module in record["modules"]]
            expected_ids = ["mvs.app", "mvs.util", "pkg.mod.alpha", "pkg.mod.core", "pkg.mod.lib"]
            assert_true(ids == expected_ids, "module ids %s" % ids)
            by_id = {module["module_id"]: module for module in record["modules"]}
            lib = by_id["pkg.mod.lib"]
            lib_digest = fixture_digest("mod_lib_120")
            assert_true(lib["version"] == "1.2.0", "mod_lib version %r" % lib["version"])
            assert_true(lib["content_hash"] == load_fixture_manifest("mod_lib_120")["content_hash"], "mod_lib hash")
            assert_true(lib["source_kind"] == "store", "mod_lib source kind")
            assert_true(lib["source_locator"] == "sha-256:" + lib_digest, "mod_lib locator")
            suffix = "sha-256/%s/%s/content/src/lib.themis" % (lib_digest[:2], lib_digest)
            assert_true(lib["resolved_path"].endswith(suffix), "mod_lib resolved path %r" % lib["resolved_path"])
            assert_true(by_id["pkg.mod.core"]["content_hash"] == load_fixture_manifest("mod_core_100")["content_hash"], "mod_core hash")
            assert_true(by_id["pkg.mod.alpha"]["content_hash"] == load_fixture_manifest("mod_alpha_100")["content_hash"], "mod_alpha hash")
            return "MVS pins %s -> modules %s (lib 1.2.0)" % (pins, ",".join(ids))

        def t45():
            directory, _ = stage_module_root(
                "module_duplicate",
                [("dup.app", "src/main.themis")],
                deps=[
                    store_dep("mod_core", "=1.0.0", fixture_digest("mod_core_100")),
                    store_dep("mod_dup", "=1.0.0", fixture_digest("mod_dup_100")),
                ],
            )
            lock = directory / "themis.lock.json"
            rc, out, err = resolve(directory, lock, store, "release")
            assert_true(rc == 0, "resolve exit %d: %s" % (rc, text(err)[:200]))
            rc, out, err = module_table(directory / "themis.manifest.json", lock, store, directory)
            assert_true(rc == 1, "module-table exit %d != 1" % rc)
            stderr = text(err)
            assert_true("PKG-ERR-MODULE-DUPLICATE" in stderr, "stderr %r" % stderr[:300])
            assert_true("pkg.mod.core" in stderr and "mod_core" in stderr and "mod_dup" in stderr, "stderr %r" % stderr[:400])
            return "duplicate module ID across mod_core and mod_dup rejected"

        def t46():
            directory, _ = stage_module_root(
                "module_invalid_path", [("app.main", "../escape.themis")]
            )
            rc, out, err = module_table(directory / "themis.manifest.json", directory / "themis.lock.json", store, directory)
            assert_true(rc == 1, "module-table exit %d != 1" % rc)
            stderr = text(err)
            assert_true("PKG-ERR-PATH-ABSOLUTE" in stderr, "stderr %r" % stderr[:300])
            assert_true("../escape.themis" in stderr, "stderr %r" % stderr[:300])
            absolute, _ = stage_module_root(
                "module_absolute_path", [("app.main", "/tmp/escape.themis")]
            )
            rc, out, err = module_table(absolute / "themis.manifest.json", absolute / "themis.lock.json", store, absolute)
            assert_true(rc == 1, "absolute path exit %d != 1" % rc)
            assert_true("PKG-ERR-PATH-ABSOLUTE" in text(err), "stderr %r" % text(err)[:300])
            return "parent escape and absolute module paths rejected with PKG-ERR-PATH-ABSOLUTE"

        def t47():
            directory, _ = stage_module_root(
                "module_missing_file", [("app.main", "src/missing.themis")]
            )
            lock = directory / "themis.lock.json"
            rc, out, err = resolve(directory, lock, store, "release")
            assert_true(rc == 0, "resolve exit %d: %s" % (rc, text(err)[:200]))
            rc, out, err = module_table(directory / "themis.manifest.json", lock, store, directory)
            assert_true(rc == 1, "module-table exit %d != 1" % rc)
            stderr = text(err)
            assert_true("PKG-ERR-MODULE-MISSING" in stderr, "stderr %r" % stderr[:300])
            assert_true("src/missing.themis" in stderr and "app.main" in stderr, "stderr %r" % stderr[:400])
            return "listed but absent module file rejected with PKG-ERR-MODULE-MISSING"

        def t48():
            directory, _ = stage_module_root("module_no_listing", None)
            manifest = json.loads((directory / "themis.manifest.json").read_text(encoding="utf-8"))
            assert_true(manifest["schema_version"] == "1.1" and "modules" not in manifest, "fixture shape")
            lock = directory / "themis.lock.json"
            rc, out, err = resolve(directory, lock, store, "release")
            assert_true(rc == 0, "resolve exit %d: %s" % (rc, text(err)[:200]))
            rc, out, err = module_table(directory / "themis.manifest.json", lock, store, directory)
            assert_true(rc == 1, "module-table exit %d != 1" % rc)
            stderr = text(err)
            assert_true("PKG-ERR-MODULE-MISSING" in stderr, "stderr %r" % stderr[:300])
            assert_true("modules" in stderr and "mod_case_root" in stderr, "stderr %r" % stderr[:400])
            return "module-aware root without a modules listing rejected with PKG-ERR-MODULE-MISSING"

        def t49():
            directory, _ = stage_module_root("module_old_manifest", None, schema="1.0")
            manifest = json.loads((directory / "themis.manifest.json").read_text(encoding="utf-8"))
            assert_true(manifest["schema_version"] == "1.0", "fixture shape")
            lock = directory / "themis.lock.json"
            rc, out, err = resolve(directory, lock, store, "release")
            assert_true(rc == 0, "resolve exit %d: %s" % (rc, text(err)[:200]))
            rc, out, err = module_table(directory / "themis.manifest.json", lock, store, directory)
            assert_true(rc == 1, "module-table exit %d != 1" % rc)
            assert_true("PKG-ERR-MODULE-MISSING" in text(err), "stderr %r" % text(err)[:300])
            return "schema 1.0 manifest remains resolvable but is not module-aware"

        def t50():
            _, data_manifest = stage_store_package(
                "module_data_only", "data_only", "1.0.0", [],
                {"data/blob.txt": "data\n"}, [],
            )
            data_digest = data_manifest["content_hash"]["digest"]
            directory, _ = stage_module_root(
                "module_data_root", [("dataonly.app", "src/main.themis")],
                deps=[store_dep("data_only", "=1.0.0", data_digest)],
            )
            lock = directory / "themis.lock.json"
            rc, out, err = resolve(directory, lock, store, "release")
            assert_true(rc == 0, "resolve exit %d: %s" % (rc, text(err)[:200]))
            rc, out, err = module_table(directory / "themis.manifest.json", lock, store, directory)
            assert_true(rc == 0, "module-table exit %d: %s" % (rc, text(err)[:300]))
            record = parse_module_output(out)
            ids = [module["module_id"] for module in record["modules"]]
            assert_true(ids == ["dataonly.app"], "module ids %s" % ids)
            pins = pinned_versions(lock)
            assert_true(pins.get("data_only") == "1.0.0", "data_only pin %r" % pins)
            return "data-only package with modules: [] accepted; table lists only dataonly.app"

        def t51():
            base = state["module_mvs_base"]
            lock = state["module_mvs_lock"]
            tampered = tmpdir / "store_module_tampered"
            if tampered.exists():
                shutil.rmtree(tampered)
            shutil.copytree(store, tampered)
            digest = fixture_digest("mod_lib_120")
            entry_file = tampered / "sha-256" / digest[:2] / digest / "content" / "src" / "lib.themis"
            assert_true(entry_file.exists(), "store module file missing")
            entry_file.write_text(entry_file.read_text(encoding="ascii") + "// tampered\n", encoding="ascii")
            rc, out, err = module_table(base / "themis.manifest.json", lock, tampered, base)
            assert_true(rc == 1, "tampered module-table exit %d != 1" % rc)
            stderr = text(err)
            assert_true("PKG-ERR-HASH-MISMATCH" in stderr, "stderr %r" % stderr[:300])
            missing = tmpdir / "store_module_missing"
            if missing.exists():
                shutil.rmtree(missing)
            shutil.copytree(store, missing)
            core_digest = fixture_digest("mod_core_100")
            shutil.rmtree(missing / "sha-256" / core_digest[:2] / core_digest)
            rc, out, err = module_table(base / "themis.manifest.json", lock, missing, base)
            assert_true(rc == 1, "missing entry module-table exit %d != 1" % rc)
            stderr = text(err)
            assert_true("PKG-ERR-HASH-MISMATCH" in stderr, "stderr %r" % stderr[:300])
            assert_true("store entry missing" in stderr, "stderr %r" % stderr[:300])
            return "tampered store module content and missing store entry rejected with PKG-ERR-HASH-MISMATCH"

        def t52():
            base = tmpdir / "cases" / "module_local"
            if base.exists():
                shutil.rmtree(base)
            base.mkdir(parents=True)
            shutil.copytree(MOD_FIX / "local_root", base / "root")
            shutil.copytree(PKG_FIX / "mod_lib_100", base / "local_lib")
            lock = base / "root" / "themis.lock.json"
            rc, out, err = resolve(base / "root", lock, store, "development", root_base=base)
            assert_true(rc == 0, "resolve exit %d: %s" % (rc, text(err)[:300]))
            lock_record = json.loads(lock.read_text(encoding="utf-8"))
            pins = {pin["name"]: pin for pin in lock_record["pins"]}
            assert_true(set(pins) == {"mod_core", "mod_lib"}, "local pins %s" % sorted(pins))
            assert_true(pins["mod_lib"]["source"]["kind"] == "local_path", "local pin source")
            assert_true(pins["mod_core"]["source"]["kind"] == "store", "transitive store pin source")
            rc, out, err = module_table(base / "root" / "themis.manifest.json", lock, store, base)
            assert_true(rc == 0, "module-table exit %d: %s" % (rc, text(err)[:300]))
            record = parse_module_output(out)
            assert_true(record["build_profile"] == "development", "profile inferred from lock")
            ids = [module["module_id"] for module in record["modules"]]
            assert_true(ids == ["dev.app", "pkg.mod.core", "pkg.mod.lib"], "module ids %s" % ids)
            by_id = {module["module_id"]: module for module in record["modules"]}
            assert_true(by_id["dev.app"]["resolved_path"] == str(base / "root" / "src" / "app.themis"), "root resolved path")
            assert_true(by_id["pkg.mod.lib"]["source_kind"] == "local_path", "local source kind")
            assert_true(by_id["pkg.mod.lib"]["source_locator"] == "local_lib", "local locator")
            assert_true(by_id["pkg.mod.lib"]["resolved_path"] == str(base / "local_lib" / "src" / "lib.themis"), "local resolved path")
            assert_true(by_id["pkg.mod.core"]["source_kind"] == "store", "transitive core source kind")
            lib_file = base / "local_lib" / "src" / "lib.themis"
            original = lib_file.read_bytes()
            lib_file.write_bytes(original + b"// drift\n")
            rc, out, err = module_table(base / "root" / "themis.manifest.json", lock, store, base)
            assert_true(rc == 1, "drift module-table exit %d != 1" % rc)
            assert_true("PKG-ERR-HASH-MISMATCH" in text(err), "stderr %r" % text(err)[:300])
            lib_file.write_bytes(original)
            shutil.rmtree(base / "local_lib")
            rc, out, err = module_table(base / "root" / "themis.manifest.json", lock, store, base)
            assert_true(rc == 1, "missing local module-table exit %d != 1" % rc)
            stderr = text(err)
            assert_true("PKG-ERR-PACKAGE-MISSING" in stderr, "stderr %r" % stderr[:300])
            assert_true("local_lib" in stderr, "stderr %r" % stderr[:300])
            return "local_path development table resolves dev.app+pkg.mod.core+pkg.mod.lib; drift and missing package fail closed"

        def t53():
            source = state["module_single_base"]
            base = tmpdir / "cases" / "module_stale_lock"
            if base.exists():
                shutil.rmtree(base)
            shutil.copytree(source, base)
            lock = base / "themis.lock.json"
            manifest_path = base / "themis.manifest.json"
            manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
            manifest["source_revision"] = "rev-stale-lock"
            manifest_path.write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="ascii")
            rc, out, err = module_table(manifest_path, lock, store, base)
            assert_true(rc == 1, "stale module-table exit %d != 1" % rc)
            assert_true("PKG-ERR-LOCK-STALE" in text(err), "stderr %r" % text(err)[:300])
            return "module-table rejects a manifest change without lock regeneration with PKG-ERR-LOCK-STALE"

        def t54():
            base = state["module_single_base"]
            lock = base / "themis.lock.json"
            out_path = tmpdir / "module_table_out.json"
            cmd = [
                "module-table", "--manifest", str(base / "themis.manifest.json"),
                "--lock", str(lock), "--store", str(store),
                "--root-dir", str(base), "--json", "--out", str(out_path),
            ]
            rc, out, err = run(pkg_cmd(cmd), cwd=ROOT)
            assert_true(rc == 0, "module-table --out exit %d: %s" % (rc, text(err)[:300]))
            written = out_path.read_bytes()
            record = json.loads(written.decode("utf-8"))
            validate_module_table_record(record)
            assert_true(written == jcs_bytes(record), "written record is not canonical")
            assert_true(not written.endswith(b"\n"), "written record must not have a trailing newline")
            assert_true(out.strip() == written, "stdout JSON differs from --out file")
            human_cmd = [
                "module-table", str(base / "themis.manifest.json"),
                "--lock", str(lock), "--store", str(store), "--root-dir", str(base),
            ]
            rc, out, err = run(pkg_cmd(human_cmd), cwd=ROOT)
            assert_true(rc == 0, "human module-table exit %d: %s" % (rc, text(err)[:300]))
            human = text(out)
            assert_true("table_hash" in human and "app.main" in human, "human output %r" % human[:300])
            assert_true("schema themis.package_module_table.v1" in human, "schema line %r" % human[:200])
            return "--out writes canonical record without newline; stdout JSON equals file; human projection works"

        def t55():
            base = tmpdir / "cases" / "spec_module_package"
            if base.exists():
                shutil.rmtree(base)
            shutil.copytree(EXAMPLE_MODULE_PACKAGE, base)
            lock = base / "themis.lock.json"
            tracked_lock = (EXAMPLE_MODULE_PACKAGE / "themis.lock.json").read_bytes()
            rc, out, err = resolve(base, lock, store, "release")
            assert_true(rc == 0, "resolve exit %d: %s" % (rc, text(err)[:200]))
            assert_true(lock.read_bytes() == tracked_lock, "generated module seed lock differs from tracked lock")
            table_out = tmpdir / "spec_module_table.json"
            cmd = pkg_cmd([
                "module-table", "themis.manifest.json", "--lock", "themis.lock.json",
                "--store", str(store), "--root-dir", ".", "--json",
                "--out", str(table_out),
            ])
            rc, out, err = run(cmd, cwd=base)
            assert_true(rc == 0, "module-table exit %d: %s" % (rc, text(err)[:300]))
            tracked_table = EXAMPLE_MODULE_TABLE.read_bytes()
            written = table_out.read_bytes()
            assert_true(written == tracked_table, "generated module table differs from tracked seed table")
            assert_true(out.strip() == tracked_table, "stdout JSON differs from tracked seed table")
            record = parse_module_output(out)
            manifest = json.loads((base / "themis.manifest.json").read_text(encoding="utf-8"))
            assert_true(manifest["schema_version"] == "1.1", "seed manifest schema_version")
            module_ids = [entry["id"] for entry in manifest["modules"]]
            assert_true(module_ids == ["demo_mod.alpha", "demo_mod.main"], "seed module ids %s" % module_ids)
            assert_true(record["root"] == {
                "name": manifest["name"],
                "version": manifest["version"],
                "manifest_hash": manifest_body_hash(manifest),
                "content_hash": manifest["content_hash"],
            }, "seed table root binding")
            assert_true(record["lock_hash"] == digest_of_bytes(tracked_lock), "seed table lock binding")
            table_ids = [module["module_id"] for module in record["modules"]]
            assert_true(table_ids == module_ids, "seed table ids %s" % table_ids)
            assert_true("demo_mod.unlisted" not in table_ids, "unlisted seed source must not be a module")
            assert_true(record["table_hash"] == module_table_hash(record), "seed table hash recomputation")
            return "spec module seed lock/table reproduce exactly; table_hash %s" % record["table_hash"]["digest"][:16]

        def t56():
            proc = subprocess.run(
                [sys.executable, str(ROOT / "spec" / "packaging" / "check-package.py")],
                cwd=str(ROOT), capture_output=True, text=True,
            )
            assert_true(proc.returncode == 0, "check-package exit %d: %s" % (
                proc.returncode, (proc.stdout + proc.stderr)[:300]
            ))
            assert_true("PASS: 12 seed records schema-valid" in proc.stdout, "stdout %r" % proc.stdout[:300])
            assert_true("68 negative probes rejected" in proc.stdout, "stdout %r" % proc.stdout[-200:])
            return "spec/packaging/check-package.py: 12 seed records valid, 68 negative probes rejected"

        def compiler_build(args):
            return run([str(build_bin), *args], cwd=ROOT)

        def validate_plan_v2(plan: dict, expect_entry: str, expect_modules) -> None:
            assert_true(plan.get("schema_version") == "themis.build_plan.v2", "plan schema %r" % plan.get("schema_version"))
            assert_true(plan.get("entry_module") == expect_entry, "plan entry %r" % plan.get("entry_module"))
            assert_true(plan.get("link_order") == expect_modules, "plan link order %r" % plan.get("link_order"))
            for key in ("abi_profile_version", "target_triple", "tir_schema_version", "build_profile",
                        "root", "lock_hash", "module_table_hash", "packages", "modules"):
                assert_true(key in plan, "plan lacks %s" % key)
            for key in ("manifest_hash", "content_hash"):
                verify_digest(plan["root"][key], "plan.root." + key)
            verify_digest(plan["lock_hash"], "plan.lock_hash")
            verify_digest(plan["module_table_hash"], "plan.module_table_hash")
            assert_true(plan["root"]["name"] and plan["root"]["version"], "plan root identity")
            module_ids = [module["module_id"] for module in plan["modules"]]
            assert_true(module_ids == sorted(module_ids), "plan modules not sorted by module_id")
            assert_true(module_ids == sorted(expect_modules), "plan modules %r" % module_ids)
            for module in plan["modules"]:
                for key in ("package", "package_version", "source_kind", "source_locator",
                            "package_path", "interface_hash", "imports", "direct_imports"):
                    assert_true(key in module, "module %s lacks %s" % (module["module_id"], key))
                verify_digest(module["content_hash"], "module.content_hash")
                verify_digest(module["interface_hash"], "module.interface_hash")
                assert_true(module["source_kind"] in ("store", "local_path"), "source kind %r" % module["source_kind"])
                assert_true(not str(module.get("source", "")).startswith("/"), "plan source leaks absolute path")
                for import_entry in module["imports"]:
                    verify_digest(import_entry["interface_hash"], "module.imports.interface_hash")
            for package in plan["packages"]:
                verify_digest(package["content_hash"], "package.content_hash")
                assert_true(package["source_kind"] in ("store", "local_path"), "package source kind")
                assert_true(package["source_locator"], "package source locator")

        def build_record_hash(record):
            projection = copy.deepcopy(record)
            projection.pop("record_hash", None)
            return digest_of_bytes(jcs_bytes(projection))

        def with_recomputed_record_hash(record):
            updated = copy.deepcopy(record)
            updated.pop("record_hash", None)
            updated["record_hash"] = build_record_hash(updated)
            return updated

        def verify_record(record_path, manifest_path, lock_path, store_path, root_dir,
                          artifact_path, module_objects=None, plan_path=None,
                          tir_path=None, module_tir_dir=None, record_flag=False, extra=()):
            cmd = [str(binary), "verify-build-record"]
            if record_flag:
                cmd += ["--record", str(record_path)]
            else:
                cmd += [str(record_path)]
            cmd += [
                "--manifest", str(manifest_path), "--lock", str(lock_path),
                "--store", str(store_path), "--root-dir", str(root_dir),
                "--artifact", str(artifact_path),
            ]
            if module_objects is not None:
                cmd += ["--module-objects", str(module_objects)]
            if plan_path is not None:
                cmd += ["--plan", str(plan_path)]
            if tir_path is not None:
                cmd += ["--tir", str(tir_path)]
            if module_tir_dir is not None:
                cmd += ["--module-tir", str(module_tir_dir)]
            cmd += list(extra)
            return run(cmd, cwd=ROOT)

        def expect_verify_failure(result, code, label):
            rc, out, err = result
            assert_true(rc == 1, "%s: exit %d != 1 (stderr=%s)" % (label, rc, text(err)[:300]))
            assert_true(code in text(err), "%s: stderr lacks %s: %r" % (label, code, text(err)[:400]))

        def verify_tir_hash_digest(value, ctx: str) -> None:
            assert_true(isinstance(value, dict) and set(value) == {
                "canonicalization_version", "hash_algorithm", "digest"
            }, "%s: TIR hash keys" % ctx)
            assert_true(value["canonicalization_version"] in ("0.0.9", "0.0.10"),
                        "%s: TIR hash canonicalization %r" % (ctx, value["canonicalization_version"]))
            assert_true(value["hash_algorithm"] == "sha-256", "%s: TIR hash algorithm" % ctx)
            assert_true(isinstance(value["digest"], str) and HEX64_RE.match(value["digest"]),
                        "%s: TIR hash digest" % ctx)

        def artifact_binding_failures(record, artifact_path=None, object_paths=None):
            failures = []
            if record.get("artifact_kind") == "executable":
                if artifact_path is None or not Path(artifact_path).is_file():
                    failures.append("missing executable artifact")
                elif record["outputs"]["executable_hash"] != digest_of_bytes(Path(artifact_path).read_bytes()):
                    failures.append("executable artifact digest mismatch")
            elif record.get("artifact_kind") == "object":
                if artifact_path is None or not Path(artifact_path).is_file():
                    failures.append("missing object artifact")
                elif record["outputs"]["object_hash"] != digest_of_bytes(Path(artifact_path).read_bytes()):
                    failures.append("object artifact digest mismatch")
            if record.get("build_mode") == "separate":
                paths = object_paths or {}
                for module in record["modules"]:
                    path = paths.get(module["module_id"])
                    if path is None or not Path(path).is_file():
                        failures.append("missing object for %s" % module["module_id"])
                    elif module["object_hash"] != digest_of_bytes(Path(path).read_bytes()):
                        failures.append("object digest mismatch for %s" % module["module_id"])
            return failures

        def validate_build_record(record, plan, table, artifact_path=None, object_paths=None) -> None:
            expected_keys = {
                "schema_version", "record_kind", "build_profile", "build_mode",
                "artifact_kind", "entry_module", "link_order", "root", "lock_hash",
                "module_table_hash", "plan_hash", "compiler", "modules", "outputs",
                "record_hash",
            }
            assert_true(set(record) == expected_keys, "build record keys %s" % sorted(record))
            assert_true(record["schema_version"] == "themis.package_build_record.v1",
                        "record schema %r" % record["schema_version"])
            assert_true(record["record_kind"] == "package_build_record", "record kind")
            assert_true(record["build_mode"] in ("merged", "separate"), "build mode %r" % record["build_mode"])
            assert_true(record["artifact_kind"] in ("executable", "object"), "artifact kind %r" % record["artifact_kind"])
            assert_true(record["build_profile"] == table["build_profile"], "record profile")
            assert_true(record["entry_module"] == plan["entry_module"], "record entry")
            assert_true(record["link_order"] == plan["link_order"], "record link order")
            assert_true(record["root"] == table["root"], "record root binding")
            assert_true(record["lock_hash"] == table["lock_hash"], "record lock binding")
            assert_true(record["module_table_hash"] == table["table_hash"], "record module table binding")
            assert_true(record["plan_hash"] == digest_of_bytes(jcs_bytes(plan)), "record plan hash")
            compiler = record["compiler"]
            assert_true(set(compiler) == {
                "identity", "version", "opt_level", "abi_profile_version",
                "target_triple", "tir_schema_version",
            }, "compiler keys %s" % sorted(compiler))
            assert_true(compiler["identity"] == "themis-build", "compiler identity %r" % compiler["identity"])
            assert_true(compiler["version"] == "0.0.1", "compiler version %r" % compiler["version"])
            assert_true(compiler["opt_level"] == "O0", "compiler opt_level %r" % compiler["opt_level"])
            assert_true(compiler["abi_profile_version"] == plan["abi_profile_version"], "compiler abi binding")
            assert_true(compiler["target_triple"] == plan["target_triple"], "compiler target binding")
            assert_true(compiler["tir_schema_version"] == plan["tir_schema_version"], "compiler TIR binding")
            plan_modules = {module["module_id"]: module for module in plan["modules"]}
            module_ids = [module["module_id"] for module in record["modules"]]
            assert_true(module_ids == sorted(module_ids), "record modules not sorted by module_id")
            assert_true(module_ids == sorted(plan_modules), "record module ids %s" % module_ids)
            for module in record["modules"]:
                planned = plan_modules[module["module_id"]]
                assert_true(set(module) == {
                    "module_id", "source", "package", "package_version", "content_hash",
                    "source_kind", "source_locator", "package_path", "interface_hash",
                    "tir_hash", "object_hash",
                }, "record module keys %s" % sorted(module))
                for key in ("source", "package", "package_version", "content_hash",
                            "source_kind", "source_locator", "package_path", "interface_hash"):
                    assert_true(module[key] == planned[key],
                                "module %s %s does not bind the plan" % (module["module_id"], key))
                if record["build_mode"] == "separate":
                    verify_tir_hash_digest(module["tir_hash"], "build_record.module.tir_hash")
                    verify_digest(module["object_hash"], "build_record.module.object_hash")
                else:
                    assert_true(module["tir_hash"] is None and module["object_hash"] is None,
                                "merged record must not carry per-module TIR/object hashes")
            outputs = record["outputs"]
            assert_true(set(outputs) == {"executable_hash", "object_hash", "merged_tir_hash"},
                        "output keys %s" % sorted(outputs))
            if record["artifact_kind"] == "executable":
                verify_digest(outputs["executable_hash"], "build_record.outputs.executable_hash")
                assert_true(outputs["object_hash"] is None, "executable record object hash")
            else:
                verify_digest(outputs["object_hash"], "build_record.outputs.object_hash")
                assert_true(outputs["executable_hash"] is None, "object record executable hash")
            if record["build_mode"] == "merged":
                verify_tir_hash_digest(outputs["merged_tir_hash"], "build_record.outputs.merged_tir_hash")
                assert_true(outputs["merged_tir_hash"]["canonicalization_version"] in ("0.0.9", "0.0.10"),
                            "merged TIR hash canonicalization")
            else:
                assert_true(outputs["merged_tir_hash"] is None, "separate record merged TIR hash")
            assert_true(record["record_hash"] == build_record_hash(record), "record hash recomputation")
            if object_paths is not None:
                assert_true(set(object_paths) == set(module_ids),
                            "object paths %s != modules %s" % (sorted(object_paths), module_ids))
            failures = artifact_binding_failures(
                record, artifact_path, object_paths if record["build_mode"] == "separate" else None
            )
            assert_true(not failures, "artifact bindings: %s" % failures)

        def t57():
            base, manifest = stage_module_root(
                "pkgbuild_store",
                [("build.app", "src/main.themis")],
                deps=[store_dep("mod_lib", "=1.2.0", fixture_digest("mod_lib_120"))],
                files={
                    "src/main.themis": (
                        "module app id \"build.app\" generation 1 aliasing tree_borrows do\n"
                        "  import \"pkg.mod.lib\" as lib\n"
                        "  export version 1 fn themis_main () -> Int effects none do\n"
                        "    ret lib.lib_value() add 5\n"
                        "  end\n"
                        "end\n"
                    ),
                },
            )
            lock = base / "themis.lock.json"
            rc, out, err = resolve(base, lock, store, "release")
            assert_true(rc == 0, "resolve exit %d: %s" % (rc, text(err)[:300]))
            outdir = tmpdir / "cases" / "pkgbuild_store_exe"
            outdir.mkdir(parents=True, exist_ok=True)
            exe = outdir / "app"
            objects = outdir / "objects"
            plan_path = outdir / "plan.json"
            rc, out, err = compiler_build([
                "--workspace", str(base), "--separate",
                "--emit-module-objects", str(objects),
                "--emit-build-plan-json", str(plan_path),
                "--store", str(store), "-o", str(exe),
            ])
            assert_true(rc == 0, "package separate build exit %d: %s" % (rc, text(err)[:600]))
            run_code, _, _ = run([str(exe)])
            assert_true(run_code == 17, "separate run exit %d != 17" % run_code)
            plan = json.loads(plan_path.read_text(encoding="utf-8"))
            validate_plan_v2(plan, "build.app", ["pkg.mod.lib", "build.app"])
            assert_true(plan["root"]["manifest_hash"] == manifest_body_hash(manifest), "plan root manifest hash")
            assert_true(plan["root"]["content_hash"] == manifest["content_hash"], "plan root content hash")
            assert_true(plan["lock_hash"] == digest_of_bytes(lock.read_bytes()), "plan lock hash")
            rc, table_out, table_err = module_table(base / "themis.manifest.json", lock, store, base)
            assert_true(rc == 0, "module-table exit %d: %s" % (rc, text(table_err)[:200]))
            table = parse_module_output(table_out)
            assert_true(plan["module_table_hash"] == table["table_hash"], "plan module table hash")
            by_id = {module["module_id"]: module for module in plan["modules"]}
            lib = by_id["pkg.mod.lib"]
            assert_true(lib["package"] == "mod_lib" and lib["package_version"] == "1.2.0", "lib package binding")
            assert_true(lib["content_hash"] == load_fixture_manifest("mod_lib_120")["content_hash"], "lib content hash")
            assert_true(lib["source_kind"] == "store", "lib source kind")
            assert_true(lib["source_locator"] == fixture_locator("mod_lib_120"), "lib locator")
            assert_true(lib["package_path"] == "src/lib.themis", "lib package path")
            assert_true(lib["direct_imports"] == [], "lib direct imports")
            app = by_id["build.app"]
            assert_true(app["package"] == "mod_case_root" and app["package_version"] == "0.1.0", "app package binding")
            assert_true(app["source_kind"] == "local_path" and app["source_locator"] == ".", "app source")
            assert_true(app["package_path"] == "src/main.themis", "app package path")
            assert_true(app["direct_imports"] == ["pkg.mod.lib"], "app direct imports")
            assert_true(app["imports"] == [{"module_id": "pkg.mod.lib", "interface_hash": lib["interface_hash"]}], "app import binding")
            package_names = {package["name"]: package for package in plan["packages"]}
            assert_true(set(package_names) == {"mod_case_root", "mod_lib", "mod_core"}, "packages %s" % sorted(package_names))
            assert_true(package_names["mod_core"]["source_kind"] == "store", "transitive package source")
            assert_true(package_names["mod_lib"]["source_locator"] == fixture_locator("mod_lib_120"), "package locator")
            state["pkgbuild_store"] = (base, manifest, plan_path, exe, objects, store)
            return "package separate build exit 17; plan v2 root/lock/table/packages/module bindings; modules %s" % ",".join(plan["link_order"])

        def t58():
            base, manifest, plan_path, exe, objects, base_store = state["pkgbuild_store"]
            base2 = tmpdir / "cases" / "pkgbuild_store_portable"
            shutil.copytree(base, base2)
            store2 = tmpdir / "cases" / "pkgbuild_store_portable_store"
            shutil.copytree(base_store, store2)
            plan2_path = tmpdir / "cases" / "pkgbuild_store_portable_plan.json"
            exe2 = tmpdir / "cases" / "pkgbuild_store_portable_app"
            rc, out, err = compiler_build([
                "--workspace", str(base2), "--separate",
                "--emit-build-plan-json", str(plan2_path),
                "--store", str(store2), "-o", str(exe2),
            ])
            assert_true(rc == 0, "portable separate build exit %d: %s" % (rc, text(err)[:500]))
            assert_true(plan2_path.read_bytes() == plan_path.read_bytes(), "plan bytes differ across checkout/store locations")
            run_code, _, _ = run([str(exe2)])
            assert_true(run_code == 17, "portable run exit %d" % run_code)
            assert_true(exe2.read_bytes() == exe.read_bytes(), "executable bytes differ across checkout/store locations")
            # second build in the same workspace must be byte-identical
            plan3_path = tmpdir / "cases" / "pkgbuild_store_plan3.json"
            exe3 = tmpdir / "cases" / "pkgbuild_store_app3"
            objects3 = tmpdir / "cases" / "pkgbuild_store_objects3"
            rc, out, err = compiler_build([
                "--workspace", str(base), "--separate",
                "--emit-module-objects", str(objects3),
                "--emit-build-plan-json", str(plan3_path),
                "--store", str(base_store), "-o", str(exe3),
            ])
            assert_true(rc == 0, "repeat separate build exit %d: %s" % (rc, text(err)[:500]))
            assert_true(plan3_path.read_bytes() == plan_path.read_bytes(), "repeated build plan differs")
            assert_true(exe3.read_bytes() == exe.read_bytes(), "repeated build executable differs")
            obj1 = {p.name: p.read_bytes() for p in objects.iterdir() if p.name.endswith(".o")}
            obj3 = {p.name: p.read_bytes() for p in objects3.iterdir() if p.name.endswith(".o")}
            assert_true(obj1.keys() == obj3.keys() and obj1 == obj3, "repeated build objects differ")
            return "plan/executable/object bytes deterministic and portable across checkout and store roots"

        def t59():
            base = tmpdir / "cases" / "pkgbuild_local"
            if base.exists():
                shutil.rmtree(base)
            root = base / "root"
            (root / "src").mkdir(parents=True)
            (root / "src" / "main.themis").write_text(
                "module app id \"devbuild.app\" generation 1 aliasing tree_borrows do\n"
                "  import \"pkg.mod.lib\" as lib\n"
                "  export version 1 fn themis_main () -> Int effects none do\n"
                "    ret lib.lib_value() add 3\n"
                "  end\n"
                "end\n",
                encoding="ascii",
            )
            shutil.copytree(PKG_FIX / "mod_lib_100", base / "local_lib")
            manifest = make_module_manifest(
                "devbuild_root", "0.1.0",
                [local_dep("mod_lib", "^1.0.0", "local_lib")],
                content_hash(root), "rev-devbuild-root-0-1-0",
                [("devbuild.app", "src/main.themis")],
            )
            (root / "themis.manifest.json").write_text(
                json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="ascii"
            )
            lock = root / "themis.lock.json"
            rc, out, err = resolve(root, lock, store, "development", root_base=base)
            assert_true(rc == 0, "local resolve exit %d: %s" % (rc, text(err)[:400]))
            plan_path = tmpdir / "cases" / "pkgbuild_local_plan.json"
            exe = tmpdir / "cases" / "pkgbuild_local_app"
            rc, out, err = compiler_build([
                "--workspace", str(root), "--separate",
                "--emit-build-plan-json", str(plan_path),
                "--root-dir", str(base), "--store", str(store), "-o", str(exe),
            ])
            assert_true(rc == 0, "local separate build exit %d: %s" % (rc, text(err)[:600]))
            run_code, _, _ = run([str(exe)])
            assert_true(run_code == 13, "local separate run exit %d" % run_code)
            plan = json.loads(plan_path.read_text(encoding="utf-8"))
            validate_plan_v2(plan, "devbuild.app", ["pkg.mod.lib", "devbuild.app"])
            by_id = {module["module_id"]: module for module in plan["modules"]}
            lib = by_id["pkg.mod.lib"]
            assert_true(lib["source_kind"] == "local_path" and lib["source_locator"] == "local_lib", "local lib source")
            assert_true(lib["package"] == "mod_lib" and lib["package_version"] == "1.0.0", "local lib package")
            app = by_id["devbuild.app"]
            assert_true(app["source_kind"] == "local_path" and app["source_locator"] == ".", "local app source")
            packages = {package["name"]: package for package in plan["packages"]}
            assert_true(packages["mod_lib"]["source_kind"] == "local_path", "package local kind")
            assert_true(packages["mod_core"]["source_kind"] == "store", "transitive store package")
            # merged default path must also build and run the same package workspace
            merged = tmpdir / "cases" / "pkgbuild_local_merged"
            rc, out, err = compiler_build([
                "--workspace", str(root), "--root-dir", str(base),
                "--store", str(store), "-o", str(merged),
            ])
            assert_true(rc == 0, "local merged build exit %d: %s" % (rc, text(err)[:600]))
            run_code, _, _ = run([str(merged)])
            assert_true(run_code == 13, "local merged run exit %d" % run_code)
            # --check goes through the package-aware loader too
            rc, out, err = compiler_build([
                "--workspace", str(root), "--check",
                "--root-dir", str(base), "--store", str(store),
            ])
            assert_true(rc == 0, "local check exit %d: %s" % (rc, text(err)[:400]))
            state["pkgbuild_local"] = (base, root, manifest, store)
            return "local_path development package builds via --separate and merged default; check ok; mod_core store pin transitive"

        def t60():
            base, _ = stage_module_root(
                "pkgbuild_bad_header",
                [("build.bad", "src/main.themis")],
                files={
                    "src/main.themis": (
                        "module app id \"wrong.id\" generation 1 aliasing tree_borrows do\n"
                        "  export version 1 fn themis_main () -> Int effects none do\n"
                        "    ret 0\n"
                        "  end\n"
                        "end\n"
                    ),
                },
            )
            rc, out, err = resolve(base, base / "themis.lock.json", store, "release")
            assert_true(rc == 0, "resolve exit %d: %s" % (rc, text(err)[:300]))
            rc, out, err = compiler_build(["--workspace", str(base), "--check", "--store", str(store)])
            stderr = text(err)
            assert_true(rc != 0, "module header mismatch must fail (exit %d)" % rc)
            assert_true("MOD-ERR-ID-MISMATCH" in stderr, "stderr %r" % stderr[:500])
            assert_true("wrong.id" in stderr and "build.bad" in stderr, "stderr lacks ids %r" % stderr[:500])
            assert_true("mod_case_root:src/main.themis" in stderr, "stderr lacks package display %r" % stderr[:500])
            return "module header id mismatch rejected with MOD-ERR-ID-MISMATCH before type checking"

        def t61():
            base, _ = stage_module_root(
                "pkgbuild_missing_lock",
                [("build.app", "src/main.themis")],
                files={
                    "src/main.themis": (
                        "module app id \"build.app\" generation 1 aliasing tree_borrows do\n"
                        "  export version 1 fn themis_main () -> Int effects none do\n"
                        "    ret 0\n"
                        "  end\n"
                        "end\n"
                    ),
                },
            )
            rc, out, err = compiler_build(["--workspace", str(base), "--check", "--store", str(store)])
            stderr = text(err)
            assert_true(rc != 0, "missing lock must fail (exit %d)" % rc)
            assert_true("MOD-ERR-MANIFEST" in stderr, "stderr %r" % stderr[:400])
            assert_true("missing package lock" in stderr and "themis-pkg resolve" in stderr, "stderr %r" % stderr[:600])
            return "package workspace without themis.lock.json rejected with MOD-ERR-MANIFEST and resolve guidance"

        def t62():
            base, _ = stage_module_root(
                "pkgbuild_duplicate",
                [("pkg.mod.core", "src/main.themis")],
                deps=[store_dep("mod_dup", "=1.0.0", fixture_digest("mod_dup_100"))],
                files={
                    "src/main.themis": (
                        "module app id \"pkg.mod.core\" generation 1 aliasing tree_borrows do\n"
                        "  export version 1 fn themis_main () -> Int effects none do\n"
                        "    ret 1\n"
                        "  end\n"
                        "end\n"
                    ),
                },
            )
            rc, out, err = resolve(base, base / "themis.lock.json", store, "release")
            assert_true(rc == 0, "resolve exit %d: %s" % (rc, text(err)[:300]))
            rc, out, err = compiler_build(["--workspace", str(base), "--check", "--store", str(store)])
            stderr = text(err)
            assert_true(rc != 0, "duplicate module ID must fail (exit %d)" % rc)
            assert_true("PKG-ERR-MODULE-DUPLICATE" in stderr, "stderr %r" % stderr[:500])
            assert_true("pkg.mod.core" in stderr, "stderr lacks module id %r" % stderr[:500])
            return "duplicate module ID across packages rejected through module table with PKG-ERR-MODULE-DUPLICATE"

        def t63():
            base, _ = stage_module_root(
                "pkgbuild_missing_module",
                [("build.app", "src/missing.themis")],
                files={"notes.txt": "no module source is present\n"},
            )
            rc, out, err = resolve(base, base / "themis.lock.json", store, "release")
            assert_true(rc == 0, "resolve exit %d: %s" % (rc, text(err)[:300]))
            rc, out, err = compiler_build(["--workspace", str(base), "--check", "--store", str(store)])
            stderr = text(err)
            assert_true(rc != 0, "missing module file must fail (exit %d)" % rc)
            assert_true("PKG-ERR-MODULE-MISSING" in stderr, "stderr %r" % stderr[:500])
            return "missing listed module file rejected through module table with PKG-ERR-MODULE-MISSING"

        def t64():
            base, _ = stage_module_root(
                "pkgbuild_stale_lock",
                [("build.app", "src/main.themis")],
                files={
                    "src/main.themis": (
                        "module app id \"build.app\" generation 1 aliasing tree_borrows do\n"
                        "  export version 1 fn themis_main () -> Int effects none do\n"
                        "    ret 0\n"
                        "  end\n"
                        "end\n"
                    ),
                },
            )
            rc, out, err = resolve(base, base / "themis.lock.json", store, "release")
            assert_true(rc == 0, "resolve exit %d: %s" % (rc, text(err)[:300]))
            manifest_path = base / "themis.manifest.json"
            manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
            manifest["source_revision"] = "rev-pkgbuild-root-stale"
            manifest_path.write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="ascii")
            rc, out, err = compiler_build(["--workspace", str(base), "--check", "--store", str(store)])
            stderr = text(err)
            assert_true(rc != 0, "stale lock must fail (exit %d)" % rc)
            assert_true("PKG-ERR-LOCK-STALE" in stderr, "stderr %r" % stderr[:500])
            return "manifest change without lock regeneration rejected with PKG-ERR-LOCK-STALE"

        def t65():
            base, _ = stage_module_root(
                "pkgbuild_store_tamper",
                [("build.app", "src/main.themis")],
                deps=[store_dep("mod_lib", "=1.2.0", fixture_digest("mod_lib_120"))],
                files={
                    "src/main.themis": (
                        "module app id \"build.app\" generation 1 aliasing tree_borrows do\n"
                        "  import \"pkg.mod.lib\" as lib\n"
                        "  export version 1 fn themis_main () -> Int effects none do\n"
                        "    ret lib.lib_value()\n"
                        "  end\n"
                        "end\n"
                    ),
                },
            )
            rc, out, err = resolve(base, base / "themis.lock.json", store, "release")
            assert_true(rc == 0, "resolve exit %d: %s" % (rc, text(err)[:300]))
            tampered = tmpdir / "cases" / "pkgbuild_store_tamper_store"
            shutil.copytree(store, tampered)
            digest = fixture_digest("mod_lib_120")
            lib_file = tampered / "sha-256" / digest[:2] / digest / "content" / "src" / "lib.themis"
            lib_file.write_bytes(lib_file.read_bytes() + b"// store tamper\n")
            rc, out, err = compiler_build(["--workspace", str(base), "--check", "--store", str(tampered)])
            stderr = text(err)
            assert_true(rc != 0, "tampered store must fail (exit %d)" % rc)
            assert_true("PKG-ERR-HASH-MISMATCH" in stderr, "stderr %r" % stderr[:500])
            return "tampered store package content rejected with PKG-ERR-HASH-MISMATCH before building"

        def t66():
            base, root, manifest, _ = state["pkgbuild_local"]
            rc, out, err = compiler_build(["--workspace", str(root), "--check", "--root-dir", str(base), "--store", str(store)])
            assert_true(rc == 0, "baseline local check exit %d: %s" % (rc, text(err)[:300]))
            lib_file = base / "local_lib" / "src" / "lib.themis"
            original = lib_file.read_bytes()
            lib_file.write_bytes(original + b"// local drift\n")
            rc, out, err = compiler_build(["--workspace", str(root), "--check", "--root-dir", str(base), "--store", str(store)])
            stderr = text(err)
            assert_true(rc != 0, "drifted local package must fail (exit %d)" % rc)
            assert_true("PKG-ERR-HASH-MISMATCH" in stderr, "stderr %r" % stderr[:500])
            lib_file.write_bytes(original)
            shutil.rmtree(base / "local_lib")
            rc, out, err = compiler_build(["--workspace", str(root), "--check", "--root-dir", str(base), "--store", str(store)])
            stderr = text(err)
            assert_true(rc != 0, "missing local package must fail (exit %d)" % rc)
            assert_true("PKG-ERR-PACKAGE-MISSING" in stderr, "stderr %r" % stderr[:500])
            return "local_path drift and missing package rejected with PKG-ERR-HASH-MISMATCH and PKG-ERR-PACKAGE-MISSING"

        def t67():
            base, _manifest, _old_plan, _old_exe, _old_objects, base_store = state["pkgbuild_store"]
            outdir = tmpdir / "cases" / "pkgbuild_record_store"
            if outdir.exists():
                shutil.rmtree(outdir)
            outdir.mkdir(parents=True)
            exe = outdir / "app"
            objects = outdir / "objects"
            plan_path = outdir / "plan.json"
            record_path = outdir / "build-record.json"
            rc, out, err = compiler_build([
                "--workspace", str(base), "--separate",
                "--emit-module-objects", str(objects),
                "--emit-build-plan-json", str(plan_path),
                "--emit-build-record", str(record_path),
                "--store", str(base_store), "-o", str(exe),
            ])
            assert_true(rc == 0, "record separate build exit %d: %s" % (rc, text(err)[:700]))
            raw = record_path.read_bytes()
            record = json.loads(raw.decode("utf-8"))
            assert_true(raw == jcs_bytes(record), "build record is not canonical JCS bytes")
            assert_true(not raw.endswith(b"\n"), "build record must not have a trailing newline")
            record_text = raw.decode("utf-8")
            assert_true(str(base) not in record_text and str(base_store) not in record_text,
                        "build record leaks a checkout or store path")
            plan = json.loads(plan_path.read_text(encoding="utf-8"))
            validate_plan_v2(plan, "build.app", ["pkg.mod.lib", "build.app"])
            base_plan_path = state["pkgbuild_store"][2]
            base_exe = state["pkgbuild_store"][3]
            assert_true(plan_path.read_bytes() == base_plan_path.read_bytes(),
                        "plan v2 bytes changed when --emit-build-record was added")
            assert_true(exe.read_bytes() == base_exe.read_bytes(),
                        "executable bytes changed when --emit-build-record was added")
            rc, table_out, table_err = module_table(
                base / "themis.manifest.json", base / "themis.lock.json", base_store, base
            )
            assert_true(rc == 0, "module-table exit %d: %s" % (rc, text(table_err)[:200]))
            table = parse_module_output(table_out)
            object_paths = {p.name[:-2]: p for p in objects.iterdir() if p.name.endswith(".o")}
            validate_build_record(record, plan, table, artifact_path=exe, object_paths=object_paths)
            assert_true(record["build_mode"] == "separate" and record["artifact_kind"] == "executable",
                        "mode/kind %s/%s" % (record["build_mode"], record["artifact_kind"]))
            assert_true(record["plan_hash"] == digest_of_bytes(jcs_bytes(plan)), "record plan hash")
            by_id = {module["module_id"]: module for module in record["modules"]}
            assert_true(by_id["pkg.mod.lib"]["source_kind"] == "store", "lib source kind")
            assert_true(by_id["pkg.mod.lib"]["package"] == "mod_lib", "lib package")
            assert_true(by_id["build.app"]["source"] == "mod_case_root:src/main.themis", "app source display")
            assert_true(sorted(object_paths) == sorted(by_id), "object set %s" % sorted(object_paths))
            state["pkgbuild_record_store"] = (base, base_store, record_path, raw, exe, objects, plan_path)
            return "separate store build record binds root/lock/table/plan, package bindings, TIR/object and executable hashes"

        def t68():
            base, base_store, _record_path, raw, exe, objects, plan_path = state["pkgbuild_record_store"]
            base2 = tmpdir / "cases" / "pkgbuild_record_store_portable"
            store2 = tmpdir / "cases" / "pkgbuild_record_store_portable_store"
            out2 = tmpdir / "cases" / "pkgbuild_record_store_portable_out"
            for path in (base2, store2, out2):
                if path.exists():
                    shutil.rmtree(path)
            shutil.copytree(base, base2)
            shutil.copytree(base_store, store2)
            out2.mkdir(parents=True)
            rec2 = out2 / "build-record.json"
            plan2 = out2 / "plan.json"
            exe2 = out2 / "app"
            objects2 = out2 / "objects"
            rc, out, err = compiler_build([
                "--workspace", str(base2), "--separate",
                "--emit-module-objects", str(objects2),
                "--emit-build-plan-json", str(plan2),
                "--emit-build-record", str(rec2),
                "--store", str(store2), "-o", str(exe2),
            ])
            assert_true(rc == 0, "portable record build exit %d: %s" % (rc, text(err)[:700]))
            assert_true(rec2.read_bytes() == raw, "build record bytes differ across checkout/store roots")
            assert_true(plan2.read_bytes() == plan_path.read_bytes(), "plan bytes differ across checkout/store roots")
            assert_true(exe2.read_bytes() == exe.read_bytes(), "executable bytes differ across checkout/store roots")
            obj1 = {p.name: p.read_bytes() for p in objects.iterdir() if p.name.endswith(".o")}
            obj2 = {p.name: p.read_bytes() for p in objects2.iterdir() if p.name.endswith(".o")}
            assert_true(obj1 == obj2, "object bytes differ across checkout/store roots")
            out3 = tmpdir / "cases" / "pkgbuild_record_store_repeat"
            if out3.exists():
                shutil.rmtree(out3)
            out3.mkdir(parents=True)
            rec3 = out3 / "build-record.json"
            plan3 = out3 / "plan.json"
            exe3 = out3 / "app"
            rc, out, err = compiler_build([
                "--workspace", str(base), "--separate",
                "--emit-build-plan-json", str(plan3),
                "--emit-build-record", str(rec3),
                "--store", str(base_store), "-o", str(exe3),
            ])
            assert_true(rc == 0, "repeated record build exit %d: %s" % (rc, text(err)[:700]))
            assert_true(rec3.read_bytes() == raw, "repeated build record bytes differ")
            assert_true(plan3.read_bytes() == plan_path.read_bytes(), "repeated plan bytes differ")
            assert_true(exe3.read_bytes() == exe.read_bytes(), "repeated executable bytes differ")
            return "build record, plan and artifacts deterministic and byte-identical across roots and repeated builds"

        def ensure_local_lib():
            local_base, root, _manifest, base_store = state["pkgbuild_local"]
            local_lib = local_base / "local_lib"
            if not local_lib.exists():
                shutil.copytree(PKG_FIX / "mod_lib_100", local_lib)
            return local_base, root, base_store

        def t69():
            local_base, root, base_store = ensure_local_lib()
            outdir = tmpdir / "cases" / "pkgbuild_record_local_merged"
            if outdir.exists():
                shutil.rmtree(outdir)
            outdir.mkdir(parents=True)
            exe = outdir / "app"
            plan_path = outdir / "plan.json"
            record_path = outdir / "build-record.json"
            rc, out, err = compiler_build([
                "--workspace", str(root),
                "--emit-build-plan-json", str(plan_path),
                "--emit-build-record", str(record_path),
                "--root-dir", str(local_base), "--store", str(base_store),
                "-o", str(exe),
            ])
            assert_true(rc == 0, "record local merged build exit %d: %s" % (rc, text(err)[:700]))
            raw = record_path.read_bytes()
            record = json.loads(raw.decode("utf-8"))
            assert_true(raw == jcs_bytes(record), "local build record is not canonical JCS bytes")
            record_text = raw.decode("utf-8")
            assert_true(str(local_base) not in record_text and str(base_store) not in record_text,
                        "local build record leaks a checkout or store path")
            plan = json.loads(plan_path.read_text(encoding="utf-8"))
            validate_plan_v2(plan, "devbuild.app", ["pkg.mod.lib", "devbuild.app"])
            rc, table_out, table_err = module_table(
                root / "themis.manifest.json", root / "themis.lock.json", base_store, local_base
            )
            assert_true(rc == 0, "module-table exit %d: %s" % (rc, text(table_err)[:200]))
            table = parse_module_output(table_out)
            validate_build_record(record, plan, table, artifact_path=exe)
            assert_true(record["build_mode"] == "merged" and record["artifact_kind"] == "executable",
                        "mode/kind %s/%s" % (record["build_mode"], record["artifact_kind"]))
            by_id = {module["module_id"]: module for module in record["modules"]}
            assert_true(by_id["devbuild.app"]["source_kind"] == "local_path", "root source kind")
            assert_true(by_id["pkg.mod.lib"]["source_kind"] == "local_path"
                        and by_id["pkg.mod.lib"]["source_locator"] == "local_lib", "local lib binding")
            assert_true(sorted(by_id) == ["devbuild.app", "pkg.mod.lib"], "compiled module set %s" % sorted(by_id))
            run_code, _, _ = run([str(exe)])
            assert_true(run_code == 13, "local merged run exit %d" % run_code)
            state["pkgbuild_record_local"] = (local_base, root, base_store, record_path, raw, plan_path, exe)
            return "merged local_path build record binds root/lock/table/plan, package bindings and merged TIR/executable hashes"

        def t70():
            local_base, root, base_store = ensure_local_lib()
            _base, _root, _store, _record, _raw, plan_path, _exe = state["pkgbuild_record_local"]
            outdir = tmpdir / "cases" / "pkgbuild_record_local_separate"
            if outdir.exists():
                shutil.rmtree(outdir)
            outdir.mkdir(parents=True)
            exe = outdir / "app"
            objects = outdir / "objects"
            record_path = outdir / "build-record.json"
            rc, out, err = compiler_build([
                "--workspace", str(root), "--separate",
                "--emit-module-objects", str(objects),
                "--emit-build-record", str(record_path),
                "--root-dir", str(local_base), "--store", str(base_store),
                "-o", str(exe),
            ])
            assert_true(rc == 0, "record local separate build exit %d: %s" % (rc, text(err)[:700]))
            raw = record_path.read_bytes()
            record = json.loads(raw.decode("utf-8"))
            assert_true(raw == jcs_bytes(record), "local separate record is not canonical JCS bytes")
            plan = json.loads(plan_path.read_text(encoding="utf-8"))
            rc, table_out, table_err = module_table(
                root / "themis.manifest.json", root / "themis.lock.json", base_store, local_base
            )
            assert_true(rc == 0, "module-table exit %d: %s" % (rc, text(table_err)[:200]))
            table = parse_module_output(table_out)
            object_paths = {p.name[:-2]: p for p in objects.iterdir() if p.name.endswith(".o")}
            validate_build_record(record, plan, table, artifact_path=exe, object_paths=object_paths)
            assert_true(record["build_mode"] == "separate", "mode %r" % record["build_mode"])
            assert_true(record["plan_hash"] == digest_of_bytes(jcs_bytes(plan)),
                        "standalone record plan hash differs from the plan built from the same graph")
            by_id = {module["module_id"]: module for module in record["modules"]}
            assert_true(by_id["pkg.mod.lib"]["source_kind"] == "local_path"
                        and by_id["pkg.mod.lib"]["source_locator"] == "local_lib", "local lib binding")
            run_code, _, _ = run([str(exe)])
            assert_true(run_code == 13, "local separate run exit %d" % run_code)
            return "separate local_path build record without --emit-build-plan-json binds the same plan hash and per-module TIR/object hashes"

        def t71():
            base, base_store, _record_path, raw, exe, objects, _plan_path = state["pkgbuild_record_store"]
            record = json.loads(raw.decode("utf-8"))
            object_paths = {p.name[:-2]: p for p in objects.iterdir() if p.name.endswith(".o")}
            assert_true(artifact_binding_failures(record, exe, object_paths) == [],
                        "valid artifacts rejected by record verification")
            tampered_exe = tmpdir / "cases" / "pkgbuild_record_tampered_exe"
            shutil.copy2(exe, tampered_exe)
            tampered_exe.write_bytes(tampered_exe.read_bytes() + b"x")
            failures = artifact_binding_failures(record, tampered_exe, object_paths)
            assert_true(any("executable artifact digest mismatch" in failure for failure in failures),
                        "tampered executable not detected: %s" % failures)
            missing_exe = tmpdir / "cases" / "pkgbuild_record_missing_exe"
            failures = artifact_binding_failures(record, missing_exe, object_paths)
            assert_true(any("missing executable artifact" in failure for failure in failures),
                        "missing executable not detected: %s" % failures)
            tampered_objects = tmpdir / "cases" / "pkgbuild_record_tampered_objects"
            if tampered_objects.exists():
                shutil.rmtree(tampered_objects)
            shutil.copytree(objects, tampered_objects)
            victim = sorted(tampered_objects.glob("*.o"))[0]
            victim.write_bytes(victim.read_bytes() + b"x")
            tampered_paths = {p.name[:-2]: p for p in tampered_objects.iterdir() if p.name.endswith(".o")}
            failures = artifact_binding_failures(record, exe, tampered_paths)
            assert_true(any("object digest mismatch" in failure for failure in failures),
                        "tampered object not detected: %s" % failures)
            missing_objects = tmpdir / "cases" / "pkgbuild_record_missing_objects"
            if missing_objects.exists():
                shutil.rmtree(missing_objects)
            shutil.copytree(objects, missing_objects)
            missing_victim = sorted(missing_objects.glob("*.o"))[0]
            missing_victim.unlink()
            missing_paths = {p.name[:-2]: p for p in missing_objects.iterdir() if p.name.endswith(".o")}
            failures = artifact_binding_failures(record, exe, missing_paths)
            assert_true(any("missing object" in failure for failure in failures),
                        "missing object not detected: %s" % failures)
            return "record verification rejects tampered executable/object and missing executable/object artifacts"

        def t72():
            base, _manifest, _plan, _exe, _objects, base_store = state["pkgbuild_store"]
            outdir = tmpdir / "cases" / "pkgbuild_record_rejections"
            if outdir.exists():
                shutil.rmtree(outdir)
            outdir.mkdir(parents=True)
            record_path = outdir / "record.json"
            rc, out, err = compiler_build([
                "--workspace", str(base), "--check",
                "--emit-build-record", str(record_path),
                "--store", str(base_store),
            ])
            assert_true(rc == 2, "check+record exit %d != 2" % rc)
            stderr = text(err)
            assert_true("--emit-build-record" in stderr and "--check" in stderr, "stderr %r" % stderr[:400])
            assert_true(not record_path.exists(), "record must not be written in --check mode")
            prototype = tmpdir / "cases" / "pkgbuild_record_prototype"
            if prototype.exists():
                shutil.rmtree(prototype)
            (prototype / "src").mkdir(parents=True)
            (prototype / "src" / "main.themis").write_text(
                "module app id \"proto.app\" generation 1 aliasing tree_borrows do\n"
                "  export version 1 fn themis_main () -> Int effects none do\n"
                "    ret 0\n"
                "  end\n"
                "end\n",
                encoding="ascii",
            )
            (prototype / "themis.manifest.json").write_text(json.dumps({
                "schema_version": "themis.package_manifest.v1.1",
                "name": "proto_root",
                "version": "0.1.0",
                "modules": [{"id": "proto.app", "path": "src/main.themis"}],
            }, indent=2, sort_keys=True) + "\n", encoding="ascii")
            proto_record = outdir / "prototype-record.json"
            rc, out, err = compiler_build([
                "--workspace", str(prototype),
                "--emit-build-record", str(proto_record),
                "-o", str(outdir / "prototype-app"),
            ])
            assert_true(rc == 2, "prototype workspace record exit %d != 2" % rc)
            stderr = text(err)
            assert_true("requires a canonical package workspace" in stderr, "stderr %r" % stderr[:400])
            assert_true(not proto_record.exists(), "record must not be written for a prototype workspace")
            single_record = outdir / "single-record.json"
            rc, out, err = compiler_build([
                str(MOD_FIX / "single" / "src" / "main.themis"),
                "-o", str(outdir / "single-app"),
                "--emit-build-record", str(single_record),
            ])
            assert_true(rc == 2, "single-file record exit %d != 2" % rc)
            assert_true("require --workspace" in text(err), "stderr %r" % text(err)[:400])
            assert_true(not single_record.exists(), "record must not be written for a single-file build")
            return "--emit-build-record rejected with --check (no artifact), on prototype/scan workspaces and on single-file builds"

        def t73():
            base, _manifest, _old_plan, _old_exe, _old_objects, base_store = state["pkgbuild_store"]
            outdir = tmpdir / "cases" / "pkgbuild_record_store_merged"
            if outdir.exists():
                shutil.rmtree(outdir)
            outdir.mkdir(parents=True)
            exe = outdir / "app"
            plan_path = outdir / "plan.json"
            record_path = outdir / "build-record.json"
            rc, out, err = compiler_build([
                "--workspace", str(base),
                "--emit-build-plan-json", str(plan_path),
                "--emit-build-record", str(record_path),
                "--store", str(base_store), "-o", str(exe),
            ])
            assert_true(rc == 0, "merged store record build exit %d: %s" % (rc, text(err)[:700]))
            raw = record_path.read_bytes()
            record = json.loads(raw.decode("utf-8"))
            assert_true(raw == jcs_bytes(record), "merged store record is not canonical JCS bytes")
            plan = json.loads(plan_path.read_text(encoding="utf-8"))
            validate_plan_v2(plan, "build.app", ["pkg.mod.lib", "build.app"])
            rc, table_out, table_err = module_table(
                base / "themis.manifest.json", base / "themis.lock.json", base_store, base
            )
            assert_true(rc == 0, "module-table exit %d: %s" % (rc, text(table_err)[:200]))
            table = parse_module_output(table_out)
            validate_build_record(record, plan, table, artifact_path=exe)
            assert_true(record["build_mode"] == "merged", "mode %r" % record["build_mode"])
            by_id = {module["module_id"]: module for module in record["modules"]}
            assert_true(by_id["pkg.mod.lib"]["source_kind"] == "store", "store lib binding")
            assert_true(by_id["pkg.mod.lib"]["tir_hash"] is None and by_id["pkg.mod.lib"]["object_hash"] is None,
                        "merged record per-module hashes")
            run_code, _, _ = run([str(exe)])
            assert_true(run_code == 17, "merged store run exit %d" % run_code)
            return "merged store build record binds store package/tables, root/lock/table/plan, merged TIR and executable hashes"

        def t74():
            base, _manifest, _old_plan, _old_exe, _old_objects, base_store = state["pkgbuild_store"]
            outdir = tmpdir / "cases" / "verify_store_separate"
            if outdir.exists():
                shutil.rmtree(outdir)
            outdir.mkdir(parents=True)
            exe = outdir / "app"
            objects = outdir / "objects"
            plan = outdir / "plan.json"
            record = outdir / "build-record.json"
            module_tir = outdir / "tir"
            rc, out, err = compiler_build([
                "--workspace", str(base), "--separate",
                "--emit-module-objects", str(objects),
                "--emit-build-plan-json", str(plan),
                "--emit-build-record", str(record),
                "--emit-module-tir", str(module_tir),
                "--store", str(base_store), "-o", str(exe),
            ])
            assert_true(rc == 0, "verify-fixture separate build exit %d: %s" % (rc, text(err)[:700]))
            rc, out, err = verify_record(
                record, base / "themis.manifest.json", base / "themis.lock.json",
                base_store, base, exe, module_objects=objects, plan_path=plan,
                module_tir_dir=module_tir,
            )
            assert_true(rc == 0, "verify-build-record exit %d: %s" % (rc, text(err)[:900]))
            stdout = text(out)
            assert_true("verify-build-record: OK" in stdout, "stdout %r" % stdout[:400])
            assert_true("build_mode separate" in stdout, "stdout %r" % stdout[:400])
            assert_true("artifact_kind executable" in stdout, "stdout %r" % stdout[:400])
            assert_true("module pkg.mod.lib" in stdout and "module build.app" in stdout,
                        "stdout %r" % stdout[:500])
            state["verify_separate"] = (base, base_store, record, exe, objects, plan, module_tir)
            return "verify-build-record OK for store separate build (canonical record, plan/TIR/object/executable)"

        def t75():
            base, _manifest, _old_plan, _old_exe, _old_objects, base_store = state["pkgbuild_store"]
            outdir = tmpdir / "cases" / "verify_store_merged"
            if outdir.exists():
                shutil.rmtree(outdir)
            outdir.mkdir(parents=True)
            exe = outdir / "app"
            plan = outdir / "plan.json"
            record = outdir / "build-record.json"
            merged_tir = outdir / "merged.tir.json"
            rc, out, err = compiler_build([
                "--workspace", str(base),
                "--emit-build-plan-json", str(plan),
                "--emit-build-record", str(record),
                "--emit-tir", str(merged_tir),
                "--store", str(base_store), "-o", str(exe),
            ])
            assert_true(rc == 0, "verify-fixture merged build exit %d: %s" % (rc, text(err)[:700]))
            rc, out, err = verify_record(
                record, base / "themis.manifest.json", base / "themis.lock.json",
                base_store, base, exe, plan_path=plan, tir_path=merged_tir,
            )
            assert_true(rc == 0, "verify-build-record merged exit %d: %s" % (rc, text(err)[:900]))
            stdout = text(out)
            assert_true("verify-build-record: OK" in stdout and "build_mode merged" in stdout,
                        "stdout %r" % stdout[:400])
            assert_true("module pkg.mod.lib" in stdout and "module build.app" in stdout,
                        "stdout %r" % stdout[:500])
            state["verify_merged"] = (base, base_store, record, exe, plan, merged_tir)
            return "verify-build-record OK for store merged build (recomputed merged TIR and executable)"

        def t76():
            local_base, root, base_store = ensure_local_lib()
            outdir = tmpdir / "cases" / "verify_local_separate"
            if outdir.exists():
                shutil.rmtree(outdir)
            outdir.mkdir(parents=True)
            exe = outdir / "app"
            objects = outdir / "objects"
            plan = outdir / "plan.json"
            record = outdir / "build-record.json"
            module_tir = outdir / "tir"
            rc, out, err = compiler_build([
                "--workspace", str(root), "--separate",
                "--emit-module-objects", str(objects),
                "--emit-build-plan-json", str(plan),
                "--emit-build-record", str(record),
                "--emit-module-tir", str(module_tir),
                "--root-dir", str(local_base), "--store", str(base_store), "-o", str(exe),
            ])
            assert_true(rc == 0, "verify-fixture local separate build exit %d: %s" % (rc, text(err)[:700]))
            rc, out, err = verify_record(
                record, root / "themis.manifest.json", root / "themis.lock.json",
                base_store, local_base, exe, module_objects=objects, plan_path=plan,
                module_tir_dir=module_tir,
            )
            assert_true(rc == 0, "local separate verify exit %d: %s" % (rc, text(err)[:900]))
            assert_true("build_mode separate" in text(out), "stdout %r" % text(out)[:400])
            merged_dir = tmpdir / "cases" / "verify_local_merged"
            if merged_dir.exists():
                shutil.rmtree(merged_dir)
            merged_dir.mkdir(parents=True)
            merged_exe = merged_dir / "app"
            merged_plan = merged_dir / "plan.json"
            merged_record = merged_dir / "build-record.json"
            merged_tir = merged_dir / "merged.tir.json"
            rc, out, err = compiler_build([
                "--workspace", str(root),
                "--emit-build-plan-json", str(merged_plan),
                "--emit-build-record", str(merged_record),
                "--emit-tir", str(merged_tir),
                "--root-dir", str(local_base), "--store", str(base_store), "-o", str(merged_exe),
            ])
            assert_true(rc == 0, "verify-fixture local merged build exit %d: %s" % (rc, text(err)[:700]))
            rc, out, err = verify_record(
                merged_record, root / "themis.manifest.json", root / "themis.lock.json",
                base_store, local_base, merged_exe, plan_path=merged_plan, tir_path=merged_tir,
            )
            assert_true(rc == 0, "local merged verify exit %d: %s" % (rc, text(err)[:900]))
            assert_true("build_mode merged" in text(out), "stdout %r" % text(out)[:400])
            return "verify-build-record OK for local_path separate and merged builds against root-dir/store"

        def t77():
            base, base_store, record_path, exe, objects, plan, module_tir = state["verify_separate"]
            manifest = base / "themis.manifest.json"
            lock = base / "themis.lock.json"
            tampered_exe = tmpdir / "cases" / "verify_tampered_exe"
            shutil.copy2(exe, tampered_exe)
            tampered_exe.write_bytes(tampered_exe.read_bytes() + b"x")
            expect_verify_failure(
                verify_record(record_path, manifest, lock, base_store, base, tampered_exe,
                              module_objects=objects, plan_path=plan, module_tir_dir=module_tir),
                "PKG-ERR-HASH-MISMATCH", "tampered artifact",
            )
            missing_exe = tmpdir / "cases" / "verify_missing_exe"
            expect_verify_failure(
                verify_record(record_path, manifest, lock, base_store, base, missing_exe,
                              module_objects=objects, plan_path=plan, module_tir_dir=module_tir),
                "PKG-ERR-BUILD-RECORD", "missing artifact",
            )
            tampered_objects = tmpdir / "cases" / "verify_tampered_objects"
            if tampered_objects.exists():
                shutil.rmtree(tampered_objects)
            shutil.copytree(objects, tampered_objects)
            victim = sorted(tampered_objects.glob("*.o"))[0]
            victim.write_bytes(victim.read_bytes() + b"x")
            expect_verify_failure(
                verify_record(record_path, manifest, lock, base_store, base, exe,
                              module_objects=tampered_objects, plan_path=plan, module_tir_dir=module_tir),
                "PKG-ERR-HASH-MISMATCH", "tampered module object",
            )
            missing_objects = tmpdir / "cases" / "verify_missing_objects"
            if missing_objects.exists():
                shutil.rmtree(missing_objects)
            shutil.copytree(objects, missing_objects)
            sorted(missing_objects.glob("*.o"))[0].unlink()
            expect_verify_failure(
                verify_record(record_path, manifest, lock, base_store, base, exe,
                              module_objects=missing_objects, plan_path=plan, module_tir_dir=module_tir),
                "PKG-ERR-BUILD-RECORD", "missing module object",
            )
            tampered_tir = tmpdir / "cases" / "verify_tampered_tir"
            if tampered_tir.exists():
                shutil.rmtree(tampered_tir)
            shutil.copytree(module_tir, tampered_tir)
            tir_file = sorted(tampered_tir.glob("*.tir.json"))[0]
            tir_obj = json.loads(tir_file.read_text(encoding="utf-8"))
            tir_obj["source_revision"] = "rev-tampered"
            tir_file.write_bytes(jcs_bytes(tir_obj))
            expect_verify_failure(
                verify_record(record_path, manifest, lock, base_store, base, exe,
                              module_objects=objects, plan_path=plan, module_tir_dir=tampered_tir),
                "PKG-ERR-HASH-MISMATCH", "tampered module TIR",
            )
            missing_tir = tmpdir / "cases" / "verify_missing_tir"
            if missing_tir.exists():
                shutil.rmtree(missing_tir)
            shutil.copytree(module_tir, missing_tir)
            sorted(missing_tir.glob("*.tir.json"))[0].unlink()
            expect_verify_failure(
                verify_record(record_path, manifest, lock, base_store, base, exe,
                              module_objects=objects, plan_path=plan, module_tir_dir=missing_tir),
                "PKG-ERR-BUILD-RECORD", "missing module TIR",
            )
            tampered_plan = tmpdir / "cases" / "verify_tampered_plan.json"
            plan_obj = json.loads(plan.read_text(encoding="utf-8"))
            plan_obj["entry_module"] = "other.module"
            tampered_plan.write_bytes(jcs_bytes(plan_obj) + b"\n")
            expect_verify_failure(
                verify_record(record_path, manifest, lock, base_store, base, exe,
                              module_objects=objects, plan_path=tampered_plan, module_tir_dir=module_tir),
                "PKG-ERR-HASH-MISMATCH", "tampered plan file",
            )
            merged_base, merged_store, merged_record, merged_exe, merged_plan, merged_tir = state["verify_merged"]
            tampered_merged_tir = tmpdir / "cases" / "verify_tampered_merged_tir.json"
            merged_obj = json.loads(merged_tir.read_text(encoding="utf-8"))
            merged_obj["source_revision"] = "rev-tampered"
            tampered_merged_tir.write_bytes(jcs_bytes(merged_obj))
            expect_verify_failure(
                verify_record(merged_record, merged_base / "themis.manifest.json",
                              merged_base / "themis.lock.json", merged_store, merged_base,
                              merged_exe, plan_path=merged_plan, tir_path=tampered_merged_tir),
                "PKG-ERR-HASH-MISMATCH", "tampered merged TIR",
            )
            return "verifier rejects tampered executable, object, module TIR, merged TIR and plan; missing artifacts/objects/TIR are BUILD-RECORD"

        def t78():
            base, base_store, record_path, exe, objects, plan, module_tir = state["verify_separate"]
            manifest = base / "themis.manifest.json"
            lock = base / "themis.lock.json"
            record = json.loads(record_path.read_text(encoding="utf-8"))

            def write_record(tag, value, canonical=True):
                path = tmpdir / "cases" / ("verify_record_%s.json" % tag)
                if canonical:
                    path.write_bytes(jcs_bytes(value))
                else:
                    path.write_text(json.dumps(value, indent=2, sort_keys=True) + "\n", encoding="ascii")
                return path

            def expect_record_failure(tag, value, code, canonical=True):
                path = write_record(tag, value, canonical)
                expect_verify_failure(
                    verify_record(path, manifest, lock, base_store, base, exe,
                                  module_objects=objects, plan_path=plan, module_tir_dir=module_tir),
                    code, tag,
                )

            tampered_field = copy.deepcopy(record)
            tampered_field["plan_hash"]["digest"] = "0" * 64
            expect_record_failure("record_hash_tamper", tampered_field, "PKG-ERR-HASH-MISMATCH")
            expect_record_failure("noncanonical", record, "PKG-ERR-SCHEMA", canonical=False)
            invalid_mode = copy.deepcopy(record)
            invalid_mode["build_mode"] = "hybrid"
            expect_record_failure("invalid_mode", invalid_mode, "PKG-ERR-SCHEMA")

            def tampered_recomputed(tag, mutate, code):
                value = copy.deepcopy(record)
                mutate(value)
                expect_record_failure(tag, with_recomputed_record_hash(value), code)

            tampered_recomputed("root_manifest_hash",
                                lambda value: value["root"]["manifest_hash"].__setitem__("digest", "0" * 64),
                                "PKG-ERR-HASH-MISMATCH")
            tampered_recomputed("root_content_hash",
                                lambda value: value["root"]["content_hash"].__setitem__("digest", "0" * 64),
                                "PKG-ERR-HASH-MISMATCH")
            tampered_recomputed("lock_hash",
                                lambda value: value["lock_hash"].__setitem__("digest", "0" * 64),
                                "PKG-ERR-HASH-MISMATCH")
            tampered_recomputed("module_table_hash",
                                lambda value: value["module_table_hash"].__setitem__("digest", "0" * 64),
                                "PKG-ERR-HASH-MISMATCH")
            tampered_recomputed("plan_hash",
                                lambda value: value["plan_hash"].__setitem__("digest", "0" * 64),
                                "PKG-ERR-HASH-MISMATCH")
            tampered_recomputed("interface_hash",
                                lambda value: value["modules"][0]["interface_hash"].__setitem__("digest", "0" * 64),
                                "PKG-ERR-HASH-MISMATCH")
            tampered_recomputed("tir_hash",
                                lambda value: value["modules"][0]["tir_hash"].__setitem__("digest", "0" * 64),
                                "PKG-ERR-HASH-MISMATCH")
            tampered_recomputed("object_hash",
                                lambda value: value["modules"][0]["object_hash"].__setitem__("digest", "0" * 64),
                                "PKG-ERR-HASH-MISMATCH")
            tampered_recomputed("executable_hash",
                                lambda value: value["outputs"]["executable_hash"].__setitem__("digest", "0" * 64),
                                "PKG-ERR-HASH-MISMATCH")

            def mutate_package(value):
                module = value["modules"][0]
                module["package"] = "other_package"
                module["source"] = "other_package:" + module["package_path"]

            tampered_recomputed("module_package_binding", mutate_package, "PKG-ERR-BUILD-RECORD")

            def mutate_link_order(value):
                value["link_order"] = list(reversed(value["link_order"]))

            tampered_recomputed("link_order", mutate_link_order, "PKG-ERR-BUILD-RECORD")
            return "verifier rejects record_hash tamper, non-canonical/invalid record, recomputed-hash tamper of every binding and module/link tamper"

        def t79():
            base, base_store, record_path, exe, objects, plan, module_tir = state["verify_separate"]
            # Wrong manifest: changed source_revision (different body hash).
            wrong_manifest_dir = tmpdir / "cases" / "verify_wrong_manifest"
            if wrong_manifest_dir.exists():
                shutil.rmtree(wrong_manifest_dir)
            wrong_manifest_dir.mkdir(parents=True)
            wrong_manifest = json.loads((base / "themis.manifest.json").read_text(encoding="utf-8"))
            wrong_manifest["source_revision"] = "rev-wrong-manifest"
            (wrong_manifest_dir / "themis.manifest.json").write_text(
                json.dumps(wrong_manifest, indent=2, sort_keys=True) + "\n", encoding="ascii"
            )
            expect_verify_failure(
                verify_record(record_path, wrong_manifest_dir / "themis.manifest.json",
                              base / "themis.lock.json", base_store, base, exe,
                              module_objects=objects, plan_path=plan, module_tir_dir=module_tir),
                "PKG-ERR-HASH-MISMATCH", "wrong manifest",
            )
            # Wrong lock: valid canonical lock with a different root manifest hash.
            wrong_lock = json.loads((base / "themis.lock.json").read_text(encoding="utf-8"))
            wrong_lock["root"]["manifest_hash"]["digest"] = "0" * 64
            wrong_lock_path = tmpdir / "cases" / "verify_wrong_lock.json"
            wrong_lock_path.write_bytes(jcs_bytes(wrong_lock))
            expect_verify_failure(
                verify_record(record_path, base / "themis.manifest.json", wrong_lock_path,
                              base_store, base, exe, module_objects=objects, plan_path=plan,
                              module_tir_dir=module_tir),
                "PKG-ERR-HASH-MISMATCH", "wrong lock",
            )
            # Wrong store content: the package table resolution rejects it.
            tampered_store = tmpdir / "cases" / "verify_wrong_store"
            if tampered_store.exists():
                shutil.rmtree(tampered_store)
            shutil.copytree(base_store, tampered_store)
            digest = fixture_digest("mod_lib_120")
            store_lib = tampered_store / "sha-256" / digest[:2] / digest / "content" / "src" / "lib.themis"
            store_lib.write_bytes(store_lib.read_bytes() + b"// verifier store tamper\n")
            expect_verify_failure(
                verify_record(record_path, base / "themis.manifest.json", base / "themis.lock.json",
                              tampered_store, base, exe, module_objects=objects, plan_path=plan,
                              module_tir_dir=module_tir),
                "PKG-ERR-HASH-MISMATCH", "wrong store content",
            )
            return "verifier rejects wrong manifest, wrong lock and tampered store content"

        def t80():
            base, base_store, record_path, exe, objects, plan, module_tir = state["verify_separate"]
            manifest = base / "themis.manifest.json"
            lock = base / "themis.lock.json"
            missing_plan = tmpdir / "cases" / "verify_no_plan.json"
            expect_verify_failure(
                verify_record(record_path, manifest, lock, base_store, base, exe,
                              module_objects=objects, plan_path=missing_plan, module_tir_dir=module_tir),
                "PKG-ERR-BUILD-RECORD", "missing plan evidence",
            )
            missing_tir = tmpdir / "cases" / "verify_no_tir_dir"
            expect_verify_failure(
                verify_record(record_path, manifest, lock, base_store, base, exe,
                              module_objects=objects, plan_path=plan, module_tir_dir=missing_tir),
                "PKG-ERR-BUILD-RECORD", "missing module TIR evidence",
            )
            expect_verify_failure(
                verify_record(record_path, manifest, lock, base_store, base, exe,
                              module_objects=None, plan_path=plan, module_tir_dir=module_tir),
                "PKG-ERR-BUILD-RECORD", "missing --module-objects",
            )
            expect_verify_failure(
                verify_record(record_path, manifest, lock, base_store, base, exe,
                              module_objects=objects, plan_path=plan, tir_path=plan),
                "PKG-ERR-BUILD-RECORD", "--tir on separate record",
            )
            merged_base, merged_store, merged_record, merged_exe, merged_plan, _merged_tir = state["verify_merged"]
            expect_verify_failure(
                verify_record(merged_record, merged_base / "themis.manifest.json",
                              merged_base / "themis.lock.json", merged_store, merged_base,
                              merged_exe, plan_path=merged_plan, module_tir_dir=module_tir),
                "PKG-ERR-BUILD-RECORD", "--module-tir on merged record",
            )
            missing_record = tmpdir / "cases" / "verify_missing_record.json"
            expect_verify_failure(
                verify_record(missing_record, manifest, lock, base_store, base, exe,
                              module_objects=objects, plan_path=plan, module_tir_dir=module_tir),
                "PKG-ERR-SCHEMA", "missing record file",
            )
            rc, out, err = run([str(binary), "verify-build-record", str(record_path)], cwd=ROOT)
            assert_true(rc == 1, "missing --artifact exit %d != 1" % rc)
            assert_true("PKG-ERR-SCHEMA" in text(err) and "--artifact" in text(err),
                        "stderr %r" % text(err)[:400])
            rc, out, err = verify_record(
                record_path, manifest, lock, base_store, base, exe,
                module_objects=objects, plan_path=plan, module_tir_dir=module_tir,
                record_flag=True,
            )
            assert_true(rc == 0, "--record flag verify exit %d: %s" % (rc, text(err)[:500]))
            return "verifier rejects missing plan/TIR/record/artifact/--module-objects and mode-mismatched evidence; --record is accepted"

        def t81():
            base, _manifest, _old_plan, _old_exe, _old_objects, base_store = state["pkgbuild_store"]
            builds = []
            for tag in ("repro_a", "repro_b"):
                outdir = tmpdir / "cases" / ("verify_%s" % tag)
                if outdir.exists():
                    shutil.rmtree(outdir)
                outdir.mkdir(parents=True)
                exe = outdir / "app"
                objects = outdir / "objects"
                plan = outdir / "plan.json"
                record = outdir / "build-record.json"
                module_tir = outdir / "tir"
                rc, out, err = compiler_build([
                    "--workspace", str(base), "--separate",
                    "--emit-module-objects", str(objects),
                    "--emit-build-plan-json", str(plan),
                    "--emit-build-record", str(record),
                    "--emit-module-tir", str(module_tir),
                    "--store", str(base_store), "-o", str(exe),
                ])
                assert_true(rc == 0, "%s build exit %d: %s" % (tag, rc, text(err)[:700]))
                builds.append((exe, objects, plan, record, module_tir))
            first, second = builds
            assert_true(first[3].read_bytes() == second[3].read_bytes(), "two builds produced different build records")
            assert_true(first[2].read_bytes() == second[2].read_bytes(), "two builds produced different plans")
            assert_true(first[0].read_bytes() == second[0].read_bytes(), "two builds produced different executables")
            objects_a = {p.name: p.read_bytes() for p in first[1].iterdir() if p.name.endswith(".o")}
            objects_b = {p.name: p.read_bytes() for p in second[1].iterdir() if p.name.endswith(".o")}
            assert_true(objects_a == objects_b, "two builds produced different module objects")
            tir_a = {p.name: p.read_bytes() for p in first[4].iterdir() if p.name.endswith(".tir.json")}
            tir_b = {p.name: p.read_bytes() for p in second[4].iterdir() if p.name.endswith(".tir.json")}
            assert_true(tir_a == tir_b, "two builds produced different module TIR")
            for tag, (exe, objects, plan, record, module_tir) in zip(("a", "b"), builds):
                rc, out, err = verify_record(
                    record, base / "themis.manifest.json", base / "themis.lock.json",
                    base_store, base, exe, module_objects=objects, plan_path=plan,
                    module_tir_dir=module_tir,
                )
                assert_true(rc == 0, "reproducible verify %s exit %d: %s" % (tag, rc, text(err)[:800]))
            return "two independent builds produce byte-identical record/plan/executable/object/TIR bytes and both verify"

        cases = [
            ("pkg_resolve_release_exit0", t01),
            ("pkg_resolve_twice_byte_identical", t02),
            ("pkg_lock_resolver_echo", t03),
            ("pkg_lock_canonical_bytes", t04),
            ("pkg_lock_root_binding", t05),
            ("pkg_lock_pins_shape_sorted", t06),
            ("pkg_mvs_max_lower_bound_pick", t07),
            ("pkg_mvs_smallest_available", t08),
            ("pkg_mvs_exact_requirement", t09),
            ("pkg_mvs_exact_conflict", t10),
            ("pkg_mvs_caret_zero_major", t11),
            ("pkg_mvs_caret_zero_major_conflict", t12),
            ("pkg_mvs_ambiguous_source", t13),
            ("pkg_verify_lock_release_ok", t14),
            ("pkg_verify_lock_content_hash_mismatch", t15),
            ("pkg_verify_lock_store_entry_mismatch", t16),
            ("pkg_resolve_local_path_hash_mismatch", t17),
            ("pkg_release_mutable_dep_fail", t18),
            ("pkg_development_local_path_resolve", t19),
            ("pkg_release_lock_development_profile_fail", t20),
            ("pkg_release_unpinned_dep_fail", t21),
            ("pkg_lock_stale_fail", t22),
            ("pkg_yanked_exact_new_resolve_fail", t23),
            ("pkg_yanked_pin_verify_lock_warning", t24),
            ("pkg_yanked_pin_resolve_existing_warning", t25),
            ("pkg_yanked_caret_hides_version", t26),
            ("pkg_store_entry_layout", t27),
            ("pkg_store_add_idempotent", t28),
            ("pkg_store_overwrite_rejected", t29),
            ("pkg_provenance_fields_required", t30),
            ("pkg_provenance_bindings", t31),
            ("pkg_provenance_deterministic", t32),
            ("pkg_provenance_digest_record_shape", t33),
            ("pkg_bare_digest_manifest_rejected", t34),
            ("pkg_bare_digest_lock_rejected", t35),
            ("pkg_repro_identical_equal_hash", t36),
            ("pkg_repro_report_fields", t37),
            ("pkg_repro_deterministic", t38),
            ("pkg_example_evidence_repro_report", t39),
            ("pkg_example_package_lock_canonical", t40),
            ("pkg_example_package_content_hash", t41),
            ("pkg_module_single_table", t42),
            ("pkg_module_table_deterministic_portable", t43),
            ("pkg_module_mvs_selection", t44),
            ("pkg_module_duplicate_id_fail", t45),
            ("pkg_module_invalid_path_fail", t46),
            ("pkg_module_missing_file_fail", t47),
            ("pkg_module_missing_listing_fail", t48),
            ("pkg_module_schema_1_0_not_module_aware", t49),
            ("pkg_module_data_only_dependency", t50),
            ("pkg_module_store_content_verified", t51),
            ("pkg_module_local_path_development", t52),
            ("pkg_module_stale_lock_fail", t53),
            ("pkg_module_cli_out_and_human", t54),
            ("pkg_spec_module_seed_records", t55),
            ("pkg_spec_packaging_check_tool", t56),
            ("pkg_build_store_separate_plan", t57),
            ("pkg_build_store_deterministic_portable", t58),
            ("pkg_build_local_path_separate_merged", t59),
            ("pkg_build_header_mismatch_fail", t60),
            ("pkg_build_missing_lock_fail", t61),
            ("pkg_build_duplicate_module_fail", t62),
            ("pkg_build_missing_module_fail", t63),
            ("pkg_build_stale_lock_fail", t64),
            ("pkg_build_store_tamper_fail", t65),
            ("pkg_build_local_drift_missing_fail", t66),
            ("pkg_build_record_store_separate", t67),
            ("pkg_build_record_store_portable_deterministic", t68),
            ("pkg_build_record_local_merged", t69),
            ("pkg_build_record_local_separate_standalone", t70),
            ("pkg_build_record_tamper_missing_failure", t71),
            ("pkg_build_record_rejections", t72),
            ("pkg_build_record_store_merged", t73),
            ("pkg_verify_record_store_separate", t74),
            ("pkg_verify_record_store_merged", t75),
            ("pkg_verify_record_local_separate_merged", t76),
            ("pkg_verify_record_evidence_tamper_fail", t77),
            ("pkg_verify_record_binding_tamper_fail", t78),
            ("pkg_verify_record_wrong_inputs_fail", t79),
            ("pkg_verify_record_missing_evidence_fail", t80),
            ("pkg_verify_record_two_builds_reproducible", t81),
        ]

        for name, fn in cases:
            try:
                detail = fn() or ""
                results.append((name, True, detail))
            except Exception as exc:  # noqa: BLE001
                results.append((name, False, "%s: %s" % (type(exc).__name__, exc)))

        passed = sum(1 for _, ok, _ in results if ok)
        for name, ok, detail in results:
            print("%s %-44s %s" % ("PASS" if ok else "FAIL", name, detail))
        print("SUMMARY: %d/%d package cases pass" % (passed, len(results)))
        if passed != len(results):
            print("FAILED %d package cases" % (len(results) - passed))
            return 1
        print("ALL %d PACKAGE CASES PASS" % len(results))
        return 0
    finally:
        shutil.rmtree(tmpdir, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
