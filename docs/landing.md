# Themis Lang

**Release set:** 0.0.71
**Updated:** 1 January 2027

Themis Lang is an agent-native programming language and software assurance system. AI agents author Agent-Native Source (ANS); the compiler lowers it to versioned canonical TIR (Themis Intermediate Representation); an independent verifier establishes bounded assurance claims; and an independent policy engine controls promotion. Every artifact the toolchain produces is revision-bound and evidence-linked, so a claim about a program can be checked against a recorded source revision instead of trusted.

## What works today (V1)

- **Source to canonical TIR and independent verification.** `themis-parse`, `themis-check`, `themis-lower`, `tir-check` and `tir-verify` (0.1.0, ruleset `themis-verify.obligations.v2` 0.1.0) run on the V1 grammar (0.0.38) and TIR schema 0.0.8; the TIR suite records 46 passing fixtures ([`tests/tir/RESULTS.md`](../tests/tir/RESULTS.md)) and the verifier emits claims and evidence without reading compiler internals.
- **Native ARM64 executable.** `themis-build` and `themis-llc` (`themis-llvm` 0.0.1) lower the defined-behaviour subset `DB-0.1` to a Mach-O arm64 executable with DWARF 5 and an ECMA-426 source map from one TIR span table, with pinned-toolchain provenance; the native suite records 98 of 98 cases ([`tests/native/RESULTS.md`](../tests/native/RESULTS.md)).
- **Bytecode and VM.** `themis-bytecode` 0.0.1 and `themis-vm` 0.0.1 provide the bytecode container, load-time validator, interpreter and reference TIR evaluator; the 35 WP-12 cases pass inside the native suite.
- **Assurance evidence.** `themis-assurance` 0.0.1 validates evidence packages, keeps the eight assurance statuses distinct, propagates effective status, detects staleness and recomputes the JCS package hash; 34 cases pass ([`tests/assurance/RESULTS.md`](../tests/assurance/RESULTS.md)).
- **Translator, TCTL and fail-closed policy.** `themis-translate` 0.1.0 generates and validates translator reports for the six profiles, runs the TCTL checks and validates review records (51 cases); `themis-policy` 0.0.1 decides promotion with the default V1 rule set, rejects weakening and fails closed on missing, stale, invalid or unknown evidence (38 cases) ([`tests/translator/RESULTS.md`](../tests/translator/RESULTS.md), [`tests/policy/RESULTS.md`](../tests/policy/RESULTS.md)).
- **Runtime evolution.** `themis-runtime` 0.0.1 replaces, rolls back and unloads L4 bytecode-tier units behind the reachability registry and state migration contract; `themis-supervisor` 0.0.1 adds health probing, bounded restart and durable state recovery; 54 of 54 cases pass ([`tests/runtime-evolution/RESULTS.md`](../tests/runtime-evolution/RESULTS.md)).
- **Standard library.** 27 modules ship under `std/` ([standard library companion artifact](../spec/stdlib/themis-stdlib.md)) with 318 of 318 fixtures passing, 27 of 27 modules and 53 of 53 conformance IDs ([`tests/stdlib/RESULTS.md`](../tests/stdlib/RESULTS.md)).
- **Agent interface and benchmark.** `themis-agent` 0.0.1 serves the 17 closed operations of THEMIS-AGENT-001 (52 of 52 cases); `themis-bench` 0.0.1 runs the sealed corpus with the thresholds fixed by [DR-LDS-O15](decisions/DR-LDS-O15.md) (23 of 23 cases) ([`tests/agent/RESULTS.md`](../tests/agent/RESULTS.md), [`tests/bench/RESULTS.md`](../tests/bench/RESULTS.md)).
- **Diagnostics.** 121 stable codes across 13 categories (schema 1.2), 131 passing cases, lossless LSP 3.17 and SARIF 2.1.0 adapters, and a language server with 24 passing cases ([`tests/diagnostics/RESULTS.md`](../tests/diagnostics/RESULTS.md), [`tests/lsp/RESULTS.md`](../tests/lsp/RESULTS.md)).

## How it is proven

All 13 gates GATE-01 to GATE-13 are `Passed`: the eight stage gates GATE-01 to GATE-08, the four V1 acceptance gates GATE-09 to GATE-12 (criteria 14 of 14, 10 of 10, 12 of 12 and 12 of 12) and the standard-library gate GATE-13. Gate records with criteria, revision identity, evidence artifact and check output are in the [build plan](plan/build-plan.md) §Gate records; the recorded suite results are under `tests/*/RESULTS.md` (grammar 5 suites, type 100, TIR 46, diagnostics 131, ownership 60, effects 26, errors 37, native 98, preservation 22, packages 41, assurance 34, translator 51, policy 38, agent 52, bench 23, runtime-evolution 54, LSP 24, stdlib 318 of 318). The [technical roadmap](technical-roadmap.md) summarizes the gates and work package status.

## Roadmap

Stages A to F are complete, the V1 acceptance gates are `Passed`, and the V1 release condition of the build plan is met. Items deferred beyond V1 per the [feature roadmap](feature-roadmap.md) are the distributed runtime, the remote package registry, the self-hosted compiler and dependent and refinement types; information-flow control, user-defined effect handlers, trait specialization and detached tasks are not planned for V1.

## Start in 2 minutes

On macOS Apple Silicon ARM64 with Rust 1.101.0 and the pinned Apple clang 21.0.0:

```
cd compiler && cargo build --release && cd ..
compiler/target/release/themis-build examples/hello.themis -o hello --source-root .
./hello; echo "exit=$?"
```

The executable exits with status `42`. Read [Getting started](../docs/getting-started.md) for prerequisites and the pipeline walk, [Tool and command reference](../docs/manual.md) for all 22 binaries and workflow recipes, the [examples](../examples/README.md) for the four source programs, and the [documentation hub](../docs/README.md) for every document.

## Honest status

Release set 0.0.71, early design, no 1.0.0 version. The native path targets the macOS Apple Silicon ARM64 subset `DB-0.1` only; the verifier reports `unknown` outside its declared logic, so coverage is bounded; `themis-build` accepts `-O0` only, and the linked executable is not byte-reproducible although the IR, span table, source map, provenance and object file are. Declared limitations recorded with the gate records are `BP-CHG-01`, the AC-12 deterministic template-proxy benchmark arms, the E14 mutation campaign scope and the standard-library QA gaps in [`tests/stdlib/README.md`](../tests/stdlib/README.md). Runtime evolution runs on the L4 bytecode tier only and rejects `aot_native` units with `REVO-ERR-TIER`. Do not treat the compiler as production-ready.

Last updated: 1 January 2027
