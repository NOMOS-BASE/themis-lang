# DR-LDS-O08 — Error conversion mechanism: declared conversion relation as a coherent trait constraint, one explicit node, no blanket conversion and no implicit chains

```text
Record ID: DR-LDS-O08
Decision ID: O-08
Owning specification: THEMIS-LANG-LDS-001 §7.2, §19.1
Status: DECIDED
Gate: GATE-B
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if experiment E18 shows the trait-constraint arm has worse conversion-site error counts or repair iterations than the explicit-table or wrapper arms beyond the O-15 budget, if the coherence model of DR-LDS-O04 changes the orphan rule, overlap check or impl selection in a way that invalidates the single-relation lookup, if a direct relation with an explicit conversion chain cannot be expressed as separate nodes in TIR, or if a later proposal admits blanket or transitive implicit conversion on the error path.
```

## Decision

Status change: OPEN -> DECIDED.

- **Error conversion is a DECLARED CONVERSION RELATION expressed as a
  trait/interface constraint.** One conversion interface with a single declared
  conversion operation maps one source error type to a target error type. It
  follows the Rust-style trait model with the coherence rules of
  [DR-LDS-O04](DR-LDS-O04.md): orphan rule, overlap check, empty fundamental-type
  list, unique impl selection and generation-scoped impl identity.
- **Checked at the conversion site.** The conversion from source error type
  `E1` to target error type `E2` is legal only if exactly one declared conversion
  relation exists for the pair and its impl is coherent. A missing relation or
  an ambiguous (overlapping) relation is a compile error with a stable diagnostic
  naming both error types and the conversion site.
- **Recorded in TIR as ONE explicit conversion node.** The node is constructed at
  the conversion site by the O-07 propagation desugaring or by an explicit
  conversion expression. The relation identifier is part of the node and its
  canonical form enters the TIR hash.
- **NOT a blanket implicit `From::from`.** No single blanket impl may make every
  error type convertible to an arbitrary target, and no conversion is applied
  silently without a declared relation between the exact source and target pair.
- **NO implicit transitive chains.** Conversion lookup is exactly one declared
  relation step between source and target. If `A` converts to `B` and `B`
  converts to `C`, `A` is NOT implicitly convertible to `C` by the propagation
  operator; a chain must be written as explicit conversion steps (each recorded
  as its own node) or declared as a direct relation.
- **Conversion applies only to failure values on the error/`None` path of
  `Result`/`Option`.** There is no conversion of success values and no implicit
  conversion of ordinary values, consistent with the no-implicit-conversions
  rule of [DR-LDS-O14](DR-LDS-O14.md) and with the propagation desugaring of
  [DR-LDS-O07](DR-LDS-O07.md).

The owning specification §7.2 and §19.1, the Index §3 row O-08 and the open
decisions plan row O-08 are updated in the same change record.

## Alternatives

- **A1 — Explicit conversion table declared in the program (no trait).**
  Trade-off: simpler diagnostics maybe, but it adds another declaration form
  outside the trait system and duplicates the coherence and orphan machinery of
  [DR-LDS-O04](DR-LDS-O04.md); rejected in favour of the trait constraint.
- **A2 — Rust-style blanket implicit `From::from` applied by the propagation
  operator.** Trade-off: converts freely and shortens call sites, but it hides
  the conversion, blanket impls conflict with coherence, and transitive chains
  apply silently; rejected.
- **A3 — Wrapper per error at each call site.** Trade-off: maximally explicit,
  but high token cost at every call site; rejected as the default and kept as a
  benchmark arm.
- **A4 — Implicit transitive conversion chain.** Trade-off: convenient, but the
  conversion outcome depends on chain depth and makes diagnostics and the TIR
  hash unstable; rejected.
- **A5 — Source-written conversion function per call site.** Trade-off: no
  interface machinery and local control, but the relation is not declared once,
  coherence is uncheckable, and the conversion is repeated at every site; rejected.

## Test corpus

- Fixtures (created with the Stage B error-model suites): a positive fixture for
  a declared conversion relation accepted at a conversion site and recorded as
  one conversion node; a negative fixture for a missing relation naming both
  error types; a negative fixture for overlapping or ambiguous relations rejected
  under the coherence model of DR-LDS-O04; a negative fixture for a blanket
  conversion impl or implicit `From::from` form; a negative fixture where
  `A -> B` and `B -> C` exist and `A` is propagated into a `C` target, rejected
  as an implicit chain; a TIR fixture asserting one explicit conversion node and
  the relation identifier in the canonical TIR hash; a diagnostic fixture
  asserting the diagnostic points at the conversion site; a fixture for an
  explicit two-step chain recording two nodes; a negative fixture that conversion
  is not applied to success values or ordinary values.
- Conformance test IDs: `CONV-DECL-01` (declared relation accepted at conversion
  site and recorded as one conversion node), `CONV-MISSING-01` (missing relation
  rejected with stable diagnostic naming both types), `CONV-AMBIG-01`
  (overlapping/ambiguous relation rejected under DR-LDS-O04 coherence),
  `CONV-NO-BLANKET-01` (blanket conversion impl rejected, no implicit
  `From::from`), `CONV-NO-CHAIN-01` (`A->B->C` does not make `A` implicitly
  convertible to `C`), `CONV-NODE-01` (one explicit conversion node in TIR;
  relation id in canonical TIR hash), `CONV-SITE-01` (diagnostic points at the
  conversion site), plus the experiment `E18` arm.
- Commands: `python3 scripts/check-docs.py` and
  `python3 scripts/check-docs.py --self-test` for the documentation surface of
  this decision; the conversion suites run from the repository root once the
  parser, type checker and TIR exist.

## Agent task benchmark

Source-facing: this decision fixes how an agent declares error conversions and
the diagnostic it must repair at the conversion site, so it carries a benchmark
obligation under the experiment plan in
[the open decisions plan](../plan/open-decisions.md) §3.

- Corpus: the fixed, versioned O-15 benchmark corpus plus the error-conversion
  corpus and the fixture set above.
- Seeds and baseline: the fixed seeds and baseline recorded by O-15; the arms
  are the trait-constraint arm (this decision), the explicit-table arm (A1) and
  the wrapper arm (A3).
- Metrics (source-facing obligations, not measured yet): conversion-site errors,
  tokens written to declare relations versus an explicit conversion table,
  repair iterations, first-pass verification rate, and the AC-12 metric set,
  comparing the trait-constraint arm against the explicit-table and wrapper arms.
- Status: the runs occur in the E18 pilot and are report-only until O-15 freezes
  the thresholds after the pilot. No threshold is fixed in this record.

## Implementation cost

- Parser: low. One conversion interface declaration and its impls reuse the
  existing trait/interface syntax; concrete call syntax for an explicit
  conversion expression.
- Compiler: moderate. Single-relation lookup at the conversion site using the
  coherence machinery of O-04, rejection of missing, ambiguous and blanket impls,
  rejection of implicit transitive lookup, and construction of one conversion
  node with its relation identifier.
- Verifier: low. The verifier re-checks that each conversion node carries a
  coherent relation identifier and that conversion appears only on the failure
  path; the identifier enters the canonical TIR hash.
- Tooling: stable diagnostic codes for missing relation, ambiguous/overlapping
  relation, blanket impl, implicit chain and wrong conversion site, naming both
  error types and the conversion site (schema per
  [DR-LDS-D12](DR-LDS-D12.md)).

## Correctness and safety analysis

Static analysis of the single-step coherent conversion relation and its recorded
node, stated with scope and assumptions.

- Scope: declared error conversion relations at the conversion site, the one-node
  TIR record with relation identifier in the canonical hash, no blanket
  conversion, no implicit chain, failure-path-only conversion. The coherence
  model is governed by [DR-LDS-O04](DR-LDS-O04.md); propagation desugaring by
  [DR-LDS-O07](DR-LDS-O07.md); the closed subset by
  [DR-LDS-O14](DR-LDS-O14.md); diagnostics by [DR-LDS-D12](DR-LDS-D12.md).
- Observation: requiring exactly one declared relation for the exact source and
  target pair turns conversion into a lookup the checker performs and the
  verifier can re-derive from TIR; forbidding blanket impls and implicit chains
  removes the hidden conversion and the depth-dependent outcome; and recording
  one explicit node whose relation identifier enters the canonical hash makes the
  converted type and the conversion identity visible in the recorded artifact.
  Because conversion is limited to the failure path, success values and ordinary
  values never gain implicit conversions. Evidence kind: static analysis of the
  rules, with test observation planned on the listed fixtures and the E18 arms.
- Assumptions: the trait/interface coherence machinery of O-04 is available and
  its generation-scoped impl identity is recorded; the propagation desugaring of
  O-07 constructs the conversion node at the conversion site; TIR canonical
  hashing includes the node's relation identifier; the explicit conversion
  expression form exists in the published grammar.
- Failure mode controlled: a silent conversion not backed by a declared relation,
  a blanket impl converting arbitrary error types, an implicit transitive chain
  hiding repeated conversion, ambiguity from overlapping impls, and a conversion
  applied outside the failure path.

## Evidence link

- [The Rust Reference: Operator expressions](https://doc.rust-lang.org/reference/expressions/operator-expr.html)
  — `?` and `From::from` as the rejected blanket conversion of A2.
- [The Rust Reference: Implementations](https://doc.rust-lang.org/reference/items/implementations.html)
  — impls, orphan rule and coherence, the model this record reuses from
  [DR-LDS-O04](DR-LDS-O04.md).
- [Swift Evolution: Typed Throws (SE-0413)](https://github.com/swiftlang/swift-evolution/blob/main/proposals/0413-typed-throws.md)
  — typed error channels and explicit error-type declaration.
- [Zig documentation](https://ziglang.org/documentation/master/) — declared
  error sets and error coercion as background for explicit conversion.
- [DR-LDS-O04](DR-LDS-O04.md) — coherence model reused by the conversion
  lookup.
- [DR-LDS-O07](DR-LDS-O07.md) — propagation desugaring that constructs the
  conversion node.
- [DR-LDS-O14](DR-LDS-O14.md) — no implicit conversions and the V1 subset.
- [DR-LDS-O09](DR-LDS-O09.md) — panic is disjoint from the Result/Option channel.
- [DR-LDS-D12](DR-LDS-D12.md) — diagnostics schema for the stable codes.
- [Open decisions plan](../plan/open-decisions.md) §3 and
  [decision record registry](README.md) — template and conventions.

## Blocked acceptance criteria

While OPEN, O-08 blocked AC-06 of
[THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md),
the Stage B error-model exit, and the O-04-dependent conversion check. Closing
O-08 unblocks those references: the declared conversion relation, the one-node
TIR record, no blanket conversion and no implicit chain are fixed. The
conformance suites above, the O-04-dependent check and the `E18` measurement are
still required before the Stage B exit. O-04 is closed by
[DR-LDS-O04](DR-LDS-O04.md) and O-07 is closed by
[DR-LDS-O07](DR-LDS-O07.md).

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this
record. The project owner keeps the override and still decides any change to a DECIDED
value.
