# Self-hosted compiler R6 plan: type/borrow checker, registered diagnostics and spans

**Status:** Design, acceptance base and working R6 status. R6.0-R6.5, the expanded
bounded R6.6 slice (generic function binding/inference, trait/impl declaration and
method-body checks, impl signature conformance, trait-bound checks, same-module and
multi-module bundle coherence including `COH-ORPHAN`, generic record/enum
declarations and nominal type arguments), and the bounded R6.7 slice (exact
diagnostic parity for 19 marked fixtures covering 10 codes, per-file multi-module
span mapping, and a selfhost TIR function-span sidecar) are implemented in
`selfhost/compiler.themis` (sources under `selfhost/src`, fragment
`55_r66_traits.themis`) and pass the 81-case typecheck corpus (81/81 on stage0 and
on stage1/stage2 selfhost checkers) plus the R6+Option A fixed point. S38 Patch A
(commit `8536f7a4`, `selfhost/src/50_checker.themis`) fixes rich `check_program`
safety on malformed input: `examples/invalid.themis` ->
`SYN-EXPECTED-TOKEN`, `neg_string_unterminated.themis` ->
`SYN-UNTERMINATED-STRING`, `ret @` -> `SYN-DISALLOWED-TOKEN`, `ret =` ->
`SYN-EXPECTED-EXPR`, with clean JSON exit 0 and no SIGSEGV; `compile_program` and
valid-module TIR are unchanged and the 81/81 corpus expectations are unchanged.
This is not a
full checker claim: `COH-GEN-OVERLAP` (generation reload), monomorphization caps,
const-evaluation diagnostics, forward declaration order for nominal types, full
diagnostic-text/exact-span parity for the remaining diagnostics, and
block/instruction-level TIR spans or ECMA-426/DWARF source maps remain open. The
original plan text below specifies the R6 checker architecture, the
rule-to-stage0-diagnostic mapping for the supported V1 subset, the
borrow/linear/capability analysis approach and its soundness limits, span and
source-map options, and the stage0 changes that later R6 phases need.
**Date:** 2 January 2027
**Owner context:** round R6 of the full self-hosted compiler workstream,
following R4/R5 front-end coverage. Related records:
[full-language coverage and R4/R5/R6 plan](selfhost-full-language-coverage.md),
[selfhost bootstrap design](selfhost-bootstrap.md),
[THEMIS-SELFHOST-001](../../spec/selfhost/themis-selfhost-bootstrap.md),
and the [typecheck acceptance corpus](../../tests/selfhost/typecheck-corpus/README.md).
**Authority for the language rules:** `spec/language/themis-language-design-spec.md`
section 19.1 (DR-LDS-O14 closed V1 supported subset),
`spec/grammar/themis-grammar-v1.ebnf`, and the stage0 type checker in
`compiler/crates/typeck`, which is the reference oracle for R6.

## 0. Purpose and non-claims

The owner objective is a full self-hosted compiler. R4/R5 extend the selfhost
front end to more of the V1 and post-V1 surface, but the selfhost compiler
still has no type, effect, capability, ownership or borrow checker, and no
registered diagnostics with spans. R6 supplies that layer.

Non-claims:

- R6.0-R6.5, the bounded R6.6 slices and the R6.7 slice below are implemented for
  the acceptance corpus, not for the full V1 language. R6.7 is published in
  THEMIS-SELFHOST-001 0.8.0; the current S38 Patch A clean records are canonical
  447/447 at `8536f7a4` (`RESULTS` `27b7f361`), workspace 16/16 at `400394e4`
  (`RESULTS` `c06713de`) and corpus 340/340 at `3fe125aa` (`RESULTS` `0afbae6f`);
  the pre-Patch-A 0.7.0 records (canonical `9830f5c`/`6c64aa8`, workspace
  `6c64aa8`/`1daf7a2`, corpus `1daf7a2`/`20decc6`) remain history. S38's
  typecheck-corpus rerun with the new stage1 (sha256 `7c512a9c...`) and stage2
  (sha256 `a58cb30b...`) checkers stays 81/81 on both with no manifest or
  expectation change; the stage0 oracle record is byte-identical. Passing the
  corpus with stage0 or with
  the selfhost checker does not show full borrow, lifetime, effect, trait or
  coherence parity.
- This note does not claim full V1 diagnostic parity. It defines the R6
  architecture, an acceptance base (81 cases, 37 distinct codes) and the
  additional code families that later R6 phases must cover.
- The R6.6 slice does not change stage0, TIR, LLVM or the diagnostics registry.
  Section 7 lists changes that later phases would need for TIR spans, source
  maps, a selfhost-check toolchain driver or new codes; none are made here.
- Self-hosting remains a bounded experiment: stage0 Rust, LLVM, clang, the host
  runtime, `tir-check`, and the source-map/provenance toolchain remain the
  trusted seed and backend.

## 1. Current state (facts used by this plan)

### 1.1 Selfhost compiler shape

`selfhost/compiler.themis` is one Themis module exporting
`compile_program (source: Text, allocator heap: Allocator) -> Text effects
memory_mutate`. It is built by stage0 `themis-build` and by the previous
selfhost generation. `selfhost/launcher.c` is an I/O shim: it reads the source
file, calls `compile_program`, writes the returned text to the output path and
maps an `ERROR: ` prefix to exit status 1.

The compiler state is one record `st` with three records:

- `pstate { src: Text, pos: Int, heap: Allocator }` - source text, current byte
  offset and allocator;
- `estate` - per-function emitter state (instruction text, block text, current
  block, value counter, region, effect text, and so on);
- `mstate` - module tables encoded as separator-delimited `Text`: declarations,
  record fields, functions, exports, conversion relations, grants, capabilities,
  checks, and the error string.

`pre_scan` walks declarations first and fills the `recs`, `recfields`, `fns`
and related tables so that forward calls, recursive calls, forward type
declarations and signature checks can resolve names. `parse_header`,
`parse_items`, `parse_fn`, `parse_stmts` and the `parse_*` expression functions
then perform recursive-descent parsing and **emit canonical TIR 0.0.9 JSON
directly** into the text tables. There is no retained AST and no separate typed
pass; type codes are text strings such as `i64`, `bool`, `rec(...)`, `arr(...)`
and `opt(...)` produced and consumed by helper functions.

Diagnostics today are only `ERROR: <message> at <byte offset>` strings.
`err_pos` keeps the **first** error only (`if s.m.err ne "" then s else
set_err(...)`), `compile_program` returns `ERROR: ` plus that string, and there
is no code, category, severity, expected/actual text, related span or
line/column. The parser-level checks that exist (atomic tier, scope placement,
duplicate tokens, and so on) use the same string channel. The compiler
therefore is not yet a registered-diagnostic producer and cannot emit several
diagnostics for one input.

### 1.2 Stage0 reference checker

The R6 oracle is stage0 `themis-check` (`compiler/crates/typeck`). Its pass
order in `check.rs` is:

1. collect names and resolve definition/value signatures;
2. check impls, collect conversion relations and static coherence;
3. check const expressions and evaluate consts;
4. check function bodies (ordinary V1 typing, inference, patterns, arrays,
   records, enums, tuples, calls, returns, mutability, fields);
5. post-V1 IFC and refinement/dependent passes;
6. ownership/move/linear/borrow (`ownership.rs`), region/scope/concurrency
   (`region.rs`, `scope.rs`, `concurrency.rs`);
7. effects and capabilities (`effects.rs`, `capability.rs`);
8. error model/panic/termination (`error_model.rs`).

`finalize` sorts diagnostics by `(file, start_byte, end_byte, code)`, removes
exact duplicates and sets `ok` from emptiness. `themis-check --json` emits
`compile_time_budgets`, `diagnostic_codes`, `diagnostics`, `impl_selection`,
`modules`, `monomorphization_caps`, `ok`, `schema_version` and
`specializations`. A diagnostic object carries `code`, `category`, `severity`,
`schema_version`, `span` (`file`, `start_byte`, `end_byte`, `start_line`,
`start_col`, `end_line`, `end_col`), `expected`, `actual`, `constraints`,
`related`, `remediation`, `rendered` and `subject`. The registry is
`spec/diagnostics/registry.json` (schema version `1.2`, registry version
`0.0.6` at the time of writing) and the schema fixture is
[diagnostic-1.2.json](../../spec/diagnostics/fixtures/diagnostic-1.2.json).

The stage0 rules are the bounded models documented in each module: they are not
a full NLL borrow checker or a full effect system (section 5 restates the
bounds that R6 must reproduce rather than strengthen silently).

### 1.3 TIR and spans today

The TIR schema is 0.0.9. Its provenance/source-map coverage is explicitly
partial: `source_revision` is the only shared source identity, plus canonical
`source_text` on `unsupported_construct` and runtime-check/path identifiers.
There is no span table, no per-instruction source location and no line/column
data in TIR; canonical validation (`compiler/crates/tir/src/validate.rs`) and
the canonical hash (`compiler/crates/tir/src/hash.rs`) are versioned and
re-baselined on schema changes. `compiler/crates/llvm` emits native objects; it
does not consume source spans for diagnostics today.

## 2. R6 acceptance base (delivered with this note)

### 2.1 Corpus

`tests/selfhost/typecheck-corpus/` is an independent stage0 acceptance corpus.
It is not part of `tests/selfhost/corpus` and does not use its runner.

- 81 cases: 16 positive and 65 negative. The 40-case R6.0-R6.5 base is
  unchanged; R6.6 adds 41 cases (10 positive, 31 negative): the first slice adds
  19 (3 positive, 16 negative), and the continuation slice adds 22 (7 positive,
  15 negative) for multi-module `COH-ORPHAN`/cross-module coherence, trait/impl
  method bodies, and generic record/enum declarations and nominal type
  arguments.
- 65 negatives expose 37 distinct registered codes. The R6.0-R6.5 base has 34
  negatives with 30 distinct codes; one case (`neg_capability_scope_escape`)
  carries two codes (`CAP-SCOPE-ESCAPE`, `OWN-LINEAR-LEAK`); `TYP-MISMATCH`
  appears in several cases; `OWN-LINEAR-LEAK` appears twice (capability leak and
  scope escape). R6.6 adds `COH-ORPHAN`, `COH-OVERLAP`,
  `TYP-IMPL-SIGNATURE-MISMATCH`, `TYP-TRAIT-BOUND-NOT-SATISFIED`,
  `TYP-UNKNOWN-TYPE`, `TYP-CONFLICTING-INFERENCE` and
  `TYP-UNRESOLVED-INFERENCE` (R6.6 also exercises existing base codes such as
  `TYP-ARITY-MISMATCH`, `TYP-PATTERN-MISMATCH`, `TYP-NON-EXHAUSTIVE-MATCH`,
  `TYP-UNKNOWN-FIELD`, `TYP-MISMATCH` and `TYP-RETURN-MISMATCH` on generic
  declarations and multi-module inputs). Two-code cases include
  `neg_r66_impl_sig_and_overlap` (`COH-OVERLAP` plus
  `TYP-IMPL-SIGNATURE-MISMATCH`) and `neg_r66_generic_enum_wrong_pattern`
  (`TYP-NON-EXHAUSTIVE-MATCH` plus `TYP-PATTERN-MISMATCH`).
- Seven R6.6 cases are multi-module (`manifest.json` uses `"programs": [a, b]`
  instead of `"program"`): five negative (`COH-ORPHAN` three times,
  `COH-OVERLAP`, `TYP-IMPL-SIGNATURE-MISMATCH`) and two positive (local-type and
  local-trait orphan acceptance). The runner passes both files to stage0
  `themis-check`; for the selfhost checker it concatenates the module sources
  into a temporary `bundle.themis` because the selfhost CLI still accepts one
  source path.
- Positive cases must pass stage0 `themis-check` with `ok: true` and zero
  codes. Five are also built and run with stage0 `themis-build` at exit status
  0. Eleven are check-only: `positive_scope_task` because the native backend
  rejects the `CancelToken` enum (`LLVM-E-ABI: unresolved enum declaration
  CancelToken`); the R6.6 declaration/generic/orphan positives because they have
  no `themis_main` entry. The manifest records each reason.
- The manifest (`tests/selfhost/typecheck-corpus/manifest.json`) records per
  case: `name`, `kind`, `program` (or `programs` for multi-module cases), `rule`
  id, expected `ok`, exact sorted `codes`, `codes -> categories` map, and the
  positive `run` declaration.
- The deterministic runner (`run_typecheck_corpus.py`, Python standard library
  only) builds stage0 release binaries through cargo, runs `themis-check
  --json --check` twice per fixture, validates the document schema, registry
  membership, category and severity, required span fields, `ok`, sorted codes,
  code-to-category map, exit code and determinism. For declared positives it
  builds and runs through stage0 `themis-build` in a temporary directory.
  `--themis-check PATH` and `--themis-build PATH` overrides are the R6
  comparison hook; `--no-run` skips positive build/run; `--no-write` keeps
  tracked result files unchanged; `--json` prints the record.
- Recorded result: 81 passed, 0 failed, 81 total (16 positive, 65 negative; 5
  built and ran, 11 check-only). The selfhost stage1 and stage2 checkers also
  pass 81/81 (`RESULTS-selfhost.*`). Repeated runs produced byte-identical
  `RESULTS.json` and `RESULTS.md` (sorted keys, manifest order, no timestamps,
  durations or absolute paths).

### 2.2 Coverage of the requested families

| Family | Negative cases (codes) |
|---|---|
| Type mismatch, operator, call, return, arity, mutability | `neg_type_mismatch_let` (`TYP-MISMATCH`), `neg_operator_mismatch` (`TYP-OPERATOR-MISMATCH`), `neg_not_callable` (`TYP-NOT-CALLABLE`), `neg_return_mismatch` (`TYP-RETURN-MISMATCH`), `neg_arity_mismatch` (`TYP-ARITY-MISMATCH`), `neg_immutable_assign` (`TYP-IMMUTABLE-ASSIGN`) |
| Record field kinds | `neg_record_unknown_field` (`TYP-UNKNOWN-FIELD`), `neg_record_missing_field` (`TYP-MISSING-FIELD`), `neg_record_field_type` (`TYP-MISMATCH`) |
| Array, enum, tuple | `neg_array_size` (`TYP-ARRAY-SIZE`), `neg_array_element_type` (`TYP-MISMATCH`), `neg_enum_pattern_mismatch` (`TYP-PATTERN-MISMATCH`), `neg_non_exhaustive_match` (`TYP-NON-EXHAUSTIVE-MATCH`), `neg_tuple_element_type` (`TYP-MISMATCH`) |
| Effect sets and missing capability | `neg_effect_outside_set` (`EFX-OUTSIDE-SET`), `neg_capability_absent` (`CAP-ABSENT`) |
| Capability rights, scope escape and linearity | `neg_capability_rights_widen` (`CAP-RIGHTS-WIDEN`), `neg_capability_right_absent` (`CAP-RIGHT-ABSENT`), `neg_capability_scope_escape` (`CAP-SCOPE-ESCAPE`, `OWN-LINEAR-LEAK`), `neg_capability_linear_leak` (`OWN-LINEAR-LEAK`) |
| Move and use-after-move | `neg_use_after_move` (`OWN-USE-AFTER-MOVE`), `neg_move_of_borrowed` (`OWN-MOVE-OF-BORROWED`) |
| Borrow rules | `neg_mutable_alias` (`BRW-MUTABLE-ALIAS`), `neg_aliasing_violation` (`BRW-ALIASING-VIOLATION`), `neg_dangling_reference` (`BRW-DANGLING-REFERENCE`) |
| Atomic place and tier | `neg_atomic_place_not_atomic` (`TYP-MISMATCH`), `neg_atomic_tier_invalid` (`SYN-ATOMIC-TIER-INVALID`) |
| Scope and task rules | `neg_task_outside_scope` (`SYN-TASK-OUTSIDE-SCOPE`), `neg_data_race` (`SCP-DATA-RACE`), `neg_cancel_misuse` (`SCP-CANCEL-MISUSE`) |
| Conversion, propagation and error model | `neg_propagate_operand` (`ERR-PROPAGATE-OPERAND`), `neg_propagate_return_mismatch` (`ERR-PROPAGATE-RETURN-MISMATCH`), `neg_conversion_missing` (`ERR-CONVERSION-MISSING`), `neg_conversion_not_failure_path` (`ERR-CONVERSION-NOT-FAILURE-PATH`) |
| R6.6 traits, impls, coherence, generics | `neg_r66_bound_trait_missing`, `neg_r66_bound_not_satisfied`, `neg_r66_impl_bound_missing`, `neg_r66_trait_bound_missing`, `neg_r66_generic_bound_unmet` (`TYP-TRAIT-BOUND-NOT-SATISFIED`); `neg_r66_impl_signature_mismatch`, `neg_r66_impl_missing_method`, `neg_r66_impl_extra_method`, `neg_r66_impl_effects_mismatch`, `neg_r66_cross_module_impl_signature` (`TYP-IMPL-SIGNATURE-MISMATCH`); `neg_r66_impl_sig_and_overlap` (`COH-OVERLAP`, `TYP-IMPL-SIGNATURE-MISMATCH`); `neg_r66_coh_overlap_same`, `neg_r66_coh_overlap_blanket`, `neg_r66_special_same_head`, `neg_r66_cross_module_overlap` (`COH-OVERLAP`); `neg_r66_orphan_foreign_trait_foreign_type`, `neg_r66_orphan_foreign_trait_primitive`, `neg_r66_orphan_blanket_foreign_trait` (`COH-ORPHAN`); `neg_r66_unknown_impl_trait`, `neg_r66_unknown_impl_type` (`TYP-UNKNOWN-TYPE`); `neg_r66_generic_conflicting` (`TYP-CONFLICTING-INFERENCE`); `neg_r66_generic_unresolved` (`TYP-UNRESOLVED-INFERENCE`); `neg_r66_impl_body_return_mismatch` (`TYP-RETURN-MISMATCH`), `neg_r66_impl_body_effect` (`EFX-OUTSIDE-SET`); `neg_r66_generic_record_field_mismatch` (`TYP-MISMATCH`), `neg_r66_generic_record_arity`, `neg_r66_generic_enum_arity` (`TYP-ARITY-MISMATCH`), `neg_r66_generic_unknown_field` (`TYP-UNKNOWN-FIELD`), `neg_r66_generic_enum_variant_mismatch` (`TYP-RETURN-MISMATCH`), `neg_r66_generic_enum_non_exhaustive` (`TYP-NON-EXHAUSTIVE-MATCH`), `neg_r66_generic_enum_wrong_pattern` (`TYP-NON-EXHAUSTIVE-MATCH`, `TYP-PATTERN-MISMATCH`) |

R6.6 positives add `positive_r66_orphan_local_type_accept`,
`positive_r66_orphan_local_trait_accept` (multi-module orphan acceptance) and
five generic-nominal cases (`positive_r66_generic_record`,
`positive_r66_generic_record_fn`, `positive_r66_generic_enum`,
`positive_r66_generic_enum_let_infer`, `positive_r66_generic_bound`).

The positive programs cover typed expressions/operators/control flow,
records with field assignment, enum payload matching, arrays, tuples,
effects/capability attenuation, moves/borrows/linear pass-through/region
allocation, atomics, structured scope with task/checkpoint/join, and
`Convert` + `propagate`/`convert_to`.

### 2.3 Acceptance contract and limits of the corpus

A future selfhost checker is run with `--themis-check <wrapper>` (or a new
override) against the same manifest. It passes a case when the document is
deterministic, schema version matches the registry, `ok` and exit status match,
sorted codes match exactly, every observed code is registered with the expected
category/severity and diagnostic schema version, and every diagnostic carries a
complete span object. Positive checks must report zero codes.

The corpus compares codes, code-to-category mapping, registry validity and
span presence for all cases. R6.7 additionally enforces exact stage0 diagnostic
fields/text/spans on 19 marked fixtures (10 codes) and exact seven-field spans
on all 5 multi-module negative fixtures; for the other 62 cases diagnostic text
(`expected`, `actual`, `constraints`, `rendered`), exact span byte/line values,
and the `themis-check --json` metadata fields `compile_time_budgets`,
`monomorphization_caps`, `impl_selection`, `modules` and `specializations` are
not yet compared (structured parity fields are defaulted; see section 3.7).
The corpus covers single-file programs and seven multi-module cases;
multi-module sources are concatenated into one bundle for the selfhost checker,
and R6.7 maps selfhost bundle offsets back to per-file paths/bytes/lines/cols
using `// @themis-file` markers, so the runner can compare spans exactly. It
covers same-module and cross-module trait/impl overlap, `COH-ORPHAN`,
trait/impl method bodies, generic function inference, generic record/enum
declarations and nominal type arguments. It does not cover generation/reload coherence
(`COH-GEN-OVERLAP` is a stage0 generation-reload API check, never emitted by
single-source `themis-check`), monomorphization caps or compile-time budgets, or
forward record/enum declaration order beyond declaration-before-use.

## 3. Recommended R6 checker architecture

### 3.1 Options considered

**Option A - checks interleaved with the current parser/emitter.** Extend
`parse_fn`, `parse_stmts`, `parse_let`, `parse_assign`, `parse_expr`, `emit_call`
and related functions with checking context. It avoids a parser rewrite and
fits the current single-pass code, but has serious limits for R6:

- ownership/borrow/linear/capability analysis needs branch snapshots and
  joins, scope-exit leak checks, and post-statement effects; doing this while
  emitting TIR couples the analysis to emission order and makes multiple
  diagnostics and fixpoint ordering fragile;
- pattern exhaustiveness, record completeness, effect summaries and coherence
  need complete declaration and arm information that is only known after
  parsing;
- the parser currently keeps only the first error and has no expression tree
  for post-checks; retrofitting a checker into emitter helpers would duplicate
  the type logic that the emitter already encodes in text.

**Option B - retain an explicit per-module AST / typed IR and add a separate
checking pass before lowering (recommended).** The parser builds a compact AST
in arena tables (or records); a checker pass runs over declarations and
functions; lowering walks the same AST to TIR. This matches stage0's
parse -> typeck -> lower separation, supports branch snapshots/joins,
multi-diagnostic accumulation, stable diagnostic ordering and differential
comparison with the stage0 oracle. Cost: a substantial refactor of a
single-pass compiler, plus a bootstrap staging problem (section 8).

**Option C - fact/obligation stream beside the existing emitter.** Keep the
parser/emitter and record typed facts (expression type, call target, binding
declaration, place path, span) in side tables, then run a checker over the
facts. Lower risk than Option B and smaller than a full AST rewrite, but it
duplicates type computation and some checks (exhaustiveness, declaration
completeness, effect fixpoint) are awkward because facts are collected in
emission order. This is a reasonable fallback only for the local, single-pass
families (types, mutability, fields); it does not support sound branch-join
borrow analysis well.

**Decision:** implement Option B for R6, staged so that each phase adds a
checking family and its corpus cases. The AST is encoded with the constructs
the compiler source already uses (records, enums, `Text`, `Int`, `Bool`,
`Option`, arrays, functions) so the new compiler source remains compilable by
the previous selfhost generation. Avoid relying on compiler-source features
that only stage0 accepts until a deliberate bootstrap step.

### 3.2 Data model

Proposed arena tables, allocated with the compiler's `heap` allocator and kept
out of TIR:

- `types`: tagged type nodes (primitive, named record/enum, tuple, array,
  slice, linear, atomic, borrow, fn, result, option, capability, region,
  generic parameter) with a type id, a span and child type ids. The existing
  text type codes can be derived from or compared with these nodes; the R6
  checker should not parse type codes back in every rule.
- `decls`: records/enums/traits/impls/capabilities/grants/consts/functions
  with symbol ids, spans, generic/lifetime parameter lists, signatures and
  bodies. Forward declarations come from a pre-scan equivalent to the existing
  `pre_scan`/`scan_*_sig` tables.
- `stmts` and `exprs`: tagged nodes with span, type id and child ids
  (`let`, `assign`, `ret`, `scope`, `task`, `region`, block, call, field,
  binop, unary, `if`, `match`, array/record/tuple literal, atomic load/store/
  cas, move/borrow, dispatch, convert/propagate, panic, and so on).
- `patterns`: tagged pattern nodes with payload binders, record fields and
  nested sub-patterns.
- `spans`: `{start_byte, end_byte}` pairs (section 6); line/column are derived
  only when a diagnostic is rendered.
- checker state per function: binding table, borrow table, capability table,
  region/scope stack, task access table, effect/call facts, diagnostics list.
- a compact embedded code -> category/severity table generated from
  `spec/diagnostics/registry.json` and checked by a test at build/CI time
  (the selfhost compiler has no filesystem access at runtime). It is not a
  second registry; it is a checked-in projection of the stage0 registry.

### 3.3 Pass order in the selfhost compiler

1. **Pre-scan** declarations into symbol/type tables (extend the existing
   `pre_scan` tables). Pre-scan is already required for forward calls and
   forward type declarations.
2. **Parse** the module into the AST; parser-level checks emit `SYN-*`
   diagnostics (including `SYN-ATOMIC-TIER-INVALID` and
   `SYN-TASK-OUTSIDE-SCOPE`, which the corpus records).
3. **Declaration checks**: duplicate names (`TYP-DUPLICATE-DECL`), unknown
   types (`TYP-UNKNOWN-TYPE`), export version (`TYP-EXPORT-INVALID`), const
   evaluation (`TYP-NOT-CONSTANT`, `TYP-OPERATOR-MISMATCH`), trait/impl
   signature checks where the R6 subset supports them, conversion relation
   registration (`ERR-CONVERSION-*`), static coherence (`COH-*`) in later
   phases.
4. **Function checks**, over the AST, in this order per function so that later
   passes can rely on types:
   - typing, inference, patterns, fields, calls, returns, mutability
     (`TYP-*`);
   - effect-set inclusion and capability/authority checks (`EFX-*`, `CAP-*`);
   - ownership, linear, borrow/aliasing, region/atomic-place checks
     (`OWN-*`, `BRW-*`, `RGN-*`, `TYP-MISMATCH` for non-atomic places);
   - scope/task/cancel checks (`SCP-*`, `SYN-*` parser checks);
   - error-model checks: propagate/convert, panic class, live linear/
     capability at panic, termination boundary (`ERR-*`).
5. **Finalize**: sort diagnostics by `(start_byte, end_byte, code)`, deduplicate
   identical records, compute `ok` and `diagnostic_codes`.
6. **Lower** to TIR from the AST only when diagnostics are empty (or preserve
   the current compile-program path until the AST lowering is complete). A
   separate check entry returns only the diagnostics document; a compile entry
   must not emit TIR when any error diagnostic exists.

The selfhost checker should accumulate diagnostics rather than stop at the
first error. This changes `err_pos` semantics: parser and checker diagnostics
must feed one diagnostics table; stage0's first-error ordering for
parser-level recovery is not required for R6 parity because the corpus cases
are single-diagnostic except the two-code capability escape case.

### 3.4 R6 phases

| Phase | Scope | Corpus / code families |
|---|---|---|
| R6.0 | Foundation: AST/arena or facts, span table, diagnostics table and JSON envelope, registry projection, CLI entry, multi-diagnostic finalization; parser-level `SYN-*` checks needed by the corpus | `SYN-ATOMIC-TIER-INVALID`, `SYN-TASK-OUTSIDE-SCOPE`; enables all later phases |
| R6.1 | Types, local inference, operators, calls/arity, returns, mutability, records/fields, arrays, enums, tuples, patterns/exhaustiveness | `TYP-MISMATCH`, `TYP-OPERATOR-MISMATCH`, `TYP-NOT-CALLABLE`, `TYP-RETURN-MISMATCH`, `TYP-ARITY-MISMATCH`, `TYP-IMMUTABLE-ASSIGN`, `TYP-UNKNOWN-FIELD`, `TYP-MISSING-FIELD`, `TYP-PATTERN-MISMATCH`, `TYP-NON-EXHAUSTIVE-MATCH`, `TYP-ARRAY-SIZE`; also the core `TYP-UNKNOWN-NAME`/`TYP-UNKNOWN-TYPE`/`TYP-DUPLICATE-DECL` family |
| R6.2 | Effect sets and capabilities: effect inclusion over call paths, capability classes, grants, attenuation rights, provenance, lexical revocation, capability linearity, scope escape | `EFX-OUTSIDE-SET`, `CAP-ABSENT`, `CAP-RIGHTS-WIDEN`, `CAP-RIGHT-ABSENT`, `CAP-SCOPE-ESCAPE`, `OWN-LINEAR-LEAK` for capabilities; later `CAP-UNTRACEABLE-PARENT`, `CAP-DERIVED-NON-ATTENUABLE`, `EFX-CANCEL-WITHOUT-TOKEN` |
| R6.3 | Ownership, linear, borrow, atomic place/tier, region escape | `OWN-USE-AFTER-MOVE`, `OWN-MOVE-OF-BORROWED`, `OWN-LINEAR-LEAK`, `BRW-MUTABLE-ALIAS`, `BRW-ALIASING-VIOLATION`, `BRW-DANGLING-REFERENCE`, `TYP-MISMATCH` for non-atomic places; later `OWN-LINEAR-DUPLICATE`, `BRW-LIFETIME-MISMATCH`, `RGN-ESCAPE`, `RGN-ALLOCATOR-MISMATCH` |
| R6.4 | Structured scopes, tasks, cancellation, sibling data races | `SCP-DATA-RACE`, `SCP-CANCEL-MISUSE`, `SYN-TASK-OUTSIDE-SCOPE`; later `SCP-TASK-ESCAPE`, `SCP-JOIN-ESCAPE` |
| R6.5 | Error model: `Result`/`Option` propagation, conversion relations, panic classification, live linear/capability at panic, termination boundary | `ERR-PROPAGATE-OPERAND`, `ERR-PROPAGATE-RETURN-MISMATCH`, `ERR-CONVERSION-MISSING`, `ERR-CONVERSION-NOT-FAILURE-PATH`; later `ERR-CONVERSION-AMBIGUOUS`, `ERR-CONVERSION-CHAIN`, `ERR-CONVERSION-BLANKET`, `ERR-PANIC-*` |
| R6.6 | Whole-build semantics: traits/impls and coherence, generics/monomorphization, const-evaluation limits and budget diagnostics | `TYP-TRAIT-BOUND-NOT-SATISFIED`, `TYP-IMPL-SIGNATURE-MISMATCH`, `COH-ORPHAN`, `COH-OVERLAP`, `COH-GEN-OVERLAP`, `TYP-NOT-CONSTANT`, `BUDGET-*`, `MONO-*`; also `TYP-CONFLICTING-INFERENCE`, `TYP-UNRESOLVED-INFERENCE`, `TYP-EXPORT-INVALID` as the type system reaches them |

R6.0-R6.5 are the original acceptance base. The expanded R6.6 slice below now
covers generic function parameter binding and call inference, trait and impl
declaration prescan, impl signature conformance (including the `Convert`
return-type exception), trait/impl method bodies, trait-bound existence and
satisfaction, same-module overlap coherence with strict `impl special` ordering,
multi-module bundle checks (`COH-ORPHAN` and cross-module overlap/signature
checks), generic record/enum declarations and generic nominal type arguments,
and multi-diagnostic accumulation. `COH-GEN-OVERLAP` remains a stage0
generation-reload API check and is never emitted by single-source
`themis-check`; monomorphization caps, const-evaluation budget diagnostics,
exact diagnostic-text/span parity and TIR spans/source maps remain open.
Section 3.6 records the implemented R6.6 details and limits.

### 3.6 R6.6 bounded slice (implemented)

The R6.6 slice lives in `selfhost/src/55_r66_traits.themis` (composed into
`selfhost/compiler.themis` by `scripts/build_selfhost.py`, fragment 7) and adds
minimal hooks in `50_checker.themis` and one state setter in
`10_core_text_state.themis`.

Implemented:

- **Generic parameters and call inference.** Generic-parameter brackets
  `[name[:bound], ...]` are parsed for functions, trait methods, impls and impl
  methods; lifetime brackets `[region a, ...]` are recognised and skipped
  (the grammar makes them disjoint from generic parameters). Generic parameter
  names shadow type names in signatures and bodies and are encoded as
  `gvar:name`. At a call, arguments are matched against parameter type patterns
  with a bounded text-type unifier (primitives, records structurally by field
  after instantiating their generic field types, enums nominally with generic
  arguments, Option/Result/array/tuple/slice/linear/atomic/borrow/fn/capability);
  bindings are inferred left to right; a bound generic variable reused
  inconsistently emits `TYP-CONFLICTING-INFERENCE`; a mismatched non-generic
  argument emits `TYP-MISMATCH`; a callee return type that still contains an
  unbound callee generic parameter emits `TYP-UNRESOLVED-INFERENCE`. Generic
  arguments forwarded from a caller's generic parameter to another generic call
  are supported (the forwarded type keeps the caller's `gvar:` and is not
  treated as unresolved for bound checks).
- **Trait declarations.** `trait NAME [generics] do fn ... end` is parsed into a
  separate table of generic parameters, method list and method signatures;
  generic bounds must name declared traits, otherwise
  `TYP-TRAIT-BOUND-NOT-SATISFIED` is emitted at the bound span.
- **Impl declarations and signature conformance.** `impl [special] [generics]
  TRAIT for TYPE do fn ... end` records trait name, `for` type, generics,
  `special` marker and method signatures with spans. For a declared trait with
  at most one generic parameter (matching stage0's check boundary), every trait
  method is compared with the impl method: parameter count and types after
  substituting the trait generic parameter with the impl `for` type, return type
  (with stage0's `Convert`/`convert_err` exception), and effect-set equality.
  Missing methods, extra methods, parameter/return/effect mismatches emit
  `TYP-IMPL-SIGNATURE-MISMATCH` at the impl or method span. An impl naming an
  undeclared trait or an undeclared `for` type emits `TYP-UNKNOWN-TYPE` and is
  excluded from coherence, matching stage0.
- **Trait/impl method bodies.** `ck66_check_impl_item` parses each impl method
  header and checks its body with `ck_check_fn_ctx`, with the impl generics and
  method generics in scope; return-type and effect-set errors in a body are
  reported (`TYP-RETURN-MISMATCH`, `EFX-OUTSIDE-SET`, and the existing body
  checks). Missing/extra/mismatched method signatures are still reported from
  the prescan tables.
- **Trait-bound checking.** Every `gvar:` parameter with a trait bound is
  checked: at a call, after inference, a concrete (non-`gvar`/non-unknown) type
  argument must unify with at least one impl head for that trait, otherwise
  `TYP-TRAIT-BOUND-NOT-SATISFIED` is emitted at the call; generic/unknown
  argument types skip the concrete check (stage0 behavior). Impl and trait
  generic bounds are checked for declared-trait existence at declaration spans.
  Generic impl heads such as `impl [t] stamp for box<t>` match instantiated
  generic records (for example `box<Int>`) using the structural record unifier
  after field substitution.
- **Same-module and cross-module coherence.** For every pair of impls of the
  same declared trait whose `for` types unify (both heads' generic parameters
  flexible, with occurs check and consistency for repeated variables), two
  non-special impls are `COH-OVERLAP`; a pair involving a `special` impl is
  allowed only when one head is strictly more specific than the other (one-way
  coverage: the more specific head is an instance of the more general head and
  not vice versa) and the more specific impl is the `special` one. Record heads
  compare structurally by fields (with generic fields instantiated); generic
  impl heads such as `[t] Trait for t` unify with concrete heads and with each
  other. Coherence runs across all modules in a bundle.
- **Generic nominal records and enums.** Declarations parse optional generic
  parameters before the body (`record box[t] { ... }`, `enum opt[t] { ... }`)
  and record the declaration's generic names (`recgp:`/`enumgp:`); fields and
  payload types may use those parameters. Uses parse generic type arguments
  (`box<Int>`, `opt<box<Int>>`, multi-parameter `pair<Int, Bool>`), encode them
  as `rec:NAME<args>`/`enum:NAME<args>`, and emit `TYP-ARITY-MISMATCH` when
  the argument count does not match. Record field access, record literals,
  field assignment and placement instantiate the declaration fields with the
  use-site arguments; generic enum variant construction infers type arguments
  from the payload arguments and/or the expected type, and pattern matching
  instantiates payload types from the scrutinee's enum arguments. Generic
  nominal unification is nominal for enums (base name and argument-wise
  unification) and structural for records (fields instantiated on both sides).
- **Multi-module bundle mode.** `check_program` accepts one or more concatenated
  module declarations: `ck66_prescan_all` loops module headers and item prescans
  (records, enums, traits and impls all carry ownership tags), then
  `ck66_check_decls` performs build-wide impl conformance and coherence, then
  `ck66_check_all` checks each module's items. An impl record stores its owner
  module id. `COH-ORPHAN` is emitted at the impl span when the trait is
  declared, the `for` type is known, and neither the trait owner nor any
  `rec:`/`enum:` type named in the `for` type is owned by the impl module;
  conformance and coherence still run. The selfhost CLI still accepts one source
  path; multi-module corpus cases concatenate the files into a temporary
  `bundle.themis` for the selfhost checker, while stage0 receives the original
  files and emits per-file spans.
- **Diagnostics and multi-error behavior.** R6.6 diagnostics use registered
  codes, the existing diagnostics JSON envelope with spans, and a force-append
  path so independent declaration/coherence/call diagnostics accumulate.
  `check_program` deduplicates emitted codes so `diagnostic_codes` is a set;
  `ck_cat` maps `COH-*` to category `coherence`. Pattern mismatch and
  exhaustiveness diagnostics are force-appended so a wrong variant pattern in a
  non-exhaustive match reports both `TYP-PATTERN-MISMATCH` and
  `TYP-NON-EXHAUSTIVE-MATCH` like stage0.
- **Field-unification fix.** Structural record unification now checks all
  fields of both field lists (the previous base case stopped after the first
  field when the left list was exhausted, which blocked generic impl matching);
  records with equal field names/counts still match structurally as in stage0.

Not implemented in this slice (declared limits):

- `COH-GEN-OVERLAP`: stage0 `themis-check` never emits it for a single build;
  it is produced by the generation-coherence library API when a live generation
  and an incoming generation overlap. The selfhost checker has no generation
  pair or reload mode, and the launcher interface is outside this task's write
  scope.
- Trait/impl method bodies are checked with the bounded local checker, not the
  full stage0 ownership/effect/coherence analysis; diagnostics inside bodies
  use the same approximate spans as other R6 checks.
- Trait signature conformance is skipped when a trait has more than one generic
  parameter, matching stage0 `check_impls`' current boundary.
- Monomorphization caps (`MONO-*`), const-evaluation budget/validity
  (`TYP-NOT-CONSTANT`, `BUDGET-*`), export-version and duplicate/unknown-name
  families beyond the cases listed above remain open.
- Record/enum/trait declarations are prescanned in source order; a generic
  record/enum must be declared before it is used in a signature in the same
  module (stage0 resolves module-wide; the selfhost single-pass prescan does
  not). Cross-module duplicate declarations, imports and an interface table are
  not resolved; multi-module input is a concatenated bundle and selfhost spans
  are bundle-relative (`file: <selfhost-check>`), not stage0 per-file spans.
- Generic nominal support is bounded: generic enum constructor inference uses
  argument payload types and/or the expected type; no monomorphization,
  specialization or generic const evaluation is performed; generic patterns
  other than variant payload binding are not added.
- Match-arm body type mismatches reported `TYP-MISMATCH` at the arm where
  stage0 reports a context-dependent `TYP-RETURN-MISMATCH` in return position
  in the R6.6 slice; R6.7 section 3.7 closes the return-position case via the
  `@mcode` context and stage0 fields/spans.
- R6.6 diagnostics use approximate spans for some declaration-level checks
  (impl span for missing methods/impl bounds; call position for bound failures)
  where stage0 points at the bound or method span; R6.7 section 3.7 adds exact
  fields/text/spans for the 19 marked fixtures/10 codes and exact spans for
  the 5 multi-module negatives; the remaining diagnostics still use default
  parity fields and approximate spans.
- TIR spans/source maps were open in the R6.6 slice (TIR 0.0.10 is span-free
  per TIR-12); R6.7 section 3.7 adds the `--span-table` function-span sidecar
  and validator, while block/instruction spans, ECMA-426/DWARF projections and
  stage0/LLVM consumption remain open.

### 3.7 R6.7 bounded slice: diagnostic parity, per-file spans and TIR span sidecar (implemented)

Diagnostic parity and source mapping:

- **Structured stage0-shaped diagnostics.** `ck_diag_add` and the new
  `ck7_diag_rich` emit the stage0 fields `actual`, `category`, `code`,
  `constraints`, `expected`, `related`, `remediation`, `rendered`,
  `schema_version`, `severity`, `span`, `subject` (the selfhost-only
  `message` field was removed). Stage0's rendered formula is used (`line
  L:C: CODE: expected <entries joined " or ">, found <actual>`, or `found
  <actual>` when expected is empty). `ck7_ty_display` mirrors stage0 type text
  for primitives, generic enums, Option/Result, arrays, records and generic
  variables; `ck7_json_list` builds escaped expected/constraint arrays.
  Diagnostics are deduplicated by exact JSON item so repeated scan paths do not
  emit duplicate diagnostic objects.
- **Exact parity subset.** 19 single-file negative fixtures are marked
  `"parity": "exact"` in `tests/selfhost/typecheck-corpus/manifest.json` and
  carry `expected_diagnostics` captured from stage0. They cover 10 codes:
  `TYP-MISMATCH`, `TYP-RETURN-MISMATCH`, `TYP-UNKNOWN-FIELD`,
  `TYP-PATTERN-MISMATCH`, `TYP-NON-EXHAUSTIVE-MATCH`,
  `TYP-TRAIT-BOUND-NOT-SATISFIED`, `TYP-UNKNOWN-TYPE`, `TYP-ARITY-MISMATCH`,
  `TYP-IMPL-SIGNATURE-MISMATCH` (extra method) and
  `TYP-CONFLICTING-INFERENCE`. The runner compares the whole diagnostic list
  (fields, related/remediation/subject, rendered text and seven-field spans)
  for both stage0 and selfhost runs, so parity is part of the corpus gate
  rather than an optional check.
- **Per-file spans for multi-module bundles.** The selfhost checker accepts
  `// @themis-file <path>` comment markers before modules. `ck7_marker_next`
  skips whitespace/comments/markers before each module header; `ck_header`
  records `file|module_start|base_byte|base_line` in the `@modmap` env key.
  `ck7_span_obj` maps bundle offsets back to per-file byte/line/column and the
  marker's `file`; entries are stored without env-delimiter characters and
  parsed with a bounded digit parser. The corpus runner gives selfhost runs a
  marker bundle for every case (single and multi-module) and passes the same
  repo-relative paths to stage0, so all 5 multi-module negative fixtures match
  stage0's seven-field spans exactly (`"span_parity": true`). Direct selfhost
  CLI invocations without markers keep `file: <selfhost-check>` and raw
  offsets.
- **Diagnostic gaps closed in this slice.** Trait/impl bound existence is
  validated once via `ck66_gparams_check` at the bound span (removing the
  duplicate `ck66_bounds_exist` emission at the head/name span); impl bounds use
  `ck66_gparams_check`; extra-method mismatches, generic nominal arity, unknown
  trait/type and generic conflicting inference use rich diagnostics with exact
  spans. In return position `ck_ret` sets `@mcode=TYP-RETURN-MISMATCH` so match
  arm body mismatches report `TYP-RETURN-MISMATCH` with expected/actual/spans
  instead of `TYP-MISMATCH`; non-return contexts keep `TYP-MISMATCH`. This
  residual code gap was verified ad hoc against stage0 and no corpus fixture
  was added (corpus stays 81 cases).

TIR function-span sidecar:

- **CLI/launcher.** `selfhost/launcher.c` accepts `--span-table PATH` in
  compile mode (rejected with `--check`), opens a fifth file-backed output sink
  next to `PATH`, passes its handle as the last `compile_program` argument
  (`out_span`), closes/renames it atomically with the TIR output, and cleans it
  up on failure. The compiler state (`mstate`) carries the `out_span` handle;
  `emit_span` writes it. The launcher worker stack was raised from 64 MiB to
  128 MiB because the larger R6.7 state/record and added code exceeded the old
  stack on the compiler self-source (bus error); the TIR output itself is
  byte-identical with and without `--span-table`.
- **Schema and rows.** The sidecar is `themis.selfhost_span_table.v1`:
  `schema_version` `"1.0"`, `record_kind` `"selfhost_span_table"`, `producer`
  `"themis-selfhost"`, `tir_schema_version` `"0.0.9"`, `module_id`,
  `source_revision` and ordered `rows`. Each row maps one TIR function node id
  (`tir_node_id` `fN`, matching `module.functions[].id`) with `node_kind`
  `"function"`, `display_name`, `byte_start/byte_end` and
  `line_start/line_end/col_start/col_end` from the `fn` keyword through the
  closing `end`. TIR remains span-free (0.0.9); the sidecar is separate and
  does not alter canonical TIR hashes.
- **Verification tooling.** `tests/selfhost/typecheck-corpus/check_span_sidecar.py`
  validates exact record/row keys, module/source/TIR metadata, row order and
  ids/names against the TIR functions, span bounds and line/column math (with
  `--source`), and the `fn`...`end` slice; it prints a deterministic JSON result
  and exits non-zero on failure. `tests/selfhost/run_selfhost_suite.py` passes
  `--span-table` for stage1 and stage2 self-compiles and validates both
  sidecars inside the existing self-compile/byte-identity checks (canonical
  check count stays 447), and records `stage1_span_table`/`stage2_span_table`
  artifact hashes when RESULTS are written.

Declared limits of the R6.7 slice:

- Exact field/text/span parity covers the 19 marked fixtures and 10 codes, and
  exact span parity covers the 5 multi-module negatives. The other 62 cases
  keep full code/category/registry/span-presence checks, but their diagnostics
  carry default parity fields (`expected: []`, `constraints: []`, `related: []`,
  `remediation: null`, `subject: null`, `actual` = internal message, rendered
  `found <message>`); per-code stage0 text/related/remediation for the remaining
  codes is not yet ported. Diagnostic array order is not sorted by stage0's
  `(file, start_byte, end_byte, code)` key, so multi-diagnostic ordering remains
  a parity target.
- Sidecar rows cover functions parsed through `parse_fn` only. Blocks,
  instructions, terminators, declarations, exports, runtime checks and
  region/row-to-instruction paths are not yet mapped; the schema is a separate
  selfhost record, not the ABI `themis.span_table.v1`, and there is no ECMA-426
  generated-line map or DWARF projection yet. A TIR-carried spans schema bump
  (Option 2) remains deferred to a dedicated schema/release cycle.
- Stage0 LLVM's `stage1.o.span_table.json`/`.sourcemap.json` remain generated
  zero-coordinate artifacts for selfhost TIR; wiring the selfhost sidecar into
  the stage0 build/source-map tooling is a later integration step.

### 3.5 Diagnostic envelope and CLI

The selfhost compiler has no filesystem or argv access. Two interface shapes are
possible:

- **Additive export in the same module** (recommended): keep
  `compile_program (source, allocator) -> Text` for compilation; add a check
  entry such as `check_program (source, file: Text, allocator) -> Text` that
  returns the diagnostics JSON document. The C launcher or a thin Rust driver
  reads the file path, calls the check export and writes the JSON document.
  Keeping a separate entry avoids changing the existing bootstrap and corpus
  calls; `file` is supplied by the caller so `span.file` matches the input
  path.
- **Extend `compile_program`** to return diagnostics JSON in check mode
  selected by an argument. This changes every existing caller and the
  `ERROR: ` contract; it is less safe for the bootstrap fixed point.

The R6 document should follow the stage0 `themis-check --json` envelope for the
fields the corpus compares: top-level `schema_version`, `ok`,
`diagnostic_codes`, `diagnostics`; per-diagnostic `code`, `category`,
`severity`, `schema_version`, `span`, `expected`, `actual`, `constraints`,
`related`, `rendered`. Metadata fields (`compile_time_budgets`,
`monomorphization_caps`, `impl_selection`, `modules`, `specializations`) can be
emitted as empty/default records initially and filled only when R6.6 covers
them. The compiler embeds the code/category/severity projection of the
registry; a deterministic test must check that projection against
`spec/diagnostics/registry.json` so the two cannot drift.

## 4. Rule-to-stage0-diagnostic mapping

The mapping below is the contract for R6. "Corpus" names the delivered
acceptance cases. "Phase" is from section 3.4. Additional codes are listed
because they are part of the V1 static-semantics registry even though the
bounded corpus does not exercise them.

### 4.1 Codes exercised by the acceptance corpus (37 distinct codes)

| Rule family / stage0 rule | Code (category) | Corpus negative(s) | R6 phase |
|---|---|---|---|
| Annotation/initializer, argument, field, array/tuple element, record field and non-atomic place type mismatch | `TYP-MISMATCH` (`type`) | `neg_type_mismatch_let`, `neg_array_element_type`, `neg_tuple_element_type`, `neg_record_field_type`, `neg_atomic_place_not_atomic` | R6.1 / R6.3 |
| Operator requires `Bool`/`Int`/`Text`/`Bytes` operand types | `TYP-OPERATOR-MISMATCH` (`type`) | `neg_operator_mismatch` | R6.1 |
| Callee is not callable (non-function local) | `TYP-NOT-CALLABLE` (`type`) | `neg_not_callable` | R6.1 |
| Return expression vs declared return type | `TYP-RETURN-MISMATCH` (`type`) | `neg_return_mismatch` | R6.1 |
| Call argument count vs declared arity | `TYP-ARITY-MISMATCH` (`type`) | `neg_arity_mismatch` | R6.1 |
| Assignment to immutable `let` binding | `TYP-IMMUTABLE-ASSIGN` (`type`) | `neg_immutable_assign` | R6.1 |
| Field access on a record without that field | `TYP-UNKNOWN-FIELD` (`type`) | `neg_record_unknown_field` | R6.1 |
| Record literal missing a declared field | `TYP-MISSING-FIELD` (`type`) | `neg_record_missing_field` | R6.1 |
| Pattern arm type incompatible with scrutinee | `TYP-PATTERN-MISMATCH` (`type`) | `neg_enum_pattern_mismatch` | R6.1 |
| Match arms do not cover all enum variants/values | `TYP-NON-EXHAUSTIVE-MATCH` (`type`) | `neg_non_exhaustive_match` | R6.1 |
| Array size must be a positive `u64` literal | `TYP-ARRAY-SIZE` (`type`) | `neg_array_size` | R6.1 |
| Declared effect set of caller excludes a reachable callee effect | `EFX-OUTSIDE-SET` (`effect`) | `neg_effect_outside_set` | R6.2 |
| Classed effect on call path has no live capability of that class | `CAP-ABSENT` (`capability`) | `neg_capability_absent` | R6.2 |
| Attenuation rights must be a subset of parent rights | `CAP-RIGHTS-WIDEN` (`capability`) | `neg_capability_rights_widen` | R6.2 |
| Callee `requires RIGHT` not held by caller's live capability | `CAP-RIGHT-ABSENT` (`capability`) | `neg_capability_right_absent` | R6.2 |
| Capability derived inside a scope escapes the scope | `CAP-SCOPE-ESCAPE` (`capability`) | `neg_capability_scope_escape` | R6.2 |
| Linear value (including a capability) unconsumed at return/scope end | `OWN-LINEAR-LEAK` (`ownership`) | `neg_capability_scope_escape`, `neg_capability_linear_leak` | R6.2 / R6.3 |
| Read/use of a moved binding | `OWN-USE-AFTER-MOVE` (`ownership`) | `neg_use_after_move` | R6.3 |
| Move of a value while a borrow of it is live | `OWN-MOVE-OF-BORROWED` (`ownership`) | `neg_move_of_borrowed` | R6.3 |
| Conflicting mutable/shared borrows overlap | `BRW-MUTABLE-ALIAS` (`borrow`) | `neg_mutable_alias` | R6.3 |
| Shared creation/read while a mutable borrow is live | `BRW-ALIASING-VIOLATION` (`borrow`) | `neg_aliasing_violation` | R6.3 |
| Reference to `let`-local storage with a declared lifetime or `static` | `BRW-DANGLING-REFERENCE` (`borrow`) | `neg_dangling_reference` | R6.3 |
| Atomic tier outside `seq`/`relaxed` | `SYN-ATOMIC-TIER-INVALID` (`syntax`) | `neg_atomic_tier_invalid` | R6.0 |
| `task` statement outside any structured scope | `SYN-TASK-OUTSIDE-SCOPE` (`syntax`) | `neg_task_outside_scope` | R6.0 / R6.4 |
| Two sibling tasks access the same place with a write and not both atomic | `SCP-DATA-RACE` (`scope`) | `neg_data_race` | R6.4 |
| Cancel token used without threading the `cancel` effect / active scope token | `SCP-CANCEL-MISUSE` (`scope`) | `neg_cancel_misuse` | R6.4 |
| `propagate` on a non-`Result`/non-`Option` operand | `ERR-PROPAGATE-OPERAND` (`error`) | `neg_propagate_operand` | R6.5 |
| `propagate` failure type does not match enclosing return | `ERR-PROPAGATE-RETURN-MISMATCH` (`error`) | `neg_propagate_return_mismatch` | R6.5 |
| `convert_to` target has no declared conversion relation | `ERR-CONVERSION-MISSING` (`error`) | `neg_conversion_missing` | R6.5 |
| `convert_to` outside a failure path | `ERR-CONVERSION-NOT-FAILURE-PATH` (`error`) | `neg_conversion_not_failure_path` | R6.5 |
| Trait bound on a generic parameter names an undeclared trait or is unsatisfied at a call | `TYP-TRAIT-BOUND-NOT-SATISFIED` (`type`) | `neg_r66_bound_trait_missing`, `neg_r66_bound_not_satisfied`, `neg_r66_impl_bound_missing`, `neg_r66_trait_bound_missing`, `neg_r66_generic_bound_unmet` | R6.6 |
| Impl method signature does not conform to the trait method list | `TYP-IMPL-SIGNATURE-MISMATCH` (`type`) | `neg_r66_impl_signature_mismatch`, `neg_r66_impl_missing_method`, `neg_r66_impl_extra_method`, `neg_r66_impl_effects_mismatch`, `neg_r66_impl_sig_and_overlap`, `neg_r66_cross_module_impl_signature` | R6.6 |
| Undeclared trait or `for` type named by an impl | `TYP-UNKNOWN-TYPE` (`type`) | `neg_r66_unknown_impl_trait`, `neg_r66_unknown_impl_type` | R6.6 |
| Two overlapping impls of one trait in the build | `COH-OVERLAP` (`coherence`) | `neg_r66_coh_overlap_same`, `neg_r66_coh_overlap_blanket`, `neg_r66_special_same_head`, `neg_r66_impl_sig_and_overlap`, `neg_r66_cross_module_overlap` | R6.6 |
| Impl of a foreign trait for a foreign type | `COH-ORPHAN` (`coherence`) | `neg_r66_orphan_foreign_trait_foreign_type`, `neg_r66_orphan_foreign_trait_primitive`, `neg_r66_orphan_blanket_foreign_trait` | R6.6 (multi-module bundle) |
| Generic inference bound one parameter inconsistently across arguments | `TYP-CONFLICTING-INFERENCE` (`type`) | `neg_r66_generic_conflicting` | R6.6 |
| Generic return type still unbound after call-site inference | `TYP-UNRESOLVED-INFERENCE` (`type`) | `neg_r66_generic_unresolved` | R6.6 |

### 4.2 Additional V1 registry codes and their R6 disposition

These codes are not all in the 81-case corpus (the R6.6 codes that are in the
corpus are listed in sections 2.2 and 4.1); they are recorded so the mapping is
complete and so R6 does not silently ignore a family.

| Family / code | Stage0 meaning | R6 disposition |
|---|---|---|
| `TYP-UNKNOWN-NAME`, `TYP-UNKNOWN-TYPE`, `TYP-DUPLICATE-DECL` | Unresolved value/type name; duplicate declaration or local | `TYP-UNKNOWN-TYPE` is emitted by R6.6 for impls naming an undeclared trait or `for` type (corpus cases); other unknown-name/duplicate cases remain R6.1 gaps |
| `TYP-CONFLICTING-INFERENCE`, `TYP-UNRESOLVED-INFERENCE` | Generic/local inference conflict; return-only unresolved variable | Implemented for generic function calls in the R6.6 slice (corpus cases `neg_r66_generic_conflicting`, `neg_r66_generic_unresolved`); local non-generic inference cases remain R6.1 |
| `TYP-TRAIT-BOUND-NOT-SATISFIED`, `TYP-IMPL-SIGNATURE-MISMATCH`, `COH-OVERLAP` | Trait bound existence/satisfaction, impl signature conformance, trait/impl method-body checks, overlap coherence | Implemented in the R6.6 bounded slice (corpus cases above; includes strict `impl special` ordering, multi-module overlap/signature checks, and trait/impl method-body return/effect errors) |
| `COH-ORPHAN` | Impl whose trait and every type are foreign to the declaring module | Implemented for concatenated multi-module bundles: ownership tags on traits, records and enums plus impl owner module id; emitted with conformance/coherence still running. CLI still accepts one source path; corpus multi-module cases bundle sources |
| `COH-GEN-OVERLAP` | Live/incoming generation impl overlap | Not implemented: stage0 emits it only from the generation-coherence API, never from single-source `themis-check`; selfhost has no generation pair/reload mode |
| `TYP-EXPORT-INVALID`, `TYP-NOT-CONSTANT` | Export version and const-expression validity | Open (not in the R6.6 bounded slice) |
| `TYP-IMPL-SIGNATURE-MISMATCH` (special impls) | Method signature mismatch, including special impls | Implemented: signature conformance applies to `impl special` methods as to ordinary impls; strict specialization ordering is checked in coherence |
| `CAP-UNTRACEABLE-PARENT`, `CAP-DERIVED-NON-ATTENUABLE` | Forged capability lineage; deriving a non-attenuable class | R6.2 |
| `CAP-ANALYSIS-PARTIAL`, `EFX-ANALYSIS-PARTIAL` | Coverage markers for partial analysis (reserved; not emitted by stage0 `themis-check` in the delivered corpus) | Follow stage0 coverage rules only; do not invent partial markers. If R6 cannot analyze a construct, fail closed as stated in section 5.4 |
| `OWN-LINEAR-DUPLICATE` | Second use of a linear binding | R6.3 |
| `OWN-UNINITIALIZED-USE` | Reserved; V1 has no uninitialized `let`, so stage0 does not emit it | Do not emit; document as reserved |
| `BRW-LIFETIME-MISMATCH` | Undeclared lifetime name or returned reference lifetime differs from declared output | R6.3 |
| `RGN-ESCAPE`, `RGN-ALLOCATOR-MISMATCH` | Region/arena escape and allocator mismatch | R6.2/R6.3 (`region.rs` model) |
| `RGN-RELEASE-LIVE-VALUE`, `RGN-GENERATION-EXPIRED` | Reserved for reachability release; no release operation in this syntax | Do not emit; document as reserved |
| `SCP-TASK-ESCAPE`, `SCP-JOIN-ESCAPE` | Task handle/join escape beyond structured scope (parser and scope rules) | R6.4 |
| `EFX-CANCEL-WITHOUT-TOKEN` | Cancel effect without the token path | R6.4 |
| `ERR-CONVERSION-AMBIGUOUS`, `ERR-CONVERSION-CHAIN`, `ERR-CONVERSION-BLANKET` | Overlapping/transitive/blanket conversion relations | R6.5 |
| `ERR-PANIC-LIVE-LINEAR`, `ERR-PANIC-LIVE-CAPABILITY`, `ERR-PANIC-BOUNDARY-MIX`, `ERR-PANIC-IMPLICIT-UNWIND` | Panic reachable while linear/capability live; termination boundary; implicit unwind | R6.5 |
| `ERR-RUNTIME-CHECK-UNATTRIBUTED` | Runtime-check record without path/termination attribution | R6.5 (metadata side) |
| `BUDGET-CYCLE`, `BUDGET-DEPTH-LIMIT`, `BUDGET-TYPE-LENGTH-LIMIT`, `BUDGET-FUEL-LIMIT`, `BUDGET-OVERRIDE-UNBOUNDED`, `MONO-*` | Compile-time budgets and monomorphization caps | Stage0-only after R6; declared out of the R6 checker acceptance base |
| `SYN-*` family other than the corpus pair | Grammar, token, reserved-word, scope-header and malformed-construct diagnostics | Parser conformance is a separate workstream; R6 shares the parser diagnostics it needs for corpus parity |

## 5. Borrow, linear and capability scope analysis approach

### 5.1 Stage0 model to reproduce (not strengthen silently)

R6 should implement the bounded stage0 models, not a stronger checker that
would reject valid V1 programs. The relevant stage0 decisions are documented
in the module headers of `ownership.rs`, `region.rs`, `scope.rs`,
`concurrency.rs`, `effects.rs` and `capability.rs`:

- **Moves are explicit**: a value moves only through `move p`, by returning a
  place, or by passing a place to a `move` parameter. Plain reads do not move.
  One level of record fields is tracked; moving `x.f` marks `f` moved, a later
  whole use or `x.f` use is `OWN-USE-AFTER-MOVE`, other fields stay usable, and
  reassignment restores it.
- **Linear resources**: a `linear T` parameter/`let`, or a `let` whose value is
  a moved/read linear place, may be used exactly once and is consumed by
  `move`, `ret`, or a `move` parameter. Second use is `OWN-LINEAR-DUPLICATE`;
  an unconsumed linear binding at normal return or scope exit is
  `OWN-LINEAR-LEAK`; overwriting a live linear binding is `OWN-LINEAR-LEAK`.
- **Borrows (tree_borrows declared)**: a borrow is live from creation to the
  last syntactic use of its binding variable in the enclosing block; an
  unused borrow dies at its `let`. Shared/shared overlaps are allowed;
  mutable/mutable and shared/mutable overlaps are `BRW-MUTABLE-ALIAS`; a shared
  creation or read while a mutable borrow is live is `BRW-ALIASING-VIOLATION`;
  moving a borrowed value is `OWN-MOVE-OF-BORROWED`; assigning a borrowed
  value is `BRW-ALIASING-VIOLATION`; creating a reference to `let`-local
  storage with a declared lifetime or `static` is `BRW-DANGLING-REFERENCE`;
  returning local storage is `BRW-DANGLING-REFERENCE`; a wrong or undeclared
  returned lifetime is `BRW-LIFETIME-MISMATCH`. Full NLL dataflow and interior
  mutability are intentionally omitted.
- **Control flow**: `if`/`match` branches are walked on a copy of the state and
  merged; a value moved or consumed on one path is moved/partly consumed at
  the merge (conservative). Per-path leak beyond that merge is not analysed;
  statements after `ret` are still walked (unreachable code is not pruned).
- **Regions/arenas**: every allocating operation must be lexically inside a
  `region`/`arena` block and use that block's allocator binding; value origin
  regions are tracked syntactically; escape forms include storing into a
  `borrow static` or outer binding, returning past the block, passing to an
  outer-region parameter, and merging different-origin branches. Field reads
  do not carry the record's region; per-element origins are conservative.
- **Effects**: a function's declared effect set must include every declared
  effect of every reachable module call. Only callee-declared effects
  propagate; builtin operations are not mapped to effects; `low_level` and
  `dispatch` functions mark coverage incomplete. Trait/impl effect equality
  belongs to signature checking (`TYP-IMPL-SIGNATURE-MISMATCH`).
- **Capabilities**: capabilities are linear by construction, carry an origin
  grant boundary, class and derivation lineage; attenuation narrows rights to a
  subset of the parent and consumes the parent; non-attenuable classes
  (`process_control`, `ffi`, `device`) may never be derived; there is no
  ambient authority: a callee declaring a classed effect requires a live
  capability of that class on the call path, and a callee `requires RIGHT` list
  must be satisfied by the caller's live capability rights. Lexical revocation
  occurs when the grant/derivation scope exits; use after revocation is
  `CAP-SCOPE-ESCAPE` and/or `OWN-LINEAR-LEAK` as in the corpus fixture.
- **Scope/task**: a structured scope must name a cancel token that is a
  `cancel` parameter of the enclosing fn or of an enclosing active scope; a
  `cancel` parameter used as a scope token or at a checkpoint must be threaded
  through the declared effect set. A child task exists only inside a structured
  scope; task handles are owned by the declaring scope. Sibling tasks overlap
  (they are all spawned before the scope-exit join); parent scope-body
  statements after a spawn conflict with that child. Two accesses to the same
  shared place root conflict when at least one is a write and the pair is not
  both atomic (`SCP-DATA-RACE`).

### 5.2 Selfhost checker state and analysis

The R6 checker operates over the Option B AST per function, with a per-function
context:

- **Bindings**: name/symbol id, type id, mutability, linear flag, moved flag,
  moved-field set, borrow cell, scope depth, initialization/consumption state.
- **Borrow table**: borrow id, target root/path, mutability, region/lifetime,
  creation statement index, last-use statement index, live interval, kind
  (shared/mutable), and whether the target is local/param/field.
- **Capability table**: name, capability symbol, class, rights set, parent
  chain, root boundary, origin scope depth, consumed flag, derived flag.
- **Region/scope stacks**: lexical region/arena block handles and allocators;
  structured scope entries (cancel token, tasks, parent-statement index);
  cancel parameters and declared effect set.
- **Task accesses**: per child task, a list of shared place roots/paths and
  read/write/atomic kinds; parent statement index of each spawn; compare
  sibling task pairs and parent-after-spawn statements.
- **Call facts**: callee symbol, declared parameter modifiers and effects,
  capability parameters/requires, generic substitution if in R6.6, return
  type.
- **Diagnostics list**: structured records with code, category, severity,
  span pair, expected/actual/constraints text and related spans.

Analysis is a structured walk over statements and expressions:

1. evaluate expressions in source order, updating the binding table for
   `let`/assignment/field assignment, checking expression types and calls;
2. snapshot/merge state at `if` and `match` arms and at scope/task bodies;
3. at `return` and scope exit, run linear/capability consumption and leak
   checks; at block exit, drop borrows whose last use ended;
4. at call sites, check argument/effect/capability requirements against the
   callee's declared signature and the caller's live bindings, and consume
   linear/capability arguments passed to `move`/linear parameters;
5. at task bodies, collect shared-place accesses separately from the parent
   and merge only the facts the task boundary preserves;
6. after all functions, check effect inclusion across the call graph and the
   declaration/coherence/conversion tables (phase dependent).

Cross-function information is limited to declared signatures, effects,
capability parameters/requires, conversion relations and the trait/impl tables
available in the R6 subset. Function bodies are not used as summaries for
callers, matching stage0.

### 5.3 Branch joins, ordering and determinism

Stage0 walks branches on a copy and merges conservatively; R6 should do the
same. Branch-local diagnostics are emitted at their source spans; state after
a branch is the join of arm states (moved if moved in any arm; consumed if
consumed in any arm; a linear binding consumed in every arm is consumed; a
binding live in any arm is checked for leaks at its scope exit). Because V1 has
no loops, there is no loop fixpoint for local flow; recursion is handled only
through declared signatures. Diagnostics are collected for the whole module
and sorted by `(start_byte, end_byte, code)` before output; the checker must not
depend on hash-map iteration order (use ordered tables or sort before emitting)
so repeated runs are byte-identical.

### 5.4 Soundness limits and fail-closed rule

R6 must not be more permissive than stage0 on the supported V1 subset. The
following limits are inherited and must be declared in R6 results:

- no NLL dataflow, no interior mutability, no alias analysis beyond local
  bindings and one-level record fields; borrow liveness is syntactic to the
  last use in the enclosing block;
- branch merge is conservative but per-path leak beyond the merge and
  unreachable code after `ret` are not analysed, matching stage0;
- interprocedural analysis is signature-based only: no body summaries for
  ownership, effects, capabilities or effects of callbacks/function values;
- effects are callee-declared only; builtin operations are not mapped to
  effects; `low_level`/`dispatch` coverage is incomplete in stage0 and R6 must
  not report an incomplete analysis as complete;
- region/lifetime analysis is lexical and syntactic, not a full lifetime
  checker; FFI/callback boundaries and dynamic dispatch limits are stage0
  limits;
- trait/impl coherence, generics/monomorphization, conversion relation
  coherence, compile-time budgets and multi-module/reload behavior are outside
  R6.0-R6.5 and remain stage0-owned; the corpus does not claim them;
- span coverage is per diagnostic, not per TIR instruction; TIR remains
  span-free in R6.0-R6.5 (section 6).

Fail-closed rule: if the selfhost checker cannot analyze a construct in its
declared subset, it must not report the module as checked. It must either
reject with a registered code that matches stage0 for the construct, or, if the
construct is outside the R6 subset, emit a declared unsupported-check result
and leave the program stage0-owned. R6 does not get a new "accept because
unchecked" path. If a generic "unsupported" diagnostic is required, that is an
additive registry change (section 7.3), not an implicit pass. Differential
testing against stage0 must treat any false acceptance (stage0 rejects, R6
accepts) as a soundness failure; false rejections of valid programs are
completeness bugs that must be fixed or the construct moved out of the R6
subset with a declared boundary.

## 6. Spans and source maps

### 6.1 Current representation

Stage0 `Span` in `themis_lexer` is `{file, start_byte, end_byte, start_line,
start_col, end_line, end_col}` with 1-based line and column and byte offsets
into the UTF-8 source; the JSON span in a diagnostic carries those seven
fields. Stage0 keeps the full source file name per parse. The selfhost compiler
currently has only `p.p.pos` (a byte offset) and a first-error string
`ERROR: ... at <offset>`; `parse_type` and type helpers keep type codes and
discard source positions; the pre-scan parses signatures separately from the
main pass, so a single source location must be re-established for declaration
spans unless the pre-scan records them.

### 6.2 Options

**Option 1 - byte spans in the AST, line/column derived at diagnostic time
(recommended for R6).** Record `{start_byte, end_byte}` in AST/declaration
nodes during parsing (the parser already tracks `pos`; start positions must be
captured before `skip_ws`/recursive descent consumes tokens). Build a
line-start table over `source` once at initialization; render line/column from
byte offsets in `O(log lines)` or a linear scan when a diagnostic is emitted.
`span.file` comes from the check entry's file argument or the launcher path.
No TIR change, no hash/version change, no LLVM change. This matches the
`themis-check --json` diagnostic span contract at the byte and line/column
shape level and supports the corpus acceptance gate. Exact byte-for-byte span
equality with stage0 is a separate target because token boundaries and
end-of-token spans must be matched rule by rule.

**Option 2 - TIR span table or per-instruction spans.** Add an optional
`spans`/`source_map` field to TIR (schema 0.0.10 or later) and propagate it
through `tir-lower`, `tir-check`, canonical validation/hashing and optionally
LLVM debug information. This is the right path if source maps must be
available to downstream consumers (verifier/translator/debugger) or embedded in
the canonical TIR record. It is not needed for the R6 typecheck acceptance
base and has high coupling: a TIR schema version bump re-baselines canonical
fixtures and hashes, the canonicalization version, preservation/TIR suites,
mutation pins and release records, and requires stage0 Rust changes in
`compiler/crates/tir` (validation, hashing, JSON), `tir-check`, `tir-lower`,
the selfhost emitter, `llvm` and the build/driver tooling. Adding spans as
metadata that is hashed or rejected by the current strict validator is not a
local change.

**Option 3 - sidecar source map.** Emit a deterministic sidecar document next
to TIR (for example `*.tir.map.json`) mapping function/region/block/instruction
or symbol/path ids to spans, without changing TIR 0.0.9 or its hash. This
avoids TIR schema/validator/LLVM changes, but requires a defined file format,
deterministic ordering, a producer flag and consumers (diagnostic/tooling
code) that know to read it. It is the lighter alternative to Option 2 if
source maps are needed before a TIR schema change is accepted; it does not give
the verifier source spans by itself.

**Option 4 - LLVM debug information / DWARF.** Emit line tables or debug
locations in `compiler/crates/llvm`. This is a backend feature for native
debugging/source maps, not a prerequisite for the R6 checker; it can consume
the Option 1 spans if ever required.

**Recommendation:** implement Option 1 in R6.0 and keep TIR span-free through
R6.5. Choose Option 3 only if a source-map artifact is required before a TIR
version decision; choose Option 2 only with an explicit TIR schema and release
re-baseline plan; defer Option 4. Do not claim source-map completeness while
TIR remains at 0.0.9 without spans (the TIR schema itself records TIR-12 as
partial).

### 6.3 Diagnostic text and ordering

Stage0 diagnostic ordering in `finalize` is `(file, start_byte, end_byte,
code)` and duplicates are removed. R6 should sort the same way for a single
module. The stage0 `rendered` format is
`line L:C: CODE: expected <expected>, found <actual>`; the corpus does not
require text parity, and R6.0 can emit structurally valid records with the same
code/category/severity/span and reasonable expected/actual/constraints text.
Text parity for a representative set should be added as an explicit R6
follow-up only after codes/categories/spans are stable, so that diagnostic
wording does not block the checker gate.

### 6.4 R6.6 investigation update: diagnostics spans and TIR source maps

- **Diagnostic spans (Option 1) are implemented for the checked subset.**
  `ck_diag_add` derives byte spans from parser byte offsets and computes
  1-based line/column with `ck_line`/`ck_col` for single-source inputs; the
  resulting object carries the seven registry span fields with
  `file: <selfhost-check>`. Multi-module corpus cases bundle sources into one
  file, so spans are bundle-relative; exact byte/line equality with stage0's
  per-file spans and diagnostic text/`expected`/`actual`/`constraints` fields
  are still not emitted or compared. Some declaration-level R6.6 spans remain
  approximate.
- **TIR remains span-free.** TIR schema/canonical form 0.0.10 records TIR-12
  source maps as partial; selfhost emission stays deterministic span-free TIR
  (0.0.9 for no-import programs, 0.0.10 for import-using per-module TIR).
  During this round stage0's `themis-lower`/LLVM toolchain produced the
  existing companion artifacts `stage1.o.span_table.json` (`record_kind:
  span_table`, `themis.span_table.v1`) and `stage1.o.sourcemap.json` (ECMA-426
  projection) for the stage1 object. `compiler/crates/llvm/src/span.rs`
  generates rows from TIR node ids with `generated: true` and zero coordinates
  when the TIR has no span information; `sourcemap.rs` only projects those
  rows. These artifacts therefore confirm the sidecar plumbing already exists
  on the stage0/LLVM side but contain no real source coordinates for
  selfhost-emitted TIR.
- **R6.7 selfhost sidecar slice (implemented, bounded):** the launcher now
  accepts `--span-table PATH`, opens a fifth sink, and passes `out_span` to
  `compile_program`; the compiler emits `themis.selfhost_span_table.v1`
  function rows (`fN` -> `fn`..`end` byte/line/col) and leaves TIR 0.0.9
  byte-identical. `check_span_sidecar.py` validates rows against the TIR and
  source, and the selfhost suite validates stage1 and stage2 sidecars (860
  rows for the compiler source; stage1==stage2 sidecars byte-identical). The
  schema is separate from the ABI `themis.span_table.v1`; block/instruction/
  terminator rows, generated-line ECMA-426 projection, DWARF, and wiring into
  the stage0/LLVM span-table consumer remain for later R6.7 rounds. A
  TIR-carried spans schema bump (Option 2) stays deferred to a dedicated
  schema/release cycle with explicit re-baseline; no source-map completeness
  is claimed while TIR remains span-free.

## 7. Stage0 Rust, TIR and LLVM changes needed

### 7.1 Needed for the R6 checker and the acceptance gate

**None** in stage0 Rust, TIR or LLVM for the checker itself. R6 will be implemented
in `selfhost/compiler.themis` using the language subset accepted by the
previous selfhost generation; stage0 `themis-check` remains the reference
oracle and the corpus runner compares a selfhost check command through
`--themis-check`. The C launcher and the stage0 build binaries already exist;
the checker runs inside the selfhost compiler's check entry.

The one interface change is a check entry and a way to pass the input file
name. If a Rust driver is used to invoke the selfhost check export and emit
the JSON document, that is a small CLI/driver addition (new binary or mode in
an existing build tool), not a typeck, TIR or LLVM semantic change. The
selfhost compiler has no filesystem access; the driver (or launcher) supplies
the source text and file name and writes the returned JSON. If the selfhost
compiler itself emits the JSON envelope and the launcher writes it, no Rust
change is needed at all; only the C launcher's invocation path for check mode
is extended.

### 7.2 Needed if selfhost diagnostics replace `themis-check` in the toolchain

- A driver that runs the selfhost check entry and emits the stage0-compatible
  JSON document and exit status; if this is a new Rust binary or a mode of
  `themis-build`, its CLI and tests are Rust-side additions. The existing
  `tests/type`, `tests/effects`, `tests/ownership`, `tests/errors` and the
  selfhost corpus runners would need an explicit opt-in mode for the selfhost
  checker; stage0 remains the default reference until R6 parity is complete.
- If a selfhost-check wrapper is used, `--themis-check` in this corpus runner
  is the comparison hook; it must return the same document shape and exit code
  as `themis-check --json --check` for the compared fields.

### 7.3 Needed if new diagnostic codes are introduced

R6.0 avoids new codes: the corpus codes are existing registry entries. If a
later phase needs a code that is not registered (for example a general
unsupported-check code), the additive registry path is:

- `spec/diagnostics/registry.json`: add the code with category, severity and
  description; additive schema `1.x` change and registry_version bump;
- `spec/diagnostics/themis-diagnostics-registry.md`: add the table row and any
  schema note; `spec/diagnostics/fixtures/` if a schema-level fixture changes;
- `compiler/crates/diag-adapt/src/registry.rs`: keep the registry projection
  list in sync if the code is consumed there;
- any pinned documentation and tests that assert the registry version or code
  count.

Stage0 `themis-check` would not emit such a code unless its own logic changes;
that is a separate stage0 typeck change. The preference is to reuse the
existing codes (`CAP-ANALYSIS-PARTIAL` and `EFX-ANALYSIS-PARTIAL` are already
registered coverage markers, though stage0 `themis-check` does not emit them
in this corpus) and to define unsupported constructs outside the checked
subset rather than inventing per-construct codes.

### 7.4 Needed if spans/source maps go into TIR

If R6 or a follow-on requires TIR-carried spans (Option 2 in section 6):

- `spec/tir/themis-tir-schema.md`: additive schema extension and version bump;
  update TIR-12 source-map coverage from partial; record the new optional
  fields and their canonical ordering/hash participation;
- `compiler/crates/tir/src/validate.rs`: accept and validate the new fields
  (the current validator is strict; unknown fields are rejected);
- `compiler/crates/tir/src/hash.rs` and canonicalization: include or exclude
  the fields explicitly; any change to canonical hash input requires
  re-baselining `expected-tir-hashes.json` and the positive/negative fixtures;
- `compiler/crates/tir/src/json.rs` (and any JCS/canonical helpers) for
  serialization;
- `compiler/crates/tir-lower`: emit spans from source/lowering;
- `selfhost/compiler.themis`: emit the same span structure from the AST;
- `tir-check` / verifier crates: accept the schema version and validate
  spans (version window policy in the TIR spec);
- `compiler/crates/llvm`: only if spans feed debug info/source maps; otherwise
  it can ignore the fields;
- `themis-build`/metadata and the preservation, translator, TIR and release
  fixtures/pins: re-baseline affected records, mutation pins and release
  counts. This is a cross-cutting change and needs its own decision/landing
  record; it is not a prerequisite for R6.0-R6.5.

A sidecar source map (Option 3) avoids all TIR schema/validator/hash/LLVM
changes; it needs only a deterministic file format, an emitter flag/driver and
consumers that read it. It should still be recorded as a new artifact in the
build design if adopted.

### 7.5 No changes required

- Stage0 type checker rules and diagnostics registry codes for the corpus
  codes: R6 mirrors them; stage0 is unchanged.
- Runtime, VM, verifier, translator, LLVM and host runtime: no change for the
  R6 checker.
- `tests/type`, `tests/effects`, `tests/ownership`, `tests/errors` and
  `tests/selfhost/corpus`: remain stage0 gates; the new R6 corpus is
  independent and additive.

## 8. Bootstrap constraints for the selfhost source

- The R6 compiler code is itself compiled by the previous selfhost generation
  in the stage1 -> stage2 fixed point. New checker code must therefore stay
  inside the language subset that the previous generation accepts until a
  deliberate bootstrap step. Using only records, enums, `Text`, `Int`, `Bool`,
  `Option`, arrays and functions in the existing style avoids breaking the
  fixed point; relying on a newly added front-end feature before the previous
  stage accepts it would make stage1 and stage2 diverge.
- The self-compile uses a raised declared recursion budget (4,000,000 frames
  in the bootstrap build metadata) because the compiler source is large;
  adding an AST/checker increases source size, parse depth and allocator use.
  R6 must re-measure compile time, memory/allocation and the recursion budget
  and re-baseline `tests/selfhost/RESULTS.*`, the bootstrap gate records and
  TIR/object hashes in the landing round. It must not silently lower the
  budget or claim old hashes.
- Stage1==stage2 TIR identity and stage2==stage3 object identity remain the
  fixed-point gate. R6 changes will change those hashes; the owner of the
  selfhost compiler records the new hashes after a clean-tree run.
- The stage0-built selfhost compiler is trusted only as the seed; passing R6
  corpus with stage0 does not make the selfhost checker an independent
  assurance authority. The verifier and TIR hash remain stage0 toolchain
  checks.

## 9. Test and gate plan

1. **Oracle stability gate (delivered and extended):** `python3
   tests/selfhost/typecheck-corpus/run_typecheck_corpus.py` passes 81/81 with
   stage0 `themis-check`; repeated runs are byte-identical; the five declared
   positives with `run.build: true` build and run through stage0 `themis-build`
   at exit 0; `positive_scope_task`, the five R6.6 generic positives and the two
   R6.6 orphan positives (11 check-only in total) are check-only with their
   reasons recorded.
2. **R6.0-R6.7 selfhost gate (working):** the selfhost check entry emits a
   deterministic, registry-valid diagnostic document for the corpus; the runner
   with `--themis-check <stage1-or-stage2>` reports 81/81 on both stage1 and the
   stage2 fixed-point compiler (`RESULTS-selfhost.*`), including exact parity
   for the 19 `parity: exact` fixtures and seven-field span parity for the 5
   multi-module negatives via `// @themis-file` marker bundles. The R6.6 slice
   covers multi-module bundles (`COH-ORPHAN` and cross-module coherence),
   trait/impl method bodies, and generic record/enum declarations and nominal
   type arguments; R6.7 adds exact diagnostic fields/text/spans for the marked
   subset, per-file multi-module spans and the `--span-table` function-span
   sidecar validated in the canonical suite. It does not yet cover
   `COH-GEN-OVERLAP`, monomorphization/const budgets, forward type
   declarations, diagnostic parity for the remaining codes, or
   block/instruction/ECMA-426/DWARF source maps.
3. **Per-phase gates (future):** each R6.1-R6.5 phase adds its corpus cases
   and differential cases from `tests/type`, `tests/effects`, `tests/ownership`,
   `tests/errors` (positive and negative, single-module subset). False
   acceptance is a blocker; false rejection of valid cases is a completeness
   bug that must be fixed or declared as an out-of-subset boundary.
4. **Expanded parity gate (future):** add cases for the additional codes in
   section 4.2 that the phase claims; record the exact code/category/span
   comparison in a tracked RESULTS file. The current corpus remains the
   smallest stable gate and is not weakened to make a selfhost checker pass.
5. **Regression gates:** every selfhost round keeps the existing bootstrap
   suite, full-language corpus, stage1==stage2 TIR identity and stage2==stage3
   object identity green; `python3 scripts/check-docs.py` and `--self-test`
   pass after documentation changes; `cargo test` suites for stage0 remain
   green because stage0 rules are not modified by R6.

## 10. Risks and open decisions

- **AST refactor size and bootstrap risk:** moving from single-pass emitter to
  AST + checker is the largest selfhost change so far; it can break
  stage1/stage2 identity. Mitigation: stage the AST introduction behind a
  compile path that still emits the same TIR; add AST-lowering equality tests
  against the old emitter on the existing corpus before enabling checks.
- **Multiple diagnostics vs current first-error state:** parser recovery and
  error accumulation change control flow; ensure the first error still maps to
  exit 1 and that no partial TIR is emitted.
- **Rule drift from stage0:** R6 must mirror stage0's bounded models. Any
  divergence must be resolved in favor of the oracle or recorded as an explicit
  stage0 change (not a silent difference). The corpus should grow as rules are
  added.
- **Diagnostic text parity:** current corpus does not compare text; exact
  wording parity may be expensive. Decide whether R6 accepts structural parity
  (codes/categories/spans) and treats wording as a follow-up.
- **New codes / partial markers:** avoid unless needed; decide whether
  `CAP-ANALYSIS-PARTIAL`/`EFX-ANALYSIS-PARTIAL` or a new unsupported-check
  diagnostic is used for out-of-subset constructs. The registry is additive
  under schema 1.x but every new code is a cross-cutting documentation and
  stage0-consumer change.
- **TIR spans/source maps:** decide whether R6 needs TIR-carried spans (large
  schema/hash/pin change) or a sidecar (smaller, new artifact). The R6
  acceptance base needs neither.
- **Generics/traits/monomorphization:** R6.6 is the largest remaining
  semantic area; keep it explicitly stage0-owned until the earlier phases are
  stable.

## 11. References

- [Full-language coverage and R4/R5/R6 plan](selfhost-full-language-coverage.md)
- [Selfhost bootstrap design](selfhost-bootstrap.md)
- [THEMIS-SELFHOST-001](../../spec/selfhost/themis-selfhost-bootstrap.md)
- [Typecheck corpus README](../../tests/selfhost/typecheck-corpus/README.md), [manifest](../../tests/selfhost/typecheck-corpus/manifest.json), [runner](../../tests/selfhost/typecheck-corpus/run_typecheck_corpus.py), [RESULTS](../../tests/selfhost/typecheck-corpus/RESULTS.md)
- [TIR schema 0.0.9](../../spec/tir/themis-tir-schema.md), especially TIR-12 source maps and provenance (partial)
- [Diagnostics registry](../../spec/diagnostics/themis-diagnostics-registry.md) and [registry.json](../../spec/diagnostics/registry.json)
- [Diagnostic schema fixture](../../spec/diagnostics/fixtures/diagnostic-1.2.json)
- [Language design specification](../../spec/language/themis-language-design-spec.md)
- Stage0 reference sources: `compiler/crates/typeck/src/check.rs`, `ownership.rs`, `region.rs`, `scope.rs`, `concurrency.rs`, `effects.rs`, `capability.rs`, `error_model.rs`, `json.rs`, `diag.rs`; selfhost sources: `selfhost/compiler.themis`, `selfhost/launcher.c`.

## 12. Revision history

| Version | Date | Change |
|---|---|---|
| 0.1.0 | 1 January 2027 | Initial R6 design and acceptance-base record: 40-case stage0 typecheck corpus (6 positive, 34 negative, 30 distinct registered codes), architecture options and recommendation, rule-to-diagnostic mapping, borrow/linear/capability analysis model and soundness limits, span/source-map options, stage0 change list. R6 not implemented. |
| 0.2.0 | 2 January 2027 | R6.0-R6.5 implementation status recorded; R6.6 bounded slice added: generic function parameters/inference, trait/impl prescan, impl signature conformance, trait-bound checks, same-module overlap coherence with strict `impl special` ordering, multi-diagnostic accumulation; corpus extended from 40 to 59 cases (9 positive, 50 negative, 36 distinct codes); selfhost checker 59/59 on stage1 and stage2; `COH-ORPHAN`/`COH-GEN-OVERLAP`, method bodies, generic record/enum types, monomorphization/const budgets and TIR spans/source maps recorded as limits. |
| 0.3.0 | 2 January 2027 | R6.6 continuation slice: multi-module source bundle mode with `COH-ORPHAN` and cross-module coherence/signature checks; trait/impl method-body checking; generic record/enum declarations, generic nominal type arguments, generic variant inference/pattern payload instantiation, generic impl bound matching; structural record field-unification fix; forced pattern/exhaustiveness accumulation matching stage0 on wrong-enum patterns. Corpus extended from 59 to 81 cases (16 positive, 65 negative, 37 distinct codes; 7 multi-module, 11 check-only positives); selfhost checker 81/81 on stage1 and stage2; `COH-GEN-OVERLAP`, monomorphization/const budgets, forward type declarations, match-arm diagnostic-code context gap, diagnostic-text/exact-span parity and TIR spans/source maps remain open. |
| 0.4.0 | 2 January 2027 | R6.7 slice: stage0-shaped diagnostic fields/rendered text for all emitted diagnostics; exact diagnostic parity (fields, rendered text, seven-field spans) for 19 marked fixtures covering 10 codes; per-file `// @themis-file` marker bundle mapping giving exact spans for 5 multi-module negatives and runner-relative paths; duplicate bound-diagnostic fix and return-position match-arm mismatch code fix; selfhost `--span-table PATH` launcher flag with `themis.selfhost_span_table.v1` function-span sidecar (860 rows for compiler source, stage1==stage2, TIR byte-identical with/without flag), validator tool and suite validation; launcher worker stack 64→128 MiB. 81/81 typecheck corpus, 447/447 canonical and 340/340 corpus remain green; remaining limits: parity for other 62 cases, multi-diagnostic ordering, block/instruction/ECMA-426/DWARF source maps, `COH-GEN-OVERLAP`, mono/const budgets. |
| 0.4.1 | 2 January 2027 | S38 Patch A checker-safety re-record (no plan or corpus-contract change): rich `check_program` now terminates on malformed input with clean SYN diagnostics (`examples/invalid.themis` -> `SYN-EXPECTED-TOKEN`, `neg_string_unterminated.themis` -> `SYN-UNTERMINATED-STRING`, `ret @` -> `SYN-DISALLOWED-TOKEN`, `ret =` -> `SYN-EXPECTED-EXPR`) instead of recursing; `compile_program` and valid-module TIR unchanged. Aggregate 406,185 B / 6,257 lines / 860 declarations sha256 `c2f1f595...`; current fixed point TIR `52484409...` (26,433,726 bytes) / object `437bbb17...` (15,058,168 bytes) / sidecar `d0d68caf...` (860 rows, 149,416 bytes); clean records canonical 447/447 at `8536f7a4` (`RESULTS` `27b7f361`), corpus 340/340 at `3fe125aa` (`RESULTS` `0afbae6f`), workspace 16/16 at `400394e4` (`RESULTS` `c06713de`); typecheck corpus remains 81/81 on stage0 and stage1/stage2. Pre-Patch-A legacy values (aggregate `145363b0...`, TIR `aea6d736...`, object `581d83e0...`, sidecar `e356442d...`) reproduce only the old source and remain history. |
