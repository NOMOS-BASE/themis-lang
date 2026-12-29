# DR-LDS-D12 — Versioned JSON diagnostics schema, code registry and remediation grading

```text
Record ID: DR-LDS-D12
Decision ID: D-12
Owning specification: THEMIS-LANG-LDS-001 §13, §19.2
Status: DECIDED
Gate: GATE-A
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if an LSP 3.17 or SARIF 2.1.0 adapter cannot project the internal schema without loss, if the closed `severity` or `category` enum needs a member the registry did not foresee, if the agent repair loop needs a remediation grade between MachineApplicable and MaybeIncorrect, or if E17 shows that structured diagnostics are not the better agent-facing surface.
```

## Decision

Status change: OPEN -> DECIDED.

- **One versioned JSON diagnostics schema is the source of truth.** Every
  diagnostic emitted by the compiler and the verifier validates against this schema;
  every other view is a projection of it. The schema carries `schema_version`, and
  the schema version moves under the house versioning rule separately from the
  release-set version.
- **Stable code from a versioned, additive-only registry.** Every diagnostic carries
  a `code` from the versioned diagnostic code registry. A code string is an anchor
  that agents learn; codes are additive-only within a major schema version, and
  removal or renaming requires a new schema version.
- **Closed enumerations.** `severity` is the closed enumeration
  `{error, warning, info, hint}`. `category` is a closed enumeration whose members
  are defined by the registry schema.
- **Full structured payload.** Every diagnostic carries: a source range (file,
  byte offsets, and line and column), a semantic subject (symbol ID), `expected`
  and `actual` values, `constraints`, `related` diagnostics, a structured
  `remediation` `{span, replacement, applicability}` where a fix exists, and a
  `rendered` text view governed by TCTL (§14).
- **Graded remediation.** `applicability` is the closed enumeration
  `{MachineApplicable, MaybeIncorrect, HasPlaceholders, Unspecified}`, equivalent to
  the rustc applicability grades. Only a `MachineApplicable` edit may be applied
  automatically by the agent loop; every other grade is surfaced for review.
- **Golden snapshots keyed by stable code.** Conformance snapshots are keyed by the
  stable diagnostic `code`, not by line number or rendered text alone, and compare
  the structured fields and the rendered view.
- **Lossless adapters.** LSP 3.17 (`Diagnostic`) and SARIF 2.1.0 (`result`, `fix`)
  are lossless adapters of the internal schema; they add no fields that the internal
  schema cannot carry and drop no internal field that the target can express.
- **No model hint as the primary remediation surface.** A model-generated hint is
  not the primary remediation. Remediation comes from the structured fields, and
  each code has a documentation registry entry; a hint is supplementary only.

The owning specification §13 and §19.2, the Index §3 row D-12 and the open
decisions plan row D-12 are updated in the same change record.

## Alternatives

- **A1 — Free-form text diagnostics plus LSP only.** Trade-off: least work, but
  text is not machine-readable, codes are not stable anchors, and the agent cannot
  apply or reject a structured fix. Rejected.
- **A2 — rustc JSON output shape as the internal schema, with no versioning.**
  Trade-off: familiar and complete, but the rustc field set changes with the
  compiler and has no internal `schema_version`, so conformance snapshots and
  adapters would break silently. Rejected; the internal schema is versioned and
  rustc JSON is only an evidence source.
- **A3 — SARIF 2.1.0 as the internal schema.** Trade-off: one standard format, but
  SARIF is a results-reporting format; source-range line and column, semantic
  subject, expected and actual, constraints and code explanations do not fit its
  result model cleanly, and round-trip loses fields. Rejected; SARIF is an adapter.
- **A4 — Boolean `has_fix` flag instead of graded applicability.** Trade-off:
  simple, but the agent cannot tell a mechanical edit from a guess, and auto-apply
  becomes unsafe. Rejected; use the four-grade applicability enum and auto-apply
  only `MachineApplicable`.
- **A5 — LLM-generated hint at display time as the primary remediation.** Trade-off:
  fluent prose, but it is nondeterministic, not reproducible in golden snapshots,
  and the controlled study found model explanations beat compiler messages in only
  one of six tasks. Rejected; structured remediation and per-code registry entries
  are the primary surface.
- **A6 — Unversioned schema with a single global envelope.** Trade-off: one schema
  for all time, but a field change would silently break snapshot baselines and
  adapters. Rejected; the schema carries `schema_version` and the registry is
  additive-only per major version.

## Test corpus

- Fixtures: a schema fixture for the diagnostics envelope; golden snapshots for at
  least three real diagnostics (a type mismatch, a coherence overlap and a
  capability denial) keyed by stable code; a remediation fixture with one example of
  each applicability grade; a registry fixture with an added code (accepted) and a
  removed or renamed code (rejected); an LSP 3.17 projection fixture and a SARIF
  2.1.0 projection fixture that round-trip through the internal schema without loss.
- Conformance test IDs: `DIAG-SCHEMA-01` (every diagnostic validates against the
  versioned schema and carries `schema_version`), `DIAG-REG-01` (every `code` is in
  the additive-only registry; an unregistered code is rejected),
  `DIAG-ENUM-01` (`severity` and `category` are closed enumerations and every value
  is a member), `DIAG-REMED-01` (remediation `{span, replacement, applicability}`
  with the four-grade enum; only `MachineApplicable` is auto-applied),
  `DIAG-SNAP-01` (golden snapshots keyed by stable code match across repeated
  runs), `DIAG-LSP-01` (lossless LSP 3.17 adapter), `DIAG-SARIF-01` (lossless SARIF
  2.1.0 adapter), `DIAG-TEXT-01` (rendered text view is derived from the structured
  fields and governed by TCTL), and `E17` (schema fidelity and repair rate).
- Commands: `python3 scripts/check-docs.py` and
  `python3 scripts/check-docs.py --self-test` for the documentation surface of
  this decision; the diagnostic suites run from the repository root once the
  compiler diagnostics tool exists.

## Agent task benchmark

`not_applicable`.

Reason: D-12 fixes the internal diagnostics schema, the code registry, the
enumerations, remediation grading and the LSP and SARIF adapters. It adds no source
syntax and no program semantics of its own; its agent-facing effect is measured by
experiment E17 (repair rate and diagnostic token cost with structured diagnostics
only, with a hint, and with a model hint) and feeds the O-15 benchmark record. The
evidence used instead is the schema, registry, enum, remediation, golden-snapshot
and adapter fixtures in Test corpus, plus the public sources in Evidence link.

## Implementation cost

- Parser: none directly; the parser emits source ranges (file, byte offsets, line
  and column) that the diagnostics schema consumes.
- Compiler: the diagnostic emitter serializes one structured record per diagnostic
  and validates it against the schema; each reject path carries a registry code.
- Verifier: reuses the same schema and registry for independent TIR diagnostics, so
  verification and compilation produce comparable codes.
- Tooling: two lossless adapters (LSP 3.17 and SARIF 2.1.0), a registry
  documentation entry per code, and a golden-snapshot harness keyed by code.
- Documentation: the diagnostics schema and registry companion artifacts.

## Correctness and safety analysis

Static analysis of the schema, registry and adapter rules plus the planned test
observation on the golden snapshots and adapter fixtures, stated with scope and
assumptions.

- Scope: the internal diagnostics record, the code registry, the severity and
  category enumerations, remediation grading, golden snapshots and the LSP and SARIF
  adapters. Diagnostic text style is governed by TCTL (§14); the exact category
  member list is fixed by the registry schema; the repair-rate measurement is E17.
- Observation: a single schema with a version field makes every diagnostic
  independently validatable; an additive-only registry makes code strings stable
  anchors across releases; a closed severity enum and a registry-defined category
  enum remove free-text severity drift; the four-grade applicability enum makes
  automatic application safe because only mechanical edits are auto-applied;
  keying golden snapshots by code makes a snapshot independent of line numbers and
  source edits; LSP and SARIF adapters are lossless because the internal record
  carries a superset of the fields both targets express.
- Assumptions: the schema validator is run in conformance and CI; the registry is
  the only source of codes; the adapter fixtures are generated from the internal
  record and compared field by field; the snapshot harness records code and
  structured fields.
- Failure mode controlled: an unregistered or renamed code, a free-text severity
  value, an auto-applied unsafe fix, a snapshot that breaks on line-number churn,
  an adapter that drops a field, and a model hint masking a vague deterministic
  message.

## Evidence link

- [rustc JSON output](https://doc.rust-lang.org/rustc/json.html) — structured
  diagnostic fields, spans and suggestion applicability.
- [Rust error codes index](https://doc.rust-lang.org/error_codes/) — the per-code
  explanation registry model.
- [rustc-dev-guide: Diagnostics](https://rustc-dev-guide.rust-lang.org/diagnostics.html)
  — the `Applicability` grades.
- [Language Server Protocol 3.17](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/)
  — the LSP `Diagnostic` adapter target.
- [SARIF 2.1.0](https://docs.oasis-open.org/sarif/sarif/v2.1.0/sarif-v2.1.0.html)
  — the SARIF result and fix adapter target.
- [Elm: Compiler Errors for Humans](https://elm-lang.org/news/compiler-errors-for-humans)
  — specific structured hints at low cost.
- [LLM-generated error message explanations study (arXiv:2409.18661)](https://arxiv.org/abs/2409.18661)
  — evidence against a model hint as the primary remediation surface.
- [Open decisions plan](../plan/open-decisions.md) §3 and
  [decision record registry](README.md) — template and conventions.

## Blocked acceptance criteria

While OPEN, D-12 blocked AC-08 of
[THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md)
and the Stage A and Stage D diagnostic checks. Closing D-12 unblocks AC-08: the
schema, closed enumerations, code registry, remediation grading, golden-snapshot
rule and adapters are fixed. The Stage A and Stage D exits still require the
conformance suites to pass.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this
record. The project owner keeps the override and still decides any change to a DECIDED
value.
