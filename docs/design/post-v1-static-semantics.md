# Post-V1 Static Semantics: IFC, Refinement, Dependent Arrays, Specialization

Status: implemented in `compiler/crates/typeck`, with conformance
fixtures under `tests/ifc`, `tests/refinement` and `tests/specialization`.
Syntax/AST is defined in `docs/design/post-v1-language-syntax.md`; runtime
semantics of effect handlers and detached tasks are defined in
`docs/design/post-v1-runtime-semantics.md`. This note defines exactly what
`themis-check` (the type-checking front end) enforces and where the fragment
ends.

## 1. Where the checks run and what they cost

`check_build_internal` in `compiler/crates/typeck/src/check.rs` runs the V1
pipeline unchanged, then appends three post-V1 analyses over the parsed build:

| Module | Runs | Emits | Effect on V1 programs |
|---|---|---|---|
| `ifc.rs` | once per build, after fn bodies | `TYP-MISMATCH` (category `type`) | none: all labels are public without `secret` |
| `refinement.rs` | once per build, after fn bodies | `TYP-MISMATCH` / `TYP-ARRAY-SIZE` (category `type`) | none: no refined/symbolic constructs |
| `specialization.rs` | inside `coherence.rs` + `call.rs` | `COH-OVERLAP` (category `coherence`) | none: non-special impls keep V1 rules |

No new diagnostic codes were added (lead requirement). The registry schema is
unchanged; all three suites read the existing `themis-check --json` document.

`tyresolve.rs` erases post-V1 type wrappers into the V1 `Ty` model:
`secret T -> T`, `refine T where P -> T`, and an identifier-indexed array size
`array T IDENT -> Array(T, 0)` where size `0` is the symbolic sentinel.
`infer::unify` treats a `0` array size as a wildcard, and `call.rs` array-literal
checking skips the literal length test for size `0`. Validity and equality of
symbolic sizes are enforced over the AST by `refinement.rs`; refined predicates
and IFC labels are enforced over the AST by `refinement.rs` and `ifc.rs`.
Because `Ty` (and therefore the typed stream/TIR) erases these layers, the
post-V1 checks are a **source front-end pass**, not re-derived by the verifier.
This is the main trust boundary of the feature.

The typed stream carries `declassify`/`resume`/handler bodies as transparent
nodes (`TypedExprKind::Paren`) and `perform` arguments as a tuple; it does not
retain IFC labels or refinement predicates (`typed.rs`).

## 2. Information-flow control: `secret T` and `declassify`

### 2.1 Fragment and labels

* A value type is **secret-labelled** when it is `secret T`, is a refinement
  over a secret type, or *contains* a `secret` anywhere in its value shape:
  record fields, enum payloads, tuple/array/slice/linear/atomic/borrow
  elements or generic type arguments. Function types are not secret data: a
  function value is public even if it accepts or returns secret values. The
  build index resolves named record/enum declarations (cycle-guarded) so
  `record vault { hidden: secret Int, shown: Int }` is secret-labelled.
* Expressions are labelled by a two-point lattice `Public < Secret`:
  * literals, `unit`, and function names are public;
  * an identifier takes its binding label (or the declared const type label);
  * `add/sub/...`, tuples, array/record literals, `field`, `borrow`, `move`,
    `atomic`, `if`, `match` join their operand labels; `if`/`match` results
    also join the condition/scrutinee label, so a value selected by a secret
    condition is secret;
  * `declassify expr` is the only explicit lowering: the operand is still
    analyzed (nested calls are checked) and the result is public.
* A **control label** (PC) starts public in every function body and becomes
  secret while evaluating the branches of an `if` with a secret condition, the
  arms of a `match` with a secret scrutinee, and handler clauses installed
  under a secret PC.
* Sinks and rule: for a sink with target label `target`, source label `src`
  and current PC, the flow is allowed iff `src <= target` and `PC <= target`
  with `Public < Secret`. A secret target accepts public and secret values
  (public-to-secret flow is always allowed). Otherwise:
  * secret source at a public sink -> explicit-flow `TYP-MISMATCH`;
  * secret PC at a public sink -> implicit-flow `TYP-MISMATCH`.
* Sinks are: annotated `let`; assignment (whole local or field); `ret`;
  atomic store/CAS; call/effect-operation/panic arguments; result/args of
  unknown or indirect callees; const initializers. Unannotated `let` bindings
  infer their label from the initializer and the PC and are not rejected at
  the binding; using them at a public sink is rejected.
* Named calls: a secret argument is allowed iff the corresponding declared
  parameter type is secret-labelled (for every candidate signature with that
  arity). The result label is the callee's declared return label (joined over
  candidate signatures). Builtins, unresolved callees and indirect calls
  through function values reject secret arguments (fail-closed); the result of
  a builtin/unresolved call is tainted by its arguments, and the result of an
  indirect call uses the local's declared function return label, or Secret when
  the function type is unknown.
* Enum variants (`just(x)`), `ok/err/some` and `none` are pure constructors:
  their result is labelled by payload labels and declared payload types, not
  treated as a call sink. `ok(secret)` stays secret; returning it where a
  public `Result` is expected is rejected.
* Effect operations: `perform OP(args)` checks arguments against the declared
  operation parameter types from `effect` declarations (all matching
  signatures must accept the argument); the result label is the declared
  operation return label, or the join of arguments when no signature matches.
  Handler `return` clauses bind the body's result label; operation clauses
  bind parameters with labels from the declared operation signatures (any
  candidate that marks the parameter secret taints it).
* Fail-closed observable operations under a secret PC are rejected with an
  implicit-flow diagnostic: calls, `dispatch`, indirect calls, `perform`,
  `resume`, handler installation, allocation, atomic store/CAS, panic,
  module load/unload/checkpoint, and task creation (`task` / `detached task`).
  Region/scope blocks propagate the PC to their body.
* Task bodies run with public PC and the enclosing binding labels; a task
  write to a public target from a secret source is rejected, and outer labels
  are unchanged because accepted task writes cannot downgrade a label.
* Return type of a task body is `Unit`; `ret` inside a task is checked against
  that public target.

### 2.2 Examples (fixtures)

Allowed (`tests/ifc/cases/accept_*`): `ret declassify x` from a `secret Int`
parameter; `let y: secret Int = x`; `if declassify c then ping() else unit`;
passing `s` to a `secret Int` parameter; passing public `get()` into
`reveal(secret Int)`; detaching a task that only touches public locals.

Rejected (`tests/ifc/cases/reject_*`): `ret x` where `x: secret Int` and return
is `Int`; returning `get()` (secret) as `Int`; `let s = get(); ret s`;
`ret if c then 1 else 2` with `c: secret Bool`; a `ping()` call inside
`if c then ping() else unit` (implicit control); `sink(s)` with public
`sink (x: Int)`; `let x: Int = s`; `x = s`; returning `array(get(), 2)` as
`array Int 2`; reading a secret field `v.hidden` as public; chained mixed
flow; `let x: Int = s` inside a detached task body (the task sees outer binding
labels).

### 2.3 IFC limitations (documented, not unsound)

* Labels are per-value, not per-field: any read from a secret-labelled record
  is secret, and writing a secret value anywhere into a public record is
  rejected. `record vault { hidden: secret Int, shown: Int }`, reading
  `v.shown` is conservatively rejected as secret (test
  `reject_record_secret_field` uses `v.hidden`).
* Generic parameters are not secret-polymorphic: `secret` arguments to a
  generic parameter `x` are rejected; write an explicit `secret T` signature.
* No flow-sensitive branch refinement or path sensitivity beyond the PC join;
  no implicit-flow label for call return values based on call-site PC (a
  public callee under a secret PC is already rejected as an observable call).
* Labels on function values are tracked only from local annotations
  (`secret fn ...`); the result of a call through an unannotated function value
  is treated as secret (fail-closed). Calls through a local annotated
  non-function type do not poison the result (the type checker reports
  `TYP-NOT-CALLABLE`).
* Secret labels are not propagated through `resume`/handler frames beyond the
  declared operation parameter/return labels; handlers under a secret PC are
  rejected.
* IFC is not re-checked in TIR or the verifier; it is a front-end pass.

## 3. Refinement types: `refine T where P`

### 3.1 Predicate fragment and proof engine

`refine T where P` binds `it` to the refined value. The bounded fragment:

* `T` is `Int` (possibly through `secret` in either order: `secret refine
  Int where P` and `refine (secret Int) where P` are accepted chains). Other
  bases are rejected with `TYP-MISMATCH`.
* `P` is a boolean combination (`and`, `or`, `not`) of comparisons (`eq`, `ne`,
  `lt`, `le`, `gt`, `ge`) between affine integer expressions over `it` and
  integer constants: `it`, integer literals, `add`, `sub`, multiplication by a
  constant, and constant `div`/`rem`. Any other identifier (including locals
  and consts), calls, non-linear `it * it`, division by `it`, or non-integer
  operators are rejected as outside the fragment (`TYP-MISMATCH`).
* `refinement.rs` compiles each predicate to a finite union of inclusive
  `i64` intervals (`IntSet`): comparisons become half-lines or singleton
  intervals, `and` = intersection, `or` = union, `not` = complement in
  `[i64::MIN, i64::MAX]`. A value expression is abstracted to an interval set
  (`IntSet`): literals are singletons, local bindings carry their current set,
  arithmetic uses interval arithmetic (overflow, non-constant division or
  remainder widen to unconstrained), `if`/`match` union branches, and a call
  whose declared return type is refined yields the callee's predicate set
  (intersection over candidates if all candidates are refined, otherwise
  unconstrained).
* An obligation `actual <= expected` holds iff the actual interval set is a
  subset of the expected predicate set. Anything unproven is rejected
  (`TYP-MISMATCH`); there is no warning-only mode.

### 3.2 Enforced sites

* `let` annotation initializer (`let x: refine Int where it ge 0 = ...`);
* assignment to a refined local, and assignment to a refined record field;
* `ret` against a refined declared return type;
* call arguments against refined declared parameter types (all candidate
  signatures of that arity);
* record-literal fields when the expected named/structural record field type
  is refined;
* const initializers against a refined const type;
* `convert_to refine Int where P` checks its operand and yields the target set.

Supported positions for a refined type: module-level fn parameters/return
types, `let` annotations (and assignment targets via those), const
declarations, and record field declarations. Refined types in nested
positions (array/slice/tuple/record type/fn type/type arguments), trait and
effect signatures, impl method signatures, impl heads, enum payloads, and
allocation types are rejected (`TYP-MISMATCH`).

Flow sensitivity: immutable `let` bindings and parameters keep their value
sets; a refined binding uses its predicate set; a mutable unrefined `Int`
binding accumulates the union of written values; task bodies widen all visible
bindings before continuing (refined -> predicate set, otherwise unconstrained)
so concurrent writes cannot be used to prove a false refinement.

### 3.3 Examples (fixtures)

Allowed: `let x: refine Int where it ge 0 = 5`; interval `ge 0 and le 10`;
flow through `let y = x`; parameter/return `ge 0`; `take(5)` against
`ge 0 and le 10`; `take(make())` where `make` returns a refined value; record
field `{ n: 5 }`; reading a refined field `b.n` into a `ge 0` return; assigning
`5` to a refined local; refined const; `secret refine Int where it ge 0`
composition.

Rejected: `0 sub 1` for `ge 0`; unknown parameter `n` for `ge 0`; returning
`ge 0` parameter as `le 10`; `take(n)` unproven; `take(11)`; returning
`0 sub 1` from `ge 0`; record field `{ n: 11 }`; field assignment `b.n = 11`;
`x = 0 sub 1`; predicate `n ge 0` outside fragment; base `Text`; nested
refinement in a fn type; const `0 sub 1` for `ge 0`.

### 3.4 Refinement limitations

* Interval abstraction only: disjunctions that are not interval unions or
  that need relational reasoning (`x + y <= 10`) are not proven. Provable but
  unsupported cases are rejected, never accepted.
* Operations `div`/`rem` with a non-constant divisor, or on non-singleton
  intervals, widen to unconstrained; overflow widens to unconstrained.
* No function summaries beyond declared refined return types; no loop/recursion
  invariants (the language has no loops; recursion is not summarized).
* A refined function return contract is trusted at call sites because the
  callee body is checked against the same contract; no separate summary
  checking for recursive calls.
* Generic refinement fields, enum payload refinements and trait/impl
  refinement conformance are outside the fragment (rejected in signatures).
* Refinements are erased in `Ty`/TIR and not re-derived by the verifier.

## 4. Bounded dependent/indexed-array slice

### 4.1 Fragment and validation

* `array T IDENT` (identifier-indexed size) and `dependent fn NAME (...)` mark
  a **declared bounded dependent/indexed-array slice**. `dependent` is
  accepted on fn declarations (and trait/effect signatures syntactically) but
  only a **module-level `dependent fn`** (including an exported fn) may use
  symbolic sizes.
* Symbolic sizes are allowed only at top-level value positions of that fn:
  parameters, return type, and `let` annotations in its body. Nested symbolic
  sizes (array element/slice/tuple/record type/fn type/type arguments), record
  fields, enum payloads, consts, impl heads, trait/effect signatures, impl
  methods and non-dependent fns are rejected with `TYP-ARRAY-SIZE`.
* A symbolic size identifier must name an **earlier `Int` parameter** of the
  same declaration (parameters are processed in declaration order), or, in the
  body, an in-scope immutable `Int` binding (an immutable `let`, or an `Int`
  parameter that is never reassigned anywhere in the body). Unknown idents,
  non-`Int` bindings, mutable `let` bindings, and reassigned size parameters
  (including through an immutable alias such as `let k = n`) are rejected with
  `TYP-ARRAY-SIZE`.
* Size parameters are immutable in this fragment. Assigning to a parameter
  that is used as a size parameter is rejected with `TYP-ARRAY-SIZE`.
  `dependent` without any symbolic size is accepted vacuously.

### 4.2 Size obligations

* `let a: array Int n = value`: the declared symbolic size must be provably
  equal to the value's length.
* `ret value` from `-> array Int n`: same obligation.
* Assignment to an array-typed local: same obligation against its declared
  length (including unannotated locals whose inferred array length is tracked).
* Call arguments of a dependent function: for a parameter declared
  `array Int n`, the caller's argument for the callee's `n` parameter (the
  size argument) is compared with the argument array's length.
* Equality is **bounded symbolic/constant equality**: two lengths are equal
  when both are the same exact singleton (`3` and `3 add 0`), or when both
  have the same symbolic identity (`n` and an alias `k = n`, or a parameter
  `array Int n` forwarded to `first(n, xs)`). Different symbols (`m` vs `n`),
  a symbol vs an unknown/constant, an unannotated/field/call length for a
  symbolic size, or an arithmetic size expression are **unproven and rejected**
  with `TYP-ARRAY-SIZE`.
* The return value of a dependent call whose return type is `array Int n`
  gets the caller-side length from the corresponding size argument, so
  `identity(2, array(1, 2))` can be returned as `array Int 2`.
* Literal-vs-literal length mismatches keep V1 `Ty` unification diagnostics
  (`TYP-MISMATCH`); this pass only adds `TYP-ARRAY-SIZE` for symbolic
  relations, non-dependent contexts and invalid size bindings.
* Size aliasing scope: only a single identifier (`n`) or an immutable alias of
  an identifier (`let k = n`) keeps a symbolic identity. Arithmetic such as
  `n add 1` has no symbolic identity and is unproven as a size.

### 4.3 Dependent-type boundary (what is deliberately not implemented)

The "dependent" layer is a declared, bounded indexed-array slice, not general
dependent types:

* No indexed-array element type family (`array T n` element type is fixed),
  no vector concatenation/slice type arithmetic, no length-indexed pattern
  matching, no `n + 1` in result types, no dependent records/enums/traits.
* No dependent indexing expressions: symbolic sizes are checked at
  bind/return/assignment/call boundaries, not at array reads (the language has
  no index expression).
* No refinements on array lengths other than symbolic equality with a
  parameter/local identity; no interval reasoning about sizes.
* No trait/impl/effect dependent conformance: symbolic sizes are rejected in
  trait/effect signatures and impl methods; dependent functions are
  module-level only.
* The V1 `Ty` model erases symbolic sizes to sentinel `0`; type error text for
  such types may show `array T 0`. The dependent pass is authoritative for
  size validity and equality.
* TIR/verifier do not see dependent sizes; the bound is a front-end check.

## 5. Trait specialization: `impl special`

### 5.1 Coherence

`impl special Trait for Head do ... end` (the `special` marker is
`ImplDecl.special`, parsed by the syntax layer) is coherent with every impl it
overlaps only when it is **strictly more specific**. Define, over resolved V1
`Ty` heads:

```
covers(general, special)  -- every instance of `special` is an instance of `general`
                             (general's generic params are bindable; special's are rigid)
strictly_more_specific(A, B) = covers(B.head, A.head) && !covers(A.head, B.head)
```

Pair rule for impls of the same trait whose heads unify:

| Pair | Allowed when |
|---|---|
| non-special + non-special | never (V1 `COH-OVERLAP`, unchanged) |
| special + non-special | the special impl is strictly more specific than the non-special base |
| special + special | one is strictly more specific than the other (a chain) |

A special impl that is not strictly narrower than an overlapping impl (same
head, broader head, or non-special narrower than special) is `COH-OVERLAP`
with specialization-specific expected/actual/constraints, and the diagnostic
points at the special impl. A lone `impl special` with no base is accepted and
behaves as an ordinary single impl (vacuous specialization).

### 5.2 Selection

`select_impl` collects all matching impls for `(trait, concrete)`. With one
match it selects it (V1 behavior). With several matches it selects the unique
**special** impl that is strictly more specific than every other match. If no
such unique impl exists (e.g. two incomparable specials, or a non-special
narrower candidate) the result is ambiguous and the call site reports
`COH-OVERLAP`; the V1 non-special overlap path still reports the same code and
text. `check_static_coherence` still lists every concrete impl in
`impl_selection`; the bound-instantiation entry records the selected impl.
Example (`tests/specialization/cases/accept_special_over_blanket`): selection
maps `describe Int -> impl#1` (special) and `describe Bool -> impl#0` (base
blanket).

### 5.3 Boundaries

* Specialization is decided on erased V1 type heads: `secret`/`refine` heads
  erase to their base, so e.g. `impl special T for refine Int where P` and a
  base `impl [t] T for t` are seen as `Int` vs `t`; a base `impl T for Int` and
  a refined special head collide as equal heads (`COH-OVERLAP`). Refined or
  secret-specific dispatch is not supported.
* Cross-generation reload coherence (`check_generation_coherence`) is
  intentionally unchanged: any live/incoming overlap is `COH-GEN-OVERLAP`,
  including specializations. A reload cannot introduce or change a
  specialization in this pass; V1 generation-scoped identity is preserved.
* Orphan rules, trait method signature conformance and method-body checking
  apply to special impls exactly as to ordinary impls (missing/mismatched
  methods: `TYP-IMPL-SIGNATURE-MISMATCH`).
* Specialization only affects coherence and the bound-selection record; it
  does not change code generation or the `specializations` (monomorphization)
  field, which remains the generic monomorphization record.
* Multiple specialization levels are chains, not arbitrary lattices; the
  unique-maximum rule decides selection.

## 6. Tests, fixtures and commands

All runners build `themis-check` in release
(`cargo build --release --manifest-path compiler/Cargo.toml -p themis-typeck`),
run each fixture twice with `themis-check --json --check`, and require:
deterministic stdout/exit code, schema version from
`spec/diagnostics/registry.json`, expected `ok`, and exact sorted
`diagnostic_codes`; the specialization runner additionally compares the full
`impl_selection` map when `selection` is present.

```
python3 tests/ifc/run_ifc_suite.py
python3 tests/refinement/run_refinement_suite.py
python3 tests/specialization/run_specialization_suite.py
```

Recorded results (see each `RESULTS.md` for the transcript):

* `tests/ifc`: **19 passed, 0 failed, 19 total** (7 accept + 12 reject,
  including 2 detached-task label fixtures).
* `tests/refinement`: **41 passed, 0 failed, 41 total** (25 refinement and 16
  dependent/indexed-array accept/reject fixtures).
* `tests/specialization`: **10 passed, 0 failed, 10 total** (4 accept with
  selection expectations, 6 reject including V1 non-special overlap unchanged
  and cross-module specialization).
* V1 regression: `python3 tests/type/run_type_suite.py` -> **ALL 104 FIXTURES
  PASS**; `cargo test --manifest-path compiler/Cargo.toml -p themis-typeck`
  passes (see RESULTS for counts).

Each `tests/<suite>/cases/<name>/` has `main.themis` and `expected.json`.
Expected files contain `ok`, sorted `codes`, and for specialization an
optional `selection` map `"trait for_type" -> impl identity`.

## 7. Source map

* `compiler/crates/typeck/src/ifc.rs` -- IFC labels, PC, sinks, calls,
  carriers/variants, handlers/perform/resume, task bodies, const initializers.
* `compiler/crates/typeck/src/refinement.rs` -- interval engine, predicate
  compiler, abstract value evaluator, refinement and dependent-size
  obligations, type-position validation.
* `compiler/crates/typeck/src/specialization.rs` -- `covers`, strict order,
  pair rule, most-specific selection, specialization diagnostics.
* `compiler/crates/typeck/src/coherence.rs` -- `ImplEntry.special`,
  specialization-aware pair check and selection hook.
* `compiler/crates/typeck/src/sig.rs` -- records `ImplDecl.special` on
  `ImplEntry`; `decl.special` drives coherence/selection.
* `compiler/crates/typeck/src/tyresolve.rs`, `infer.rs`, `call.rs` -- wrapper
  erasure and symbolic array sentinel handling.
* `compiler/crates/typeck/src/check.rs` -- pass wiring.
* `compiler/crates/typeck/src/expr.rs`, `stmt.rs`, `typed.rs`, and the
  analysis passes (`ownership`, `region`, `scope`, `concurrency`, `effects`,
  `capability`, `error_model`, `borrow`, `consteval`) -- conservative arms for
  the new AST nodes so V1 analyses do not regress.

## 8. Unimplemented / out of scope (summary)

* No new diagnostic codes; all post-V1 failures reuse `TYP-MISMATCH`,
  `TYP-ARRAY-SIZE`, `TYP-IMPL-SIGNATURE-MISMATCH` and `COH-OVERLAP`.
* Handlers/perform/resume receive only conservative V1 typing in `expr.rs`
  (`perform` and `resume` results are `Ty::Error`, which unifies with any
  expected type) and conservative IFC/refinement traversal; effect-handler
  runtime semantics and operation result typing are implemented by
  `themis-post-run` in `compiler/crates/post`
  (`docs/design/post-v1-runtime-semantics.md`).
* Detached tasks are traversed by IFC, refinement, ownership/region/scope/
  effects/capability/error-model passes, but static data-race analysis
  (`concurrency.rs`) does not model detached task accesses; detached tasks
  are outside the V1 structured-scope guarantee.
* No dependent types beyond the declared indexed-array fragment; no SMT;
  no labels/refinements in TIR/verifier; no cross-generation specialization.
* Refinements in trait/impl signatures, enum payloads, nested types and
  generic fields are rejected rather than checked.
