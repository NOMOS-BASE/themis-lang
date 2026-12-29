# DR-ARCH-D01 — Canonical TIR, deterministic CBOR hashed form and TIR hash

```text
Record ID: DR-ARCH-D01
Decision ID: D-01
Owning specification: THEMIS-ARCH-LANG-001 §7.1, §7.2, §23.1
Status: DECIDED
Gate: GATE-A
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if the TIR fixture corpus shows that deterministic CBOR cannot encode a required TIR entity without a project-defined extension, if a canonical-form version bump cannot be expressed without invalidating a recorded hash, if the shared source-revision identifier can no longer be produced identically by the TIR and package paths, or if a measured throughput or decode-cost threshold on the corpus makes the chosen digest algorithm unusable.
```

## Decision

Status change: OPEN -> DECIDED.

- Canonical TIR is a control-flow graph with typed SSA values and explicit
  regions and blocks. One semantic canonical form is kept separate from any
  optimizer normal form; optimizer-internal forms (sea-of-nodes, e-graph or
  pass-local rewrites) are never the canonical form.
- The hashed form of canonical TIR is **deterministic CBOR**, the core
  deterministic encoding of RFC 8949 §4.2.1: preferred serialization, no
  indefinite-length items, map keys in bytewise lexicographic order of their
  deterministic encodings, and a fixed duplicate-key policy (reject at decode).
- Canonical JSON under RFC 8785 (JCS) is a **review projection only**; it is never
  hashed and never accepted as canonical TIR.
- The TIR hash input is the concatenation of:

  ```text
  domain-separation tag (fixed byte string for TIR hash)
  || tir_schema_version (length-prefixed)
  || canonicalization_version (length-prefixed)
  || source_revision (shared identifier, length-prefixed)
  || canonical CBOR bytes
  ```

- Every recorded hash is the record
  `{canonicalization_version, hash_algorithm, digest}`. SHA-256 (FIPS 180-4) is
  the default; BLAKE3 is an allowed alternative and the record names the
  algorithm. A bare digest with no version tuple is rejected.
- The TIR schema reserves the **generation ID** and **versioned export** fields
  from the first schema version, so the reloadable-unit contract of
  [DR-ARCH-D11](DR-ARCH-D11.md) and [DR-ARCH-D13](DR-ARCH-D13.md) is carried
  without a later breaking change.
- The `source_revision` field of TIR provenance and the source-revision field of
  the package manifest and lock record are the **same identifier**, shared with
  [DR-ARCH-D09](DR-ARCH-D09.md); one revision string names the same source state
  in both places.

The owning specification §7.1 and §7.2, the Index §3 row D-01 and the open
decisions plan row D-01 are updated in the same change record.

## Alternatives

- **A1 — Sea-of-nodes or an e-graph optimizer normal form as the canonical
  form.** Trade-off: one form serves both optimization and identity, but
  optimizer rewrites then change the canonical identity of semantically equal
  TIR and a hash cannot be stable across optimizer versions. Rejected because
  the canonical form must be semantic and optimizer-independent.
- **A2 — RFC 8785 canonical JSON as the hashed form.** Trade-off: readable and
  already used for review, but binds canonical bytes to IEEE 754 double
  semantics and UTF-16 key ordering, is larger on the corpus, and cannot carry a
  byte-oriented canonical encoding for binary payloads without an encoding
  wrapper. Rejected; JCS stays the review projection.
- **A3 — Protocol Buffers as the canonical encoding.** Trade-off: mature schema
  tooling, but protobuf serialization is not canonical, unknown fields defeat
  generic fingerprinting and field order is undefined. Rejected.
- **A4 — A project-defined canonical text format.** Trade-off: full control of
  the grammar, but a private format needs its own parser, conformance suite and
  security review with no independent implementer. Rejected.
- **A5 — A bare digest over canonical bytes with no version prefix or domain
  tag.** Trade-off: the shortest record, but a hash crossing schema versions,
  canonicalization versions or source revisions would compare equal, and the
  same digest could be replayed across hash contexts. Rejected.
- **A6 — BLAKE3 as the only algorithm, or SHA-256 only with no algorithm
  field.** Trade-off: a single algorithm is simpler, but BLAKE3 has a smaller
  independent deployment base and a fixed algorithm leaves no migration path.
  Rejected in favour of SHA-256 as default with `hash_algorithm` recorded and
  BLAKE3 allowed.
- **A7 — Add generation ID and versioned export fields later.** Trade-off:
  smaller first schema, but adding the reloadable-unit identity later changes
  canonical TIR and invalidates every recorded hash. Rejected; the fields are
  reserved from the first version.

## Test corpus

- Fixtures: one canonical TIR fixture per schema entity `TIR-01` to `TIR-16`;
  CBOR edge-case fixtures (shortest integer and length forms, binary16/binary32/
  binary64 floats, duplicate map keys, non-preferred encodings, unsorted map
  keys); a JCS projection fixture pair; a hash-input fixture with a fixed
  domain-separation tag, schema version, canonicalization version and source
  revision; generation-ID and versioned-export reservation fixtures; a shared
  source-revision fixture reused by the package lock record.
- Conformance test IDs: `TIR-HASH-01` (hash input is the tag, schema version,
  canonicalization version, source revision and canonical bytes; record carries
  `{canonicalization_version, hash_algorithm, digest}`), `TIR-HASH-02` (same
  semantic TIR yields the same digest on every host and build; a different
  version tuple never compares equal), `TIR-CBOR-01` (deterministic CBOR
  encoding of the fixture corpus; duplicate keys and non-preferred forms are
  rejected), `TIR-JCS-01` (JCS review projection round-trips semantic facts and
  is never accepted as canonical input), `TIR-21` (version fields present and
  supported), `TIR-23` (version-bound hash record is rejected when the version
  tuple differs), `LOAD-01` (generation ID and versioned export fields present
  in the first schema version).
- Commands: `python3 scripts/check-docs.py` and
  `python3 scripts/check-docs.py --self-test` for the documentation surface of
  this decision; the encoding, projection and hash suites run from the
  repository root once `spec/tir/` and the first TIR implementation exist.

## Agent task benchmark

`not_applicable`.

Reason: D-01 fixes the canonical TIR shape, the hashed encoding and the hash
record. It adds no source syntax, compiler diagnostic, patch surface or repair
loop of its own; the agent-facing TIR interface and the source-facing benchmark
corpus belong to the supported-subset and agent-surface decisions. The evidence
used instead is the fixture corpus, the CBOR and JCS edge-case suites and the
version-bound hash records in Test corpus.

## Implementation cost

- Parser: none directly; the parser produces semantic TIR input and the
  schema-aware validate operation of §5.1 canonicalizes it.
- Compiler: one deterministic CBOR encoder and a matching decoder with the
  strict duplicate-key and preferred-encoding checks; a JCS projector shared
  with the review path; reservation of the generation ID and versioned export
  fields in the first schema version.
- Verifier: one hash implementation per allowed algorithm and recomputation of
  the version-bound hash record; rejection of a non-canonical or unsupported
  version tuple.
- Documentation: one companion TIR schema artifact publication under `spec/tir/`
  carrying the canonical form, the encoding rules and the fixtures.

## Correctness and safety analysis

Static analysis of the encoding rules and a test observation on the fixture
corpus, stated with scope and assumptions.

- Scope: canonical TIR shape, the deterministic CBOR hashed form, the JCS review
  projection, the hash input formula, the hash record and the reserved
  generation fields. This decision does not define the concrete TIR field list,
  the VM bytecode format or the preservation mechanism for optimizer passes.
- Observation: separating the semantic canonical form from optimizer normal
  forms makes the hash stable across optimizer versions; the RFC 8949 core
  deterministic encoding fixes byte order and map ordering so two conforming
  encoders produce the same bytes; the domain tag, schema version,
  canonicalization version and source revision in the hash input make a
  cross-version or cross-revision comparison fail closed; one shared
  source-revision identifier lets the TIR hash and the lock record name the same
  source state.
- Assumptions: the fixture corpus covers every entity of the first schema
  version; a conforming CBOR encoder applies preferred serialization; the
  shared source-revision identifier is produced deterministically from the
  tracked source state; the digest algorithm is available in the host toolchain.
- Failure mode controlled: a hash compared across schema or canonicalization
  versions, a duplicate-key ambiguity resolved differently by two decoders, an
  optimizer rewrite silently changing canonical identity, and a later
  breaking change to TIR for the generation fields.

## Evidence link

- [RFC 8949, Concise Binary Object Representation (CBOR)](https://www.rfc-editor.org/rfc/rfc8949)
  — core deterministic encoding, preferred serialization, map-key ordering and
  duplicate-key behaviour.
- [RFC 8785, JSON Canonicalization Scheme (JCS)](https://www.rfc-editor.org/rfc/rfc8785)
  — canonical JSON rules and the IEEE 754 and UTF-16 constraints.
- [Protocol Buffers: serialization is not canonical](https://protobuf.dev/programming-guides/serialization-not-canonical/)
  — why protobuf is rejected as the canonical form.
- [MLIR Language Reference](https://mlir.llvm.org/docs/LangRef/) and the
  [Cranelift IR Reference](https://raw.githubusercontent.com/bytecodealliance/wasmtime/main/cranelift/docs/ir.md)
  — regions, blocks and typed SSA values without phi nodes.
- [FIPS PUB 180-4, Secure Hash Standard](https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.180-4.pdf)
  and [BLAKE3 specification paper](https://raw.githubusercontent.com/BLAKE3-team/BLAKE3-specs/master/blake3.pdf)
  — the default and allowed alternative digest algorithms.
- [TIR schema draft](../design/tir-schema-draft.md) — entity labels `TIR-01` to
  `TIR-16` and validation rules `TIR-17` to `TIR-24` used as input.
- [Open decisions plan](../plan/open-decisions.md) §3 and
  [decision record registry](README.md) — template and conventions.

## Blocked acceptance criteria

None of the acceptance criteria of [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md)
or [THEMIS-ARCH-LANG-001 §20](../../spec/architecture/themis-architecture-spec.md) is
blocked by D-01. The decision unblocks the TIR schema artifact, every `tir_hash`
field of the assurance and translator schemas, and the hash-stability fixtures of
the TIR schema publication procedure in [DR-ARCH-D10](DR-ARCH-D10.md).

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this
record. The project owner keeps the override and still decides any change to a DECIDED
value.
