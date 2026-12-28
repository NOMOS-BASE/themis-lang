# TIR schema design draft

- **Document:** Themis Intermediate Representation (TIR) schema design draft
- **Status:** Draft design input — not normative; input to D-01 and D-08
- **Version:** 0.0.1-draft
- **Date:** 29 December 2026
- **Authority:** None. This draft does not modify, replace, or interpret any normative document.

## 1. Purpose and status

This document is a design input for the Themis Intermediate Representation (TIR) schema. It lists the semantic entities that TIR must represent, the two required projections, the properties that a canonical form must satisfy, the versioning and compatibility obligations, and the validation rules that a future schema artifact must enforce. It gives the project owner the material needed to close the TIR-related open decisions and gives the authors of the normative TIR schema artifact a starting checklist.

Read the status before using any statement in this document:

- This document is **not normative**. It does not add, remove, or change any requirement in [THEMIS-LANG-LDS-001], [THEMIS-ARCH-LANG-001], [THEMIS-ASSURANCE-SPEC-001], [THEMIS-TRANSLATION-SPEC-001], or [THEMIS-INDEX-001].
- The words MUST, SHOULD, and MAY used here describe properties that the future normative TIR schema artifact would have to satisfy. They are not requirements in effect.
- Decision D-01 (TIR canonical serialization format and hash algorithm) remains **OPEN**. Decision D-10 (publication and version-bump procedure for the TIR schema companion artifact, recorded as OD-08 in [THEMIS-ARCH-LANG-001 §23.1]) remains **OPEN**. Decisions D-05 (preservation mechanism and TCB composition) and D-08 (machine-readable promotion policy and decision record schema) remain **OPEN**. No statement here closes any of them.
- The single normative definition of the TIR schema is [THEMIS-ARCH-LANG-001 §7.1]. If this draft and a normative document differ, the normative document wins.
- No companion artifact exists yet under `spec/tir/`. The identifiers `TIR-01` through `TIR-24` in this draft are working labels for entities and rules, not reserved identifiers.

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
