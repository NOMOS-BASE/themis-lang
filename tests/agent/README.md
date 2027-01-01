# Agent API v1 conformance suite (Stage D, WP-14)

Independent black-box suite for the agent interface contract
(THEMIS-AGENT-001, schema version 1.0) driven through the released
`themis-agent` binary.

The runner builds `themis-agent` in `compiler/target/release` when needed and
invokes its public CLI only: `--request FILE` (and `--request -`) plus
`--source-root DIR`, and the `--ndjson` loop. The `--source-root` directory
holds the ANS sources indexed by `sha256:<hex>` revision; the agent stays
read-only over it. No compiler source, spec or fixture is modified.

## Run

```sh
export PATH="$HOME/.cargo/bin:$PATH"
python3 tests/agent/run_agent_suite.py
```

Python 3 standard library only, ASCII only, no network. A passing run prints
one line per case and `ALL N CASES PASS`; any failure prints the failed checks
and `P/N CASES PASS, K FAILED` with exit 1. `RESULTS.json` and `RESULTS.md` are
deterministic (no timestamps, durations, absolute paths or process ids); two
consecutive runs produce byte-identical files.

## Layout

```text
tests/agent/run_agent_suite.py     runner
tests/agent/RESULTS.json           recorded per-case checks
tests/agent/RESULTS.md             recorded run summary and case table
tests/agent/FEATURE-MAP.md         requirement to case map
tests/agent/README.md              this file
```

## Inputs read live

- `spec/agent/themis-agent-api.schema.json`: the closed result key sets per
  operation and the closed `assurance_domain` / `assurance_status` /
  `error_code` enumerations are derived from the schema file, not hardcoded.
- `spec/tir/fixtures/TIR-01.json`: the canonical TIR 0.0.9 input object (V1 tuple frozen at 0.0.9 under the published 0.0.10 schema artifact).
  The request embeds it in JCS canonical bytes because the agent rejects any
  TIR object whose raw request bytes differ from its canonical form.

## Cases

52 cases: AG01-AG21, AG23-AG26, AG28, AG30-AG49 and AUTH-01-AUTH-09.

- AG01-AG03: `parse_validate` valid source (`source_revision` =
  `sha256:<hex>` of the raw source), invalid source returning `ok: true` with
  `valid: false` and schema 1.2 diagnostics, and the nullable
  `remediation.span.file` projection.
- AG04-AG11: `query_symbols` (sorted, closed entries, module filter, missing
  revision `AGENT-ERR-NOT-FOUND`), `query_references` (outgoing/incoming, call
  and declaration kinds), `query_call_graph` (three directions, nodes, edges,
  site spans, missing root), `query_dependencies` (call, capability, effect,
  type), `inspect_types` (function signature plus record, enum, const),
  `inspect_effects_capabilities` (effects, capabilities, regions) and
  `inspect_ownership_lifetimes` (owned, borrowed, moved).
- AG12-AG17: `apply_typed_patch` symbol replace roundtrip (old/new hashes, new
  revision addressable and symbol renamed), span replace with
  `expected_old_hash`, hash mismatch rejected atomically,
  `AGENT-ERR-INVALID-PATCH` at schema stage 4 for malformed patch records,
  revalidate failure rejected atomically with error-severity diagnostics, and
  unknown relative path / out-of-range span rejected.
- AG18-AG20: `semantic_diff` wording-only change stays in the textual section
  with `semantic_equivalent: true`; semantic and textual sections stay
  separated with closed change-class sets and six fact arrays; retyping a
  signature is detected as `contract_change` with before/after signature and
  type facts.
- AG21-AG24: `run_compiler` target `tir` with `none` and `tir-opt`
  (`tir_schema_version` 0.0.8, digest record hash, null artifact hash),
  subject failure `ok: true`/`success: false`, and `bytecode` / `native-arm64`
  rejected with `AGENT-ERR-UNSUPPORTED`.
- AG25-AG26: `run_verifier` on canonical TIR (verifier record, sorted claims
  with closed domain and status values, evidence refs), non-canonical TIR
  rejected with `AGENT-ERR-NON-CANONICAL-TIR`, and canonical-but-invalid TIR
  returning `ok: true` with `success: false` diagnostics.
- AG28-AG30: `run_tests` totals (5 passed), filter behavior and invalid source
  failure rows.
- AG31-AG32: `query_diagnostics_remediation` (schema 1.2, registry 0.0.5,
  four remediation grades, code and severity filters, valid source empty) and
  unregistered code rejected at stage 7.
- AG33-AG37: `tir_validate_canonicalize` canonical success (0.0.8 pins,
  `tir_hash` digest record, `canonical_tir`, provenance with
  `source_revision`), non-canonical and invalid canonical rejection, TIR text
  string rejected at stage 4, and missing source revision `AGENT-ERR-NOT-FOUND`.
- AG38: bridge operations `translator_report` and `runtime_state_trace`
  return `supported: false` with a non-null reason and null foreign object.
- AG39-AG45: unknown op, schema/canonicalization version mismatch, missing or
  malformed `request_id`, unknown envelope member, parameter schema failures
  (stage 4), malformed JSON and duplicate members (stage 1), and the closed
  three-key error object over the nine-code enumeration.
- AUTH-01-AUTH-09: authority negatives of section 6.1: `apply_typed_patch`
  `target.path` naming the negative list `N-01` (whole-file `main.ans`,
  absolute `/etc/passwd`, traversal `a/../b.ans`), `N-02` policy, `N-03`
  evidence, `N-04` TIR text, `N-05` translator report, `N-06` runtime
  generation and `N-07` governance review record all return
  `AGENT-ERR-UNAUTHORIZED` with `negative_list_entry` and `resource`.
- AG46-AG49: determinism (five requests repeated twice, byte-identical
  responses, no varying members), NDJSON two-request loop and error exit code,
  and CLI usage/exit-code contract without host paths in responses.

## Observed behaviour and known limitation

Locked by this suite (evidence in `RESULTS.md`):

- Revision identity is `sha256:<hex>` over the raw source bytes; the CLI is
  stateless per invocation and resolves revisions through `--source-root`.
- `tir_hash` in `tir_validate_canonicalize` carries
  `canonicalization_version` `0.0.8` (the TIR canonical form version, per
  THEMIS-TIR-SCHEMA-001 section 3.4).
- **Open defect (outside this card's scope, reported to the compiler owner):**
  `run_compiler` returns `tir_hash` with `canonicalization_version`
  `jcs-rfc8785-1` instead of `0.0.8`. THEMIS-TIR-SCHEMA-001 section 3.4 pins
  every `tir_hash` record to the `canonical_form_version` used to hash
  (`"0.0.8"`), and the same crate's `tir_validate_canonicalize` returns
  `0.0.8`, so the two operations disagree on the same digest record shape.
  Location: `compiler/crates/agent/src/ops.rs:1113-1122` (`digest_value`
  hardcodes `jcs-rfc8785-1`), locked wrongly by
  `compiler/crates/agent/tests/agent.rs:1356`. Case AG21 asserts the
  specification value and records the mismatch until the crate is fixed.
- `run_compiler` implements target `tir` only; `bytecode` and `native-arm64`
  return `AGENT-ERR-UNSUPPORTED` with `details.target`.
