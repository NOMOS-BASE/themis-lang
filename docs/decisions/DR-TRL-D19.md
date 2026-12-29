# DR-TRL-D19 — One shared RFC 8785 canonical JSON profile for claim, report, TCTL finding, diff, review, policy and decision-record schemas

```text
Record ID: DR-TRL-D19
Decision ID: D-19
Owning specification: THEMIS-TRANSLATION-SPEC-001 §5, §5.2, §8.4, §10, §12, §13; THEMIS-ASSURANCE-SPEC-001 §8.1, §17.1
Status: DECIDED
Gate: GATE-E
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if the RFC 8785 canonicalization profile cannot round-trip a required claim, report, TCTL finding, diff, review, promotion policy or decision-record fixture across two conforming implementations, if a required value cannot be represented in the I-JSON subset, if a later strict schema evolution cannot be expressed without invalidating a recorded report_content_hash, or if the alignment boundary with the deterministic CBOR TIR hash of DR-ARCH-D01 cannot be stated without ambiguity.
```

## Decision

Status change: OPEN -> DECIDED.

- **One shared serialization profile.** Canonical JSON per RFC 8785 (JCS) is the single shared serialization profile for every structured JSON artifact in the specification set: claim, report, TCTL finding, diff, review, promotion policy and promotion decision record. UTF-8 without BOM; deterministic property order as RFC 8785 defines (property names sorted by UTF-16 code units); no insignificant whitespace; string escaping, number serialization and literal forms exactly as RFC 8785.
- **I-JSON input only.** Input MUST be in the I-JSON subset of RFC 7493: NaN, Infinity, integers outside the IEEE 754 binary64 safe integer range and lone surrogates are rejected; duplicate object member names MUST be rejected at parse time before canonicalization; non-I-JSON input MUST be rejected, never coerced.
- **Explicit version members.** Every canonical JSON artifact MUST carry two explicit members: `schema_version` (the version of that artifact's schema) and `canonicalization_version` (the shared profile identifier, with value `jcs-rfc8785-1`). A record missing either member, or naming an unsupported `canonicalization_version`, is invalid. The profile identifier `jcs-rfc8785-1` is fixed by this decision; a different canonicalization profile requires a new identifier and a decision record.
- **Versioned hash record.** Hashes over JSON artifacts (including `report_content_hash` and `assurance_package_hash`) MUST be the hash record `{canonicalization_version, hash_algorithm, digest}` of [THEMIS-ARCH-LANG-001 §7.2], computed over the JCS canonical bytes only; SHA-256 is the default digest algorithm and BLAKE3 is allowed. A bare digest without the version tuple MUST NOT be accepted, and hashes produced under different version tuples MUST NOT be compared.
- **`report_content_hash`.** `report_content_hash` is computed over the canonical bytes of the structured report after removing `generation_timestamp` and any member of the reserved `rendering_metadata` object (non-deterministic rendering metadata: render timestamps, host, duration and ephemeral renderer runtime data). It includes all semantic fields, claims, evidence references, section ordering, schema and canonicalization versions, provenance versions, `template_id` and `model_config_hash` where present. Two generations from identical inputs MUST produce the same `report_content_hash`; excluded members are removed before canonicalization, not zeroed or blanked.
- **Strict schema evolution.** Any addition or removal of a field in a schema MUST bump that schema's `schema_version`. Optional additive fields are not exempt. Every schema is closed-world: unknown fields MUST be rejected at validation, never ignored; a record whose `schema_version` is unknown or unsupported by the consumer MUST be rejected, not parsed best-effort. A change to the canonicalization profile changes `canonicalization_version` for every artifact and invalidates earlier hashes.
- **Alignment with D-01.** Canonical TIR hashes use deterministic CBOR per [THEMIS-ARCH-LANG-001 §7.2]; JSON artifacts named above use JCS. The RFC 8785 projection of TIR stays a review projection only and MUST NOT be hashed or accepted as canonical TIR. A JSON artifact records a `tir_hash` as the versioned record of §7.2 and MUST NOT substitute a JCS hash of TIR for `tir_hash`. The two encodings share the `{canonicalization_version, hash_algorithm, digest}` record shape but have separate canonicalization-version namespaces (TIR canonical form version versus the JSON profile identifier `jcs-rfc8785-1`) and MUST NOT be compared across.
- **Scope of ownership.** This decision fixes the canonicalization profile assumed by [DR-ASR-D08](DR-ASR-D08.md) for the promotion policy and decision record; the field lists of §5, §5.1, §8.4, §10, §12 and §13 remain owned by THEMIS-TRANSLATION-SPEC-001.

The owning specification THEMIS-TRANSLATION-SPEC-001 §5, §5.2, §12 and §15, the Index §3 row D-19 and the open decisions plan row D-19 are updated in the same change record.

## Alternatives

- **A1 — Per-schema encoding (one encoding per schema).** Trade-off: each schema could pick the form that fits it, but every consumer needs several encoders and a cross-schema hash comparison becomes ambiguous. Rejected; one shared RFC 8785 profile applies to every JSON artifact named in the decision.
- **A2 — Deterministic CBOR for JSON artifacts.** Trade-off: one canonical encoding for everything, but CBOR would replace the JSON interfaces that tooling and reviewers already expect for claims, reports and policies. Rejected; CBOR stays the canonical TIR encoding under D-01 and JSON artifacts use JCS.
- **A3 — Protobuf.** Trade-off: a compact typed wire format, but it requires a schema compiler and generated code in every consumer and does not give a simple canonical text form for review and hashing. Rejected; the artifacts stay canonical JSON.
- **A4 — Ad hoc JSON serialization.** Trade-off: no profile to adopt, but property order, number formatting and string escaping differ between implementations and no hash can be recomputed reliably. Rejected; the profile is fixed to RFC 8785.
- **A5 — Separate encodings per schema.** Trade-off: local freedom for each schema owner, but hashes and signatures could no longer share one canonicalization rule across the artifact family. Rejected; one profile covers claim, report, TCTL finding, diff, review, policy and decision record.
- **A6 — Additive optional fields without a `schema_version` bump.** Trade-off: easier evolution, but a consumer cannot tell which field set a hash was computed over and silent field drift becomes possible. Rejected; any field addition or removal bumps `schema_version`.
- **A7 — Permissive open objects that ignore unknown fields.** Trade-off: forward compatibility for readers, but an unknown field could change meaning or be silently dropped from a hash. Rejected; every schema is closed-world and unknown fields are rejected at validation.
- **A8 — Compute `report_content_hash` over the whole report including `generation_timestamp` and rendering metadata.** Trade-off: the hash covers every byte, but two identical inputs would generate different hashes and reproducibility could not be checked. Rejected; excluded members are removed before canonicalization.
- **A9 — Hash the JCS projection of TIR instead of recording the TIR hash record.** Trade-off: one hash algorithm for everything, but it would create a second authority for canonical TIR and diverge from D-01. Rejected; a JSON artifact records `tir_hash` as the versioned record of [THEMIS-ARCH-LANG-001 §7.2].

## Test corpus

- Round-trip fixtures for every schema (claim, report, TCTL finding, diff, review, policy, decision record) across two conforming implementations.
- String-escaping and property-order fixtures (UTF-16 ordering, non-ASCII escaped forms, control characters).
- Number fixtures (binary64 edges, `-0`, max safe integer, rejection of out-of-range integers and non-finite values).
- Negative duplicate-key fixtures (same member twice, escaped alias duplicate).
- Non-I-JSON fixtures (lone surrogate, invalid UTF-8, NaN/Infinity, trailing garbage).
- Unknown-field rejection fixtures per schema.
- `schema_version` bump fixtures.
- Missing or unsupported `canonicalization_version` fixtures.
- `report_content_hash` fixtures (two generations with different timestamps and rendering metadata yield equal hash; a semantic field change changes the hash).
- Alignment fixture with a `tir_hash` record and the TIR JCS projection rejected as canonical TIR input.
- Conformance test IDs: `CJS-01` profile and version members, `CJS-02` property order and escaping, `CJS-03` number policy, `CJS-04` duplicate-key rejection, `CJS-05` non-I-JSON rejection, `CJS-06` round trip per schema, `CJS-07` unknown-field rejection, `CJS-08` `schema_version` bump, `CJS-09` hash record tuple, `CJS-10` `report_content_hash` excluded members, `CJS-11` hash stability across generations, `CJS-12` cross-implementation equality, `CJS-13` TIR alignment boundary, `CJS-14` missing or unsupported version rejection.
- Commands: `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test`; the fixture suite runs from the repository root once the translator implementation exists.

## Agent task benchmark

`not_applicable`.

Reason: D-19 fixes the canonical serialization of internal assurance, evidence and translation artifacts; it has no source-facing effect on programs agents author, as recorded in the not_applicable group for assurance, evidence and translation schemas and policies in the decision recommendation matrix section 3.2. The evidence used instead is the `CJS-*` canonicalization fixture suite, the D-19 round-trip and negative fixtures, the D-08 policy/decision-record canonicalization fixtures and the E12 policy matrix.

## Implementation cost

- Parser: none.
- Compiler: none.
- Verifier: recomputes report and package hashes over canonical bytes (one JCS canonicalizer and one digest implementation per allowed algorithm).
- Translator and assurance tooling: one shared JCS canonicalizer, closed-world schema validators with unknown-field rejection and a version-checked hash record.
- Documentation update; fixtures.

## Correctness and safety analysis

Static analysis plus a test observation, stated with scope and assumptions. This is not a proof.

- Scope: the shared RFC 8785 canonical JSON profile for the claim, report, TCTL finding, diff, review, promotion policy and promotion decision-record artifacts, the I-JSON input subset, the explicit version members, the versioned hash record, `report_content_hash` exclusion of non-deterministic members and strict closed-world schema evolution.
- Observation: the `CJS-*` fixtures reject a duplicate key, a non-I-JSON value, an unknown field, a missing or unsupported version and a bare digest; two generations with different timestamps and rendering metadata yield equal `report_content_hash`; a semantic field change changes the hash; two conforming implementations produce identical canonical bytes.
- Static analysis: because one shared profile fixes property order, escaping and number serialization, cross-schema ambiguity cannot arise; because duplicate keys and non-I-JSON input are rejected at parse time, parser-disagreement channels are removed; because timestamps and rendering metadata are excluded before canonicalization, report hashes are reproducible; because validation is closed-world and any field change bumps `schema_version`, silent field drift is prevented; because the TIR hash stays the deterministic CBOR record of D-01, CBOR canonical TIR authority remains intact.
- Assumptions: RFC 8785 and RFC 7493 conforming implementations are available; the JSON schemas use a closed-world serializer; TIR remains CBOR-hashed under D-01.
- Failure modes controlled: a hash computed over non-canonical bytes; a hash compared across incompatible version tuples; a duplicate member changing the canonical form; a non-I-JSON value silently coerced; an unknown field ignored; a schema changed without a version bump; a report hash made unstable by timestamps or rendering metadata; a JCS TIR projection accepted as canonical TIR.

## Evidence link

- [RFC 8785, JSON Canonicalization Scheme (JCS)](https://www.rfc-editor.org/rfc/rfc8785)
- [RFC 7493, The I-JSON Message Format](https://www.rfc-editor.org/rfc/rfc7493)
- [RFC 8949, Concise Binary Object Representation (CBOR)](https://www.rfc-editor.org/rfc/rfc8949)
- [JSON Schema draft 2020-12](https://json-schema.org/draft/2020-12/release-notes)
- [FIPS PUB 180-4, Secure Hash Standard](https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.180-4.pdf)
- Decision records [DR-ARCH-D01](DR-ARCH-D01.md), [DR-ASR-D08](DR-ASR-D08.md); the [Translation Specification](../../spec/translation/themis-translation-spec.md) §5 and §12; the [open decisions plan](../plan/open-decisions.md) §1; the [decision record registry](README.md).

## Blocked acceptance criteria

None of the acceptance criteria of [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md) or [THEMIS-ARCH-LANG-001 §20](../../spec/architecture/themis-architecture-spec.md) is blocked by D-19. The decision unblocks AC-13, the Stage E exit criterion on report serialization and the claim and report hash precondition. The `CJS-*` fixtures remain to be run.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this record. The project owner keeps the override and still decides any change to a DECIDED value.
