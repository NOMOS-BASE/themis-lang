# FEATURE-MAP -- DR-LDS-O14 closed V1 subset to grammar conformance suites

Source of the closed feature list: `docs/decisions/DR-LDS-O14.md` (DECIDED,
closed and frozen). Every row maps the feature to its DR-LDS-O14 conformance
test ID and to the tracked grammar suite/fixture witnesses that exist in
`tests/grammar/`. Grammar suites prove the surface syntax and rejection of the
grammar artifact only; semantic checks of the same test IDs are Stage A/B work
in WP-07, WP-08, WP-09, WP-10 and WP-15.

Suite IDs: GX-CON-POS-01 (positive), GX-CON-NEG-01 (negative), GX-CON-AMB-01
(ambiguity), GX-CON-RT-01 (round-trip), GX-CON-CAN-01 (canonical determinism),
GX-CON-ID-01 (naming policy revision check), GX-CON-STR-01 (string escape
revision check).

## Supported features (12)

| # | Feature (DR-LDS-O14) | DR test id | Grammar suite / test id | Fixture witness |
|---|---|---|---|---|
| F01 | Closed keyword and operator set; no macros, abbreviations, user-defined operators or implicit conversions | SUB-KW-01 | GX-CON-POS-01, GX-CON-NEG-01 | cases/positive/samples/C2-1.themis; cases/negative/rejects/reject_0.themis (`handler` is now a post-V1 keyword; a bare module-level `handler h = 1` is SYN-UNEXPECTED-TOKEN), reject_1.themis (angle in expression), reject_4.themis (semicolon), reject_5.themis (label), reject_6.themis (export as ident) |
| F02 | Ownership, move and named-region borrowing | SUB-OWN-01 | GX-CON-POS-01, GX-CON-RT-01, GX-CON-CAN-01 | cases/positive/samples/C2-1.themis (`move owned`, `borrow r o`, `let mut x: linear Point`) |
| F03 | Lexical region and arena with an explicit allocator value | SUB-REG-01 | GX-CON-POS-01, GX-CON-RT-01, GX-CON-CAN-01 | cases/positive/samples/C2-1.themis (`region r alloc al`), cases/positive/tasks/ (region declarations across the 96-task corpus) |
| F04 | Linear resources: consumed once, leaked linear value rejected | SUB-LIN-01 | GX-CON-POS-01, GX-CON-NEG-01 | cases/positive/samples/C2-1.themis (`linear Point`); semantic rejection is WP-07+ |
| F05 | One structured task scope (V1 subset); post-V1 detached task surface added by grammar v1.3 | SUB-SCOPE-01 | GX-CON-POS-01, GX-CON-RT-01, GX-CON-CAN-01 | cases/positive/samples/C2-1.themis (`scope s do`); `cases/positive/samples/post_v1_detached_task.themis` (`detached task bg do ... end`); malformed `detached do` is SYN-EXPECTED-TOKEN |
| F06 | Two-tier atomics: seq and relaxed only | SUB-ATOM-01 | GX-CON-POS-01, GX-CON-AMB-01, GX-CON-NEG-01 | cases/positive/samples/C2-1.themis (`load seq`, `store relaxed`, `cas seq`); cases/ambiguity/probe_store.themis, probe_cas.themis; invalid tier template SYN-ATOMIC-TIER-INVALID (in-crate parser negative test) |
| F07 | One declared aliasing model (Tree Borrows family) | SUB-ALIAS-01 | GX-CON-POS-01, GX-CON-NEG-01 | every module header `aliasing tree_borrows` in cases/positive/; missing `aliasing tree_borrows` rejected by SYN-EXPECTED-KEYWORD |
| F08 | Explicit effect sets, linear capabilities and boundary grants | SUB-EFF-01, SUB-CAP-01 | GX-CON-POS-01, GX-CON-NEG-01 | cases/positive/samples/C2-1.themis (`effects io, heap`, `capability Fs`, `grant Fs at boundary stdout`); cases/negative/seeded/ (SYN-MISSING-EFFECTS witness, 7 inputs) |
| F09 | Bidirectional checking with local HM inference; boundary annotations mandatory | SUB-INF-01 | GX-CON-POS-01, GX-CON-NEG-01 | cases/positive/tasks/ (annotated fn/record/const boundaries, optional local `let` annotation); cases/negative/seeded/ (SYN-MISSING-TYPE-ANNOTATION, 7 inputs) |
| F10 | Monomorphized generics and traits with Rust-style coherence | SUB-GEN-01 | GX-CON-POS-01, GX-CON-RT-01, GX-CON-CAN-01 | cases/positive/samples/C2-1.themis (`trait Show[T]`, `impl Show for Point`, `fn use[T: Show]`, `Map<Text, Int>`) |
| F11 | Bounded const evaluation with declared budgets | SUB-CONST-01 | GX-CON-POS-01, GX-CON-RT-01, GX-CON-CAN-01 | cases/positive/samples/C2-1.themis (`const LIMIT: Int = 1024 budget 100`) |
| F12 | Module, lifecycle and generation constructs (module ID, generation ID, export table, dispatch, unload) | SUB-MOD-01 | GX-CON-POS-01, GX-CON-NEG-01, GX-CON-RT-01 | cases/positive/samples/C2-1.themis (`generation 2`, `export version 1 fn`, `dispatch`, `unload M`, `load "pkg.demo"`) |

## Excluded forms (8), each mapped to SUB-EXCL-01

| # | Excluded form (DR-LDS-O14) | DR test id | Grammar suite / test id | Fixture witness |
|---|---|---|---|---|
| X01 | Refinement types and dependent types | SUB-EXCL-01 | GX-CON-POS-01, GX-CON-NEG-01 | grammar v1.3 surface accepts `refine T where <expr>`, `secret T`, `declassify expr`, `array T IDENT`, `dependent fn` (`cases/positive/samples/post_v1_ifc_refinement.themis`, `post_v1_indexed_arrays_dependent_fn.themis`); missing `where` rejects with SYN-EXPECTED-TOKEN (`post_v1_neg_missing_where.themis`); V1 soundness is owned by the post-V1 semantic tasks |
| X02 | Type-level programming beyond bounded const evaluation | SUB-EXCL-01 | GX-CON-NEG-01 | reserved excluded word `typelevel`; SYN-EXCLUDED-CONSTRUCT, cases/negative/rejects/reject_0.themis |
| X03 | Trait specialization and negative impls | SUB-EXCL-01 | GX-CON-POS-01, GX-CON-NEG-01 | grammar v1.3 accepts `impl special [generics] Trait for Type do ... end` (`cases/positive/samples/post_v1_special_impl.themis`); cases/negative/rejects/reject_3.themis (`impl !Trait for Point` rejected, SYN-DISALLOWED-TOKEN); `negative` remains an excluded word |
| X04 | User-defined effect handlers | SUB-EXCL-01 | GX-CON-POS-01, GX-CON-NEG-01 | grammar v1.3 surface accepts `effect NAME do ... end`, `handler EXPR with { ... }`, `perform`, `resume` (`cases/positive/samples/post_v1_effect_handler.themis`); malformed handler shapes reject with SYN-EXPECTED-TOKEN/SYN-EXPECTED-IDENT (`post_v1_neg_handler_*.themis`); unknown effects still reject with SYN-UNKNOWN-EFFECT (`post_v1_neg_unknown_effect.themis`) |
| X05 | Row-polymorphic or Boolean effect inference | SUB-EXCL-01 | GX-CON-NEG-01 | effects clause mandatory (SYN-MISSING-EFFECTS, 7 cases/negative/seeded/ inputs); `where` is now a refinement-type keyword (grammar v1.3), not an excluded word; `effects` lists accept declared user effects only |
| X06 | Information-flow-control labels | SUB-EXCL-01 | GX-CON-POS-01, GX-CON-NEG-01 | grammar v1.3 surface accepts `secret T` and `declassify expr` (`cases/positive/samples/post_v1_ifc_refinement.themis`); `label`/`taint` remain excluded words and cases/negative/rejects/reject_5.themis (`let label = 1`) still rejects with SYN-EXCLUDED-CONSTRUCT |
| X07 | Detached tasks | SUB-EXCL-01 | GX-CON-POS-01, GX-CON-NEG-01 | grammar v1.3 accepts `detached task NAME do ... end` (`cases/positive/samples/post_v1_detached_task.themis`); `spawn` remains an excluded word; malformed `detached do` rejects with SYN-EXPECTED-TOKEN (`post_v1_neg_detached_missing_task.themis`); structured scope witness cases/positive/samples/C2-1.themis |
| X08 | Implicit conversions, user-defined operators and overload precedence, macros and abbreviations | SUB-EXCL-01 | GX-CON-NEG-01 | reserved excluded words `implicit`, `operator`, `overload`, `convert`, `abbrev`, `macro`; SYN-EXCLUDED-CONSTRUCT/ SYN-DISALLOWED-TOKEN witnesses cases/negative/rejects/reject_1.themis, reject_4.themis |

## Coverage count

Total features in DR-LDS-O14: 12 supported + 8 excluded forms = 20.
Features mapped in this file: 20 (F01-F12, X01-X08). Unmapped: 0.
Every row carries at least one DR test id and at least one grammar suite/test
id; no empty cell. The naming policy (DR-LDS-O02) and string escape form
(DR-LDS-O03) are cross-cutting syntax rules recorded under GX-CON-ID-01 and
GX-CON-STR-01 in RESULTS.md, not separate DR-LDS-O14 features.

## Post-V1 language surface (grammar v1.3, artifact 0.0.40)

Grammar v1.3 adds the post-V1 syntax surface (`docs/design/post-v1-language-syntax.md`):
information-flow `secret T` / `declassify expr`, refinement
`refine T where <expr>`, indexed/dependent arrays `array T IDENT` and
`dependent fn`, trait specialization `impl special ...`, detached tasks
`detached task NAME do ... end`, and user effects/`handler`/`perform`/`resume`.
The V1 `DR-LDS-O14` feature rows above are unchanged in meaning: these forms
were excluded from the V1 verified subset and are now accepted by the parser
and canonical printer only; post-V1 semantic checking/lowering is owned by the
post-V1 language tasks. Fixture witnesses are the `post_v1_*.themis` files
under `cases/positive/samples/` and `cases/negative/rejects/`. Keyword count is
125 and reserved excluded words are 11.
