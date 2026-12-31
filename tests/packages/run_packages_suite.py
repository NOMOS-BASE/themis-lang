#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Conformance runner for tests/packages (WP-20).

Exercises the released themis-pkg binary against tracked package fixtures for
deterministic MVS resolution, lock records, store immutability, yank handling,
build provenance, reproducibility and the seed evidence records of
THEMIS-PKG-001.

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
ROOT_SRC = FIX / "root" / "src"
EXAMPLE_PACKAGE = ROOT / "spec" / "packaging" / "example-package"
EXAMPLE_EVIDENCE = ROOT / "spec" / "packaging" / "example-evidence"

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


def main() -> int:
    binary = build_binary(ROOT)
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
