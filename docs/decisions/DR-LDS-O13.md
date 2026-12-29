# DR-LDS-O13 — Capability grant, attenuation and revocation model: linear capabilities, seL4-style derivation record, lexical revocation in V1, non-attenuable root grants for process control, FFI and devices

```text
Record ID: DR-LDS-O13
Decision ID: O-13
Owning specification: THEMIS-LANG-LDS-001 §8.2, §19.1
Status: DECIDED
Gate: GATE-B
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if the WP-02 capability negative corpus cannot separate a narrowed capability from a re-acquired one in the derivation record, if an E18 standard-library API cannot be expressed without a runtime revoke on the derivation tree, if the O-09 live-linear panic rule cannot be checked for capability values, if a post-V1 in-flight revocation semantics is adopted, or if an effect/capability obligation row of the verifier scope (D-03) is reshaped.
```

## Decision

Status change: OPEN -> DECIDED.

The V1 capability and authority model is fixed as follows.

- **Capabilities are linear values passed explicitly; there is no ambient
  authority.** A capability is an unforgeable authority value, not a plain
  record. It is owned by exactly one binding, moved on surrender, consumed
  exactly once, cannot be duplicated and cannot be acquired out of thin air.
  The linearity obligations follow the linear-resource rules of
  [THEMIS-LANG-LDS-001 §6.2](../../spec/language/themis-language-design-spec.md)
  and the V1 subset of [DR-LDS-O14](DR-LDS-O14.md); the no-ambient-authority
  rule forbids any implicit network, filesystem, process, device or privileged
  operation. Any privilege is reachable only through a capability value that is
  present on the call path and declared in the callee's signature.
- **A capability grant originates at a declared boundary.** Every grant starts
  at a declared boundary: a module boundary, a program entry point or an
  explicit grant operation. A grant is a root grant or a derived capability;
  every capability carries a parent link and a rights set in canonical TIR.
  The origin grant is the root of every derivation chain.
- **Attenuation mints a new capability and records its parent link and a rights
  subset (seL4-style derivation record).** An attenuation step produces a new
  capability whose rights are a subset of the parent's rights (never a
  superset) and whose derivation record names its parent capability. The
  derivation chain is traceable to the origin grant, is recorded in canonical
  TIR as a derivation record, and is re-derivable by the independent verifier
  from TIR without trusting compiler output. Attenuation is explicit and
  declared; there is no implicit narrowing, no implicit re-acquisition of a
  wider capability, and no right may be added at any derivation step. A
  derivation record that cannot be traced to an origin grant is rejected.
- **Revocation is lexically scoped in V1.** The lifetime of a capability is
  bounded by its lexical region/scope; leaving the scope revokes the derived
  capability with it and no capability value escapes past the region it was
  granted in (the region-escape rule of
  [DR-LDS-O06](DR-LDS-O06.md)). Runtime revocation on the derivation tree is
  post-V1 and is not part of V1; its in-flight-operation semantics is recorded
  under Correctness and safety analysis below.
- **Process control, FFI and devices are granted only as non-attenuable root
  grants with an audit marker.** Process control, foreign-function calls and
  device access are exactly the authority classes that escape a capability
  sandbox; they are granted only as root grants that cannot be attenuated, and
  every such root grant carries an explicit audit marker recorded in canonical
  TIR. A derived (attenuated) capability of a root grant is rejected, and a
  root grant of one of these three classes without an audit marker is rejected.
- **A function declares the capability requirement in its canonical semantics.**
  An access that requires a capability not present on the call path is
  rejected at compile and verification time. An operation whose authority the
  compiler cannot establish is recorded with the TIR analysis coverage marker
  that distinguishes "capability absent" from "capability analysis partial"
  ([THEMIS-LANG-LDS-001 §8.2; §15](../../spec/language/themis-language-design-spec.md));
  partial analysis is reported as `unknown` or `unsupported`, never as
  "absent". No runtime check substitutes for a failed static authority
  obligation.
- **Interaction with O-09 (panic path).** Linear values and capabilities are
  not promised destructor cleanup on the panic path; under
  [DR-LDS-O09](DR-LDS-O09.md) abort is the default termination behavior and
  releases no linear value or capability, and a capability value is treated
  exactly like any other linear value: **a panic site reachable while a
  capability value is live is a compile-time error** (strict option (b) of
  O-09). No capability destructor or revocation runs on abort; release falls
  to the host/OS. This record adds no exception to the O-09 rule.
- **Effect sets stay explicit with call-site inclusion; no handler is added.**
  Effect sets and capabilities are related but distinct: an effect is an
  operation category of §8.1, a capability authorizes a declared effect. The
  call-site inclusion rule of §8.1 is unchanged and the V1 subset of
  [DR-LDS-O14](DR-LDS-O14.md) admits no user-defined effect handlers and no
  row-polymorphic or Boolean effect inference. This record adds no handler and
  no effect-discharge construct: an operation that requires an effect outside
  the caller's declared effect set is rejected, and an operation that requires
  a capability not present on the call path is rejected.

The owning specification §8.2 and §19.1, the Index §3 row O-13, the open
decisions plan row O-13 and the registry table in
[docs/decisions/README.md](README.md) are updated in the same change record.

## Alternatives

- **A1 — Capability as an ordinary record plus a static check only.** Trade-off:
  a record is easy to copy, serialize and pass around, but a record has no
  ownership rule, so duplication and out-of-thin-air fabrication are not
  prevented and authority becomes ambient once any record value can be copied.
  Rejected; the linear value is the value representation that carries the
  four capability properties (destroyed, surrendered by passing, not
  duplicable, not acquirable from thin air).
- **A2 — Effect sets only, with no capability values.** Trade-off: one mechanism
  instead of two, fewer types to check, but an effect set names a category and
  cannot express authority to a specific object, cannot be attenuated to a
  rights subset and cannot name an origin grant or an audit marker. Rejected;
  capabilities stay explicit values and effect sets remain the operation
  categories.
- **A3 — Runtime revocation on the derivation tree in V1.** Trade-off: matches
  seL4 `Revoke` and lets a server restore sole authority, but no source found
  gives a language-level semantics for an operation already in flight with a
  revoked capability, and the derivation tree plus in-flight tracking widens
  the first verifier's obligation set. Rejected for V1; revocation is lexical
  and runtime revoke is post-V1.
- **A4 — Attenuation as implicit narrowing without a derivation record.**
  Trade-off: less TIR metadata, but the derivation chain to the origin grant
  is lost, a narrowed capability cannot be distinguished from a re-acquired
  one, and the verifier cannot re-derive that rights never widen. Rejected;
  every attenuation step records the parent link and the rights subset.
- **A5 — Capabilities implemented as a per-thread privilege level (Deno-style).**
  Trade-off: a cheap coarse boundary, but every module on the same thread
  shares one privilege level, module-level differences are impossible
  in-process, and the runtime flag is ambient authority. Rejected; explicit
  capability values on the call path are required.
- **A6 — Attenuable process, FFI and device grants with a generic capability
  type.** Trade-off: one uniform model, but a host subprocess or native FFI
  code escapes the sandbox once granted, so an attenuated form would suggest a
  guarantee that does not exist. Rejected; those three classes are
  non-attenuable root grants with an audit marker.

## Test corpus

- Fixtures: the positive and negative authority corpus in
  `tests/effects/` created in WP-02 and extended in WP-07 (parser and type
  checker), WP-08 and WP-09 (semantic checks) and WP-15 (verifier):
  - derivation fixtures: an origin grant and a chain of attenuations whose
    derivation records trace to the root; a chain that does not trace to an
    origin is rejected;
  - attenuation fixtures: a rights subset is accepted; a superset or an added
    right at any step is rejected; a narrowed capability is distinguishable
    from a re-acquired capability in the derivation record;
  - lexical revocation fixtures: a capability used inside the scope that
    granted it passes; escape past the region it was granted in is rejected
    and the capability is revoked with the scope;
  - root-grant audit fixtures: process-control, FFI and device grants carry an
    audit marker and are non-attenuable; a derived capability of such a grant
    and a root grant without an audit marker are rejected;
  - no-ambient-authority fixtures: a privileged operation with no capability on
    the call path is rejected; a capability value copied, used twice or
    fabricated is rejected by the linearity rule;
  - panic-path fixtures: a panic site reachable while a capability value is
    live is rejected at compile time (consistent with DR-LDS-O09);
  - coverage-marker fixtures: the four cells absent / partial / unsupported /
    unknown for capability analysis, with partial never reported as absent.
- Conformance test IDs: `CAP-GRANT-01` (origin grant at a declared boundary),
  `CAP-LINEAR-01` (linear capability: consumed once, no copy, no fabrication),
  `CAP-NO-AMBIENT-01` (no ambient authority), `CAP-ATTEN-01` (attenuation mints
  a new capability with a rights subset), `CAP-DERIV-01` (parent link and
  derivation record traceable to the origin grant), `CAP-REVOKE-01` (lexical
  revocation: capability does not escape its region), `CAP-ROOT-01` (process
  control, FFI and devices only as non-attenuable root grants), `CAP-AUDIT-01`
  (audit marker on every non-attenuable root grant), `CAP-PANIC-01` (panic site
  with a live capability rejected under DR-LDS-O09), `CAP-COVERAGE-01` (absent
  versus partial coverage marker), and the AC-04 effect and capability
  negative suite.
- Commands: `python3 scripts/check-docs.py` and
  `python3 scripts/check-docs.py --self-test` for the documentation surface of
  this decision; the authority corpus runs from the repository root once the
  parser, type checker and verifier exist.

## Agent task benchmark

Source-facing: the benchmark is the obligation E18 pilot together with the
authority-flow negative fixtures, run on the O-15 corpus in the E18 pilot;
thresholds frozen later in the O-15 decision record.

- Corpus: the fixed, versioned O-15 benchmark corpus across its strata.
- Seeds and baseline: the fixed seeds and baseline recorded by O-15.
- Metrics: the AC-12 metric set (first-pass parse rate, first-pass verification
  success, generation tokens, context size, repair iterations, regression
  rate, build time and verification cost) reported for the capability tasks,
  plus the first-pass rate and repair iterations of the authority-flow negative
  fixtures: number of calls rejected for a missing capability, number rejected
  for an effect outside the caller's declared set, number of attenuation steps
  that widen rights or lose the parent link, and number of root grants missing
  an audit marker.
- Status: report-only until O-15 freezes the thresholds; the authority-flow
  negative fixtures must exist in the WP-02 fixture inventory before the Stage A
  exit can be claimed. No published measurement of agent-authored code under
  explicit capability values was located; confidence in the explicit-value
  model for agents is a design hypothesis, not an empirical result.

## Implementation cost

- Parser: low. Capability values, grants, attenuation steps and root-grant
  declarations reuse the existing signature and expression grammar; the exact
  token spelling stays with grammar decision O-01 (OPEN) under L-03.
- Compiler: moderate to high. Linearity checking for capability values reuses
  the linear-resource checker fixed by the V1 subset; the type checker adds
  capability requirements to signatures, the call-site authority check, the
  attenuation rights-subset check, the parent-link and origin-trace check, the
  non-attenuable root-grant rule and the audit-marker check on root grants. The
  panic-path check for live capability values reuses the DR-LDS-O09 rule.
- Verifier: moderate. The independent verifier re-derives capability presence
  on the call path, the derivation records and rights subsets, the root-grant
  audit markers and the analysis coverage markers from canonical TIR; the
  derivation record representation in canonical TIR is the main new obligation
  and its compact encoding is a WP-07/WP-15 cost to measure.
- Standard library and toolchain: library APIs thread capability values
  explicitly; boundary grants are declared at program entry, module boundaries
  and the FFI/device boundary; the authority corpus is maintained from WP-02
  onward.

## Correctness and safety analysis

Static analysis of the selected model, stated with scope and assumptions; the
planned test observations are the fixtures of the Test corpus section.

- Scope: the V1 capability and authority model of §8.2 within the closed V1
  subset of DR-LDS-O14. Surface syntax is fixed separately by L-05 and O-01;
  region and allocator syntax by O-06; linear-resource checking by the V1
  subset; the panic-path rule by DR-LDS-O09; memory-model ordering by D-04;
  the verifier obligation division by D-03 (OPEN).
- Threat model: the model protects against a program or library obtaining
  authority it was not granted (ambient authority or forged capability),
  against duplication or retention of authority past its scope, against an
  attenuation step that silently widens rights, and against a root grant that
  is attenuated or granted without an audit trail. It does not protect against
  a host that grants a legitimate non-attenuable root grant: capability safety
  ends at the host boundary, and once process control, FFI or device authority
  is legitimately granted, native code or a subprocess escapes the in-language
  sandbox. Deno's per-thread privilege model and the escape hatches of
  subprocess and FFI are the observed precedent for this boundary.
- Static analysis: linearity makes duplication and out-of-thin-air fabrication
  of capability values rejectable; the declared-boundary grant rule makes
  every grant traceable to an origin; the rights-subset rule at each
  attenuation step and the origin-trace rule together establish by induction
  on the derivation chain that a derived capability never holds a right its
  origin grant did not hold; the non-attenuable rule and the audit marker make
  process-control, FFI and device authority visible and non-derivable; the
  lexical lifetime rule bounds authority by the region that granted it. The
  coverage marker makes partial analysis reportable, never "absent". A
  program whose analysis is outside the verifier fragment is reported
  `unsupported`, not `absent`.
- In-flight semantics when runtime revocation is added post-V1: lexical
  revocation has no in-flight problem because the capability cannot outlive
  its scope. A runtime `revoke` on the derivation tree is post-V1 and needs
  its own decision record; the question it must answer, and which no source in
  the authority research located a language-level answer for, is what happens
  to an operation already executing with a revoked capability: whether it is
  allowed to complete, whether it observes a revoked state, and what
  synchronization orders revocation against an in-flight invocation. seL4
  `Revoke` deletes derived capabilities; it does not describe cancelling an
  in-flight invocation. A post-V1 design MUST state those semantics before
  runtime revoke is admitted; V1 deliberately defers the problem.
- Assumptions: the WP-02 fixture inventory is produced as committed; the
  independent verifier re-derives the derivation record from canonical TIR;
  the host boundary grants root authority only with an audit marker; the O-15
  corpus and E18 pilot run on the fixed corpus and seeds.
- Failure mode controlled: an ambient privileged operation, a copied or forged
  capability, a right widened through attenuation, a lost parent link, a
  capability escaping its grant scope, an attenuated process/FFI/device grant,
  a root grant without an audit marker, a panic site with a live capability,
  and capability analysis reported as absent when it was partial.

## Evidence link

- [seL4 Reference Manual 17.0.0](https://sel4.systems/Info/Docs/seL4-manual-17.0.0.pdf)
  — capability derivation tree, mint with a rights subset, `Revoke` removing
  derived capabilities (the derivation-record model; revoke deferred post-V1).
- [The Austral Language Specification](https://austral-lang.org/spec/spec.html)
  — capabilities as linear values: destroyed, surrendered by passing, not
  duplicable, not acquirable from thin air; return with unconsumed linear
  values rejected.
- [Deno Docs — Security and permissions](https://docs.deno.com/runtime/fundamentals/security/)
  — deny-by-default sandbox, one privilege level per thread, subprocess and FFI
  escape hatches (basis for non-attenuable root grants and the host boundary).
- [wasi.dev — Security](https://wasi.dev/security)
  — capability-based deny-by-default host grant model at a declared boundary.
- [Themis Architecture Specification §7 and §11](../../spec/architecture/themis-architecture-spec.md)
  and [DR-ARCH-D13](DR-ARCH-D13.md) — TIR as semantic authority and the host
  boundary that bounds capability safety.
- [DR-LDS-O14](DR-LDS-O14.md) — explicit effect sets, linear capabilities and
  boundary grants in the closed V1 subset.
- [DR-LDS-O09](DR-LDS-O09.md) — abort path, no cleanup promise for linear
  values or capabilities, and the live-linear panic compile-time error.
- [DR-LDS-O06](DR-LDS-O06.md) — lexical region blocks and region-escape
  rejection that bound lexical revocation.
- [Open decisions plan](../plan/open-decisions.md) §3 and
  [decision record registry](README.md) — template and conventions.

## Blocked acceptance criteria

While OPEN, O-13 blocked AC-04 of
[THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md)
("Effects and capabilities are represented and checked": a callee effect
outside the caller's declared effect set is rejected, an access without the
required capability on the call path is rejected, and TIR records effect sets
and capability analysis coverage markers), the Stage B exit, and the
error-path coverage definition D-16 that references O-13 (D-16 remains OPEN
and is not closed by this record). Closing O-13 unblocks AC-04: the capability
grant, attenuation, lexical revocation and root-grant audit rules are fixed
and mapped to the `CAP-*` conformance IDs. AC-04 still requires the negative
corpus and `SUB-CAP-01` suite themselves to pass.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of
this record. The project owner keeps the override and still decides any change
to a DECIDED value.
