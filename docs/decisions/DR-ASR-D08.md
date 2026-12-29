# DR-ASR-D08 — One versioned canonical JSON schema family for promotion policies and decision records with append-only audit and TUF-style signing

```text
Record ID: DR-ASR-D08
Decision ID: D-08
Owning specification: THEMIS-ASSURANCE-SPEC-001 §8.1, §11, §12, §17.1, §17.2, §19, §20 item 9, §21 O-6; THEMIS-ARCH-LANG-001 §5.8, §23.1 OD-07
Status: DECIDED
Gate: GATE-E
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if the canonicalization profile of decision D-19 differs from the one assumed here, if the append-only audit store cannot enforce write-once records keyed by decision_id, if the threshold key roles or the offline root cannot be maintained, if a keyless signing or transparency-log dependency is proposed for V1, if the schema family cannot be validated closed-world, or if the policy engine cannot stay separate from the compiler and translator.
```

## Decision

Status change: OPEN -> DECIDED.

- **One versioned JSON schema family with two members** (`promotion policy` and `promotion decision record`), each carrying `schema_version` and `canonicalization_version`; `policy_version` is separate from `schema_version`. Schemas are closed-world: unknown fields are rejected.
- **Canonicalization.** Canonical JSON by the profile fixed by D-19 (I-JSON subset, deterministic property order, duplicate keys rejected). Hashes are the `{canonicalization_version, hash_algorithm, digest}` record of [THEMIS-ARCH-LANG-001 §7.2] computed over canonical bytes only. The signing and hashing input of a decision record is the canonical bytes of the record with the `signatures` field removed; timestamps and rendering metadata stay outside content hashes.
- **Policy record fields:** `policy_id`, `policy_version`, `schema_version`, `canonicalization_version`, `assurance_profile`, `target_profile`, per-obligation `minimum_status` and `domain`, accepted `assumption_ids`, runtime-check and test requirements, per-domain mutation threshold where the profile requires it, required provenance level, TCB manifest requirement, independent reviewer requirement, vulnerability source and exclusions, and stable `rule_id` values (a `rule_id` is never reused for a different rule).
- **Decision record fields:** `decision_id`, `policy_id`, `policy_version`, `subject_revision`, `tir_hash`, `artifact_hashes`, `assurance_package_hash`, per-rule outcomes (`rule_id`, `outcome`, `input_references`), overall `decision` (`allow` or `block`), timestamp, `explanation_reference`, the independent reviewer reference where the profile requires it, and `signatures`.
- **Per-rule outcomes.** A per-rule `outcome` is one of `satisfied`, `violated`, `unknown`, `not_applicable`. `not_applicable` requires a resolved applicability rule id under §4.1 (D-14 OPEN) and is otherwise `unknown`; a rule that cannot be evaluated is `unknown`. A decision with any mandatory rule not satisfied MUST be `block`; `allow` requires every mandatory rule `satisfied`.
- **Append-only audit.** Every decision record is written to an append-only audit store keyed by `decision_id` before promotion proceeds; a promotion without a durable record is blocked. An audit record or decision record is never modified or deleted; a correction is a new record that names the superseded `decision_id` and has its own `decision_id`. The store is owned by the promotion gate, outside the compiler and the translator; the assurance package references the decision record by hash. A transparency log is optional later.
- **Signing.** TUF-style role-separated threshold keys with an offline root: separate roles for policies and decision records, each role with its own keys and an explicit threshold t of n; the root role that names and rotates keys is offline; online keys must not be used for a role whose artifacts clients trust for installation. Each `signatures` entry names role, key id, algorithm and signature over the canonical bytes; an unsigned or under-threshold policy or decision record blocks promotion. Signing keys, verification keys and the offline root are recorded in the TCB manifest (§11) or as assumption records (§12).
- **Sigstore keyless signing is not used in V1.** It may be adopted only after a transparency-log or OIDC dependency is accepted and listed as a TCB member (§11) or an assumption record (§12).
- **Policy engine fail-closed and separate.** The engine consumes the policy, evidence and package hashes and emits the decision record; it is separate from the compiler and the translator; it rejects an unrecognized profile or rule id, treats an unevaluable rule as `unknown`, and MUST NOT accept a translator report as assurance evidence or as promotion authorization.

The owning specification THEMIS-ASSURANCE-SPEC-001 §8.1, §11, §12, §17.1, §17.2, §19, §20 item 9 and §21 O-6, the Index §1.1 and §3 rows, and the open decisions plan row D-08 are updated in the same change record.

## Alternatives

- **A1 — Free-form YAML policy.** Trade-off: easy for a human to write, but ambiguity in parsing, duplicate keys and implicit type coercion make evaluation non-deterministic and the hash unstable. Rejected; the policy is a closed-world, versioned canonical JSON record.
- **A2 — Prose policy read by the reviewer.** Trade-off: no schema to maintain, but a prose policy cannot be evaluated mechanically and no decision record can cite a per-rule outcome. Rejected; the policy is a machine-readable record with stable `rule_id` values.
- **A3 — Keep decisions only in a database with no portable record.** Trade-off: one store to back up, but the decision cannot be verified offline, referenced by hash from the assurance package, or audited without the database. Rejected; the pair (policy record, decision record) is portable and the audit store is append-only by `decision_id`.
- **A4 — Embed a copy of the policy in each decision record instead of `policy_id` and `policy_version`.** Trade-off: self-contained record, but copies drift and a policy edit would change a decision record's content hash. Rejected; a decision record names the policy by `policy_id` and `policy_version` and is bound to the policy hash.
- **A5 — A single boolean decision with no per-rule outcomes.** Trade-off: small record, but an auditor cannot tell which rule blocked or what input was used. Rejected; every rule carries `rule_id`, `outcome` and `input_references`.
- **A6 — Unsigned decision records or one single online signing key.** Trade-off: no key management, but one compromised online key can authorize any promotion and an unsigned record can be forged. Rejected; role-separated threshold keys with an offline root.
- **A7 — Keyless Sigstore or a transparency log from V1.** Trade-off: modern signing UX, but it adds an online OIDC and transparency-log dependency that must be listed as a TCB member or assumption. Rejected; keyless signing and a transparency log are deferred until that dependency is accepted.
- **A8 — A mutable audit store or records editable in place.** Trade-off: easy corrections, but a record can be rewritten after promotion and the audit trail is no longer trustworthy. Rejected; the store is append-only and a correction names the superseded `decision_id`.
- **A9 — Embed the policy engine in the compiler.** Trade-off: one binary, but the compiler then both produces artifacts and authorizes promotion, breaking the separation of compile and policy authority. Rejected; the policy engine stays separate from the compiler and the translator.
- **A10 — An unversioned schema without `schema_version` or `canonicalization_version`.** Trade-off: fewer fields, but a hash computed over one serialization cannot be recomputed later and an old record cannot be validated. Rejected; every record carries both versions.

## Test corpus

- Schema fixtures: positive and negative fixtures for the policy and decision-record schemas, including closed-world rejection of an unknown field.
- Canonicalization fixtures: round trip, hash stability, duplicate-key rejection, and a hash that excludes the `signatures` field.
- Per-rule outcome enum fixtures and an allow/block truth table.
- Append-only audit fixtures: write-once records, a correction that names the superseded `decision_id`, and a promotion without a durable record that is blocked.
- Signing fixtures: role separation, threshold, an under-threshold record that is blocked, offline root rotation, an unsigned policy that is blocked, and sign and verify over canonical bytes.
- Negative policy matrix.
- Conformance test IDs: `PDS-01` schema family validation and unknown-field rejection, `PDS-02` canonicalization round trip and hash stability, `PDS-03` duplicate-key and non-I-JSON rejection, `PDS-04` hash and signing input excludes `signatures`, `PDS-05` policy required fields, `PDS-06` decision record required fields, `PDS-07` per-rule outcome enum and `not_applicable` rule id, `PDS-08` allow only when every mandatory rule is satisfied, `PDS-09` unknown rule or unevaluable rule fails closed, `PDS-10` append-only audit keyed by decision_id and correction record, `PDS-11` role-separated threshold signature verification, `PDS-12` offline root rotation, `PDS-13` unsigned or under-threshold record blocks, `PDS-14` policy engine rejects translator output as evidence or authorization.
- Commands: `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test`; the contract tests run from the repository root once the policy engine exists.

## Agent task benchmark

`not_applicable`.

Reason: D-08 fixes an internal assurance schema with no source-facing effect on programs agents author, as recorded in the not_applicable group for assurance, evidence and translation schemas and policies in the decision recommendation matrix §3.2. The evidence used instead is E10, E11, E12, the E25 checker prototype and the `PDS-*` fixtures above.

## Implementation cost

- Parser: none.
- Compiler: none.
- Verifier: none directly.
- Assurance tooling: one schema family with closed-world validators, canonicalization, the decision-record emitter, an append-only audit store with keyed records, and key roles and thresholds with an offline root.
- Storage growth and retention are measured by E12; key-management and rotation cost are recorded.

## Correctness and safety analysis

Static analysis plus a test observation, stated with scope and assumptions. This is not a proof.

- Scope: the canonical JSON schema family for the promotion policy and the decision record, the per-rule outcome enum, the append-only audit store keyed by `decision_id`, role-separated threshold signing with an offline root, and the separation of the policy engine from the compiler and the translator.
- Observation: schema fixtures reject an unknown field, a duplicate key and a non-I-JSON value; the canonical hash is stable across round trips and excludes `signatures`; a mandatory rule that is `violated` or `unknown` yields `block`; a correction record names the superseded `decision_id`; an unsigned or under-threshold policy or decision record blocks promotion.
- Static analysis: because the schema is closed-world, an unknown field cannot enter a policy or a decision record; because the hashing input excludes `signatures` and stays in canonical bytes, the signed content hash is recomputable; because a decision with any mandatory rule not satisfied must be `block` and `allow` requires every mandatory rule `satisfied`, an evaluable or unevaluable rule cannot silently pass; because the audit store is append-only and keyed by `decision_id`, a promotion has a durable record it cannot rewrite; because policy and decision roles have separate keys with explicit thresholds and the root is offline, one online key compromise cannot authorize a promotion.
- Assumptions: the canonicalization profile of D-19 is OPEN and assumed here as canonical JSON; the applicability rule-id registry of D-14 is OPEN and assumed here; cryptographic primitives are recorded as assumption records or TCB members; the offline root is available when a key is rotated.
- Failure modes controlled: an unsigned record accepted; a single online key compromise; a tampered or deleted audit record; a policy edited in place; a policy version not bound to a decision; a missing per-rule outcome; a translator authorizing promotion; an unknown rule defaulting to pass; an unknown field silently ignored; a hash computed over non-canonical bytes.

## Evidence link

- [RFC 8785 JSON Canonicalization Scheme](https://www.rfc-editor.org/rfc/rfc8785) — deterministic JSON canonicalization.
- [The Update Framework specification](https://theupdateframework.github.io/specification/latest/) — role-separated threshold keys and offline root.
- [Sigstore documentation](https://docs.sigstore.dev/) — keyless signing and transparency-log options deferred beyond V1.
- [SLSA build track basics](https://slsa.dev/spec/v1.2/build-track-basics) — provenance attestation levels referenced by the provenance field.
- [in-toto](https://in-toto.io/) — artifact and supply-chain attestation layout.
- Decision records [DR-ASR-D07](DR-ASR-D07.md), [DR-ASR-D06](DR-ASR-D06.md) and [DR-ARCH-D01](DR-ARCH-D01.md); the [Assurance Specification](../../spec/assurance/themis-assurance-spec.md) §17.1; the [open decisions plan](../plan/open-decisions.md) §1; and the [decision record registry](README.md).

## Blocked acceptance criteria

None of the acceptance criteria of [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md) or [THEMIS-ARCH-LANG-001 §20](../../spec/architecture/themis-architecture-spec.md) is blocked by D-08. The decision unblocks the Stage E exit criterion on the promotion policy schema and conformance criterion 9 of [THEMIS-ASSURANCE-SPEC-001 §20](../../spec/assurance/themis-assurance-spec.md). The `PDS-*` contract tests, the schema fixtures, the audit fixtures and the signing fixtures remain to be run.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this record. The project owner keeps the override and still decides any change to a DECIDED value.
