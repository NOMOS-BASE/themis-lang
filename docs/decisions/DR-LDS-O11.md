# DR-LDS-O11 — Declared, overridable compile-time evaluation budgets

```text
Record ID: DR-LDS-O11
Decision ID: O-11
Owning specification: THEMIS-LANG-LDS-001 §5.2, §19.1
Status: DECIDED
Gate: GATE-A
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if the E15 prototype over the generic-heavy corpus shows recurring false rejections at the provisional defaults, if a build profile needs an override form the build-profile record cannot express, if a const-generic arithmetic form is admitted and needs its own dedicated budget, or if a later proposal admits type-level computation beyond bounded const evaluation.
```

## Decision

Status change: OPEN -> DECIDED.

- **Every type-level and compile-time evaluation is budgeted.** Three budget
  kinds are declared and enforced by the compiler:
  - **Recursion/expansion depth** — the depth of nested type expansion and
    generic instantiation during type checking, including associated-type and
    bound expansion. Provisional default: `128`.
  - **Type length** — the number of type substitutions and type nodes allowed
    when constructing one concrete type. Provisional default: `1048576`.
  - **Const-eval step/fuel budget** — the number of primitive evaluation steps
    allowed for one compile-time constant expression. Provisional default:
    `1000000` steps.
- **Defaults are explicitly provisional until E15.** The three default numbers
  follow the reference shape of Rust's `recursion_limit` (128) and
  `type_length_limit` (1048576) and a declared step budget for const evaluation.
  They are recorded as provisional defaults; the E15 measurement over the
  generic-heavy corpus (instantiation depth distribution, type-length
  distribution, compile time, false-rejection count) supplies the measured values
  that replace them before the Stage A exit is frozen. Replacing a provisional
  default is a compatible clarification within this record, not a new decision.
- **Overrides are declared per build profile.** A build profile MAY declare a
  finite integer override for each budget kind. An override MUST be a declared,
  finite value recorded in TIR metadata; an unbounded or "no limit" override is
  rejected. The limits in force (kind, value, whether default or build-profile
  override) are recorded in TIR metadata under the `compile_time_budgets` field.
- **Cycles are rejected with a diagnostic naming the cycle or the limit.** A
  recursion or expansion cycle, and a const-evaluation cycle, is rejected with a
  registered diagnostic code (D-12) whose message names either the cycle members
  or the limit that was hit, and whose structured fields carry the budget kind,
  the limit value and the current count. A cycle is not reported as a timeout.
- **No Turing-complete type-level computation in V1.** V1 has no type-level
  programming, no associated-type fixpoint search, and no compile-time code
  generation. Const evaluation is a bounded, terminating evaluator over the V1
  const expression form; a const expression that exceeds its fuel budget is
  rejected, not retried with a larger budget silently.
- **No impl-generating macros outside a declared bounded form.** V1 has no
  macros at all (record [DR-LDS-O14](DR-LDS-O14.md)); therefore no macro can
  generate impls. If a future macro form is admitted it is bounded and declared,
  never Turing-complete, and requires a new decision record.
- **Const generics.** Non-type generic parameters are not part of V1 generics
  unless a later decision admits them; if const-generic arithmetic is admitted,
  it receives its own dedicated step budget smaller than the general const-eval
  budget and its own override key, recorded in TIR metadata.
- **Determinism.** The budget check is deterministic: the same input and the
  same budget declaration produce the same accept/reject result and the same
  diagnostic code on every run.

The owning specification §5.2 and §19.1, the Index §3 row O-11 and the open
decisions plan row O-11 are updated in the same change record.

## Alternatives

- **A1 — No limit; rely on a wall-clock timeout.** Trade-off: admit arbitrarily
  complex programs, but the accept/reject result depends on machine speed and
  build load, so two runs on the same input can disagree, violating the
  deterministic-interpretation principle (LDS P3) and AC-02. Rejected.
- **A2 — Fixed, hard-coded limits with no override.** Trade-off: simplest to
  implement and fully deterministic, but one default cannot fit both a small
  checked module and a generic-heavy standard-library unit, and a legitimate
  program then has no declared way to raise the limit. Rejected; limits are
  declared and overridable per build profile with the value recorded in TIR
  metadata.
- **A3 — Full dependent-type normalization in the kernel.** Trade-off: strongest
  type-level expressiveness, but it needs a normalization kernel in the trusted
  path, the annotation burden grows, and normalization can diverge on open terms
  so the checker is no longer total without its own budget. Rejected for V1;
  dependent and refinement types stay outside the subset
  ([DR-LDS-O14](DR-LDS-O14.md)).
- **A4 — Type-level metaprogramming in the spirit of C++ templates.** Trade-off:
  familiar to template experts, but type computation becomes Turing-complete,
  the types a program needs can depend on non-terminating computation, and Java
  subtyping shows the undecidability barrier. Rejected; type-level programming
  stays out of V1.
- **A5 — A const-eval language at compile time with no step budget.** Trade-off:
  more powerful compile-time constants, but termination is undecidable and a
  compile-time loop would hang the compiler. Rejected; bounded evaluator with a
  declared step/fuel budget.
- **A6 — Report a limit hit as a timeout instead of naming the cycle or the
  limit.** Trade-off: simpler diagnostic, but an agent cannot tell which
  declaration to change and cannot repair the program deterministically.
  Rejected; the diagnostic names the cycle or the limit and its structured
  fields carry the budget kind and limit value.

## Test corpus

- Fixtures (created in WP-04): a depth-limit fixture with nested type expansion
  at 128 (accepted) and 129 (rejected); a type-length fixture with type
  substitutions at and beyond 1048576; a const-eval fixture that terminates
  within 1000000 steps and one that exceeds the fuel budget; a recursive type
  cycle fixture and a recursive const-expression cycle fixture that expect a
  diagnostic naming the cycle; a build-profile override fixture that raises one
  budget and expects acceptance with the override recorded in TIR metadata; an
  unbounded-override fixture that must be rejected; a same-input repeated-run
  fixture that expects identical results and diagnostic codes; a
  const-generic-arithmetic fixture asserting no V1 generic value parameter is
  accepted; a TIR metadata fixture asserting `compile_time_budgets` carries the
  limits in force.
- Conformance test IDs: `BUDGET-DEPTH-01` (recursion/expansion depth budget
  enforced and overridable), `BUDGET-TYPE-01` (type-length budget enforced),
  `BUDGET-FUEL-01` (const-eval step/fuel budget enforced),
  `BUDGET-CYCLE-01` (type and const-eval cycles rejected with a diagnostic naming
  the cycle or the limit), `BUDGET-OVR-01` (declared build-profile override is
  accepted and recorded in TIR metadata; unbounded override rejected),
  `BUDGET-META-01` (TIR metadata carries the `compile_time_budgets` record),
  `BUDGET-DET-01` (same input and budget declaration yields identical result and
  diagnostic code), and the experiment `E15`.
- Commands: `python3 scripts/check-docs.py` and
  `python3 scripts/check-docs.py --self-test` for the documentation surface of
  this decision; the budget suites run from the repository root once the type
  checker and the budgeted const evaluator exist.

## Agent task benchmark

Source-facing: a budget hit is a diagnostic that an agent must repair, and the
provisional default numbers change how often a correct agent-written program is
rejected, so this decision carries a benchmark obligation under the experiment
plan in [the open decisions plan](../plan/open-decisions.md) §3.

- Corpus: the fixed, versioned O-15 benchmark corpus across its strata, plus
  the generic-heavy measurement corpus of `E15` (Vec/Map/tree-shaped generic
  types, nested const arithmetic, recursive trait bounds).
- Seeds and baseline: the fixed seeds and baseline recorded by O-15.
- Metrics: `E15` measurements — instantiation depth distribution, type-length
  distribution, compile time, code size, cap-hit frequency and false-rejection
  count at the provisional defaults; the per-feature agent first-pass rate and
  repair iterations for bounded-const-evaluation and generic tasks; and the AC-12
  metric set reported per feature.
- Status: report-only until O-15 freezes the thresholds after the E18 pilot; the
  provisional defaults are replaced by measured values from `E15` before the
  Stage A exit is frozen. No threshold is fixed in this record.

## Implementation cost

- Parser: none directly; constant expressions and type syntax already exist in
  the grammar.
- Compiler: moderate. A depth counter on type expansion, a type-length counter
  on substitution, and a step counter in the const evaluator; a budget
  declaration read from the build profile; the `compile_time_budgets` metadata
  record in TIR; diagnostic paths that name the cycle or the limit.
- Verifier: low. The verifier reads `compile_time_budgets` from TIR and rejects
  a TIR record with a missing budget or an unbounded override.
- Tooling: stable diagnostic codes for depth, type-length, fuel and cycle hits,
  with structured fields for budget kind, limit and count.
- Documentation: the provisional defaults and the override rule are recorded in
  the owning specification.

## Correctness and safety analysis

Static analysis of the budget declaration and enforcement rules plus the planned
test observation on the budget fixtures and the E15 measurement, stated with
scope and assumptions.

- Scope: declared, overridable budgets for type-level and compile-time
  evaluation (recursion/expansion depth, type length, const-eval step/fuel
  budget), cycle rejection, TIR metadata recording, exclusion of
  Turing-complete type-level computation and of impl-generating macros, and the
  const-generics open point. Generic instantiation caps are governed by
  [DR-LDS-O12](DR-LDS-O12.md); diagnostics schema and codes by
  [DR-LDS-D12](DR-LDS-D12.md); the excluded type-level programming and macros by
  [DR-LDS-O14](DR-LDS-O14.md).
- Observation: finite counters on depth, length and steps make each check a
  decreasing measure over a finite bound, so evaluation terminates without a
  wall-clock dependency; a cycle is detected and reported as a cycle or a limit
  hit, so no infinite expansion can occur; recording the limits in force in TIR
  metadata makes a rejected build reproducible; overrides are finite integers and
  an unbounded override is rejected, so an override cannot remove termination;
  the absence of type-level computation and macros keeps the type language
  decidable. Evidence kind: static analysis of the rule, with test observation
  planned on the listed fixtures and the E15 measurement selecting the final
  defaults.
- Assumptions: every type expansion and substitution path passes the counters;
  the const evaluator is total when its fuel budget is finite; the build profile
  is the only override source and the overrides are recorded before lowering;
  the E15 corpus is run on the fixed seeds before default values are frozen.
- Failure mode controlled: a compile-time hang, an acceptance result that
  depends on machine speed, a legitimate program with no declared way to raise a
  limit, a silently raised limit that hides a non-terminating program, an
  unbounded type-level computation, and an impl-generating macro.

## Evidence link

- [The Rust Reference: Limits](https://doc.rust-lang.org/reference/attributes/limits.html)
  — `recursion_limit` (default 128) and `type_length_limit` (default 1048576) as
  the declared, overridable numeric limit shape.
- [Java Generics are Turing Complete (arXiv:1605.05274)](https://arxiv.org/abs/1605.05274)
  — proof that unbounded type-level computation makes subtyping undecidable.
- [Go: Type Parameters Proposal (design 43651)](https://go.googlesource.com/proposal/+/master/design/43651-type-parameters.md)
  — a mainstream generics design with no compile-time metaprogramming.
- [DR-LDS-D12](DR-LDS-D12.md) — the diagnostic schema and stable code registry
  used by the cycle and limit diagnostics.
- [DR-LDS-O14](DR-LDS-O14.md) — the closed V1 subset that excludes type-level
  programming and macros and admits only bounded const evaluation.
- [Open decisions plan](../plan/open-decisions.md) §3 and
  [decision record registry](README.md) — template and conventions.

## Blocked acceptance criteria

While OPEN, O-11 blocked AC-05 of
[THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md),
the Stage A type-checker exit and the O-12 generic-cap decision. Closing O-11
unblocks those references: the budget kinds, provisional defaults, build-profile
override rule, cycle diagnostic, TIR metadata field and the exclusion of
Turing-complete type-level computation are fixed. The Stage A exit still requires
the budget suites above to pass and the E15 measurement to confirm the defaults.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this
record. The project owner keeps the override and still decides any change to a DECIDED
value.
