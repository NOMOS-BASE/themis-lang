# Themis Lang

Themis Lang is an agent-native programming language and software assurance system. AI agents author Agent-Native Source (ANS); a compiler lowers it to versioned canonical TIR (Themis Intermediate Representation); an independent verifier establishes bounded assurance claims; and an independent policy engine controls promotion.

**Release set:** 0.2.1 · **Status:** early design, specification-first · **all 15 gates GATE-01 to GATE-15 `Passed` at release set 0.2.1** (GATE-15 re-recorded for the WP-32 pass-3 closure at revision `531b349`, with declared limitations; no 1.0.0 version exists)

Release set 0.2.0 (1 January 2027) consolidates the additive V1.1 and V1.2 closure tracks into one release. The V1 release set 0.1.0 and its gate records remain history; the 0.2.0 closure adds the editor language server, the language and runtime prerequisites, the network and system/Agent SDK closure, native execution closure, verifier coverage closure, benchmark and mutation closure, runtime-evolution closure and the permanent GATE-02 measurement scope.

Release set 0.2.1 (1 January 2027) is a PATCH, compatible release: the WP-32 pass-3 verifier closure re-records GATE-11 and GATE-15 at revision `531b349` — GATE-15 with V1-in-scope verifier unknown count = 0 (38 of 38 suite cases, 346 checks, 150 verifier crate tests; ruleset identity unchanged at `themis-verify.obligations.v3` 0.2.0), GATE-11 with the pass-3 mutation-campaign evidence (12 of 12 items unchanged) — and re-anchors the E14 mutation campaign pins (report SHA-256 `be2351709846cb0a31216b0fc8291d7ff61c3110bd75316116dee54fb3cf580d`, measured revision `0d3607c18b039f87ef2b8a4d84ca7724d81aae48`) with counts, survivors, scores and thresholds unchanged. The promotion policy text is refreshed at 0.0.5; no other companion artifact changes. Release set 0.2.0 and its records remain history.

## Start here

| Read | For |
|---|---|
| [Getting started](docs/getting-started.md) | Prerequisites, build the compiler, first native binary, the four [examples](examples/README.md). |
| [Tool and command reference](docs/manual.md) | All 22 release binaries, flags, input, output, exit status and workflow recipes. |
| [Documentation hub](docs/README.md) | Every document in the repository, grouped by question, audience and nature. |

Quickstart on macOS Apple Silicon ARM64 with Rust 1.101.0 and the pinned `/usr/bin/clang` Apple clang 21.0.0 (see [prerequisites](docs/getting-started.md)):

```
cd compiler && cargo build --release && cd ..
compiler/target/release/themis-build examples/hello.themis -o hello --source-root .
./hello; echo "exit=$?"
```

The build prints `themis-build: ok exe=hello ...` and the executable exits with status `42`, the value returned by `themis_main`. `themis-build` writes `hello` plus sidecar records into the current directory; remove them after the exercise.

## Status

| Gate | Stage | Recorded state |
|---|---|---|
| GATE-01 to GATE-08 | Readiness, Stage 0 and Stages A to F | `Passed`: GATE-01 `2e9b86f`, GATE-02 `cc729ae` (now under the permanent D-33 measurement scope; re-recorded at the V1.2 closure), GATE-03 `9e90d49`, GATE-04 `3755fdc`, GATE-05 `6631d40`, GATE-06 `5007c46`, GATE-07 `331b82e`, GATE-08 `f7deb2f` |
| GATE-09, GATE-10 | V1 acceptance (Language Design §20, Architecture §20) | `Passed` at revision `88c5583` at 0.1.0 (14 and 10 criteria), re-recorded at the V1.1 revision `4632291` with 15 and 11 criteria: AC-15 and architecture criterion 11 added by decision D-32 |
| GATE-11, GATE-12 | V1 acceptance (Assurance §20, Translation §14) | `Passed` at revision `88c5583` (12 and 12 items). GATE-11 was re-recorded unchanged at the V1.1 revision `4632291` and re-recorded at revision `531b349` for release set 0.2.1 after the WP-32 pass-3 mutation-campaign re-run (12 of 12 items unchanged; campaign report SHA-256 `be2351709846cb0a31216b0fc8291d7ff61c3110bd75316116dee54fb3cf580d`, thresholds unchanged). GATE-12 was re-recorded unchanged at `4632291` |
| GATE-13 | V1 standard library | `Passed` at revision `4632291` as the normative standard-library gate under D-32: 27 of 27 modules, 358 of 358 fixtures, 53 of 53 conformance IDs; the 0.1.0 record at `88c5583` is kept as history |
| GATE-14 | V1.1 editor integration and standard-library closure | `Passed` at revision `4632291`: LSP suite 24 of 24; GATE-13 closure evidence (358 of 358 fixtures, 27 of 27 modules, 53 of 53 conformance IDs, no `partial` standard-library row); language, host-buffer, TLS, DNS, WebSocket, HTTP, task-runtime and system/Agent SDK gap-closure fixtures pass; the GATE-09, GATE-10 and GATE-13 re-records are in the same revision. Declared limitations: the residual WP-22/WP-23 design decisions and the absence of automatic `capability_revoke` emission (revocation is explicit through the runtime symbol) |
| GATE-15 | V1.2 execution and verification closure | `Passed` at revision `531b349` for release set 0.2.1 (the 0.2.0 record at `4632291` is kept as history), **with declared limitations**: `DB-1.0` reached; native 147 of 147 cases; verifier obligations `themis-verify.obligations.v3` 0.2.0 with **V1-in-scope unknown count = 0**, 38 of 38 suite cases (346 checks) and 150 verifier crate tests; runtime evolution 0.1.0 with 58 of 58 cases and 537 checks; benchmark 0.0.5 with 28 of 28 cases; mutation campaign re-run at revision `0d3607c1` with 129 generated / 118 killed / 11 survived / 0 equivalent and all 125 rules covered (counts, scores and thresholds unchanged); GATE-02 re-recorded under D-33 |

The gate records, the revision identity and the evidence for each gate live in the [build plan](docs/plan/build-plan.md) §Gate records. Declared limitations are recorded with each gate record. At release set 0.2.1 they include: **verifier scope limits, not V1-in-scope unknowns** (the V1-in-scope unknown count is 0; the remaining unknown conditions are explicitly out-of-subset or out-of-fragment — non-`tree_borrows` aliasing, `unsupported_construct` (the `load`/`unload` low-level boundary), an uninhabited `call_indirect` `fn` type matching zero module functions, and capability components carried through composite arguments or call results; `proof_rejected` is internal proof-checker consistency; `low_level` functions are analyzed and an unresolved `call`/`dispatch` is a structural TIR-22 failure; accepted verification-depth and fragment limits are RC11 model-checking depth and the ABI `LOAD-01` object-file contract) recorded in [the verifier release record](docs/design/verifier-release-record.md); no real-language-model benchmark baseline (the schema 2.0 model-arm baseline is the deterministic built-in stub, not a measured model; the evidence gap is declared and not closed); the process-isolated native executable bridge of [THEMIS-REVEVO-001 §9.3 item 8](spec/runtime/themis-runtime-evolution.md) (no in-process Mach-O loading, nullary `i64` entry points only); the application-code mutation scope decided out of scope for V1 by DR-ASR-D15 revision 3, with the 11 mutation survivors remaining suite-strengthening work (`mut_ver_02` is an equivalence candidate requiring per-mutant review); and the GATE-14 residual WP-22/WP-23 design decisions and absence of automatic `capability_revoke` emission (revocation is explicit through the runtime symbol). The native path targets macOS Apple Silicon ARM64. Do not treat the compiler as production-ready. The [feature roadmap](docs/feature-roadmap.md) states what the release covers and what is Post-V1 or not planned.

## What is in the repository

```
spec/        normative specification set (6 documents at 0.2.1) and companion artifacts: grammar v1.2 (0.0.39), TIR schema 0.0.9, diagnostics registry 0.0.6, ABI 0.5.0 (61 host runtime symbols), bytecode 0.0.2, preservation 0.0.5, standard library 0.0.8, runtime evolution 0.1.0, benchmark 0.0.5, promotion policy 0.0.5
compiler/    cargo workspace: 24 crates, 18 of them building 22 release binaries
std/         27 standard-library modules
tests/       19 conformance suites under tests/, each with its RESULTS.md record (including tests/verify and tests/stdlib)
examples/    hello, add2, counter and invalid source programs
docs/        documentation hub, guidance, roadmaps, plans, design records and decisions
policy/      ecosystem policies (IP, licensing, publishing, trademark, contribution, governance)
scripts/     check-docs.py (documentation consistency) and check-dco.py (sign-off)
.github/     workflows: docs-check, pages, rust and dco
```

## Documentation

The [documentation hub](docs/README.md) lists every tracked document with its audience and nature. The normative specification set consists of the six documents below; all six are at version 0.2.1. Read the Documentation Index first: it owns the authority map and the consolidated decision register (81 rows DECIDED, 0 OPEN, with 48 decision records: D-32 and D-33 added at the closure; the 0.1.0 release recorded 79).

| Document | Authoritative for | Path |
|---|---|---|
| Themis Language Design Specification | Source syntax, types, memory, effects and concurrency | [`spec/language/themis-language-design-spec.md`](spec/language/themis-language-design-spec.md) |
| Themis Language and AI-Native Systems Architecture | Components, compiler, TIR, execution and agent interface | [`spec/architecture/themis-architecture-spec.md`](spec/architecture/themis-architecture-spec.md) |
| Themis Assurance Specification | Verification obligations, assurance statuses, claims, evidence and promotion | [`spec/assurance/themis-assurance-spec.md`](spec/assurance/themis-assurance-spec.md) |
| Themis Translation Specification | Translator profiles, claim schemas, TCTL and human review | [`spec/translation/themis-translation-spec.md`](spec/translation/themis-translation-spec.md) |
| Themis Lang Documentation Index | Document inventory, authority mapping, decision register and compatibility rules | [`spec/documentation-index.md`](spec/documentation-index.md) |
| Themis Versioning Policy | Version bumps, release tags and compatibility records | [`spec/compatibility/versioning-policy.md`](spec/compatibility/versioning-policy.md) |

Where a non-normative document conflicts with a normative specification, the owning specification governs.

## Assurance and verification

- **One semantic authority.** The compiler, the independent verifier `themis-verify` (`tir-verify` 0.1.0, ruleset `themis-verify.obligations.v3` 0.2.0), the optimizer and the translators consume the same versioned canonical TIR, at schema version 0.0.9 (53 instruction kinds, including the WP-27 bytes primitives, `fn_ref`, `call_indirect` and `byte_text`, and `requires` rights on grant capability arguments).
- **Static-first verification.** Every claim carries one of eight assurance statuses with a recorded status basis; a verifier verdict never collapses them into a pass state, and obligations outside the declared logic are reported `unknown`. The verifier reports all 11 obligation ids; `VR-EXH` and `VR-ABI` are re-derived semantically under ruleset v3. Under the WP-32 pass-3 closure the V1-in-scope unknown count is 0; the remaining unknown conditions are out-of-subset or out-of-fragment classifications, and `VR-SCP`, `VR-EXH` and `VR-ABI` have no unknown triggers.
- **Fail-closed promotion.** An independent policy engine decides promotion; missing, stale, invalid or unknown evidence blocks, and a translator report never counts as evidence or as authorization.
- **Evidence on record.** Each gate record names its criteria, revision identity, evidence artifact and check output; the recorded suite results under [`tests/`](docs/README.md#conformance-results) are linked from the [documentation hub](docs/README.md). The tracked verifier suite [`tests/verify`](tests/verify/RESULTS.md) records 38 of 38 cases and 346 checks (with 150 verifier crate tests); all 19 conformance suites pass and `cargo test` records 1846 passing tests at the release revision.

Full gate records and declared limitations: [build plan](docs/plan/build-plan.md) §Gate records.

## Licensing, contributing and governance

- **License:** Apache License 2.0 (`Apache-2.0`); see [LICENSE](LICENSE) and [NOTICE](NOTICE).
- **Contributing:** read [CONTRIBUTING.md](CONTRIBUTING.md) before you open a change; all participants follow the [Code of Conduct](CODE_OF_CONDUCT.md). Report vulnerabilities privately through [SECURITY.md](SECURITY.md).
- **Governance:** roles, decision process and versioning policy are in [GOVERNANCE.md](GOVERNANCE.md); the ecosystem policies are indexed in [policy/README.md](policy/README.md).

The rendered specification set is published at https://nomos-base.github.io/themis-lang/. Questions and proposals belong in [Discussions](https://github.com/NOMOS-BASE/themis-lang/discussions); issues go through the [issue templates](https://github.com/NOMOS-BASE/themis-lang/issues/new/choose).

## Supporting documents

The table lists the core supporting documents; the complete list, including companion artifacts, plans, design records, decision records and conformance results, is in the [documentation hub](docs/README.md). Supporting documents are non-normative.

| Document | Kind | Path |
|---|---|---|
| Getting started | Guidance | [`docs/getting-started.md`](docs/getting-started.md), [`examples/`](examples/README.md) |
| Tool and command reference | Guidance | [`docs/manual.md`](docs/manual.md) |
| Landing page: what works, evidence, roadmap, honest status | Guidance | [`docs/landing.md`](docs/landing.md) |
| Feature roadmap | Roadmap | [`docs/feature-roadmap.md`](docs/feature-roadmap.md) |
| Technical roadmap | Roadmap | [`docs/technical-roadmap.md`](docs/technical-roadmap.md) |
| Build plan | Plan | [`docs/plan/build-plan.md`](docs/plan/build-plan.md) |

Development checks: `python3 scripts/check-docs.py` (run by the `docs-check` workflow on every push) and `python3 scripts/check-dco.py` (run by the `dco` workflow on every pull request).

Last updated: 1 January 2027
