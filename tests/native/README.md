# Native conformance suite (Stage C: WP-11 / WP-12)

Conformance suite for the native path of the Apple ARM64 ABI profile
([spec ABI](../../spec/abi/themis-abi-arm64.md)), the reference TIR evaluator and the
validated bytecode VM (WP-12). The suite is read-only against compiler sources:
it runs the release binaries `themis-build` and `themis-lower`, plus a small QA
harness crate under `tests/native/harness/` that links the existing
`themis-tir`, `themis-tir-opt`, `themis-bytecode` and `themis-vm` crates so the
reference evaluator and the VM are reachable from Python.

## Replay

From the repository root:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
python3 tests/native/run_native_suite.py
python3 tests/native/run_native_suite.py --report tests/native/RESULTS.json
```

The runner resolves the repository root from its own path, so it can be started
from any current directory. It builds the required release packages with
`cargo build --release` into `compiler/target/release`, builds the QA harness
into a temporary target directory, and removes its temporary work directory at
the end (`--keep` keeps it).

Required host tools: `/usr/bin/file`, `/usr/bin/otool`, `/usr/bin/nm`,
`/usr/bin/dwarfdump`, plus the pinned `/usr/bin/clang` (Apple clang
21.0.0, clang-2100.5.3.3). A missing tool aborts the run with `FAIL:`.

## Layout

```text
tests/native/run_native_suite.py         runner (python3 stdlib, ASCII)
tests/native/bytecode_projection.py      TIR 0.0.7 (DB-0.1 subset) -> THEMIS-BYTECODE-001 container projection
tests/native/harness/                    QA harness crate: ref / vm / validate / tir-hash JSON commands
tests/native/cases/<name>/               e2e cases: main.themis (source) or tir.json (TIR), expected.json
tests/native/abi/<case>/                 ABI conformance probes: probe.themis, expected.json
tests/native/debug/multifile/            two-file external span table fixture for CMP-MAP-01
tests/native/negative/<name>/            unsupported TIR and panic runtime-check cases: tir.json, expected.json
tests/native/wp12/unsupported_div/       TIR outside DB-0.1 (div) for unsupported reporting
tests/native/RESULTS.json                machine-readable report of the recorded run
tests/native/RESULTS.md                  recorded run tables, hashes and findings
tests/native/FEATURE-MAP.md              spec clause and exit-criteria coverage map
```

## Groups

| Group | What it checks |
|---|---|
| `e2e` | 15 programs (10 ANS sources, 5 TIR documents): `themis-build` -> Mach-O arm64 exe -> native exit; two builds equal in IR text, span table, source map, provenance and object; exit equals the TIR reference evaluator and the validated bytecode VM on the same TIR |
| `abi` | 25 ABI suite cases: static checks on the emitted assembly and runtime value checks on the macOS arm64 executable; aggregate checks across all probe listings |
| `debug` | ECMA-426 source map schema and trace to the span table, single-table agreement with DWARF 5, two-file fixture, three negative broken-link cases, DWARF sections in `app.o` |
| `provenance` | `themis.build_provenance.v1` closed record, pinned Apple clang 21.0.0 toolchain, digest bindings, negative floating/minor/missing pins, two-build determinism |
| `negative` | Unsupported TIR rejected with a deterministic code; panic lowers to `_themis_rt_panic` with the exact runtime-check record string, SIGABRT or SIGTRAP |
| `wp12` | Shared differential corpus (reference evaluator vs VM on the same TIR) and malformed/unvalidated/unsupported bytecode rejection before execution |

## e2e case format

A case directory holds either `main.themis` (ANS source, lowered with
`themis-lower --json`) or `tir.json` (hand-authored TIR 0.0.7 document), plus
`expected.json` with `{"group": "e2e", "value": <i64>, "exit": <value & 0xff>}`.
TIR cases are used where the ANS lowerer emits a `br` terminator that is outside
the reference evaluator DB-0.1 subset, so the reference evaluator, the VM and
the native exe can still be compared three ways.

Two builds of each case are produced (`app` and `app2` in the work directory):
IR text, span table, source map, provenance and object must be byte-identical.
The linked executable bytes are not identical (Mach-O UUID and build record
digest differ); this matches the upstream recorded decision
`reproducible_binary=false` and is reported as a note, not a failure.

## WP-12 shared corpus and bytecode projection

The WP-12 shared corpus is the 15 e2e cases. `bytecode_projection.py` maps a
canonical TIR document in the closed DB-0.1 subset (const, let, binop with
add/sub/mul/eq/lt, call, return, cond_br with return-only arms, i64/bool/unit)
to a THEMIS-BYTECODE-001 container in the JSON framing projection of spec
section 2 ([bytecode spec](../../spec/bytecode/themis-bytecode.md)). Each
function id is also exported as a symbol so that VM calls can resolve callees;
the projection raises `UnsupportedProjection` for anything outside DB-0.1 and
never approximates. The harness runs the container through `themis_vm::run_bytes`,
which decodes and validates before executing; malformed containers, payload-form
errors and invalid modules are rejected by the decoder or validator and never
produce a computed value.

Negative WP-12 cases cover: wrong magic, wrong format version, payload length
mismatch, odd payload hex, non-JSON module payload, undeclared value, type
mismatch, missing obligation facts, identity mismatch, missing terminator,
unknown callee, unknown bytecode instruction (`div`) and an unsupported TIR
program (`8 div 2`) reported as unsupported by both the reference evaluator and
the projection.

## ABI suite method

Each probe is an ANS module built with `themis-build`. The two observation parts
are:

1. static: regex assertions on the emitted `<module_id>.s` listing (argument
   register loads, stack argument reads, sret writes, symbol naming through
   `nm -m`, startup call order through `otool -tvV`) and, for atomics/sum tags,
   assertions on the emitted LLVM IR listing;
2. runtime: the probe exits with the expected value on macOS arm64, so the
   argument/result placement is also checked end to end.

The QA method observes the assembly listing and the runtime result rather than
capturing a register buffer from an assembly probe callee. `ABI-13` reports the
number of writes to `x19`-`x28` across all probe listings (zero at `-O0`, so the
preservation check is vacuous and recorded as such).

The assembly expectations for `ABI-07`, `ABI-09` and `ABI-12` were checked
against the pinned `/usr/bin/clang` with equivalent C structs for
`arm64-apple-macosx14.0.0`: a 24-byte struct parameter arrives by address in
`x0` and a `{i64, f64}` record arrives in `x0`/`x1`. For `ABI-12` the caller
puts the result buffer address in `x8` (`add x8, sp, #N` then `bl`) and the
callee, at `-O0`, copies it (`mov x9, x8`) and writes the 24-byte result
through the copied register (`str xN, [x9]`, `[x9, #8]`, `[x9, #16]`), which is
the pinned clang 21.0.0 `-O0` shape. A direct `[x8]` store only appears at
`-O1` (or incidentally from a const-pool `ldr q0, [x8]`), so the `ABI-12`
fixture asserts the caller `x8` setup, `mov xN, x8` followed by a store through
that register, and the `ptr sret({ i64, i64, i64 })` shape in `app.ll`.

## Recorded divergences

- `module_id` symbols may contain `.`; the ABI name grammar excludes `.` and the
  lowerer accepts `.` as a recorded upstream decision
  (`compiler/crates/llvm/src/metadata.rs:25-29`). Suite probes for `ABI-18` use
  an underscore-only module id so the naming case itself is unambiguous.
- DWARF 5 is carried by the object `app.o` and the assembly listing; Apple `ld`
  strips DWARF from the linked executable, so the suite inspects `app.o` with
  `dwarfdump`.
- `x19`-`x28` are never written by `-O0` code in the probes, so `ABI-13` is a
  vacuous preservation check in this corpus.

## Current state

All 85 cases pass (e2e 15, abi 25, debug 10, provenance 3, negative 3,
wp12 29) after the ABI and DWARF fixes (`4c639f6`, `c5ecb53`, `787a376`,
`2bc3561`). The runner exits zero and two consecutive runs write identical
`RESULTS.json` bytes; see `RESULTS.md` for the full tables and stable hashes.
