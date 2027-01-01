# Independent TIR Verifier Release Record (WP-10, WP-32)

Status: non-normative design and release record.

## Release identity

- Tool: themis-verify/tir-verify 0.1.0 (`verifier_version` and report identity).
- Package name in the Cargo workspace: `themis-verify` (the verifier report carries tool version `0.1.0`; workspace package metadata remains `0.0.1`).
- Source commit: the commit that last revised this file; verify with
  `git log -1 -- docs/design/verifier-release-record.md`. The hash cannot be
  embedded before that commit exists.
- TIR schema version: `0.0.9` (canonical form version `0.0.9`); the report
  identity fields `tir_schema_version` and `canonical_form_version` carry
  `0.0.9` (`compiler/crates/verify/src/verify.rs`, constants in
  `compiler/crates/verify/src/schema.rs`). The independent structural schema
  check also accepts the `0.0.7` and `0.0.8` tuples in a compatibility window
  for producer/consumer crates outside WP-10/WP-32 (`ACCEPTED_SCHEMA_VERSIONS`
  in `compiler/crates/verify/src/schema.rs`); every emitted and hashed report
  document uses the `0.0.9` tuple (`TIR_SCHEMA_VERSION`,
  `CANONICAL_FORM_VERSION`).
- Ruleset: `themis-verify.obligations.v3`, ruleset version `0.2.0`
  (`RULESET`, `RULESET_VERSION` in `compiler/crates/verify/src/verify.rs`;
  the differential record uses the same ruleset identity).
- Report JSON identity: `verifier: "themis-verify"`, `verifier_version: "0.1.0"`, `ruleset: "themis-verify.obligations.v3"`, `ruleset_version: "0.2.0"`.
- Proof format: `themis-proof.v1` (WP-10 proof-object format v1, closed key set `checker_id`, `checker_version`, `conclusion`, `format`, `logic`, `logic_version`, `premises`, `proposition`, `rule_id`).
- Related decisions: [DR-ASR-D03](../decisions/DR-ASR-D03.md) (independent verifier obligation split; compiler and verifier are independently implemented and the verifier result is authoritative for its fragment) and [DR-ASR-D17](../decisions/DR-ASR-D17.md) (proof-carrying split; small checker against a fixed logic; `proven_static` requires a checked proof object).
- WP-32 TIR 0.0.9 surface accepted by the structural schema and the obligation
  rules: `requires` on `grant` capability arguments (non-empty, unique, closed
  rights in canonical order `read`, `write`, `call`, `attenuate`),
  `bytes_from_text`, `text_from_bytes`, `bytes_eq`, `fn_ref`, and
  `call_indirect`, plus the allocating one-byte constructor `byte_text`
  (53 closed instruction kinds; 47 in 0.0.8). The TIR schema
  still has 22 type kinds, 11 switch pattern kinds, 5 terminator kinds and 7
  region kinds.

## Obligation ids and disposition

The verifier reports all 11 obligation ids and never reports `absent`:

`VR-STRUCT`, `VR-OWN`, `VR-LIFE`, `VR-RGN`, `VR-SCP`, `VR-CONC`, `VR-EFF`, `VR-CAP`, `VR-ERR`, `VR-EXH`, `VR-ABI`.

- All 11 are defect-checked fragments: `VR-STRUCT` (canonical structural
  check, own v0.0.9 implementation, not `themis_tir::validate_document`),
  `VR-OWN`, `VR-LIFE`, `VR-RGN`, `VR-SCP`, `VR-CONC`, `VR-EFF`, `VR-CAP`,
  `VR-ERR`, `VR-EXH` and `VR-ABI`.
- v3 change: `VR-EXH` and `VR-ABI` are no longer structural-only `unsupported`
  obligations. They are independently re-derived from canonical TIR and emit
  per-function/per-module proven summary claims (`EXH-MATCH-DISCIPLINE`,
  `ABI-CONTRACT-DISCIPLINE`) or failed/unknown claims with rule ids.
- `VR-STRUCT` is the structural/canonical gate; its proven claim uses rule
  `STRUCT-CANONICAL` and its rejection claim uses the rejecting code
  (`TIR-18`, `TIR-20`, `TIR-21`, `TIR-22`, or a `VR-DECODE-*` code).

Every claim carries `claim_id` (`clm_000001` sequential in deterministic sorted
order), `evidence_id` (`evd_000001` matching one-to-one evidence), `location`,
`proposition`, `verdict`, `reason` where failed or unknown, and `proof` present
only for `proven_static`. Claims are sorted before id assignment by
`(obligation_id, domain, function, block, instruction, rule_id, proposition)`.
Evidence is `tir_span` with the deterministic TIR path from the claim location
and the optional `sha256:<digest>` TIR hash. Module-level `VR-ABI` claims use an
empty function location and the `$` TIR path.

## Closed rule table

Each failed claim uses the rule id as its failure code. The exact summary
proposition text below is the claimed property; failed and unknown rules use
the stable parametric proposition templates recorded beside the rule.

| Rule id | Obligation | Domain | Proposition |
|---|---|---|---|
| `STRUCT-CANONICAL` | `VR-STRUCT` | structural | The document is canonical TIR schema 0.0.9 and passes all independent structural rules |
| `OWN-LINEAR-USE-TWICE` | `VR-OWN` | ownership | Linear value `<v>` is used more than once in function `<f>` |
| `OWN-PANIC-LIVE-LINEAR` | `VR-OWN` | ownership | Panic instruction `<id>` occurs while linear value `<v>` is live in function `<f>` |
| `OWN-USE-AFTER-MOVE` | `VR-OWN` | ownership | Moved value `<v>` in function `<f>` is not used after move instruction `<id>` |
| `OWN-LINEAR-DISCIPLINE` | `VR-OWN` | ownership | Every linear or moved SSA value in function `<f>` is used at most once and no panic occurs while a linear value is live |
| `LIFE-ALIASING-UNSUPPORTED` | `VR-LIFE` | lifetime | Borrows of function `<f>` are analyzed under the declared Tree Borrows aliasing model |
| `LIFE-BORROW-REGION-UNDECLARED` | `VR-LIFE` | lifetime | Borrow type in function `<f>` names undeclared region `<r>` / Borrow instruction `<id>` in function `<f>` names undeclared region `<r>` |
| `LIFE-BORROW-RESULT-TYPE` | `VR-LIFE` | lifetime | Borrow result type of instruction `<id>` in function `<f>` matches region, mutability and borrowed value |
| `LIFE-BORROW-AFTER-MOVE` | `VR-LIFE` | lifetime | Borrow of value `<v>` in function `<f>` is formed after the value was moved |
| `LIFE-TREE-BORROWS-SUBSET` | `VR-LIFE` | lifetime | Borrows of function `<f>` respect declared named regions and are not formed on moved values under the declared Tree Borrows subset |
| `RGN-LOWLEVEL-UNKNOWN` | `VR-RGN` | region | Region behavior of function `<f>` is analyzed without low-level or unsupported constructs |
| `RGN-ALLOCATOR-MISMATCH` | `VR-RGN` | region | Allocation instruction `<id>` in function `<f>` uses the declared allocator of region `<r>` / `<kind> instruction <id>` in function `<f>` uses the declared allocator of region `<r>` |
| `RGN-REGION-UNKNOWN` | `VR-RGN` | region | Allocation instruction `<id>` in function `<f>` names known region `<r>` / Region declaration instruction `<id>` in function `<f>` matches a declared region_alloc region |
| `RGN-ESCAPE` | `VR-RGN` | region | Allocated value `<v>` does not escape region `<r>` in function `<f>` |
| `RGN-REGION-DISCIPLINE` | `VR-RGN` | region | Allocations in function `<f>` use the declared region allocator and no allocated value escapes its region |
| `SCP-SCOPE-REGION-FIELDS` | `VR-SCP` | scope | Scope region of function `<f>` declares policy, timeout and cancel token / Task region `<t>` in function `<f>` names a declared parent scope / `<op>` instruction `<id>` in function `<f>` names a task region / scope_join instruction `<id>` in function `<f>` names a declared scope |
| `SCP-JOIN-MISSING` | `VR-SCP` | scope | task_join instruction `<id>` in function `<f>` joins a spawned task / Task region `<t>` in function `<f>` is joined by a task_join instruction / Scope `<s>` exit block leaves the scope without task_join for task `<t>` / Scope `<s>` exit block leaves the scope without scope_join |
| `SCP-CANCEL-MISUSE` | `VR-SCP` | scope | cancel instruction `<id>` in function `<f>` names a declared cancel token |
| `SCP-STRUCTURED-DISCIPLINE` | `VR-SCP` | scope | Structured scope and task regions of function `<f>` declare policy, timeout, cancel token and parent scope and every task is spawned and joined |
| `CONC-INTERPROCEDURAL-UNKNOWN` | `VR-CONC` | concurrency | Concurrency of function `<f>` is analyzed with resolved call, dispatch and indirect call targets while tasks may run |
| `CONC-ATOMIC-PLACE-TYPE` | `VR-CONC` | concurrency | Atomic place of instruction `<id>` in function `<f>` has atomic type / Atomic tier of instruction `<id>` in function `<f>` is seq or relaxed / Atomic result type of instruction `<id>` in function `<f>` wraps the value type |
| `CONC-DATA-RACE` | `VR-CONC` | concurrency | Shared mutable value `<v>` does not cross task boundaries in function `<f>` |
| `CONC-ATOMIC-OPERAND-TYPE` | `VR-CONC` | concurrency | Atomic operands of instruction `<id>` in function `<f>` match its atomic place element type and declared result type |
| `CONC-DR-SUBSET` | `VR-CONC` | concurrency | Atomic accesses of function `<f>` are on declared atomic places with declared tiers and no non-atomic shared mutable value crosses a task boundary directly or through resolved calls under the declared DRF-SC subset |
| `EFF-ANALYSIS-INCOMPLETE` | `VR-EFF` | effect | Effects of function `<f>` are fully analyzed |
| `EFF-DISPATCH-UNKNOWN` | `VR-EFF` | effect | Effects of dynamic dispatch and indirect calls in function `<f>` are known |
| `EFF-OUTSIDE-SET` | `VR-EFF` | effect | Callee `<callee>` effect `<kw>` is outside the declared effect set of function `<f>` / Operation `<kind>` in function `<f>` requires effect `<kw>` |
| `EFF-INCLUSION` | `VR-EFF` | effect | Declared effect set of function `<f>` includes the effects of all operations and callees in the function |
| `CAP-ANALYSIS-INCOMPLETE` | `VR-CAP` | capability | Capability discipline of function `<f>` is fully analyzed |
| `CAP-GRANT-DECLARED` | `VR-CAP` | capability | Capability grant `<id>` in function `<f>` matches a declared grant boundary / Capability grant `<id>` in function `<f>` carries audit for a non-attenuable class |
| `CAP-AMBIENT` | `VR-CAP` | capability | Capability operand of instruction `<id>` in function `<f>` is not ambient |
| `CAP-ATTENUATION` | `VR-CAP` | capability | Attenuation rights of instruction `<id>` in function `<f>` are non-empty, unique and declared / Derived capability of instruction `<id>` in function `<f>` is attenuable / Derived rights of instruction `<id>` in function `<f>` are a subset of its parent rights |
| `CAP-REQUIRED-RIGHT` | `VR-CAP` | capability | Grant capability argument `<a>` of function `<f>` declares non-empty, unique, closed required rights / Call to `<callee>` in function `<f>` passes a capability value holding every right required by the grant parameter |
| `CAP-LINEAR-TWICE` | `VR-CAP` | capability | Capability value `<v>` is used at most once in function `<f>` |
| `CAP-DISCIPLINE` | `VR-CAP` | capability | Capabilities in function `<f>` are granted at declared boundaries, derive only attenuated rights, are not ambient, satisfy required rights at calls and are consumed linearly |
| `ERR-LOWLEVEL-UNKNOWN` | `VR-ERR` | error | Error model of function `<f>` is analyzed without low-level or unsupported constructs |
| `ERR-PROPAGATE-OPERAND` | `VR-ERR` | error | Propagate operand of instruction `<id>` in function `<f>` is a Result or Option / Propagate result type of instruction `<id>` in function `<f>` is the success element type / Propagate return type of function `<f>` matches the operand type |
| `ERR-CONVERSION-RELATION` | `VR-ERR` | error | Propagate conversion relation of instruction `<id>` in function `<f>` resolves / Propagate conversion relation of instruction `<id>` in function `<f>` maps the error types / Convert conversion relation of instruction `<id>` in function `<f>` resolves / Convert conversion relation of instruction `<id>` in function `<f>` maps operand to result |
| `ERR-PANIC-SITE` | `VR-ERR` | error | Panic class of instruction `<id>` in function `<f>` is declared / Panic termination of instruction `<id>` in function `<f>` matches the module termination / Panic runtime check of instruction `<id>` in function `<f>` is attributed to the function |
| `ERR-FAILURE-PATH` | `VR-ERR` | error | Failure path `<path_id>` in function `<f>` declares a coherent category, exit kind, node and conversion relation |
| `ERR-MODEL-DISCIPLINE` | `VR-ERR` | error | Error propagation, conversion relations, panic site attribution and failure paths in function `<f>` are coherent |
| `EXH-PATTERN-KIND` | `VR-EXH` | exhaustiveness | Every switch arm pattern of function `<f>` matches the scrutinee type / Every switch arm pattern of function `<f>` names a declared variant / Switch variant arm payload counts of function `<f>` match declared variant arity |
| `EXH-CLOSED-COVERAGE` | `VR-EXH` | exhaustiveness | Every closed match in function `<f>` covers every value of the scrutinee type or declares a default arm |
| `EXH-DEFAULT-DISPOSITION` | `VR-EXH` | exhaustiveness | Default arm of every match in function `<f>` is present exactly when the arms are not exhaustive |
| `EXH-ARM-UNIQUE` | `VR-EXH` | exhaustiveness | Switch arms of function `<f>` cover distinct closed values |
| `EXH-PAYLOAD-ATTRIBUTION` | `VR-EXH` | exhaustiveness | Payload reads in the arm branches of function `<f>` match the arm pattern and switch scrutinee |
| `EXH-MATCH-DISCIPLINE` | `VR-EXH` | exhaustiveness | Every closed match in function `<f>` is exhaustive or has a default arm and every arm pattern, default and payload binding is coherent |
| `ABI-ENTRY-SIGNATURE` | `VR-ABI` | abi | The themis_main entry of module `<m>` has the fixed () -> i64 signature |
| `ABI-ENTRY-SHAPE` | `VR-ABI` | abi | The reserved themis_main export of module `<m>` is a function program entry |
| `ABI-EXPORT-VISIBILITY` | `VR-ABI` | abi | Every function exported by module `<m>` has public visibility |
| `ABI-EXPORT-RESOLUTION` | `VR-ABI` | abi | Every export entry of module `<m>` resolves to the declared symbol and signature of its kind |
| `ABI-CAPABILITY-GRANT` | `VR-ABI` | abi | Every capability exported by module `<m>` carries a declared grant boundary |
| `ABI-DISPATCH-TARGET` | `VR-ABI` | abi | Every dispatch instruction of function `<f>` targets an exported function with the declared signature |
| `ABI-MODULE-CONTRACT` | `VR-ABI` | abi | Module `<m>` declares a stable identity and an accepted export table schema version / Symbol identifiers of module `<m>` are unique and resolve / Every function of module `<m>` has exactly one matching fn declaration |
| `ABI-CONTRACT-DISCIPLINE` | `VR-ABI` | abi | Export table, entry signature, function visibility, capability grants, dispatch targets and module declarations of module `<m>` are mutually consistent |

Structural rejection rules use the rejecting code directly as the failed
`VR-STRUCT` rule id: `TIR-18`, `TIR-20`, `TIR-21`, `TIR-22`,
`VR-DECODE-BYTE-LIMIT`, `VR-DECODE-DEPTH`, `VR-DECODE-NODES`,
`VR-DECODE-INSTRUCTIONS`, `VR-DECODE-TYPE-NESTING`, `VR-DECODE-JSON`.
A valid JSON document using a JSON float literal is rejected as canonical
projection failure `TIR-18` (the compiler diagnostic pipeline also reports
`TIR-18`); a standalone malformed byte stream is `VR-DECODE-JSON`.

## Unknown criteria and reasons

Unknown claims do not make the document verdict fail; they make the obligation
status `unknown` and suppress the summary claim for that function. If a proof
checker rejects an emitted proof, the claim becomes `unknown` with reason
`proof_rejected:<code>` and never remains `proven_static`. `VR-EXH` and
`VR-ABI` have no unknown triggers under the v3 ruleset: both re-derive every
claim from canonical TIR, and an unresolvable enum declaration or stale export
table version is a failed rule on the `evaluate` path (on the `verify_bytes`
path `VR-STRUCT` rejects the document first).

| Rule id | Unknown trigger | Reason |
|---|---|---|
| `LIFE-ALIASING-UNSUPPORTED` | module `aliasing` != `tree_borrows` | `aliasing model outside declared Tree Borrows subset` |
| `RGN-LOWLEVEL-UNKNOWN` | module `low_level` is true or function contains `unsupported_construct` | `module is low_level or function contains unsupported_construct` |
| `CONC-INTERPROCEDURAL-UNKNOWN` | a `call`, `dispatch` or `call_indirect` target has no statically matching module function while the function may run tasks | `a call, dispatch or call_indirect target has no statically matching module function while tasks may run` |
| `EFF-ANALYSIS-INCOMPLETE` | module or function is `low_level` or contains `unsupported_construct` (an `incomplete` coverage marker alone is re-derived, not trusted) | `module or function is low_level or contains unsupported_construct` |
| `EFF-DISPATCH-UNKNOWN` | a `call` does not resolve to a module function; a `dispatch` target does not resolve to an exported function; a `call_indirect` callee's `fn` type matches no module function (and the callee value is not a direct `fn_ref`/`let` alias); or resolved callee effects are absent | `call callee <c> does not resolve to a module function` / `dispatch callee <c> does not resolve to an exported function` / `indirect call callee value <v> has no statically matching module function` / `effects of callee <t> are not declared in the module` |
| `CAP-ANALYSIS-INCOMPLETE` | module or function is `low_level` or contains `unsupported_construct`; or a call/dispatch/call_indirect target has no statically matching module function (an `incomplete` coverage marker alone is re-derived, not trusted) | `module or function is low_level or contains unsupported_construct` / `callee <c> has no statically matching module function` |
| `CAP-ATTENUATION` | a `capability_derive` parent value whose rights cannot be derived from grant/argument/derive/`let`/block-parameter provenance | `parent rights of capability value <v> cannot be established from canonical TIR` |
| `CAP-REQUIRED-RIGHT` | a call, dispatch or indirect call passes a value to a grant parameter whose `requires` set is non-empty and the rights of the argument value cannot be derived from grant/argument/derive/`let`/block-parameter provenance | `required rights of capability value <v> cannot be established from canonical TIR` |
| `ERR-LOWLEVEL-UNKNOWN` | module `low_level` is true or function contains `unsupported_construct` | `module is low_level or function contains unsupported_construct` |
| proof rejection | `check_proof` returns `Err(code)` | `proof_rejected:<code>` (`PROOF-MALFORMED`, `PROOF-WRONG-LOGIC`, `PROOF-WRONG-FORMAT`, `PROOF-WRONG-PROPOSITION`, `PROOF-EMPTY`) |

## Decoder bounds

- `MAX_BYTES = 4194304` (4 MiB) - `VR-DECODE-BYTE-LIMIT`
- `MAX_DEPTH = 128` - `VR-DECODE-DEPTH`
- `MAX_NODES = 500000` - `VR-DECODE-NODES`
- `MAX_INSTRUCTIONS = 100000` (total function/region/block instruction array entries) - `VR-DECODE-INSTRUCTIONS`
- `MAX_TYPE_NESTING = 64` (22 TIR type kinds, nested through child type values) - `VR-DECODE-TYPE-NESTING`

The decoder is an independent std-only recursive-descent JSON parser. It
rejects JSON floats, duplicate object keys, non-canonical integer forms,
invalid escapes, invalid UTF-8 and malformed JSON, and returns `VR-DECODE-JSON`.
All bound checks run without panics on arbitrary input.

## Dependency check

Command (from `compiler/`):

```
cargo tree -p themis-verify
```

Actual output:

```
themis-verify v0.0.1 (compiler/crates/verify)
├── themis-diag v0.0.1 (compiler/crates/diag)
└── themis-tir v0.0.1 (compiler/crates/tir)
    └── themis-diag v0.0.1 (compiler/crates/diag)
```

(the tree output uses box-drawing glyphs on the terminal; the dependency set is
only `themis-diag` and `themis-tir`). `themis-diag` is accepted only for the
shared diagnostics schema 1.2 TIR record/registry and `Diagnostic` rendering; no
semantic verifier internals are taken from it. There are no dependencies on
`typeck`, `parser`, `lexer`, `tir-lower`, or any new crate. Rust std-only.

## Fuzz result

Actual run from `compiler/`:

```
cargo run -q --release -p themis-verify --bin tir-verify -- --fuzz 1000 --seed 1 --fixtures ../spec/tir/fixtures
{"cases":1000,"corpus_fixtures":81,"crashes":0,"duration_ms":15,"hangs":0,"mutations":2131,"random":149,"seed":1}
```

The corpus is 81 fixtures: 49 positive `TIR-01`..`TIR-49` and 32 negative
`TIR-N01`..`TIR-N32`.

Defects found: none (crashes 0, hangs 0). Seeded deterministic xorshift64* PRNG
with seed 1; see [verifier-fuzz-report.md](verifier-fuzz-report.md) for the full
report. The tracked conformance suite adds a 200-case deterministic fuzz case
(V30) with the same corpus.

## Coverage matrix (WP-32)

Legend: **P** = proven summary claim on pass, **F** = failed claim rule,
**U** = unknown trigger. "Suite" is a tracked case in
`tests/verify/run_verify_suite.py`; "Crate" is a rule test in
`compiler/crates/verify/tests/`.

| Obligation | Rules | P | F cases (suite / crate) | U triggers | Residual gap |
|---|---|---|---|---|---|
| `VR-STRUCT` | `STRUCT-CANONICAL`, rejecting `TIR-*`/`VR-DECODE-*` codes | `STRUCT-CANONICAL` | suite V17, V29 (`byte_text` and 53 kinds), V30, V31; crate `verify.rs`, `primitive_instructions.rs` | none (structural rejection is `fail`) | independent v0.0.9 implementation shares the `themis-tir` JSON/canonical/hash TCB and `themis-diag` registry; canonical projection is strict (a trailing newline is `TIR-18`) |
| `VR-OWN` | `OWN-LINEAR-USE-TWICE`, `OWN-PANIC-LIVE-LINEAR`, `OWN-USE-AFTER-MOVE`, `OWN-LINEAR-DISCIPLINE` | `OWN-LINEAR-DISCIPLINE` | suite V01 (use after move), V02; crate `coverage_v3.rs` `own_*`, `obligations.rs` `own_*` | none | linear-value analysis is per-function SSA use counting, not a CFG dataflow; moved values are checked in program order |
| `VR-LIFE` | `LIFE-ALIASING-UNSUPPORTED` (U), `LIFE-BORROW-REGION-UNDECLARED`, `LIFE-BORROW-RESULT-TYPE`, `LIFE-BORROW-AFTER-MOVE`, `LIFE-TREE-BORROWS-SUBSET` | `LIFE-TREE-BORROWS-SUBSET` | suite V29; crate `obligations.rs` `life_*` | module `aliasing` != `tree_borrows` | named-region and moved-value Tree Borrows subset only; no alias-model state machine, no impl lifetime parameter inheritance |
| `VR-RGN` | `RGN-LOWLEVEL-UNKNOWN` (U), `RGN-ALLOCATOR-MISMATCH`, `RGN-REGION-UNKNOWN`, `RGN-ESCAPE`, `RGN-REGION-DISCIPLINE` | `RGN-REGION-DISCIPLINE` | suite V14-V16 (new `bytes_from_text`/`text_from_bytes`/`byte_text`), V29; crate `coverage_v3.rs` `rgn_*`, `obligations.rs` `rgn_*` | `low_level` module or `unsupported_construct` in function | escape is a use-site region membership check; no nested-region liveness or allocator semantics beyond the declaration match |
| `VR-SCP` | `SCP-SCOPE-REGION-FIELDS`, `SCP-JOIN-MISSING`, `SCP-CANCEL-MISUSE`, `SCP-STRUCTURED-DISCIPLINE` | `SCP-STRUCTURED-DISCIPLINE` | suite V26 (timeout in seconds proven), V29; crate `obligations.rs` `scp_*`, `coverage_v3.rs` `scp_seconds_timeout_is_proven` | none | milliseconds and seconds are both modeled declarations; timeout values are not compared with a clock budget |
| `VR-CONC` | `CONC-INTERPROCEDURAL-UNKNOWN` (U), `CONC-ATOMIC-PLACE-TYPE`, `CONC-ATOMIC-OPERAND-TYPE`, `CONC-DATA-RACE`, `CONC-DR-SUBSET` | `CONC-DR-SUBSET` | suite V20 (`call_indirect` in task analyzed), V25 (interprocedural callee write race), V29; crate `coverage_v3.rs` `conc_*`, `obligations.rs` `conc_*` | unresolved call/dispatch/indirect target while tasks may run | interprocedural access summaries over direct calls, export-table dispatch and fn-type candidates; block-order DRF-SC subset; RC11 axioms are not model-checked |
| `VR-EFF` | `EFF-ANALYSIS-INCOMPLETE` (U), `EFF-DISPATCH-UNKNOWN` (U), `EFF-OUTSIDE-SET`, `EFF-INCLUSION` | `EFF-INCLUSION` | suite V18, V19 (direct `fn_ref`), V21 (dispatch resolved via export table), V22 (dispatch effect outside set), V23 (fn-type candidate effect), V27 (boundary grant exempt), V28 (derive still requires class effect), V29; crate `coverage_v3.rs` `eff_*`, `obligations.rs` `eff_*` | `low_level`/`unsupported_construct`; unresolved call/dispatch/indirect target | `incomplete` coverage markers are re-derived rather than trusted; dispatch targets resolve through the export table; indirect effects resolve through a direct `fn_ref`/`let` alias or every module function matching the callee's `fn` type |
| `VR-CAP` | `CAP-ANALYSIS-INCOMPLETE` (U), `CAP-GRANT-DECLARED`, `CAP-AMBIENT`, `CAP-ATTENUATION` (F/U), `CAP-REQUIRED-RIGHT` (F/U), `CAP-LINEAR-TWICE`, `CAP-DISCIPLINE` | `CAP-DISCIPLINE` | suite V12, V13 (`requires` rights), V24 (block-parameter join intersection), V29; crate `coverage_v3.rs` `cap_*`, `obligations.rs` `cap_*` | `low_level`/`unsupported_construct`; unresolved target; rights provenance unavailable | authority flow follows TIR capability provenance (`capability_grant`, grant arguments, `capability_derive`, `let`, and block parameters intersected over incoming edges); no class fallback beyond the TIR values |
| `VR-ERR` | `ERR-LOWLEVEL-UNKNOWN` (U), `ERR-PROPAGATE-OPERAND`, `ERR-CONVERSION-RELATION`, `ERR-PANIC-SITE`, `ERR-FAILURE-PATH`, `ERR-MODEL-DISCIPLINE` | `ERR-MODEL-DISCIPLINE` | suite V29; crate `obligations.rs` `err_*` | `low_level` module or `unsupported_construct` in function | failure-path node pairing is checked as declared category/exit-kind/node/relation coherence, not full path enumeration |
| `VR-EXH` | `EXH-PATTERN-KIND`, `EXH-CLOSED-COVERAGE`, `EXH-DEFAULT-DISPOSITION`, `EXH-ARM-UNIQUE`, `EXH-PAYLOAD-ATTRIBUTION`, `EXH-MATCH-DISCIPLINE` | `EXH-MATCH-DISCIPLINE` | suite V03, V04, V05 (payload attribution through `tir-verify`), V20, V29; crate `coverage_v3.rs` `exh_*` (evaluate-level negatives for the TIR-22-overlapping rules) | none | closed coverage, default disposition, arm uniqueness and pattern kind overlap `VR-STRUCT`'s TIR-22 rules; they are only reachable through `evaluate` on a structurally invalid document and provide independent defense in depth |
| `VR-ABI` | `ABI-ENTRY-SIGNATURE`, `ABI-ENTRY-SHAPE`, `ABI-EXPORT-VISIBILITY`, `ABI-EXPORT-RESOLUTION`, `ABI-CAPABILITY-GRANT`, `ABI-DISPATCH-TARGET`, `ABI-MODULE-CONTRACT`, `ABI-CONTRACT-DISCIPLINE` | `ABI-CONTRACT-DISCIPLINE` | suite V06-V11, V29; crate `coverage_v3.rs` `abi_*` (evaluate-level negatives for export resolution, dispatch target and module contract) | none | export resolution, dispatch target and module contract overlap TIR-21/TIR-22; semantic-only rules are the `themis_main` `() -> i64` entry contract, entry export kind, exported-function visibility and exported-capability grant boundary. Object-file symbol binding (`LOAD-01`) is outside the TIR verifier fragment |

### Additional coverage notes

- TIR 0.0.9 `requires` declarations: the structural schema independently checks
  the closed/unique/canonical-order rule, and `CAP-REQUIRED-RIGHT` re-checks it
  on the `evaluate` path (crate test
  `cap_requires_declaration_order_is_rechecked`).
- A host-provisioned boundary `capability_grant` is exempt from the
  capability-class effect requirement: it performs no host access
  (THEMIS-STDLIB-001 14.4). `capability_derive` and `capability_revoke` remain
  capability operations and still require the declared class effect. V27/V28
  and the `eff_boundary_capability_grant_is_not_a_host_effect` /
  `eff_capability_derive_still_requires_its_class_effect` crate tests lock this.
- Coverage markers are compiler metadata: `eval_eff` and `eval_cap` re-derive
  the analysis from canonical TIR and ignore an `incomplete` marker unless the
  module/function is `low_level` or contains `unsupported_construct`. TIR-06
  and TIR-19 therefore report `VR-EFF=pass` and `VR-CAP=pass`; TIR-49 remains
  `unknown` for both because it is a `low_level` module.
- `dispatch` effects resolve through the export table (`export_name` ->
  `symbol_id` -> function -> declared effect set); all exported fn signatures
  are checked by `VR-ABI` and all dispatch arguments/types by `VR-STRUCT`.
- `call_indirect` effect resolution uses a direct `fn_ref`/`let` alias when
  present; otherwise every module function whose signature equals the callee's
  statically known `fn` type is a possible target and the union of their
  declared effects must be included in the caller's declared set.
- Interprocedural concurrency: a summary per function records, for each
  parameter, whether the function or its transitive callees read or write
  through it. Calls, dispatches and indirect calls inside task regions map the
  summary onto the caller's shared place through the actual argument value;
  child writes therefore race with parent or sibling accesses even when the
  call instruction itself only reads the argument. A call-like target with no
  statically matching module function while tasks may run is
  `CONC-INTERPROCEDURAL-UNKNOWN`.
- `CAP-REQUIRED-RIGHT` and `CAP-ATTENUATION` intersect rights across block
  parameter incoming edges, so a capability value that flows through an
  `if`/`match` join holds only the rights common to all incoming paths.
- `VR-SCP` models both `milliseconds` and `seconds` timeout units; the timeout
  value is checked to be an integer >= 1 and no clock comparison is performed.
- The 81-fixture canonical corpus and the 28 tracked rule fixtures all report
  all 11 obligation ids with no `absent` status; the corpus case V29 asserts
  `VR-EXH=pass` and `VR-ABI=pass` on all 49 positive fixtures.

## Verification commands and limitations

Verified with `cargo test -q -p themis-verify` (141 tests: 9 in
`tests/verify.rs`, 45 in `tests/coverage_v3.rs`, 71 in
`tests/obligations.rs`, 7 in `tests/primitive_instructions.rs` and 9 in
`tests/change_class.rs`), the tracked conformance suite
`python3 tests/verify/run_verify_suite.py` (31 cases: 28 rule fixtures, the
81-fixture corpus differential, the 200-case fuzz determinism case and the
`--claims` mode-parity case), the CLI `--json` and `--claims` modes, the
release `--fuzz` mode, `cargo fmt -p themis-verify -- --check`, and
`scripts/check-docs.py`. All 12 native TIR fixtures under `tests/native/`
(10 pre-existing plus `wp27/bytes_conversion` and `wp27/call_indirect`) were
run through `tir-verify --json`; all report `pass` under ruleset v3. The
canonical projection stays strict: a trailing newline is rejected as
non-canonical `TIR-18` (the two wp27 fixtures were stripped to canonical bytes
by their owner).

Limitations of this WP-32 release, by design of the closed declared rule set:

- `VR-EXH`'s pattern-kind, closed-coverage, default-disposition and
  arm-uniqueness rules re-derive properties that the independent structural
  schema also enforces (TIR-22). A malformed closed match is therefore rejected
  by `VR-STRUCT` before semantic evaluation through `tir-verify`; the rules are
  exercised directly through the public `evaluate` entry point and through the
  payload-attribution rule that `VR-STRUCT` does not enforce. A closed match
  that leaves values uncovered is valid when it declares a `default` fallback
  (TIR-22 allows this); `EXH-CLOSED-COVERAGE` fails only when uncovered values
  have neither a catch-all arm nor a `default`, and `EXH-DEFAULT-DISPOSITION`
  keeps `default` absent when the arms are exhaustive or a catch-all is
  present.
- `VR-ABI`'s export-resolution, dispatch-target and module-contract rules
  likewise overlap TIR-21/TIR-22; the ABI rules that add semantic content are
  the `themis_main` `() -> i64` contract, the reserved entry-name kind, the
  exported-function `public` visibility contract and the exported-capability
  grant-boundary contract. ABI object-file symbol binding and `LOAD-01` object
  metadata checks are not part of this TIR verifier fragment.
- Tree Borrows support is a named-region and moved-value subset; aliasing
  outside `tree_borrows` is `unknown`, and impl lifetime parameter inheritance
  is omitted (function lifetime parameters are checked directly).
- Concurrency checking is a block-order DRF-SC subset with interprocedural
  summaries over direct calls, export-table dispatch and fn-type candidates.
  A call-like target with no statically matching module function while tasks
  may run is `CONC-INTERPROCEDURAL-UNKNOWN` `unknown`. The RC11 axioms and
  atomic ordering model are not model-checked; what is checked statically is
  atomic place typing, the closed `seq`/`relaxed` tier set, atomic operand and
  result typing (`CONC-ATOMIC-OPERAND-TYPE`) and non-atomic crossing direct or
  through resolved callees. `relaxed` is accepted as a declared tier because
  TIR-18/TIR-40 are positive canonical fixtures; the V1 low-level-only policy
  for relaxed accesses is not enforced from TIR alone.
- Interprocedural effects: a host-provisioned boundary `capability_grant` is
  exempt from class-effect coverage (it is not a host access);
  `capability_derive`/`capability_revoke` still require the class effect.
  `dispatch` targets resolve through the export table
  and `call_indirect` through a direct `fn_ref`/`let` alias or all module
  functions matching the callee's `fn` type. A `fn` type with no matching
  module function, or a dispatch target outside the export table, is
  `EFF-DISPATCH-UNKNOWN` `unknown`. `incomplete` coverage markers are
  re-derived rather than trusted; only `low_level`/`unsupported_construct`
  force `EFF-ANALYSIS-INCOMPLETE`.
- `VR-CAP` required-rights checking follows canonical TIR value provenance:
  `capability_grant`, grant/plain capability arguments, `capability_derive`,
  `let` aliases and block parameters (rights intersected over all incoming
  edges). A capability value whose rights cannot be derived from those forms
  reports `CAP-REQUIRED-RIGHT`/`CAP-ATTENUATION` `unknown`. Direct calls,
  dispatches and indirect calls check the callee grant parameters' `requires`
  against the actual argument values; for a fn-type indirect call the required
  rights are the union over all matching candidate functions. The rule checks
  the capability argument actually passed in TIR; it does not reconstruct the
  source-level class-based fallback of the type checker.
- `VR-RGN` reports `unknown` for `low_level` modules and functions containing
  `unsupported_construct`; `VR-SCP` models both `milliseconds` and `seconds`
  timeout units and does not compare timeout values with a runtime budget.
- The proof checker is the in-crate small `themis-proof.v1` checker with
  negative-proof tests (`PROOF-MALFORMED`, `PROOF-WRONG-LOGIC`,
  `PROOF-WRONG-FORMAT`, `PROOF-WRONG-PROPOSITION`, `PROOF-EMPTY`); external
  kernel selection (E25) is not done yet.
- The `proven_static` label is emitted per the WP-10 proof-object format v1 and
  requires a checked proof object; no stronger external kernel claim is made.
- Structural schema checking is independent of `themis_tir::validate_document`
  but shares the `themis-tir` Value/canonical JSON/hash TCB and the `themis-diag`
  diagnostic registry; `themis_tir::check_bytes` is called only by the
  differential harness (`--json`/directory mode and V29).

Exact remaining unknown triggers after pass 2: non-`tree_borrows` aliasing
(`LIFE-ALIASING-UNSUPPORTED`); `low_level` or `unsupported_construct`
(`RGN-LOWLEVEL-UNKNOWN`, `EFF-ANALYSIS-INCOMPLETE`, `CAP-ANALYSIS-INCOMPLETE`,
`ERR-LOWLEVEL-UNKNOWN`); a call/dispatch/indirect target with no statically
matching module function while tasks may run (`CONC-INTERPROCEDURAL-UNKNOWN`,
`EFF-DISPATCH-UNKNOWN`, `CAP-ANALYSIS-INCOMPLETE`); capability rights or
derive-parent rights provenance not derivable from canonical TIR
(`CAP-REQUIRED-RIGHT`, `CAP-ATTENUATION`); and proof rejection
(`proof_rejected:<code>`). `VR-SCP` and `VR-EXH` have no unknown triggers;
`VR-ABI` has none.
