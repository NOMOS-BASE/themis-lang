#!/usr/bin/env python3
"""Run the module-import suite (tests/imports).

Stdlib only. Each case lives under cases/<category>/<name>/ with an
expected.json descriptor. Positive cases are built and executed with
themis-build; negative cases are checked with `themis-build --workspace DIR
--check --diagnostics-json` and compared field-by-field (code, file, line,
column, actual/expected/constraint substrings), and `tir-build-error` cases run
`themis-build --tir` and require a fail-closed error with no artifact. Legacy
cases exercise the existing single-module themis-build path and the legacy
multi-file themis-check path.

Usage:
  python3 tests/imports/run_imports_suite.py [--debug] [--bin-dir DIR]
      [--filter SUBSTR] [--build] [--write-results]

The runner never modifies compiler sources or fixtures. Build artifacts go to
a temporary directory.
"""

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time

SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(SCRIPT_DIR))
CASES = os.path.join(SCRIPT_DIR, "cases")
CATEGORIES = ("positive", "negative", "legacy")


def sha256_file(path):
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(65536), b""):
            digest.update(chunk)
    return digest.hexdigest()


def load_expected(case_dir):
    path = os.path.join(case_dir, "expected.json")
    with open(path, "r", encoding="utf-8") as handle:
        return json.load(handle)


def run_command(argv, cwd=None, timeout=600):
    try:
        proc = subprocess.run(
            argv,
            cwd=cwd,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            timeout=timeout,
        )
        return proc.returncode, proc.stdout, proc.stderr
    except subprocess.TimeoutExpired:
        return 124, "", "TIMEOUT"


def file_matches(actual, expected):
    return actual == expected or actual.endswith("/" + expected)


def match_diagnostics(actual, expected, context):
    problems = []
    if len(actual) != len(expected):
        problems.append(
            f"{context}: expected {len(expected)} diagnostic(s), got {len(actual)}: "
            + "; ".join(f"{d.get('code')} at {d.get('span', {}).get('file')}" for d in actual)
        )
        return problems
    for index, (want, got) in enumerate(zip(expected, actual)):
        tag = f"{context} diagnostic[{index}]"
        if got.get("code") != want["code"]:
            problems.append(f"{tag}: code {got.get('code')!r} != {want['code']!r}")
        span = got.get("span", {})
        if not file_matches(span.get("file", ""), want["file"]):
            problems.append(f"{tag}: file {span.get('file')!r} does not end with {want['file']!r}")
        if "line" in want and span.get("start_line") != want["line"]:
            problems.append(f"{tag}: line {span.get('start_line')} != {want['line']}")
        if "col" in want and span.get("start_col") != want["col"]:
            problems.append(f"{tag}: col {span.get('start_col')} != {want['col']}")
        if "actual_contains" in want and want["actual_contains"] not in got.get("actual", ""):
            problems.append(
                f"{tag}: actual {got.get('actual')!r} lacks {want['actual_contains']!r}"
            )
        if "constraint_contains" in want:
            if not any(want["constraint_contains"] in c for c in got.get("constraints", [])):
                problems.append(
                    f"{tag}: constraints {got.get('constraints')!r} lack {want['constraint_contains']!r}"
                )
        if "expected_contains" in want:
            if not any(want["expected_contains"] in e for e in got.get("expected", [])):
                problems.append(
                    f"{tag}: expected {got.get('expected')!r} lacks {want['expected_contains']!r}"
                )
    return problems


def parse_workspace_json(stdout):
    start = stdout.find("{")
    if start < 0:
        raise ValueError(f"no JSON object in stdout: {stdout[:200]!r}")
    return json.loads(stdout[start:])


def modules_from_stdout(stdout):
    match = re.search(r"modules=([^ ]+)", stdout)
    if match:
        return match.group(1).split(",") if match.group(1) else []
    return None


def modules_from_json(data):
    return data.get("modules", [])


def canonical_json_bytes(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")


def digest_of_bytes(data):
    return {
        "canonicalization_version": "jcs-rfc8785-1",
        "hash_algorithm": "sha-256",
        "digest": hashlib.sha256(data).hexdigest(),
    }


def validate_build_record(record, plan_path, exe, objects_dir, expected, case_dir):
    """Validate a themis.package_build_record.v1 emitted by a separate build."""
    problems = []
    expected_keys = {
        "schema_version", "record_kind", "build_profile", "build_mode",
        "artifact_kind", "entry_module", "link_order", "root", "lock_hash",
        "module_table_hash", "plan_hash", "compiler", "modules", "outputs",
        "record_hash",
    }
    if set(record) != expected_keys:
        problems.append(f"build record keys {sorted(record)}")
    if record.get("schema_version") != "themis.package_build_record.v1":
        problems.append(f"build record schema {record.get('schema_version')!r}")
    if record.get("record_kind") != "package_build_record":
        problems.append(f"build record kind {record.get('record_kind')!r}")
    if record.get("build_mode") != "separate" or record.get("artifact_kind") != "executable":
        problems.append(
            f"build record mode/kind {record.get('build_mode')!r}/{record.get('artifact_kind')!r}"
        )
    compiler = record.get("compiler", {})
    if compiler.get("identity") != "themis-build" or compiler.get("version") != "0.0.1":
        problems.append(f"build record compiler {compiler.get('identity')!r} {compiler.get('version')!r}")
    if compiler.get("opt_level") != "O0":
        problems.append(f"build record opt_level {compiler.get('opt_level')!r}")
    projection = dict(record)
    projection.pop("record_hash", None)
    if record.get("record_hash") != digest_of_bytes(canonical_json_bytes(projection)):
        problems.append("build record record_hash does not match its canonical bytes")
    plan = json.loads(open(plan_path, "rb").read().decode("utf-8"))
    if record.get("plan_hash") != digest_of_bytes(canonical_json_bytes(plan)):
        problems.append("build record plan_hash does not match the emitted build plan")
    outputs = record.get("outputs", {})
    if outputs.get("executable_hash") != digest_of_bytes(open(exe, "rb").read()):
        problems.append("build record executable_hash does not match the executable")
    if outputs.get("object_hash") is not None or outputs.get("merged_tir_hash") is not None:
        problems.append("separate build record carries merged-only output hashes")
    record_modules = record.get("modules", [])
    record_ids = [module.get("module_id") for module in record_modules]
    if record_ids != sorted(record_ids):
        problems.append(f"build record modules not sorted: {record_ids}")
    if set(record_ids) != set(expected.get("modules", [])):
        problems.append(
            f"build record modules {record_ids} != expected {expected.get('modules', [])}"
        )
    plan_modules = {module["module_id"]: module for module in plan.get("modules", [])}
    for module in record_modules:
        module_id = module.get("module_id")
        planned = plan_modules.get(module_id)
        if planned is None:
            problems.append(f"build record module {module_id} has no plan binding")
            continue
        for key in ("package", "package_version", "content_hash", "source_kind",
                    "source_locator", "package_path", "interface_hash"):
            if module.get(key) != planned.get(key):
                problems.append(f"build record module {module_id} {key} differs from the plan")
        for key in ("tir_hash", "object_hash"):
            digest = module.get(key)
            if not isinstance(digest, dict) or set(digest) != {
                "canonicalization_version", "hash_algorithm", "digest"
            }:
                problems.append(f"build record module {module_id} {key} is not a digest record")
        object_path = os.path.join(objects_dir, f"{module_id}.o")
        if not os.path.isfile(object_path):
            problems.append(f"build record module {module_id} object is missing")
        elif module.get("object_hash") != digest_of_bytes(open(object_path, "rb").read()):
            problems.append(f"build record module {module_id} object_hash does not match the object")
    if case_dir in json.dumps(record, sort_keys=True):
        problems.append("build record leaks the case directory path")
    return problems


def workspace_build(build_bin, workspace, workdir, name="app", extra=None):
    exe = os.path.join(workdir, name)
    tir = os.path.join(workdir, "program.tir.json")
    plan = os.path.join(workdir, "program.build-plan.txt")
    argv = [
        build_bin,
        "--workspace",
        workspace,
        "--emit-tir",
        tir,
        "--emit-build-plan",
        plan,
        "-o",
        exe,
    ] + (extra or [])
    code, out, err = run_command(argv)
    return code, out, err, exe, tir, plan


def run_case(category, name, case_dir, expected, bins, work_root):
    workdir = os.path.join(work_root, f"{category}_{name}")
    os.makedirs(workdir, exist_ok=True)
    kind = expected["kind"]
    problems = []
    evidence = []
    entry_extra = []
    if expected.get("entry"):
        entry_extra = ["--entry", expected["entry"]]
    workspace = case_dir
    if expected.get("workspace"):
        workspace = os.path.join(case_dir, expected["workspace"])
    extra_args = [arg.replace("{case}", case_dir) for arg in expected.get("args", [])]
    entry_extra = entry_extra + extra_args

    if kind == "run":
        code, out, err, exe, tir, plan = workspace_build(
            bins["build"], workspace, workdir, extra=entry_extra
        )
        if code != 0:
            return [f"build failed exit {code}: {err.strip()[:800]}"], evidence
        modules = modules_from_stdout(out)
        if "modules" in expected and modules != expected["modules"]:
            problems.append(f"module order {modules} != {expected['modules']}")
        evidence.append("modules=" + ",".join(modules or []))
        run_code, run_out, run_err = run_command([exe], timeout=120)
        if run_code != expected["exit"]:
            problems.append(f"run exit {run_code} != {expected['exit']}")
        evidence.append(f"exit={run_code}")
        evidence.append("tir=" + sha256_file(tir)[:16])
        if expected.get("module_tir"):
            module_dirs = []
            for suffix in ("modules1", "modules2"):
                module_dir = os.path.join(workdir, suffix)
                code, module_out, module_err = run_command(
                    [
                        bins["build"],
                        "--workspace",
                        workspace,
                        "--check",
                        "--emit-module-tir",
                        module_dir,
                    ]
                    + entry_extra
                )
                if code != 0:
                    return [
                        f"per-module TIR emission failed exit {code}: {module_err.strip()[:600]}"
                    ], evidence
                module_dirs.append(module_dir)
            module_files = sorted(os.listdir(module_dirs[0]))
            want_modules = expected.get("modules", [])
            expected_files = [module_id + ".tir.json" for module_id in want_modules]
            if module_files != sorted(expected_files):
                problems.append(f"per-module TIR files {module_files} != {sorted(expected_files)}")
            for name in module_files:
                first = os.path.join(module_dirs[0], name)
                second = os.path.join(module_dirs[1], name)
                if not os.path.isfile(second) or sha256_file(first) != sha256_file(second):
                    problems.append(f"per-module TIR {name} differs across two runs")
                tir_check = bins.get("tir_check")
                if tir_check and os.path.isfile(tir_check):
                    check_code, check_out, check_err = run_command(
                        [tir_check, "--document", first]
                    )
                    if check_code != 0:
                        problems.append(
                            f"tir-check rejected per-module TIR {name}: "
                            f"{(check_out + check_err).strip()[:300]}"
                        )
            evidence.append("module-tir=" + ",".join(want_modules))
        if expected.get("separate"):
            separations = []
            records = []
            for suffix in ("sep1", "sep2"):
                sep_dir = os.path.join(workdir, suffix)
                os.makedirs(sep_dir, exist_ok=True)
                objects_dir = os.path.join(sep_dir, "objects")
                plan_json = os.path.join(sep_dir, "build-plan.json")
                sep_exe = os.path.join(sep_dir, "app")
                record_json = os.path.join(sep_dir, "build-record.json")
                record_args = ["--emit-build-record", record_json] if expected.get("build_record") else []
                code, sep_out, sep_err = run_command(
                    [
                        bins["build"],
                        "--workspace",
                        workspace,
                        "--separate",
                        "--emit-module-objects",
                        objects_dir,
                        "--emit-build-plan-json",
                        plan_json,
                        "-o",
                        sep_exe,
                    ]
                    + record_args
                    + entry_extra
                )
                if code != 0:
                    return [
                        f"separate build failed exit {code}: {sep_err.strip()[:700]}"
                    ], evidence
                sep_modules = modules_from_stdout(sep_out)
                if "modules" in expected and sep_modules != expected["modules"]:
                    problems.append(f"separate module order {sep_modules} != {expected['modules']}")
                separations.append((sep_exe, objects_dir, plan_json))
                if expected.get("build_record"):
                    records.append(record_json)
            sep_run, _, _ = run_command([separations[0][0]], timeout=120)
            if sep_run != expected["exit"]:
                problems.append(f"separate run exit {sep_run} != {expected['exit']}")
            if sha256_file(separations[0][0]) != sha256_file(separations[1][0]):
                problems.append("separate executables differ between two builds")
            if sha256_file(separations[0][2]) != sha256_file(separations[1][2]):
                problems.append("build plans differ between two builds")
            obj_names_1 = sorted(os.listdir(separations[0][1]))
            obj_names_2 = sorted(os.listdir(separations[1][1]))
            if obj_names_1 != obj_names_2:
                problems.append(f"separate object sets differ: {obj_names_1} vs {obj_names_2}")
            for name in obj_names_1:
                if not name.endswith(".o"):
                    continue
                if sha256_file(os.path.join(separations[0][1], name)) != sha256_file(
                    os.path.join(separations[1][1], name)
                ):
                    problems.append(f"separate object {name} differs between two builds")
            if expected.get("build_record"):
                if len(records) != 2 or not all(os.path.isfile(path) for path in records):
                    problems.append("separate build records were not emitted")
                elif sha256_file(records[0]) != sha256_file(records[1]):
                    problems.append("separate build records differ between two builds")
                else:
                    record = json.loads(open(records[0], "rb").read().decode("utf-8"))
                    problems.extend(
                        validate_build_record(
                            record,
                            separations[0][2],
                            separations[0][0],
                            separations[0][1],
                            expected,
                            case_dir,
                        )
                    )
                    evidence.append("build-record=yes")
            evidence.append("separate=yes")
        if expected.get("deterministic"):
            second = os.path.join(workdir, "rebuild")
            os.makedirs(second, exist_ok=True)
            code2, out2, err2, exe2, tir2, plan2 = workspace_build(
                bins["build"], workspace, second, extra=entry_extra
            )
            if code2 != 0:
                problems.append(f"second build failed exit {code2}: {err2.strip()[:400]}")
            else:
                for label, first, other in (
                    ("tir", tir, tir2),
                    ("build-plan", plan, plan2),
                    ("executable", exe, exe2),
                ):
                    if sha256_file(first) != sha256_file(other):
                        problems.append(
                            f"determinism: {label} bytes differ between two builds "
                            f"({sha256_file(first)[:16]} vs {sha256_file(other)[:16]})"
                        )
                evidence.append("deterministic=yes")

    elif kind == "tir-equal":
        tirs = []
        plans = []
        exes = []
        module_lists = []
        for variant in expected["workspaces"]:
            variant_dir = os.path.join(workdir, variant)
            os.makedirs(variant_dir, exist_ok=True)
            workspace = os.path.join(case_dir, variant)
            code, out, err, exe, tir, plan = workspace_build(
                bins["build"], workspace, variant_dir, extra=entry_extra
            )
            if code != 0:
                return [f"variant {variant} build failed exit {code}: {err.strip()[:600]}"], evidence
            tirs.append(tir)
            plans.append(plan)
            exes.append(exe)
            module_lists.append(modules_from_stdout(out))
        if any(modules != expected.get("modules") for modules in module_lists):
            problems.append(f"module order {module_lists} != {expected.get('modules')}")
        for label, files in (("tir", tirs), ("build-plan", plans), ("executable", exes)):
            hashes = [sha256_file(path) for path in files]
            if len(set(hashes)) != 1:
                problems.append(
                    f"{label} bytes differ across import orders: "
                    + ", ".join(h[:16] for h in hashes)
                )
        run_code, _, _ = run_command([exes[0]], timeout=120)
        if run_code != expected["exit"]:
            problems.append(f"run exit {run_code} != {expected['exit']}")
        evidence.append("modules=" + ",".join(module_lists[0] or []))
        evidence.append(f"exit={run_code}")
        evidence.append("tir=" + sha256_file(tirs[0])[:16])
        evidence.append("executable-equal=yes")
        entry_extra = ["--entry", expected["entry"]] if expected.get("entry") else []
        if expected.get("module_tir"):
            module_dirs = []
            for variant in expected["workspaces"]:
                variant_dir = os.path.join(workdir, variant + "-mt")
                os.makedirs(variant_dir, exist_ok=True)
                module_dir = os.path.join(variant_dir, "modules")
                code, module_out, module_err = run_command(
                    [
                        bins["build"],
                        "--workspace",
                        os.path.join(case_dir, variant),
                        "--check",
                        "--emit-module-tir",
                        module_dir,
                    ]
                    + entry_extra
                )
                if code != 0:
                    return [
                        f"per-module TIR emission for {variant} failed exit {code}: "
                        f"{module_err.strip()[:600]}"
                    ], evidence
                module_dirs.append(module_dir)
            module_files = sorted(os.listdir(module_dirs[0]))
            want_modules = expected.get("modules", [])
            expected_files = sorted(module_id + ".tir.json" for module_id in want_modules)
            if module_files != expected_files:
                problems.append(f"per-module TIR files {module_files} != {expected_files}")
            for name in module_files:
                first = os.path.join(module_dirs[0], name)
                for module_dir in module_dirs[1:]:
                    other = os.path.join(module_dir, name)
                    if not os.path.isfile(other) or sha256_file(first) != sha256_file(other):
                        problems.append(f"per-module TIR {name} differs across import orders")
                tir_check = bins.get("tir_check")
                if tir_check and os.path.isfile(tir_check):
                    check_code, check_out, check_err = run_command([tir_check, "--document", first])
                    if check_code != 0:
                        problems.append(
                            f"tir-check rejected per-module TIR {name}: "
                            f"{(check_out + check_err).strip()[:300]}"
                        )
            evidence.append("module-tir=" + ",".join(want_modules))
        if expected.get("separate"):
            separations = []
            for variant in expected["workspaces"]:
                variant_dir = os.path.join(workdir, variant + "-sep")
                os.makedirs(variant_dir, exist_ok=True)
                objects_dir = os.path.join(variant_dir, "objects")
                plan_json = os.path.join(variant_dir, "build-plan.json")
                sep_exe = os.path.join(variant_dir, "app")
                code, sep_out, sep_err = run_command(
                    [
                        bins["build"],
                        "--workspace",
                        os.path.join(case_dir, variant),
                        "--separate",
                        "--emit-module-objects",
                        objects_dir,
                        "--emit-build-plan-json",
                        plan_json,
                        "-o",
                        sep_exe,
                    ]
                    + entry_extra
                )
                if code != 0:
                    return [
                        f"separate build for {variant} failed exit {code}: "
                        f"{sep_err.strip()[:700]}"
                    ], evidence
                sep_modules = modules_from_stdout(sep_out)
                if "modules" in expected and sep_modules != expected["modules"]:
                    problems.append(
                        f"separate module order for {variant} {sep_modules} != {expected['modules']}"
                    )
                separations.append((sep_exe, objects_dir, plan_json))
            sep_run, _, _ = run_command([separations[0][0]], timeout=120)
            if sep_run != expected["exit"]:
                problems.append(f"separate run exit {sep_run} != {expected['exit']}")
            for label, index in (("executables", 0), ("build plans", 2)):
                hashes = [sha256_file(item[index]) for item in separations]
                if len(set(hashes)) != 1:
                    problems.append(f"separate {label} differ across import orders")
            object_sets = [sorted(os.listdir(item[1])) for item in separations]
            if any(items != object_sets[0] for items in object_sets[1:]):
                problems.append(f"separate object sets differ across import orders: {object_sets}")
            for name in object_sets[0]:
                if not name.endswith(".o"):
                    continue
                hashes = [sha256_file(os.path.join(item[1], name)) for item in separations]
                if len(set(hashes)) != 1:
                    problems.append(f"separate object {name} differs across import orders")
            evidence.append("separate=yes")

    elif kind == "check-error":
        check_workspace = case_dir
        if expected.get("workspace"):
            check_workspace = os.path.join(case_dir, expected["workspace"])
        check_args = [
            arg.replace("{case}", case_dir) for arg in expected.get("args", [])
        ]
        argv = [
            bins["build"],
            "--workspace",
            check_workspace,
            "--check",
            "--diagnostics-json",
        ] + check_args
        code, out, err = run_command(argv)
        if code != 1:
            return [f"check exit {code} != 1 (stderr: {err.strip()[:400]})"], evidence
        try:
            data = parse_workspace_json(out)
        except Exception as error:  # noqa: BLE001
            return [f"cannot parse diagnostics JSON: {error}"], evidence
        if data.get("ok"):
            problems.append("diagnostics JSON reports ok=true")
        problems.extend(
            match_diagnostics(data.get("diagnostics", []), expected["diagnostics"], "workspace")
        )
        evidence.append("diagnostics=" + ",".join(d["code"] for d in expected["diagnostics"]))

    elif kind == "tir-build-error":
        # Negative backend/lowering case: a validated TIR document with an
        # external-reference form that must fail closed before producing an
        # artifact (for example an external enum with no local layout witness).
        tir_path = os.path.join(case_dir, expected.get("tir", "input.tir.json"))
        exe = os.path.join(workdir, "app")
        code, out, err = run_command([bins["build"], "--tir", tir_path, "-o", exe])
        combined = out + "\n" + err
        if code == 0:
            problems.append("TIR build unexpectedly exited 0")
        if os.path.exists(exe):
            problems.append("TIR build produced an artifact despite the error")
        for needle in expected.get("stderr_contains", []):
            if needle not in combined:
                problems.append(
                    f"build output lacks {needle!r}: {combined.strip()[:500]}"
                )
        evidence.append("build-error=" + expected.get("label", "rejected"))

    elif kind == "legacy-build-run":
        source = expected["source"]
        exe = os.path.join(workdir, "app")
        code, out, err = run_command([bins["build"], source, "-o", exe], cwd=case_dir)
        if code != 0:
            return [f"legacy build failed exit {code}: {err.strip()[:500]}"], evidence
        run_code, _, _ = run_command([exe], timeout=120)
        if run_code != expected["exit"]:
            problems.append(f"run exit {run_code} != {expected['exit']}")
        evidence.append(f"exit={run_code}")

    elif kind == "legacy-check-ok":
        files = [os.path.join(case_dir, rel) for rel in expected["files"]]
        code, out, err = run_command([bins["check"], "--check"] + files)
        if code != 0:
            problems.append(f"legacy check exit {code}: {err.strip()[:500]}")
        evidence.append("ok")
        _ = out

    elif kind == "legacy-check-error":
        files = [os.path.join(case_dir, rel) for rel in expected["files"]]
        code, out, err = run_command([bins["check"], "--json", "--check"] + files)
        if code != 1:
            problems.append(f"legacy check exit {code} != 1: {err.strip()[:400]}")
        try:
            data = json.loads(out)
        except Exception as error:  # noqa: BLE001
            return [f"cannot parse themis-check JSON: {error}"], evidence
        problems.extend(
            match_diagnostics(data.get("diagnostics", []), expected["diagnostics"], "legacy")
        )
        evidence.append("diagnostics=" + ",".join(d["code"] for d in expected["diagnostics"]))

    else:
        problems.append(f"unknown expected.json kind {kind!r}")
    return problems, evidence


def discover():
    cases = []
    for category in CATEGORIES:
        category_dir = os.path.join(CASES, category)
        if not os.path.isdir(category_dir):
            continue
        for name in sorted(os.listdir(category_dir)):
            case_dir = os.path.join(category_dir, name)
            if os.path.isdir(case_dir):
                cases.append((category, name, case_dir))
    return cases


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin-dir", default=None)
    parser.add_argument("--debug", action="store_true")
    parser.add_argument("--build", action="store_true")
    parser.add_argument("--filter", default=None)
    parser.add_argument("--write-results", action="store_true")
    args = parser.parse_args()

    profile = "debug" if args.debug else "release"
    bin_dir = args.bin_dir or os.path.join(ROOT, "compiler", "target", profile)
    build_bin = os.path.join(bin_dir, "themis-build")
    check_bin = os.path.join(bin_dir, "themis-check")
    if args.build:
        cargo = shutil.which("cargo") or os.path.expanduser("~/.cargo/bin/cargo")
        profile_args = [] if args.debug else ["--release"]
        for package, binary in (
            ("themis-llvm", "themis-build"),
            ("themis-typeck", "themis-check"),
            ("themis-tir-check", "tir-check"),
        ):
            proc = subprocess.run(
                [cargo, "build", "-p", package, "--bin", binary] + profile_args,
                cwd=os.path.join(ROOT, "compiler"),
            )
            if proc.returncode != 0:
                print(f"cargo build failed for {binary}", file=sys.stderr)
                return 1
    for binary in (build_bin, check_bin):
        if not os.path.isfile(binary):
            print(
                f"missing binary {binary}; build with `cargo build -p themis-llvm --bin themis-build "
                f"-p themis-typeck --bin themis-check --release` or pass --build",
                file=sys.stderr,
            )
            return 2
    tir_check_bin = os.path.join(bin_dir, "tir-check")
    bins = {"build": build_bin, "check": check_bin}
    if os.path.isfile(tir_check_bin):
        bins["tir_check"] = tir_check_bin

    cases = discover()
    if args.filter:
        cases = [case for case in cases if args.filter in f"{case[0]}/{case[1]}"]
    work_root = tempfile.mkdtemp(prefix="themis-imports-")
    results = []
    try:
        for category, name, case_dir in cases:
            label = f"{category}/{name}"
            try:
                expected = load_expected(case_dir)
            except Exception as error:  # noqa: BLE001
                results.append((label, "?", ["cannot read expected.json: " + str(error)], []))
                continue
            problems, evidence = run_case(category, name, case_dir, expected, bins, work_root)
            results.append((label, expected["kind"], problems, evidence))
            status = "PASS" if not problems else "FAIL"
            print(f"{status} {label} [{expected['kind']}] {' '.join(evidence)}")
            for problem in problems:
                print(f"    {problem}")
    finally:
        shutil.rmtree(work_root, ignore_errors=True)

    passed = sum(1 for _, _, problems, _ in results if not problems)
    failed = len(results) - passed
    print(f"\n{passed}/{len(results)} cases passed, {failed} failed ({profile} binaries)")
    if args.write_results:
        write_results(results, profile, bin_dir)
    return 0 if failed == 0 else 1


def write_results(results, profile, bin_dir):
    try:
        commit = subprocess.run(
            ["git", "rev-parse", "--short", "HEAD"],
            cwd=ROOT,
            stdout=subprocess.PIPE,
            text=True,
        ).stdout.strip()
    except Exception:  # noqa: BLE001
        commit = "unknown"
    passed = sum(1 for _, _, problems, _ in results if not problems)
    lines = []
    lines.append("# tests/imports results")
    lines.append("")
    lines.append(
        "Recorded run of `python3 tests/imports/run_imports_suite.py --write-results`."
    )
    lines.append("")
    lines.append(f"- Base commit: `{commit}`")
    lines.append(f"- Binary profile: `{profile}` (`{os.path.relpath(bin_dir, ROOT)}`)")
    lines.append(f"- Recorded (UTC): {time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())}")
    lines.append(f"- Cases: {passed}/{len(results)} passed")
    lines.append("")
    lines.append("| Case | Kind | Result | Evidence |")
    lines.append("|---|---|---|---|")
    for label, kind, problems, evidence in results:
        status = "PASS" if not problems else "FAIL"
        detail = "; ".join(evidence) if not problems else "; ".join(problems)
        detail = detail.replace("|", "\\|")
        lines.append(f"| `{label}` | {kind} | {status} | {detail} |")
    lines.append("")
    lines.append("## What each group covers")
    lines.append("")
    lines.append("- `positive/`: contributions from `themis-build --workspace`; exit codes are the value returned by `themis_main`. `two_module_fn`, `three_module_chain`, `import_values`, `import_types`, `alias_disambiguation`, `manifest_modules` and `entry_flag` rebuild twice and require byte-identical TIR, build plan and executable. `import_order_independent` builds two workspaces whose import declaration orders differ and requires identical TIR, plan, executable and module order. `external_enum_order` builds a two-provider external-enum workspace in both import orders and requires identical TIR, plan, executable and per-module TIR/objects; `external_enum_collision` pins the prefixed local fallback when an imported enum name collides with a local enum. `package_local_import` (development lock, `local_path` dependency) and `package_store_import` (release lock, verified content-addressed store entry) are canonical package workspaces resolved through `themis-pkg`'s module table; they rebuild deterministically and emit per-module TIR and `--separate` artifacts.")
    lines.append("- `negative/`: exact `MOD-ERR-*` / parser / type-checker diagnostics from the workspace driver, asserted as code + file + line + column + actual/expected/constraint substrings using `--diagnostics-json`. The `package_*` cases cover missing lock, duplicate module ID across packages, module header ID mismatch, missing listed module file and stale lock. `separate_third_module_type` pins the remaining third-module provider-type limit (`MOD-ERR-UNSUPPORTED`); `external_enum_missing_witness` is a `tir-build-error` case where a hand-written external enum TIR with no local layout witness fails lowering with `LLVM-E-ABI` and produces no artifact.")
    lines.append("- `legacy/`: the existing single-file `themis-build` path and legacy multi-file unqualified `themis-check FILE...` behavior remain unchanged. `negative/legacy_import_rejected` records that legacy checking refuses to silently ignore an import declaration.")
    lines.append("")
    lines.append("Not run here: full conformance, mutation, stdlib, selfhost and release gates.")
    lines.append("")
    path = os.path.join(SCRIPT_DIR, "RESULTS.md")
    with open(path, "w", encoding="utf-8") as handle:
        handle.write("\n".join(lines))


if __name__ == "__main__":
    sys.exit(main())
