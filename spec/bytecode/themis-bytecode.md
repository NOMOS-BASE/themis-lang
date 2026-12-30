# Themis VM Bytecode Container Specification, Part 1: Container and Section Framing

**Document ID:** THEMIS-BYTECODE-001  
**Version:** 0.0.1  
**Status:** Normative companion artifact to THEMIS-ARCH-LANG-001 §8.2, part 1 of 2  
**Date:** 30 December 2026  
**Owner:** Architecture Specification ([THEMIS-ARCH-LANG-001 §8.2](../architecture/themis-architecture-spec.md))  
**Decision record:** [DR-ARCH-D02](../../docs/decisions/DR-ARCH-D02.md)  
**Format version:** 0.0.1  
**Schema version:** 0.0.1

## 0. Authority and scope

This document is the versioned normative companion artifact for the Themis VM bytecode
format required by [THEMIS-ARCH-LANG-001 §8.2](../architecture/themis-architecture-spec.md)
and fixed by [DR-ARCH-D02](../../docs/decisions/DR-ARCH-D02.md). It is published under
`spec/bytecode/` as THEMIS-BYTECODE-001 and is owned independently of the native backend:
the VM and the native backend both consume canonical TIR
([THEMIS-ARCH-LANG-001 §7.1](../architecture/themis-architecture-spec.md)), and no
container field is shaped by the native backend (D-02, alternative A4).

This document has two parts. **Part 1**, published in this version 0.0.1, fixes the
container: the magic, the two version fields, the header, the length-delimited section
framing, the closed v0.0.1 section tag registry, the reject rules and their stable error
codes, the strippable debug section and the framing fixtures. **Part 2** fixes the typed
stack-based instruction set, the payload grammar of the `module`, `code` and `debug`
sections and the load-time typed validation; part 2 is **not published in this version**
and nothing in part 2 is fixed here (§8 lists the gaps explicitly).

The owning specification remains the single normative definition of the VM bytecode
format; this artifact publishes the concrete v0.0.1 container and its schema surface. If
this artifact and the owning specification differ, the owning specification wins.

Authority boundaries:

- [DR-ARCH-D02](../../docs/decisions/DR-ARCH-D02.md) owns the load-time validated,
  typed, structured-control-flow bytecode model, the versioned container with
  length-delimited sections, the reject rules for unknown required sections, duplicate
  required sections and malformed lengths, the strippable optional debug chunk, the
  generation identity carried by bytecode and the conformance test IDs `VM-DEC-01`,
  `VM-DEC-02`, `VM-SEC-01`, `VM-DBG-01` and `VM-GEN-01`.
- [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md) owns the generation identity, the
  two-generation model `current` and `old`, the reachability registry and the rule that
  loading a third generation while the old generation is still reachable fails closed
  with no purge-and-kill.
- [THEMIS-ARCH-LANG-001 §7.2](../architecture/themis-architecture-spec.md) owns the
  `tir_hash` tuple `{canonicalization_version, hash_algorithm, digest}`, the SHA-256
  default and the BLAKE3 alternative, and the rule that a bare digest is never accepted
  and hashes from different version tuples are never compared.
- [THEMIS-TIR-SCHEMA-001](../tir/themis-tir-schema.md) owns the TIR schema surface and
  the current value of `canonicalization_version` (`0.0.5` in the current publication);
  this artifact does not fix the accepted TIR canonicalization versions.
- [DR-ARCH-D10](../../docs/decisions/DR-ARCH-D10.md) and
  [THEMIS-VERSION-001 §5.1](../compatibility/versioning-policy.md) own the publication
  and bump classes that §4 of this document reuses. This artifact introduces no new
  decision number and no new version scheme.
- [THEMIS-DIAG-REG-001](../diagnostics/themis-diagnostics-registry.md) owns the source
  diagnostic code registry. The `BC-*` codes of §5 are load-time container codes owned
  by this artifact and are not added to that registry.
- [THEMIS-ASSURANCE-SPEC-001 §11](../assurance/themis-assurance-spec.md) owns the trust
  boundary that places the decoder and the load-time validator in the trusted computing
  base; this artifact states what the decoder rejects, not how its implementation is
  trusted.

The uppercase keywords MUST, MUST NOT, SHOULD, SHOULD NOT and MAY have the meanings
defined in [THEMIS-LANG-LDS-001 §0.1](../language/themis-language-design-spec.md). This
document is ASCII-only and written in English.

Scope of v0.0.1. This is the initial publication of part 1. It fixes the container magic,
`format_version` and `schema_version`, the header fields `module_id`, `generation_id`,
`tir_hash` and `provenance`, the length-delimited section framing (`tag`, `flags`,
`length`, payload), the closed section tag registry (tags `0x0001` `module`, `0x0002`
`code` and `0x0003` `debug`), the required, optional, duplicate and cardinality rules,
the malformed-length rejection, the optional strippable debug section, the `BC-*` error
code registry, the JSON framing projection `themis-bytecode.schema.json` and the framing
fixture set. It fixes no instruction, no opcode, no payload grammar and no validation
algorithm.

## 1. Container model

A container is a header followed by a cleared list of length-delimited sections. Every
container records the format version, the schema version and the identity of the module
generation it was produced from.

### 1.1 Top-level container fields

| Field | Type | Required | Rule |
|---|---|---|---|
| `magic` | string | REQUIRED | Constant `"THEMISVM"` (eight ASCII bytes). Any other value rejects the container (`BC-MAGIC`, R1). |
| `format_version` | string | REQUIRED | Format version the container requires; `"0.0.1"` in this publication (§4). A reader rejects a format version it does not implement (`BC-FORMAT-VERSION`, R2). |
| `schema_version` | string | REQUIRED | Schema version of the container header and section framing surface; `"0.0.1"` in this publication (§4). Any other value rejects the container (`BC-SCHEMA-VERSION`, R3). |
| `header` | object | REQUIRED | Container header, defined in §1.2. |
| `sections` | array | REQUIRED | One or more section entries in non-decreasing `tag` order; at least the required `module` section is present (§1.3, §1.4). |

No field other than these five is accepted at the top level. A container with an unknown
top-level field, a missing top-level field, or a section entry without one of its four
fields is rejected (`BC-SCHEMA-FIELD`, R4).

### 1.2 Header

| Field | Type | Required | Rule |
|---|---|---|---|
| `module_id` | string | REQUIRED | Stable module identifier, non-empty. MUST equal the `module_id` of the source TIR module the container was produced from ([THEMIS-TIR-SCHEMA-001 §1.2](../tir/themis-tir-schema.md)). A missing, empty or malformed value, or an unknown header field, rejects the container (`BC-HEADER-FIELD`, R5). |
| `generation_id` | string | REQUIRED | Opaque generation identifier of the module generation the container was produced from (D-02, [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md)). MUST equal the `generation_id` of the source TIR module. The concrete allocation format of a generation ID is owned by D-13 and the runtime and is **not** fixed by this version; any non-empty string is carried opaquely. A missing or empty value rejects the container (`BC-GEN-IDENTITY`, R7). |
| `tir_hash` | object | REQUIRED | The `tir_hash` tuple of the source canonical TIR ([THEMIS-ARCH-LANG-001 §7.2](../architecture/themis-architecture-spec.md)); exact shape in the table below. A bare digest, a missing tuple member or an unknown field rejects the container (`BC-TIR-HASH-TUPLE`, R6). |
| `provenance` | object | REQUIRED | `{compiler_version, toolchain_pin?}`. `compiler_version` is a non-empty string naming the compiler version that emitted the container. `toolchain_pin` is an optional non-empty string recorded when the producing compiler build pins its toolchain ([THEMIS-VERSION-001 §4](../compatibility/versioning-policy.md)). A missing `compiler_version`, an empty value, an unknown field or a malformed value rejects the container (`BC-HEADER-FIELD`, R5). Provenance is recorded for build reproducibility and carries no validation authority: a decoder MUST NOT accept a container on the strength of provenance. |

`tir_hash` is the digest record of [THEMIS-ARCH-LANG-001 §7.2](../architecture/themis-architecture-spec.md)
and [THEMIS-TIR-SCHEMA-001 §3.4](../tir/themis-tir-schema.md):

| Field | Rule |
|---|---|
| `canonicalization_version` | Version string `0.y.z` matching the TIR canonical form version under which the digest was computed; `"0.0.5"` in the current TIR publication. The accepted values are those of the TIR artifact, not those of this document. |
| `hash_algorithm` | Closed set: `sha-256` (default, FIPS 180-4) or `blake3` (allowed alternative). |
| `digest` | Lowercase hexadecimal digest of the canonical TIR hash input under `hash_algorithm`; 64 lowercase hexadecimal characters. |

A bare digest with no version tuple, a record with an unknown `hash_algorithm`, a record
with a missing or extra member, or a digest that is not 64 lowercase hexadecimal
characters MUST be rejected (`BC-TIR-HASH-TUPLE`, R6). A consumer MUST NOT compare
digests produced under different version tuples ([THEMIS-ARCH-LANG-001 §7.2](../architecture/themis-architecture-spec.md)).

The header carries the generation identity of the module generation the container was
produced from (D-02). That identity is the one the reachability registry uses to decide
code reclamation; a generation check precedes entry into a loaded module, and loading a
third generation while an older generation is still reachable fails closed with no
purge-and-kill ([DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md), `BC-GEN-THIRD-LOAD`,
R16, `VM-GEN-01`).

### 1.3 Section framing

Every section is length-delimited and is described by four fields:

| Field | Type | Rule |
|---|---|---|
| `tag` | integer | Unsigned 16-bit section tag (`0` to `65535`) from the v0.0.1 registry of §1.4. Tag `0x0000` is reserved and never valid (`BC-SECTION-TAG-RESERVED`, R8). |
| `flags` | integer | Unsigned 32-bit flag bitfield (§1.3.1). Reserved bits MUST be zero; the REQUIRED bit MUST agree with the registry for an assigned tag (`BC-SECTION-FLAGS`, R9). |
| `length` | integer | Unsigned 32-bit declared payload byte length. MUST equal the number of payload bytes present. A declared length that differs from the payload bytes present, including a section that extends past the end of the container (truncated container), rejects the container (`BC-SECTION-LENGTH`, R10). |
| payload | bytes | The payload byte sequence of exactly `length` bytes. In the JSON framing projection the payload is the string field `payload_hex`, lowercase hexadecimal with an even number of digits (§2). The payload grammar belongs to part 2, except for the strippable debug section fixed in §1.5. |

Framing rules:

- A reader MUST use `length` to skip a section it does not process and MUST NOT
  interpret the payload bytes of an unknown optional section (§3.3).
- Sections MUST appear in non-decreasing order of `tag`; a section whose tag is smaller
  than the tag of the section before it rejects the container (`BC-SECTION-ORDER`, R12).
- An assigned required tag MUST appear exactly once; an assigned optional tag MUST appear
  at most once (§1.4).
- Every section is framed independently: the payload of a section MUST NOT be required by
  the framing of a following section.

#### 1.3.1 `flags` bitfield

| Bit | Mask | Name | Meaning |
|---|---|---|---|
| 0 | `0x00000001` | REQUIRED | The producer requires the reader to understand this section. When set on an unassigned tag, the container MUST be rejected (`BC-SECTION-UNKNOWN-REQUIRED`, R11). On an assigned tag the bit MUST equal the registry value of §1.4: set for the required tag `0x0001`, clear for the optional tags `0x0002` and `0x0003` (`BC-SECTION-FLAGS`, R9). |
| 1 to 31 | `0xFFFFFFFE` | reserved | MUST be zero. Any set bit rejects the container (`BC-SECTION-FLAGS`, R9). |

### 1.4 Section tag registry of v0.0.1

| Tag | Name | Requirement | REQUIRED bit | Cardinality | Payload |
|---|---|---|---|---|---|
| `0x0000` | reserved | invalid | n/a | n/a | A section with tag `0x0000` is never valid (`BC-SECTION-TAG-RESERVED`, R8). |
| `0x0001` | `module` | required | MUST be set | exactly one | Module descriptor of the module generation: identity, versioned export table and function signatures derived from canonical TIR. Payload grammar: part 2. |
| `0x0002` | `code` | optional | MUST be clear | at most one | Typed instruction stream. Payload grammar: part 2. Whether a given module requires a `code` section is a payload-level rule of part 2. |
| `0x0003` | `debug` | optional, strippable | MUST be clear | at most one | Debug chunk: source spans, names and mapping to TIR. Payload grammar: part 2. Strip operation: §1.5. |
| `0x0004` to `0x00FF` | unassigned (reserved for future standard tags) | unknown | 0 or 1 | any number | Unknown section rule, §3.3. |
| `0x0100` to `0xFFFF` | unassigned (extension tags) | unknown | 0 or 1 | any number | Unknown section rule, §3.3. |

Rules of the registry:

- v0.0.1 assigns exactly three tags: `0x0001` `module`, `0x0002` `code` and `0x0003`
  `debug`. Every other non-zero tag is an unassigned tag.
- Every container MUST contain exactly one `module` section and at most one `code`
  section and at most one `debug` section. A container without `module` rejects with
  `BC-SECTION-MISSING-REQUIRED` (R13); a container with a second `module` section
  rejects with `BC-SECTION-DUPLICATE-REQUIRED` (R14); a container with a second `code`
  or `debug` section rejects with `BC-SECTION-CARDINALITY` (R15).
- A container with `module` as its only section is well-formed framing: a container
  without a `code` section is a module with no executable instruction stream at the
  framing level.
- A required tag is a tag whose registry requirement is `required` (`0x0001` `module` in
  v0.0.1). An unassigned tag with the REQUIRED bit set is treated as an unknown required
  section and rejects with `BC-SECTION-UNKNOWN-REQUIRED` (R11).
- An unassigned tag with the REQUIRED bit clear is an unknown optional section and is
  skipped using its `length` (§3.3).

### 1.5 Debug section and the strip operation

The debug chunk is the only strippable section in v0.0.1. It is optional: a container
that omits the `debug` section is as well-formed as one that carries it.

The **strip operation** removes the `debug` section from the container. Because every
section is length-delimited, the payload bytes and framing of every other section stay
unchanged; the strip removes the `debug` section frame and nothing else, and the section
order of every remaining section is preserved.

- Stripping a debug chunk MUST NOT change the validation outcome or the execution
  semantics. The container with the debug section and the container without it MUST
  validate to the same verdict and, when valid, MUST execute with the same result
  (D-02, `VM-DBG-01`).
- A decoder MUST NOT require the debug section to be present and MUST NOT accept or
  reject a container on the basis of the debug payload contents; the debug payload
  carries no validation authority.
- The debug payload content grammar (source spans, names and the mapping to TIR) belongs
  to part 2 (§8). The strippability rule and the strip operation are fixed here.

## 2. JSON framing projection

This part publishes the machine-readable framing projection in
[`themis-bytecode.schema.json`](themis-bytecode.schema.json): JSON Schema draft
2020-12, closed-world (`additionalProperties` is `false` on every object), `$id`
`urn:themis:bytecode-container-schema:0.0.1`. The projection carries the five top-level
fields of §1.1, the header of §1.2 and the section entries of §1.3 with the payload as
the lowercase hexadecimal string `payload_hex`.

The JSON framing projection is the fixture and review form of part 1. It is not the wire
encoding of the container, and the wire encoding is not fixed by this version (§8). A
future wire encoding MUST preserve every field and constraint of §1 and MUST reject with
the same §5 codes.

Fixtures under `spec/bytecode/fixtures/` are the JSON framing projection encoded as
canonical JSON under RFC 8785 (JCS) with no trailing newline, matching the review
projection convention of [THEMIS-TIR-SCHEMA-001 §2](../tir/themis-tir-schema.md).

The schema enforces the constants and closed shapes it can express: `magic`,
`format_version`, `schema_version`, the closed header and section field sets, the
`tir_hash` tuple shape, the `hash_algorithm` closed set, the digest pattern, the
`payload_hex` pattern, the `tag` range, the `flags` domain `{0, 1}`, tag `0` exclusion
and the REQUIRED bit of the assigned tags. The remaining rules of §3 (payload length
agreement, section order, required section presence, duplicate required section,
cardinality and the unknown-required rejection) are not expressible in JSON Schema and
are stated in §3; the fixture checker in §6 applies them.

## 3. Decoder contract and reject rules

Decoding and validation run at load time before any instruction executes (D-02); the
decoder and the validator are members of the trusted computing base
([THEMIS-ASSURANCE-SPEC-001 §11](../assurance/themis-assurance-spec.md)). A container
that fails decoding or validation is rejected before execution with a stable error code
from §5; no instruction of a rejected container executes.

### 3.1 Evaluation order

Rules R1 to R16 are listed in evaluation order. The first failing rule is reported, and a
rejection reports exactly one code. Rules R1 to R15 are container rules evaluated by the
decoder over the whole container (each rule is evaluated for every section before the
next rule is evaluated); R16 is a loader rule evaluated after a successful decode and
before entry into the loaded module.

### 3.2 Reject rule table

| Rule | Error code | Reject condition |
|---|---|---|
| R1 | `BC-MAGIC` | `magic` is not `"THEMISVM"`. |
| R2 | `BC-FORMAT-VERSION` | `format_version` is not a version this reader implements; a v0.0.1 reader implements `"0.0.1"` only. |
| R3 | `BC-SCHEMA-VERSION` | `schema_version` is not `"0.0.1"` for this publication. |
| R4 | `BC-SCHEMA-FIELD` | The container lacks a required top-level field or carries an unknown one; `sections` is not a list; a section entry lacks one of `tag`, `flags`, `length`, `payload_hex`, carries an unknown field, has a wrong primitive type, or has a `payload_hex` that is not lowercase even-length hexadecimal. |
| R5 | `BC-HEADER-FIELD` | The header is not an object, carries an unknown field, has a missing, empty or non-string `module_id`, or has a `provenance` that is not an object, lacks a non-empty `compiler_version`, carries an unknown field or has a non-string `toolchain_pin`. |
| R6 | `BC-TIR-HASH-TUPLE` | `tir_hash` is not the exact `{canonicalization_version, hash_algorithm, digest}` tuple: it is a bare digest, misses a member, carries an unknown field, has a `canonicalization_version` that is not a `0.y.z` version string, has a `hash_algorithm` outside `{sha-256, blake3}` or has a `digest` that is not 64 lowercase hexadecimal characters. |
| R7 | `BC-GEN-IDENTITY` | `header.generation_id` is missing or empty; the container does not carry the generation identity of its module generation (D-02, D-13). |
| R8 | `BC-SECTION-TAG-RESERVED` | A section has `tag` `0x0000`. |
| R9 | `BC-SECTION-FLAGS` | A section has a reserved flag bit set (bits 1 to 31), or the REQUIRED bit disagrees with the registry value of §1.4 for an assigned tag: it is clear on `0x0001` `module` or set on `0x0002` `code` or `0x0003` `debug`. |
| R10 | `BC-SECTION-LENGTH` | A section's declared `length` differs from the number of payload bytes present, including a section that extends past the end of the container (truncated container). |
| R11 | `BC-SECTION-UNKNOWN-REQUIRED` | A section has an unassigned tag in v0.0.1 and its REQUIRED bit is set. |
| R12 | `BC-SECTION-ORDER` | Sections are not in non-decreasing `tag` order: a section has a smaller tag than the section before it. |
| R13 | `BC-SECTION-MISSING-REQUIRED` | The required tag `0x0001` `module` is absent. |
| R14 | `BC-SECTION-DUPLICATE-REQUIRED` | The required tag `0x0001` `module` appears in more than one section. (A second unknown required section fails R11 first.) |
| R15 | `BC-SECTION-CARDINALITY` | The optional tag `0x0002` `code` or `0x0003` `debug` appears in more than one section. |
| R16 | `BC-GEN-THIRD-LOAD` | Loader rule, not a container rule: loading a third generation while the old generation is still reachable fails closed; no purge-and-kill (`DR-ARCH-D13`). |

### 3.3 Unknown sections

- An unassigned tag with the REQUIRED bit set rejects the container
  (`BC-SECTION-UNKNOWN-REQUIRED`, R11). This is the forward-compatibility guarantee of
  the container: a section a producer requires but a reader does not know can never be
  silently ignored.
- An unassigned tag with the REQUIRED bit clear is an unknown optional section. The
  reader MUST skip it using its `length` and MUST NOT interpret its payload bytes. An
  unknown optional section MAY appear any number of times and MUST NOT change the
  validation outcome or the execution semantics.

## 4. Version fields and bump rules

A container carries the two independent version fields required by D-02:
`format_version` and `schema_version`. The publication and bump procedure follows
[DR-ARCH-D10](../../docs/decisions/DR-ARCH-D10.md) and the house rule of
[THEMIS-VERSION-001 §5.1](../compatibility/versioning-policy.md); this artifact reuses
those classes and introduces no new decision number.

- `format_version` versions the container layout and section framing the container
  requires: the top-level layout, the section framing (`tag`, `flags`, `length`,
  payload), the assigned-tag registry of §1.4 with its requiredness, cardinality,
  REQUIRED bit and strippability, the strip operation of §1.5 and the reject rules of
  §3. It is the bytecode format version a module MUST record
  ([THEMIS-VERSION-001 §4](../compatibility/versioning-policy.md)). A reader MUST reject
  a container whose `format_version` it does not implement (`BC-FORMAT-VERSION`); the
  v0.0.1 reader implements `"0.0.1"` only.
- `schema_version` versions the schema surface: the named header and section fields,
  the `tir_hash` tuple shape, the `provenance` record and the JSON Schema in
  [`themis-bytecode.schema.json`](themis-bytecode.schema.json).

Bump rules of this artifact:

- An **additive** change to the schema surface (a new optional named field, a new
  optional closed-set value that no previous valid container used) is a MINOR bump of
  `schema_version` (DR-ARCH-D10).
- A **semantic** change (the meaning or guarantee of an existing field, rule or framing
  byte changes) is a MAJOR-class change recorded as a MINOR bump under the `0.y.z` house
  rule and resets PATCH to zero (DR-ARCH-D10, THEMIS-VERSION-001 §5.1).
- `format_version` changes only with a framing change and never silently with a
  `schema_version` bump. Every framing change, including adding, removing or renaming a
  section tag or changing a tag's requiredness, cardinality, REQUIRED bit, flags or
  strippability, is a MINOR bump of `format_version` resetting PATCH to zero and is an
  incompatible change for a reader of the earlier format.
- A published version of this artifact is **immutable**: a correction is a new version,
  never an in-place edit. A container is never compared, and a `tir_hash` digest is never
  compared, across different version tuples.
- Every publication or bump carries fixtures under §6 with their expected verdicts and
  codes, and a decision record for the publication or bump (DR-ARCH-D10).
- v0.0.1 is the initial publication: no earlier version exists and no migration path
  applies.

## 5. Error code registry

The stable error codes of this artifact use the `BC-` prefix. They are owned by
THEMIS-BYTECODE-001, are stable identifiers and are never reused for a different rule. A
code keeps its meaning for the life of the version that introduced it; changing a code's
meaning is an incompatible change under §4.

| Code | Meaning | Reported by |
|---|---|---|
| `BC-MAGIC` | Container magic is not `"THEMISVM"`. | decoder (R1) |
| `BC-FORMAT-VERSION` | Container `format_version` is not implemented by the reader. | decoder (R2) |
| `BC-SCHEMA-VERSION` | Container `schema_version` is not the schema version of this publication. | decoder (R3) |
| `BC-SCHEMA-FIELD` | Container or section entry field shape is malformed. | decoder (R4) |
| `BC-HEADER-FIELD` | Header identity or provenance field is missing, empty, malformed or unknown. | decoder (R5) |
| `BC-TIR-HASH-TUPLE` | `tir_hash` is not the exact `{canonicalization_version, hash_algorithm, digest}` tuple. | decoder (R6) |
| `BC-GEN-IDENTITY` | Header generation identity is missing or empty. | decoder (R7) |
| `BC-SECTION-TAG-RESERVED` | Section tag `0x0000` is used. | decoder (R8) |
| `BC-SECTION-FLAGS` | A reserved flag bit is set, or the REQUIRED bit disagrees with the registry for an assigned tag. | decoder (R9) |
| `BC-SECTION-LENGTH` | Declared section length disagrees with the payload bytes present. | decoder (R10) |
| `BC-SECTION-UNKNOWN-REQUIRED` | Unassigned section tag with the REQUIRED bit set. | decoder (R11) |
| `BC-SECTION-ORDER` | Sections are not in non-decreasing tag order. | decoder (R12) |
| `BC-SECTION-MISSING-REQUIRED` | Required tag `0x0001` `module` is absent. | decoder (R13) |
| `BC-SECTION-DUPLICATE-REQUIRED` | Required tag `0x0001` `module` appears more than once. | decoder (R14) |
| `BC-SECTION-CARDINALITY` | Optional tag `0x0002` `code` or `0x0003` `debug` appears more than once. | decoder (R15) |
| `BC-GEN-THIRD-LOAD` | Loader: a third generation load fails closed while the old generation is still reachable. | loader (R16) |

The `BC-*` codes are load-time container and loader codes. They are **not** source
diagnostics: they are not registered in
[THEMIS-DIAG-REG-001](../diagnostics/themis-diagnostics-registry.md), this artifact adds
none of them to that registry and changes nothing in it, and a rejection emits no
diagnostic envelope with a source span (no source span exists at load time).

## 6. Fixtures and conformance

Fixtures live under `spec/bytecode/fixtures/` and are the JSON framing projection of §2
in canonical JSON (JCS) bytes with no trailing newline. Every fixture is a variant of one
minimal module: `module_id` `fixture.bytecode.minimal`, `generation_id`
`gen.fixture.0001`, `tir_hash` `{canonicalization_version: "0.0.5", hash_algorithm:
"sha-256", digest: <synthetic 64 hex>}` and `provenance` `{compiler_version: "0.0.1"}`
without `toolchain_pin`. The `tir_hash` digest in the fixtures is synthetic: the container
part does not recompute the TIR hash, and digest verification belongs to part 2. The
`module` payload is empty in every fixture; these fixtures assert framing only and do
not assert payload validity, which belongs to part 2.

| Fixture | Subject | Verdict | Error code |
|---|---|---|---|
| [`valid-minimal.json`](fixtures/valid-minimal.json) | Minimal container: the required `module` section only, no `code` section, empty payload. | accept | none |
| [`unknown-required-section.json`](fixtures/unknown-required-section.json) | `module` section plus an unassigned tag `0x0042` with the REQUIRED bit set. | reject | `BC-SECTION-UNKNOWN-REQUIRED` |
| [`duplicate-required-section.json`](fixtures/duplicate-required-section.json) | Two `module` sections (tag `0x0001` twice). | reject | `BC-SECTION-DUPLICATE-REQUIRED` |
| [`malformed-length.json`](fixtures/malformed-length.json) | `module` section declares `length` 4 with no payload bytes present. | reject | `BC-SECTION-LENGTH` |
| [`debug-strip-pair-a.json`](fixtures/debug-strip-pair-a.json) | `module` section plus a `debug` section. | accept | none |
| [`debug-strip-pair-b.json`](fixtures/debug-strip-pair-b.json) | `module` section only; equal to strip-debug of `debug-strip-pair-a.json` (`VM-DBG-01`). | accept | none |

[`expected.json`](fixtures/expected.json) records the verdict, the expected error code of
every fixture and the debug strip pair assertion. The accepted fixtures MUST validate
against [`themis-bytecode.schema.json`](themis-bytecode.schema.json). Every rejected
fixture violates exactly one rule of §3.2, so the reported code is unambiguous.

[`check-fixtures.py`](fixtures/check-fixtures.py) is the reference fixture checker of
part 1. It applies the rules of §3.2 in evaluation order, compares every fixture with
`expected.json`, validates the accepted fixtures against the JSON Schema and checks that
strip-debug of `debug-strip-pair-a.json` equals `debug-strip-pair-b.json`. It is a
fixture harness for the framing projection, not the VM decoder.

Commands, run from the repository root:

```text
python3 -c "import json;json.load(open('spec/bytecode/themis-bytecode.schema.json'))"
python3 spec/bytecode/fixtures/check-fixtures.py
python3 scripts/check-docs.py
python3 scripts/check-docs.py --self-test
```

`check-fixtures.py` exits 0 when every fixture matches its expected verdict and code and
the debug strip pair holds, 1 when a fixture, the schema or the strip pair disagrees, and
2 when the schema, `expected.json` or the `jsonschema` package cannot be read.

## 7. Conformance test IDs owned by this document

This document owns the five conformance test IDs it derives from
[DR-ARCH-D02](../../docs/decisions/DR-ARCH-D02.md):

| Test ID | Assertion | Evidence of this version |
|---|---|---|
| `VM-DEC-01` | Decode a valid container: a container that satisfies every rule of §1 and §3 decodes successfully. | Fixtures `valid-minimal.json`, `debug-strip-pair-a.json` and `debug-strip-pair-b.json` are accepted at the framing level; the decoder implementation belongs to the VM work and to part 2. |
| `VM-DEC-02` | Reject a malformed container with a stable code: every malformed container is rejected with exactly one stable code of §5 in the evaluation order of §3.1, before any instruction executes. | Fixtures `unknown-required-section.json`, `duplicate-required-section.json` and `malformed-length.json` exercise R10, R11 and R14. The remaining container codes of §3.2 have no fixture in v0.0.1 and require decoder negative fixtures and the bounded decoder fuzz corpus (`VM-FUZZ-01`); see §8. |
| `VM-SEC-01` | Versioned sections: sections are length-delimited and versioned, an unknown optional section is skipped by length without changing outcome, and an unknown required section is rejected. | §1.3, §1.4, §3.3; fixture `unknown-required-section.json` (`BC-SECTION-UNKNOWN-REQUIRED`). |
| `VM-DBG-01` | Debug chunk strip equivalence: the same module with and without the debug section validates to the same verdict and executes with the same result; stripping changes neither the validation outcome nor the execution semantics. | §1.5; fixtures `debug-strip-pair-a.json` and `debug-strip-pair-b.json`; the strip equality assertion of `expected.json` and `check-fixtures.py`. Execution equivalence is asserted by the VM suite once the VM exists. |
| `VM-GEN-01` | Generation identity and third-generation fail-closed: every container carries the generation identity of its module generation, a generation check precedes entry into a loaded module, and loading a third generation while the old generation is still reachable fails closed with no purge-and-kill. | §1.2 (R7 `BC-GEN-IDENTITY`, `generation_id` in every fixture) and §3.2 (R16 `BC-GEN-THIRD-LOAD`). The two-generation and third-load runtime behaviour is exercised by `LOAD-01`, `LOAD-02` and `LOAD-03` of [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md); part 1 carries no multi-generation container fixture. |

The conformance test IDs `VM-VAL-01`, `VM-VAL-02`, `VM-DIFF-01`, `VM-FUZZ-01` and
`VM-OBJ-01` named by [DR-ARCH-D02](../../docs/decisions/DR-ARCH-D02.md) belong to the
typed instruction set and load-time validation (part 2) and are **not** owned by this
document.

## 8. What this version does not fix

The following items are not fixed by v0.0.1 and are recorded here as gaps of part 1:

- **Instruction set and validation (part 2).** The typed stack-based instruction set,
  opcodes, structured control flow, local and operand typing, load-time validation and
  the ownership and capability obligation facts of D-02 are part 2 and are not fixed by
  this version. The conformance test IDs `VM-VAL-01`, `VM-VAL-02`, `VM-DIFF-01`,
  `VM-FUZZ-01` and `VM-OBJ-01` depend on part 2.
- **Payload grammar.** The payload grammar of the `module`, `code` and `debug` sections
  belongs to part 2. In v0.0.1 the payload bytes are opaque to the framing, apart from
  the strippability of the debug section in §1.5. The `module` payload of the fixtures is
  empty and asserts framing validity only.
- **Debug payload record.** The internal record of the debug chunk (source spans, names
  and mapping to TIR) is not fixed here; the tag, optionality, cardinality and strip rule
  are fixed in §1.4 and §1.5.
- **Binary wire encoding.** The container is defined here at the field level and
  published with the JSON framing projection of §2; the binary wire encoding (field byte
  order, string encoding, length-prefix form and the physical container envelope) is not
  fixed by this version. A later version that fixes the wire encoding MUST preserve
  every constraint of §1 to §3 and MUST reject with the same §5 codes.
- **Generation-ID allocation format.** The concrete format and allocation rule of a
  generation ID is owned by [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md) and the
  runtime; `generation_id` is carried opaquely here.
- **Reference decoder.** No VM implementation exists yet; the only executable check of
  this version is [`check-fixtures.py`](fixtures/check-fixtures.py) over the §6 fixture
  set. The negative fixtures for the remaining §5 codes and the bounded decoder fuzz
  corpus (`VM-FUZZ-01`, `VM-DEC-02`) belong to the VM work.

## 9. Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.0.1 | 30 December 2026 | Initial publication of part 1 of THEMIS-BYTECODE-001 under DR-ARCH-D02: container magic and the two version fields; header (`module_id`, `generation_id`, `tir_hash` tuple, `provenance`); length-delimited sections with `tag`, `flags` and `length`; closed v0.0.1 section tag registry (`module`, `code`, `debug`); required, optional and cardinality rules; unknown required section, duplicate required section and malformed length rejections; `BC-*` error code registry; strippable debug section (`VM-DBG-01`); JSON Schema draft 2020-12 framing projection; fixtures `valid-minimal`, `unknown-required-section`, `duplicate-required-section`, `malformed-length`, `debug-strip-pair-a` and `debug-strip-pair-b`, `expected.json` and the fixture checker. | THEMIS-BYTECODE-001 |
