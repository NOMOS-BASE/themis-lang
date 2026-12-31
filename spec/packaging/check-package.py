#!/usr/bin/env python3
"""Validation for THEMIS-PKG-001 seed records (manifest, lock, provenance, reports).

Run from the repository root:

    python3 spec/packaging/check-package.py

Checks:
  1. Every seed record validates against the closed-world JSON Schema.
  2. The package content hash of section 2.3 is recomputed over the content tree
     and equals the manifest content_hash, the provenance output content hash and
     the recorded artifact digests.
  3. The manifest body hash, lock hash, provenance hash, requirement graph hash
     and yank index hash are recomputed and equal the recorded digest records.
  4. The lock file bytes are the canonical JSON bytes of the lock record; the
     pins are sorted, exact and from store sources; the lock build_profile is
     release and the provenance toolchain pin is an exact major.minor.patch.
  5. The reproducibility report records two equal content hashes for identical
     inputs; the resolver determinism report records two equal lock hashes.
  6. Negative probes are rejected: schema probes (bare digest, unknown field,
     wrong schema_version, range requirement, wrong resolver policy, non-exact
     pin, floating LLVM pin, absolute path, yanked false, one-build report,
     unknown tie-break, incomplete digest record) and semantic probes (stale
     lock, local_path release pin, non-exact LLVM pin, divergent content hash,
     unsorted pins, mismatched resolver lock hash).
"""

from __future__ import annotations

import copy
import hashlib
import json
import os
import struct
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
PKG_DIR = os.path.join(ROOT, "spec", "packaging", "example-package")
EV_DIR = os.path.join(ROOT, "spec", "packaging", "example-evidence")
SCHEMA_PATH = os.path.join(ROOT, "spec", "packaging", "themis-package-manifest.schema.json")

try:
    import jsonschema
except ImportError as error:  # pragma: no cover
    print(f"FAIL: jsonschema is required: {error}")
    sys.exit(1)

EXCLUDED_TOP = {
    "themis.manifest.json",
    "themis.lock.json",
    "themis.provenance.json",
}
HASH_ALGORITHMS = {"sha-256": hashlib.sha256, "blake3": None}


def canonical_bytes(record: dict) -> bytes:
    return json.dumps(record, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")


def length_prefix(data: bytes) -> bytes:
    return struct.pack(">I", len(data)) + data


def u64be(value: int) -> bytes:
    return struct.pack(">Q", value)


def digest_record(data: bytes, algorithm: str = "sha-256") -> dict:
    if algorithm != "sha-256":
        raise ValueError("seed check supports the default sha-256 algorithm only")
    return {
        "canonicalization_version": "jcs-rfc8785-1",
        "hash_algorithm": algorithm,
        "digest": HASH_ALGORITHMS[algorithm](data).hexdigest(),
    }


def content_tree_paths(package_dir: str) -> list:
    paths = []
    for dirpath, dirnames, filenames in os.walk(package_dir):
        dirnames[:] = sorted(d for d in dirnames if d != ".themis")
        rel_dir = os.path.relpath(dirpath, package_dir)
        for name in sorted(filenames):
            rel = name if rel_dir == "." else rel_dir.replace(os.sep, "/") + "/" + name
            if rel in EXCLUDED_TOP or rel.startswith(".themis/"):
                continue
            if rel.startswith("."):
                continue
            paths.append(rel)
    return sorted(paths, key=lambda p: p.encode("utf-8"))


def package_content_hash(package_dir: str, paths: list, algorithm: str = "sha-256") -> dict:
    body = bytearray()
    body += b"themis.package_content.v1"
    body += length_prefix(b"jcs-rfc8785-1")
    body += length_prefix(algorithm.encode("ascii"))
    body += u64be(len(paths))
    for rel in paths:
        data = open(os.path.join(package_dir, rel), "rb").read()
        body += length_prefix(rel.encode("utf-8"))
        body += u64be(len(data))
        body += HASH_ALGORITHMS[algorithm](data).digest()
    return digest_record(bytes(body), algorithm)


def manifest_body_hash(manifest: dict) -> dict:
    body = {k: v for k, v in manifest.items() if k != "provenance"}
    return digest_record(canonical_bytes(body))


def load(name: str, base: str = PKG_DIR):
    with open(os.path.join(base, name), encoding="utf-8") as fh:
        return json.load(fh)


def main() -> int:
    schema = json.load(open(SCHEMA_PATH, encoding="utf-8"))
    validator = jsonschema.Draft202012Validator(schema)
    failures = []

    def require(condition: bool, message: str):
        if not condition:
            failures.append(message)

    manifest = load("themis.manifest.json")
    lock = load("themis.lock.json")
    provenance = load("themis.provenance.json")
    yanks = load("yanks.json", EV_DIR)
    repro = load("reproducibility-report.json", EV_DIR)
    resolver_report = load("resolver-determinism-report.json", EV_DIR)
    resolver_input = load("resolver-input.json", EV_DIR)
    demo_lib = load("demo-lib.manifest.json", EV_DIR)

    records = {
        "themis.manifest.json": manifest,
        "themis.lock.json": lock,
        "themis.provenance.json": provenance,
        "yanks.json": yanks,
        "reproducibility-report.json": repro,
        "resolver-determinism-report.json": resolver_report,
        "resolver-input.json": resolver_input,
        "demo-lib.manifest.json": demo_lib,
    }
    for name, record in records.items():
        errors = list(validator.iter_errors(record))
        if errors:
            failures.append(f"{name}: schema errors: {errors[0].message}")

    # 1. Content hash over the content tree.
    paths = content_tree_paths(PKG_DIR)
    require(paths == ["src/lib.ans", "src/main.ans"], f"unexpected content tree: {paths}")
    content = package_content_hash(PKG_DIR, paths, manifest["content_hash"]["hash_algorithm"])
    require(
        manifest["content_hash"] == content,
        f"manifest content_hash {manifest['content_hash']['digest']} != recomputed {content['digest']}",
    )
    require(
        provenance["outputs"]["content_hash"] == content,
        f"provenance output content_hash != recomputed {content['digest']}",
    )
    output_paths = [entry["path"] for entry in provenance["outputs"]["artifacts"]]
    require(output_paths == sorted(output_paths), "provenance output artifacts are not sorted by path")
    for entry in provenance["outputs"]["artifacts"]:
        data = open(os.path.join(PKG_DIR, entry["path"]), "rb").read()
        require(entry["digest"] == digest_record(data), f"output artifact digest mismatch: {entry['path']}")

    # 2. Manifest body hash, lock hash, provenance hash.
    mhash = manifest_body_hash(manifest)
    require(lock["root"]["manifest_hash"] == mhash, "lock root.manifest_hash != manifest body hash")
    require(provenance["inputs"]["manifest_hash"] == mhash, "provenance inputs.manifest_hash != manifest body hash")
    require(repro["manifest_hash"] == mhash, "reproducibility report manifest_hash != manifest body hash")

    lock_file = open(os.path.join(PKG_DIR, "themis.lock.json"), "rb").read()
    require(
        lock_file == canonical_bytes(lock),
        "themis.lock.json bytes are not the canonical JSON bytes of the lock record",
    )
    lhash = digest_record(lock_file)
    require(provenance["inputs"]["lock_hash"] == lhash, "provenance inputs.lock_hash != lock hash")
    require(repro["lock_hash"] == lhash, "reproducibility report lock_hash != lock hash")
    for run in resolver_report["runs"]:
        require(run["lock_hash"] == lhash, f"resolver run lock_hash != lock hash for {run['implementation_identity']}")

    prov_file = open(os.path.join(PKG_DIR, "themis.provenance.json"), "rb").read()
    require(prov_file == canonical_bytes(provenance), "themis.provenance.json bytes are not canonical JSON")
    phash = digest_record(prov_file)
    require(manifest["provenance"] == phash, "manifest provenance != provenance hash")
    require(repro["builds"][0]["provenance_hash"] == phash, "reproducibility build_a provenance_hash != provenance hash")

    # 3. Deterministic ordering and path rules.
    for key, child, field in (
        ("dependencies", "dependencies", "name"),
        ("targets", "targets", "triple"),
    ):
        seq = [entry[field] for entry in manifest[key]]
        require(seq == sorted(seq), f"manifest {key} not sorted by {field}")
        require(len(seq) == len(set(seq)), f"manifest {key} has duplicate {field}")
    caps = manifest["capability_requirements"]
    require(caps == sorted(caps) and len(caps) == len(set(caps)), "capability_requirements not sorted or duplicated")
    pin_names = [pin["name"] for pin in lock["pins"]]
    require(pin_names == sorted(pin_names), "lock pins not sorted by name")
    require(len(pin_names) == len(set(pin_names)), "lock pins have duplicate name")
    yank_keys = [(entry["name"], entry["version"]) for entry in yanks["entries"]]
    require(yank_keys == sorted(yank_keys), "yank entries not sorted by (name, version)")

    stat_paths = [entry["path"] for entry in provenance["inputs"]["input_artifacts"]]
    require(stat_paths == sorted(stat_paths), "provenance input_artifacts not sorted by path")
    for entry in provenance["inputs"]["input_artifacts"]:
        if entry["path"] == "themis.lock.json":
            data = lock_file
        else:
            data = open(os.path.join(PKG_DIR, entry["path"]), "rb").read()
        require(entry["digest"] == digest_record(data), f"input artifact digest mismatch: {entry['path']}")

    graph_names = [(entry["name"], entry["version"]) for entry in resolver_input["requirement_graph"]]
    require(graph_names == sorted(graph_names), "requirement_graph not sorted by (name, version)")

    # 4. Release build rules.
    require(lock["build_profile"] == "release", "seed lock build_profile is not release")
    manifest_deps = [dep["name"] for dep in manifest["dependencies"]]
    require(manifest_deps == pin_names, "lock pins do not match the manifest dependency list")
    for pin in lock["pins"]:
        require(pin["source"]["kind"] == "store", f"release pin {pin['name']} is not a store source")
        require(
            pin["source"]["locator"] == pin["content_hash"]["hash_algorithm"] + ":" + pin["content_hash"]["digest"],
            f"pin {pin['name']} store locator does not equal its content hash record",
        )
        if pin["yank_status"] == "yanked":
            # A yanked pin stays resolvable with warning PKG-WARN-YANKED-PIN;
            # the store entry is not deleted (section 6.3).
            pass
    require(lock["root"]["name"] == manifest["name"], "lock root.name != manifest name")
    require(lock["root"]["version"] == manifest["version"], "lock root.version != manifest version")
    require(lock["source_revision"] == manifest["source_revision"], "lock source_revision != manifest source_revision")
    require(
        provenance["inputs"]["source_revision"] == manifest["source_revision"],
        "provenance source_revision != manifest source_revision",
    )
    require(provenance["reproducible"] is True, "seed provenance reproducible is not true")
    llvm_pin = provenance["toolchain"]["llvm_pin"]
    require(
        llvm_pin.count(".") == 2 and all(part.isdigit() for part in llvm_pin.split(".")),
        f"provenance llvm_pin {llvm_pin!r} is not an exact major.minor.patch pin",
    )
    for entry in provenance["inputs"]["input_artifacts"] + provenance["outputs"]["artifacts"]:
        p = entry["path"]
        require(
            not p.startswith("/") and ".." not in p.split("/") and p.isascii(),
            f"artifact path {p!r} is not a repository-relative ASCII path",
        )

    # 5. Reports.
    require(repro["builds"][0]["content_hash"] == repro["builds"][1]["content_hash"],
            "reproducibility report builds have differing content_hash with result identical")
    require(repro["result"] == "identical", "reproducibility report result is not identical")
    require(repro["source_date_epoch"] == provenance["source_date_epoch"],
            "reproducibility report source_date_epoch != provenance source_date_epoch")
    require(len(resolver_report["runs"]) >= 2, "resolver determinism report has fewer than two runs")
    run_lock_hashes = {json.dumps(run["lock_hash"], sort_keys=True) for run in resolver_report["runs"]}
    require(len(run_lock_hashes) == 1, "resolver determinism runs produced differing lock_hash values")
    require(resolver_report["result"] == "identical", "resolver determinism report result is not identical")

    yank_hash = digest_record(canonical_bytes(yanks))
    require(resolver_report["yank_index_hash"] == yank_hash,
            "resolver determinism report yank_index_hash != recomputed yank index hash")
    graph_hash = digest_record(canonical_bytes(resolver_input))
    require(resolver_report["requirement_graph_hash"] == graph_hash,
            "resolver determinism report requirement_graph_hash != recomputed graph hash")
    require(resolver_input["root_manifest"] == manifest,
            "resolver_input root_manifest != themis.manifest.json")

    # 6. Schema negative probes.
    schema_negative = []

    p = copy.deepcopy(manifest)
    p["unexpected_field"] = True
    schema_negative.append(("manifest with unknown field", p))

    p = copy.deepcopy(manifest)
    p["content_hash"] = content["digest"]
    schema_negative.append(("manifest with bare digest string", p))

    p = copy.deepcopy(manifest)
    p["schema_version"] = "0.1"
    schema_negative.append(("manifest with schema_version 0.1", p))

    p = copy.deepcopy(manifest)
    p["dependencies"][0]["requirement"] = "^1.0"
    schema_negative.append(("dependency requirement not a numeric SemVer", p))

    p = copy.deepcopy(manifest)
    p["dependencies"][0]["source"]["locator"] = "/opt/example/pkg"
    schema_negative.append(("local_path source with absolute locator", p))

    p = copy.deepcopy(lock)
    p["resolver"]["policy"] = "cargo"
    schema_negative.append(("lock resolver policy not mvs", p))

    p = copy.deepcopy(lock)
    p["resolver"]["tie_break"] = "source-order"
    schema_negative.append(("lock resolver tie_break not the fixed value", p))

    p = copy.deepcopy(lock)
    p["pins"][0]["version"] = "0.2"
    schema_negative.append(("lock pin version not exact SemVer", p))

    p = copy.deepcopy(lock)
    del p["attestation"]
    schema_negative.append(("lock without reservation field attestation", p))

    p = copy.deepcopy(provenance)
    p["toolchain"]["llvm_pin"] = "latest"
    schema_negative.append(("provenance with floating LLVM pin", p))

    p = copy.deepcopy(provenance)
    p["toolchain"]["llvm_pin"] = "21.0"
    schema_negative.append(("provenance with minor-only LLVM pin", p))

    p = copy.deepcopy(provenance)
    p["outputs"]["artifacts"][0]["path"] = "/opt/example/src/lib.ans"
    schema_negative.append(("provenance artifact path absolute", p))

    p = copy.deepcopy(yanks["entries"][0])
    p["yanked"] = False
    schema_negative.append(("yank record with yanked false", p))

    p = copy.deepcopy(repro)
    p["builds"] = p["builds"][:1]
    schema_negative.append(("reproducibility report with one build", p))

    p = copy.deepcopy(content)
    del p["canonicalization_version"]
    schema_negative.append(("digest record without canonicalization_version", p))

    for label, value in schema_negative:
        if not list(validator.iter_errors(value)):
            failures.append(f"schema negative probe was accepted: {label}")

    # 7. Semantic negative probes against the recomputation rules.
    semantic_negative = []

    stale = copy.deepcopy(lock)
    stale["root"]["manifest_hash"]["digest"] = "0" * 64
    semantic_negative.append(("stale lock root manifest_hash", stale["root"]["manifest_hash"] == mhash))

    local = copy.deepcopy(lock)
    local["pins"][0]["source"] = {"kind": "local_path", "locator": "vendor/demo_lib"}
    semantic_negative.append(("release pin with local_path source", local["pins"][0]["source"]["kind"] == "store"))

    floating = copy.deepcopy(provenance)
    floating["toolchain"]["llvm_pin"] = "21.0.0-preview"
    pin_value = floating["toolchain"]["llvm_pin"]
    exact = pin_value.count(".") == 2 and all(part.isdigit() for part in pin_value.split("."))
    semantic_negative.append(("provenance pin not exact major.minor.patch", exact))

    mismatch = copy.deepcopy(repro)
    mismatch["builds"][1]["content_hash"]["digest"] = "1" * 64
    semantic_negative.append(
        (
            "identical report with differing content hash",
            mismatch["builds"][0]["content_hash"] == mismatch["builds"][1]["content_hash"],
        )
    )

    unsorted = copy.deepcopy(lock)
    extra = copy.deepcopy(unsorted["pins"][0])
    extra["name"] = "demo_aaa"
    unsorted["pins"] = [unsorted["pins"][0], extra]
    semantic_negative.append(
        (
            "unsorted pins",
            [pin["name"] for pin in unsorted["pins"]] == sorted(pin["name"] for pin in unsorted["pins"]),
        )
    )

    divergent = copy.deepcopy(resolver_report)
    divergent["runs"][1]["lock_hash"]["digest"] = "2" * 64
    semantic_negative.append(
        (
            "divergent resolver lock hashes",
            len({json.dumps(r["lock_hash"], sort_keys=True) for r in divergent["runs"]}) == 1,
        )
    )

    for label, condition in semantic_negative:
        if condition:
            failures.append(f"semantic negative probe was accepted: {label}")

    total_negative = len(schema_negative) + len(semantic_negative)
    if failures:
        for failure in failures:
            print(f"FAIL: {failure}")
        return 1
    print(
        "PASS: 8 seed records schema-valid; content hash, manifest body hash, lock hash, "
        "provenance hash, requirement graph hash and yank index hash recomputed and equal; "
        f"release pin and determinism rules checked; {total_negative} negative probes rejected"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
