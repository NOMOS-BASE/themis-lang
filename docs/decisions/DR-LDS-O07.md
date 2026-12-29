# DR-LDS-O07 — Result propagation syntax: postfix operator on Result and Option only, fixed match desugaring with one named conversion node

```text
Record ID: DR-LDS-O07
Decision ID: O-07
Owning specification: THEMIS-LANG-LDS-001 §7.2, §19.1
Status: DECIDED
Gate: GATE-B
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if experiment E18 shows the operator arm increases conversion-site errors or repair iterations beyond the O-15 budget compared with the match-only baseline arm, if the fixed desugaring cannot be represented as canonical TIR identical to the explicit match apart from source span, if the grammar decision O-01 changes the closed operator set or punctuation allowlist in a way that removes the postfix form, or if a later proposal widens propagation to ControlFlow, Poll or user-defined types.
```

## Decision

Status change: OPEN -> DECIDED.

- **Postfix propagation operator accepted only on `Result<T,E>` and `Option<T>`
  operands.** The operator is accepted only on a `Result<T,E>` value or an
  `Option<T>` value. It is NOT accepted on `ControlFlow`, on `Poll`, or on any
  other type in V1; use on any other type is rejected with a stable diagnostic
  naming the operand type. Those types are outside the closed subset of
  [DR-LDS-O14](DR-LDS-O14.md).
- **Allowed only inside a function whose declared result type matches the
  propagated operand.** Propagating `Result<T,E>` requires the enclosing
  function to declare a `Result` return whose success type matches `T` and whose
  error type the conversion relation of [DR-LDS-O08](DR-LDS-O08.md) can produce.
  Propagating `Option<T>` requires an `Option` return with matching `T`. A
  mismatch is a compile error with a distinct stable diagnostic per case: one
  diagnostic for a wrong operand type, one for a return-type mismatch, and one
  for conversion-required at the conversion site.
- **TIR desugaring is fixed.** The operator desugars to an explicit `match` on
  the operand: the success/`Some` branch binds the value and continues, and the
  failure/`None` branch returns the residual through exactly ONE explicit named
  conversion node (node kind `convert` with the declared conversion relation
  identifier recorded) before the return. There is no implicit carrier
  construction and no hidden control flow. Failure paths are recorded in TIR for
  every branch, satisfying AC-06 failure-path records. The desugaring is pure
  surface sugar: code written with the operator and the equivalent explicit
  `match` lower to the same canonical TIR apart from source span.
- **No question-mark operator on `ControlFlow` or `Poll` in V1.** Those types are
  outside the closed subset of [DR-LDS-O14](DR-LDS-O14.md) and gain no
  propagation operator.
- **How the exact lexical spelling is fixed.** The ASCII token spelling of the
  postfix operator follows the closed operator set and punctuation allowlist of
  the grammar decision (O-01 / L-05, OPEN) within the ASCII-only source policy
  (L-03, DECIDED, not reopened here). This record fixes the operator's semantics,
  operand set, desugaring and TIR node shape only; it does not pick the token
  spelling.

The owning specification §7.2 and §19.1, the Index §3 row O-07 and the open
decisions plan row O-07 are updated in the same change record.

## Alternatives

- **A1 — Explicit propagate keyword.** Trade-off: clearer at every site, but it
  repeats tokens at every call site and adds a keyword to the closed grammar;
  rejected in favour of the postfix operator.
- **A2 — Match-only with no operator.** Trade-off: maximally explicit and already
  in the language, but highest token and repair cost on the agent corpus;
  rejected as the default and kept as the benchmark baseline arm.
- **A3 — Rust's wider type list including `ControlFlow` and `Poll`.** Trade-off:
  more generic, but it pulls async and `Poll` machinery outside V1 and widens
  the checker; rejected for V1.
- **A4 — Allow the operator on any type implementing a Try-like interface.**
  Trade-off: extensible user-defined propagation, but it opens user-defined
  control flow outside the closed subset and hides the return path behind
  arbitrary code; rejected.
- **A5 — Unchecked rethrow.** Trade-off: shortest implementation, but the
  failure path would carry no declared conversion relation and no recorded TIR
  failure path, so an independent verifier could not re-derive the residual
  type; rejected.

## Test corpus

- Fixtures (created with the Stage B error-model suites): positive fixtures for
  the operator on `Result<T,E>` and on `Option<T>` with a matching declared
  return; a negative fixture for the operator on `ControlFlow`; a negative
  fixture for the operator on `Poll`; a negative fixture for the operator on a
  non-`Result`/`Option` type; a negative fixture where the enclosing declared
  return type does not match the propagated operand; a comparison fixture where
  the operator form and the equivalent explicit `match` lower to identical
  canonical TIR apart from source span; a TIR fixture asserting exactly one
  named conversion node on the failure path; a TIR fixture asserting one
  failure-path record per branch; a diagnostic fixture asserting the diagnostic
  names the operand type and the enclosing return type.
- Conformance test IDs: `PROP-RES-01` (accepted on `Result` and `Option` with
  matching declared return), `PROP-TYPE-01` (rejected on `ControlFlow`/`Poll`
  and non-`Result`/`Option`), `PROP-MATCH-01` (rejected when the enclosing
  declared return type does not match), `PROP-DESUGAR-01` (operator form and
  explicit match lower to identical canonical TIR), `PROP-NODE-01` (exactly one
  named conversion node on the failure path), `PROP-FAILPATH-01` (failure-path
  record per branch in TIR), `PROP-SPAN-01` (diagnostic names operand and
  enclosing return type), plus the experiment `E18` arm.
- Commands: `python3 scripts/check-docs.py` and
  `python3 scripts/check-docs.py --self-test` for the documentation surface of
  this decision; the propagation suites run from the repository root once the
  parser, type checker and TIR exist.

## Agent task benchmark

Source-facing: this decision fixes a propagation form agents will write at every
fallible call site and the diagnostic they must repair on a mismatch, so it
carries a benchmark obligation under the experiment plan in
[the open decisions plan](../plan/open-decisions.md) §3.

- Corpus: the fixed, versioned O-15 benchmark corpus plus the propagation-form
  corpus and the fixture set above.
- Seeds and baseline: the fixed seeds and baseline recorded by O-15; the
  baseline arm is the match-only form of A2 and the treatment arm is the postfix
  operator.
- Metrics (source-facing obligations, not measured yet): tokens per handled
  failure, first-pass verification rate, count of conversion-site errors, repair
  iterations, and the AC-12 metric set, comparing the operator arm against the
  match-only arm.
- Status: the runs occur in the E18 pilot and are report-only until O-15 freezes
  the thresholds after the pilot. No threshold is fixed in this record.

## Implementation cost

- Parser: low. One postfix operator token within the closed operator set; the
  spelling follows O-01 (OPEN).
- Compiler: moderate. Operand-set restriction to `Result`/`Option`, declared
  return-type matching, distinct diagnostics for wrong operand type, return
  mismatch and conversion-required, and the fixed match desugaring before TIR.
- Verifier: low to moderate. The verifier re-checks the recorded failure-path
  records and the single named conversion node from TIR; canonical TIR equality
  with the explicit match makes the desugaring checkable without re-running
  sugar.
- Tooling: stable diagnostic codes for wrong operand type, return-type mismatch
  and conversion-required, with operand type, enclosing return type and
  conversion site in the diagnostic (schema per [DR-LDS-D12](DR-LDS-D12.md)).

## Correctness and safety analysis

Static analysis of the operand set, the return-type match obligation and the
fixed match desugaring, stated with scope and assumptions.

- Scope: postfix propagation on `Result<T,E>` and `Option<T>` only, matching
  declared return types, the fixed match desugaring with one named conversion
  node, failure-path records in TIR, and no operator on `ControlFlow`/`Poll`.
  Error conversion relations are governed by [DR-LDS-O08](DR-LDS-O08.md); the
  closed subset by [DR-LDS-O14](DR-LDS-O14.md); diagnostics by
  [DR-LDS-D12](DR-LDS-D12.md); token spelling by O-01 (OPEN).
- Observation: restricting the operand set to `Result` and `Option` keeps the
  operator out of async and user-defined control flow, so every propagation site
  lowers to a match with a return on the failure branch; tying propagation to a
  matching declared return type makes the residual type checkable at the
  function boundary; and the fixed desugaring into one named `convert` node
  before the return means the failure path is explicit in TIR and an independent
  verifier re-derives it without trusting hidden control flow. Operator form and
  explicit match share canonical TIR apart from spans, so the sugar cannot change
  program meaning. Evidence kind: static analysis of the rules, with test
  observation planned on the listed fixtures and the E18 arm.
- Assumptions: the grammar decision fixes the ASCII token spelling within the
  closed operator set without changing the operand set or desugaring; the
  conversion relation of O-08 is available at the conversion site; TIR records
  one `convert` node with the relation identifier and one failure-path record per
  branch; the O-15 corpus and seeds exist before thresholds are frozen.
- Failure mode controlled: hidden control flow or implicit carrier construction
  on the failure path, propagation on `ControlFlow`/`Poll` or user-defined types
  widening the checker, a mismatched return type silently accepted, a failure
  path with more than one conversion node, and operator form diverging from the
  explicit match in canonical TIR.

## Evidence link

- [The Rust Reference: Operator expressions](https://doc.rust-lang.org/reference/expressions/operator-expr.html)
  — the `?` operator desugaring and its `From::from` conversion on the failure
  path (alternative A3 and the rejected blanket conversion of A2/A4 background).
- [The Rustonomicon: Unwinding](https://doc.rust-lang.org/nomicon/unwinding.html)
  — panic versus the ordinary `Result` channel, background for keeping
  propagation off the panic path (cross-reference [DR-LDS-O09](DR-LDS-O09.md)).
- [Zig documentation](https://ziglang.org/documentation/master/) — `try` and
  `catch` as explicit propagation forms (alternative A2 background).
- [The Austral Language Specification](https://austral-lang.org/spec/spec.html)
  — explicit error handling in a linear-capability language (alternative A1/A2
  background).
- [DR-LDS-O08](DR-LDS-O08.md) — error conversion relation recorded in the
  `convert` node.
- [DR-LDS-O09](DR-LDS-O09.md) — panic is disjoint from the Result/Option channel.
- [DR-LDS-O14](DR-LDS-O14.md) — V1 supported subset excluding `ControlFlow`/`Poll`.
- [DR-LDS-O04](DR-LDS-O04.md) — coherence model referenced by the conversion
  check.
- [DR-LDS-D12](DR-LDS-D12.md) — diagnostics schema for the stable codes.
- [Open decisions plan](../plan/open-decisions.md) §3 and
  [decision record registry](README.md) — template and conventions.

## Blocked acceptance criteria

While OPEN, O-07 blocked AC-06 of
[THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md)
and the Stage B error-model exit. Closing O-07 unblocks AC-06: the operand set,
the matching-return obligation, the fixed match desugaring with one named
conversion node, and the failure-path records are fixed. The conformance suites
above and the `E18` measurement are still required before the Stage B exit. O-08
is closed by [DR-LDS-O08](DR-LDS-O08.md).

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this
record. The project owner keeps the override and still decides any change to a DECIDED
value.
