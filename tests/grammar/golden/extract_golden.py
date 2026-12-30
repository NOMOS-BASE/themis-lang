#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Regenerate and verify the tracked golden corpus for the parser tests.

Source data lives in the untracked experiment bundle (see .gitignore):
  - experiments/grammar-v1/tasks/full/T*.json  (96 tasks)
  - experiments/grammar-v1/tasks/pilot/T*.json (12 tasks)
  - experiments/grammar-v1/tools/samples.json
  - experiments/grammar-v1/tools/rejects.json

Only the fields the parser tests read are copied:
  - task JSON: golden.C2 and golden_canonical_text.C2, written to
    tasks/<group>/<task_id>.json as
    {"golden":{"C2":...},"golden_canonical_text":{"C2":...},"task_id":"..."}
    (keys sorted, ASCII, one line).
  - tools/*.json are copied verbatim (their C2 key is what the tests read).

Usage:
  python3 tests/grammar/golden/extract_golden.py           # regenerate + verify
  python3 tests/grammar/golden/extract_golden.py --verify  # verify only

Exit code is 0 when the manifest matches the files on disk, 1 otherwise.
"""

import hashlib
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
EXP_ROOT = os.path.join(REPO_ROOT, "experiments", "grammar-v1")
TOOLS = ("samples.json", "rejects.json")
GROUPS = ("full", "pilot")


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def write_if_changed(path, data):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    if os.path.exists(path):
        with open(path, "rb") as handle:
            if handle.read() == data:
                return
    with open(path, "wb") as handle:
        handle.write(data)


def derive_task(path):
    with open(path, "r", encoding="ascii") as handle:
        source = json.load(handle)
    task_id = source.get("task_id")
    if not isinstance(task_id, str) or not task_id:
        raise ValueError("missing task_id in %s" % path)
    golden = source.get("golden", {})
    canonical = source.get("golden_canonical_text", {})
    if "C2" not in golden:
        raise ValueError("missing golden.C2 in %s" % path)
    if "C2" not in canonical:
        raise ValueError("missing golden_canonical_text.C2 in %s" % path)
    derived = {
        "golden": {"C2": golden["C2"]},
        "golden_canonical_text": {"C2": canonical["C2"]},
        "task_id": task_id,
    }
    text = json.dumps(derived, sort_keys=True, ensure_ascii=True,
                      separators=(",", ":")) + "\n"
    return task_id, text.encode("ascii")


def regenerate():
    for group in GROUPS:
        src_dir = os.path.join(EXP_ROOT, "tasks", group)
        if not os.path.isdir(src_dir):
            raise SystemExit("missing source directory: %s" % src_dir)
        dst_dir = os.path.join(HERE, "tasks", group)
        expected = set()
        for name in sorted(os.listdir(src_dir)):
            if not (name.startswith("T") and name.endswith(".json")):
                continue
            task_id, data = derive_task(os.path.join(src_dir, name))
            out_name = task_id + ".json"
            expected.add(out_name)
            write_if_changed(os.path.join(dst_dir, out_name), data)
        if os.path.isdir(dst_dir):
            for name in os.listdir(dst_dir):
                if name not in expected:
                    os.remove(os.path.join(dst_dir, name))
    tools_dst = os.path.join(HERE, "tools")
    for name in TOOLS:
        src = os.path.join(EXP_ROOT, "tools", name)
        if not os.path.isfile(src):
            raise SystemExit("missing source file: %s" % src)
        with open(src, "rb") as handle:
            data = handle.read()
        write_if_changed(os.path.join(tools_dst, name), data)
    write_manifest()


def collect_files():
    paths = []
    for group in GROUPS:
        base = os.path.join("tasks", group)
        d = os.path.join(HERE, base)
        if os.path.isdir(d):
            for name in os.listdir(d):
                if name.startswith("T") and name.endswith(".json"):
                    paths.append(base + "/" + name)
    for name in TOOLS:
        rel = "tools/" + name
        if os.path.isfile(os.path.join(HERE, rel)):
            paths.append(rel)
    paths.sort()
    return paths


def write_manifest():
    entries = [{"path": rel, "sha256": sha256_file(os.path.join(HERE, rel))}
               for rel in collect_files()]
    manifest = {"files": entries, "total": len(entries)}
    data = (json.dumps(manifest, sort_keys=True, indent=2, ensure_ascii=True)
            + "\n").encode("ascii")
    write_if_changed(os.path.join(HERE, "MANIFEST.json"), data)
    return manifest


def verify():
    manifest_path = os.path.join(HERE, "MANIFEST.json")
    with open(manifest_path, "r", encoding="ascii") as handle:
        manifest = json.load(handle)
    entries = manifest.get("files", [])
    errors = []
    listed = set()
    for entry in entries:
        rel = entry["path"]
        listed.add(rel)
        full = os.path.join(HERE, rel)
        if not os.path.isfile(full):
            errors.append("missing: %s" % rel)
            continue
        actual = sha256_file(full)
        if actual != entry["sha256"]:
            errors.append("sha256 mismatch: %s" % rel)
    on_disk = set(collect_files())
    for rel in sorted(on_disk - listed):
        errors.append("unlisted file: %s" % rel)
    if manifest.get("total") != len(entries):
        errors.append("total field %r != %d entries" % (manifest.get("total"), len(entries)))
    if len(entries) != 110:
        errors.append("expected 110 files, manifest has %d" % len(entries))
    if errors:
        for line in errors:
            print("ERROR: " + line)
        print("MANIFEST FAILED")
        return 1
    manifest_sha = sha256_file(manifest_path)
    print("MANIFEST OK: %d files, MANIFEST.json sha256 %s" % (len(entries), manifest_sha))
    return 0


def main():
    args = sys.argv[1:]
    verify_only = False
    for arg in args:
        if arg == "--verify":
            verify_only = True
        elif arg in ("-h", "--help"):
            print("usage: extract_golden.py [--verify]")
            return 0
        else:
            print("unknown argument: %s" % arg)
            return 2
    if not verify_only:
        if os.path.isdir(EXP_ROOT):
            regenerate()
            files = collect_files()
            print("wrote %d files under %s" % (len(files), HERE))
        else:
            print("experiments/ not present; skipping regeneration")
    return verify()


if __name__ == "__main__":
    sys.exit(main())
