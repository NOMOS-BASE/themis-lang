# DR-LDS-D31 — Cryptographic digest and keyed message authentication of `std.crypto.digest`: SHA-256 (FIPS 180-4) and HMAC-SHA-256 (RFC 2104) as the V1 algorithm suite

```text
Record ID: DR-LDS-D31
Decision ID: D-31
Owning specification: THEMIS-STDLIB-001 §10.2, §10.5; THEMIS-LANG-LDS-001 §11
Status: DECIDED
Gate: GATE-13
Date: 2026-12-31
Approver: maintainer
Revisit condition: Reopen if THEMIS-STDLIB-001 §10 is extended to algorithm agility or to further primitive families (a primitive selector set wider than SHA-256 and HMAC-SHA-256, a key-size or tag-size suite beyond the V1 bounds, a key-derivation function, a signature scheme or a block cipher), if a measured V1 requirement needs a digest or keyed-authentication algorithm other than SHA-256 and HMAC-SHA-256, if a published security result invalidates SHA-256 or HMAC-SHA-256, or if the language prerequisite for byte-slice access and integer bitwise operations fixed by the build plan changes the byte-slice interface on which this suite is defined.
```

## Decision

The cryptographic hash and keyed message authentication primitives of the
standard-library module `std.crypto.digest` are fixed for V1 to **SHA-256**
and **HMAC-SHA-256**.

- **Cryptographic hash: SHA-256 (FIPS 180-4).** The hash primitive computes
  the SHA-256 digest of a caller-supplied byte slice as fixed by
  [FIPS 180-4](https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.180-4.pdf).
  The input is an arbitrary-length byte slice; the output is a byte slice of
  exactly 32 bytes (256 bits). The digest primitive selector of the module is
  closed: the SHA-256 selector is the only V1 hash selector, and any other
  selector returns `STD-E-CRY-01` (unsupported primitive) under
  [THEMIS-STDLIB-001 §10.3](../../spec/stdlib/themis-stdlib.md).
- **Keyed message authentication: HMAC-SHA-256 (RFC 2104).** The keyed
  authentication primitive computes HMAC over a caller-supplied key and byte
  slice with SHA-256 as the underlying hash and the block size of SHA-256
  (64 bytes), exactly as fixed by
  [RFC 2104](https://www.rfc-editor.org/rfc/rfc2104): inner pad `0x36`
  repeated to the block size, outer pad `0x5c` repeated to the block size,
  and a key longer than the block size first hashed with SHA-256. The V1 key
  length accepted by the module is 0 to 64 bytes; a key outside that range
  returns `STD-E-CRY-02` (invalid key). The output is a byte slice of exactly
  32 bytes. The keyed-authentication primitive selector of the module is
  closed: the HMAC-SHA-256 selector is the only V1 selector, and any other
  selector returns `STD-E-CRY-01`.
- **Tag verification.** Authentication-tag verification recomputes
  HMAC-SHA-256 over the key and input and compares the result with the
  caller-supplied tag in constant time; the tag length accepted is exactly 32
  bytes, a different tag length returns `STD-E-CRY-03` (invalid input
  length), and a well-formed tag that does not match returns `STD-E-CRY-05`
  (authentication tag mismatch). Verification returns a `Result` value and
  does not abort ([THEMIS-STDLIB-001 §10.2](../../spec/stdlib/themis-stdlib.md);
  [DR-LDS-O09](DR-LDS-O09.md)).
- **The module stays pure source with no host symbol, no capability value and
  no host effect.** SHA-256 and HMAC-SHA-256 are deterministic computations
  over caller-supplied values, so `std.crypto.digest` is implemented in the
  standard-library source with an explicit allocator parameter for its output
  buffer and declares no host effect and no capability value
  ([THEMIS-STDLIB-001 §10.4](../../spec/stdlib/themis-stdlib.md)); this
  record adds no ABI symbol and no host runtime obligation.
- **The module surface is bounded to the suite fixed here.** The module
  provides exactly the cryptographic-hash, keyed-message-authentication and
  authentication-tag-verification families of
  [THEMIS-STDLIB-001 §10.2](../../spec/stdlib/themis-stdlib.md) with the one
  algorithm suite fixed here; algorithm agility, further hash families
  (SHA-512, SHA-3, BLAKE2, BLAKE3) and further keyed or signature families
  are post-V1 and need a new decision record. The concrete export names,
  parameter lists and `Result` error mapping of the module remain the design
  of [THEMIS-STDLIB-001 §10.2](../../spec/stdlib/themis-stdlib.md) and
  §10.5 and are not renamed by this record.
- **Language prerequisite is separate and is not waived.** The algorithm
  fixed here is computable in the standard-library source only once the
  language provides byte-slice access and integer bitwise operations with a
  bounded iteration construct; that prerequisite is recorded as an open item
  of the build plan (`BP-Q-11`) and as plan-level work, and this record does
  not narrow `STD-CRY-01` or accept a scalar stub as evidence for it.

No earlier decision is reopened. [DR-LDS-O13](DR-LDS-O13.md) (capability
model), [DR-ARCH-D13](DR-ARCH-D13.md) (standard-library clusters and
reloadable units), [DR-LDS-O09](DR-LDS-O09.md) (panic and termination
semantics) and [DR-LDS-D04](DR-LDS-D04.md) (memory model) keep their status
and value. The prior design choice of
[THEMIS-STDLIB-001 §10.2](../../spec/stdlib/themis-stdlib.md) that named no
concrete algorithm is satisfied through its own reopening condition: this
record is the decision record that fixes the algorithm suite.

The owning specification THEMIS-STDLIB-001 §10.2, §10.5 and §15, the Index
§3 row D-31, the registry table in [docs/decisions/README.md](README.md) and
the release-set documents are updated in the same change record.

## Alternatives

- **A1 — FNV-1a-64 as the V1 hash (the metadata metric used elsewhere in the
  project) and a keyed variant of it.** Trade-off: cheap, already implemented
  in the host runtime for module metadata, no standard dependency; but FNV-1a-64
  is a non-cryptographic checksum: it is not collision resistant, it has no
  keyed message-authentication construction with published security claims,
  and it does not satisfy the conformance statement "cryptographic hash and
  keyed message authentication ... authentication tag verification"
  ([THEMIS-STDLIB-001 §10.1, §10.5](../../spec/stdlib/themis-stdlib.md)).
  Rejected; a checksum MUST NOT be claimed as a cryptographic hash.
- **A2 — SHA-256 only, with no keyed message authentication and no tag
  verification.** Trade-off: one primitive and one published vector set; but
  the module inventory of
  [THEMIS-STDLIB-001 §10.1](../../spec/stdlib/themis-stdlib.md) requires
  keyed message authentication and tag verification in the same module, and
  `STD-CRY-02` has a tag-mismatch fixture, so the module would not close its
  own conformance rows. Rejected; the keyed pair is fixed together.
- **A3 — Leave the algorithm unfixed, as in the publication of part 2.**
  Trade-off: no new decision record and no new fixture vectors; but the
  reopening condition of
  [THEMIS-STDLIB-001 §10.2](../../spec/stdlib/themis-stdlib.md) exists
  precisely because a positive fixture for `STD-CRY-01` cannot state an
  expected value, two conforming implementations could return different
  bytes for the same input, and "cryptographic hash" would be an unbacked
  claim. Rejected; the suite is fixed before any module implementation.
- **A4 — A wider suite: SHA-512 or the SHA-3 / BLAKE2 families, with
  selectable primitives.** Trade-off: more choice and, for SHA-512 on some
  inputs, a higher security margin; but the V1 module is one bounded
  pure-source module whose conformance rows need one published vector pair,
  a wider suite multiplies the source-level implementation cost of the
  language prerequisite (64-bit and 128-bit state handling, more round
  constants), and no owning requirement asks for a selectable suite.
  Rejected for V1; a later decision record may extend the selector set.
- **A5 — Delegate the computation to a host runtime symbol instead of pure
  source.** Trade-off: the host hash would reuse native code and would avoid
  the source-level implementation; but it contradicts the pure-source
  classification of `std.crypto.digest`, adds a host symbol to the closed
  ABI symbol set and a new host runtime obligation, and makes the module's
  result depend on the host platform rather than on a published standard.
  Rejected; the module stays pure source.
- **A6 — SHA-256 and HMAC-SHA-256 as the fixed V1 suite, with the module
  pure source, the key acceptance range 0 to 64 bytes, a 32-byte tag and a
  constant-time comparison (chosen).** Trade-off: the smallest well-known
  pair with complete published test vectors (FIPS 180-4 and RFC 4231), one
  digest and one tag length, no host dependency and no ABI symbol; the cost
  is that the algorithm cannot be written in the standard-library source
  until language byte-slice primitives, integer bitwise operations and a
  bounded iteration construct exist. Accepted; the prerequisite is recorded
  as the build plan open item `BP-Q-11`.

## Test corpus

- Positive fixtures: the SHA-256 vector for the empty input
  (`e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`)
  and the SHA-256 vector for the ASCII input `abc`
  (`ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad`), both
  from the FIPS 180-4 published examples; the HMAC-SHA-256 vector of
  [RFC 4231](https://www.rfc-editor.org/rfc/rfc4231) test case 1 (key of 20
  bytes of `0x0b`, data `Hi There`, tag
  `b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7`) and
  test case 2 (key `Jefe`, data `what do ya want for nothing?`, tag
  `5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843`); a tag
  verification that accepts the matching tag.
- Negative fixtures: an unsupported digest or keyed-authentication selector
  returns `STD-E-CRY-01`; a key longer than 64 bytes returns `STD-E-CRY-02`;
  a tag whose length is not 32 bytes returns `STD-E-CRY-03`; a tag with one
  bit flipped returns `STD-E-CRY-05`; no case panics.
- Reloadable fixture: the module passes `LOAD-01` to `LOAD-05` of
  [DR-ARCH-D13](DR-ARCH-D13.md) like every standard-library module.
- Conformance test IDs: `STD-CRY-01` (positive hash, keyed message
  authentication and tag verification), `STD-CRY-02` (negative codes and the
  tag-mismatch case), `STD-CRY-03` (reloadable unit). The fixtures are built
  in the module card of `std.crypto.digest`, which depends on the language
  prerequisite recorded as `BP-Q-11`; this record fixes the expected bytes so
  the positive fixture has a published oracle.
- Commands: `python3 scripts/check-docs.py` and
  `python3 scripts/check-docs.py --self-test` for the documentation surface
  of this decision; the module fixtures run from the repository root once
  the module and its language prerequisite exist.

## Agent task benchmark

`not_applicable`.

Reason: D-31 fixes the algorithm suite of an existing pure-source
standard-library module. It adds no source syntax, no diagnostic, no repair
surface and no new source-facing obligation, so no agent task benchmark
exists for it. The evidence used instead is the published test vectors and
the `STD-CRY-01` to `STD-CRY-03` fixtures of Test corpus; the agent benchmark
metrics and thresholds remain OPEN under O-15.

## Implementation cost

- Parser: none; no source syntax is added.
- Compiler and verifier: none; the algorithm is standard-library source and
  adds no TIR construct, diagnostic or verifier rule.
- Standard library: the SHA-256 and HMAC-SHA-256 definitions are pure source
  and need byte-slice length, index, slice and concatenation, integer
  bitwise operations with defined wrapping semantics and a bounded iteration
  construct; those language prerequisites are the cost driver and are
  recorded as the build plan open item `BP-Q-11`. Once they exist, the module
  cost is the SHA-256 message schedule and compression function, the HMAC
  ipad/opad wrapping and the constant-time comparison over 32-byte tags.
- ABI and host runtime: none; no host symbol, no capability value and no
  runtime state are added.

## Correctness and safety analysis

Test observation against published vectors, stated with scope and
assumptions. This is not a proof.

- Scope: the identity and parameters of the V1 algorithm suite of
  `std.crypto.digest` (SHA-256 and HMAC-SHA-256), the closed primitive
  selectors, the key acceptance range of 0 to 64 bytes, the 32-byte tag
  length, the constant-time tag comparison and the error-code mapping of
  [THEMIS-STDLIB-001 §10.3](../../spec/stdlib/themis-stdlib.md). Source-level
  performance, side-channel behaviour of the host and the state of
  non-selected algorithms are outside this record.
- Observation: with the extracted language primitives, the module reproduces
  the published FIPS 180-4 SHA-256 vectors and the published RFC 4231
  HMAC-SHA-256 vectors, accepts the matching tag and returns the mapped
  codes for an unsupported selector, an invalid key length, an invalid tag
  length and a mismatching tag.
- Static analysis: none beyond the conformance-ID mapping; the result of the
  primitive is a deterministic function of its inputs fixed by public
  standards, so two conforming implementations MUST return equal bytes for
  equal inputs and the module is in the "tested" assurance status of
  [THEMIS-ASSURANCE-SPEC-001 §4].
- Assumptions: the FIPS 180-4 and RFC 2104 definitions are the authoritative
  descriptions of the two primitives; the RFC 4231 vectors describe
  HMAC-SHA-256; the language prerequisite `BP-Q-11` is implemented before
  the module card; the module remains pure source with no host symbol.
- Failure modes controlled: a non-cryptographic checksum presented as a
  cryptographic hash; an unverified or partially compared tag accepted as a
  match; a wrong tag length, key length or primitive selector accepted; a
  diverging expected value between implementations; a module result that
  depends on the host platform.

## Evidence link

- [FIPS 180-4 — Secure Hash Standard (SHS)](https://nvlpubs.nist.gov/nistpubs/FIPS/NIST.FIPS.180-4.pdf)
  — the SHA-256 definition and the published example digests.
- [RFC 2104 — HMAC: Keyed-Hashing for Message Authentication](https://www.rfc-editor.org/rfc/rfc2104)
  — ipad/opad construction, block-size key normalization and the hash-for-long-key rule.
- [RFC 4231 — Identifiers and Test Vectors for HMAC-SHA-2](https://www.rfc-editor.org/rfc/rfc4231)
  — published HMAC-SHA-256 test vectors.
- [THEMIS-STDLIB-001 §10](../../spec/stdlib/themis-stdlib.md) — module
  inventory, API surface requirements, error codes, capability and effect
  requirements and conformance IDs of the Crypto cluster.
- [THEMIS-LANG-LDS-001 §11](../../spec/language/themis-language-design-spec.md)
  — the standard-library requirement bullet "Cryptography".
- Decision records [DR-ARCH-D13](DR-ARCH-D13.md) (standard-library clusters
  and reloadable units), [DR-LDS-O13](DR-LDS-O13.md) (capability model),
  [DR-LDS-O09](DR-LDS-O09.md) (failure as an explicit `Result` without
  abort); the [open decisions plan](../plan/open-decisions.md) §3 and the
  [decision record registry](README.md).

## Blocked acceptance criteria

No acceptance criterion of [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md)
or [THEMIS-ARCH-LANG-001 §20](../../spec/architecture/themis-architecture-spec.md)
is blocked by D-31. The record closes the algorithm precondition of the
positive fixture `STD-CRY-01` and the negative fixture `STD-CRY-02`, and it
records in the same place that those fixtures still need the language
prerequisite tracked as the build plan open item `BP-Q-11`; O-15 remains OPEN
and is not closed by this record.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of
this record. The project owner keeps the override and still decides any
change to a DECIDED value.
