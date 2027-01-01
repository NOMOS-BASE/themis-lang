# Themis VM Bytecode Format Specification, version 0.0.2

## Part 1: Container and Section Framing. Part 2: Instruction Set, Validation and Obligation Facts

**Document ID:** THEMIS-BYTECODE-001  
**Version:** 0.0.2  
**Status:** Normative companion artifact to THEMIS-ARCH-LANG-001 §8.2, parts 1 and 2  
**Date:** 1 January 2027  
**Owner:** Architecture Specification ([THEMIS-ARCH-LANG-001 §8.2](../architecture/themis-architecture-spec.md))  
**Decision record:** [DR-ARCH-D02](../../docs/decisions/DR-ARCH-D02.md)  
**Format version:** 0.0.2  
**Schema version:** 0.0.2

## 0. Authority and scope

This document is the versioned normative companion artifact for the Themis VM bytecode
format required by [THEMIS-ARCH-LANG-001 §8.2](../architecture/themis-architecture-spec.md)
and fixed by [DR-ARCH-D02](../../docs/decisions/DR-ARCH-D02.md). It is published under
`spec/bytecode/` as THEMIS-BYTECODE-001 and is owned independently of the native backend:
the VM and the native backend both consume canonical TIR
([THEMIS-ARCH-LANG-001 §7.1](../architecture/themis-architecture-spec.md)), and no
container field is shaped by the native backend (D-02, alternative A4).

This document has two parts, both published in version 0.0.2 (0.0.2 is an additive MINOR extension of 0.0.1 for DB-1.0: it adds the DB-1.0 type tokens `text`, `bytes` and `fn` and the `bytes_from_text`, `text_from_bytes`, `bytes_eq`, `fn_ref` and `call_indirect` opcodes; no section framing or obligation fact changed). **Part 1** (§1 to §8)
fixes the container: the magic, the two version fields, the header, the length-delimited
section framing, the closed v0.0.2 section tag registry (the same three tags as 0.0.1), the reject rules and their stable
error codes, the strippable debug section and the framing fixtures. **Part 2** (§10 to
§19) fixes the typed stack-based instruction set of the closed v0.0.2 subset, the
structured control flow, the payload record grammar of the `module`, `code` and `debug`
sections, the one-pass load-time validation algorithm and its stable error code registry,
the obligation facts with the four-cell coverage markers, the deterministic semantics and
the conformance test IDs. §8 records the items this version still does not fix.

The owning specification remains the single normative definition of the VM bytecode
format; this artifact publishes the concrete v0.0.2 container and its schema surface. If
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
algorithm; those are fixed by part 2 (§10 to §19) in this same version.

Scope of v0.0.2. This additive MINOR publication of parts 1 and 2 promotes the DB-1.0
execution subset of [THEMIS-PRES-001 §5.1](../preservation/themis-preservation-and-tcb.md):
it adds the type tokens `text`, `bytes` and `fn`, the `const` literal forms of `text`
(the canonical text string; its runtime value is the UTF-8 byte sequence) and `bytes`
(lowercase even-length hexadecimal), and the closed five opcodes `bytes_from_text`,
`text_from_bytes`, `bytes_eq` (`cmp` `eq` or `ne`), `fn_ref` and `call_indirect`. The
`module` and `code` payload records, the typed-local and structured-control-flow model,
the validation algorithm and the `BV-*`/`BC-*` registries are unchanged except for the
rules of those five opcodes (§13, §16); no section tag is added and no existing opcode,
type token or field changes.

Part 2 of v0.0.2 fixes the closed subset: types `i64`, `bool`, `unit`, `text`, `bytes`
and `fn`; the
instructions `const`, `let`, `binop` (`add`, `sub`, `mul`, `eq`, `lt`), `call`,
`bytes_from_text`, `text_from_bytes`, `bytes_eq`, `fn_ref` and `call_indirect`; the
terminators `return` and `cond_br`; the structured constructs `block`, `loop` and `if`;
the payload record grammar of the `module`, `code` and `debug` sections; the
WebAssembly-kind one-pass validation algorithm with the `BV-*` code registry; the
ownership, lifetime, effect and capability obligation facts with the four coverage cells;
and the deterministic semantics of the subset. Part 2 adds no section tag and changes no
rule of §1 to §8; the obligation facts are carried inside the `module` payload.

## 1. Container model

A container is a header followed by a cleared list of length-delimited sections. Every
container records the format version, the schema version and the identity of the module
generation it was produced from.

### 1.1 Top-level container fields

| Field | Type | Required | Rule |
|---|---|---|---|
| `magic` | string | REQUIRED | Constant `"THEMISVM"` (eight ASCII bytes). Any other value rejects the container (`BC-MAGIC`, R1). |
| `format_version` | string | REQUIRED | Format version the container requires; `"0.0.2"` in this publication (§4). A reader rejects a format version it does not implement (`BC-FORMAT-VERSION`, R2). |
| `schema_version` | string | REQUIRED | Schema version of the container header and section framing surface; `"0.0.2"` in this publication (§4). Any other value rejects the container (`BC-SCHEMA-VERSION`, R3). |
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
| `tag` | integer | Unsigned 16-bit section tag (`0` to `65535`) from the v0.0.2 registry of §1.4. Tag `0x0000` is reserved and never valid (`BC-SECTION-TAG-RESERVED`, R8). |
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

### 1.4 Section tag registry of v0.0.2

| Tag | Name | Requirement | REQUIRED bit | Cardinality | Payload |
|---|---|---|---|---|---|
| `0x0000` | reserved | invalid | n/a | n/a | A section with tag `0x0000` is never valid (`BC-SECTION-TAG-RESERVED`, R8). |
| `0x0001` | `module` | required | MUST be set | exactly one | Module descriptor of the module generation: identity, versioned export table and function signatures derived from canonical TIR. Payload grammar: part 2. |
| `0x0002` | `code` | optional | MUST be clear | at most one | Typed instruction stream. Payload grammar: part 2. Whether a given module requires a `code` section is a payload-level rule of part 2. |
| `0x0003` | `debug` | optional, strippable | MUST be clear | at most one | Debug chunk: source spans, names and mapping to TIR. Payload grammar: part 2. Strip operation: §1.5. |
| `0x0004` to `0x00FF` | unassigned (reserved for future standard tags) | unknown | 0 or 1 | any number | Unknown section rule, §3.3. |
| `0x0100` to `0xFFFF` | unassigned (extension tags) | unknown | 0 or 1 | any number | Unknown section rule, §3.3. |

Rules of the registry:

- v0.0.2 (unchanged from 0.0.1) assigns exactly three tags: `0x0001` `module`, `0x0002` `code` and `0x0003`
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
  v0.0.2). An unassigned tag with the REQUIRED bit set is treated as an unknown required
  section and rejects with `BC-SECTION-UNKNOWN-REQUIRED` (R11).
- An unassigned tag with the REQUIRED bit clear is an unknown optional section and is
  skipped using its `length` (§3.3).

### 1.5 Debug section and the strip operation

The debug chunk is the only strippable section in v0.0.2. It is optional: a container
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
  to part 2 (§12.3). The strippability rule and the strip operation are fixed here.

## 2. JSON framing projection

This part publishes the machine-readable framing projection in
[`themis-bytecode.schema.json`](themis-bytecode.schema.json): JSON Schema draft
2020-12, closed-world (`additionalProperties` is `false` on every object), `$id`
`urn:themis:bytecode-container-schema:0.0.2`. The projection carries the five top-level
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
| R2 | `BC-FORMAT-VERSION` | `format_version` is not a version this reader implements; a v0.0.2 reader implements `"0.0.2"` only (the DB-1.0 executable tier; DB-0.1 containers are 0.0.1 and are re-encoded as 0.0.2 by the projection). |
| R3 | `BC-SCHEMA-VERSION` | `schema_version` is not `"0.0.2"` for this publication. |
| R4 | `BC-SCHEMA-FIELD` | The container lacks a required top-level field or carries an unknown one; `sections` is not a list; a section entry lacks one of `tag`, `flags`, `length`, `payload_hex`, carries an unknown field, has a wrong primitive type, or has a `payload_hex` that is not lowercase even-length hexadecimal. |
| R5 | `BC-HEADER-FIELD` | The header is not an object, carries an unknown field, has a missing, empty or non-string `module_id`, or has a `provenance` that is not an object, lacks a non-empty `compiler_version`, carries an unknown field or has a non-string `toolchain_pin`. |
| R6 | `BC-TIR-HASH-TUPLE` | `tir_hash` is not the exact `{canonicalization_version, hash_algorithm, digest}` tuple: it is a bare digest, misses a member, carries an unknown field, has a `canonicalization_version` that is not a `0.y.z` version string, has a `hash_algorithm` outside `{sha-256, blake3}` or has a `digest` that is not 64 lowercase hexadecimal characters. |
| R7 | `BC-GEN-IDENTITY` | `header.generation_id` is missing or empty; the container does not carry the generation identity of its module generation (D-02, D-13). |
| R8 | `BC-SECTION-TAG-RESERVED` | A section has `tag` `0x0000`. |
| R9 | `BC-SECTION-FLAGS` | A section has a reserved flag bit set (bits 1 to 31), or the REQUIRED bit disagrees with the registry value of §1.4 for an assigned tag: it is clear on `0x0001` `module` or set on `0x0002` `code` or `0x0003` `debug`. |
| R10 | `BC-SECTION-LENGTH` | A section's declared `length` differs from the number of payload bytes present, including a section that extends past the end of the container (truncated container). |
| R11 | `BC-SECTION-UNKNOWN-REQUIRED` | A section has an unassigned tag in v0.0.2 and its REQUIRED bit is set. |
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
  v0.0.2 reader implements `"0.0.2"` only.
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
- v0.0.1 was the initial publication: no earlier version existed and no migration path
  applies.

- v0.0.2 is an additive MINOR bump for DB-1.0 ([THEMIS-PRES-001 §5.1](../preservation/themis-preservation-and-tcb.md)): it adds type tokens `text`, `bytes`, `fn` and the five opcodes `bytes_from_text`, `text_from_bytes`, `bytes_eq`, `fn_ref`, `call_indirect`, all carried as closed-set members (new type-token values and new opcode values that no previous valid container used), and it changes no existing field, section tag, record key or reject-rule order. A v0.0.2 reader implements `"0.0.2"` only; a v0.0.1 container is not accepted by a v0.0.2 reader (R2), and the DB-1.0 projection emits 0.0.2 for every program, including DB-0.1 programs. The container JSON Schema `$id` and version constants move to `0.0.2` and the framing fixtures are re-baselined under the 0.0.2 tuple.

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

Part 2 introduces a second, separate load-time code registry with the `BV-` prefix
(§16). The `BV-*` codes are owned by this artifact as well, are likewise not registered
in [THEMIS-DIAG-REG-001](../diagnostics/themis-diagnostics-registry.md), add nothing to
that registry and carry no source span.

## 6. Fixtures and conformance

Fixtures live under `spec/bytecode/fixtures/` and are the JSON framing projection of §2
in canonical JSON (JCS) bytes with no trailing newline. Every fixture is a variant of one
minimal module: `module_id` `fixture.bytecode.minimal`, `generation_id`
`gen.fixture.0001`, `tir_hash` `{canonicalization_version: "0.0.5", hash_algorithm:
"sha-256", digest: <synthetic 64 hex>}` and `provenance` `{compiler_version: "0.0.1"}` (the container `format_version`/`schema_version` are `"0.0.2"` in this publication)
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

The conformance test IDs `VM-VAL-01`, `VM-VAL-02` and `VM-OBJ-01` named by
[DR-ARCH-D02](../../docs/decisions/DR-ARCH-D02.md) belong to the typed instruction set,
the load-time validation and the obligation facts of part 2 and are owned by §19 of this
document. `VM-GEN-01` keeps its framing evidence in this section and gains the part 2
pre-entry generation-check evidence of §19. `VM-DIFF-01` (VM versus reference evaluator
cross-check) and `VM-FUZZ-01` (bounded decoder fuzz budget) remain VM suite IDs: they
require the VM implementation and the reference evaluator corpus and are not fixed by
this document.

## 8. What this version does not fix

The following items are not fixed by v0.0.2 and are recorded here as gaps common to
part 1 and part 2:

- **Binary wire encoding.** The container is defined here at the field level and
  published with the JSON framing projection of §2; the binary wire encoding (field byte
  order, string encoding, length-prefix form and the physical container envelope) is not
  fixed by this version. A later version that fixes the wire encoding MUST preserve
  every constraint of §1 to §3 and of §10 to §19 and MUST reject with the same §5 and §16
  codes.
- **Generation-ID allocation format.** The concrete format and allocation rule of a
  generation ID is owned by [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md) and the
  runtime; `generation_id` is carried opaquely here.
- **Reference bytecode decoder, validator and interpreter.** No bytecode decoder or
  validator implementation exists in this version. The minimal-subset evaluator in
  `compiler/crates/vm/` evaluates the TIR-level subset whose types, instructions and
  terminators part 2 restates in §11 to §14; its runtime error codes `VM-01` to `VM-09`
  are runtime errors and are not part of either load-time code registry. The only
  executable check of this version is [`check-fixtures.py`](fixtures/check-fixtures.py),
  which covers the part 1 framing projection only. The negative fixtures for the `BV-*`
  codes of §16 and for the facts of §17 belong to the VM work.
- **Differential cross-check and fuzz budget.** `VM-DIFF-01` and `VM-FUZZ-01` require
  the VM implementation and the reference evaluator corpus and are not fixed here.
- **Runtime errors outside the closed subset.** The closed subset of §13 has no
  allocation, no effect and no exception instruction; runtime behavior beyond the two
  deterministic traps of §18 is not fixed by this version.
- **LDS arithmetic overflow rule.** The current publication of
  [THEMIS-LANG-LDS-001](../language/themis-language-design-spec.md) lists numeric
  literal grammar and overflow behavior as a lexical requirement but fixes no overflow
  rule; §18 fixes checked `i64` arithmetic for v0.0.1. If LDS fixes an overflow rule,
  this artifact follows it at the next version bump.
- **Debug payload validation.** §12.3 fixes the record shape of the debug payload for
  producers; consistent with §1.5, the decoder does not validate it and it carries no
  validation authority.

## 10. Part 2 scope and the closed v0.0.2 subset

Part 2 fixes the executable content of the two payload sections and the validator rules
that run before any instruction executes. The v0.0.2 instruction set is **closed**: the
only types, instructions, terminators and structured constructs are those listed in §11
to §14. A payload that uses any other type token, instruction opcode, terminator opcode
or control-flow construct is rejected by §16 (`BV-PAYLOAD-FORM` or `BV-CF-UNSTRUCTURED`),
never silently ignored.

The subset is the one currently evaluated by the minimal-subset evaluator in
`compiler/crates/vm/`: types `i64`, `bool`, `unit`, `text`, `bytes` and `fn`; instructions
`const`, `let`, `binop` (`add`, `sub`, `mul`, `eq`, `lt`), `call`, `bytes_from_text`,
`text_from_bytes`, `bytes_eq`, `fn_ref` and `call_indirect`; terminators `return` and
`cond_br`.
Part 2 states this subset as a typed stack-based bytecode with structured control flow
and load-time validation on the WebAssembly validation model (D-02, record
[DR-ARCH-D02](../../docs/decisions/DR-ARCH-D02.md)).

The following instruction classes do **not** exist in v0.0.2 and MUST NOT be encoded by
any opcode of this format:

- No garbage collection instruction, no write barrier and no safepoint.
- No unwind or exception instruction and no exception handler table.
- No unstructured jump instruction: no absolute or offset jump, no jump into the middle
  of a block, no jump to a label outside the enclosing structured constructs.
- No implicit allocation instruction: the subset has no allocation opcode at all, and
  the format defines no operation that allocates implicitly. Any future allocation
  operation would be an explicit, separately specified instruction of a later version.
- No instruction with an implicit host-dependent effect (I/O, clock, locale, address
  exposure or unordered iteration).

## 11. Types and values

The closed type set of v0.0.2 has six type tokens:

| Type token | Value set | Literal form |
|---|---|---|
| `i64` | Signed 64-bit two's complement integers, range -2^63 to 2^63-1 inclusive. | Decimal integer literal with optional leading `-` and no other prefix; the literal MUST lie in range (`BV-PAYLOAD-FORM`). |
| `bool` | `true` and `false`. | `true` or `false`. |
| `unit` | The single value `unit`. | `unit`. |
| `text` | Finite byte sequences (byte-oriented text; no UTF-8 validation is performed by any operation of the subset). | JSON string in the canonical text literal form; the runtime value is the UTF-8 byte sequence of the literal. |
| `bytes` | Finite byte sequences. | Lowercase even-length hexadecimal string; the runtime value is the decoded byte sequence. |
| `fn` | First-class function values naming a module function id. | No literal form; produced by `fn_ref` and carried by parameters and `let` bindings. |

Rules:

- Every value has exactly one type of this closed set. There is no implicit conversion,
  no subtyping, no dynamic type, no generic parameter and no reference, pointer or
  aggregate type in v0.0.2. `text` and `bytes` are immutable byte sequences, not
  aggregates; `fn` is a function value, not a function pointer or a reference.
- A type token outside this set is rejected (`BV-PAYLOAD-FORM`, V1). `fn` has no `const` literal: a `const` with type `fn` is rejected (`BV-PAYLOAD-FORM`, V1).
- A literal whose form does not match its declared type is rejected
  (`BV-PAYLOAD-FORM`, V1). An `i64` literal outside the range above is rejected at
  validation; it never reaches execution.

## 12. Payload record model

Part 2 fixes the payload of the `module`, `code` and `debug` sections as a closed
record. The record is the normative payload shape; the binary wire encoding is not fixed
by this version (§8) and the JSON framing projection of §2 is a fixture and review form,
not the wire encoding. Records are closed-world: a missing required field, an unknown
field or a wrong primitive type is rejected (`BV-PAYLOAD-FORM`, V1). Identifiers, labels
and symbols are non-empty strings; an empty one is rejected (`BV-PAYLOAD-FORM`, V1).

The container tag registry of §1.4 is unchanged: part 2 adds no section tag. The
obligation facts of §17 are carried inside the `module` payload record.

### 12.1 `module` payload record

| Field | Type | Rule |
|---|---|---|
| `kind` | string | Constant `"module"`. |
| `module_id` | string | Non-empty; MUST equal `header.module_id` (`BV-IDENTITY-MISMATCH`, V2). |
| `generation_id` | string | Non-empty; MUST equal `header.generation_id` (`BV-IDENTITY-MISMATCH`, V2). |
| `exports` | array | Export and symbol table entries `{symbol, function_id}`; the only resolution table for `call` targets. Symbols are unique (`BV-DUPLICATE-DEF`, V3) and every `function_id` MUST be declared in `functions` (`BV-FUNCTION-SET`, V4). |
| `functions` | array | Function signature entries `{function_id, params, result}`. `function_id` is unique (`BV-DUPLICATE-DEF`, V3); `params` is a list of `{id, type}` with unique `id` within the function (`BV-DUPLICATE-DEF`, V3); `result` is a type token of §11. |
| `facts` | array | Obligation fact records, one per function and obligation class (§17). |

A module with an empty `functions` list declares no executable function; its `code`
section is then not required. A module with one or more declared functions requires the
`code` section (§12.2).

### 12.2 `code` payload record

| Field | Type | Rule |
|---|---|---|
| `kind` | string | Constant `"code"`. |
| `functions` | array | One entry `{function_id, body}` per function declared in the `module` payload; the function set MUST equal the declared function set (`BV-FUNCTION-SET`, V4). |

A function `body` and the structured constructs have this closed record grammar:

```text
body        ::= { "items": [ item* ], "term": terminator? }
item        ::= instruction
              | block       = { "op": "block", "label": label, "body": body }
              | loop        = { "op": "loop", "label": label, "body": body }
              | if          = { "op": "if", "label": label, "cond": value_id,
                                "then": body, "else": body }
terminator  ::= return       = { "op": "return", "value": value_id }
              | cond_br      = { "op": "cond_br", "cond": value_id,
                                 "if": label, "else": label }
```

- `instruction` is one record of the closed instruction table of §13.
- `term` is optional in the `block`, `loop` and `if` arm bodies and MUST be present in
  the function body (`BV-CF-MISSING-TERMINATOR`, V11). When present it is the last
  element of the body by construction of the record.
- Labels and value ids are non-empty strings; labels are unique within a function
  (`BV-DUPLICATE-DEF`, V3); value ids are unique within a function (§15).
- The `if` construct has the two labelled arms `then` and `else`; both arms MUST be
  present and an arm MAY be an empty body.

### 12.3 `debug` payload record

The `debug` payload is an optional informational record:

```text
{ "kind": "debug",
  "records": [ { "function_id": string, "value_id": string?,
                 "span": { "file": string, "start": integer, "end": integer } } ] }
```

Consistent with §1.5, the decoder MUST NOT accept or reject a container on the basis of
the debug payload contents: no rule of §16 refers to this record, a malformed debug
payload does not change the validation verdict, and stripping the section removes it
whole. `value_id` is optional because a record may describe a function rather than a
value. The span integers are non-negative offsets in the recorded file.

## 13. Instruction set v0.0.2

Every instruction declares a new value id and its type. The instruction set is closed
to the nine opcodes below; any other opcode is rejected (`BV-PAYLOAD-FORM`, V1). The
five DB-1.0 opcodes (`bytes_from_text`, `text_from_bytes`, `bytes_eq`, `fn_ref`,
`call_indirect`) were added in 0.0.2 and are available in DB-1.0 programs.

| Opcode | Record fields | Operands and types | Declared result type |
|---|---|---|---|
| `const` | `id`, `type`, `literal` | No operand. `literal` matches `type` (§11). | The declared `type`. |
| `let` | `id`, `value` | `value` is a visible declared value id; its type is the bound type. | Type of `value`. |
| `binop` | `id`, `binop`, `lhs`, `rhs` | `lhs` and `rhs` are visible declared value ids of type `i64`; `binop` is one of the closed set below. | `add`, `sub`, `mul` produce `i64`; `eq`, `lt` produce `bool`. |
| `call` | `id`, `callee`, `args` | `callee` is an export symbol resolved through `exports` (`BV-UNKNOWN-CALLEE`, V8); `args` is a list of visible declared value ids whose types equal the callee parameter types in order (`BV-ARITY-MISMATCH`, V7; `BV-TYPE-MISMATCH`, V6). | Declared `result` type of the callee function. |
| `bytes_from_text` | `id`, `text` | `text` is a visible declared value id of type `text` (`BV-TYPE-MISMATCH`, V6). | `bytes`; copies the bytes of `text` unchanged (no encoding validation, no observable allocation). |
| `text_from_bytes` | `id`, `bytes` | `bytes` is a visible declared value id of type `bytes` (`BV-TYPE-MISMATCH`, V6). | `text`; copies the bytes of `bytes` unchanged (byte-oriented; no UTF-8 validation, no observable allocation). |
| `bytes_eq` | `id`, `cmp`, `lhs`, `rhs` | `lhs` and `rhs` are visible declared value ids of type `bytes`; `cmp` is `eq` or `ne` (`BV-PAYLOAD-FORM`, V1). | `bool`; byte-wise equality (`eq`) or inequality (`ne`) of the two byte sequences. |
| `fn_ref` | `id`, `symbol` | `symbol` is a module function id (`function_id`) declared in the `module` payload (`BV-UNKNOWN-CALLEE`, V8); the target MUST be a non-generic function (this subset has no generic parameters). | `fn`; the function value naming `symbol`. |
| `call_indirect` | `id`, `callee`, `args` | `callee` is a visible declared value id of type `fn` (`BV-TYPE-MISMATCH`, V6); `args` is a list of visible declared value ids. Arity and argument types follow the callee function signature and are checked at execution time; the result type of the call is only known at run time, so static type agreement for a value that depends on the indirect result is not required. | Result type of the called function (run time). |

Closed `binop` set:

| `binop` | Operand types | Result type | Meaning |
|---|---|---|---|
| `add` | `i64`, `i64` | `i64` | Exact sum, checked (§18). |
| `sub` | `i64`, `i64` | `i64` | Exact difference, checked (§18). |
| `mul` | `i64`, `i64` | `i64` | Exact product, checked (§18). |
| `eq` | `i64`, `i64` | `bool` | `true` when equal. |
| `lt` | `i64`, `i64` | `bool` | `true` when left is less than right. |

`binop` has no operand of type `bool` in v0.0.2; `eq` and `lt` compare `i64` values
only. A `binop` name outside the closed set is rejected (`BV-PAYLOAD-FORM`, V1). There
is no `div`, no `rem`, no shift or bitwise opcode and no unary opcode in this subset;
byte-sequence equality is the separate `bytes_eq` opcode (`eq`/`ne`), not a `binop`.

A `call` names its target by the export symbol, not by an instruction offset or function
index: the symbol is resolved through the module export and symbol table (dispatch
indirection of D-13, record [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md)), and the
generation check of §16 (V13) runs before entry into the target module. No instruction
carries a register number, a slot index or a physical frame offset; register allocation
is internal to the VM and is not represented in the format.

## 14. Structured control flow and terminators

Control flow is structured only. The structured constructs are `block ... end`,
`loop ... end` and `if ... else ... end` of §12.2, and the only terminators are `return`
and `cond_br`:

| Terminator | Record fields | Typing and structured rule | Effect |
|---|---|---|---|
| `return` | `value` | `value` is a visible declared value id whose type equals the function `result` type (`BV-TYPE-MISMATCH`, V6). | Exits the current function with the value of `value`. |
| `cond_br` | `cond`, `if`, `else` | `cond` is a visible declared value id of type `bool` (`BV-TYPE-MISMATCH`, V6). Both `if` and `else` are labels of `block`, `loop` or `if` constructs that strictly enclose the terminator in the same function (V9, V10). | Evaluates `cond` once; on `true` transfers control to the `if` target, on `false` to the `else` target. |

Structured rules:

- A label names a whole construct, never an instruction offset. The only branch targets
  are the labels on the enclosing control stack of the terminator. A branch can
  therefore leave an enclosing construct or re-enter an enclosing loop, and can never
  enter the middle of a block or jump into a construct from outside.
- Branch to a `block` label or an `if` label transfers control to the first item after
  the matching `end`; the construct is left. Branch to a `loop` label transfers control
  to the first item of the loop body: this is the only backward edge of the subset and it
  is structured because the `loop` construct encloses the terminator.
- The root function body carries no label and is never a branch target; a function exits
  only through `return`. `cond_br` targets that are not declared in the function reject
  `BV-UNKNOWN-LABEL` (V9); targets that are declared but do not enclose the terminator
  reject `BV-CF-UNSTRUCTURED` (V10). An unstructured jump opcode is outside the closed
  instruction set and rejects `BV-PAYLOAD-FORM` (V1); a malformed or unbalanced
  construct rejects `BV-CF-UNSTRUCTURED` (V10).
- The constructs of v0.0.2 have no block parameters and no block results: each construct
  has the unit effect on the operand stack. Values declared inside a construct are not
  visible after its `end` (§15).
- A `block`, `loop` or `if` arm body with no `term` falls through to the first item after
  the matching `end`. A function body MUST carry a `term`; a function body without one
  rejects `BV-CF-MISSING-TERMINATOR` (V11). A terminator appears only in the `term`
  position of a body.
- Both `if` arms are present; the construct evaluates `cond` once and executes exactly
  one arm. An empty arm body performs no item and falls through.
- A `loop` body that is entered again by a `cond_br` to its label executes from its
  first item; value ids declared inside the loop body are bound afresh on each entry,
  while value ids declared before the loop keep their values.

## 15. Typed stack, locals and scopes

Every value id of a function is a typed local. An instruction operand is a reference to
a declared value id, and its type is the declared type of that id; there is no dynamic
typing and no untyped stack slot.

- **Declaration before use.** A value id is declared by a function parameter or by the
  `const`, `let`, `binop`, `call`, `bytes_from_text`, `text_from_bytes`, `bytes_eq`,
  `fn_ref` or `call_indirect` instruction that produces it. A reference to an id
  that is not declared before it in program order, or that is not visible at the
  reference, rejects `BV-UNDECLARED-VALUE` (V5).
- **Scopes.** A parameter is visible in the whole function body. A value id declared in a
  body is visible in the items after its declaration within the same body and in bodies
  nested inside that scope; it is not visible after the enclosing construct's `end`.
- **Uniqueness.** A value id, parameter id and label are unique within a function; a
  duplicate rejects `BV-DUPLICATE-DEF` (V3).
- **Validation operand stack.** Validation keeps a type context mapping every visible id
  to its type and a typed operand stack per function frame. Reading an operand yields
  its declared type; `binop` requires `[i64, i64]` on the stack and pushes `i64` or
  `bool`; `call` consumes the argument types left to right and pushes the callee result
  type; `bytes_from_text` reads a `text` and pushes `bytes`, `text_from_bytes` reads a
  `bytes` and pushes `text`, `bytes_eq` reads two `bytes` and pushes `bool`, `fn_ref`
  pushes `fn`, and `call_indirect` reads an `fn` and its argument ids and pushes an
  unknown-at-load-time result type; `return` and `cond_br` require their value types. Constructs are entered and
  left at the same operand height because they have no block results.
- **No registers in the format.** The format carries no register, register class, spill
  slot, machine type or frame offset. Register allocation is internal to the VM and is
  not visible to the encoder, the decoder or the validator (D-02, alternative A3).

## 16. Load-time validation and validator error code registry

Decoding and validation run at load time before any instruction executes (D-02). The
0.0.2 rules add the type checks of §13 for the five DB-1.0 opcodes to V6
(`BV-TYPE-MISMATCH`) and the `fn_ref` function-id resolution to V8
(`BV-UNKNOWN-CALLEE`); `call_indirect` arity, argument types and result type are checked
at execution time (`VM-05`/`VM-06`), and its result is an unknown static type for V6. A
container that fails decoding, payload validation or the pre-entry check is rejected
with exactly one stable error code; no instruction of a rejected module executes and no
partial execution occurs.

### 16.1 Evaluation order and algorithm

Order of evaluation:

1. Container rules R1 to R16 of §3.2, in their listed order (part 1).
2. Payload validation rules V1 to V12 of §16.2, in their listed order, over the whole
   `module` and `code` payload records.
3. Pre-entry loader rule V13 of §16.2, before entry into the loaded module.

The first failing rule in this order is reported with exactly one code. Within one rule
the traversal is deterministic: sections in tag order, module payload fields in table
order, functions in module declaration order, then items in program order.

The payload validation is a single linear pass over each function body of the
WebAssembly kind (D-02):

```text
for each declared function in module declaration order:
    context  := parameter id -> type
    labels   := empty control stack
    validate body:
        for each item in program order:
            instruction: check operand ids declared and visible (V5),
                         check operand types and result type (V6/V7),
                         resolve call callee symbol (V8),
                         bind declared id -> type (V3)
            block/loop/if:
                check condition type for if (V6)
                push construct label on the control stack
                validate the arm or body
                pop the construct label
                at end: value ids declared inside go out of scope
        at term (if present):
            return: check value type equals function result (V6)
            cond_br: check condition is bool (V6);
                     each label must be declared (V9) and on the enclosing
                     control stack (V10)
        if this is the function body and term is absent: reject (V11)
```

The pass visits each instruction exactly once and each construct once on entry and once
on exit; it needs no fixpoint and no second pass, because operands are typed ids declared
before use and control flow is structured. Rules V2, V4 and V12 are checked at module
level in their place in the V order.

### 16.2 Validation reject rule table

| Rule | Error code | Reject condition |
|---|---|---|
| V1 | `BV-PAYLOAD-FORM` | A `module`, `code` or instruction/terminator record is not the closed shape of §12 and §13: missing required field, unknown field, wrong primitive type, empty identifier, label or symbol, unknown type token outside §11, unknown instruction opcode or terminator opcode, unknown `binop` name, malformed or out-of-range literal, or malformed `if` construct without both arms. The `debug` record of §12.3 is not checked by this rule and carries no validation authority. |
| V2 | `BV-IDENTITY-MISMATCH` | The `module` payload `module_id` or `generation_id` differs from the container header value. |
| V3 | `BV-DUPLICATE-DEF` | A duplicate `function_id`, duplicate export symbol, duplicate parameter id, duplicate value id, duplicate label, duplicate fact record for a subject and obligation class, or duplicate code body for the same function in the same module. |
| V4 | `BV-FUNCTION-SET` | The `code` function set differs from the declared function set: a body exists for an undeclared function, a declared function has no body when a `code` section is present, the `code` section is absent while the module declares one or more functions, or an export names a function not declared in `functions`. |
| V5 | `BV-UNDECLARED-VALUE` | An operand, condition, argument, return value, `if` condition or `let` source names a value id not declared before use in a visible scope, or a value id is used after the `end` of the construct that declared it. |
| V6 | `BV-TYPE-MISMATCH` | A declared type disagrees with the instruction: `binop` operand not `i64`, `let` binding differs from its source, `if` or `cond_br` condition not `bool`, `call` argument type differs from the callee parameter type, or `return` value type differs from the function result type. |
| V7 | `BV-ARITY-MISMATCH` | A `call` argument list length differs from the declared parameter count of the callee function. |
| V8 | `BV-UNKNOWN-CALLEE` | A `call` `callee` symbol is not present in the module export and symbol table. |
| V9 | `BV-UNKNOWN-LABEL` | A `cond_br` `if` or `else` label is not declared by any `block`, `loop` or `if` construct in the same function. |
| V10 | `BV-CF-UNSTRUCTURED` | An unstructured control transfer, a jump into the middle of a construct, a `cond_br` target label that is not on the enclosing control stack of the terminator, or a malformed or unbalanced structured construct. |
| V11 | `BV-CF-MISSING-TERMINATOR` | A function body has no terminator `term`, or a terminator appears outside the `term` position of a body. |
| V12 | `BV-FACT-COVERAGE` | The `facts` list of §17 violates the fact rules: a missing or extra fact record for a declared function and one of the four obligation classes, an obligation class outside the closed set, a coverage marker outside the four cells, a fragment value outside `{in, out}`, an analysis value outside `{complete, partial, undecided}`, or an `absent` marker where the fragment is `out` or the analysis is not `complete`. |
| V13 | `BV-GEN-MISMATCH` | Pre-entry loader rule, not a payload rule: entry into a loaded module is requested with a generation identity other than the loaded module `generation_id`, or the generation is stale after reclamation; checked before the first instruction of the module (D-13). |

### 16.3 Validator error code registry

The stable validator codes of part 2 use the `BV-` prefix. They are owned by
THEMIS-BYTECODE-001, are stable identifiers and are never reused for a different rule.
They are not registered in
[THEMIS-DIAG-REG-001](../diagnostics/themis-diagnostics-registry.md), are not source
diagnostics and carry no source span.

| Code | Meaning | Reported by |
|---|---|---|
| `BV-PAYLOAD-FORM` | A payload or instruction record violates the closed v0.0.1 record grammar. | validator (V1) |
| `BV-IDENTITY-MISMATCH` | Module payload identity disagrees with the container header. | validator (V2) |
| `BV-DUPLICATE-DEF` | A function, symbol, parameter, value, label or fact record is defined more than once. | validator (V3) |
| `BV-FUNCTION-SET` | Module function declarations, export targets and code bodies disagree. | validator (V4) |
| `BV-UNDECLARED-VALUE` | A value id is referenced before declaration or outside its scope. | validator (V5) |
| `BV-TYPE-MISMATCH` | A type requirement of an instruction, terminator or signature is violated. | validator (V6) |
| `BV-ARITY-MISMATCH` | A call argument count differs from the callee parameter count. | validator (V7) |
| `BV-UNKNOWN-CALLEE` | A call callee symbol is not in the export and symbol table. | validator (V8) |
| `BV-UNKNOWN-LABEL` | A branch label is not declared in the function. | validator (V9) |
| `BV-CF-UNSTRUCTURED` | A control transfer violates the structured control-flow rules. | validator (V10) |
| `BV-CF-MISSING-TERMINATOR` | A function body lacks a terminator or places one outside the terminator position. | validator (V11) |
| `BV-FACT-COVERAGE` | An obligation fact record or coverage marker violates the §17 rules. | validator (V12) |
| `BV-GEN-MISMATCH` | Pre-entry generation check failed for the loaded module. | loader (V13) |

The `BV-*` codes are distinct from the `BC-*` container and loader codes of §5 and from
the runtime error codes of the minimal-subset evaluator (`VM-01` to `VM-09` in
`compiler/crates/vm/`), which are not load-time codes.

## 17. Obligation facts and coverage markers

The `module` payload carries an obligation fact record for every declared function and
every obligation class of the closed V1 fragment. The fact records make the ownership,
lifetime, effect and capability obligations explicit in the bytecode instead of dropping
them (D-02; record [DR-ASR-D03](../../docs/decisions/DR-ASR-D03.md);
[THEMIS-ASSURANCE-SPEC-001 §5.2](../assurance/themis-assurance-spec.md)).

Closed obligation classes:

| Obligation class | Assurance matrix row | Subject |
|---|---|---|
| `ownership` | `VR-OWN` | Function id declared in `functions`. |
| `lifetime` | `VR-LIFE` | Function id declared in `functions`. |
| `effect` | `VR-EFF` | Function id declared in `functions`. |
| `capability` | `VR-CAP` | Function id declared in `functions`. |

A fact record has the closed record shape:

```text
{ "obligation": "ownership" | "lifetime" | "effect" | "capability",
  "subject": function_id,
  "fragment": "in" | "out",
  "analysis": "complete" | "partial" | "undecided",
  "coverage": "absent" | "partial" | "unsupported" | "unknown",
  "detail": string? }
```

The four coverage cells are distinct and are never interchangeable:

| Coverage marker | Meaning |
|---|---|
| `absent` | The obligation is established absent for the subject by a complete analysis inside the closed V1 fragment. |
| `partial` | The obligation is present or encoded for the subject, but the analysis covers only part of the subject or part of the obligation class. |
| `unsupported` | The obligation is outside the closed V1 fragment and is not re-derivable in this bytecode validator. |
| `unknown` | The analysis could not be completed or decided for any other reason. |

Coverage rules enforced by the validator (`BV-FACT-COVERAGE`, V12):

- Every declared function MUST have exactly one fact record for each of the four
  obligation classes: four records per function, no missing record and no duplicate. An
  obligation class is never silently dropped by omitting its record.
- `fragment` is `in` or `out`; `analysis` is `complete`, `partial` or `undecided`;
  `coverage` is one of the four cells. Any other token rejects.
- When `fragment` is `out`, `coverage` MUST be `unsupported` or `unknown`.
- When `analysis` is `partial`, `coverage` MUST be `partial` or `unknown`.
- When `analysis` is `undecided`, `coverage` MUST be `unknown`.
- `coverage` `absent` is valid only when `fragment` is `in` and `analysis` is
  `complete`. A partial analysis and an out-of-fragment obligation are **never** reported
  as `absent`.
- `unknown` and `unsupported` are never reported as a pass and never treated as the
  absence of the property; per [DR-ASR-D03](../../docs/decisions/DR-ASR-D03.md) they
  block promotion and MUST NOT be read as `absent`.

A producer MUST NOT claim `absent` for a partial analysis or for an obligation outside the
fragment, and the validator rejects such a fact record instead of trusting it. The fact
records are payload facts of the bytecode: they state the obligation coverage derived
from source canonical TIR, and the independent verifier of D-03 remains authoritative
evidence for the obligation classes it re-derives from canonical TIR.

## 18. Deterministic semantics

The subset has deterministic semantics and is independent of the host. Two runs of the
same valid container with the same arguments produce the same result or the same
deterministic trap, independent of host word size, endianness, locale, clock, memory
address, hash-table iteration order or concurrent scheduling.

Evaluation order:

- Items of a body execute in program order.
- An instruction reads its operands left to right (`binop` reads `lhs` then `rhs`;
  `call` evaluates `args` left to right). The subset has no side effect, so operand
  evaluation cannot be observed out of order, and the order is fixed for determinism.
- A `call` evaluates its arguments left to right, then enters the callee frame: the
  callee binds its parameters to the argument values in parameter order, gets fresh
  locals and cannot read the caller locals. `return` yields the value of `return.value`.
- An `if` construct evaluates `cond` once and executes exactly one arm. A `cond_br`
  evaluates `cond` once and transfers to exactly one target label.
- `const` yields its exact literal value; `let` copies the value of its source id.
- Values are typed by §11; no operation reads an untyped value because validation ran
  before execution.

Values, overflow and traps:

- `i64` arithmetic is exact signed 64-bit arithmetic with checked operations. `add`,
  `sub` and `mul` whose exact mathematical result lies outside the `i64` range trap
  deterministically with runtime error `VM-07`; the result never wraps, saturates or
  depends on the host. Runtime error `VM-07` is the arithmetic overflow runtime code of
  the minimal-subset evaluator in `compiler/crates/vm/`, not a load-time validator code.
- Call depth is bounded at 256 nested frames; entering a call beyond the bound traps
  deterministically with runtime error `VM-08`, the call-depth runtime code of the same
  evaluator. The bound is part of the deterministic semantics so that a diverging
  recursion traps instead of depending on host stack size.
- The current publication of [THEMIS-LANG-LDS-001](../language/themis-language-design-spec.md)
  lists numeric literal grammar and overflow behavior as a lexical requirement but fixes
  no arithmetic overflow rule. v0.0.1 therefore fixes checked `i64` arithmetic and the
  deterministic trap above; if LDS fixes an overflow rule, this artifact follows it at
  the next version bump (§8).
- The subset contains no division, no remainder, no allocation, no I/O, no mutation and
  no exception, so no division-by-zero, allocation failure, effect ordering or unwinding
  behavior exists to specify in v0.0.1.
- Generation check before entry: the loader compares the requested module identity and
  generation identity with the loaded module header before the first instruction (V13,
  `BV-GEN-MISMATCH`), and a `call` dispatches through the export symbol table with the
  generation check before entry into the target module (D-13). A `call` never binds to
  a raw instruction offset of a reclaimed or replaced generation.
- VM execution preserves language semantics; a module executed in the VM gains no
  weaker guarantee than the same module executed natively. The VM-versus-reference
  evaluator cross-check (`VM-DIFF-01`) is a VM suite obligation and is not fixed by this
  version.

### 18.1 DB-1.0 deterministic semantics (0.0.2)

The five DB-1.0 opcodes are deterministic and total on their declared types:

- `bytes_from_text` and `text_from_bytes` copy the operand's bytes unchanged and yield a
  fresh immutable byte sequence of the target type; no encoding validation, no locale or
  host dependency and no observable allocation failure exist. Text and bytes values are
  finite byte sequences.
- `bytes_eq` yields `true` exactly when the two byte sequences have equal length and
  equal bytes at every offset, and `ne` is its negation.
- `fn_ref` yields the function value naming a module function id; `call_indirect`
  evaluates the callee and arguments left to right and calls the named function under
  the same 256-frame call-depth bound (`VM-08`) and the same checked `i64` arithmetic
  (`VM-07`) as a direct call. Arity and argument-type mismatches trap deterministically
  with `VM-06` and `VM-05`.
- The DB-1.0 subset has no division, remainder, I/O, mutation, concurrency, exception or
  unwinding, and no region, allocator or arena runtime behaviour.

## 19. Conformance test IDs of part 2

Part 2 derives these conformance test IDs from
[DR-ARCH-D02](../../docs/decisions/DR-ARCH-D02.md) and owns them in this document:

| Test ID | Assertion | Evidence of this version |
|---|---|---|
| `VM-VAL-01` | Typed structural validation: a valid module passes the one-pass validator of §16; an operand or return type mismatch, a call arity mismatch, an undeclared or out-of-scope value, a duplicate definition and an unknown callee are each rejected before execution with the stable `BV-*` code of §16.2; operand and local types are checked at declaration-before-use. | §11, §13, §15 and the V1 to V11 rules of §16.2; the negative and positive validator fixtures belong to the VM suite. |
| `VM-VAL-02` | Structured control-flow rejection: an unstructured jump opcode, a jump into the middle of a block, a `cond_br` target outside the enclosing constructs, a malformed or unbalanced construct and a function body without a terminator are rejected with the stable code of §16.2; valid `block`, `loop` and `if` nesting with `return` and `cond_br` validates. | §14 and the V1, V9, V10 and V11 rules of §16.2; negative control-flow fixtures and the positive structured-loop fixture belong to the VM suite. |
| `VM-GEN-01` | Generation identity and pre-entry check: every container carries its module generation identity (§1.2, R7); the module payload identity equals the header (`BV-IDENTITY-MISMATCH`, V2); the generation check precedes entry into a loaded module (`BV-GEN-MISMATCH`, V13); a `call` dispatches through the export symbol table (D-13); loading a third generation while the old generation is reachable fails closed (`BC-GEN-THIRD-LOAD`, R16). | §1.2, §3.2 (R7, R16), §13 (`call` dispatch), §16.2 (V2, V13) and §18; multi-generation runtime behaviour is exercised by `LOAD-01` to `LOAD-03` of [DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md). |
| `VM-OBJ-01` | Obligation facts and coverage markers: the `module` payload carries one fact record per function and obligation class for ownership, lifetime, effect and capability; the four coverage cells `absent`, `partial`, `unsupported` and `unknown` are distinct; a partial analysis or an out-of-fragment obligation is never reported as `absent`; the validator rejects a missing fact record and an `absent` marker with fragment `out` or analysis not `complete`. | §17 and rule V12 (`BV-FACT-COVERAGE`) of §16.2; the four-cell fixture matrix belongs to the VM and verifier suites. |

The conformance test IDs `VM-DEC-01`, `VM-DEC-02`, `VM-SEC-01`, `VM-DBG-01` and
`VM-GEN-01` of §7 remain owned by part 1 of this document (`VM-GEN-01` is shared with the
rows above). `VM-DIFF-01` and `VM-FUZZ-01` remain VM suite IDs not fixed by this
version (§8).

## 20. Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.0.2 | 1 January 2027 | Additive MINOR publication for DB-1.0 (THEMIS-PRES-001 §5.1): adds the type tokens `text`, `bytes` and `fn`, the `const` literal forms of `text` and `bytes`, and the closed five opcodes `bytes_from_text`, `text_from_bytes`, `bytes_eq` (`cmp` `eq`/`ne`), `fn_ref` and `call_indirect` (§11, §13); extends the declaration-before-use set, the V6 type rules and the V8 `fn_ref` resolution (§15, §16); adds DB-1.0 deterministic semantics (§18.1); format and schema versions move to `0.0.2`, the JSON Schema `$id` and version constants move to `0.0.2`, and the framing fixtures are re-baselined under the 0.0.2 tuple. No section tag, payload record field, reject rule, error code or obligation fact changed. | THEMIS-BYTECODE-001 |
| 0.0.1 | 30 December 2026 | Initial publication of part 1 of THEMIS-BYTECODE-001 under DR-ARCH-D02: container magic and the two version fields; header (`module_id`, `generation_id`, `tir_hash` tuple, `provenance`); length-delimited sections with `tag`, `flags` and `length`; closed v0.0.1 section tag registry (`module`, `code`, `debug`); required, optional and cardinality rules; unknown required section, duplicate required section and malformed length rejections; `BC-*` error code registry; strippable debug section (`VM-DBG-01`); JSON Schema draft 2020-12 framing projection; fixtures `valid-minimal`, `unknown-required-section`, `duplicate-required-section`, `malformed-length`, `debug-strip-pair-a` and `debug-strip-pair-b`, `expected.json` and the fixture checker. | THEMIS-BYTECODE-001 |
| 0.0.1 | 30 December 2026 | Initial publication of part 2 of THEMIS-BYTECODE-001 under DR-ARCH-D02 and DR-ASR-D03: closed v0.0.1 subset (`i64`, `bool`, `unit`; `const`, `let`, `binop` and `call`; `return` and `cond_br`); structured `block`, `loop` and `if` constructs with no unstructured jump and no jump into the middle of a block; closed payload record of the `module`, `code` and `debug` sections without a new section tag; typed stack, locals and scopes with declaration-before-use; one-pass WebAssembly-kind load-time validation algorithm and the `BV-*` validator error code registry; obligation facts for ownership, lifetime, effect and capability with the four coverage cells `absent`, `partial`, `unsupported` and `unknown` where partial or out-of-fragment is never `absent`; deterministic evaluation order, checked `i64` overflow trap and host independence; no instruction for GC, write barrier, safepoint, unwind or exception, unstructured jump or implicit allocation; conformance test IDs `VM-VAL-01`, `VM-VAL-02`, `VM-GEN-01` and `VM-OBJ-01`. The container rules of part 1 are unchanged; the JSON framing schema is unchanged. | THEMIS-BYTECODE-001 |
