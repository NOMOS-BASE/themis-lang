# Themis Lang

Themis Lang is an agent-native programming language. Themis source is Agent-Native Source: first-class, verifiable artifacts that AI agents author, compose and check. The primary author, reader and maintainer of Themis source is an AI agent; human readability of source is not a requirement.

**Status:** early design. The specification set is at version 0.0.1. No compiler, runtime or implementation exists yet.

Start with the [Documentation Index](spec/documentation-index.md). It is the entry point to the specification set: document inventory, specification relationships and the consolidated decision register.

## Specification set

The normative specification set consists of the five documents below. All five are at version 0.0.1.

| Document | Version | Path |
|---|---|---|
| Themis Language Design Specification | 0.0.1 | [`spec/language/themis-language-design-spec.md`](spec/language/themis-language-design-spec.md) |
| Themis Language and AI-Native Systems Architecture | 0.0.1 | [`spec/architecture/themis-architecture-spec.md`](spec/architecture/themis-architecture-spec.md) |
| Themis Assurance Specification | 0.0.1 | [`spec/assurance/themis-assurance-spec.md`](spec/assurance/themis-assurance-spec.md) |
| Themis Translation Specification | 0.0.1 | [`spec/translation/themis-translation-spec.md`](spec/translation/themis-translation-spec.md) |
| Themis Lang Documentation Index | 0.0.1 | [`spec/documentation-index.md`](spec/documentation-index.md) |

Read the Documentation Index first. It records which document is authoritative for each domain and which decisions are DECIDED or OPEN.

## Project documents

| Document | Purpose |
|---|---|
| [CONTRIBUTING.md](CONTRIBUTING.md) | How to propose and submit changes |
| [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) | Community standards and enforcement |
| [SECURITY.md](SECURITY.md) | How to report a vulnerability |
| [GOVERNANCE.md](GOVERNANCE.md) | Roles, decision process and versioning policy |
| [CHANGELOG.md](CHANGELOG.md) | Notable changes in each release |
| [LICENSE](LICENSE) | Apache License 2.0 |

## Repository layout

- `spec/language/` — Language Design Specification.
- `spec/architecture/` — Architecture Specification.
- `spec/assurance/` — Assurance Specification.
- `spec/translation/` — Translation Specification.
- `spec/documentation-index.md` — Documentation Index.

The repository layout proposal in the Language Design Specification §21 lists directories for components that do not exist yet; this repository currently contains specifications only.

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) before you open a change. All participants are expected to follow the [Code of Conduct](CODE_OF_CONDUCT.md).

## License

Themis Lang is licensed under the Apache License 2.0 (SPDX: `Apache-2.0`). See [LICENSE](LICENSE).
