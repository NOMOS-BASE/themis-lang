# Themis Assurance Specification

**Document ID:** THEMIS-ASSURANCE-SPEC-001
**Version:** 0.10.0
**Status:** Normative assurance architecture baseline
**Date:** 29 December 2026
**Authority:** Verification obligations, evidence, trust boundaries and promotion policy

This specification is one document of the Themis Lang normative set. Cross-references
use `[<Document ID> §<n>]` when the target Document ID is known; references to the
Language Design Specification (`THEMIS-LANG-LDS-001`), the Architecture Specification
(`THEMIS-ARCH-LANG-001`), the Translation Specification (`THEMIS-TRANSLATION-SPEC-001`)
and the Documentation Index (`THEMIS-INDEX-001`) are references only and do not restate
their authority. Where this specification and another document appear to overlap, each
document governs its own authority as defined by `[THEMIS-INDEX-001 §5]`.

## 0. Purpose

This specification defines when a Themis program may be described as structurally valid,
statically checked, proven within a stated scope, tested, assurance-qualified or eligible
for deployment.

Compilation success is not proof of correctness. A successful test suite is not proof of
all possible executions. A translator report is not verification evidence.

The system MUST state exactly what has been established, by which component, under which
assumptions, for which source revision and target profile.

## 1. Normative terms

- MUST / MUST NOT: mandatory.
- SHOULD / SHOULD NOT: recommended; deviations require rationale.
- MAY: optional.
- **Claim**: a statement about program behavior or a property.
- **Evidence**: a machine-verifiable artifact that supports a claim.
- **Assumption**: a condition accepted but not established by the assurance system.
- **Unknown**: a property for which the system has insufficient evidence.
- **Proof**: a conclusion established by a sound static reasoning method within a declared
  verifier scope and declared assumptions, backed by a proof artifact or a
  proof-producing method.
- **Static analysis**: an analysis of the program representation that is not a formal
  proof, or that is conservative relative to the property it reports.
- **Runtime check**: a condition evaluated during execution at an identified program point.
- **Test**: an empirical observation from specified executions of the program or of a
  component; it does not establish a universal property.
- **Assurance package**: a versioned collection of claims, evidence, assumptions,
  coverage and provenance.
- **Promotion**: authorization to execute or release an artifact in a specified
  environment.
- **TCB**: trusted computing base.
- **Mandatory obligation**: an obligation that a given assurance profile requires to hold
  before promotion; every mandatory obligation maps to at least one claim.
- **Material claim**: a claim that belongs to a required assurance domain of the profile,
  or that supports another material claim; non-material claims MAY be informational.
- **Target profile**: the declared execution target (platform, ABI, runtime configuration)
  against which claims and evidence are bound.
- **Assurance profile**: the declared assurance scope (supported subset, verification
  domains, required statuses, TCB and promotion policy); a profile references a target
  profile.
- **Verifier**: the independent component that validates canonical TIR and checks
  mandatory obligations within its declared scope.
- **Status basis**: the machine-checkable record that justifies a claim's status as
  defined in §4.
- **Verified concurrency subset**: the declared set of concurrency constructs and
  ordering rules for which the verifier checks the concurrency properties in §13.
- **Staleness state**: the validity state of a claim or evidence item as defined in §16.
- **Closed status set**: the eight statuses of §4, and only those eight.

## 2. Assurance objectives

The assurance system MUST:
1. Reject malformed or semantically invalid program representations.
2. Check statically every mandatory property that is decidable within the supported
   analysis model.
3. Use runtime checks only where static proof is unavailable or insufficient and the
   language explicitly permits the check.
4. Distinguish proof, static analysis, runtime check, test, assumption and unknown.
5. Produce reproducible, revision-bound evidence.
6. Prevent translators from inventing or strengthening claims.
7. Provide independent promotion policy evaluation.
8. Identify the TCB and external assumptions.
9. Fail closed when mandatory evidence is missing, invalid, stale or inconsistent.
10. Support incremental verification without treating unverified dependencies as verified.

Each of these objectives MUST be reportable in machine-readable form with a claim status
from the closed status set.

## 3. Assurance pipeline

```text
Source / TIR
    |
    v
Structural validation
    |
    v
Static semantic analysis
    |
    v
Independent verifier
    |
    +----> Rejection diagnostics
    |
    v
Assurance evidence package
    |
    +----> Test and runtime evidence
    |
    +----> Translator reports
    |
    v
Policy evaluation
    |
    v
Promotion decision
```

The compiler and verifier MUST have separate responsibilities and interfaces. The
verifier MUST validate canonical TIR and MUST NOT trust the compiler's assertion that its
own output is valid.

Every arrow in the pipeline MUST carry provenance (producer identity, producer version and
input identity) so that the assurance package can be reconstructed from its inputs.

## 4. Assurance status model

A single `verified` boolean is insufficient. Each property and claim MUST have one of these
statuses:

| Status | Meaning | Proof? |
|---|---|---|
| `proven_static` | Established by a sound static proof within declared assumptions and verifier scope | Yes, with scope |
| `checked_static` | Established by a static analysis that is not a formal proof or is conservative | No |
| `checked_runtime` | Checked during execution at an identified program point | No |
| `tested` | Observed in specified test executions | No |
| `assumed` | Accepted as an explicit assumption | No |
| `unknown` | Not established or insufficiently analyzed | No |
| `rejected` | A mandatory obligation failed | No |
| `not_applicable` | Property does not apply under a documented rule | No |

A report MUST NOT collapse these statuses into a generic pass state.

This section is the sole definition of the eight assurance statuses. Other documents MUST
not paraphrase these meanings; they MUST cite `[THEMIS-ASSURANCE-SPEC-001 §4]` or quote
the table verbatim.

`proven_static` MUST identify the proposition, verifier version, proof artifact or
proof-producing method, assumptions and scope. A soundness claim is only as strong as its
verifier, semantics and TCB.

### 4.1 Machine-checkable status basis

Every claim MUST carry a `status_basis` record. A claim with a missing or incomplete
`status_basis` MUST be treated as `unknown`, and MUST NOT be treated as established by
policy. The required fields of `status_basis` depend on the status:

| Status | Required status_basis fields |
|---|---|
| `proven_static` | `proposition`, `verifier_id`, `verifier_version`, `ruleset_version`, `proof_logic_name`, `proof_logic_version`, `proof_object_format`, `proof_object_format_version`, `checker_id`, `checker_version`, `proof_artifact_id` or `proof_method`, `assumption_ids`, `scope` |
| `checked_static` | `analysis_id`, `analysis_version`, `ruleset_version`, `conservativeness` flag or precision declaration, `scope` |
| `checked_runtime` | `runtime_check_ids` (one or more), `program_points`, `in_tir` flag, `in_final_artifact` evidence reference |
| `tested` | `test_run_ids`, `test_corpus_id`, `environment_hashes`, `failure_count`, coverage reference where available, `seed` or replay reference where relevant |
| `assumed` | `assumption_ids` (one or more), each resolving to an assumption record per §12 |
| `unknown` | `reason_code` and the analysis scope in which the property was not established |
| `rejected` | `failed_obligation_ids` (one or more), rejection diagnostic reference |
| `not_applicable` | `rule_id` and `registry_version`, resolving to an `active` applicability rule in the §4.2 registry at that registry version |

A status whose required fields cannot be resolved MUST fail closed at policy evaluation.
A `not_applicable` claim whose `rule_id` or `registry_version` is missing, whose `rule_id`
does not resolve at the cited `registry_version`, or whose cited rule is `deprecated` or
`retired` at that version MUST fail closed to `unknown` with a `reason_code`, and MUST NOT
be reported or evaluated as `not_applicable`. The applicability-rule registry and its
fail-closed binding are fixed by decision D-14 (record
[DR-ASR-D14](../../docs/decisions/DR-ASR-D14.md)) in §4.2.

The proof-carrying split is fixed by decision D-17 (record
[DR-ASR-D17](../../docs/decisions/DR-ASR-D17.md)). A `proven_static` claim is supported
by a proof object emitted by an untrusted producer and checked by a small independent
checker against a fixed logic; the logic name and version, the proof-object format and
version, and the checker identity and version are recorded in `status_basis` and the
checker kernel is a TCB member (§11). A `proven_static` claim whose proof fields are
missing, unresolvable or name a different logic, format or checker version than the
accepted proof object fails closed to `unknown`. V1 claims `proven_static` only for an
obligation class where a real independent checker exists and has passed the
negative-proof test suite; all other obligations use `checked_static`, `tested` or
`unknown`. Where an SMT certificate path is used, the SMT checker and its theory axioms
are TCB members, the certificate format and checker version are recorded, and the
bounded result (with its declared resource bounds) is labelled `checked_static`, never
`proven_static`. The proof-object and proof-checker fields stay opaque and are not
interpreted until the checker prototype passes the negative-proof tests.

### 4.2 Applicability-rule registry

Decision D-14 (record [DR-ASR-D14](../../docs/decisions/DR-ASR-D14.md)) fixes a versioned
applicability-rule registry. The registry is the normative table of this section; its
version is the `registry_version` value declared beside the table and is independent of
the document version. The initial V1 value is `0.1.0`. A `not_applicable` claim is valid
only by citing an `active` rule of this registry at a stated registry version.

- **Stable IDs.** A rule ID has the form `NA-<domain>-<nnn>`: the fixed prefix `NA-`, the
  lowercase domain code of the §6 verification domain (`struct` 1, `type` 2, `mem` 3,
  `life` 4, `res` 5, `eff` 6, `cap` 7, `conc` 8, `errpath` 9, `abi` 10, `trans` 11,
  `target` 12, `dep` 13, `runtime` 14) and a three-digit sequence within that domain. A
  rule ID is never reused, renumbered or reassigned, including after retirement.
- **Entry fields.** Every entry MUST carry `rule_id`; `owner` (the owning specification and
  section `THEMIS-ASSURANCE-SPEC-001 §4.2`, with the `maintainer` role for change
  approval); `scope` (verification domain and obligation class, or the subject shape the
  rule applies to); `definition` (the normative condition under which the property does
  not apply, checkable by the verifier from canonical TIR); `rule_version` (integer
  starting at `1`, incremented on a change of meaning); and `deprecation_state` (`active`,
  `deprecated` or `retired`, with `deprecated_since` and `superseded_by` where a successor
  exists). A retired entry stays in the registry and remains resolvable; it is never
  deleted.
- **Claim binding.** A `not_applicable` claim MUST carry `rule_id` and `registry_version`
  in the claim record (§7) and in its `status_basis` (§4.1); `registry_version` MUST name
  a published registry version in which the cited rule is `active` at that version. Free
  text may accompany the reference and MUST NOT replace it.
- **Fail closed to `unknown`.** Missing, malformed or unresolvable `rule_id`, missing or
  unknown `registry_version`, or a cited rule that is `deprecated` or `retired` at the
  cited version yields `status = unknown` with a `reason_code`, never `not_applicable`.
  The package fails closed and promotion blocks under §17.
- **Validation.** The registry is validated like a public error-code index. The registry
  validator rejects a duplicate or malformed `rule_id`, a reused or renumbered retired ID,
  a missing required field, an `active` entry without a `definition` or `scope`, an unknown
  `deprecation_state`, a `deprecated_since` that is not a registry version, a
  `superseded_by` that does not resolve, and a `rule_version` that regresses.
- **Versioning.** Adding an `active` rule bumps the PATCH component of `registry_version`;
  changing the meaning of an existing rule, or moving a rule to `deprecated` or `retired`,
  bumps the MINOR component under [THEMIS-VERSION-001 §5.1]. Each bump records a revision
  note naming the changed rule IDs.

Registry, `registry_version` `0.1.0`:

| Rule ID | Owner | Scope | Definition | Rule version | Deprecation state |
|---|---|---|---|---|---|
| `NA-mem-001` | THEMIS-ASSURANCE-SPEC-001 §4.2, maintainer | Domain 3, ownership and move obligation | The ownership and move obligation does not apply to a subject that contains only scalar values with no move or borrow operation; the verifier re-derives the absence from canonical TIR | 1 | `active` |
| `NA-life-001` | THEMIS-ASSURANCE-SPEC-001 §4.2, maintainer | Domain 4, lifetime and region obligation | The lifetime and region obligation does not apply to a subject that contains no borrowed or region-typed value and no region parameter; the verifier re-derives the absence from canonical TIR | 1 | `active` |
| `NA-cap-001` | THEMIS-ASSURANCE-SPEC-001 §4.2, maintainer | Domain 7, capability requirement and authority-flow obligation | The capability and authority obligation does not apply to a subject that declares no capability parameter, holds no capability value and performs no authority operation; the verifier re-derives the absence from canonical TIR | 1 | `active` |
| `NA-conc-001` | THEMIS-ASSURANCE-SPEC-001 §4.2, maintainer | Domain 8, data-race obligation | The data-race obligation does not apply to a subject that declares no task or async scope, no shared mutable state and no atomic operation; the verifier re-derives the absence from canonical TIR | 1 | `active` |

Further rules are added only through a registry version bump and do not reopen D-14.

## 5. Static-first rule

### 5.1 Mandatory static checks

The compiler and verifier MUST perform static checks for every mandatory property that is
decidable within the supported language and analysis model, including:
- Syntax and structural validity.
- Name and symbol resolution.
- Type correctness.
- Generic constraint satisfaction and monomorphization validity.
- Ownership and move correctness.
- Borrow and lifetime validity.
- Region escape constraints.
- Statically knowable resource cleanup paths.
- Effect declarations and effect inclusion.
- Capability requirements and authority flow where statically represented.
- Exhaustiveness of closed pattern matches.
- Static bounds, alignment and shape constraints when values are known.
- Verified-subset concurrency properties.
- ABI and module contract consistency.
- TIR well-formedness and canonical form.

Where a capability requirement or authority-flow obligation is not statically represented
in TIR, the obligation is not established; its claim MUST be `unknown` and blocks
promotion under §17. Such a gap MUST be distinguishable from the absence of a capability.

### 5.2 Verification responsibility matrix

Each assurance profile MUST declare a verification responsibility matrix with one row per mandatory obligation and the following columns:
- Obligation ID.
- Compiler-side check (which check the compiler performs).
- Verifier-side independent check (which check the verifier performs on canonical TIR).
- Evidence type produced by each side.
- Whether the two results are compared (differential check) or the verifier result is the authoritative evidence.

"Independent verification" means the verifier derives its result from canonical TIR using its own declared ruleset and version; it MUST NOT accept a compiler assertion as the result. A profile MAY limit the verifier to structural validation plus declared obligations, provided the matrix states the limit and unsupported obligations are reported as unsupported. The matrix does not relax §5.1 or §10.

The V1 verifier obligation set is fixed by decision D-03 (record [DR-ASR-D03](../../docs/decisions/DR-ASR-D03.md)) and is the closed fragment below. The compiler performs the full static checks of §5.1; the independent verifier re-derives the rows below from canonical TIR with its own ruleset and version. Type re-checking is re-derived only where the rule is cheap and complete and is not a V1 obligation class of its own.

| Obligation ID | Compiler-side check | Verifier-side independent check on canonical TIR | Evidence type | Comparison |
|---|---|---|---|---|
| `VR-STRUCT` | Syntax, structural validity, name and symbol resolution, TIR well-formedness and canonical form | Re-derives structural and canonical validity, well-formedness and canonical form from canonical TIR | Compiler check result; verifier structural verdict | Differential comparison recorded |
| `VR-OWN` | Ownership and move correctness, borrow rules | Re-derives ownership and move obligations from canonical TIR | Compiler check result; verifier verdict with rule ID | Differential comparison recorded |
| `VR-LIFE` | Borrow and lifetime validity, region escape constraints | Re-derives lifetime/region and region-escape obligations from canonical TIR | Compiler check result; verifier verdict with rule ID | Differential comparison recorded |
| `VR-EFF` | Effect declarations and effect inclusion at call sites | Re-derives declared effect sets, call graph and call-site inclusion from canonical TIR | Compiler check result; verifier verdict with rule ID and coverage marker | Differential comparison recorded; verifier result is authoritative |
| `VR-CAP` | Capability requirements, authority flow, boundary grants, attenuation and lexical scope | Re-derives authority flow and capability derivation records from canonical TIR without trusting compiler metadata | Compiler check result; verifier verdict with rule ID and coverage marker | Differential comparison recorded; verifier result is authoritative |
| `VR-EXH` | Exhaustiveness of closed pattern matches | Re-derives exhaustiveness of every closed match from canonical TIR | Compiler check result; verifier verdict with rule ID | Differential comparison recorded |
| `VR-ABI` | ABI and module contract consistency | Re-derives the ABI and module contract obligations from canonical TIR | Compiler check result; verifier verdict with rule ID | Differential comparison recorded |

Rules for every row:
- The verifier result is authoritative evidence. A compiler assertion MUST NOT be accepted as the verification result; where the two disagree the verifier result stands and the disagreement is recorded as a failure.
- Partial analysis or an obligation outside the closed fragment MUST be reported as `unknown` or `unsupported`, never as `absent`. The four cells absent / partial / unsupported / unknown are distinct; `unknown` and `unsupported` block promotion under §17 and MUST NOT be reported as a pass or as the absence of the property.
- A differential comparison is recorded for every row that names one; the comparison result and any disagreement are part of the evidence.

### 5.3 When runtime checks are allowed

Runtime checks MAY be emitted only when:
1. The property depends on a runtime value, external state or environment.
2. The language specification permits dynamic validation for that property.
3. The check is explicit in TIR and visible in diagnostics and evidence.
4. Failure behavior is defined and safe.
5. The check cannot be bypassed by optimization.
6. The assurance report identifies the checked condition and execution point.

Examples:
- A runtime integer must be within a declared range.
- An array index depends on a value not statically known.
- A network connection must be available.
- A file must exist at the time of access.
- A remote service must satisfy a protocol response condition.
- A resource quota depends on current system state.

### 5.4 Forbidden fallback

A runtime check MUST NOT replace a required static check merely because static analysis is
difficult to implement.

If a mandatory static property cannot be established, the implementation MUST:
- Reject the program; or
- Mark the feature unsupported until a sound rule is implemented; or
- Use an explicitly specified dynamic boundary only if the language permits it.

It MUST NOT silently downgrade the property to runtime checking.

### 5.5 Static decidability boundary

"Static verification first" does not mean every fact about future execution can be known at
compile time. Static analysis can prove properties about all executions within its model,
reject programs that violate rules, or conservatively fail to establish a property. Values
and states that depend on runtime input or external systems may require explicit runtime
checks.

The compiler MUST distinguish:
- Statically proven.
- Statically rejected.
- Not statically established.
- Permitted dynamic validation.
- External observation.

Not statically established does not mean safe.

## 6. Verification domains

The assurance engine SHOULD expose independently reportable domains:
1. Structural validity.
2. Type safety.
3. Memory and ownership safety.
4. Lifetime and region safety.
5. Resource lifecycle.
6. Effect soundness.
7. Capability and authority safety.
8. Concurrency and data-race safety.
9. Control-flow and error-path coverage.
10. ABI and module compatibility.
11. Compiler transformation preservation.
12. Target and platform constraints.
13. Dependency integrity.
14. Runtime operational properties.

A domain may contain claims with different statuses. A module MUST NOT receive a stronger
overall label than its weakest mandatory domain.

Each domain MUST report: its scope, the status of each claim in it, the evidence
references, and whether the domain is supported or unsupported for the profile. An
unsupported domain MUST be published, not omitted.

Domain 9 (error-path coverage) is fixed by decision D-16 (record
[DR-ASR-D16](../../docs/decisions/DR-ASR-D16.md)):
- Coverage is a countable set over TIR path IDs, not a percentage or a single scalar.
  The denominator is the set of every path ID that canonical TIR records in the TIR-09
  and TIR-10 sections for the subject under claim. The claim MUST cite
  `covered_path_ids` and `uncovered_path_ids` with per-category counts; a percentage MAY
  appear only beside the two lists.
- The path universe has six categories: every `Result`/`Option` failure-return edge,
  every cancellation checkpoint edge, sibling-cancellation delivery, timeout-induced
  failure, cleanup-failure path and abnormal termination path. Each category is bound to
  the failure-path rule of `[THEMIS-LANG-LDS-001 §7.2]` and the structured scope and
  cancellation rules of `[THEMIS-LANG-LDS-001 §10.1]`.
- Cancellation and cleanup paths are mandatory coverage: every path ID in the
  cancellation-checkpoint, sibling-cancellation, timeout-induced-failure and
  cleanup-failure categories MUST be covered. An uncovered mandatory path ID fails the
  claim and blocks promotion under §17; a profile or policy MUST NOT waive or defer those
  categories to runtime tests.
- Every uncovered path ID in the remaining categories is listed in `uncovered_path_ids`
  and keeps the coverage claim `unknown` until covered. An unreachable path ID stays in
  the universe and is covered only by a static basis with its justification.
- The independent verifier and the assurance engine compute the path universe and the
  covered and uncovered sets from canonical TIR without trusting compiler metadata;
  where the compiler emits a path list, the verifier re-derives and compares it and the
  verifier result is authoritative. Until the published TIR schema carries the TIR-09
  and TIR-10 path IDs, the domain 9 coverage obligation is `unknown` and blocks
  promotion.

## 7. Claim model

Every assurance claim MUST include, with machine-readable field names:
- `claim_id`: stable claim ID.
- `claim_kind` and `domain`: claim type and verification domain.
- `proposition`: exact proposition.
- `subject_id`: subject symbol, module or artifact.
- `source_revision`: source revision.
- `tir_hash`: TIR hash, bound to `tir_hash_algorithm`, `tir_schema_version` and
  `canonicalization_version`; the canonical serialization and hash algorithm are defined by
  `[THEMIS-ARCH-LANG-001 §7]`.
- `target_profile`: target profile.
- `status`: one of the eight statuses in §4.
- `status_basis`: the record required by §4.1.
- `evidence_ids`: evidence references.
- `assumption_ids`: assumption references.
- `runtime_check_ids`: runtime-check references, mandatory when `status` is
  `checked_runtime`.
- `test_run_ids`: test-run references, mandatory when `status` is `tested`.
- `rule_id` and `registry_version`: applicability-rule references, mandatory when `status`
  is `not_applicable`; the rule resolves in the §4.2 registry at the cited version.
- `failed_obligation_ids`: failed-obligation references, mandatory when `status` is
  `rejected`.
- `scope` and `exclusions`: scope and exclusions.
- `producer_id` and `producer_version`: producer identity and version.
- `created_at`: creation timestamp.
- `validity_conditions` and `invalidation_triggers`.

All reference fields (`evidence_ids`, `assumption_ids`, `runtime_check_ids`,
`test_run_ids`, `rule_id` and `registry_version`, `failed_obligation_ids`) MUST resolve to
existing records in the same assurance package revision; an unresolved reference makes the
package invalid and fail-closed under §17. A `not_applicable` claim whose applicability
rule does not resolve fails closed to `unknown` under §4.1 and §4.2.

Claims MUST be immutable once included in a signed assurance package. Corrections produce
a new package revision.

## 8. Evidence model

Evidence types include:
- Formal proof object.
- Proof-checker result.
- Static analysis result.
- Compiler diagnostic result.
- Translation-validation result.
- Property-based test report.
- Fuzzing report.
- Differential execution report.
- Unit, integration and system test result.
- Runtime check record.
- Runtime trace.
- Benchmark report.
- Dependency attestation.
- Reproducible build record.
- Signature and provenance attestation.

Evidence MUST identify, with machine-readable field names: `evidence_id`, `evidence_type`,
`producer`, `version`, `input_hashes`, `configuration`, `output` / `output_digest`,
`status`, `limitations`, and either `artifact_uri` or `inline_payload`. Each evidence
record MUST state whether its artifact is retrievable. An artifact that cannot be retrieved
MUST be surfaced as an explicit state and MUST NOT be reported as absent or as validated.

A test report MUST include test corpus identity, coverage information where available,
execution environment, seed or replay data where relevant, and failure count. A mutation
test report MUST include the mutation score, the number of mutants generated, killed,
survived and equivalent, the `mutation_operator_set` (enabled operators by name with
their definitions and a versioned operator-set identifier, each marked default or
non-default with a rationale for a non-default operator), the `equivalent_mutant_policy`
(triage rule and a per-mutant justification for every mutant excluded from the score
denominator; an unclassified surviving mutant counts as survived), the `mutation_score`
as killed divided by generated minus equivalent-excluded, `scope_targets`, the target
class and domain, `assurance_profile` and `threshold_reference`. An absent or undeclared
operator set or equivalent-mutant policy makes the mutation evidence invalid. Mutation
score is `tested` evidence only, never proof, and a mutation-backed claim has a status no
stronger than `tested` (decision D-15, record
[DR-ASR-D15](../../docs/decisions/DR-ASR-D15.md)).

### 8.1 Assurance package

An assurance package MUST have a manifest with: package ID, package version, source
revision, TIR hash and hash-algorithm reference, list of claims, list of evidence records,
list of assumption records, TCB manifest hash (§11), promotion-relevant configuration, and
signature/provenance attestation. The manifest MUST have a canonical serialization with a
declared version and MUST be hashable so that generating the package twice from identical
inputs produces the same package hash. The definition of the canonical serialization is
bound to `[THEMIS-ARCH-LANG-001 §7]` and is tracked as an open item in §21.

## 9. Evidence dependency graph

Evidence MUST form a directed acyclic dependency graph. A derived claim MUST identify the
evidence and assumptions from which it was derived. A cycle in the graph MUST be rejected
as invalid input; validation MUST NOT accept a cyclic graph.

If an input evidence item is invalidated, all dependent claims MUST be marked stale and
recomputed. Invalidation MUST propagate transitively through the graph, and any promotion
decision that relied on an invalidated item MUST be revoked.

The assurance package MUST support queries such as:
- Which claims depend on this verifier version?
- Which modules rely on this assumption?
- Which report statements are affected by this source change?
- Which promotion decisions must be revoked after evidence invalidation?

## 10. Compiler and verifier separation

The compiler MUST NOT be the sole authority for claims about its own correctness.

The verifier MUST:
- Consume canonical TIR or a formally specified intermediate form.
- Validate structural invariants independently.
- Reject malformed or noncanonical input.
- Check mandatory semantic obligations in its declared scope.
- Emit stable machine-readable results.
- Record unsupported constructs.
- Avoid treating compiler metadata as proof unless independently checked.

The compiler MUST provide source-to-TIR and TIR-to-artifact provenance. Critical compiler
transformations carry the per-pass preservation contract of decision D-05 (record
[DR-ARCH-D05](../../docs/decisions/DR-ARCH-D05.md)) and [THEMIS-ARCH-LANG-001 §6.3]:
differential execution against the reference TIR evaluator is mandatory for every
critical TIR-to-TIR pass; bounded SMT translation validation (Alive2-style) applies where
a validator exists and its result, including an alive-tv run in CI, is an evidence kind
distinct from proof; TIR-to-LLVM lowering and LLVM passes are explicit TCB members. Each
profile MUST declare which critical transformations are covered by a declared
preservation check, and transformations not covered MUST be listed in the TCB (§11).

The verifier's independent scope and the split of obligations between compiler and
verifier MUST be declared by the profile's verification responsibility matrix (§5.2). The
definition of the split is tracked as an open item in §21.

## 11. Trusted computing base

The assurance specification MUST enumerate the trusted computing base (TCB) for each
assurance profile. The composition per profile is fixed by decision D-06 (record
[DR-ASR-D06](../../docs/decisions/DR-ASR-D06.md)); this section states it and fixes the
manifest format.

Each profile publishes its own TCB manifest; there is no single universal TCB shared
across profiles. Every profile lists at least:
- Canonical TIR decoder (bounded decoding and canonical-form check).
- Independent verifier with its rule set and version (§5.2, D-03).
- Proof-checker kernel, where a proof path is used, with the proof logic name and
  version and the proof-object format and version recorded on the manifest entry (D-17,
  record [DR-ASR-D17](../../docs/decisions/DR-ASR-D17.md)); where an SMT certificate path
  is used, the SMT checker and its theory axioms are listed as TCB members.
- Policy engine (§17) and decision-record emitter (§17.1), fail-closed and separate from
  the compiler and the translator.
- Compiler components and passes not covered by a declared preservation check (D-05,
  record [DR-ARCH-D05](../../docs/decisions/DR-ARCH-D05.md)).
- Runtime-evolution components: module loader, generation-ID allocator, reachability
  registry, migration-contract validator and supervisor (D-13, record
  [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md)).

Profile rules:
- The development profile MAY carry unvalidated compiler passes and the pinned LLVM
  toolchain (including TIR-to-LLVM lowering and LLVM passes, D-05) in its TCB; each such
  entry is recorded in the manifest with its justification.
- The staging and production profiles MUST validate each such entry or explicitly accept
  it as a TCB entry with a recorded justification and independent approval; no entry is
  inherited from the development profile without that validation or acceptance.

Assumption records (not TCB members by default):
- The host toolchain, the pinned LLVM toolchain, the seed compiler, the operating system,
  hardware and cryptographic infrastructure are explicit assumption records under §12
  with recorded provenance.
- They are TCB members only when a profile supplies evidence; an assumption not accepted
  by the profile's promotion policy is treated as unknown for a mandatory obligation.

The TCB MUST be minimized, versioned and auditable. A profile adds a TCB member only
with a recorded justification and independent approval. Components outside the TCB are
not automatically safe; they are subject to explicit interface contracts and runtime
containment.

Each profile MUST publish a TCB manifest whose records carry: component identity, version,
content hash, role in the assurance chain and justification for inclusion in the TCB. The
TCB manifest hash MUST be recorded in the assurance package (§8.1). Compiler passes not
covered by a declared preservation check MUST appear in the TCB manifest.

The compiler is never authoritative for its own claims. A compiler MUST NOT write its own
TCB entry, its evidence, the promotion policy or the promotion decision; evidence is
produced independently by the verifier (§10), the preservation contracts of D-05 and the
frozen-corpus suites.

No claim may imply that an external OS, driver, firmware or hardware component has been
formally verified unless evidence exists.

## 12. Assumptions and external boundaries

Assumptions MUST be explicit, stable-ID records. Each assumption record MUST include:
`assumption_id`, `owner`, `scope`, `rationale`, `review_trigger` (or expiry),
`dependent_claim_ids`, and acceptance state.

Examples:
- OS system-call behavior.
- Device-driver correctness.
- Cryptographic implementation correctness.
- External service protocol compliance.
- Input authenticity.
- Hardware memory model compliance.

An assumption MUST identify owner, scope, rationale, expiry or review trigger, and
dependent claims.

Unknown assumptions MUST block promotion when they affect mandatory safety or security
policy. An assumption that is not accepted by the profile's promotion policy is treated as
unknown for mandatory obligations.

Where a proof path is used, the logic soundness assumption and any SMT theory axioms not
listed as TCB members are recorded as assumption records under this section; where an SMT
certificate path is used, the SMT checker and the theory axioms are listed in the TCB
manifest (§11) and the bounded result is labelled `checked_static`, never
`proven_static` (D-17, record [DR-ASR-D17](../../docs/decisions/DR-ASR-D17.md)).

## 13. Concurrency assurance

Concurrency assurance MUST have a formal memory model and explicit synchronization
semantics. Each assurance profile MUST declare the memory model and the set of atomic
ordering guarantees it recognizes.

The verifier MUST reject data races in the declared verified concurrency subset. Atomic
operations MUST have defined ordering semantics. Task cancellation and resource cleanup
MUST be included in control-flow analysis.

A test showing no race in sampled executions is not proof of data-race freedom.

A construct outside the verified concurrency subset MUST be identified. It MUST NOT
inherit the verified subset's guarantee by proximity. The verified concurrency subset MUST
be declared and MUST list its constructs and ordering rules explicitly.

The choice of memory model, ordering set and verified concurrency subset for V1 is an
open item in §21; until a profile declares them, concurrency claims are `unknown`.

## 14. Runtime checks

Each runtime check MUST specify:
- Check ID and kind.
- Condition.
- Program point.
- Inputs and dependencies.
- Failure result or termination behavior.
- Whether the check is mandatory or policy-selected.
- Whether the check is removable under a proven static fact.
- Evidence that the check is present in the final artifact.

Each runtime check MUST be referenced from the claim that reports
`status = checked_runtime` via `runtime_check_ids` (§7).

The optimizer MUST preserve required checks unless it proves the condition always holds or
the language rule explicitly permits elimination.

Runtime checks MUST NOT be described as static proofs.

## 15. Test assurance

Tests provide empirical evidence. They do not establish universal correctness.

The test system SHOULD include:
- Unit and integration tests.
- Property-based tests.
- Fuzzing of parser, decoder and verifier.
- Differential tests against a reference semantics.
- Mutation testing of tests and verifier rules.
- Regression tests for every fixed defect.
- Target-specific tests.
- Fault-injection tests for runtime and recovery.

A test pass MUST be bound to exact source, TIR, artifact, dependencies and environment
hashes.

Mutation and fuzz runs MUST record their inputs, corpus identity, seeds and summary
metrics in the evidence record (§8). Test results MUST NOT be reported with a status
stronger than `tested`.

Mutation-score thresholds are fixed by decision D-15 (record
[DR-ASR-D15](../../docs/decisions/DR-ASR-D15.md)):

- **No single global threshold.** Each policy records per-profile and per-domain
  thresholds in its `mutation_thresholds` map keyed by mutation target class. The
  `development` profile does not require mutation evidence; `staging` and `production`
  require a declared threshold for each mutation-gated domain and fail closed when it is
  missing.
- **Verifier rules and translator validators gated higher than application code.** The
  threshold for verifier rules, for TCTL validator rules and for translator claim-mapping
  rules MUST each be strictly higher than any application-code threshold declared by the
  same policy; an application-code threshold equal to or higher fails closed. Application
  code is not mutation-gated in V1.
- **Declared operator set and equivalent-mutant policy.** Every mutation evidence record
  carries `mutation_operator_set` and `equivalent_mutant_policy` as required by §8;
  default operators are stable and minimise equivalent mutants, a non-default operator is
  declared with a rationale, and an equivalent mutant is excluded from the score
  denominator only with a recorded per-mutant justification.
- **Calibration.** Threshold values are calibrated from the V1 mutation campaign (E14)
  run on the V1 target classes with a declared operator set and equivalent-mutant policy;
  a staging or production threshold not derived from campaign data and without a
  `threshold_reference` is invalid, and thresholds are recalibrated when the corpus or the
  operator set changes.
- **`tested` evidence only.** A mutation score is `tested` evidence under §4 and §8 only,
  never proof and never `proven_static`; it MUST NOT replace a required static proof.
- **V1 mutation scope.** V1 gates run mutation only on verifier rules, TCTL validator
  rules and translator claim-mapping rules. Whole-codebase mutation is deferred beyond V1
  and a V1 policy MUST NOT require a whole-codebase campaign at promotion.

## 16. Translator integration

The translator system MUST consume assurance claims and evidence through a typed interface.
It MUST NOT independently re-derive semantic facts from source text.

The assurance engine MUST expose:
- Claim IDs.
- Status, taken verbatim from the eight statuses in §4 (including `rejected` and
  `not_applicable`); no other status value is permitted.
- Evidence references.
- Assumptions.
- Coverage and exclusions.
- Revision identity.
- Staleness state: one of `fresh`, `stale`, `invalidated`, `unverified`, accompanied by
  `last_validated_at` and, where applicable, `invalidated_by_event_id`.

A translator report MUST NOT be used as verification evidence. The Translation
Specification (`THEMIS-TRANSLATION-SPEC-001`) defines how these records may be expressed
in human-facing reports; that document defines the report and claim schema.

## 17. Promotion policy

Promotion is a policy decision separate from compilation and verification. The policy
engine MUST be fail-closed and MUST be separate from the compiler and the translator.

A promotion policy MUST define mandatory requirements for:
- Source and artifact provenance.
- Required assurance domains.
- Minimum status for each claim.
- Dependency status.
- Capability grants.
- Target compatibility.
- Test and operational evidence.
- Mutation testing evidence where the profile requires it.
- Known vulnerabilities and exclusions.
- Rollback and recovery readiness where relevant.

Default V1 policy:
- Any mandatory `rejected` claim blocks promotion.
- Any mandatory `unknown` claim blocks promotion.
- Required static proofs must be `proven_static` or the exact policy-approved static-analysis status.
- Required runtime checks must be present and validated.
- Required tests must pass.
- Assumptions must be explicitly accepted by policy.
- Stale or unsigned evidence blocks promotion.

The policy engine MUST fail closed: a missing, stale, unsigned, unresolvable or unknown
input, an unrecognized `assurance_profile` or `target_profile`, an unknown `rule_id` and a
rule that cannot be evaluated all evaluate to `block`; no permissive default applies. A
profile MAY add rules to the default policy; a profile or policy MUST NOT waive or weaken a
blocking default rule. The policy engine MUST emit a machine-readable decision and a
human-readable explanation. The explanation is a translator projection, not the decision
authority; a translator MUST NOT alter a decision, a policy or a per-rule outcome.

Decision D-07 (record [DR-ASR-D07](../../docs/decisions/DR-ASR-D07.md)) fixes the three
graded promotion profiles. Decision D-08 (record
[DR-ASR-D08](../../docs/decisions/DR-ASR-D08.md)) fixes the policy schema, the
decision-record schema, the append-only audit store and the signing rules.

### 17.1 Policy schema and decision record

The promotion policy and the decision record are one versioned JSON schema family (D-08).
Each schema carries `schema_version` and `canonicalization_version`; the `policy_version`
of a policy is separate from `schema_version`. Schemas are closed-world: an unknown field is
rejected. Records are serialized as canonical JSON by the canonicalization profile fixed by
decision D-19 (I-JSON subset, deterministic property order, duplicate keys rejected). Every
hash is recorded as the `{canonicalization_version, hash_algorithm, digest}` record of
[THEMIS-ARCH-LANG-001 §7.2] and is computed over canonical bytes only; the signing and
hashing input of a decision record is the canonical bytes of the record with its
`signatures` field removed, and timestamps stay outside the content hash.

A promotion policy MUST be a versioned machine-readable policy record containing at least:
`policy_id`, `policy_version`, `schema_version`, `canonicalization_version`,
`assurance_profile` (one of `development`, `staging`, `production`), `target_profile`,
for each required obligation the `minimum_status` and `domain`, accepted `assumption_ids`,
runtime-check and test requirements, the `mutation_thresholds` map declared per profile and
keyed by mutation target class (verifier rules, TCTL validator rules, translator
claim-mapping rules, and application code only when a policy declares it) where the
profile requires it, the required provenance level, the TCB manifest requirement, the
independent reviewer requirement, vulnerability source and exclusions, and stable
`rule_id` values. A `rule_id` is never reused for a different rule. A verifier-rule,
TCTL-validator or claim-mapping threshold MUST be strictly higher than any declared
application-code threshold; a missing staging or production threshold for a mutation-gated
class, or a threshold without its `threshold_reference`, fails closed (decision D-15,
record [DR-ASR-D15](../../docs/decisions/DR-ASR-D15.md); the threshold policy is in §15
and §17.2).

Each promotion decision MUST emit one decision record containing: `decision_id`, `policy_id`,
`policy_version`, the subject revision (`subject_revision`), `tir_hash`, artifact hashes
(`artifact_hashes`), the `assurance_package_hash`, per-rule outcomes (`rule_id`, `outcome`,
`input_references`), the overall `decision` (`allow` or `block`), the timestamp, the
`explanation_reference`, the independent reviewer reference where the profile requires one,
and the `signatures` block. A per-rule `outcome` is one of `satisfied`, `violated`,
`unknown` or `not_applicable`; `not_applicable` requires a resolved applicability rule id
and `registry_version` under §4.1 and §4.2 and is otherwise `unknown`. A rule that cannot
be evaluated is `unknown`. A
decision with any mandatory rule not satisfied MUST be `block`; `allow` requires every
mandatory rule to be `satisfied`.

**Append-only audit records.** Every decision record MUST be written to an append-only audit
store keyed by `decision_id` before promotion proceeds; a promotion without a durable
decision record is blocked. An audit record and its decision record MUST NOT be modified or
deleted once written; a correction is a new record that names the superseded `decision_id`
and carries its own `decision_id`. The store is owned by the promotion gate and kept outside
the compiler and the translator; the assurance package (§8.1) references the decision record
by hash.

**Signing.** Policies and decision records MUST be signed with TUF-style role-separated
threshold keys: the policy role and the decision-record role use separate keys with an
explicit threshold of keys per role, and the root role that names and rotates those keys is
offline. Each `signatures` entry names the role, key id, algorithm and the signature over the
canonical bytes. An unsigned or under-threshold policy or decision record blocks promotion.
Online keys MUST NOT be used for a role whose artifacts clients trust for installation.
Sigstore keyless signing is not used in V1; it may be adopted only after a transparency-log
or OIDC dependency is accepted and listed as a TCB member (§11) or an assumption record
(§12). Signing keys, verification keys and the offline root are recorded in the TCB manifest
or as assumption records under §11 and §12.

**Fail-closed and independent.** The policy engine MUST be fail-closed as stated in §17; it
MUST reject an unrecognized profile name rather than falling back to a permissive default,
and it MUST NOT accept a translator report as assurance evidence or as promotion
authorization.

### 17.2 Graded promotion profiles

Decision D-07 (record [DR-ASR-D07](../../docs/decisions/DR-ASR-D07.md)) fixes three graded
profiles named `development`, `staging` and `production`; a policy MUST name exactly one of
the three as its `assurance_profile`. The former single `default` profile is withdrawn: the
policy engine MUST reject `default` and any name outside the three. The profile names are
internal promotion-rigor grades and import no level of DO-178C, IEC 61508 or ISO 26262; a
policy MUST NOT use design assurance, integrity or safety level names from those standards
and MUST NOT claim compliance with them. The profile rule set is capped at the rules needed
for fail-closed promotion; a policy adds a rule only with its rationale recorded in the
policy record.

| Requirement | development | staging | production |
|---|---|---|---|
| §5.1 mandatory static checks | required | required | required |
| Tests (§15) | required | required | required |
| Source and artifact provenance | L1 provenance record | signed provenance record (L2) | hardened provenance (L3 target) |
| Independent verifier (§5.2, D-03) | not required | required | required |
| Mutation threshold | not required | required, declared per domain in the policy | required, declared per domain in the policy |
| Application-code mutation threshold | not required | not required; if declared, strictly lower than verifier-rule, TCTL-validator and claim-mapping thresholds | same as staging |
| Accepted assumptions (§12) | not required | not required | required; every assumption in scope accepted with owner, scope, review trigger or expiry |
| TCB manifest (§11) | not required | not required | required; manifest hash bound into the assurance package; every non-base entry validated or explicitly accepted |
| Independent reviewer | not required | not required | required; one human reviewer distinct from the author of the change |

- **Development.** The default policy plus the §5.1 static checks, the required tests and an
  L1 provenance record (provenance exists and is recorded; it is not authenticity evidence).
- **Staging.** All development requirements plus evidence from the independent verifier for
  the declared obligation set, the required tests, mutation thresholds declared per
  profile and per domain in the policy for the V1 target classes (verifier rules, TCTL
  validator rules and translator claim-mapping rules) and a signed L2 provenance record.
  The thresholds are fixed by decision D-15 (record
  [DR-ASR-D15](../../docs/decisions/DR-ASR-D15.md)): each value is calibrated from the V1
  mutation campaign with a declared operator set and equivalent-mutant policy, carries a
  `threshold_reference`, and is strictly higher than any application-code threshold; a
  staging policy with no declared threshold for a gated domain fails closed, and a V1
  policy MUST NOT require whole-codebase mutation.
- **Production.** All staging requirements plus every assumption in scope accepted under
  §12, a TCB manifest under §11, a provenance level declared at the L3 target and one
  independent reviewer. L3 is a target: a provenance record below the declared level is
  listed as a declared gap with its justification and carries the independent reviewer's
  acceptance. No third-party assessor is required in V1; production independence is capped
  at the independent verifier and one human reviewer distinct from the author. The reviewer
  does not produce the evidence and MUST NOT be the author of the change.
- **No inheritance of trust.** Staging and production inherit the requirement columns above;
  no profile inherits an unaccepted TCB entry, an unaccepted assumption or an unlisted
  provenance gap from a lower profile.

## 18. Incremental verification and invalidation

A source change MUST invalidate affected claims according to the semantic dependency graph.

Incremental verification MAY reuse evidence only when:
- Relevant semantic inputs are unchanged.
- Verifier version and ruleset are compatible.
- Dependencies remain valid.
- Evidence scope includes the changed program region.
- No invalidation trigger has occurred.

The system MUST prefer recomputation over unsafe evidence reuse.

Invalidation triggers MUST be named on the claim (`invalidation_triggers`, §7) and MUST at
minimum include source revision change, TIR hash change, verifier version or ruleset
change, evidence invalidation and assumption withdrawal.

## 19. Security and adversarial requirements

The assurance system MUST treat source, TIR, dependencies, tests, metadata and translator
inputs as untrusted.

Required defenses:
- Bounded decoding and resource limits.
- Verifier fuzzing.
- Canonical serialization checks.
- Signature and hash validation.
- Dependency provenance checks.
- Protection against claim/evidence substitution.
- Protection against stale-report reuse.
- Isolation for untrusted plugins and extensions.
- Audit logs for policy and promotion decisions.

A compromised translator MUST NOT be able to alter assurance status or authorize
deployment.

## 20. Conformance and acceptance

A conforming V1 assurance implementation MUST demonstrate:
1. Independent TIR validation — check: bounded-decoding fuzz of TIR; negative test where
   compiler-emitted malformed TIR is rejected without trusting the compiler.
2. Static-first enforcement — check: negative test removing a mandatory static check in
   favour of a runtime check is rejected; mutation test of verifier rules.
3. Rejection of invalid ownership, lifetime, effect and capability cases in the supported
   subset — check: negative corpus with one fixture per case class and recorded verdicts.
4. Explicit runtime-check records — check: schema validation of runtime-check records;
   negative test where the optimizer removes a required check fails the suite.
5. Distinct statuses for proof, static analysis, runtime check, test, assumption and
   unknown — check: one fixture per status (all eight) with `status_basis` validated, a
   negative test that a report collapsing statuses into one pass flag is rejected, and a
   negative `not_applicable` claim with a missing or unresolvable `rule_id` or
   `registry_version` fails closed to `unknown` (D-14, §4.2).
6. Revision-bound evidence — check: negative test where source changes without a revision
   change mark evidence stale; hash mismatch fails validation.
7. Evidence dependency and invalidation — check: cycle-rejection test for the evidence
   graph; test that invalidating one input marks all transitive dependents stale and
   revokes dependent promotion decisions.
8. TCB and assumption reporting — check: schema validation of the TCB manifest (component,
   version, hash, role, justification) and assumption records (owner, scope, expiry or
   review trigger); negative test where a claim implies external verification without
   evidence is rejected.
9. Fail-closed promotion policy — check: truth-table tests over the §17 default rules;
   negative test for each blocking condition (rejected, unknown, insufficient status,
   missing runtime check, failing test, unaccepted assumption, stale or unsigned
   evidence, unknown profile). The three graded profiles of §17.2 and the per-rule outcomes of §17.1 are exercised by the policy-engine contract tests and the negative policy matrix.
10. Translator isolation from verification authority — check: negative test that a
    translator cannot alter status, evidence, policy or promotion decision.
11. Positive, negative, fuzz and mutation test suites — check: presence of each suite and
    published metrics (fuzz corpus and duration, mutation score and killed mutants). In V1
    the mutation suite covers only the verifier rules, TCTL validator rules and translator
    claim-mapping rules (D-15, §15); whole-codebase mutation is deferred; every mutation
    evidence record declares its operator set and equivalent-mutant policy and is
    `tested` evidence only.
12. Reproducible assurance package generation — check: two builds from identical inputs
    produce equal package hashes and equal canonical manifest bytes.

The implementation MUST publish unsupported domains and known limitations. It MUST NOT
claim universal verification.

## 21. Open items and proposed changes

The following items are either not fixed by this version or are changes proposed during
design review that would alter a draft decision. They are recorded here rather than
silently applied; each references the owning document where a decision is required.

- O-1: Canonical TIR serialization format and hash algorithm. Claims and evidence bind to
  a `tir_hash` (§7, §8.1); the concrete format and algorithm are defined by
  `[THEMIS-ARCH-LANG-001 §7]` and are currently OPEN. Owner: Architecture.
- O-2: Verifier independent scope (full re-typecheck/ownership check versus structural validation plus declared obligations). §5.2 requires the split to be declared, not fixed. **Closed by decision D-03 (record [DR-ASR-D03](../../docs/decisions/DR-ASR-D03.md)); the closed V1 verifier obligation set is recorded in §5.2.** Owner: Assurance/Architecture.
- O-3: Memory model, atomic ordering set and verified concurrency subset for V1. §13
  requires declaration; the choice is OPEN. Owner: Language Design/Architecture.
- O-4: Exact TCB composition per assurance profile (`[THEMIS-INDEX-001 §7]`); §11 fixed
  manifest format only before closure. **Closed by decision D-06 (record
  [DR-ASR-D06](../../docs/decisions/DR-ASR-D06.md)); the per-profile TCB composition,
  runtime-evolution components, assumption records and the compiler-not-authoritative
  rule are recorded in §11.** Owner: Assurance.
- O-5: Detailed promotion profiles for development, staging and production
  (`[THEMIS-INDEX-001 §7]`). **Closed by decision D-07 (record [DR-ASR-D07](../../docs/decisions/DR-ASR-D07.md)); §17.2 records the three graded profiles, the independence cap and the rule that no DO-178C, IEC 61508 or ISO 26262 level is imported.** Owner: Assurance.
- O-6: Promotion policy serialization format and policy language (§17.1). **Closed by decision D-08 (record [DR-ASR-D08](../../docs/decisions/DR-ASR-D08.md)); §17.1 records the versioned canonical JSON schema family, the decision-record fields and per-rule outcomes, the append-only audit keyed by `decision_id`, role-separated threshold signing with an offline root and the Sigstore condition.** Owner: Assurance.
- O-7: Definition of the V1 supported subset. §5.1, §20 and profile scope refer to the
  supported subset; its enumeration is not defined here. Owner: Language Design.
- O-8: Mutation-score pass threshold (§8, §15, §20 item 11). **Closed by decision D-15
  (record [DR-ASR-D15](../../docs/decisions/DR-ASR-D15.md)); §8, §15, §17.1 and §17.2
  record the per-profile and per-domain thresholds calibrated from the V1 mutation
  campaign, the operator-set and equivalent-mutant-policy evidence fields, the
  `tested`-only rule and the V1 mutation scope of verifier rules, TCTL validator rules
  and translator claim-mapping rules.** Owner: Assurance/QA.
- O-9: Definition of error-path coverage for domain 9 (§6). **Closed by decision D-16
  (record [DR-ASR-D16](../../docs/decisions/DR-ASR-D16.md)); §6 records the countable
  TIR path-ID universe, the covered and uncovered path-ID lists and the mandatory
  cancellation and cleanup coverage.** Owner: Language Design.
- O-10: Whether a declared preservation mechanism (translation validation or differential
  execution) is mandatory for critical compiler passes in V1; the prior baseline was
  SHOULD in §10. **Closed by decision D-05 (record
  [DR-ARCH-D05](../../docs/decisions/DR-ARCH-D05.md)); §10, §11 and
  [THEMIS-ARCH-LANG-001 §6.3] record the per-pass preservation contract.**
  Owner: Architecture/Assurance.
- O-11: Definition of rule IDs for `not_applicable` applicability rules and the registry
  that issues them (§4.1). **Closed by decision D-14 (record
  [DR-ASR-D14](../../docs/decisions/DR-ASR-D14.md)); §4.2 records the versioned
  applicability-rule registry with stable `NA-<domain>-<nnn>` IDs, its entry fields,
  claim binding of `rule_id` and `registry_version`, validation and versioning rules and
  the fail-closed mapping to `unknown`.** Owner: Assurance.
- O-12: Authoritative single definition of the eight statuses in other documents; §4
  declares this section authoritative and requires citation or verbatim quotation, but
  `[THEMIS-INDEX-001 §4]` alignment is a cross-document change. Owner: Documentation Index.

## 22. Revision history

This specification carries no revision-history table before version 0.2.0; the earlier version history is recorded in the [Documentation Index §11](../documentation-index.md) and the [CHANGELOG](../../CHANGELOG.md). The 0.2.0 row records the release-set alignment and the closure evidence.

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.2.0 | 1 January 2027 | MINOR: release-set milestone — the consolidated V1.1/V1.2 closure release set (all fifteen gates GATE-01 to GATE-15 `Passed` at revision `4632291`, GATE-15 with declared limitations); version header aligned to 0.2.0; no assurance rule, status, obligation id or acceptance item changed. The closure evidence moves the verifier to ruleset `themis-verify.obligations.v3` 0.2.0, records the E14 mutation campaign at revision 3 of [DR-ASR-D15](../../docs/decisions/DR-ASR-D15.md) (129 mutants generated, 118 killed, 11 survived, 0 equivalent; thresholds unchanged; application-code mutation out of scope for V1) and records 35 of 35 evidence cases. | THEMIS-ASSURANCE-SPEC-001 |
| 0.2.1 | 1 January 2027 | PATCH (compatible): release-set alignment for the WP-32 pass-3 verifier closure release set; version header aligned to 0.2.1; no assurance rule, status, obligation id or acceptance item changed. The verifier pass-3 record has V1-in-scope unknown count 0 with remaining unknowns classified out-of-subset or out-of-fragment; GATE-11 is re-recorded at revision `531b349` with 12 of 12 items unchanged after the E14 campaign re-run (counts, survivors, scores and thresholds unchanged; report SHA-256 `be2351709846cb0a31216b0fc8291d7ff61c3110bd75316116dee54fb3cf580d`); the assurance suite records 35 of 35 cases. | THEMIS-ASSURANCE-SPEC-001 |
| 0.3.0 | 1 January 2027 | MINOR (release-set milestone): post-V1 expansion release set; version header aligned to 0.3.0; no assurance rule, status, obligation id or acceptance item changed. The E14 mutation campaign is re-run cleanly at measured revision `5e0b7e6370dbee59295868286e095ae80abc1324` after the 11 survivors are closed by strengthened tests (129 generated, 129 killed, 0 survived, 0 equivalent; report SHA-256 `06b0ae4d05659bd0f90dcf2e0810bd5936a74e820016df77e50d1fa76eea4eaa`; durations 126636 / 86095 / 58320 ms, total 271069 ms) and the pins are re-anchored in [DR-ASR-D15](../../docs/decisions/DR-ASR-D15.md) revision 3; post-V1 evidence retains `tested` strength only; the assurance suite records 35 of 35 cases. | THEMIS-ASSURANCE-SPEC-001 |
| 0.4.0 | 2 January 2027 | MINOR (release-set milestone): 0.4.0 working release set; version header aligned to 0.4.0; no assurance rule, status, obligation id or acceptance item changed. The 0.4.0 release set records native resource R1/R2 evidence, the non-normative performance baseline and the self-contained audit toolkit as test/tooling evidence; the E14 mutation campaign re-anchor for 0.4.0 is pending final verification and the 0.3.0 pins remain the recorded campaign history. | THEMIS-ASSURANCE-SPEC-001 |
| 0.5.0 | 2 January 2027 | MINOR (release-set milestone): final release set 0.5.0; version header aligned to 0.5.0; no assurance rule, status, obligation id or acceptance item changed. Records the clean E14 V1 mutation campaign at measured revision `a6a24bf270d839ad80de9378d43d921295f30437` (129 generated, 129 killed, 0 survived, 0 equivalent; 125 of 125 declared rules; report SHA-256 `f8dbebd3ae4394ba7a71b22280dc3e113b6c8bcb17a0a648907d28051e6d0fd6`; durations 132592 / 85432 / 57814 ms, total 275856 ms), [DR-ASR-D15](../../docs/decisions/DR-ASR-D15.md) revision 3 re-anchored, and [THEMIS-POLICY-001](../policy/themis-promotion-policy.md) 0.0.6 with release-set pin 0.5.0 candidate; TCB manifests refreshed for the LLVM driver source digest `0eac7bc46b774db9d1c0aa4bed838de1c2be47778ed19743720a443dc808d8ef`. The 0.4.0 and 0.3.0 campaign pins remain historical. | THEMIS-ASSURANCE-SPEC-001 |
| 0.6.0 | 2 January 2027 | MINOR (release-set milestone): final release set 0.6.0; version header aligned to 0.6.0; no assurance rule, status, obligation id or acceptance item changed. Records the clean E14 V1 mutation campaign at measured revision `a46ea4c0f6ad4a18e07e9bb798ae4c73982f1461` (report commit `ab1bddb`; 129 generated, 129 killed, 0 survived, 0 equivalent; 125 of 125 declared rules; report SHA-256 `a75449db13db5ef8418ecc114fc7a06ff3157e538d10089b12bd73d67fd5e71a`; durations 156538 / 92894 / 61758 ms, total 311207 ms), re-anchoring [DR-ASR-D15](../../docs/decisions/DR-ASR-D15.md) revision 3, and [THEMIS-POLICY-001](../policy/themis-promotion-policy.md) 0.0.6 with release-set pin 0.6.0 candidate. TCB manifest scope: the three design manifests (`docs/design/tcb-manifest.{development,staging,production}.json`) carry both refreshed digests — `TCB-LLVM-LOWER`/`TCB-LLVM-PASSES` `3a0b711896e5acb5a4abd3cb54d7859ea85ca514f976863c35ee11fc156b0de0` and `TCB-TIR-OPT` `e3dd3eaae3d8474ba170a4ce90281c140319c7936bbe178d821069bf3b5e66fc` (8 non-recursive files); `spec/preservation/tcb-manifest.development.json` carries the refreshed LLVM digest but keeps `TCB-TIR-OPT` pending/uncovered with no digest, and the spec seed staging/production manifests omit the bound entries; preservation records 22/22 and native 147/147. | THEMIS-ASSURANCE-SPEC-001 |
| 0.7.0 | 2 January 2027 | MINOR (release-set milestone): final release set 0.7.0; version header aligned to 0.7.0; no assurance rule, status, obligation id or acceptance item changed. Records the clean E14 V1 mutation campaign at measured revision `20decc6` (report commit `1c86268`; 129 generated, 129 killed, 0 survived, 0 equivalent; 125/125 declared rules; 278008 ms: verifier 109994, TCTL 99783, claim mapping 68199; report SHA-256 `9c3769698672474f5a7e0d36e9e1b36087550af0e3f1e48da37ff078f0102256`), re-anchoring [DR-ASR-D15](../../docs/decisions/DR-ASR-D15.md) revision 3, and [THEMIS-POLICY-001](../policy/themis-promotion-policy.md) 0.0.6. TCB manifest scope: the three design manifests (`docs/design/tcb-manifest.{development,staging,production}.json`) carry both refreshed digests — `TCB-LLVM-LOWER`/`TCB-LLVM-PASSES` `43d86024adc1f8bcbcfe169ea01e83de92507d746a806727ccf989b7ce6fcc38` and `TCB-TIR-OPT` `e3dd3eaae3d8474ba170a4ce90281c140319c7936bbe178d821069bf3b5e66fc` (8 non-recursive files); `spec/preservation/tcb-manifest.development.json` carries the refreshed LLVM digest but keeps `TCB-TIR-OPT` pending/uncovered with no digest, and the spec seed staging/production manifests omit the bound entries; preservation records 22/22 and native 147/147 (65 executable pins refreshed at `654a271`; non-executable hashes unchanged); the independent 0.6.0 audit addendum remains recorded in section 12 of post-v1-audit and the independent 0.7.0 audit addendum is pending reviewer at this commit. | THEMIS-ASSURANCE-SPEC-001 |
| 0.8.0 | 2 January 2027 | MINOR (release-set milestone, experimental candidate): final candidate/experimental release set 0.8.0; version header aligned to 0.8.0; no assurance rule, status, obligation id or acceptance item changed. Records the Option A C1 subset compiler candidate at S28 with `release_evidence=false`, R7 external/third-party sign-off and R8 clean-VM/hidden-dependency closure pending; no new E14 mutation campaign or TCB refresh for 0.8.0 — the clean E14 campaign at measured revision `20decc6` (report commit `1c86268`; 129 generated, 129 killed, 0 survived, 0 equivalent; 125/125 declared rules; 278008 ms: verifier 109994, TCTL 99783, claim mapping 68199; report SHA-256 `9c3769698672474f5a7e0d36e9e1b36087550af0e3f1e48da37ff078f0102256`) and the unchanged TCB manifests (three design manifests carry both LLVM `43d86024...` and TIR-OPT `e3dd3eaa...`; spec seed development carries LLVM only and keeps TCB-TIR-OPT pending/uncovered; seed staging/production omit bound entries) remain the v0.7.0 historical record; no full conformance/cargo/mutation rerun at 0.8.0; the independent 0.8.0 audit addendum is pending reviewer at this commit. | THEMIS-ASSURANCE-SPEC-001 |
| 0.9.0 | 2 January 2027 | MINOR (release-set milestone, experimental candidate): final candidate/experimental release set 0.9.0; version header aligned to 0.9.0; no assurance rule, status, obligation id or acceptance item changed. Records the Option A C1 subset compiler S31 candidate at source code `417d5665` (release baseline `20041874`) with `release_evidence=false`, Tier A0 PASS, 28 fixture stage runs and 59 clean-env checks, spec-conformant `u{HEX}` escapes, S29/S30 memory/scalability and wide mmap fallback, the runner memory metric and the static S32-S36 gap analysis as non-normative candidate evidence only; R7 external/third-party sign-off and R8 clean-VM/hidden-dependency closure remain pending; the independent 0.9.0 audit addendum is recorded in section 15 of [post-v1-audit.md](../../docs/design/post-v1-audit.md) (commit `1a071e8f`; audited release commit `20600254`; source code `417d5665`; release baseline `20041874`; experimental candidate; `release_evidence=false`; no blocking finding; limits declared); no pending audit addendum remains; no new E14 mutation campaign or TCB refresh for 0.9.0 — the clean E14 campaign at measured revision `20decc6` (report commit `1c86268`; 129 generated, 129 killed, 0 survived, 0 equivalent; 125/125 declared rules; 278008 ms; report SHA-256 `9c376969...`) remains historical and was not rerun for 0.8.0 or 0.9.0 after S28; TCB manifests unchanged; formatting residual declared; no full V1 self-hosted claim. | THEMIS-ASSURANCE-SPEC-001 |
| 0.10.0 | 2 January 2027 | MINOR (release-set milestone, experimental candidate): final candidate/experimental release set 0.10.0; version header aligned to 0.10.0; no assurance rule, status, obligation id or acceptance item changed. Records the Option A S38 rich compiler candidate (implementation `8536f7a4`; release baseline `d5637c46`; C0' 1,478,560 B; S 149,358 B; C1=C2=C3 4,767,744 B; rich source 406,185 B / 860 declarations; rich target 15,007,744 B; Patch A checker safety; recorded R6.7 source -> TIR 26,397,790 B `aea6d736...`; patched S38 source -> TIR 26,433,726 B `52484409...`; guarded chain 26.61 s; Tier A0 audits), S32-S37 substrate and runner host-memory preflight, and refreshed S38 selfhost records at `d5637c46` (447/447, 340/340, 16/16, typecheck 81/81, span 860 rows/149,416 B `d0d68caf...`, TIR 26,433,726 B `52484409...`, object 15,058,168 B `437bbb17...`; pre-Patch-A values history) as non-normative candidate evidence only; R7 external/third-party sign-off and R8 clean-VM/hidden-dependency closure remain pending; the independent 0.10.0 audit addendum is recorded in section 16 of [post-v1-audit.md](../../docs/design/post-v1-audit.md) (commit `e10c0373`; audited release commit `36cd247d`; S38 implementation `8536f7a4`; selfhost refresh `d5637c46`; experimental candidate; `release_evidence=false`; no blocking finding; limits declared); no pending audit addendum remains; TIR backend stage0/LLVM; rich compiler SB-0.1 + R1-R6.6; coverage.obligations Patch B not landed; no new E14 mutation campaign or TCB refresh for 0.10.0 — the clean E14 campaign at measured revision `20decc6` (report commit `1c86268`; 129 generated, 129 killed, 0 survived, 0 equivalent; 125/125 declared rules; 278008 ms; report SHA-256 `9c376969...`) remains historical and was not rerun for 0.8.0, 0.9.0 or 0.10.0 after S28; TCB manifests unchanged; formatting residual declared; no full V1 self-hosted claim. | THEMIS-ASSURANCE-SPEC-001 |
