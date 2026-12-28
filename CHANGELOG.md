# Changelog

All notable changes to Themis Lang are recorded in this file.

The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/). The project follows [Semantic Versioning 2.0.0](https://semver.org/spec/v2.0.0.html); all versions stay below 1.0.0 until the project owner approves 1.0.0. See [GOVERNANCE.md](GOVERNANCE.md).

## [Unreleased]

## [0.0.1] - 2026-12-29

First public baseline of the documentation set. No implementation exists in this release.

### Added

- Themis Language Design Specification 0.0.1 in `spec/language/themis-language-design-spec.md`.
- Themis Language and AI-Native Systems Architecture 0.0.1 in `spec/architecture/themis-architecture-spec.md`.
- Themis Assurance Specification 0.0.1 in `spec/assurance/themis-assurance-spec.md`.
- Themis Translation Specification 0.0.1 in `spec/translation/themis-translation-spec.md`.
- Themis Lang Documentation Index 0.0.1 in `spec/documentation-index.md`: document inventory, consolidated decision register, specification relationships and change-management rules.
- Versionless specification paths for all five specification documents.
- Open-source `README.md` that introduces Agent-Native Source and links the specification set.
- Community documents: `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md` and `GOVERNANCE.md`.
- Themis Versioning Policy 0.0.1 in `spec/compatibility/versioning-policy.md`: Semantic Versioning 2.0.0, bump rules, release tagging, changelog and deprecation policy.
- Planning documents in `docs/plan/`: build plan, verification and test plan, grammar experiment plan, open decisions plan and risk register.
- Design drafts in `docs/design/`: TIR schema draft, claim and evidence schema draft and language design brief.
- TCTL terminology registry in `spec/tctl/terminology-registry.json`, schema version 0.0.1.
- Documentation guidance: documentation style standard in `docs/documentation-style.md` and repository organization and workflow in `docs/repo-organization.md`.
- Documentation consistency check in `scripts/check-docs.py` and the `docs-check` GitHub Actions workflow in `.github/workflows/docs-check.yml`.
- Supporting documentation section and versioning policy entry in `README.md`; versioning policy entry, X-13 and supporting documentation section in `spec/documentation-index.md`.

### Changed

- All specification documents reset to the shared 0.0.1 release-set version.

### License

- Project licensed under the Apache License 2.0 (`Apache-2.0`). See `LICENSE`.
