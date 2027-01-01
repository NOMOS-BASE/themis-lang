# Self-hosted compiler self-contained backend plan

**Status:** Planning record; not implemented. **Date:** 1 January 2027.
**Related:** [selfhost bootstrap](selfhost-bootstrap.md),
[module import resolution](module-import-resolution.md),
[selfhost typecheck plan](selfhost-typecheck-plan.md),
[THEMIS-SELFHOST-001](../../spec/selfhost/themis-selfhost-bootstrap.md).

## 1. Current dependency boundary

The released compiler is not yet self-contained. Today:

- `selfhost/compiler.themis` (generated from `selfhost/src/` Option A fragments)
  is Themis source, but stage1 is lowered and compiled by stage0 Rust
  (`themis-lower`/`themis-build` + LLVM + clang).
- The bootstrap launcher is C (`selfhost/launcher.c`), and the host runtime is
  Rust (`compiler/crates/host-runtime`). The launcher supplies argv/files/output
  sinks and the runtime supplies allocation, capabilities, I/O and startup.
- Multi-file graph resolution and interface extraction are stage0 Rust
  (`themis-build --workspace`, `themis-interface`); the selfhost compiler still
  consumes one source module. The merged-source path is a bridge only.

The stricter target is: the released compiler must compile and run Themis source
by itself with no other implementation language, launcher, stage0 compiler,
external backend or external runtime at run time. The bootstrap seed may only
produce the first self-contained artifact; a self-contained compiler must then
build the next compiler generation without the seed.

## 2. Required replacements (explicit flags)

| Today | Replacement required | Why it is required |
|---|---|---|
| LLVM + clang + `themis-build` backend | Themis-written code generator/backend and object or executable writer (or a self-contained Themis VM/bytecode loader with an ABI) | No external backend/linker at run time |
| Rust host runtime | Themis runtime covering allocation/quota, text/bytes, output, capabilities, I/O, process startup, loading | No other implementation language/runtime |
| C `selfhost/launcher.c` | Native entry/driver written in Themis (argv, files, output frames, check mode) | No C launcher |
| Stage0 Rust import/workspace driver | Selfhost import/interface resolution and multi-module driver (per imports-dev stage 5 contract) | No stage0 compiler at run time |
| Stage0 Rust `themis-check` as oracle | Selfhost checker parity for the claimed subset (R6.6 and beyond) with registered diagnostics/spans | Independent assurance and replacement |
| Option A generated aggregate | Real modules under `selfhost/src/` using explicit imports, once stage 5 contract exists | Maintainable source layout and real module boundaries |

The closed ABI/TIR surface (ABI 0.6.0, TIR 0.0.9/0.0.10) remains the contract
between generations; any new host/runtime symbol is an additive ABI decision,
not a private exception.

## 3. Staged plan

### S0. Freeze current evidence and contracts
Record the R6/Option A fixed point (`stage1==stage2` TIR, `stage2==stage3`
object), workspace bridge, resource policy (85% defaults, `--jobs`,
`--memory-limit`) and R6 acceptance. Keep stage0 as the trusted seed and oracle.

### S1. Per-module interface contract (with imports-dev)
Consume the stage 2c contract: stage0 resolves the graph, extracts
`themis.module_interface.v1` records, and either invokes stage1 per module with
provider records or links per-module TIR 0.0.10. Add selfhost parsing for
`import "ID" as alias`, qualified references (functions, constants, capabilities,
types, enum variants, record patterns), exported records/enums, and TIR 0.0.10
`module.imports`/`dispatch_external`/external named types. Exit evidence:
per-module TIR passes the 0.0.10 validator and fixtures; multi-file selfhost
workspace compiles per module and links/runs; per-module + linked fixed point.

### S2. Self-contained memory/runtime core
Port the required host runtime surface into Themis: allocator and resource
accounting, text/bytes, output sink, capability checks/derivation/revocation,
basic process/file/network entries actually used by the claimed subset. Start
by replacing the launcher-owned file I/O and allocator/arena path while stage0
still supplies the backend; keep a compatibility harness that runs old and new
runtime against the same fixtures. Exit evidence: differential tests for
allocation/quota/output/capability semantics; no behavior change in the selfhost
corpus.

### S2/S3 PoC status (1 January 2027)

A first Themis-authored native emitter is in `selfhost/backend/`:
`macho_emit.themis` builds an arm64 `MH_EXECUTE` with `__PAGEZERO`, `__TEXT`
(one `__text` section), `__LINKEDIT`, `LC_BUILD_VERSION` 14.0,
`LC_LOAD_DYLINKER /usr/lib/dyld`, `LC_MAIN`, and an in-process ad-hoc
`LC_CODE_SIGNATURE` (SHA-256 over four 4096-byte pages; CodeDirectory v2.0.4
`CS_ADHOC`; SuperBlob `0xfade0cc0`). `scripts/run_macho_backend.py` builds the
emitter with the stage0 seed, emits and audits the target. Observed artifact:
16,640 bytes, sha256
`54b6982b366bb507173d7c13d698c9c01110d3a5c81f4c1ee75e57e08723c934`;
`otool -L` empty, `nm -u` no symbols, `codesign --verify --strict` valid,
target runs with raw `write`/`exit` syscalls and exits 42, deterministic across
two emissions; tampering a code byte is rejected by codesign and killed by the
kernel (exit 137). Static `LC_UNIXTHREAD` images are rejected on this arm64
macOS, so `/usr/lib/dyld` is the unavoidable OS loader; no `LC_LOAD_DYLIB` is
present. The bootstrap C harness (`macho_driver.c`) only writes the emitter's
returned bytes; the target has no dependency on it or on stage0/LLVM/clang/
host-runtime. TIR constant-return ingestion is now implemented (`emit_tir_program`): a real
stage0 TIR document for `themis_main() -> Int` returning an `i64` constant is
parsed in Themis and emitted as a target (`ret 42` -> 16,640 bytes, sha256
`833e293dd40aaa79cd79aead66736be888e7ec2d35f7e5f20b4db50eef2bee11`, exit 42;
`ret 7` -> sha256 `99e12e3fd9bbb0e41ed7bfb7df298f51e6a8e956c71cd95556d4e860163e99e6`).
Next: arithmetic/control-flow TIR selection and a syscall-only basic runtime
(allocator/Text). See `selfhost/backend/README.md`.

### S3. Themis backend and loader
Choose and prototype one self-contained execution path:

- **Native path:** Themis-written lowering from TIR to a documented target
  object/executable format (ARM64 Mach-O first, matching the pinned ABI), with
  symbol/relocation/entry tables and no clang/LLVM/linker subprocess; or
- **Bytecode/VM path:** Themis-written bytecode emitter and VM/loader exposing
  the same ABI entry and runtime contract, with native bridges only where the
  claimed subset requires them.

Prototype on a tiny subset (`examples/hello` + one record/function program),
then the full selfhost corpus. Exit evidence: TIR -> self-contained artifact ->
run without stage0/LLVM/clang/Rust/C launcher in the environment.

### S4. Self-contained bootstrap chain
Define the bootstrap seed rule: stage0 may build the first self-contained
compiler (`SC1`) only. `SC1` must compile `selfhost/src` (real modules) to
`SC2` with no stage0/LLVM/clang/host runtime/C launcher; compare deterministic
outputs (`SC2` vs `SC3`). Report any remaining seed use as a blocker, not a
success. Exit evidence: environment-isolated `SC1 -> SC2 -> SC3` build and run
on a machine without the seed toolchain; fixed-point hashes recorded.

### S5. Release gate and claims
Update bootstrap/spec/release docs and recorded results at freeze. Retire the
Option A bridge only after real modules/imports replace it. No full V1 or fully
self-contained claim before S4 green.

## 4. Multi-file selfhost build readiness (bridge now, imports later)

Implemented now: `tests/selfhost/run_workspace_suite.py` + fixture. Stage0
`themis-build --workspace ... --check --emit-merged-source` resolves the graph
and emits one canonical linked module; stage1/stage2 compile it. Recorded 16/16
checks, 999-byte merged source, stage1==stage2 TIR
`1931b3ddff92484e71846b1053e6d6be096c23c3e19944fdc6f140eca994e796` (9,238 B),
exit 42. This is a regression bridge, not selfhost import syntax support.

Deferred until imports-dev's 2c contract: selfhost parser/qualified-name support
and per-module TIR/object emission. Do not add import parsing against a guessed
contract; stage0 remains the module resolver until the per-module interface
driver and object/link slice land. The 15 `tests/tir/external` fixtures and
`--emit-module-tir` output define the TIR 0.0.10 surface the selfhost emitter
must match.

## 5. Risks and invariants

- Bootstrap fixed point: any source-layout change (Option A or real modules)
  re-records TIR/object hashes and memory evidence; never silently lower the
  recursion budget.
- Memory: keep the 3 GB–class guarded runs and default 85% resource policy; the
  allocator-indexed resource ledger is required for linear arena destroy.
- ABI: output sinks and any self-contained runtime entries are published,
  closed-set decisions; no private language-module file write.
- Honesty: stage0 remains the seed and oracle until S4; bridge results do not
  claim real module support.
