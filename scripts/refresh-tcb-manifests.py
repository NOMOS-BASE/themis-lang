#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Refresh themis-llvm source digests and manifest hashes in TCB manifests.

Usage from the repository root:

    python3 scripts/refresh-tcb-manifests.py [--check] [manifest.json ...]

With no manifest arguments the six tracked TCB manifests are refreshed:
docs/design/tcb-manifest.{development,staging,production}.json and
spec/preservation/tcb-manifest.{development,staging,production}.json.

Only manifests that carry TCB-LLVM-LOWER / TCB-LLVM-PASSES entries are
rewritten; the staging and production seed examples under spec/preservation
predate those entries and are left unchanged (they still validate). For each
rewritten manifest the rule C9c source digest of compiler/crates/llvm/src is
bound to both entries and manifest_hash is recomputed over the JCS canonical
bytes with manifest_hash and signatures removed, matching
tests/preservation/run_preservation_suite.py and
compiler/crates/tir-opt/tests/manifests.rs.

The tool is idempotent and stdlib-only. --check exits 1 if any manifest would
change instead of writing it.
"""

from __future__ import annotations

import hashlib
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULTS = (
    "docs/design/tcb-manifest.development.json",
    "docs/design/tcb-manifest.staging.json",
    "docs/design/tcb-manifest.production.json",
    "spec/preservation/tcb-manifest.development.json",
    "spec/preservation/tcb-manifest.staging.json",
    "spec/preservation/tcb-manifest.production.json",
)
LLVM_ENTRY_IDS = ("TCB-LLVM-LOWER", "TCB-LLVM-PASSES")


def canonical_bytes(value) -> bytes:
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode(
        "utf-8"
    )


def source_files_digest(crate_dir: str = "compiler/crates/llvm") -> str:
    """Rule C9c: sha-256 over sorted repo-relative paths + NUL + bytes + NUL."""
    src_dir = ROOT / crate_dir / "src"
    files = sorted(
        (path for path in src_dir.rglob("*.rs") if path.is_file()),
        key=lambda path: path.relative_to(ROOT).as_posix(),
    )
    data = bytearray()
    for path in files:
        data.extend(path.relative_to(ROOT).as_posix().encode("utf-8"))
        data.append(0)
        data.extend(path.read_bytes())
        data.append(0)
    return hashlib.sha256(bytes(data)).hexdigest()


def manifest_digest(manifest: dict) -> str:
    body = json.loads(json.dumps(manifest))
    body.pop("manifest_hash", None)
    body.pop("signatures", None)
    return hashlib.sha256(canonical_bytes(body)).hexdigest()


def refresh_manifest(path: Path, llvm_digest: str) -> tuple[str, dict] | None:
    raw = path.read_text(encoding="utf-8")
    manifest = json.loads(raw)
    changed = False
    for entry in manifest.get("tcb_entries", []):
        if entry.get("entry_id") not in LLVM_ENTRY_IDS:
            continue
        content_hash = entry.get("content_hash")
        if not isinstance(content_hash, dict):
            raise SystemExit(
                "FAIL: %s %s has non-object content_hash" % (path, entry.get("entry_id"))
            )
        if (
            content_hash.get("canonicalization_version") != "source-files-sorted"
            or content_hash.get("hash_algorithm") != "sha-256"
        ):
            raise SystemExit(
                "FAIL: %s %s has unexpected content_hash rule"
                % (path, entry.get("entry_id"))
            )
        if content_hash.get("digest") != llvm_digest:
            content_hash["digest"] = llvm_digest
            changed = True
    if not changed:
        return None
    manifest["manifest_hash"]["digest"] = manifest_digest(manifest)
    output = json.dumps(manifest, indent=2, sort_keys=True, ensure_ascii=False) + "\n"
    return output, manifest


def main(arguments: list[str]) -> int:
    check = "--check" in arguments
    paths = [argument for argument in arguments if argument != "--check"]
    if not paths:
        paths = list(DEFAULTS)
    llvm_digest = source_files_digest()
    print("themis-llvm source digest (C9c): %s" % llvm_digest)
    exit_code = 0
    for name in paths:
        path = ROOT / name
        if not path.exists():
            print("FAIL: missing manifest %s" % name, file=sys.stderr)
            exit_code = 1
            continue
        result = refresh_manifest(path, llvm_digest)
        if result is None:
            print("OK unchanged %s" % name)
            continue
        output, manifest = result
        print(
            "REFRESH %s manifest_hash=%s"
            % (name, manifest["manifest_hash"]["digest"])
        )
        if check:
            exit_code = 1
        else:
            path.write_text(output, encoding="utf-8")
    return exit_code


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
