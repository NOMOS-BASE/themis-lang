# Themis Lang

Themis Lang is an agent-native programming language and software assurance system. AI agents author Agent-Native Source (ANS); a compiler lowers it to versioned canonical TIR (Themis Intermediate Representation); an independent verifier establishes bounded assurance claims; and an independent policy engine controls promotion.

**Release set:** 0.3.0 · **Status:** early design, specification-first · **all 15 V1 gates GATE-01 to GATE-15 remain `Passed` and GATE-16 (post-V1 expansion) is `Passed` at release set 0.3.0** (declared limitations; no 1.0.0 version exists)

Release set 0.3.0 (1 January 2027) is a MINOR release-set milestone that opens the additive, bounded post-V1 expansion track under decision [D-34](docs/decisions/DR-IDX-D34.md) while keeping the V1 subset, all V1 decisions, the V1 preservation contract and the V1 promotion scope unchanged. GATE-16 records the post-V1 expansion with its declared limitations; the V1 gates GATE-01 to GATE-15 remain `Passed` with their recorded history. The release adds the bounded post-V1 language surfaces (information-flow control, the bounded refinement and dependent-index fragment, user-defined effect handlers, trait specialization and detached tasks), LSP completion and navigation, the loopback remote package registry (`themis-registry`), the loopback distributed runtime (`themis-dist`), the bounded self-hosted bootstrap (SB-0.1 + R1/R2/R3 full-language extension compiler front end with a stage1/stage2 TIR fixed point and stage2/stage3 object identity; not full V1 self-hosting) and the post-V1 closure evidence audit. Registry and distributed response writes use a separate `--response-timeout-ms` budget (default 5000 ms, range 1 to 3600000), and client transport deadlines (`--timeout-ms` / `--client-timeout-ms`) start before connect and bound connect and the response read, with each request write phase bounded by a write timeout derived from the remaining budget. Release sets 0.2.1 and 0.2.0 and their records remain history.

## Start here

| Read | For |
|---|---|
| [Getting started](docs/getting-started.md) | Prerequisites, build the compiler, first native binary, the four [examples](examples/README.md). |
| [Tool and command reference](docs/manual.md) | All 25 release binaries, flags, input, output, exit status and workflow recipes, including the post-V1 registry, distributed-runtime and post-V1 runtime binaries. |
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
| GATE-11, GATE-12 | V1 acceptance (Assurance §20, Translation §14) | `Passed`. GATE-11 is re-recorded at release set 0.3.0 (revision `5e0b7e63`): 12 of 12 items pass; item 11 cites the closed E14 mutation campaign at revision `5e0b7e63` — 129 generated / 129 killed / 0 survived / 0 equivalent, 125 of 125 rules fully killed, report SHA-256 `06b0ae4d05659bd0f90dcf2e0810bd5936a74e820016df77e50d1fa76eea4eaa`, thresholds unchanged. History: 0.1.0 record at `88c5583`, re-recorded at `4632291` and at `531b349` for 0.2.1 (the 0.2.1 record with 11 survivors is kept as history). GATE-12 was re-recorded unchanged at `4632291` |
| GATE-13 | V1 standard library | `Passed` at revision `4632291` as the normative standard-library gate under D-32: 27 of 27 modules, 358 of 358 fixtures, 53 of 53 conformance IDs; the current tracked run records 363 of 363 fixtures at THEMIS-STDLIB-001 0.0.8; the 0.1.0 record at `88c5583` is kept as history |
| GATE-14 | V1.1 editor integration and standard-library closure | `Passed` at revision `4632291`: LSP suite 24 of 24; GATE-13 closure evidence (358 of 358 fixtures, 27 of 27 modules, 53 of 53 conformance IDs, no `partial` standard-library row); language, host-buffer, TLS, DNS, WebSocket, HTTP, task-runtime and system/Agent SDK gap-closure fixtures pass; the GATE-09, GATE-10 and GATE-13 re-records are in the same revision. Declared limitations: the residual WP-22/WP-23 design decisions and the absence of automatic `capability_revoke` emission (revocation is explicit through the runtime symbol; automatic lexical revocation since implemented at 0.3.0) |
| GATE-15 | V1.2 execution and verification closure | `Passed` at release set 0.3.0 (re-recorded at revision `5e0b7e63`; the 0.2.1 record at `531b349` and the 0.2.0 record at `4632291` are kept as history), **with declared limitations**: `DB-1.0` reached; native 147 of 147 cases; verifier obligations `themis-verify.obligations.v3` 0.2.0 with **V1-in-scope unknown count = 0**, 38 of 38 suite cases (346 checks) and 150 verifier crate tests; runtime evolution 0.1.0 with 58 of 58 cases and 537 checks; benchmark 0.0.5 with 28 of 28 cases; E14 mutation campaign at revision `5e0b7e63` with 129 generated / 129 killed / 0 survived / 0 equivalent and 125 of 125 rules fully killed (report SHA-256 `06b0ae4d05659bd0f90dcf2e0810bd5936a74e820016df77e50d1fa76eea4eaa`; durations 126636 / 86095 / 58320 ms, total 271069 ms; thresholds unchanged); GATE-02 re-recorded under D-33 |
| GATE-16 | Post-V1 expansion (WP-36 to WP-41) | `Passed` at release set 0.3.0 **with declared limitations**: bounded post-V1 language slices (IFC, refinement/dependent fragment, user-defined effect handlers 42 of 42, trait specialization, detached tasks 28 of 28), LSP completion and navigation (38 of 38 cases, 71 crate tests), registry 52 of 52 cases (32 crate tests), distributed runtime 46 of 46 cases (37 crate tests), post-V1 closure audit 7 of 7 items (99 of 99 checks), self-hosted bootstrap on SB-0.1 + R1/R2/R3 full-language extension (335 of 335 checks: 105 SB-0.1 + 229 R1/R2/R3 corpus + 1 gate; 21-positive/13-negative R1/R2/R3 corpus; stage1/stage2 byte-identical TIR, stage2/stage3 byte-identical object, stage0-to-stage1 declared structural projection on the SB-0.1 corpus; R3 working record at revision `a1b7a201e5bc37a7bdb4a3ddd8ce428ea15ba7b3` with `working_tree_dirty: true`, clean-tree refresh pending at freeze), and the E14 mutation closure (129 generated / 129 killed / 0 survived / 0 equivalent at revision `5e0b7e63`; report SHA-256 `06b0ae4d05659bd0f90dcf2e0810bd5936a74e820016df77e50d1fa76eea4eaa`; durations 126636 / 86095 / 58320 ms, total 271069 ms); retained limits include no general dependent types or theorem proving, no TIR lowering of user effects, loopback-only registry and distributed runtime with no TLS and no TIR/bytecode/stdlib execution, LSP subset limits, SB-0.1 + R1/R2/R3 self-hosting only (not full V1; R3 declared partials remain for scope tasks/cancel/join/checkpoint, non-identity conversion execution, general traits/impls, capability entry_grants/audit, capability/borrow/linearity checking, export const and R4-R6 items), and the retained V1 verifier, benchmark and native-target limitations |

The gate records, the revision identity and the evidence for each gate live in the [build plan](docs/plan/build-plan.md) §Gate records. Declared limitations are recorded with each gate record. At release set 0.3.0 they include: **verifier scope limits, not V1-in-scope unknowns** (the V1-in-scope unknown count is 0; the remaining unknown conditions are explicitly out-of-subset or out-of-fragment — non-`tree_borrows` aliasing, `unsupported_construct` (the `load`/`unload` low-level boundary), an uninhabited `call_indirect` `fn` type matching zero module functions, and capability components carried through composite arguments or call results; `proof_rejected` is internal proof-checker consistency; `low_level` functions are analyzed and an unresolved `call`/`dispatch` is a structural TIR-22 failure; accepted verification-depth and fragment limits are RC11 model-checking depth and the ABI `LOAD-01` object-file contract) recorded in [the verifier release record](docs/design/verifier-release-record.md); no real-language-model benchmark baseline (the schema 2.0 model-arm baseline is the deterministic built-in stub, not a measured model; the evidence gap is declared and not closed); the process-isolated native executable bridge of [THEMIS-REVEVO-001 §9.3 item 8](spec/runtime/themis-runtime-evolution.md) (no in-process Mach-O loading, nullary `i64` entry points only); the application-code mutation scope decided out of scope for V1 by DR-ASR-D15 revision 3, with all 11 E14 mutation survivors closed by strengthened tests and the campaign re-run on the final revision; the bounded post-V1 fragments and retained limitations recorded under GATE-16; and the GATE-14 residual WP-22/WP-23 design decisions (automatic lexical `capability_revoke` since implemented at 0.3.0; see [the post-V1 closure record](docs/design/post-v1-closure.md) section 10.6). The native path targets macOS Apple Silicon ARM64. Do not treat the compiler as production-ready. The [feature roadmap](docs/feature-roadmap.md) states what the release covers and what is Post-V1 or not planned.

## What is in the repository

```
spec/        normative specification set (6 documents at 0.3.0) and companion artifacts: grammar v1.3 (0.0.40), TIR schema 0.0.9, diagnostics registry 0.0.6, ABI 0.5.0 (61 host runtime symbols), bytecode 0.0.2, preservation 0.0.5, standard library 0.0.8, runtime evolution 0.1.0, benchmark 0.0.5, promotion policy 0.0.6, LSP 0.1.0, registry 0.1.1, distributed runtime 0.1.1, post-V1 language extensions 0.1.0, self-hosted bootstrap 0.3.0
compiler/    cargo workspace: 27 crates, 21 of them building 25 release binaries; 6 are libraries only (lexer, tir, bytecode, vm, host-runtime, diag)
std/         27 standard-library modules
tests/       conformance suites under tests/, each with its RESULTS.md record (including tests/verify, tests/stdlib, tests/lsp, tests/registry, tests/distributed, tests/post-v1 and the post-V1 language suites)
examples/    hello, add2, counter and invalid source programs
docs/        documentation hub, guidance, roadmaps, plans, design records and decisions
policy/      ecosystem policies (IP, licensing, publishing, trademark, contribution, governance)
scripts/     check-docs.py (documentation consistency) and check-dco.py (sign-off)
.github/     workflows: docs-check, pages, rust and dco
```

## Documentation

The [documentation hub](docs/README.md) lists every tracked document with its audience and nature. The normative specification set consists of the six documents below; all six are at version 0.3.0. Read the Documentation Index first: it owns the authority map and the consolidated decision register (82 rows DECIDED, 0 OPEN, with 49 decision records: D-34 added for the post-V1 expansion; the 0.2.1 release recorded 81 rows and 48 records).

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
- **Evidence on record.** Each gate record names its criteria, revision identity, evidence artifact and check output; the recorded suite results under [`tests/`](docs/README.md#conformance-results) are linked from the [documentation hub](docs/README.md). The tracked verifier suite [`tests/verify`](tests/verify/RESULTS.md) records 38 of 38 cases and 346 checks (with 150 verifier crate tests); the post-V1 evidence includes LSP 38 of 38 cases (71 crate tests), registry 52 of 52 cases (32 crate tests), distributed 46 of 46 cases (37 crate tests), effect handlers 42 of 42 cases (20 positive, 22 negative; `themis-post` 13 tests), detached tasks 28 of 28 cases, self-hosted bootstrap 335 of 335 checks (105 SB-0.1 + 229 R1/R2/R3 corpus + 1 gate; 21-positive/13-negative R1/R2/R3 corpus), standard library 363 of 363 fixtures (27 modules, 53 conformance IDs), and the post-V1 closure audit 7 of 7 items (99 of 99 checks), with the new and existing conformance suites recorded in their own `RESULTS.md` files at the release revision. The independent whole-repo audit at the frozen release tree is [`docs/design/post-v1-audit.md`](docs/design/post-v1-audit.md) (no blocker; residual observations declared).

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
