# Themis Lang

Themis Lang is an agent-native programming language. Themis source is Agent-Native Source: first-class, verifiable artifacts that AI agents author, compose and check. The primary author, reader and maintainer of Themis source is an AI agent; human readability of source is not a requirement.

**Status:** early design. The specification set is at version 0.0.44. Stage A and Stage B are complete: GATE-03 passed on 30 December 2026 and GATE-04 passed on 31 December 2026 with gate records in [`docs/plan/build-plan.md`](docs/plan/build-plan.md), covering the front end (WP-02 to WP-06) and the four Stage B work packages (WP-07 to WP-10) complete with tracked evidence; no later stage gate has passed. The compiler crates under `compiler/crates/` implement the Stage A front end and the Stage B checks: lexer; parser for the grammar v1.1 syntax; type checker with ownership, borrowing, region, scope, effect, capability and error-model checks; TIR round trip; diagnostics; and the independent verifier `themis-verify` (`tir-verify` 0.1.0, ruleset `themis-verify.obligations.v2` 0.1.0) with machine-readable claims and evidence, a bounded decoder and its fuzz report in [`docs/design/verifier-fuzz-report.md`](docs/design/verifier-fuzz-report.md) and release record in [`docs/design/verifier-release-record.md`](docs/design/verifier-release-record.md). The V1 grammar artifact is at version 0.0.38 under `spec/grammar/` (grammar v1.1 part 2: 111 keywords, 13 punctuation tokens, 41 syntax diagnostic templates). The TIR schema companion artifact is at version 0.0.7 under `spec/tir/` (schema version 0.0.7, canonical form version 0.0.7, Stage B constructs of grammar v1.1 plus the Result/Option switch patterns, failure-branch path ids, per-function coverage triple and low_level marker of v0.0.7, 49 positive and 32 negative fixtures verified by `scripts/tir_ref.py verify-dir`), and the tracked TIR round-trip suite under `tests/tir/` records its run at schema 0.0.7. The Apple ARM64 ABI profile and execution model companion artifact is at version 0.0.2 under `spec/abi/` (ABI profile version 0.0.1: AAPCS64 Apple ARM64 profile with the Apple divergence rows, 22-kind type-to-ABI mapping, entry point `_themis_main` and host boundary with the closed host runtime symbol set, trap and undefined-behaviour boundary, one TIR source-span table feeding DWARF 5 and the ECMA-426 source map, pinned toolchain provenance, module metadata and the assembly conformance suite `CMP-ABI-01`), with its record schema in `spec/abi/themis-abi-arm64.schema.json`. The preservation contract and TCB manifest companion artifact is at version 0.0.2 under `spec/preservation/` (critical pass inventory P-01 to P-18 with the designated critical TIR-to-TIR pass `tir-opt`, per-pass preservation contract, differential compiler fuzzing contract, defined-behaviour TIR subset `DB-0.1`, per-profile TCB manifests for development, staging and production with base members, assumption records and manifest content hash rule), with its record schema in `spec/preservation/themis-preservation-and-tcb.schema.json` and three seed manifests. The package manifest, lock record, content-addressed store, build provenance and reproducible build companion artifact is at version 0.0.1 under `spec/packaging/` (on-disk manifest `themis.manifest.json` and committed lock `themis.lock.json`, deterministic MVS resolver with recorded identity and tie-break, yank rules, content-addressed immutable store, SLSA-style provenance with the pinned toolchain, reproducibility rule and report records), with its record schema in `spec/packaging/themis-package-manifest.schema.json`, seed records and `spec/packaging/check-package.py`. The diagnostics schema is at version 1.2 and the code registry at version 0.0.4 (120 codes across 13 categories) under `spec/diagnostics/`, with schema `1.2` emitters in `compiler/crates/diag/` and the lossless LSP 3.17 and SARIF 2.1.0 adapters in `compiler/crates/diag-adapt/`. The conformance suites under `tests/` record their runs at this release set: grammar 5 suites, type 100 fixtures, TIR 46 fixtures, diagnostics 130 cases, ownership 60 cases, effects 26 cases and errors 37 cases. There is no backend and no complete virtual machine or runtime yet.

Start with the [Documentation Index](spec/documentation-index.md). It is the entry point to the specification set: document inventory, specification relationships and the consolidated decision register.

## Specification set

The normative specification set consists of the six documents below. All six are at version 0.0.44.

| Document | Version | Path |
|---|---|---|
| Themis Language Design Specification | 0.0.44 | [`spec/language/themis-language-design-spec.md`](spec/language/themis-language-design-spec.md) |
| Themis Language and AI-Native Systems Architecture | 0.0.44 | [`spec/architecture/themis-architecture-spec.md`](spec/architecture/themis-architecture-spec.md) |
| Themis Assurance Specification | 0.0.44 | [`spec/assurance/themis-assurance-spec.md`](spec/assurance/themis-assurance-spec.md) |
| Themis Translation Specification | 0.0.44 | [`spec/translation/themis-translation-spec.md`](spec/translation/themis-translation-spec.md) |
| Themis Lang Documentation Index | 0.0.44 | [`spec/documentation-index.md`](spec/documentation-index.md) |
| Themis Versioning Policy | 0.0.44 | [`spec/compatibility/versioning-policy.md`](spec/compatibility/versioning-policy.md) |

Read the Documentation Index first. It records which document is authoritative for each domain and which decisions are DECIDED or OPEN.

## Supporting documentation

The documents below are non-normative. They provide guidance, roadmap, design input, or machine-readable support data. They do not define requirements; where a supporting document conflicts with a normative specification, the owning specification governs.

| Document | Kind | Path |
|---|---|---|
| Documentation style standard | Guidance | [`docs/documentation-style.md`](docs/documentation-style.md) |
| Repository organization and workflow | Guidance | [`docs/repo-organization.md`](docs/repo-organization.md) |
| Landing page | Marketing | [`docs/landing.md`](docs/landing.md) |
| Feature roadmap | Roadmap | [`docs/feature-roadmap.md`](docs/feature-roadmap.md) |
| Technical roadmap | Roadmap | [`docs/technical-roadmap.md`](docs/technical-roadmap.md) |
| Build plan | Roadmap | [`docs/plan/build-plan.md`](docs/plan/build-plan.md) |
| Verification and test plan | Roadmap | [`docs/plan/verification-and-test-plan.md`](docs/plan/verification-and-test-plan.md) |
| Grammar experiment plan | Roadmap | [`docs/plan/grammar-experiment-plan.md`](docs/plan/grammar-experiment-plan.md) |
| Open decisions plan | Roadmap | [`docs/plan/open-decisions.md`](docs/plan/open-decisions.md) |
| Risk register | Roadmap | [`docs/plan/risk-register.md`](docs/plan/risk-register.md) |
| TIR schema design draft | Design input | [`docs/design/tir-schema-draft.md`](docs/design/tir-schema-draft.md) |
| Claim and evidence schema design draft | Design input | [`docs/design/claim-evidence-schema-draft.md`](docs/design/claim-evidence-schema-draft.md) |
| Independent TIR verifier release record | Design input | [`docs/design/verifier-release-record.md`](docs/design/verifier-release-record.md) |
| Independent TIR verifier fuzz report | Design input | [`docs/design/verifier-fuzz-report.md`](docs/design/verifier-fuzz-report.md) |
| Language design brief | Design input | [`docs/design/language-design-brief.md`](docs/design/language-design-brief.md) |
| TCTL terminology registry | Machine-readable artifact | [`spec/tctl/terminology-registry.json`](spec/tctl/terminology-registry.json) |
| Diagnostics schema and code registry | Machine-readable artifact | [`spec/diagnostics/themis-diagnostics-registry.md`](spec/diagnostics/themis-diagnostics-registry.md) |
| TIR schema companion artifact | Machine-readable artifact | [`spec/tir/themis-tir-schema.md`](spec/tir/themis-tir-schema.md) |
| VM bytecode format companion artifact | Normative companion artifact | [`spec/bytecode/themis-bytecode.md`](spec/bytecode/themis-bytecode.md) |
| Apple ARM64 ABI profile and execution model companion artifact | Normative companion artifact | [`spec/abi/themis-abi-arm64.md`](spec/abi/themis-abi-arm64.md) |
| Package manifest, lock record, build provenance and reproducible build companion artifact | Normative companion artifact | [`spec/packaging/themis-package-manifest.md`](spec/packaging/themis-package-manifest.md) |
| Grammar conformance suites | Conformance suite | [`tests/grammar/RESULTS.md`](tests/grammar/RESULTS.md) |
| Type conformance suites | Conformance suite | [`tests/type/RESULTS.md`](tests/type/RESULTS.md) |
| TIR conformance suites | Conformance suite | [`tests/tir/RESULTS.md`](tests/tir/RESULTS.md) |
| Diagnostics conformance suites | Conformance suite | [`tests/diagnostics/RESULTS.md`](tests/diagnostics/RESULTS.md) |
| Ownership conformance suites | Conformance suite | [`tests/ownership/RESULTS.md`](tests/ownership/RESULTS.md) |
| Effects conformance suites | Conformance suite | [`tests/effects/RESULTS.md`](tests/effects/RESULTS.md) |
| Error-model conformance suites | Conformance suite | [`tests/errors/RESULTS.md`](tests/errors/RESULTS.md) |
| Diagnostics emitters and lossless LSP/SARIF adapters | Compiler crate | `compiler/crates/diag/`, `compiler/crates/diag-adapt/` |

## Project documents

| Document | Purpose |
|---|---|
| [CONTRIBUTING.md](CONTRIBUTING.md) | How to propose and submit changes |
| [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) | Community standards and enforcement |
| [SECURITY.md](SECURITY.md) | How to report a vulnerability |
| [GOVERNANCE.md](GOVERNANCE.md) | Roles, decision process and versioning policy |
| [CHANGELOG.md](CHANGELOG.md) | Notable changes in each release |
| [LICENSE](LICENSE) | Apache License 2.0 |
| [NOTICE](NOTICE) | Copyright, attribution and trademark notice |

## Ecosystem policies

The ecosystem-level policies of Themis are separate from the normative specification set. The index of the policies is [policy/README.md](policy/README.md).

| Policy | Path |
|---|---|
| IP ownership policy | [`policy/THEMIS-IP-OWNERSHIP-POLICY.md`](policy/THEMIS-IP-OWNERSHIP-POLICY.md) |
| Licensing policy | [`policy/THEMIS-LICENSING-POLICY.md`](policy/THEMIS-LICENSING-POLICY.md) |
| Exclusive publishing policy | [`policy/THEMIS-EXCLUSIVE-PUBLISHING-POLICY.md`](policy/THEMIS-EXCLUSIVE-PUBLISHING-POLICY.md) |
| Trademark policy | [`policy/THEMIS-TRADEMARK-POLICY.md`](policy/THEMIS-TRADEMARK-POLICY.md) |
| Contribution policy | [`policy/THEMIS-CONTRIBUTION-POLICY.md`](policy/THEMIS-CONTRIBUTION-POLICY.md) |
| Governance policy | [`policy/THEMIS-GOVERNANCE-POLICY.md`](policy/THEMIS-GOVERNANCE-POLICY.md) |

## Repository layout

- `spec/language/` — Language Design Specification.
- `spec/architecture/` — Architecture Specification.
- `spec/assurance/` — Assurance Specification.
- `spec/translation/` — Translation Specification.
- `spec/compatibility/` — Versioning Policy.
- `spec/tctl/` — TCTL terminology registry.
- `spec/grammar/` — V1 grammar artifact and grammar conformance files.
- `spec/diagnostics/` — diagnostics schema and code registry.
- `spec/tir/` — TIR schema companion artifact.
- `spec/bytecode/` — VM bytecode format companion artifact (THEMIS-BYTECODE-001) and its fixtures.
- `spec/abi/` — Apple ARM64 ABI profile and execution model companion artifact (THEMIS-ABI-001, version 0.0.2) and its record schema.
- `spec/packaging/` — package manifest, lock record, build provenance and reproducible build companion artifact (THEMIS-PKG-001, version 0.0.1), its record schema, seed package, seed evidence and check tool.
- `spec/documentation-index.md` — Documentation Index.
- `NOTICE` — copyright, attribution and trademark notice.
- `policy/` — ecosystem policies (IP ownership, licensing, exclusive publishing, trademark, contribution, governance).
- `docs/` — non-normative guidance, the landing page, the feature and technical roadmaps, plans and design drafts.
- `compiler/crates/` — compiler crates: lexer, parser, type checker, diagnostics (`diag`, `diag-adapt`), TIR (`tir`, `tir-check`, `tir-lower`) and the independent verifier (`verify`), plus runtime and VM crates.
- `tests/grammar/` — grammar conformance suites and their recorded results.
- `tests/type/` — type conformance suites and their recorded results.
- `tests/tir/` — TIR conformance suites and their recorded results.
- `tests/diagnostics/` — diagnostics conformance suite, golden snapshots keyed by stable code and their recorded results.
- `tests/ownership/` — ownership, borrowing, region and concurrency conformance suite and its recorded results.
- `tests/effects/` — effects and capability conformance suite and its recorded results.
- `tests/errors/` — error-model conformance suite and its recorded results.
- `scripts/check-docs.py` — documentation consistency checker.
- `scripts/check-dco.py` — DCO 1.1 sign-off checker.

The repository layout proposal in the Language Design Specification §21 lists directories for components that do not exist yet; this repository currently contains the specification set, supporting documentation, the ecosystem policies, the repository checks, the Stage A and Stage B compiler crates and conformance suites. There is no backend and no complete virtual machine or runtime yet.

## Checks

Run the documentation consistency check from the repository root:

```
python3 scripts/check-docs.py
```

The `docs-check` workflow runs the same check on every push and pull request. The `dco` workflow runs `python3 scripts/check-dco.py` on every pull request to check the `Signed-off-by` trailer of each commit.

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) before you open a change. All participants are expected to follow the [Code of Conduct](CODE_OF_CONDUCT.md).

## Community

The rendered specification set is published at the Themis Lang website: https://nomos-base.github.io/themis-lang/

- Discussions: https://github.com/NOMOS-BASE/themis-lang/discussions — use the Q&A category for questions, Ideas for proposals, and Announcements for maintainer news.
- Issues: https://github.com/NOMOS-BASE/themis-lang/issues/new/choose — choose the issue template that matches your report.
- Security advisories: https://github.com/NOMOS-BASE/themis-lang/security/advisories/new — report a vulnerability privately. See [SECURITY.md](SECURITY.md).

## License

Themis Lang is licensed under the Apache License 2.0 (SPDX: `Apache-2.0`). See [LICENSE](LICENSE).
