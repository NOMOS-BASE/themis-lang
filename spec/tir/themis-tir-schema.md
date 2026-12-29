# Themis Intermediate Representation (TIR) Schema Companion Artifact

**Document ID:** THEMIS-TIR-SCHEMA-001  
**Version:** 0.0.1  
**Status:** Normative companion artifact to THEMIS-ARCH-LANG-001 §7.1, §7.2, §7.3  
**Date:** 29 December 2026  
**Owner:** Architecture Specification ([THEMIS-ARCH-LANG-001 §7.1](../architecture/themis-architecture-spec.md))  
**Schema version:** 0.0.1  
**Canonical form version:** 0.0.1

## 0. Authority and scope

This document is the versioned TIR schema companion normative artifact required by
[THEMIS-ARCH-LANG-001 §7.1](../architecture/themis-architecture-spec.md) and published
under `spec/tir/` by [DR-ARCH-D10](../../docs/decisions/DR-ARCH-D10.md). Canonical TIR is
a control-flow graph with typed SSA values and explicit regions and blocks, and it is
kept separate from every optimizer normal form
([DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md)).

The owning specification remains the single normative definition of the TIR schema and
its canonicalization; this artifact publishes the concrete v0.0.1 schema surface, the
canonical form, the hashed encoding, the hash input, the digest record and the golden
fixture corpus. If this artifact and the owning specification differ, the owning
specification wins.

Authority boundaries:

- [DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md) owns the canonical TIR shape, the
  deterministic CBOR hashed form, the hash-input field order, the digest record and the
  reserved generation and export fields.
- [DR-ARCH-D10](../../docs/decisions/DR-ARCH-D10.md) owns publication, the two version
  fields, immutability, bump rules and the mandatory hash re-baseline.
- [THEMIS-VERSION-001 §5](../compatibility/versioning-policy.md) owns the house bump
  rule applied to every versioned artifact.
- The Language Design Specification owns the language semantics that TIR must preserve
  ([THEMIS-LANG-LDS-001 §15](../language/themis-language-design-spec.md)).

Scope of v0.0.1. This version is the minimal core schema under additive evolution
(D-10). It defines three scalar types (`i64`, `bool`, `unit`), four instruction forms
(`const`, `let`, `binop`, `call`), four terminators (`return`, `br`, `cond_br`,
`unreachable`), explicit regions and blocks, a typed SSA value model with explicit
value identifiers, module identity with reserved generation ID and versioned export
table placeholders, provenance `source_revision`, and the closed analysis coverage
marker pair. It is **not** a parser, a compiler or a type checker, and it does **not**
claim full coverage of the V1 supported subset of O-14: every TIR entity or semantic
fact that v0.0.1 does not represent is an additive extension point under D-10, listed
in §1.9. v0.0.1 values carry no floating-point numbers, no byte strings, no references
or borrowing facts, no effects beyond the coverage marker, no claims and no platform ABI
facts.

Normative keywords MUST, MUST NOT, SHOULD, SHOULD NOT and MAY have the meanings defined
in [THEMIS-LANG-LDS-001 §0.1](../language/themis-language-design-spec.md). The schema
is ASCII-only and written in English.

## 1. Model

The model is the closed-world data model of schema v0.0.1. The JSON Schema in
[`themis-tir-schema.schema.json`](themis-tir-schema.schema.json) and the structural
validation in [`scripts/tir_ref.py`](../../scripts/tir_ref.py) enforce the same
constraints: every object rejects unknown fields.

### 1.1 Document envelope

| Field | Type | Rule |
|---|---|---|
| `tir_schema_version` | string | MUST be `"0.0.1"` in v0.0.1; an unsupported required version is rejected (TIR-21). |
| `canonical_form_version` | string | MUST be `"0.0.1"` in v0.0.1; see §4 for its independent bump rule. |
| `source_revision` | string | Non-empty shared source-revision identifier; the same identifier is used by the package manifest and lock record ([DR-ARCH-D09](../../docs/decisions/DR-ARCH-D09.md)). |
| `module` | object | One module, defined in §1.2. |

No timestamp, host path, locale-dependent formatting, random identifier or producer
local name may appear in a TIR document.

### 1.2 Module identity, generation ID and versioned export table

| Field | Type | Rule |
|---|---|---|
| `module_id` | string | Stable module identifier, non-empty. |
| `generation_id` | string | Reserved generation ID placeholder from the first schema version (D-01, D-13); carried opaquely as a non-empty string in v0.0.1 so the reloadable-unit contract needs no later breaking change. |
| `export_table` | object | Versioned export table placeholder: `schema_version` MUST be `"0.0.1"`; `exports` is an array of entries `{symbol_id, export_name, signature}`. An export `symbol_id` MUST resolve to a function in the module and its `signature` MUST equal that function's `signature`; `export_name` values are unique. The table MAY be empty, as in non-exported fixtures. |
| `functions` | array | Non-empty array of functions, defined in §1.3. |

### 1.3 Functions

| Field | Type | Rule |
|---|---|---|
| `id` | string | Function identifier matching `^f[0-9]+$`, unique in the module. |
| `symbol_id` | string | Stable symbol identifier, non-empty, unique in the module. |
| `display_name` | string | Display name, non-empty. |
| `visibility` | string | Closed set: `public`, `private`. |
| `signature` | object | `{params, result}`; `params` is an array of type objects and `result` is a type object. |
| `arguments` | array | Entry typed SSA values `{id, type}`; value ids MUST match `^v[0-9]+$` and are unique in the function; argument types MUST equal `signature.params` in order. |
| `entry_block` | string | Block id of the entry block; MUST resolve within the function. |
| `regions` | array | Non-empty array of regions, defined in §1.4. |
| `coverage` | object | Coverage marker pair, defined in §1.7; MUST be present on every function. |

### 1.4 Regions and blocks

A region groups blocks and carries a coverage marker pair. Regions are explicit in
canonical TIR; region membership does not restrict CFG edges, so a branch may cross
from a `loop_body` region back to a `function_body` region. Nested regions are an
additive extension point under D-10.

| Field | Type | Rule |
|---|---|---|
| `id` | string | Region identifier matching `^r[0-9]+$`, unique in the function. |
| `kind` | string | Closed set: `function_body`, `loop_body`, `branch`, `scope`. |
| `blocks` | array | Array of blocks, defined below. Block ids match `^b[0-9]+$` and are unique across all regions of one function. |
| `coverage` | object | Coverage marker pair (§1.7); MUST be present on every region. |

A block is `{id, instructions, terminator}`. `instructions` is an array of instructions
in program order and `terminator` is exactly one terminator; every block MUST have
exactly one terminator (TIR-19).

### 1.5 Typed SSA values and instructions

v0.0.1 uses **explicit SSA value identifiers**. Every value is typed and defined
exactly once in its function: either as a function argument or as the `id` of an
instruction. A use site is the bare value id string, for example `"v2"`. There are no
phi nodes and no block parameters in v0.0.1; block parameters and merge facts at joins
are an additive extension point under D-10 and do not change existing value ids.

Types are objects `{"kind": "i64" | "bool" | "unit"}`. The table lists the closed set of
instructions. Instruction result type is the `type` field.

| `kind` | Fields | Typing rule |
|---|---|---|
| `const` | `id`, `type`, `value` | `type.kind` is `i64` (integer in `[-9223372036854775808, 9223372036854775807]`), `bool` (`true` or `false`), or `unit` (`null`). Floating-point values are not part of v0.0.1 and are rejected. |
| `let` | `id`, `name`, `type`, `value` | `value` resolves to a defined value id; `type` equals that value's type; `name` matches `^[A-Za-z_][A-Za-z0-9_]*$`. A `let` binds a typed SSA value to a local display name; the SSA identity stays the `id`. |
| `binop` | `id`, `op`, `operands`, `type` | `operands` holds exactly two value ids of type `i64`. `add`, `sub` and `mul` yield `i64`; `eq` and `lt` yield `bool`. No other operator is in the closed set. |
| `call` | `id`, `callee`, `arguments`, `type` | `callee` is a function id resolved in the same module; `arguments` is an array of value ids whose count and types equal the callee `signature.params`; `type` equals the callee `signature.result`. External calls are an additive extension point under D-10. |

### 1.6 Terminators

| `kind` | Fields | Rule |
|---|---|---|
| `return` | `value` | `value` resolves and its type equals the function `signature.result`. |
| `br` | `target` | `target` resolves to a block id of the same function. |
| `cond_br` | `cond`, `then_block`, `else_block` | `cond` resolves to a value of type `bool`; both target blocks resolve in the same function. |
| `unreachable` | none | Marks unreachable termination of control flow. |

### 1.7 Analysis coverage markers

Every function and every region carries `coverage`: `{effects, capabilities}`. Each
value is from the closed set `absent`, `present`, `incomplete`. A missing marker is
rejected and is never defaulted to `absent` (TIR-20): `absent` states that the analysis
ran and found nothing, while `incomplete` states that the analysis did not cover the
entity. The vocabulary is fixed for v0.0.1; new marker values are an additive extension
point under D-10 that is not used by any previous valid TIR.

### 1.8 Canonical identifier discipline

Value ids, block ids, region ids and function ids are explicit decimal sequences
(`v0`, `v1`, ...; `b0`, ...; `r0`, ...; `f0`, ...). General dominance, def-use
ordering checks and deterministic id assignment from a source program belong to the
compiler and the verifier; the schema-aware validate operation of
[THEMIS-ARCH-LANG-001 §5.1](../architecture/themis-architecture-spec.md) accepts only
canonical TIR. Fixtures in §5 carry their ids directly.

### 1.9 Entity coverage matrix, not full O-14 coverage

The entity labels `TIR-01` to `TIR-16` follow the TIR schema draft
([`docs/design/tir-schema-draft.md`](../../docs/design/tir-schema-draft.md)); the draft
is design input only.

| Entity | v0.0.1 status | Notes |
|---|---|---|
| TIR-01 module and symbol identity | Partial | `module_id`, `symbol_id`, `display_name`, `visibility`; declaration sites and resolved external references are additive under D-10. |
| TIR-02 types and generic instances | Partial | Concrete `i64`, `bool`, `unit` only; generic instances and type facts are additive under D-10. |
| TIR-03 control-flow graph | Core | Blocks, terminators, explicit regions, call and return edges; unwind edges and dominance facts are additive under D-10. |
| TIR-04 data-flow relationships | Core subset | Typed SSA ids and definition-use by id; block parameters, merge facts and memory-state dependencies are additive under D-10. |
| TIR-05 ownership and borrowing | Not represented | Additive extension point under D-10. |
| TIR-06 lifetimes and regions | Not represented | Explicit `regions` are CFG block groups in v0.0.1, not ownership regions; allocator facts are an additive extension point under D-10. |
| TIR-07 effects and capabilities | Placeholder only | Coverage markers only; effect sets, capability values and grants are additive under D-10. |
| TIR-08 contracts and invariants | Not represented | Additive extension point under D-10. |
| TIR-09 error and termination paths | Partial | `return` and `unreachable` only; `Result` and `Option` propagation and path ids are additive under D-10. |
| TIR-10 concurrency and synchronization | Not represented | Additive extension point under D-10. |
| TIR-11 resource acquisition and release | Not represented | Additive extension point under D-10. |
| TIR-12 source maps and provenance | Partial | `source_revision` only; source-span tables and origin chains are additive under D-10. |
| TIR-13 build and dependency provenance | Partial | `source_revision`, `generation_id` and `export_table` placeholders; compiler identity and lock hashes are additive under D-10. |
| TIR-14 verification claims and evidence references | Not represented | Reference fields are additive under D-10. |
| TIR-15 platform and ABI assumptions | Not represented | Additive extension point under D-10. |
| TIR-16 analysis coverage markers | Core | Required marker pair on every function and region (§1.7). |

## 2. Canonical JSON review projection

Canonical JSON under [RFC 8785 (JCS)](https://www.rfc-editor.org/rfc/rfc8785) is the
**review projection** of canonical TIR (D-01). It is never hashed and never accepted as
canonical TIR. The review projection serializes the model of §1 directly:

- Object keys are sorted by UTF-16 code units of the key string; arrays keep their
  model order (which is fixed by the model, not by discovery order).
- Strings use JCS escaping: short escapes for control characters, `\u00xx` with
  lowercase hex for the remaining control characters, literal UTF-8 for all other
  characters, no lone surrogates.
- Numbers: v0.0.1 has integers only. Integers serialize as plain decimal digits. A
  floating-point number or a non-finite literal is rejected; there is no `1.0` or
  exponent form in a TIR projection.
- No insignificant whitespace. A projection file MUST consist of the exact JCS bytes
  of the document with no trailing bytes; the schema-aware validate operation rejects a
  non-canonical projection (TIR-18) rather than normalizing it.

The closed-world JSON Schema for this projection is
[`spec/tir/themis-tir-schema.schema.json`](themis-tir-schema.schema.json) (JSON Schema
draft 2020-12, `$id` `urn:themis:tir-schema:0.0.1`, `additionalProperties: false` at
every object). Structural rules that JSON Schema cannot express (unique ids, reference
resolution, type agreement, canonical bytes) are stated in §1 and enforced by
[`scripts/tir_ref.py`](../../scripts/tir_ref.py).

## 3. Deterministic CBOR hashed form and `tir_hash`

### 3.1 Encoding

The hashed form of canonical TIR is deterministic CBOR: the core deterministic encoding
of [RFC 8949 §4.2.1](https://www.rfc-editor.org/rfc/rfc8949). The encoder MUST use
preferred serialization (shortest integer and length forms), definite lengths only,
no indefinite-length items, and map keys sorted in bytewise lexicographic order of
their deterministic encodings. A decoder MUST reject a non-preferred form, an
indefinite-length item, an unsorted or duplicate map key, a tag, or a floating-point
item (TIR-CBOR-01).

### 3.2 Mapping from the review projection to the CBOR data model

The CBOR data model is exactly the JSON projection data model of §1: JSON objects
become CBOR maps keyed by text strings, JSON arrays become CBOR arrays, JSON strings
become CBOR text strings, JSON integers become CBOR integers (major type 0 or 1),
JSON booleans become `true`/`false`, and JSON `null` becomes `null`. Byte strings and
tags are not produced in v0.0.1. The CBOR bytes are a function of the semantic TIR
value only; the JSON formatting of a projection never reaches the hashed form.

### 3.3 Hash input formula

The `tir_hash` input is the byte concatenation, in this fixed order, of
[DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md):

```text
domain_separation_tag
|| length_prefix(tir_schema_version)
|| length_prefix(canonicalization_version)
|| length_prefix(source_revision)
|| canonical_cbor_bytes
```

Byte-exact definitions for v0.0.1:

- `domain_separation_tag`: the fixed 18-byte ASCII string `themis-tir-hash-v0`
  (hex `7468656d69732d7469722d686173682d7630`). It prevents substitution of this
  digest with any other hash of the project.
- `length_prefix(s)`: `u32be(len(utf8(s))) || utf8(s)`, a four-byte big-endian
  unsigned byte length of the UTF-8 encoded string followed by the UTF-8 bytes.
- `tir_schema_version`: the `tir_schema_version` field of the document.
- `canonicalization_version`: the `canonical_form_version` field of the document. The
  hash input field name of D-01 and the `canonical_form_version` field of D-10 name the
  same version value.
- `source_revision`: the shared source-revision identifier of §1.1.
- `canonical_cbor_bytes`: the deterministic CBOR encoding of §3.1.

The digest is computed over this complete concatenation, not over the CBOR bytes alone
(TIR-HASH-01). Two documents that differ only in schema version, canonical form
version or source revision produce different inputs and never compare equal
(TIR-HASH-02).

### 3.4 Digest record

Every recorded `tir_hash` is the object
`{canonicalization_version, hash_algorithm, digest}` (keys in JCS order:
`canonicalization_version`, `digest`, `hash_algorithm`):

| Field | Rule |
|---|---|
| `canonicalization_version` | Equals the `canonical_form_version` used to hash; `"0.0.1"` for this publication. |
| `hash_algorithm` | Closed set: `sha-256` (default, FIPS 180-4) or `blake3` (allowed alternative). The selected algorithm is named in the record. |
| `digest` | Lowercase hexadecimal digest of the §3.3 hash input under `hash_algorithm`. SHA-256 digests are 64 lowercase hex characters. |

A bare digest with no version tuple, a record with an unknown `hash_algorithm`, or a
comparison across different version tuples MUST be rejected (TIR-23). The reference
tool in [`scripts/tir_ref.py`](../../scripts/tir_ref.py) implements `sha-256` and
recognizes `blake3` as an allowed algorithm name that it does not compute (standard
library only).

## 4. Version fields and bump rules

Two independent version fields follow
[DR-ARCH-D10](../../docs/decisions/DR-ARCH-D10.md) and
[THEMIS-VERSION-001 §5](../compatibility/versioning-policy.md):

- `schema_version` (carried in a TIR document as `tir_schema_version`) versions the
  schema surface. An **additive** change — a new optional field, a new entity, a new
  closed-set value that no previous valid TIR used — is a MINOR bump of
  `schema_version`.
- A **semantic** change — the meaning or guarantee of an existing field, rule or
  canonical byte changes — is a MAJOR-class change recorded as a MINOR bump under the
  `0.y.z` house rule, resetting PATCH to zero.
- `canonical_form_version` changes only with a canonical-form change and never silently
  with a `schema_version` bump. It is recorded as `canonicalization_version` in the
  digest record and participates in the hash input.
- A published canonical form is **immutable**: a correction is a new version, never an
  in-place edit.
- Every `schema_version` bump forces a hash **re-baseline**: every fixture digest in §5
  is recomputed under the new version tuple and recorded before publication. Hashes from
  different version tuples are never compared.
- A publication or bump carries golden fixtures, a compatibility record and a decision
  record. This publication of schema version 0.0.1 and canonical form version 0.0.1 is
  the first publication under DR-ARCH-D10.

Every schema point left open in v0.0.1 (listed in §1.9) is an additive extension under
D-10: adding it is a MINOR `schema_version` bump and leaves `canonical_form_version`
unchanged unless the canonical byte encoding itself changes.

## 5. Fixtures and expected hashes

Fixtures live under `spec/tir/fixtures/` and are canonical JSON review projection
files in the exact JCS bytes of §2 (no trailing newline). Each positive fixture has a
digest record under `tir_schema_version` `0.0.1`, `canonical_form_version` `0.0.1`,
`hash_algorithm` `sha-256` in
[`expected-tir-hashes.json`](fixtures/expected-tir-hashes.json). Source revisions in the
fixtures are synthetic strings of the form `fixture:tir-NN`.

| Fixture | Subject | `hash_algorithm` | `digest` |
|---|---|---|---|
| [`TIR-01.json`](fixtures/TIR-01.json) | hello with `let` and `binop`: `let x = arg + 1; return x` | `sha-256` | `0eefeebc6878bc849a2db970a8d31ab69254a1c7bfdd73ce67c0fd51d8ca2441` |
| [`TIR-02.json`](fixtures/TIR-02.json) | `if`/`else` as `cond_br` over two return blocks with booleans | `sha-256` | `82e878a9624b63c34d6d3656dce723734d00697e65fd7e8c519f1b3fadffff5b` |
| [`TIR-03.json`](fixtures/TIR-03.json) | `call` from a public function to a private callee with matching signature | `sha-256` | `2c653e8ef9b7a47b83574ddecbe02c3f756de259f76402680eff33038bbebd3a` |
| [`TIR-04.json`](fixtures/TIR-04.json) | block and region skeleton: two regions, `br`, `unreachable`, `unit` | `sha-256` | `1c5da04a4055c657edc8bb7614f6eb418150a8fb063810082474f04eb77ae7f5` |
| [`TIR-05.json`](fixtures/TIR-05.json) | module identity with versioned export table placeholder and `generation_id` | `sha-256` | `25d255977d89209694b6f15141336994635a22f5ad9b87b95015d45e067600a1` |
| [`TIR-06.json`](fixtures/TIR-06.json) | analysis coverage markers separating `absent`, `present` and `incomplete`; `bool` result | `sha-256` | `8a151a5aab0cbb7814d1a8457fdada367320fecb8f6642cfc59e616d696d64d5` |

The expected file is a canonical JCS document:

```json
{"canonicalization_version":"0.0.1","fixtures":{"TIR-01.json":{"canonicalization_version":"0.0.1","digest":"0eefeebc6878bc849a2db970a8d31ab69254a1c7bfdd73ce67c0fd51d8ca2441","hash_algorithm":"sha-256"}},"hash_algorithm":"sha-256","tir_schema_version":"0.0.1"}
```

The digest values in the table and in the expected file MUST be the exact output of
`scripts/tir_ref.py`; a fixture change is a schema change that requires the version and
re-baseline rules of §4.

## 6. Conformance and compatibility fixtures

Golden fixture matrix of v0.0.1:

- **Same-version round trip.** For every positive fixture, the reference tool decodes
  the canonical CBOR bytes, re-encodes them, and compares bytes; any difference fails
  (TIR-18, TIR-CBOR-01). The canonical JSON projection is checked byte-for-byte against
  the JCS encoding of the parsed document.
- **Hash stability.** For every positive fixture, the recomputed digest record equals
  the record in `expected-tir-hashes.json` under the same version tuple
  (TIR-HASH-01, TIR-HASH-02).
- **Negative fixtures.** Three negative fixtures MUST be rejected by the schema-aware
  validate operation and MUST NOT appear in the expected hash map:

| Fixture | Defect | Expected rejection |
|---|---|---|
| [`TIR-N01.json`](fixtures/TIR-N01.json) | Missing required `tir_schema_version` field | Structural rejection (TIR-21). |
| [`TIR-N02.json`](fixtures/TIR-N02.json) | Structurally valid document serialized with indentation and unsorted keys, not JCS | Canonical-form rejection (TIR-18); never silently normalized. |
| [`TIR-N03.json`](fixtures/TIR-N03.json) | Function without a `coverage` marker pair | Coverage marker presence rejection (TIR-20); never defaulted to `absent`. |

The fixture set exercises conformance test IDs `TIR-HASH-01`, `TIR-HASH-02`,
`TIR-CBOR-01`, `TIR-JCS-01`, `TIR-SCHEMA-01`, `TIR-21`, `TIR-18`, `TIR-20`, `TIR-23`
and `LOAD-01` (module ID, generation ID and versioned export table present in the first
schema version). Cross-version round trip and schema-version re-baseline checks
(`TIR-SCHEMA-02`) apply to the next schema version when it exists; no second schema
version exists at this publication.

Commands, run from the repository root:

```text
python3 scripts/tir_ref.py --self-test
python3 scripts/tir_ref.py verify-dir spec/tir/fixtures
python3 scripts/tir_ref.py hash spec/tir/fixtures/TIR-01.json
python3 scripts/tir_ref.py validate spec/tir/fixtures/TIR-N01.json
python3 scripts/check-docs.py
python3 scripts/check-docs.py --self-test
```

`verify-dir` exits 0 only when every positive fixture matches its expected digest
record and every negative fixture is rejected; otherwise it exits 1.

## 7. Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.0.1 | 29 December 2026 | Initial publication of the TIR schema companion artifact under DR-ARCH-D01 and DR-ARCH-D10: model, canonical JSON review projection, JSON Schema draft 2020-12, deterministic CBOR mapping, `tir_hash` input formula, digest record, bump rules, golden fixtures TIR-01 to TIR-06, negative fixtures TIR-N01 to TIR-N03 and the reference tool. | THEMIS-TIR-SCHEMA-001 |
