# Themis Lang

Themis Lang is an agent-native programming language and software assurance system. AI agents author Agent-Native Source (ANS); a compiler lowers it to versioned canonical TIR (Themis Intermediate Representation); an independent verifier establishes bounded assurance claims; and an independent policy engine controls promotion.

**Release set:** 0.1.0 · **Status:** early design, specification-first · **V1: all 13 gates GATE-01 to GATE-13 `Passed`** (V1 release condition met; no 1.0.0 version exists)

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
| GATE-01 to GATE-08 | Readiness, Stage 0 and Stages A to F | `Passed`: GATE-01 `2e9b86f`, GATE-02 `cc729ae` (under plan change record `BP-CHG-01`), GATE-03 `9e90d49`, GATE-04 `3755fdc`, GATE-05 `6631d40`, GATE-06 `5007c46`, GATE-07 `331b82e`, GATE-08 `f7deb2f` |
| GATE-09 to GATE-12 | V1 acceptance (Language Design §20, Architecture §20, Assurance §20, Translation §14) | `Passed` at revision `74cfe9d` (14 of 14, 10 of 10, 12 of 12 and 12 of 12 criteria), re-recorded at revision `88c5583` with unchanged verdicts |
| GATE-13 | V1 standard library | `Passed` at revision `88c5583`: 27 of 27 modules under `std/`, 318 of 318 fixtures, 53 of 53 conformance IDs |

The gate records, the revision identity and the evidence for each gate live in the [build plan](docs/plan/build-plan.md) §Gate records. Declared limitations are recorded with each gate record: `BP-CHG-01`, the AC-12 deterministic template-proxy benchmark arms, the E14 mutation campaign scope and the standard-library gaps in [tests/stdlib/README.md](tests/stdlib/README.md). The native path targets macOS Apple Silicon ARM64 and covers the defined-behaviour TIR subset `DB-0.1`; the Stage F runtime evolution runs on the L4 bytecode tier and rejects `aot_native` units with `REVO-ERR-TIER`. Do not treat the compiler as production-ready. The [feature roadmap](docs/feature-roadmap.md) states what V1 covers and what is Post-V1 or not planned.

## What is in the repository

```
spec/        normative specification set (6 documents) and companion artifacts
compiler/    cargo workspace: 22 release binaries and 6 library-only crates under compiler/crates/
std/         27 standard-library modules
tests/       conformance suites per area, each with its RESULTS.md record
examples/    hello, add2, counter and invalid source programs
docs/        documentation hub, guidance, roadmaps, plans, design records and decisions
policy/      ecosystem policies (IP, licensing, publishing, trademark, contribution, governance)
scripts/     check-docs.py (documentation consistency) and check-dco.py (sign-off)
.github/     workflows: docs-check, pages, rust and dco
```

## Documentation

The [documentation hub](docs/README.md) lists every tracked document with its audience and nature. The normative specification set consists of the six documents below; all six are at version 0.1.0. Read the Documentation Index first: it owns the authority map and the consolidated decision register (80 rows DECIDED, 0 OPEN at the current working set; the 0.1.0 release recorded 79).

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

- **One semantic authority.** The compiler, the independent verifier `themis-verify` (`tir-verify` 0.1.0), the optimizer and the translators consume the same versioned canonical TIR, at schema version 0.0.8.
- **Static-first verification.** Every claim carries one of eight assurance statuses with a recorded status basis; a verifier verdict never collapses them into a pass state, and obligations outside the declared logic are reported `unknown`.
- **Fail-closed promotion.** An independent policy engine decides promotion; missing, stale, invalid or unknown evidence blocks, and a translator report never counts as evidence or as authorization.
- **Evidence on record.** Each gate record names its criteria, revision identity, evidence artifact and check output; the recorded suite results under [`tests/`](tests/stdlib/RESULTS.md) are linked from the [documentation hub](docs/README.md).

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
| Landing page: what works in V1, evidence, roadmap, honest status | Guidance | [`docs/landing.md`](docs/landing.md) |
| Feature roadmap | Roadmap | [`docs/feature-roadmap.md`](docs/feature-roadmap.md) |
| Technical roadmap | Roadmap | [`docs/technical-roadmap.md`](docs/technical-roadmap.md) |
| Build plan | Plan | [`docs/plan/build-plan.md`](docs/plan/build-plan.md) |

Development checks: `python3 scripts/check-docs.py` (run by the `docs-check` workflow on every push) and `python3 scripts/check-dco.py` (run by the `dco` workflow on every pull request).

Last updated: 1 January 2027
