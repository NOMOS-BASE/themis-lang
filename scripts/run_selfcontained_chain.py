#!/usr/bin/env python3
"""Independent R9 bootstrap-chain verifier and clean-environment acceptance harness.

The verifier takes a starting compiler (the full seed chain calls it C0), compiler
source, and optional expected C1/C2/C3 artifacts, then runs:

    C0 --compile(source)--> C1
    C1 --compile(source)--> C2
    C2 --compile(source)--> C3

It audits every produced compiler and application with
`scripts/audit-selfcontained.py`, executes applications produced by every stage
in a stripped environment, compares hashes and outputs, and records provenance,
the dependency graph, audits and clean-environment status. It fails closed on a
compile failure, a forbidden dependency, an external tool invocation token, a
missing signature, an audit failure, a hash mismatch, a fixed-point mismatch, or
an application output mismatch.

Roles and gating:
  * `--stage0` paths are provenance inputs. The full seed chain records them;
    they are audited for information only and are allowed to depend on the
    bootstrap toolchain.
  * `--c0` is the starting compiler. In the full chain it is the seed-built C0.
    Its audit is recorded but is not gating, because a transitional seed
    compiler may still run on the legacy host runtime. In a clean-VM
    self-reproduction run, pass a self-contained compiler as `--c0` and omit
    `--stage0`.
  * C1, C2, C3 and every produced application are gated: the audit must pass
    with no dependency allowlist for compilers, and applications may use only an
    explicit Tier B allowlist.

CLI contract expected from a compiler (documented in README.md):

    <compiler> compile <source> -o <output>

`<source>` is one path: a Themis source file or a source directory. `<output>`
is a native Mach-O executable; for the compiler-source input it is the next
compiler, and for a fixture input it is the application. Exit 0 means success;
no stdout is required; stderr is for diagnostics only. The compiler must not
invoke another compiler, assembler, linker, signer, interpreter or stage0, and
must not require repository files or environment variables. `--compile-arg`
appends optional extra arguments after `-o <output>`; the default contract uses
none.

Self-test mode builds synthetic, self-contained Mach-O mock compilers and
scripts. It is plumbing evidence only and is explicitly not C1/C2/C3 or release
evidence. See tests/selfcontained-audit/README.md and RESULTS.md.
"""

from __future__ import annotations

import argparse
import hashlib
import importlib.util
import json
import os
import platform
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
AUDIT_TOOL = ROOT / "scripts" / "audit-selfcontained.py"
DEFAULT_FIXTURE = ROOT / "examples" / "hello.themis"
CHAIN_SCHEMA = "themis.selfcontained_chain.v0.1"
FIXTURE_MANIFEST_SCHEMA = "themis.selfcontained_chain.fixtures.v1"
DEFAULT_FIXTURE_EXIT = 42


def _load_audit_module():
    name = "themis_selfcontained_audit_for_chain"
    spec = importlib.util.spec_from_file_location(name, AUDIT_TOOL)
    if spec is None or spec.loader is None:
        raise RuntimeError("cannot load %s" % AUDIT_TOOL)
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


AUDIT_MOD = _load_audit_module()


# ---------------------------------------------------------------------------
# Small helpers
# ---------------------------------------------------------------------------


def _sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def _sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def _short(text: str, limit: int = 400) -> str:
    text = " ".join(str(text).strip().split())
    return text if len(text) <= limit else text[: limit - 3] + "..."


def _safe_path(path: Path) -> str:
    """Prefer a repository-relative path; otherwise return the basename."""
    try:
        return str(Path(path).resolve().relative_to(ROOT))
    except ValueError:
        return Path(path).name


def _hash_path(path: Path) -> dict:
    path = Path(path)
    if path.is_dir():
        digest = hashlib.sha256()
        count = 0
        for item in sorted(p for p in path.rglob("*") if p.is_file()):
            rel = item.relative_to(path).as_posix()
            digest.update(rel.encode("utf-8"))
            digest.update(b"\x00")
            digest.update(_sha256_file(item).encode("ascii"))
            digest.update(b"\n")
            count += 1
        return {
            "kind": "directory",
            "path": _safe_path(path),
            "files": count,
            "sha256": digest.hexdigest(),
        }
    data = path.read_bytes()
    return {
        "kind": "file",
        "path": _safe_path(path),
        "size": len(data),
        "sha256": _sha256_bytes(data),
    }


def _sanitize(value, prefixes):
    if isinstance(value, str):
        for prefix in prefixes:
            if prefix:
                value = value.replace(prefix, "<work>")
        return value
    if isinstance(value, list):
        return [_sanitize(item, prefixes) for item in value]
    if isinstance(value, dict):
        return {key: _sanitize(item, prefixes) for key, item in value.items()}
    return value


def _git_provenance() -> dict:
    revision = None
    dirty = None
    try:
        rev = subprocess.run(
            ["git", "-C", str(ROOT), "rev-parse", "HEAD"],
            capture_output=True,
            text=True,
            timeout=20,
        )
        if rev.returncode == 0:
            revision = rev.stdout.strip()
        status = subprocess.run(
            ["git", "-C", str(ROOT), "status", "--porcelain"],
            capture_output=True,
            text=True,
            timeout=20,
        )
        if status.returncode == 0:
            dirty = bool(status.stdout.strip())
    except (OSError, subprocess.TimeoutExpired):
        pass
    return {"revision": revision, "working_tree_dirty": dirty}


def _error(report: dict, code: str, message: str) -> None:
    report["errors"].append({"code": code, "message": message})


def _warn(report: dict, code: str, message: str) -> None:
    report["warnings"].append({"code": code, "message": message})


# ---------------------------------------------------------------------------
# Audit / scan subprocess wrappers
# ---------------------------------------------------------------------------


def _run_audit(
    artifact: Path,
    label: str,
    *,
    gating: bool,
    no_tamper: bool = False,
    tamper_exec: bool = False,
    allow_dylibs=(),
    allow_undefined=(),
    allow_strings=(),
    timeout: int = 300,
) -> dict:
    cmd = [sys.executable, str(AUDIT_TOOL), "audit", "--artifact", str(artifact), "--json"]
    if no_tamper:
        cmd.append("--no-tamper")
    if tamper_exec:
        cmd.append("--tamper-exec")
    for value in allow_dylibs:
        cmd += ["--allow-dylib", value]
    for value in allow_undefined:
        cmd += ["--allow-undefined", value]
    for value in allow_strings:
        cmd += ["--allow-string", value]
    try:
        proc = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True, timeout=timeout)
    except (OSError, subprocess.TimeoutExpired) as exc:
        return {
            "label": label,
            "gating": gating,
            "ok": False,
            "returncode": None,
            "tool_error": _short(str(exc)),
            "audit": None,
        }
    try:
        document = json.loads(proc.stdout)
    except (json.JSONDecodeError, TypeError):
        document = None
    if isinstance(document, dict):
        # The audit document carries the artifact path inside its artifacts list.
        # Normalize it to the chain label so reports are independent of the
        # temporary or user output directory.
        for item in document.get("artifacts", []):
            if isinstance(item, dict):
                item["artifact"] = label
    gate_ok = proc.returncode == 0 and isinstance(document, dict) and bool(document.get("ok"))
    return {
        "label": label,
        "gating": gating,
        "ok": gate_ok,
        "returncode": proc.returncode,
        "tool_error": _short(proc.stderr) if proc.returncode not in (0, 1) else "",
        "audit": document,
    }


def _run_scan(sources, excludes=(), allow_tokens=(), timeout: int = 120) -> dict:
    cmd = [sys.executable, str(AUDIT_TOOL), "scan", "--json"]
    for source in sources:
        cmd += ["--source", str(source)]
    for value in excludes:
        cmd += ["--exclude-source", value]
    for value in allow_tokens:
        cmd += ["--allow-source-token", value]
    try:
        proc = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True, timeout=timeout)
    except (OSError, subprocess.TimeoutExpired) as exc:
        return {"ok": False, "tool_error": _short(str(exc)), "findings": []}
    try:
        document = json.loads(proc.stdout)
    except (json.JSONDecodeError, TypeError):
        document = None
    scan = document.get("source_scan") if isinstance(document, dict) else None
    if not isinstance(scan, dict):
        return {"ok": False, "tool_error": _short(proc.stderr or proc.stdout), "findings": []}
    scan["ok"] = proc.returncode == 0 and bool(scan.get("ok"))
    return scan


# ---------------------------------------------------------------------------
# Compilation and execution in a stripped environment
# ---------------------------------------------------------------------------


def _clean_env_facts(workdir: Path) -> tuple:
    env, empty_bin = AUDIT_MOD.build_clean_env(workdir)
    resolved = {
        tool: shutil.which(tool, path=env["PATH"]) is not None
        for tool in AUDIT_MOD.FORBIDDEN_TOOL_NAMES
    }
    facts = {
        "env_keys": sorted(env.keys()),
        "path_entry_count": 1,
        "path_is_empty_directory": not any(empty_bin.iterdir()),
        "forbidden_tools_resolvable": resolved,
        "path_contains_forbidden_tools": any(resolved.values()),
    }
    return env, facts


def _compile_clean(
    compiler: Path,
    source: Path,
    dest: Path,
    *,
    compile_args=(),
    timeout: int = 300,
    work_root: Path,
) -> dict:
    workdir = Path(tempfile.mkdtemp(prefix="compile-", dir=str(work_root)))
    result = {
        "ok": False,
        "compiler": _safe_path(compiler),
        "source": _safe_path(source),
        "compile_args": list(compile_args),
        "argv": None,
        "compile_exit": None,
        "timed_out": False,
        "stdout": "",
        "stderr": "",
        "clean_env": None,
        "artifact": _safe_path(dest),
        "artifact_size": None,
        "artifact_sha256": None,
        "errors": [],
    }
    try:
        if source.is_dir():
            shutil.copytree(source, workdir / "source")
            source_arg = "source"
        else:
            shutil.copyfile(source, workdir / "source.themis")
            source_arg = "source.themis"
        env, clean = _clean_env_facts(workdir)
        result["clean_env"] = clean
        if clean["path_contains_forbidden_tools"]:
            result["errors"].append("clean-env still resolves a forbidden tool through PATH")
        argv = [str(compiler), "compile", source_arg, "-o", "out.bin"] + list(compile_args)
        result["argv"] = ["<compiler>", "compile", source_arg, "-o", "out.bin"] + list(compile_args)
        try:
            proc = subprocess.run(
                argv,
                cwd=str(workdir),
                env=env,
                capture_output=True,
                timeout=timeout,
            )
            result["compile_exit"] = proc.returncode
            result["stdout"] = proc.stdout.decode("utf-8", errors="replace").replace(str(workdir), "<workdir>")
            result["stderr"] = proc.stderr.decode("utf-8", errors="replace").replace(str(workdir), "<workdir>")
        except subprocess.TimeoutExpired as exc:
            result["timed_out"] = True
            result["stdout"] = (exc.stdout or b"").decode("utf-8", errors="replace").replace(str(workdir), "<workdir>")
            result["stderr"] = (exc.stderr or b"").decode("utf-8", errors="replace").replace(str(workdir), "<workdir>")
            result["errors"].append("compiler timed out")
            return result
        except OSError as exc:
            result["errors"].append("cannot execute compiler: %s" % _short(exc))
            return result
        if result["compile_exit"] != 0:
            result["errors"].append("compiler exited %r" % result["compile_exit"])
            return result
        output = workdir / "out.bin"
        if not output.is_file():
            result["errors"].append("compiler did not create the output artifact")
            return result
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(output, dest)
        os.chmod(dest, 0o755)
        data = dest.read_bytes()
        result["artifact_size"] = len(data)
        result["artifact_sha256"] = _sha256_bytes(data)
        result["ok"] = not result["errors"]
        return result
    finally:
        shutil.rmtree(workdir, ignore_errors=True)


def _run_app(app: Path, args, *, timeout: int = 60, work_root: Path) -> dict:
    workdir = Path(tempfile.mkdtemp(prefix="app-", dir=str(work_root)))
    result = {
        "ok": False,
        "exit": None,
        "timed_out": False,
        "stdout": "",
        "stderr": "",
        "clean_env": None,
        "errors": [],
    }
    try:
        target = workdir / "app"
        shutil.copyfile(app, target)
        os.chmod(target, 0o755)
        env, clean = _clean_env_facts(workdir)
        result["clean_env"] = clean
        if clean["path_contains_forbidden_tools"]:
            result["errors"].append("clean-env still resolves a forbidden tool through PATH")
        try:
            proc = subprocess.run(
                ["./app"] + list(args),
                cwd=str(workdir),
                env=env,
                capture_output=True,
                timeout=timeout,
            )
            result["exit"] = proc.returncode
            result["stdout"] = proc.stdout.decode("utf-8", errors="replace").replace(str(workdir), "<workdir>")
            result["stderr"] = proc.stderr.decode("utf-8", errors="replace").replace(str(workdir), "<workdir>")
        except subprocess.TimeoutExpired as exc:
            result["timed_out"] = True
            result["stdout"] = (exc.stdout or b"").decode("utf-8", errors="replace").replace(str(workdir), "<workdir>")
            result["stderr"] = (exc.stderr or b"").decode("utf-8", errors="replace").replace(str(workdir), "<workdir>")
            result["errors"].append("application timed out")
            return result
        except OSError as exc:
            result["errors"].append("cannot execute application: %s" % _short(exc))
            return result
        result["ok"] = not result["errors"]
        return result
    finally:
        shutil.rmtree(workdir, ignore_errors=True)


# ---------------------------------------------------------------------------
# Fixture specifications
# ---------------------------------------------------------------------------


def _fixture_from_item(item: dict, *, base: Path, origin: str) -> dict:
    name = str(item.get("name", "")).strip()
    if not name or not all(ch.isalnum() or ch in "_.-" for ch in name):
        raise ValueError("fixture name must be non-empty and use letters, digits, '_', '-', '.'")
    raw_source = item.get("source")
    if not raw_source:
        raise ValueError("fixture %r has no source" % name)
    source = Path(raw_source)
    if not source.is_absolute():
        source = (base / source).resolve()
    expect_exit = item.get("expect_exit", DEFAULT_FIXTURE_EXIT)
    if not isinstance(expect_exit, int):
        raise ValueError("fixture %r expect_exit must be an integer" % name)
    expect_stdout = item.get("expect_stdout", "")
    expect_stderr = item.get("expect_stderr", "")
    args = item.get("args", [])
    if not isinstance(expect_stdout, str) or not isinstance(expect_stderr, str):
        raise ValueError("fixture %r expected stdout/stderr must be strings" % name)
    if not isinstance(args, list) or not all(isinstance(arg, str) for arg in args):
        raise ValueError("fixture %r args must be a list of strings" % name)
    return {
        "name": name,
        "source": source,
        "origin": origin,
        "expect_exit": expect_exit,
        "expect_stdout": expect_stdout,
        "expect_stderr": expect_stderr,
        "args": args,
    }


def load_fixtures(fixture_paths, manifest_path=None) -> list:
    specs = []
    if manifest_path:
        manifest = Path(manifest_path)
        try:
            document = json.loads(manifest.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError) as exc:
            raise ValueError("cannot read fixture manifest %s: %s" % (manifest_path, _short(exc)))
        if document.get("schema") != FIXTURE_MANIFEST_SCHEMA:
            raise ValueError("fixture manifest schema must be %r" % FIXTURE_MANIFEST_SCHEMA)
        items = document.get("fixtures")
        if not isinstance(items, list):
            raise ValueError("fixture manifest must contain a fixtures list")
        for index, item in enumerate(items):
            if not isinstance(item, dict):
                raise ValueError("fixture manifest entry %d is not an object" % index)
            specs.append(_fixture_from_item(item, base=manifest.resolve().parent, origin="manifest"))
    for raw in fixture_paths:
        path = Path(raw).resolve()
        specs.append(
            {
                "name": path.stem,
                "source": path,
                "origin": "cli",
                "expect_exit": DEFAULT_FIXTURE_EXIT,
                "expect_stdout": "",
                "expect_stderr": "",
                "args": [],
            }
        )
    if not specs:
        if not DEFAULT_FIXTURE.is_file():
            raise ValueError("default fixture is missing: %s" % DEFAULT_FIXTURE)
        specs.append(
            {
                "name": DEFAULT_FIXTURE.stem,
                "source": DEFAULT_FIXTURE,
                "origin": "default",
                "expect_exit": DEFAULT_FIXTURE_EXIT,
                "expect_stdout": "",
                "expect_stderr": "",
                "args": [],
            }
        )
    seen = set()
    for spec in specs:
        if spec["name"] in seen:
            raise ValueError("duplicate fixture name %r" % spec["name"])
        seen.add(spec["name"])
        if not spec["source"].is_file():
            raise ValueError("fixture source does not exist: %s" % spec["source"])
    return specs


# ---------------------------------------------------------------------------
# Chain verification
# ---------------------------------------------------------------------------


def _stage_node(stage: str, sha256: str, role: str, extra: dict = None) -> dict:
    node = {"id": stage, "kind": role, "sha256": sha256}
    if extra:
        node.update(extra)
    return node


def run_chain(
    *,
    stage0_paths=(),
    c0_path: Path,
    source_path: Path,
    fixtures: list,
    output_dir: Path = None,
    expected: dict = None,
    compile_args=(),
    scan_sources=(),
    exclude_sources=(),
    allow_source_tokens=(),
    allow_dylibs=(),
    allow_undefined=(),
    allow_strings=(),
    compiler_timeout: int = 300,
    app_timeout: int = 60,
    evidence_class: str = "candidate-chain",
    compile_only: bool = False,
    bootstrap_kind: str = "r9",
    sanitize_prefixes=(),
) -> dict:
    """Run C0 -> C1 -> C2 -> C3 and return a deterministic report."""
    expected = expected or {}
    stage0_paths = [Path(p) for p in stage0_paths]
    c0_path = Path(c0_path)
    source_path = Path(source_path)
    work_root = Path(tempfile.mkdtemp(prefix="themis-chain-work-"))
    scratch_prefixes = [str(work_root)] + [str(p) for p in sanitize_prefixes]
    temp_out = None
    if output_dir is None:
        temp_out = Path(tempfile.mkdtemp(prefix="themis-chain-out-"))
        artifact_dir = temp_out
        scratch_prefixes.append(str(temp_out))
        artifacts_kept = False
    else:
        artifact_dir = Path(output_dir)
        artifact_dir.mkdir(parents=True, exist_ok=True)
        artifacts_kept = True
    effective_evidence = evidence_class
    if compile_only:
        compile_only_evidence = {
            "candidate-chain": "c0-compile-only",
            "option-a-candidate-chain": "option-a-c0-compile-only",
            "mock-self-test": "mock-compile-only",
            "option-a-mock": "option-a-mock-compile-only",
        }
        effective_evidence = compile_only_evidence.get(evidence_class, evidence_class)
    if bootstrap_kind == "option-a":
        if evidence_class == "option-a-candidate-chain" and compile_only:
            effective_evidence = "option-a-c0-compile-only"
    is_mock = "mock" in effective_evidence
    if is_mock:
        claim = (
            "Mock compile-only plumbing; not C1/C2/C3 or release evidence."
            if compile_only
            else "Mock/self-test plumbing only; not C1/C2/C3 or release evidence."
        )
    elif compile_only and bootstrap_kind == "option-a":
        claim = (
            "Option A C0' compile-only evidence: C0' -> C1 compiled and was audited; "
            "C1 -> C2/C3 and the fixed point are not claimed, and clean-VM/independent audit are still required."
        )
    elif compile_only:
        claim = "C0 compile-only evidence: C0 -> C1 compiled and was audited; C1 -> C2/C3 and the fixed point are not claimed, and clean-VM/independent audit are still required."
    elif bootstrap_kind == "option-a":
        claim = "Option A candidate chain verification (stage0-built C0' seed, C1/C2/C3); clean-VM and independent audit are still required."
    else:
        claim = "Candidate chain verification; clean-VM and independent audit are still required."
    report = {
        "schema": CHAIN_SCHEMA,
        "mode": "compile-only" if compile_only else "chain",
        "bootstrap": {
            "kind": "option-a" if bootstrap_kind == "option-a" else "r9",
            "c0_role": (
                "stage0-built Option A compiler executable C0' (non-gating seed)"
                if bootstrap_kind == "option-a"
                else "starting compiler C0 (seed may be non-self-contained; audit non-gating)"
            ),
            "contract": "<C0'> compile <source> -o <output>" if bootstrap_kind == "option-a" else "<compiler> compile <source> -o <output>",
        },
        "evidence_class": effective_evidence,
        "mock": is_mock,
        "release_evidence": False,
        "claim": claim,
        "chain": {
            "complete": False,
            "fixed_point": None,
            "stop_reason": "compile-only" if compile_only else None,
            "produced": [],
        },
        "ok": False,
        "errors": [],
        "warnings": [],
        "contract": {
            "compile": "<compiler> compile <source> -o <output>",
            "source": "one file or one directory",
            "output": "native Mach-O executable",
            "stdout": "not required on success",
            "stderr": "diagnostics only",
            "extra_args": list(compile_args),
        },
        "provenance": {
            "tool": "scripts/run_selfcontained_chain.py",
            "tool_sha256": _sha256_file(Path(__file__).resolve()),
            "audit_tool": "scripts/audit-selfcontained.py",
            "audit_tool_sha256": _sha256_file(AUDIT_TOOL),
            "host": {
                "system": platform.system(),
                "machine": platform.machine(),
                "platform": platform.platform(),
            },
            "git": _git_provenance(),
            "inputs": {
                "stage0": [],
                "c0": None,
                "source": None,
                "fixtures": [],
                "expected": {},
            },
            "artifacts": {},
            "artifacts_kept": artifacts_kept,
        },
        "graph": {"nodes": [], "edges": []},
        "stages": {},
        "audits": {"stage0": [], "c0": None, "c1": None, "c2": None, "c3": None, "apps": []},
        "source_scan": None,
        "fixtures": [],
        "clean_env": {"checks": [], "all_path_isolated": True, "forbidden_tools_resolvable": False},
        "steps": [],
    }

    def record_clean(clean: dict) -> None:
        if not isinstance(clean, dict):
            return
        report["clean_env"]["checks"].append(
            {
                "path_is_empty_directory": clean.get("path_is_empty_directory"),
                "path_contains_forbidden_tools": clean.get("path_contains_forbidden_tools"),
            }
        )
        if clean.get("path_contains_forbidden_tools"):
            report["clean_env"]["forbidden_tools_resolvable"] = True
            report["clean_env"]["all_path_isolated"] = False
        if not clean.get("path_is_empty_directory"):
            report["clean_env"]["all_path_isolated"] = False

    def add_node(node_id, kind, sha256=None, **extra):
        node = {"id": node_id, "kind": kind}
        if sha256 is not None:
            node["sha256"] = sha256
        node.update(extra)
        report["graph"]["nodes"].append(node)

    def add_edge(src, dst, action, **extra):
        edge = {"from": src, "to": dst, "action": action}
        edge.update(extra)
        report["graph"]["edges"].append(edge)

    def finish():
        report["ok"] = not report["errors"]
        return _sanitize(report, scratch_prefixes)

    try:
        # --- inputs ---------------------------------------------------------
        if not c0_path.is_file():
            _error(report, "C0-MISSING", "starting compiler does not exist: %s" % _safe_path(c0_path))
            return finish()
        if not os.access(c0_path, os.X_OK):
            _error(report, "C0-NOT-EXECUTABLE", "starting compiler is not executable: %s" % _safe_path(c0_path))
            return finish()
        if not source_path.exists():
            _error(report, "SOURCE-MISSING", "compiler source does not exist: %s" % _safe_path(source_path))
            return finish()
        c0_info = _hash_path(c0_path)
        source_info = _hash_path(source_path)
        report["provenance"]["inputs"]["c0"] = c0_info
        report["provenance"]["inputs"]["source"] = source_info
        report["provenance"]["artifacts"]["c0"] = c0_info

        # Stage0 provenance and non-gating audit.
        stage0_hashes = []
        for index, path in enumerate(stage0_paths):
            if not path.exists():
                _error(report, "STAGE0-MISSING", "stage0 path does not exist: %s" % _safe_path(path))
                return finish()
            info = _hash_path(path)
            info["label"] = "stage0[%d]" % index
            stage0_hashes.append(info)
            report["provenance"]["inputs"]["stage0"].append(info)
            if path.is_file():
                audit = _run_audit(path, info["label"], gating=False, no_tamper=True)
                report["audits"]["stage0"].append(audit)
                info["audit_ok"] = audit["ok"]
                info["audit_gating"] = False
            else:
                info["audit_ok"] = None
                info["audit_gating"] = False
                report["audits"]["stage0"].append(
                    {
                        "label": info["label"],
                        "gating": False,
                        "ok": None,
                        "returncode": None,
                        "tool_error": "",
                        "audit": None,
                        "note": "stage0 is a directory; tree hash recorded, no single-artifact audit",
                    }
                )
        if stage0_hashes:
            add_node("stage0", "seed", None, entries=stage0_hashes)
        add_node("c0", "compiler", c0_info["sha256"], role="starting compiler (seed gating: non-strict)")

        # --- C0 seed audit (non-gating) -------------------------------------
        c0_audit = _run_audit(c0_path, "c0", gating=False, no_tamper=True)
        report["audits"]["c0"] = c0_audit
        if stage0_hashes:
            add_edge("stage0", "c0", "builds", note="provenance only; verifier does not execute stage0")

        # --- source scan ----------------------------------------------------
        scan_paths = [source_path]
        for extra in scan_sources:
            scan_paths.append(Path(extra))
        source_scan = _run_scan(scan_paths, exclude_sources, allow_source_tokens)
        report["source_scan"] = source_scan
        if not source_scan.get("ok"):
            findings = source_scan.get("findings", [])
            _error(
                report,
                "SOURCE-SCAN",
                "compiler source scan failed with %d finding(s): %s"
                % (len(findings), "; ".join("%s:%s %s" % (f.get("file"), f.get("line"), f.get("token")) for f in findings[:8])),
            )
            return finish()

        # --- expected artifact hashes --------------------------------------
        expected_info = {}
        for key in ("c1", "c2", "c3"):
            path = expected.get(key)
            if path is None:
                continue
            path = Path(path)
            if not path.is_file():
                _error(report, "EXPECTED-MISSING", "expected %s artifact does not exist: %s" % (key.upper(), _safe_path(path)))
                return finish()
            expected_info[key] = _hash_path(path)
            report["provenance"]["inputs"]["expected"][key] = expected_info[key]

        # --- chain transitions ----------------------------------------------
        stages = {"c0": c0_path}
        previous_sha = c0_info["sha256"]
        transitions = (("c0", "c1"),) if compile_only else (("c0", "c1"), ("c1", "c2"), ("c2", "c3"))
        for step_index, (src_stage, dst_stage) in enumerate(transitions):
            dest = artifact_dir / ("%s.macho" % dst_stage.upper())
            compiler_path = stages[src_stage]
            compile_result = _compile_clean(
                compiler_path,
                source_path,
                dest,
                compile_args=compile_args,
                timeout=compiler_timeout,
                work_root=work_root,
            )
            record_clean(compile_result.get("clean_env"))
            report["steps"].append({"step": "%s->%s" % (src_stage.upper(), dst_stage.upper()), "compile": compile_result})
            if not compile_result["ok"]:
                _error(
                    report,
                    "COMPILE-FAIL",
                    "%s -> %s compile failed: %s" % (src_stage.upper(), dst_stage.upper(), "; ".join(compile_result["errors"])),
                )
                return finish()
            produced_sha = compile_result["artifact_sha256"]
            stages[dst_stage] = dest
            report["provenance"]["artifacts"][dst_stage] = {
                "label": dst_stage.upper(),
                "path": "%s.macho" % dst_stage.upper(),
                "size": compile_result["artifact_size"],
                "sha256": produced_sha,
            }
            if dst_stage not in report["chain"]["produced"]:
                report["chain"]["produced"].append(dst_stage)
            add_node(dst_stage, "compiler", produced_sha, derived_from=src_stage)
            add_edge(src_stage, dst_stage, "compiles", source_sha256=source_info["sha256"])

            audit = _run_audit(dest, dst_stage.upper(), gating=True)
            report["audits"][dst_stage] = audit
            if not audit["ok"]:
                _error(
                    report,
                    "AUDIT-FAIL",
                    "%s audit failed: %s" % (dst_stage.upper(), _audit_error_summary(audit)),
                )
                return finish()

            expected_key = "c%d" % (step_index + 1)
            if expected_key in expected_info:
                expected_sha = expected_info[expected_key]["sha256"]
                if produced_sha != expected_sha:
                    _error(
                        report,
                        "HASH-MISMATCH",
                        "%s produced sha256 %s does not match expected %s"
                        % (dst_stage.upper(), produced_sha[:16], expected_sha[:16]),
                    )
                    return finish()

        # --- fixed point and C1/C2/C3 equality ------------------------------
        if compile_only:
            report["chain"] = {
                "complete": False,
                "fixed_point": None,
                "stop_reason": "compile-only",
                "produced": ["c1"],
                "note": "C0 -> C1 only; C1 is audited but C1 -> C2/C3 and the fixed point are not claimed",
            }
            fixture_stages = ("c0",)
        else:
            c1_sha = report["provenance"]["artifacts"]["c1"]["sha256"]
            c2_sha = report["provenance"]["artifacts"]["c2"]["sha256"]
            c3_sha = report["provenance"]["artifacts"]["c3"]["sha256"]
            if not (c1_sha == c2_sha == c3_sha):
                _error(
                    report,
                    "FIXED-POINT-MISMATCH",
                    "C1=%s C2=%s C3=%s are not byte-identical" % (c1_sha[:16], c2_sha[:16], c3_sha[:16]),
                )
                return finish()
            report["chain"] = {
                "complete": True,
                "fixed_point": True,
                "stop_reason": None,
                "produced": ["c1", "c2", "c3"],
                "c1_sha256": c1_sha,
                "c2_sha256": c2_sha,
                "c3_sha256": c3_sha,
            }
            fixture_stages = ("c0", "c1", "c2", "c3")

        # --- fixtures: every in-scope stage compiles, audits and runs the app -
        action_index = 0
        for spec in fixtures:
            fixture_source = spec["source"]
            fixture_info = _hash_path(fixture_source)
            report["provenance"]["inputs"]["fixtures"].append(
                {
                    "name": spec["name"],
                    "kind": fixture_info["kind"],
                    "sha256": fixture_info["sha256"],
                    "expect_exit": spec["expect_exit"],
                    "origin": spec["origin"],
                }
            )
            for stage in fixture_stages:
                app_dest = artifact_dir / "apps" / ("%s.%s.macho" % (spec["name"], stage))
                compile_result = _compile_clean(
                    stages[stage],
                    fixture_source,
                    app_dest,
                    compile_args=(),
                    timeout=compiler_timeout,
                    work_root=work_root,
                )
                record_clean(compile_result.get("clean_env"))
                entry = {
                    "fixture": spec["name"],
                    "stage": stage,
                    "source": _safe_path(fixture_source),
                    "compile": compile_result,
                    "audit": None,
                    "run": None,
                }
                report["fixtures"].append(entry)
                report["steps"].append({"step": "app:%s:%s" % (spec["name"], stage), "compile": compile_result})
                if not compile_result["ok"]:
                    _error(
                        report,
                        "APP-COMPILE-FAIL",
                        "fixture %s with %s failed to compile: %s"
                        % (spec["name"], stage.upper(), "; ".join(compile_result["errors"])),
                    )
                    continue
                app_sha = compile_result["artifact_sha256"]
                add_node("app:%s:%s" % (spec["name"], stage), "app", app_sha, fixture=spec["name"], compiler=stage)
                add_edge(stage, "app:%s:%s" % (spec["name"], stage), "compiles", fixture=spec["name"])
                audit = _run_audit(
                    app_dest,
                    "app:%s:%s" % (spec["name"], stage),
                    gating=True,
                    tamper_exec=True,
                    allow_dylibs=allow_dylibs,
                    allow_undefined=allow_undefined,
                    allow_strings=allow_strings,
                )
                entry["audit"] = audit
                report["audits"]["apps"].append(audit)
                if not audit["ok"]:
                    _error(
                        report,
                        "APP-AUDIT-FAIL",
                        "fixture %s with %s produced an application that failed the audit: %s"
                        % (spec["name"], stage.upper(), _audit_error_summary(audit)),
                    )
                    continue
                run_result = _run_app(app_dest, spec["args"], timeout=app_timeout, work_root=work_root)
                record_clean(run_result.get("clean_env"))
                entry["run"] = run_result
                if not run_result["ok"]:
                    _error(
                        report,
                        "APP-RUN-FAIL",
                        "fixture %s with %s application failed to run: %s"
                        % (spec["name"], stage.upper(), "; ".join(run_result["errors"])),
                    )
                    continue
                checks = {
                    "exit": run_result["exit"] == spec["expect_exit"],
                    "stdout": run_result["stdout"] == spec["expect_stdout"],
                    "stderr": run_result["stderr"] == spec["expect_stderr"],
                }
                run_result["matches"] = checks
                if not checks["exit"]:
                    _error(
                        report,
                        "APP-EXIT",
                        "fixture %s with %s exited %r, expected %r"
                        % (spec["name"], stage.upper(), run_result["exit"], spec["expect_exit"]),
                    )
                if not checks["stdout"]:
                    _error(
                        report,
                        "APP-STDOUT",
                        "fixture %s with %s stdout differs from expected" % (spec["name"], stage.upper()),
                    )
                if not checks["stderr"]:
                    _error(
                        report,
                        "APP-STDERR",
                        "fixture %s with %s stderr differs from expected" % (spec["name"], stage.upper()),
                    )
                action_index += 1
        return finish()
    finally:
        shutil.rmtree(work_root, ignore_errors=True)
        if temp_out is not None:
            shutil.rmtree(temp_out, ignore_errors=True)


def _audit_error_summary(audit: dict) -> str:
    document = audit.get("audit")
    if not isinstance(document, dict):
        return audit.get("tool_error") or "audit tool unavailable"
    errors = []
    for artifact in document.get("artifacts", []):
        if isinstance(artifact, dict):
            errors.extend(artifact.get("errors", []))
    if not errors:
        errors = document.get("errors", [])
    if not errors:
        return "audit reported failure without errors"
    return "; ".join("%s: %s" % (item.get("code"), _short(item.get("message", ""), 120)) for item in errors[:8])


# ---------------------------------------------------------------------------
# Self-test: a self-contained mock compiler Mach-O
# ---------------------------------------------------------------------------


class _Assembler:
    def __init__(self):
        self.buf = bytearray()
        self.labels = {}
        self.fixups = []

    def emit(self, word: int) -> None:
        self.buf += struct.pack("<I", word & 0xFFFFFFFF)

    def label(self, name: str) -> None:
        self.labels[name] = len(self.buf)

    def branch(self, target: str, cond: int = None) -> None:
        offset = len(self.buf)
        if cond is None:
            self.emit(0x14000000)
            self.fixups.append(("b", offset, target))
        else:
            self.emit(0x54000000 | (cond & 0xF))
            self.fixups.append(("cond", offset, target))

    def cbz(self, register: int, target: str) -> None:
        offset = len(self.buf)
        self.emit(0xB4000000 | (register & 31))
        self.fixups.append(("cbz", offset, target))

    def resolve(self) -> bytes:
        for kind, offset, target in self.fixups:
            here = offset
            dest = self.labels[target]
            if kind == "b":
                imm = (dest - here) // 4
                word = 0x14000000 | (imm & 0x3FFFFFF)
            elif kind == "cond":
                imm = (dest - here) // 4
                word = 0x54000000 | ((imm & 0x7FFFF) << 5) | (struct.unpack_from("<I", self.buf, offset)[0] & 0xF)
            else:
                imm = (dest - here) // 4
                word = 0xB4000000 | ((imm & 0x7FFFF) << 5) | (struct.unpack_from("<I", self.buf, offset)[0] & 31)
            struct.pack_into("<I", self.buf, offset, word)
        return bytes(self.buf)


def _movz(rd: int, imm: int) -> int:
    return 0xD2800000 | ((imm & 0xFFFF) << 5) | (rd & 31)


def _mov(rd: int, rm: int) -> int:
    return 0xAA0003E0 | ((rm & 31) << 16) | (rd & 31)


def _ldr_x(rt: int, rn: int, offset: int) -> int:
    return 0xF9400000 | (((offset // 8) & 0xFFF) << 10) | ((rn & 31) << 5) | (rt & 31)


def _sub_sp(imm: int) -> int:
    return 0xD1000000 | ((imm & 0xFFF) << 10) | (31 << 5) | 31


def _add_sp(imm: int) -> int:
    return 0x91000000 | ((imm & 0xFFF) << 10) | (31 << 5) | 31


def _add_rd_sp(rd: int) -> int:
    return 0x91000000 | (31 << 5) | (rd & 31)


def _cmp_imm(rn: int, imm: int) -> int:
    return 0xF1000000 | ((imm & 0xFFF) << 10) | ((rn & 31) << 5) | 31


def _svc() -> int:
    return 0xD4001001


def build_mock_compiler(*, sign: bool = True, dylib: bool = False, identifier: bytes = b"themis_mock") -> bytes:
    """Build a self-contained mock compiler Mach-O for self-tests only.

    Behaviour: with no arguments (argc != 5) it exits 42 with no output. With the
    exact contract arguments (`compile <source> -o <output>`, argc == 5) it
    copies its own executable file (argv[0]) to argv[4] using raw open/read/
    write/close syscalls and exits 0. The source argument is ignored. It links
    no library; the optional `dylib` mode exists only to build a negative audit
    fixture.
    """
    asm = _Assembler()
    asm.label("start")
    asm.emit(_cmp_imm(0, 5))
    asm.branch("noargs", cond=1)  # b.ne
    asm.emit(_ldr_x(19, 1, 32))  # x19 = argv[4] (output path)
    asm.emit(_ldr_x(20, 1, 0))  # x20 = argv[0] (own path)
    # open(argv[0], O_RDONLY)
    asm.emit(_mov(0, 20))
    asm.emit(_movz(1, 0))
    asm.emit(_movz(2, 0))
    asm.emit(_movz(16, 5))
    asm.emit(_svc())
    asm.branch("fail", cond=2)  # b.cs
    asm.emit(_mov(21, 0))  # x21 = in fd
    # open(argv[4], O_WRONLY|O_CREAT|O_TRUNC, 0755)
    asm.emit(_mov(0, 19))
    asm.emit(_movz(1, 0x601))
    asm.emit(_movz(2, 0x1ED))
    asm.emit(_movz(16, 5))
    asm.emit(_svc())
    asm.branch("fail", cond=2)
    asm.emit(_mov(22, 0))  # x22 = out fd
    asm.emit(_sub_sp(0x200))
    asm.emit(_add_rd_sp(23))  # x23 = sp (copy buffer)
    asm.label("loop")
    asm.emit(_mov(0, 21))
    asm.emit(_mov(1, 23))
    asm.emit(_movz(2, 0x200))
    asm.emit(_movz(16, 3))  # read
    asm.emit(_svc())
    asm.branch("fail", cond=2)
    asm.cbz(0, "done")
    asm.emit(_mov(24, 0))  # x24 = bytes read
    asm.emit(_mov(0, 22))
    asm.emit(_mov(1, 23))
    asm.emit(_mov(2, 24))
    asm.emit(_movz(16, 4))  # write
    asm.emit(_svc())
    asm.branch("fail", cond=2)
    asm.branch("loop")
    asm.label("done")
    asm.emit(_mov(0, 21))
    asm.emit(_movz(16, 6))
    asm.emit(_svc())
    asm.emit(_mov(0, 22))
    asm.emit(_movz(16, 6))
    asm.emit(_svc())
    asm.emit(_add_sp(0x200))
    asm.emit(_movz(0, 0))
    asm.emit(_movz(16, 1))
    asm.emit(_svc())
    asm.label("fail")
    asm.emit(_movz(0, 2))
    asm.emit(_movz(16, 1))
    asm.emit(_svc())
    asm.label("noargs")
    asm.emit(_movz(0, 42))
    asm.emit(_movz(16, 1))
    asm.emit(_svc())
    code = asm.resolve()

    code_off = 0x800
    text_size = 0x4000
    dataoff = 0x4000
    signature = AUDIT_MOD.adhoc_signature(bytes(dataoff), identifier)
    if len(signature) != 256:
        raise RuntimeError("unexpected mock signature size")
    commands = AUDIT_MOD._segment(b"__PAGEZERO", 0, 0x100000000, 0, 0, 0, 0)
    commands += AUDIT_MOD._segment(b"__TEXT", AUDIT_MOD.VM_BASE, text_size, 0, text_size, 5, 5, 1)
    commands += AUDIT_MOD._section_text(AUDIT_MOD.VM_BASE + code_off, len(code), code_off)
    commands += struct.pack("<IIIIII", 0x32, 24, 1, 0x000E0000, 0x000E0000, 0)
    dyld_path = b"/usr/lib/dyld\x00"
    dyld_size = (12 + len(dyld_path) + 7) & ~7
    commands += struct.pack("<III", 0xE, dyld_size, 12) + dyld_path + b"\x00" * (dyld_size - 12 - len(dyld_path))
    if dylib:
        lib_path = b"/usr/lib/libSystem.B.dylib\x00"
        lib_size = (24 + len(lib_path) + 7) & ~7
        commands += (
            struct.pack("<IIIIII", 0xC, lib_size, 24, 0, 0x00010000, 0x00010000)
            + lib_path
            + b"\x00" * (lib_size - 24 - len(lib_path))
        )
    commands += struct.pack("<IIQQ", 0x80000028, 24, code_off, 0)
    commands += AUDIT_MOD._segment(b"__LINKEDIT", AUDIT_MOD.VM_BASE + text_size, 0x4000, dataoff, 256, 1, 1)
    commands += struct.pack("<IIII", 0x1D, 16, dataoff, 256)
    image = bytearray(dataoff + 256)
    ncmds = 0
    offset = 0
    while offset < len(commands):
        _cmd, size = struct.unpack_from("<II", commands, offset)
        ncmds += 1
        offset += size
    if offset != len(commands):
        raise RuntimeError("mock load commands do not sum to their length")
    struct.pack_into(
        "<IIIIIIII",
        image,
        0,
        AUDIT_MOD.MH_MAGIC_64,
        AUDIT_MOD.CPU_TYPE_ARM64,
        0,
        AUDIT_MOD.MH_EXECUTE,
        ncmds,
        len(commands),
        AUDIT_MOD.MH_NOUNDEFS | AUDIT_MOD.MH_DYLDLINK | AUDIT_MOD.MH_TWOLEVEL | AUDIT_MOD.MH_PIE,
        0,
    )
    image[32:32 + len(commands)] = commands
    image[code_off:code_off + len(code)] = code
    if sign:
        real_signature = AUDIT_MOD.adhoc_signature(bytes(image[:dataoff]), identifier)
        if len(real_signature) != 256:
            raise RuntimeError("unexpected mock signature size while signing")
        image[dataoff:dataoff + 256] = real_signature
    return bytes(image)


def _write_executable(path: Path, data: bytes) -> None:
    path.write_bytes(data)
    os.chmod(path, 0o755)


def _write_c0_script(path: Path, target: Path, *, mode: str = "copy") -> None:
    """Write a mock seed compiler script. mode: copy, clang, unsigned."""
    if mode == "clang":
        body = "#!/bin/sh\nclang --version >/dev/null 2>&1 || exit 127\nexit 0\n"
    else:
        body = (
            "#!/bin/sh\n"
            "out=\"\"\n"
            "while [ \"$#\" -gt 0 ]; do\n"
            "  if [ \"$1\" = \"-o\" ]; then out=\"$2\"; shift 2; else shift; fi\n"
            "done\n"
            "[ -n \"$out\" ] || exit 64\n"
            "/bin/cp " + _shell_quote(str(target)) + " \"$out\" || exit 65\n"
            "exit 0\n"
        )
    path.write_text(body, encoding="utf-8")
    os.chmod(path, 0o755)


def _shell_quote(value: str) -> str:
    return "'" + value.replace("'", "'\"'\"'") + "'"


class _SelfTest:
    def __init__(self):
        self.results = []

    def check(self, name: str, condition: bool, detail: str = "") -> None:
        self.results.append((name, bool(condition), detail))

    def summary(self) -> tuple:
        passed = sum(1 for _name, ok, _detail in self.results if ok)
        return passed, len(self.results) - passed


def _chain_errors(report: dict) -> set:
    return {item.get("code") for item in report.get("errors", [])}


def run_self_test() -> int:
    runner = _SelfTest()
    if not AUDIT_TOOL.is_file():
        print("FAIL audit tool missing: %s" % AUDIT_TOOL)
        return 1
    with tempfile.TemporaryDirectory(prefix="themis-chain-selftest-") as temp_dir:
        root = Path(temp_dir)
        mock = root / "mock_compiler"
        _write_executable(mock, build_mock_compiler())
        mock_alt = root / "mock_alt"
        _write_executable(mock_alt, build_mock_compiler(identifier=b"themis_mock_alt"))
        unsigned = root / "mock_unsigned"
        _write_executable(unsigned, build_mock_compiler(sign=False))
        with_dylib = root / "mock_dylib"
        _write_executable(with_dylib, build_mock_compiler(dylib=True))
        stage0 = root / "stage0-seed"
        stage0.write_text("synthetic stage0 seed placeholder\n", encoding="utf-8")
        source = root / "source.themis"
        source.write_text(
            "// synthetic compiler source for the mock chain self-test\n"
            "module m id \"themis.chain.selftest\" generation 1 aliasing tree_borrows do\n"
            "end\n",
            encoding="utf-8",
        )
        c0_copy = root / "c0_copy"
        _write_c0_script(c0_copy, mock, mode="copy")
        c0_unsigned = root / "c0_unsigned"
        _write_c0_script(c0_unsigned, unsigned, mode="copy")
        c0_dylib = root / "c0_dylib"
        _write_c0_script(c0_dylib, with_dylib, mode="copy")
        c0_clang = root / "c0_clang"
        _write_c0_script(c0_clang, mock, mode="clang")
        bad_source = root / "bad_source.themis"
        bad_source.write_text(
            "module m id \"themis.chain.bad\" generation 1 aliasing tree_borrows do\n"
            "  // tool invocation tokens for the source-scan self-test\n"
            "end\n"
            "fn bad() -> Int effects none do\n"
            "  execve(\"/usr/bin/clang\", 0, 0)\n"
            "end\n",
            encoding="utf-8",
        )
        fixtures = load_fixtures([])

        # 1. Mock compiler artifact itself passes the strict audit.
        mock_audit = _run_audit(mock, "mock", gating=True, tamper_exec=False)
        runner.check(
            "mock compiler passes strict artifact audit",
            mock_audit["ok"],
            _audit_error_summary(mock_audit),
        )
        runner.check("mock compiler runs with no args exit 42", subprocess.run([str(mock)], capture_output=True, timeout=10).returncode == 42)

        # 2. Green chain: C0 script -> C1 mock -> C2 mock -> C3 mock.
        out_green = root / "out-green"
        green = run_chain(
            stage0_paths=[stage0],
            c0_path=c0_copy,
            source_path=source,
            fixtures=fixtures,
            output_dir=out_green,
            evidence_class="mock-self-test",
            sanitize_prefixes=[str(root)],
        )
        runner.check("green mock chain passes", green["ok"], "; ".join("%s: %s" % (e["code"], e["message"]) for e in green["errors"]))
        runner.check("green chain is labelled mock evidence", green.get("evidence_class") == "mock-self-test" and green.get("release_evidence") is False)
        runner.check("green chain has no gating errors", not green["errors"], str(green["errors"]))
        c1 = green.get("provenance", {}).get("artifacts", {}).get("c1", {}).get("sha256")
        c2 = green.get("provenance", {}).get("artifacts", {}).get("c2", {}).get("sha256")
        c3 = green.get("provenance", {}).get("artifacts", {}).get("c3", {}).get("sha256")
        runner.check("green chain C1/C2/C3 fixed point", bool(c1) and c1 == c2 == c3, "%r %r %r" % (c1, c2, c3))
        c0_audit = green.get("audits", {}).get("c0") or {}
        runner.check("C0 seed audit is recorded non-gating and fails", c0_audit.get("gating") is False and c0_audit.get("ok") is False)
        stage0_audits = green.get("audits", {}).get("stage0") or []
        runner.check("stage0 audit is recorded non-gating", bool(stage0_audits) and stage0_audits[0].get("gating") is False and stage0_audits[0].get("ok") is False)
        runner.check("green chain audits C1-C3 strictly", all((green.get("audits", {}).get(stage) or {}).get("ok") for stage in ("c1", "c2", "c3")))
        apps = green.get("fixtures", [])
        runner.check("green chain compiles a fixture with every stage", len(apps) == 4, str(len(apps)))
        runner.check(
            "green chain apps run with expected output",
            all((entry.get("run") or {}).get("exit") == 42 and (entry.get("run") or {}).get("stdout") == "" for entry in apps),
            str([(entry.get("stage"), (entry.get("run") or {}).get("exit")) for entry in apps]),
        )
        runner.check("green chain app audits pass", all((entry.get("audit") or {}).get("ok") for entry in apps))
        runner.check("green chain source scan passes", (green.get("source_scan") or {}).get("ok") is True)
        runner.check(
            "green chain has clean-env checks with no forbidden tools",
            bool(green.get("clean_env", {}).get("checks"))
            and green["clean_env"].get("all_path_isolated") is True
            and green["clean_env"].get("forbidden_tools_resolvable") is False,
        )
        runner.check(
            "green chain has provenance and graph edges",
            bool(green.get("provenance", {}).get("tool_sha256"))
            and bool(green.get("provenance", {}).get("git", {}).get("revision") is not None or True)
            and any(edge.get("from") == "c0" and edge.get("to") == "c1" for edge in green.get("graph", {}).get("edges", []))
            and any(edge.get("from") == "c2" and edge.get("to") == "c3" for edge in green.get("graph", {}).get("edges", [])),
        )
        runner.check(
            "green chain keeps artifacts when an output dir is supplied",
            all((out_green / name).is_file() for name in ("C1.macho", "C2.macho", "C3.macho"))
            and all((out_green / "apps" / ("hello.%s.macho" % stage)).is_file() for stage in ("c0", "c1", "c2", "c3")),
        )

        # 3. Determinism: two green runs produce identical reports and hashes.
        out_again = root / "out-green-2"
        green2 = run_chain(
            stage0_paths=[stage0],
            c0_path=c0_copy,
            source_path=source,
            fixtures=fixtures,
            output_dir=out_again,
            evidence_class="mock-self-test",
            sanitize_prefixes=[str(root)],
        )
        runner.check(
            "green chain report is deterministic",
            json.dumps(green, sort_keys=True) == json.dumps(green2, sort_keys=True),
            "reports differ",
        )

        # 4. Expected-hash mismatch fails closed.
        mismatch = run_chain(
            stage0_paths=[stage0],
            c0_path=c0_copy,
            source_path=source,
            fixtures=fixtures,
            output_dir=root / "out-mismatch",
            expected={"c1": mock_alt},
            evidence_class="mock-self-test",
            sanitize_prefixes=[str(root)],
        )
        runner.check("expected C1 hash mismatch fails closed", not mismatch["ok"] and "HASH-MISMATCH" in _chain_errors(mismatch), str(_chain_errors(mismatch)))

        # 5. C1 audit failure (unsigned) fails closed before C2.
        unsigned_chain = run_chain(
            stage0_paths=[stage0],
            c0_path=c0_unsigned,
            source_path=source,
            fixtures=fixtures,
            output_dir=root / "out-unsigned",
            evidence_class="mock-self-test",
            sanitize_prefixes=[str(root)],
        )
        runner.check(
            "unsigned C1 fails the strict audit and stops the chain",
            not unsigned_chain["ok"] and "AUDIT-FAIL" in _chain_errors(unsigned_chain)
            and not (root / "out-unsigned" / "C2.macho").exists(),
            str(_chain_errors(unsigned_chain)),
        )

        # 6. Forbidden dylib on C1 fails the strict audit.
        dylib_chain = run_chain(
            stage0_paths=[stage0],
            c0_path=c0_dylib,
            source_path=source,
            fixtures=fixtures,
            output_dir=root / "out-dylib",
            evidence_class="mock-self-test",
            sanitize_prefixes=[str(root)],
        )
        dylib_audit = (dylib_chain.get("audits", {}).get("c1") or {}).get("audit") or {}
        dylib_errors = []
        for artifact in dylib_audit.get("artifacts", []):
            if isinstance(artifact, dict):
                dylib_errors.extend(artifact.get("errors", []))
        dylib_codes = {item.get("code") for item in dylib_errors}
        runner.check(
            "forbidden C1 dylib fails the strict audit",
            not dylib_chain["ok"] and "AUDIT-FAIL" in _chain_errors(dylib_chain) and "LOAD-DYLIB-FORBIDDEN" in dylib_codes,
            str(sorted(dylib_codes)),
        )

        # 7. Source scan tool token fails closed before compiling.
        scan_chain = run_chain(
            stage0_paths=[stage0],
            c0_path=c0_copy,
            source_path=bad_source,
            fixtures=fixtures,
            output_dir=root / "out-scan",
            evidence_class="mock-self-test",
            sanitize_prefixes=[str(root)],
        )
        runner.check(
            "source invocation token fails closed before compilation",
            not scan_chain["ok"] and "SOURCE-SCAN" in _chain_errors(scan_chain)
            and not (root / "out-scan" / "C1.macho").exists(),
            str(_chain_errors(scan_chain)),
        )

        # 8. Clean-environment PATH stripping blocks a clang-by-name seed.
        clang_chain = run_chain(
            stage0_paths=[stage0],
            c0_path=c0_clang,
            source_path=source,
            fixtures=fixtures,
            output_dir=root / "out-clang",
            evidence_class="mock-self-test",
            sanitize_prefixes=[str(root)],
        )
        compile_step = clang_chain.get("steps", [{}])[0].get("compile", {}) if clang_chain.get("steps") else {}
        runner.check(
            "clean-env harness blocks clang-by-PATH compiler",
            not clang_chain["ok"] and "COMPILE-FAIL" in _chain_errors(clang_chain)
            and compile_step.get("compile_exit") == 127
            and (compile_step.get("clean_env") or {}).get("path_contains_forbidden_tools") is False,
            "exit=%r errors=%s" % (compile_step.get("compile_exit"), str(_chain_errors(clang_chain))),
        )

        # 9. Fixture expectation mismatch fails closed.
        manifest = root / "fixtures.json"
        manifest.write_text(
            json.dumps(
                {
                    "schema": FIXTURE_MANIFEST_SCHEMA,
                    "fixtures": [
                        {
                            "name": "wrong_exit",
                            "source": str(DEFAULT_FIXTURE),
                            "expect_exit": 43,
                            "expect_stdout": "",
                            "expect_stderr": "",
                        }
                    ],
                }
            ),
            encoding="utf-8",
        )
        bad_fixtures = load_fixtures([], manifest)
        mismatch_run = run_chain(
            stage0_paths=[stage0],
            c0_path=c0_copy,
            source_path=source,
            fixtures=bad_fixtures,
            output_dir=root / "out-app-mismatch",
            evidence_class="mock-self-test",
            sanitize_prefixes=[str(root)],
        )
        runner.check(
            "fixture output mismatch fails closed",
            not mismatch_run["ok"] and "APP-EXIT" in _chain_errors(mismatch_run),
            str(_chain_errors(mismatch_run)),
        )

        # 10. No stage0 still works (clean-VM self-reproduction shape): a
        # self-contained mock compiler is the starting compiler.
        self_chain = run_chain(
            stage0_paths=[],
            c0_path=mock,
            source_path=source,
            fixtures=fixtures,
            output_dir=root / "out-self",
            evidence_class="mock-self-test",
            sanitize_prefixes=[str(root)],
        )
        runner.check(
            "chain runs without stage0 when a self-contained compiler is the start",
            self_chain["ok"]
            and self_chain.get("provenance", {}).get("inputs", {}).get("stage0") == []
            and self_chain.get("audits", {}).get("c0", {}).get("ok") is True,
            "; ".join("%s: %s" % (e["code"], e["message"]) for e in self_chain.get("errors", [])),
        )

        # 11. Compile-only mode: C0 -> C1 plus C0 fixture apps, no chain claim.
        compile_only_chain = run_chain(
            stage0_paths=[stage0],
            c0_path=mock,
            source_path=source,
            fixtures=fixtures,
            output_dir=root / "out-compile-only",
            evidence_class="mock-self-test",
            compile_only=True,
            sanitize_prefixes=[str(root)],
        )
        runner.check(
            "compile-only mode records C0 -> C1 without claiming a chain",
            compile_only_chain["ok"]
            and compile_only_chain.get("mode") == "compile-only"
            and compile_only_chain.get("evidence_class") == "mock-compile-only"
            and compile_only_chain.get("chain", {}).get("complete") is False
            and compile_only_chain.get("chain", {}).get("fixed_point") is None
            and (compile_only_chain.get("audits", {}).get("c1") or {}).get("ok") is True
            and not (root / "out-compile-only" / "C2.macho").exists()
            and not (root / "out-compile-only" / "C3.macho").exists()
            and len(compile_only_chain.get("fixtures", [])) == 1
            and compile_only_chain["fixtures"][0].get("stage") == "c0"
            and (compile_only_chain["fixtures"][0].get("run") or {}).get("exit") == 42,
            "; ".join("%s: %s" % (e["code"], e["message"]) for e in compile_only_chain.get("errors", [])),
        )

        # 12. Option A bootstrap label: same chain machinery, explicit C0'
        # seed role and evidence class; still mock-only plumbing here.
        option_a_chain = run_chain(
            stage0_paths=[stage0],
            c0_path=c0_copy,
            source_path=source,
            fixtures=fixtures,
            output_dir=root / "out-option-a",
            evidence_class="option-a-mock",
            bootstrap_kind="option-a",
            sanitize_prefixes=[str(root)],
        )
        option_a_c1 = option_a_chain.get("provenance", {}).get("artifacts", {}).get("c1", {}).get("sha256")
        option_a_c2 = option_a_chain.get("provenance", {}).get("artifacts", {}).get("c2", {}).get("sha256")
        option_a_c3 = option_a_chain.get("provenance", {}).get("artifacts", {}).get("c3", {}).get("sha256")
        runner.check(
            "option-a mode labels the C0' bootstrap and evidence class",
            option_a_chain["ok"]
            and option_a_chain.get("evidence_class") == "option-a-mock"
            and (option_a_chain.get("bootstrap") or {}).get("kind") == "option-a"
            and (option_a_chain.get("bootstrap") or {}).get("contract") == "<C0'> compile <source> -o <output>"
            and bool(option_a_c1) and option_a_c1 == option_a_c2 == option_a_c3
            and (option_a_chain.get("audits", {}).get("c0") or {}).get("gating") is False
            and all((option_a_chain.get("audits", {}).get(stage) or {}).get("ok") for stage in ("c1", "c2", "c3")),
            "; ".join("%s: %s" % (e["code"], e["message"]) for e in option_a_chain.get("errors", [])),
        )

    for name, ok, detail in runner.results:
        if ok:
            print("PASS " + name)
        else:
            print("FAIL " + name + (": " + detail if detail else ""))
    passed, failed = runner.summary()
    print("SUMMARY: %d passed, %d failed" % (passed, failed))
    print("MOCK SELF-TEST ONLY: not C1/C2/C3 or release evidence.")
    return 0 if failed == 0 else 1


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------


def _print_report(report: dict) -> None:
    print("RESULT: %s" % ("PASS" if report.get("ok") else "FAIL"))
    print("MODE: %s" % report.get("mode"))
    print("BOOTSTRAP: %s" % ((report.get("bootstrap") or {}).get("kind")))
    print("EVIDENCE: %s (mock=%s, release_evidence=%s)" % (report.get("evidence_class"), report.get("mock"), report.get("release_evidence")))
    chain = report.get("chain") or {}
    print("CHAIN: complete=%s fixed_point=%s stop_reason=%s" % (chain.get("complete"), chain.get("fixed_point"), chain.get("stop_reason")))
    print("NOTE: %s" % report.get("claim"))
    artifacts = report.get("provenance", {}).get("artifacts", {})
    for key in ("c0", "c1", "c2", "c3"):
        item = artifacts.get(key)
        if item:
            print("  %s sha256=%s size=%s" % (key.upper(), str(item.get("sha256"))[:16], item.get("size", "n/a")))
    for error in report.get("errors", []):
        print("  ERROR %s: %s" % (error.get("code"), error.get("message")))
    if not report.get("ok"):
        print("FAIL: %s" % "; ".join("%s: %s" % (e.get("code"), e.get("message")) for e in report.get("errors", [])))


def _execute_run(args, bootstrap_kind: str) -> int:
    try:
        fixtures = load_fixtures(args.fixture, args.fixture_manifest)
    except ValueError as exc:
        print("chain: %s" % exc, file=sys.stderr)
        return 2
    expected = {}
    if args.c1:
        expected["c1"] = Path(args.c1)
    if args.c2:
        expected["c2"] = Path(args.c2)
    if args.c3:
        expected["c3"] = Path(args.c3)
    option_a = bootstrap_kind == "option-a"
    if option_a:
        evidence = "option-a-c0-compile-only" if args.compile_only else "option-a-candidate-chain"
    else:
        evidence = "c0-compile-only" if args.compile_only else "candidate-chain"
    report = run_chain(
        stage0_paths=[Path(p) for p in args.stage0],
        c0_path=Path(args.c0),
        source_path=Path(args.source),
        fixtures=fixtures,
        output_dir=Path(args.output_dir) if args.output_dir else None,
        expected=expected,
        compile_args=args.compile_arg,
        scan_sources=[Path(p) for p in args.scan_source],
        exclude_sources=args.exclude_source,
        allow_source_tokens=args.allow_source_token,
        allow_dylibs=args.allow_dylib,
        allow_undefined=args.allow_undefined,
        allow_strings=args.allow_string,
        compiler_timeout=args.compiler_timeout,
        app_timeout=args.app_timeout,
        evidence_class=evidence,
        compile_only=args.compile_only,
        bootstrap_kind=bootstrap_kind,
    )
    if args.report:
        report_path = Path(args.report)
        report_path.parent.mkdir(parents=True, exist_ok=True)
        report_path.write_text(json.dumps(report, sort_keys=True, indent=2) + "\n", encoding="utf-8")
    if args.json:
        print(json.dumps(report, sort_keys=True, indent=2))
    else:
        _print_report(report)
    return 0 if report.get("ok") else 1


def _cmd_run(args) -> int:
    return _execute_run(args, "r9")


def _cmd_option_a(args) -> int:
    return _execute_run(args, "option-a")


def _cmd_self_test(args) -> int:
    return run_self_test()


def _add_run_arguments(parser) -> None:
    parser.add_argument("--stage0", action="append", default=[], help="Stage0 seed path (file or directory; repeatable; provenance and non-gating audit only)")
    parser.add_argument("--c0", required=True, help="Starting compiler: seed-built C0 for run; stage0-built Option A compiler C0' for option-a; a self-contained compiler in clean-VM self-reproduction")
    parser.add_argument("--source", required=True, help="Compiler source: one Themis source file or one source directory (Option A source S for option-a)")
    parser.add_argument("--fixture", action="append", default=[], help="Application fixture source (default: examples/hello.themis, expect exit 42 and empty output)")
    parser.add_argument("--fixture-manifest", help="JSON manifest of fixtures with expect_exit, expect_stdout, expect_stderr and args")
    parser.add_argument("--c1", help="Expected/prebuilt C1 artifact to compare with C0's or C0' output")
    parser.add_argument("--c2", help="Expected/prebuilt C2 artifact to compare with C1's output")
    parser.add_argument("--c3", help="Expected/prebuilt C3 artifact to compare with C2's output")
    parser.add_argument("--output-dir", help="Directory in which C1/C2/C3 and apps are kept (default: temporary; hashes still recorded)")
    parser.add_argument("--report", help="Write the deterministic JSON report to this path")
    parser.add_argument("--compile-arg", action="append", default=[], help="Extra compiler argument appended after -o <output> (default contract uses none; values starting with '-' need --compile-arg=...)")
    parser.add_argument("--scan-source", action="append", default=[], help="Additional source path to scan for external tool invocation (the --source path is always scanned)")
    parser.add_argument("--exclude-source", action="append", default=[], help="Glob or substring to exclude from the source scan")
    parser.add_argument("--allow-source-token", action="append", default=[], help="Source scan token label to allow")
    parser.add_argument("--allow-dylib", action="append", default=[], help="Tier B allowlist for produced applications only (never for C1/C2/C3)")
    parser.add_argument("--allow-undefined", action="append", default=[], help="Tier B undefined-symbol prefix allowlist for applications only")
    parser.add_argument("--allow-string", action="append", default=[], help="Tier B artifact-string allowlist for applications only")
    parser.add_argument("--compile-only", action="store_true", help="Stop after C0/C0' -> C1 and its strict audit; compile/run fixtures with the seed only; do not claim C1 -> C2/C3 or the fixed point")
    parser.add_argument("--compiler-timeout", type=int, default=300, help="Timeout in seconds for each compiler invocation")
    parser.add_argument("--app-timeout", type=int, default=60, help="Timeout in seconds for each produced application")
    parser.add_argument("--json", action="store_true", help="Print the deterministic JSON report")


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description="Independent R9 self-contained bootstrap-chain verifier")
    sub = parser.add_subparsers(dest="mode")

    run = sub.add_parser("run", help="Verify C0 -> C1 -> C2 -> C3 with a real compiler CLI")
    _add_run_arguments(run)
    run.set_defaults(func=_cmd_run)

    option_a = sub.add_parser("option-a", help="Verify the Option A bootstrap chain: stage0-built C0' compiles Option A source -> C1 -> C2 -> C3")
    _add_run_arguments(option_a)
    option_a.set_defaults(func=_cmd_option_a)

    selftest = sub.add_parser("self-test", help="Run mock-compiler chain self-tests (not C1/C2/C3 evidence)")
    selftest.set_defaults(func=_cmd_self_test)
    return parser


def main(argv=None) -> int:
    argv = list(sys.argv[1:] if argv is None else argv)
    if not argv:
        # Convenience and conformance-friendly default: mock self-tests.
        print("DEFAULT: self-test (mock compilers; not C1/C2/C3 evidence)")
        return run_self_test()
    parser = build_parser()
    args = parser.parse_args(argv)
    if args.mode is None:
        return run_self_test()
    return args.func(args)


if __name__ == "__main__":
    sys.exit(main())
