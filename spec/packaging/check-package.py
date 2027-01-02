#!/usr/bin/env python3
"""Validation for THEMIS-PKG-001 seed records (manifest, lock, provenance, reports, module table, build record).

Run from the repository root:

    python3 spec/packaging/check-package.py

Checks:
  1. The publication metadata matches: the Markdown header and JSON Schema
     title/description name artifact version 0.2.1; the record schemas remain
     manifest 1.0/1.1, module table `themis.package_module_table.v1` and
     package build record `themis.package_build_record.v1`.
  2. Every seed record validates against the closed-world JSON Schema.
  3. The package content hash of section 2.3 is recomputed over the content tree
     and equals the manifest content_hash, the provenance output content hash and
     the recorded artifact digests.
  4. The manifest body hash, lock hash, provenance hash, requirement graph hash
     and yank index hash are recomputed and equal the recorded digest records.
  5. The lock file bytes are the canonical JSON bytes of the lock record; the
     pins are sorted, exact and from store sources; the lock build_profile is
     release and the provenance toolchain pin is an exact major.minor.patch.
  6. The reproducibility report records two equal content hashes for identical
     inputs; the resolver determinism report records two equal lock hashes.
  7. The schema 1.1 example module package and the
     `themis.package_module_table.v1` seed table are checked: module paths are
     covered by the content tree, module IDs are sorted and unique, the table
     root/lock bindings match the manifest and canonical lock bytes, and
     `table_hash` follows the canonical projection rule.
  8. The `themis.package_build_record.v1` seed sidecar is checked: canonical
     bytes, `record_hash` over the canonical record minus `record_hash`,
     root/lock/module-table bindings, sorted module package/table bindings,
     merged/separate and executable/object shape rules, and digest records.
  9. Negative probes are rejected: schema probes (bare digest, unknown field,
     wrong schema_version, range requirement, wrong resolver policy, non-exact
     pin, floating LLVM pin, absolute path, yanked false, one-build report,
     unknown tie-break, incomplete digest record, schema 1.0 manifest with
     modules, escaping or excluded module path, bad module ID, unknown module
     entry member, module table missing table_hash or resolved_path, module
     table with unknown field or wrong schema_version) and semantic probes
     (stale lock, local_path release pin, non-exact LLVM pin, divergent content
     hash, unsorted pins, mismatched resolver lock hash, unsorted or duplicate
     manifest/table modules, manifest body hash ignoring modules, table hash
     binding resolved_path, module path outside the content tree, missing
     modules listing).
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
MODULE_PKG_DIR = os.path.join(ROOT, "spec", "packaging", "example-module-package")
MODULE_TABLE_PATH = os.path.join(
    ROOT, "spec", "packaging", "example-module-evidence", "module-table.json"
)
BUILD_RECORD_PATH = os.path.join(
    ROOT, "spec", "packaging", "example-module-evidence", "build-record.json"
)
SCHEMA_PATH = os.path.join(ROOT, "spec", "packaging", "themis-package-manifest.schema.json")
SPEC_MD_PATH = os.path.join(ROOT, "spec", "packaging", "themis-package-manifest.md")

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


def module_table_hash(record: dict) -> dict:
    """Digest record over the canonical record minus table_hash and resolved_path."""
    projection = copy.deepcopy(record)
    projection.pop("table_hash", None)
    for module in projection.get("modules", []):
        module.pop("resolved_path", None)
    return digest_record(canonical_bytes(projection))


def build_record_hash(record: dict) -> dict:
    """Digest record over the canonical record minus its record_hash member."""
    projection = copy.deepcopy(record)
    projection.pop("record_hash", None)
    return digest_record(canonical_bytes(projection))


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

    # 0. Publication metadata: keep the artifact version in lockstep with the
    # Markdown header and JSON Schema title/description. Record schemas stay
    # manifest 1.0/1.1 and the module table record; this MINOR publication adds
    # the package build record.
    spec_text = open(SPEC_MD_PATH, encoding="utf-8").read()
    require(
        "**Version:** 0.2.1" in spec_text,
        "themis-package-manifest.md header does not record artifact version 0.2.1",
    )
    require(
        "version 0.2.1" in schema.get("title", ""),
        f"schema title does not record version 0.2.1: {schema.get('title', '')!r}",
    )
    require(
        "artifact version 0.2.1" in schema.get("description", ""),
        "schema description does not record artifact version 0.2.1",
    )
    require(
        schema["$defs"]["manifest_schema_version"]["enum"] == ["1.0", "1.1"],
        "manifest record schema versions must remain 1.0 and 1.1",
    )
    require(
        schema["$defs"]["package_module_table"]["properties"]["schema_version"]["const"]
        == "themis.package_module_table.v1",
        "module table record schema_version must remain themis.package_module_table.v1",
    )
    require(
        schema["$defs"]["package_build_record"]["properties"]["schema_version"]["const"]
        == "themis.package_build_record.v1",
        "build record schema_version must be themis.package_build_record.v1",
    )

    manifest = load("themis.manifest.json")
    lock = load("themis.lock.json")
    provenance = load("themis.provenance.json")
    yanks = load("yanks.json", EV_DIR)
    repro = load("reproducibility-report.json", EV_DIR)
    resolver_report = load("resolver-determinism-report.json", EV_DIR)
    resolver_input = load("resolver-input.json", EV_DIR)
    demo_lib = load("demo-lib.manifest.json", EV_DIR)
    module_manifest = load("themis.manifest.json", MODULE_PKG_DIR)
    module_lock = load("themis.lock.json", MODULE_PKG_DIR)
    with open(MODULE_TABLE_PATH, "rb") as fh:
        module_table_bytes = fh.read()
    module_table = json.loads(module_table_bytes.decode("utf-8"))
    with open(BUILD_RECORD_PATH, "rb") as fh:
        build_record_bytes = fh.read()
    build_record = json.loads(build_record_bytes.decode("utf-8"))

    records = {
        "themis.manifest.json": manifest,
        "themis.lock.json": lock,
        "themis.provenance.json": provenance,
        "yanks.json": yanks,
        "reproducibility-report.json": repro,
        "resolver-determinism-report.json": resolver_report,
        "resolver-input.json": resolver_input,
        "demo-lib.manifest.json": demo_lib,
        "example-module-package/themis.manifest.json": module_manifest,
        "example-module-package/themis.lock.json": module_lock,
        "example-module-evidence/module-table.json": module_table,
        "example-module-evidence/build-record.json": build_record,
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

    # 5b. Schema 1.1 module package and themis.package_module_table.v1 seed.
    module_paths = content_tree_paths(MODULE_PKG_DIR)
    require(
        module_paths == ["src/alpha.themis", "src/main.themis", "src/unlisted.themis"],
        f"unexpected module package content tree: {module_paths}",
    )
    module_content = package_content_hash(
        MODULE_PKG_DIR, module_paths, module_manifest["content_hash"]["hash_algorithm"]
    )
    require(
        module_manifest["content_hash"] == module_content,
        f"module package content_hash {module_manifest['content_hash']['digest']} != recomputed {module_content['digest']}",
    )
    require(module_manifest["schema_version"] == "1.1", "module package manifest schema_version is not 1.1")
    require("modules" in module_manifest, "module package manifest has no modules listing")
    module_ids = [entry["id"] for entry in module_manifest.get("modules", [])]
    require(
        module_ids == ["demo_mod.alpha", "demo_mod.main"],
        f"module package module IDs are not the expected sorted pair: {module_ids}",
    )
    require(module_ids == sorted(module_ids), "module package manifest modules not sorted by id")
    require(len(module_ids) == len(set(module_ids)), "module package manifest has duplicate module IDs")
    for entry in module_manifest.get("modules", []):
        require(
            entry["path"] in module_paths,
            f"module {entry['id']} path {entry['path']} is not covered by the package content tree",
        )
    require("demo_mod.unlisted" not in module_ids, "unlisted file was auto-discovered as a module")

    module_mhash = manifest_body_hash(module_manifest)
    require(
        module_lock["root"]["manifest_hash"] == module_mhash,
        "module lock root.manifest_hash != module manifest body hash",
    )
    module_lock_file = open(os.path.join(MODULE_PKG_DIR, "themis.lock.json"), "rb").read()
    require(
        module_lock_file == canonical_bytes(module_lock),
        "example-module-package/themis.lock.json bytes are not canonical JSON",
    )
    require(module_lock["pins"] == [], "module seed lock has pins but no dependencies")
    require(module_lock["build_profile"] == "release", "module seed lock build_profile is not release")
    require(
        module_lock["root"]["name"] == module_manifest["name"]
        and module_lock["root"]["version"] == module_manifest["version"],
        "module lock root does not match the module manifest",
    )
    require(
        module_lock["source_revision"] == module_manifest["source_revision"],
        "module lock source_revision != module manifest source_revision",
    )
    module_lhash = digest_record(module_lock_file)

    require(
        module_table_bytes == canonical_bytes(module_table),
        "example-module-evidence/module-table.json bytes are not the canonical JSON bytes of the record",
    )
    require(
        module_table["schema_version"] == "themis.package_module_table.v1",
        "module table schema_version is not themis.package_module_table.v1",
    )
    require(module_table["record_kind"] == "package_module_table", "module table record_kind is wrong")
    require(module_table["build_profile"] == "release", "module table build_profile is not release")
    require(
        module_table["root"]
        == {
            "name": module_manifest["name"],
            "version": module_manifest["version"],
            "manifest_hash": module_mhash,
            "content_hash": module_content,
        },
        "module table root does not bind the module manifest name, version, body hash and content hash",
    )
    require(module_table["lock_hash"] == module_lhash, "module table lock_hash != recomputed lock hash")
    table_ids = [entry["module_id"] for entry in module_table["modules"]]
    require(table_ids == sorted(table_ids), "module table modules not sorted by module_id")
    require(len(table_ids) == len(set(table_ids)), "module table modules have duplicate module_id")
    require(table_ids == module_ids, "module table module IDs do not equal the manifest modules listing")
    manifest_by_id = {entry["id"]: entry for entry in module_manifest["modules"]}
    for entry in module_table["modules"]:
        expected = manifest_by_id[entry["module_id"]]
        require(entry["package"] == module_manifest["name"], f"module table {entry['module_id']} package mismatch")
        require(entry["version"] == module_manifest["version"], f"module table {entry['module_id']} version mismatch")
        require(
            entry["content_hash"] == module_content,
            f"module table {entry['module_id']} content_hash mismatch",
        )
        require(entry["source_kind"] == "local_path", f"module table {entry['module_id']} source_kind mismatch")
        require(entry["source_locator"] == ".", f"module table {entry['module_id']} source_locator mismatch")
        require(entry["path"] == expected["path"], f"module table {entry['module_id']} path mismatch")
        require(
            entry["resolved_path"] == expected["path"],
            f"module table {entry['module_id']} resolved_path is not the relative package path",
        )
    require(
        module_table["table_hash"] == module_table_hash(module_table),
        "module table table_hash != recomputed digest",
    )
    # The hash projection excludes resolved_path; changing only that field must
    # not change the digest. Moving a module path must change the body hash.
    resolved_changed = copy.deepcopy(module_table)
    resolved_changed["modules"][0]["resolved_path"] = "/host/checkout/src/alpha.themis"
    require(
        module_table_hash(resolved_changed) == module_table["table_hash"],
        "module table_hash binds resolved_path",
    )
    without_modules = {k: v for k, v in module_manifest.items() if k != "modules"}
    require(
        manifest_body_hash(without_modules) != module_mhash,
        "module manifest body hash ignores the modules listing",
    )

    # 5c. themis.package_build_record.v1 seed sidecar.
    require(
        build_record_bytes == canonical_bytes(build_record),
        "example-module-evidence/build-record.json bytes are not the canonical JSON bytes of the record",
    )
    require(
        build_record["schema_version"] == "themis.package_build_record.v1",
        "build record schema_version is not themis.package_build_record.v1",
    )
    require(
        build_record["record_kind"] == "package_build_record",
        "build record record_kind is wrong",
    )
    require(
        build_record["build_profile"] == module_table["build_profile"],
        "build record build_profile != module table build_profile",
    )
    require(build_record["build_mode"] == "separate", "build record build_mode is not separate")
    require(build_record["artifact_kind"] == "executable", "build record artifact_kind is not executable")
    require(build_record["entry_module"] == "demo_mod.main", "build record entry_module is wrong")
    require(build_record["root"] == module_table["root"], "build record root != module table root")
    require(build_record["lock_hash"] == module_lhash, "build record lock_hash != recomputed lock hash")
    require(
        build_record["module_table_hash"] == module_table["table_hash"],
        "build record module_table_hash != module table table_hash",
    )
    compiler = build_record["compiler"]
    require(
        set(compiler) == {
            "identity", "version", "opt_level", "abi_profile_version",
            "target_triple", "tir_schema_version",
        },
        f"build record compiler keys: {sorted(compiler)}",
    )
    require(compiler["identity"] == "themis-build", "build record compiler identity is not themis-build")
    require(compiler["version"] == "0.0.1", "build record compiler version is not 0.0.1")
    require(compiler["opt_level"] == "O0", "build record opt_level is not O0")
    require(compiler["abi_profile_version"] == "0.0.1", "build record ABI profile is not 0.0.1")
    require(
        compiler["target_triple"] == "arm64-apple-macosx14.0.0",
        "build record target triple is not the V1 arm64 target",
    )
    require(compiler["tir_schema_version"] == "0.0.10", "build record TIR schema version is not 0.0.10")
    record_modules = build_record["modules"]
    record_ids = [entry["module_id"] for entry in record_modules]
    require(record_ids == sorted(record_ids), "build record modules not sorted by module_id")
    require(record_ids == table_ids, "build record module IDs do not equal the module table IDs")
    require(build_record["link_order"] == table_ids, "build record link_order does not equal the module order")
    table_by_id = {entry["module_id"]: entry for entry in module_table["modules"]}
    for entry in record_modules:
        binding = table_by_id[entry["module_id"]]
        require(entry["package"] == binding["package"], f"build record {entry['module_id']} package mismatch")
        require(
            entry["package_version"] == binding["version"],
            f"build record {entry['module_id']} package_version mismatch",
        )
        require(
            entry["content_hash"] == binding["content_hash"],
            f"build record {entry['module_id']} content_hash mismatch",
        )
        require(
            entry["source_kind"] == binding["source_kind"],
            f"build record {entry['module_id']} source_kind mismatch",
        )
        require(
            entry["source_locator"] == binding["source_locator"],
            f"build record {entry['module_id']} source_locator mismatch",
        )
        require(
            entry["package_path"] == binding["path"],
            f"build record {entry['module_id']} package_path mismatch",
        )
        require(
            entry["source"] == binding["package"] + ":" + binding["path"],
            f"build record {entry['module_id']} source is not <package>:<path>",
        )
        for key in ("interface_hash", "tir_hash", "object_hash"):
            digest = entry[key]
            require(
                isinstance(digest, dict)
                and set(digest) == {"canonicalization_version", "hash_algorithm", "digest"}
                and digest["hash_algorithm"] == "sha-256",
                f"build record {entry['module_id']} {key} is not a digest record",
            )
        require(
            entry["tir_hash"]["canonicalization_version"] in ("0.0.9", "0.0.10"),
            f"build record {entry['module_id']} tir_hash canonicalization_version is not a TIR canonical form version",
        )
    outputs = build_record["outputs"]
    require(
        isinstance(outputs["executable_hash"], dict),
        "build record outputs.executable_hash is not a digest record",
    )
    require(outputs["object_hash"] is None, "build record separate outputs.object_hash is not null")
    require(
        outputs["merged_tir_hash"] is None,
        "build record separate outputs.merged_tir_hash is not null",
    )
    require(
        build_record["record_hash"] == build_record_hash(build_record),
        "build record record_hash != recomputed digest",
    )
    # The example build-record seed is a shape demonstration: its plan,
    # interface, TIR, object and executable digests are illustrative, while
    # the root, lock and module-table bindings above are the real module seed.
    build_record_text = build_record_bytes.decode("utf-8")
    require(
        "Users/" not in build_record_text and "tmp/" not in build_record_text,
        "build record seed leaks an absolute host path",
    )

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

    p = copy.deepcopy(module_manifest)
    p["schema_version"] = "1.0"
    schema_negative.append(("schema 1.0 manifest carrying a modules listing", p))

    p = copy.deepcopy(module_manifest)
    p["modules"][0]["path"] = "../escape.themis"
    schema_negative.append(("module path with a parent segment", p))

    p = copy.deepcopy(module_manifest)
    p["modules"][0]["path"] = "/abs/alpha.themis"
    schema_negative.append(("module path absolute", p))

    p = copy.deepcopy(module_manifest)
    p["modules"][0]["path"] = "themis.manifest.json"
    schema_negative.append(("module path naming an excluded package record", p))

    p = copy.deepcopy(module_manifest)
    p["modules"][0]["path"] = ".themis/hidden.themis"
    schema_negative.append(("module path under a .themis directory", p))

    p = copy.deepcopy(module_manifest)
    p["modules"][0]["id"] = "Demo.Bad"
    schema_negative.append(("module ID outside the lower_snake_case grammar", p))

    p = copy.deepcopy(module_manifest)
    p["modules"][0]["unexpected"] = True
    schema_negative.append(("module entry with an unknown member", p))

    p = copy.deepcopy(module_manifest)
    p["modules"] = {"demo_mod.alpha": "src/alpha.themis"}
    schema_negative.append(("modules listing that is not an array", p))

    p = copy.deepcopy(module_table)
    p["unexpected_field"] = True
    schema_negative.append(("module table with an unknown field", p))

    p = copy.deepcopy(module_table)
    p["schema_version"] = "1.0"
    schema_negative.append(("module table with a family schema_version value", p))

    p = copy.deepcopy(module_table)
    del p["table_hash"]
    schema_negative.append(("module table without table_hash", p))

    p = copy.deepcopy(module_table)
    del p["modules"][0]["resolved_path"]
    schema_negative.append(("module table entry without resolved_path", p))

    p = copy.deepcopy(module_table)
    p["modules"][0]["source_kind"] = "registry"
    schema_negative.append(("module table entry with an unknown source_kind", p))

    p = copy.deepcopy(build_record)
    p["unexpected_field"] = True
    schema_negative.append(("build record with an unknown field", p))

    p = copy.deepcopy(build_record)
    p["schema_version"] = "1.0"
    schema_negative.append(("build record with a family schema_version value", p))

    p = copy.deepcopy(build_record)
    del p["record_hash"]
    schema_negative.append(("build record without record_hash", p))

    p = copy.deepcopy(build_record)
    del p["compiler"]["identity"]
    schema_negative.append(("build record compiler without identity", p))

    p = copy.deepcopy(build_record)
    p["build_mode"] = "hybrid"
    schema_negative.append(("build record with an unknown build_mode", p))

    p = copy.deepcopy(build_record)
    p["artifact_kind"] = "library"
    schema_negative.append(("build record with an unknown artifact_kind", p))

    p = copy.deepcopy(build_record)
    del p["modules"][0]["object_hash"]
    schema_negative.append(("build record module without object_hash", p))

    p = copy.deepcopy(build_record)
    p["outputs"]["executable_hash"] = "a" * 64
    schema_negative.append(("build record executable_hash as a bare digest string", p))

    p = copy.deepcopy(build_record)
    p["build_mode"] = "merged"
    p["outputs"]["merged_tir_hash"] = p["outputs"]["executable_hash"]
    schema_negative.append(("merged build record with per-module TIR/object hashes", p))

    p = copy.deepcopy(build_record)
    p["outputs"]["merged_tir_hash"] = p["outputs"]["executable_hash"]
    schema_negative.append(("separate build record with a merged_tir_hash", p))

    p = copy.deepcopy(build_record)
    p["outputs"]["object_hash"] = p["outputs"]["executable_hash"]
    schema_negative.append(("executable build record with an object_hash", p))

    p = copy.deepcopy(build_record)
    p["compiler"]["opt_level"] = "O3"
    schema_negative.append(("build record with an unsupported opt_level", p))

    p = copy.deepcopy(build_record)
    p["modules"][0]["tir_hash"]["canonicalization_version"] = "jcs-rfc8785-1"
    schema_negative.append(("build record TIR hash with a JSON canonicalization version", p))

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

    unsorted_modules = copy.deepcopy(module_manifest)
    unsorted_modules["modules"] = list(reversed(unsorted_modules["modules"]))
    semantic_negative.append(
        (
            "module manifest modules unsorted by id",
            [entry["id"] for entry in unsorted_modules["modules"]]
            == sorted(entry["id"] for entry in unsorted_modules["modules"]),
        )
    )

    duplicate_modules = copy.deepcopy(module_manifest)
    duplicate_modules["modules"][1]["id"] = duplicate_modules["modules"][0]["id"]
    semantic_negative.append(
        (
            "duplicate module ID in the manifest",
            len([entry["id"] for entry in duplicate_modules["modules"]])
            == len({entry["id"] for entry in duplicate_modules["modules"]}),
        )
    )

    uncovered = copy.deepcopy(module_manifest)
    uncovered["modules"][0]["path"] = "src/missing.themis"
    semantic_negative.append(
        (
            "module entry path not covered by the content tree",
            all(entry["path"] in module_paths for entry in uncovered["modules"]),
        )
    )

    no_listing = copy.deepcopy(module_manifest)
    del no_listing["modules"]
    semantic_negative.append(
        (
            "module table inputs without a modules listing",
            "modules" in no_listing,
        )
    )

    unsorted_table = copy.deepcopy(module_table)
    unsorted_table["modules"] = list(reversed(unsorted_table["modules"]))
    semantic_negative.append(
        (
            "module table modules unsorted by module_id",
            [entry["module_id"] for entry in unsorted_table["modules"]]
            == sorted(entry["module_id"] for entry in unsorted_table["modules"]),
        )
    )

    duplicate_table = copy.deepcopy(module_table)
    duplicate_table["modules"][1]["module_id"] = duplicate_table["modules"][0]["module_id"]
    semantic_negative.append(
        (
            "duplicate module_id in the module table",
            len([entry["module_id"] for entry in duplicate_table["modules"]])
            == len({entry["module_id"] for entry in duplicate_table["modules"]}),
        )
    )

    bad_table_content = copy.deepcopy(module_table)
    bad_table_content["modules"][0]["content_hash"]["digest"] = "0" * 64
    semantic_negative.append(
        (
            "module table content_hash mismatch",
            bad_table_content["modules"][0]["content_hash"] == module_content,
        )
    )

    bad_table_root = copy.deepcopy(module_table)
    bad_table_root["root"]["manifest_hash"]["digest"] = "0" * 64
    semantic_negative.append(
        (
            "module table root manifest_hash mismatch",
            bad_table_root["root"]["manifest_hash"] == module_mhash,
        )
    )

    bad_table_lock = copy.deepcopy(module_table)
    bad_table_lock["lock_hash"]["digest"] = "0" * 64
    semantic_negative.append(
        (
            "module table lock_hash mismatch",
            bad_table_lock["lock_hash"] == module_lhash,
        )
    )

    bad_table_hash = copy.deepcopy(module_table)
    bad_table_hash["table_hash"]["digest"] = "0" * 64
    semantic_negative.append(
        (
            "module table table_hash mismatch",
            bad_table_hash["table_hash"] == module_table_hash(bad_table_hash),
        )
    )

    semantic_negative.append(
        (
            "table_hash changes when only resolved_path changes",
            module_table_hash(resolved_changed) != module_table["table_hash"],
        )
    )

    semantic_negative.append(
        (
            "manifest body hash ignores the modules listing",
            manifest_body_hash(without_modules) == module_mhash,
        )
    )

    table_unlisted = copy.deepcopy(module_table)
    table_unlisted["modules"][0]["module_id"] = "demo_mod.unlisted"
    semantic_negative.append(
        (
            "module table lists a module absent from the manifest",
            {entry["module_id"] for entry in table_unlisted["modules"]}
            == set(module_ids),
        )
    )

    bad_record_hash = copy.deepcopy(build_record)
    bad_record_hash["record_hash"]["digest"] = "0" * 64
    semantic_negative.append(
        (
            "build record record_hash mismatch",
            bad_record_hash["record_hash"] == build_record_hash(bad_record_hash),
        )
    )

    bad_record_root = copy.deepcopy(build_record)
    bad_record_root["root"]["manifest_hash"]["digest"] = "0" * 64
    semantic_negative.append(
        (
            "build record root binding mismatch",
            bad_record_root["root"] == module_table["root"],
        )
    )

    bad_record_lock = copy.deepcopy(build_record)
    bad_record_lock["lock_hash"]["digest"] = "0" * 64
    semantic_negative.append(
        (
            "build record lock_hash binding mismatch",
            bad_record_lock["lock_hash"] == module_lhash,
        )
    )

    bad_record_table = copy.deepcopy(build_record)
    bad_record_table["module_table_hash"]["digest"] = "0" * 64
    semantic_negative.append(
        (
            "build record module_table_hash binding mismatch",
            bad_record_table["module_table_hash"] == module_table["table_hash"],
        )
    )

    bad_record_package = copy.deepcopy(build_record)
    bad_record_package["modules"][0]["package"] = "other_package"
    semantic_negative.append(
        (
            "build record module package binding mismatch",
            all(
                entry["package"] == table_by_id[entry["module_id"]]["package"]
                for entry in bad_record_package["modules"]
            ),
        )
    )

    unsorted_record = copy.deepcopy(build_record)
    unsorted_record["modules"] = list(reversed(unsorted_record["modules"]))
    semantic_negative.append(
        (
            "build record modules unsorted by module_id",
            [entry["module_id"] for entry in unsorted_record["modules"]]
            == sorted(entry["module_id"] for entry in unsorted_record["modules"]),
        )
    )

    unlisted_record = copy.deepcopy(build_record)
    unlisted_record["modules"][0]["module_id"] = "demo_mod.unlisted"
    semantic_negative.append(
        (
            "build record lists a module absent from the module table",
            {entry["module_id"] for entry in unlisted_record["modules"]} == set(table_ids),
        )
    )

    changed_plan = copy.deepcopy(build_record)
    changed_plan["plan_hash"]["digest"] = "1" * 64
    semantic_negative.append(
        (
            "build record record_hash does not cover plan_hash",
            changed_plan["record_hash"] == build_record_hash(changed_plan),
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
        f"PASS: {len(records)} seed records schema-valid; content hash, manifest body hash, "
        "lock hash, provenance hash, requirement graph hash, yank index hash, module "
        "table hash and build record hash recomputed and equal; release pin, determinism, "
        "module table and build record rules "
        f"checked; {total_negative} negative probes rejected"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
