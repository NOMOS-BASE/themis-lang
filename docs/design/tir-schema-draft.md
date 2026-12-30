# TIR schema design draft

- **Document:** Themis Intermediate Representation (TIR) schema design draft
- **Status:** Draft design input — not normative; input to D-01 and D-08
- **Version:** 0.0.1
- **Date:** 29 December 2026
- **Authority:** None. This draft does not modify, replace, or interpret any normative document.

> Draft design input (non-normative). D-01 and D-10 are DECIDED (records DR-ARCH-D01, DR-ARCH-D10) and the artifact is published under `spec/tir/` (THEMIS-TIR-SCHEMA-001).

## 1. Purpose and status

This document is a design input for the Themis Intermediate Representation (TIR) schema. It lists the semantic entities that TIR must represent, the two required projections, the properties that a canonical form must satisfy, the versioning and compatibility obligations, and the validation rules that a future schema artifact must enforce. It gives the project owner the material needed to close the TIR-related open decisions and gives the authors of the normative TIR schema artifact a starting checklist.

Read the status before using any statement in this document:

- This document is **not normative**. It does not add, remove, or change any requirement in [THEMIS-LANG-LDS-001], [THEMIS-ARCH-LANG-001], [THEMIS-ASSURANCE-SPEC-001], [THEMIS-TRANSLATION-SPEC-001], or [THEMIS-INDEX-001].
- The words MUST, SHOULD, and MAY used here describe properties that the future normative TIR schema artifact would have to satisfy. They are not requirements in effect.
- Decision D-01 (TIR canonical serialization format and hash algorithm) is DECIDED (record DR-ARCH-D01) and the artifact is published under `spec/tir/` (THEMIS-TIR-SCHEMA-001). Decision D-10 (publication and version-bump procedure for the TIR schema companion artifact, recorded as OD-08 in [THEMIS-ARCH-LANG-001 §23.1]) is DECIDED (record DR-ARCH-D10). Decisions D-05 (preservation mechanism and TCB composition) and D-08 (machine-readable promotion policy and decision record schema) are DECIDED (records DR-ARCH-D05 and DR-ASR-D08); their artifacts are not yet published (WP-13/WP-16 and WP-18). Earlier statements in this draft that call these decisions OPEN are superseded by this line.
- The single normative definition of the TIR schema is [THEMIS-ARCH-LANG-001 §7.1]. If this draft and a normative document differ, the normative document wins.
- The companion artifact is published under `spec/tir/` as THEMIS-TIR-SCHEMA-001; the identifiers `TIR-01` through `TIR-24` in this draft are working labels for entities and rules, not reserved identifiers.

This draft does not define the source grammar, the concrete encoding of types on the wire, the claim and evidence schemas ([THEMIS-ASSURANCE-SPEC-001 §7, §8]), translator report schemas ([THEMIS-TRANSLATION-SPEC-001 §5]), the VM bytecode format (D-02), or the package manifest schema (D-09).

## 2. Relationship to specifications

[THEMIS-ARCH-LANG-001 §3.2] makes TIR the semantic authority: TIR is versioned, backend-independent, typed, canonicalizable, independently verifiable, and rich enough to represent effects, capabilities, ownership, lifetimes, control flow, contracts, and provenance. TIR is not an abstract syntax tree serialization, and it must carry the semantic information required by the verifier, optimizer, backend, runtime, and translator. [THEMIS-LANG-LDS-001 §15] states the semantic facts that TIR must preserve for accepted programs. [THEMIS-ARCH-LANG-001 §7.1] declares itself the single normative definition of the TIR schema; [THEMIS-ARCH-LANG-001 §7.2, §7.3] own canonical serialization, the TIR hash, and the named projections. [THEMIS-INDEX-001 §5.1, §5.3] records the authority mapping and the precedence rule when documents overlap.

| Document | Authority relevant to this draft | Sections |
| --- | --- | --- |
| THEMIS-LANG-LDS-001 | Semantic facts that TIR must preserve; language-level guarantees behind each fact | §3, §6, §7, §8, §10, §15, §18 |
| THEMIS-ARCH-LANG-001 | TIR schema, canonical serialization, TIR hash, projections, compiler pipeline, assurance and translator integration | §3.2, §5.1, §5.10, §6, §7.1, §7.2, §7.3, §10, §13, §15, §16, §23.1 |
| THEMIS-ASSURANCE-SPEC-001 | Assurance statuses, claim model, evidence model, assurance package manifest, promotion policy | §4, §7, §8, §8.1, §11, §17 |
| THEMIS-TRANSLATION-SPEC-001 | Translator consumption of the agent projection and semantic facts | §4, §5, §12 |
| THEMIS-INDEX-001 | Document authority mapping, consolidated decision register, compatibility rules | §1.1, §3.3, §3.4, §5 |

TIR is consumed by the compiler, the optimizer, the independent verifier, the runtime, and translators. The authority matrix of [THEMIS-ARCH-LANG-001 §5.10] limits which component may write or read which representation: the agent reads the `agent_projection` only, the translator reads the `agent_projection` only, and the verifier reads canonical TIR.

## 3. Required TIR entities

[THEMIS-ARCH-LANG-001 §7.1] lists fifteen kinds of content that TIR must represent. The table below turns that list into working entity codes and states the minimum content that a schema artifact must define for each code. The `Consumers` column names the components that read the entity, using the component names of [THEMIS-ARCH-LANG-001 §5].

| Code | Entity | Minimum content | Consumers |
| --- | --- | --- | --- |
| TIR-01 | Module and symbol identity | Stable module identity, stable symbol IDs, declaration and definition sites, exported interface surface, visibility, resolved references between symbols, symbol kind | Compiler, verifier, optimizer, agent interface, translator |
| TIR-02 | Types and generic instances | Resolved concrete types, monomorphized generic instances, specialization arguments, instantiation-cap metadata where a cap applies ([THEMIS-LANG-LDS-001 §5.2]), type facts the verifier re-derives independently | Compiler, verifier, optimizer |
| TIR-03 | Control-flow graph | Basic blocks, terminators, explicit structured regions, call and return edges, unwind edges, reachability from entry, dominance where required by checks | Compiler, verifier, optimizer |
| TIR-04 | Data-flow relationships | Typed single-assignment values, definition-use chains, block parameters or merge facts at joins, memory-state dependencies, definite-initialization facts | Compiler, verifier, optimizer |
| TIR-05 | Ownership and borrowing | Move and use-once state, shared and exclusive borrow records, borrow scopes, ownership obligations the independent verifier can re-check without trusting the compiler | Verifier, compiler |
| TIR-06 | Lifetimes and regions | Region identities, allocation and deallocation points, region-escape constraints, allocator identity per region, lifetime relation between references and regions | Verifier, compiler, optimizer |
| TIR-07 | Effects and capabilities | Declared or inferred effect set per callable and per region, capability values, grant and attenuation sites at declared boundaries, capability flow per operation | Verifier, compiler, optimizer, translator |
| TIR-08 | Contracts and invariants | Preconditions, postconditions, loop and type invariants, obligation IDs, and whether each obligation is discharged statically or by an explicit runtime check | Verifier, optimizer, runtime |
| TIR-09 | Error and termination paths | Result and Option construction and propagation edges, error conversion sites, panic, abort, and normal-exit terminations, path IDs that an error-path coverage claim can cite (D-16) | Verifier, compiler, optimizer |
| TIR-10 | Concurrency and synchronization | Ordering of every atomic operation once the memory model is chosen ([THEMIS-ARCH-LANG-001 §10], D-04), synchronization identity per synchronization operation, task creation, join, and cancellation edges, cleanup and failure-propagation paths | Verifier, runtime, optimizer |
| TIR-11 | Resource acquisition and release | Resource handles, acquire and release operations, the release obligation on every exit path, and runtime check points where a static discharge is unavailable | Verifier, compiler, runtime |
| TIR-12 | Source maps and provenance | One source-span table keyed by entity, file identity and source revision, origin chain from source construct to TIR entity, producer identity and version | Agent interface, translator, diagnostics, debug-info emission |
| TIR-13 | Build and dependency provenance | Compiler identity and version, pinned toolchain version, package manifest identity, lock-record content hashes, source revision, target profile, flags that change semantics | Verifier, assurance packaging, policy engine |
| TIR-14 | Verification claims and evidence references | Claim IDs, status references, evidence IDs, assumption IDs, runtime-check IDs, test-run IDs, and the scope to which each reference applies; the referenced records themselves live in the assurance package ([THEMIS-ASSURANCE-SPEC-001 §7, §8]) | Verifier, agent interface, translator, policy engine |
| TIR-15 | Platform and ABI assumptions | Target profile, target triple, ABI profile identity (for the first target, the AArch64 procedure call standard with the documented Apple ARM64 divergences), pointer width and alignment, endianness, calling-convention attributes, target-dependent numeric limits | Compiler, optimizer, runtime, verifier |
| TIR-16 | Analysis coverage markers | Per callable and per region, a coverage value for effect analysis and for capability analysis that separates "absent" from "analysis incomplete" ([THEMIS-ARCH-LANG-001 §7.1], [THEMIS-LANG-LDS-001 §15]) | Verifier, compiler, translator |

The codes `TIR-01` to `TIR-16` are entity labels. A schema artifact may split or merge rows; it must not drop the semantic fact behind a row without recording the gap. The coverage markers in `TIR-16` are the only way a consumer may distinguish "the capability is absent" from "the capability analysis did not cover this entity"; consumers must not treat a missing marker as "absent".

## 4. Projections

[THEMIS-ARCH-LANG-001 §7.3] requires the architecture to expose two named projections:

- `execution_projection`: optimized for the compiler and runtime.
- `agent_projection`: optimized for semantic navigation, patching, explanations, and translator queries. It MUST expose symbol display names, source spans, semantic fact IDs, and coverage markers.

Both projections MUST derive from the same canonical semantics. Both are bound to the TIR schema version of their source TIR. The shared-source rule is stronger than a naming convention:

- Neither projection may add, remove, or change a semantic fact. A difference between the projections may only be presentational (ordering, indexing, omission of facts not in the projection's declared read set).
- Canonical TIR is the single source for both projections. It is not a third projection. The `tir_hash` is computed over the canonical TIR, never over a projection ([THEMIS-ARCH-LANG-001 §7.2]).
- Every semantic fact carries a stable semantic fact ID in canonical TIR. A fact that a projection presents is traceable to its canonical fact ID and to the TIR entity that produced it.
- A projection records the `tir_schema_version` of its source TIR. A projection whose version does not match the canonical TIR it was built from is invalid ([THEMIS-ARCH-LANG-001 §7.3]).
- A component may read only the projection its authority allows ([THEMIS-ARCH-LANG-001 §5.10]): the verifier reads canonical TIR, the translator reads `agent_projection`, and the agent interface reads `agent_projection` for navigation and exposes canonical TIR only through the schema-aware validate operation ([THEMIS-ARCH-LANG-001 §5.1]).

| Property | `execution_projection` | `agent_projection` |
| --- | --- | --- |
| Purpose | Lowering to Optimization IR, native backend, and verified VM | Navigation, typed patching, explanations, translator queries |
| Required exposure | Block and value structure a backend can lower; resolved types; ownership, lifetime, effect, and contract facts the optimizer needs | Symbol display names, source spans, semantic fact IDs, coverage markers ([THEMIS-ARCH-LANG-001 §7.3]) |
| Coverage markers | May be retained or omitted if the backend does not consume them | MUST be exposed |
| Source spans | Needed for debug-info emission unless emitted from canonical TIR | MUST be exposed |
| Hash role | Derived view; its digest is never `tir_hash` | Derived view; its digest is never `tir_hash` |
| Version binding | Bound to the `tir_schema_version` of its source canonical TIR | Bound to the `tir_schema_version` of its source canonical TIR |

## 5. Canonical form and serialization

### 5.1 Determinism and canonicalization

[THEMIS-ARCH-LANG-001 §7.2] requires TIR to have a deterministic canonical serialization. A canonical form is a total function from a semantic TIR value to a byte sequence. The future normative artifact defines it with these properties:

- **Determinism.** The same semantic TIR, schema version, canonical form version, and source revision produce the same bytes on every run, host, and compiler build. Producing TIR twice from identical input yields identical canonical serialization and the same `tir_hash` ([THEMIS-ARCH-LANG-001 §19]).
- **Single canonical form per version tuple.** For one (schema version, canonical form version, serialization format) tuple there is exactly one accepted serialization of a given TIR value. The canonical form is not an optimizer normal form. Optimization happens after hashing, in the Optimization IR ([THEMIS-ARCH-LANG-001 §6.2]); an optimizing transformation that preserves semantics must not change the program's canonical TIR.
- **Stable ordering.** Every ordered collection has an order fixed by a stated key, not by discovery order. Unordered collections (effect sets, capability sets, evidence reference sets, contract sets) are sorted by a canonical element key and reject duplicate elements (TIR-17).
- **No ambient input.** Canonical content excludes timestamps, random identifiers, hash-map iteration order, host-specific paths, locale-dependent formatting, and producer-local names that are not semantic.
- **Idempotence.** Decoding a canonical serialization and re-encoding it produces the same bytes. Normalization applied twice equals normalization applied once.
- **Uniform scalar representation.** Numbers, strings, identifiers, and byte sequences each have one canonical representation. The exact rule for floating-point values, string normalization, and absent versus default fields belongs to the selected canonicalization scheme.
- **Version-tagged.** The serialization carries the `tir_schema_version` and the `canonical_form_version`; both are also inputs to the hash (see §5.2 and §6.1).

### 5.2 Hash input requirements for `tir_hash`

A `tir_hash` used by an assurance claim or a translator report MUST be computed over the canonical serialization of the TIR. Its hash input MUST include the canonical form version, the TIR schema version, and the source revision ([THEMIS-ARCH-LANG-001 §7.2], [THEMIS-LANG-LDS-001 §15]). The serialization format and the hash algorithm are decided by D-01 (record DR-ARCH-D01; OD-01 in [THEMIS-ARCH-LANG-001 §23.1]) and published under `spec/tir/` (THEMIS-TIR-SCHEMA-001).

A non-normative preimage layout that satisfies the requirement can be assembled from these fields, in an order fixed by D-01:

1. A domain separation tag identifying the hash as `tir_hash`.
2. The TIR schema version.
3. The canonical form version.
4. The source revision identifier.
5. A hash algorithm identifier with its reference.
6. The digest computed over the canonical serialization bytes, or the canonical bytes themselves under a declared framing.

Rules that apply until D-01 closes:

- Every consumer that records a `tir_hash` MUST also record the canonical serialization version and the hash algorithm reference, and MUST NOT compare hashes produced under different version tuples ([THEMIS-ARCH-LANG-001 §7.2], assumption A-02 of that document).
- `tir_hash`, the artifact content hash, and the `assurance_package_hash` of [THEMIS-ASSURANCE-SPEC-001 §8.1] are distinct hashes. Domain separation MUST prevent one from being substituted for another.
- A consumer that recomputes a `tir_hash` MUST re-check that the recorded version tuple equals the version tuple the recomputation used (TIR-23).
- A claim whose `tir_hash` lacks the algorithm reference or the version fields is provisional and incomplete ([THEMIS-LANG-LDS-001 §15]).

### 5.3 Candidate serialization formats

Three candidates are in scope for the D-01 experiment. This comparison is qualitative; it states no preference and closes nothing.

| Candidate | Strengths | Costs | Canonicalization test points |
| --- | --- | --- | --- |
| Deterministic binary encoding (for example the deterministic encoding of CBOR, RFC 8949) | Compact; explicit byte and float model; single well-defined deterministic mode; fast encode and decode | Not human-inspectable; needs a schema-aware decoder; text diff and debugging are harder; multiple binary encodings exist and only one mode is canonical | Map key ordering, float width and NaN handling, duplicate keys, indefinite-length rejection, byte-identical round trip |
| Canonical text JSON (for example the JSON Canonicalization Scheme, RFC 8785) | Inspectable; broad tooling support; text diffs possible | Number model limited to IEEE-754 binary64; escaping and string normalization rules; larger serialization; text invites direct editing, which [THEMIS-ARCH-LANG-001 §5.1] forbids as an agent interface | Key ordering, number formatting, string escaping, absence of duplicate keys, byte-identical round trip |
| Line-oriented canonical text defined by the project | Simple ordering rules; agent-visible; no external dependency | A bespoke grammar and parser enter the trusted base; no external standard for canonicalization; float and string rules must be written and tested | Full parser and printer conformance corpus, fuzzing of the decoder |

The conclusion is decided by D-01 (record DR-ARCH-D01). Whichever candidate is chosen, a compatibility check must confirm that the canonical serialization survives a schema version change without changing the hash input composition (§6.3).

## 6. Schema versioning and compatibility

### 6.1 Version fields

Every canonical TIR carries two version fields required by [THEMIS-ARCH-LANG-001 §7.1]: the `tir_schema_version` of the companion artifact and the `canonical_form_version` of the canonicalization rules. A `serialization_format_id` identifies the chosen encoding until D-01 folds it into the canonical form version.

- Every projection records the `tir_schema_version` of its source TIR and no version of its own ([THEMIS-ARCH-LANG-001 §7.3]).
- Every recorded `tir_hash` carries the same version tuple and the hash algorithm reference (§5.2).
- A decoder that reads a required version it does not support MUST reject the TIR. It MUST NOT guess or downgrade.
- The numbering rule for schema version bumps follows the publication and version-bump procedure decided by D-10 (record DR-ARCH-D10; OD-08 in [THEMIS-ARCH-LANG-001 §23.1] and [THEMIS-INDEX-001 §3.4]); the artifact is published under `spec/tir/` (THEMIS-TIR-SCHEMA-001). The version-bump convention for the specification set is also DECIDED (record DR-IDX-D26) as D-26 in [THEMIS-INDEX-001 §3.4].

### 6.2 Companion artifact

[THEMIS-ARCH-LANG-001 §7.1] and [THEMIS-INDEX-001 §1.1] require a versioned companion normative artifact under `spec/tir/` owned by the Architecture specification. Its publication and version-bump procedure is decided by D-10 (record DR-ARCH-D10). The artifact is published under `spec/tir/` (THEMIS-TIR-SCHEMA-001) and contains:

- The schema definition for the entities `TIR-01` to `TIR-16`.
- The canonical form definition, including ordering, normalization, and scalar representation rules.
- The version fields and the compatibility record across versions.
- The conformance fixtures used by the round-trip test in §6.3.

This draft does not create, draft, or pre-empt that artifact.

### 6.3 Compatibility round-trip test

[THEMIS-ARCH-LANG-001 §7.1] requires TIR schema changes to carry versioning and compatibility tests. The compatibility test MUST include a canonical round-trip across the affected schema versions and MUST fail if a supported semantic fact cannot be represented in the new schema. A conforming test can be structured as follows:

1. **Fixture corpus.** One canonical TIR fixture per entity `TIR-01` to `TIR-16` at each affected schema version, each fixture identified by its version tuple and its expected `tir_hash`.
2. **Same-version round trip.** Decode each fixture at version v, re-encode it at version v, and compare bytes with the stored canonical serialization. Any difference fails the test.
3. **Cross-version round trip.** Decode each fixture at version v, re-encode it under version v+1 rules, decode again, and check that every semantic fact of the fixture is present. A fact that is present in the old fixture and not representable in the new schema fails the test; a gap is never resolved by dropping the fact.
4. **Coverage matrix.** For each entity `TIR-01` to `TIR-16` and each schema version, record whether the entity is representable. A covered entity that becomes unrepresentable fails the test.
5. **Hash stability.** Recompute the `tir_hash` for every fixture under its version tuple and compare with the recorded value. Hashes from different version tuples are never compared to each other.
6. **Negative fixtures.** Non-canonical ordering, duplicate keys, missing coverage markers, and missing version fields are rejected at decode under every affected version.

The test belongs to the compatibility record of the companion artifact. Until `spec/tir/` exists, the test exists only as a requirement of [THEMIS-ARCH-LANG-001 §7.1].

## 7. Verification and evidence integration

TIR represents verification status and evidence references ([THEMIS-ARCH-LANG-001 §7.1], [THEMIS-LANG-LDS-001 §15]) without defining those schemas. [THEMIS-ASSURANCE-SPEC-001 §7] owns the claim model, [THEMIS-ASSURANCE-SPEC-001 §8] owns the evidence model, and [THEMIS-ASSURANCE-SPEC-001 §4] owns the eight assurance statuses. This draft does not redefine them.

| Concern | Authority | What TIR carries |
| --- | --- | --- |
| Claim identity, kind, and domain | [THEMIS-ASSURANCE-SPEC-001 §7] | Reference by `claim_id`; `subject_id` resolves to a TIR symbol, module, or artifact identity |
| Claim binding | [THEMIS-ASSURANCE-SPEC-001 §7] | `source_revision`, `tir_hash` with `tir_hash_algorithm`, `tir_schema_version`, `canonicalization_version`, and `target_profile` |
| Claim outcome | [THEMIS-ASSURANCE-SPEC-001 §4, §7] | `status`, `status_basis`, `scope`, `exclusions`, and the applicable `rule_id` where the status is `not_applicable` |
| Evidence references | [THEMIS-ASSURANCE-SPEC-001 §8] | `evidence_ids`; each `evidence_id` names `evidence_type`, `producer`, `version`, `input_hashes`, `configuration`, `output` or `output_digest`, `status`, and `limitations` in the assurance package |
| Supporting references | [THEMIS-ASSURANCE-SPEC-001 §7] | `assumption_ids`, `runtime_check_ids`, `test_run_ids`, `failed_obligation_ids`, each mandatory for its corresponding status |
| Package context | [THEMIS-ASSURANCE-SPEC-001 §8.1] | The package manifest identity, source revision, TIR hash, and hash-algorithm reference that bind the references to a package revision |
| Staleness | [THEMIS-ARCH-LANG-001 §17] | Evidence bound to a different `source_revision` or `tir_hash` than the current TIR is stale and must not be presented as current |
| Promotion policy input | [THEMIS-ASSURANCE-SPEC-001 §17.1], D-08 | The policy engine consumes claim references and the `tir_hash`; the machine-readable policy and decision record schema is decided by D-08 (record DR-ASR-D08) and not yet published (WP-18) |

Integration rules for the TIR schema:

- **References, not copies.** TIR carries claim IDs and evidence IDs. The claim record and the evidence record belong to the assurance package revision. Copying a claim into TIR would create two sources for one fact.
- **Resolution is fail-closed.** All reference fields MUST resolve to records in the same assurance package revision; an unresolved reference makes the package invalid ([THEMIS-ASSURANCE-SPEC-001 §7, §17]). TIR-level validation checks the syntax and the local scope of a reference; the verifier checks resolution against the package.
- **Statuses are not paraphrased.** A TIR consumer reads a status only from the claim record and uses one of the eight statuses of [THEMIS-ASSURANCE-SPEC-001 §4]. Compiler success is not a status ([THEMIS-ARCH-LANG-001 §15]).
- **Semantic fact IDs.** Facts that claims cite, such as an effect coverage marker or a concurrency ordering fact, carry stable semantic fact IDs in canonical TIR; the `agent_projection` exposes those IDs ([THEMIS-ARCH-LANG-001 §7.3]).
- **Input to D-08.** The decision record schema of the promotion policy must cite claims and their `tir_hash`; the reference shape in TIR-14 is an input to that schema, but the schema itself is not defined here.

## 8. Validation and normalization rules

Validation has three levels, and the first two belong to the TIR schema artifact:

1. **Decode and well-formedness.** The input decodes under the stated schema version and satisfies the structural rules of the schema.
2. **Canonical form check.** The input is already in canonical form; a non-canonical input is rejected, not silently normalized ([THEMIS-ARCH-LANG-001 §5.1]).
3. **Semantic validation.** The independent verifier re-derives the static obligations from canonical TIR and does not accept a compiler assertion ([THEMIS-ASSURANCE-SPEC-001 §5.2, §10], [THEMIS-ARCH-LANG-001 §5.5]).

| Rule | Requirement | Failure handling |
| --- | --- | --- |
| TIR-17 | Canonical ordering: ordered collections follow the stated key order; unordered collections are sorted by canonical element key; duplicate elements are rejected | Reject at decode |
| TIR-18 | Canonical form check: a decoding followed by canonical encoding reproduces the input bytes exactly | Reject at the schema-aware validate operation; a fuzz corpus covers the decoder and the checker |
| TIR-19 | Internal well-formedness: every internal reference resolves within the TIR; IDs are unique; every basic block has exactly one terminator; every type, region, and symbol reference resolves; def-use and dominance conditions hold where required | Reject at decode |
| TIR-20 | Coverage marker presence: every callable and every region carries an effect coverage value and a capability coverage value from a closed set; a missing marker is rejected and is never defaulted to "absent" | Reject at decode |
| TIR-21 | Version fields: `tir_schema_version` and `canonical_form_version` are present and supported; an unsupported required version is rejected; a projection version that differs from its source canonical TIR is rejected | Reject at decode |
| TIR-22 | Projection parity: every semantic fact ID of canonical TIR maps to the same fact in both projections; a projection cannot add or remove a semantic fact | Reject the projection |
| TIR-23 | Version-bound hash: a recorded `tir_hash` carries the schema version, canonical form version, and hash algorithm reference; recomputation uses the same version tuple; hashes from different version tuples are not compared | Reject the comparison or the record |
| TIR-24 | Claim and evidence reference resolution: reference fields resolve in the same assurance package revision and `subject_id` resolves to a TIR entity | Invalid package, fail-closed |

Normalization is a deterministic total function over a semantic TIR value. Identifier assignment follows deterministic pass order; string and identifier normalization uses one form; numeric values use one canonical representation; absent optional fields are omitted rather than encoded with a default; producer-local paths and timestamps are excluded. Normalization is idempotent. Only the schema-aware validate operation of [THEMIS-ARCH-LANG-001 §5.1] may receive a non-canonical candidate; that operation records provenance and the source revision, and it rejects TIR that is not in canonical form. Direct textual TIR editing is not an agent interface.

## 9. Open questions

All decisions named in this section are now DECIDED (records DR-ARCH-D01, DR-ARCH-D02, DR-ARCH-D05, DR-ASR-D03, DR-LDS-D04, DR-ARCH-D09, DR-ARCH-D10, DR-ARCH-D11 and DR-ASR-D08); the entries below are the questions this draft raised and are retained as design history. Where an artifact is not yet published, the build plan records the work package.

- **D-01: serialization format and hash algorithm.** Choose between a deterministic binary encoding, canonical text JSON, and a project-defined canonical text; choose the hash algorithm and the exact preimage layout, including domain separation and field order. Decided by D-01 (record DR-ARCH-D01) and published under `spec/tir/` (THEMIS-TIR-SCHEMA-001).
- **D-01: defined-behaviour statement.** Differential execution and fuzzing need a precise boundary between defined and undefined behaviour. Does the canonical TIR schema include an explicit statement of that boundary, and how does TIR record an obligation whose violation is undefined behaviour?
- **D-05: critical passes and the TIR facts they consume.** Which TIR-to-TIR passes are critical, what TIR metadata does the differential oracle consume, and what evidence kind covers a bounded translation-validation result? The claim and evidence kinds belong to [THEMIS-ASSURANCE-SPEC-001 §8]; the TIR metadata requirement belongs to the TIR schema.
- **D-03 and D-04: materialized versus re-derived facts.** Which inferred facts, such as borrow and region facts or inferred effect rows, are materialized in canonical TIR, and which does the independent verifier re-derive? This choice changes schema size, canonicalization cost, and verifier independence.
- **D-04: concurrency facts before the memory model is chosen.** [THEMIS-ARCH-LANG-001 §10] requires TIR to record the ordering of every atomic operation and the synchronization identity of every synchronization operation once the model is chosen. The schema needs a placeholder shape for those facts before D-04 closes.
- **D-10 (OD-08): companion artifact procedure.** Resolved by D-10 (record DR-ARCH-D10): the publication and version-bump procedure and the numbering rule are fixed and the artifact is published under `spec/tir/` (THEMIS-TIR-SCHEMA-001).
- **D-09: source revision identity.** The package manifest, the lock record, TIR build provenance, and the `tir_hash` input must agree on what the source revision is. Closing D-01 and D-09 independently risks incompatible identifiers.
- **D-02: VM bytecode derivation.** Does the verified VM bytecode derive only from `execution_projection`, and does a bytecode-level verifier need TIR facts that the projection currently omits?
- **D-08: claim references in policy decisions.** Do promotion decision records cite claim IDs only, or claim IDs plus the TIR semantic fact ID that the claim satisfies?
- **D-11: target independence.** Are `TIR-15` platform and ABI assumptions part of every canonical TIR, or a separate target-tagged layer referenced by the TIR hash input?
- **Coverage marker vocabulary.** The closed set of coverage values for effects and capabilities is not yet defined, and its values would become part of the canonical form once published.

## 10. Open items for the project owner

The items below are the questions this draft raised; decisions D-01, D-02, D-03, D-04, D-05, D-08, D-09, D-10 and D-11 are DECIDED (records DR-ARCH-D01, DR-ARCH-D02, DR-ASR-D03, DR-LDS-D04, DR-ARCH-D05, DR-ASR-D08, DR-ARCH-D09, DR-ARCH-D10 and DR-ARCH-D11). Each item names the decision it depends on.

| Prime item ID | Decision | Open item | Provisional position in this draft |
| --- | --- | --- | --- |
| TIR-Q-01 | D-01 | Select the canonical serialization family and the hash algorithm | Not selected; experiment required (§5.3) |
| TIR-Q-02 | D-01 | Confirm the hash-input field order, domain separation tags, and version tuple binding | Non-normative preimage layout proposed (§5.2) |
| TIR-Q-03 | D-10, OD-08 | Confirm the publication and version-bump procedure for `spec/tir/` and the schema version numbering | Resolved by D-10 (record DR-ARCH-D10); artifact published under `spec/tir/` (THEMIS-TIR-SCHEMA-001) |
| TIR-Q-04 | D-03, D-04 | Decide which inferred facts are materialized in canonical TIR and which the verifier re-derives | Not decided; entity rows allow both shapes (§3, §9) |
| TIR-Q-05 | D-05 | Confirm that the defined-behaviour boundary is part of the TIR schema and of the differential oracle input | Raised as an open question (§9) |
| TIR-Q-06 | D-08, D-09 | Confirm the source revision identifier and the claim reference shape shared by TIR, the assurance package, and the policy decision record | Reference shape proposed (§7); identifier form decided by D-09 (record DR-ARCH-D09) |
| TIR-Q-07 | D-11 | Confirm whether target profile and ABI identity belong to canonical TIR or to a target-tagged layer | Both options kept open; entity `TIR-15` present (§3, §9) |
| TIR-Q-08 | D-04 | Confirm the closed vocabulary for effect and capability coverage markers and for atomic ordering values | Marker entity `TIR-16` required; vocabulary not defined (§3, §8) |

## 11. References

- [THEMIS-LANG-LDS-001 §0.1, §3, §5, §6, §7, §8, §10, §15, §18, §19](../../spec/language/themis-language-design-spec.md)
- [THEMIS-ARCH-LANG-001 §3.2, §5.1, §5.10, §6, §7.1, §7.2, §7.3, §10, §13, §15, §16, §17, §19, §23.1](../../spec/architecture/themis-architecture-spec.md)
- [THEMIS-ASSURANCE-SPEC-001 §4, §5.2, §7, §8, §8.1, §10, §11, §17, §17.1](../../spec/assurance/themis-assurance-spec.md)
- [THEMIS-TRANSLATION-SPEC-001 §4, §5, §12](../../spec/translation/themis-translation-spec.md)
- [THEMIS-INDEX-001 §1.1, §3.4, §5.1, §5.3](../../spec/documentation-index.md)

