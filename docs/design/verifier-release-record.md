# Independent TIR Verifier Release Record (WP-10)

Status: non-normative design and release record.

## Release identity

- Tool: themis-verify/tir-verify 0.1.0 (`verifier_version` and report identity).
- Package name in the Cargo workspace: `themis-verify` (the verifier report carries tool version `0.1.0`; workspace package metadata remains `0.0.1`).
- Source commit: the commit that last revised this file; verify with
  `git log -1 -- docs/design/verifier-release-record.md`. The hash cannot be
  embedded before that commit exists.
- TIR schema version: `0.0.8` (canonical form version `0.0.8`); the report
  identity fields `tir_schema_version` and `canonical_form_version` carry
  `0.0.8` (`compiler/crates/verify/src/verify.rs`). The independent structural
  schema check also accepts the `0.0.7` tuple in a compatibility window for
  producer/consumer crates outside WP-10 (`ACCEPTED_SCHEMA_VERSIONS` in
  `compiler/crates/verify/src/schema.rs`); every emitted and hashed document
  uses the `0.0.8` tuple (`TIR_SCHEMA_VERSION`, `CANONICAL_FORM_VERSION`).
- Ruleset: `themis-verify.obligations.v2`, ruleset version `0.1.0`.
- Report JSON identity: `verifier: "themis-verify"`, `verifier_version: "0.1.0"`, `ruleset: "themis-verify.obligations.v2"`, `ruleset_version: "0.1.0"`.
- Proof format: `themis-proof.v1` (WP-10 proof-object format v1, closed key set `checker_id`, `checker_version`, `conclusion`, `format`, `logic`, `logic_version`, `premises`, `proposition`, `rule_id`).
- Related decisions: [DR-ASR-D03](../decisions/DR-ASR-D03.md) (independent verifier obligation split; compiler and verifier are independently implemented and the verifier result is authoritative for its fragment) and [DR-ASR-D17](../decisions/DR-ASR-D17.md) (proof-carrying split; small checker against a fixed logic; `proven_static` requires a checked proof object).

## Obligation ids and disposition

The verifier reports all 11 obligation ids and never reports `absent`:

`VR-STRUCT`, `VR-OWN`, `VR-LIFE`, `VR-RGN`, `VR-SCP`, `VR-CONC`, `VR-EFF`, `VR-CAP`, `VR-ERR`, `VR-EXH`, `VR-ABI`.

- Independent defect-checked fragments: `VR-STRUCT` (canonical structural check,
  own v0.0.8 implementation, not `themis_tir::validate_document`), `VR-OWN`,
  `VR-LIFE`, `VR-RGN`, `VR-SCP`, `VR-CONC`, `VR-EFF`, `VR-CAP`, `VR-ERR`.
- Structural-only obligations: `VR-EXH` and `VR-ABI` are always `unsupported`
  (they are out of the WP-10 closed semantic rule set and have no claims in
  `evaluate`). `VR-STRUCT` is the structural/canonical gate; its proven claim
  uses rule `STRUCT-CANONICAL` and its rejection claim uses the rejecting code
  (`TIR-18`, `TIR-20`, `TIR-21`, `TIR-22`, or a `VR-DECODE-*` code).

Every claim carries `claim_id` (`clm_000001` sequential in deterministic sorted
order), `evidence_id` (`evd_000001` matching one-to-one evidence), `location`,
`proposition`, `verdict`, `reason` where failed or unknown, and `proof` present
only for `proven_static`. Claims are sorted before id assignment by
`(obligation_id, domain, function, block, instruction, rule_id, proposition)`.
Evidence is `tir_span` with the deterministic TIR path from the claim location
and the optional `sha256:<digest>` TIR hash.

## Closed rule table

Each failed claim uses the rule id as its failure code. The exact summary
proposition text below is the claimed property; failed and unknown rules use
the stable parametric proposition templates recorded beside the rule.

| Rule id | Obligation | Domain | Proposition |
|---|---|---|---|
| `STRUCT-CANONICAL` | `VR-STRUCT` | structural | The document is canonical TIR schema 0.0.8 and passes all independent structural rules |
| `OWN-LINEAR-USE-TWICE` | `VR-OWN` | ownership | Linear value `<v>` is used more than once in function `<f>` |
| `OWN-PANIC-LIVE-LINEAR` | `VR-OWN` | ownership | Panic instruction `<id>` occurs while linear value `<v>` is live in function `<f>` |
| `OWN-LINEAR-DISCIPLINE` | `VR-OWN` | ownership | Every linear or moved SSA value in function `<f>` is used at most once and no panic occurs while a linear value is live |
| `LIFE-ALIASING-UNSUPPORTED` | `VR-LIFE` | lifetime | Borrows of function `<f>` are analyzed under the declared Tree Borrows aliasing model |
| `LIFE-BORROW-REGION-UNDECLARED` | `VR-LIFE` | lifetime | Borrow type in function `<f>` names undeclared region `<r>` / Borrow instruction `<id>` in function `<f>` names undeclared region `<r>` |
| `LIFE-BORROW-RESULT-TYPE` | `VR-LIFE` | lifetime | Borrow result type of instruction `<id>` in function `<f>` matches region, mutability and borrowed value |
| `LIFE-BORROW-AFTER-MOVE` | `VR-LIFE` | lifetime | Borrow of value `<v>` in function `<f>` is formed after the value was moved |
| `LIFE-TREE-BORROWS-SUBSET` | `VR-LIFE` | lifetime | Borrows of function `<f>` respect declared named regions and are not formed on moved values under the declared Tree Borrows subset |
| `RGN-LOWLEVEL-UNKNOWN` | `VR-RGN` | region | Region behavior of function `<f>` is analyzed without low-level or unsupported constructs |
| `RGN-ALLOCATOR-MISMATCH` | `VR-RGN` | region | Allocation instruction `<id>` in function `<f>` uses the declared allocator of region `<r>` |
| `RGN-REGION-UNKNOWN` | `VR-RGN` | region | Allocation instruction `<id>` in function `<f>` names known region `<r>` / Region declaration instruction `<id>` in function `<f>` matches a declared region_alloc region |
| `RGN-ESCAPE` | `VR-RGN` | region | Allocated value `<v>` does not escape region `<r>` in function `<f>` |
| `RGN-REGION-DISCIPLINE` | `VR-RGN` | region | Allocations in function `<f>` use the declared region allocator and no allocated value escapes its region |
| `SCP-TIMEOUT-UNIT-UNKNOWN` | `VR-SCP` | scope | Scope timeouts of function `<f>` use the modeled millisecond unit |
| `SCP-SCOPE-REGION-FIELDS` | `VR-SCP` | scope | Scope region of function `<f>` declares policy, timeout and cancel token / Task region `<t>` in function `<f>` names a declared parent scope / `<op>` instruction `<id>` in function `<f>` names a task region / scope_join instruction `<id>` in function `<f>` names a declared scope |
| `SCP-JOIN-MISSING` | `VR-SCP` | scope | task_join instruction `<id>` in function `<f>` joins a spawned task / Task region `<t>` in function `<f>` is joined by a task_join instruction / Scope `<s>` exit block leaves the scope without task_join for task `<t>` / Scope `<s>` exit block leaves the scope without scope_join |
| `SCP-CANCEL-MISUSE` | `VR-SCP` | scope | cancel instruction `<id>` in function `<f>` names a declared cancel token |
| `SCP-STRUCTURED-DISCIPLINE` | `VR-SCP` | scope | Structured scope and task regions of function `<f>` declare policy, timeout, cancel token and parent scope and every task is spawned and joined |
| `CONC-INTERPROCEDURAL-UNKNOWN` | `VR-CONC` | concurrency | Concurrency of function `<f>` is analyzed without calls or dispatch inside task regions |
| `CONC-ATOMIC-PLACE-TYPE` | `VR-CONC` | concurrency | Atomic place of instruction `<id>` in function `<f>` has atomic type / Atomic tier of instruction `<id>` in function `<f>` is seq or relaxed / Atomic result type of instruction `<id>` in function `<f>` wraps the value type |
| `CONC-DATA-RACE` | `VR-CONC` | concurrency | Shared mutable value `<v>` does not cross task boundaries in function `<f>` |
| `CONC-DR-SUBSET` | `VR-CONC` | concurrency | Atomic accesses of function `<f>` are on declared atomic places with declared tiers and no non-atomic shared mutable value crosses a task boundary under the declared DRF-SC subset |
| `EFF-ANALYSIS-INCOMPLETE` | `VR-EFF` | effect | Effects of function `<f>` are fully analyzed |
| `EFF-DISPATCH-UNKNOWN` | `VR-EFF` | effect | Effects of dynamic dispatch in function `<f>` are known |
| `EFF-OUTSIDE-SET` | `VR-EFF` | effect | Callee `<callee>` effect `<kw>` is outside the declared effect set of function `<f>` / Operation `<kind>` in function `<f>` requires effect `<kw>` |
| `EFF-INCLUSION` | `VR-EFF` | effect | Declared effect set of function `<f>` includes the effects of all operations and callees in the function |
| `CAP-ANALYSIS-INCOMPLETE` | `VR-CAP` | capability | Capability discipline of function `<f>` is fully analyzed |
| `CAP-GRANT-DECLARED` | `VR-CAP` | capability | Capability grant `<id>` in function `<f>` matches a declared grant boundary / Capability grant `<id>` in function `<f>` carries audit for a non-attenuable class |
| `CAP-AMBIENT` | `VR-CAP` | capability | Capability operand of instruction `<id>` in function `<f>` is not ambient |
| `CAP-ATTENUATION` | `VR-CAP` | capability | Attenuation rights of instruction `<id>` in function `<f>` are non-empty, unique and declared / Derived capability of instruction `<id>` in function `<f>` is attenuable / Derived rights of instruction `<id>` in function `<f>` are a subset of its parent rights |
| `CAP-LINEAR-TWICE` | `VR-CAP` | capability | Capability value `<v>` is used at most once in function `<f>` |
| `CAP-DISCIPLINE` | `VR-CAP` | capability | Capabilities in function `<f>` are granted at declared boundaries, derive only attenuated rights, are not ambient and are consumed linearly |
| `ERR-LOWLEVEL-UNKNOWN` | `VR-ERR` | error | Error model of function `<f>` is analyzed without low-level or unsupported constructs |
| `ERR-PROPAGATE-OPERAND` | `VR-ERR` | error | Propagate operand of instruction `<id>` in function `<f>` is a Result or Option / Propagate result type of instruction `<id>` in function `<f>` is the success element type / Propagate return type of function `<f>` matches the operand type |
| `ERR-CONVERSION-RELATION` | `VR-ERR` | error | Propagate conversion relation of instruction `<id>` in function `<f>` resolves / Propagate conversion relation of instruction `<id>` in function `<f>` maps the error types / Convert conversion relation of instruction `<id>` in function `<f>` resolves / Convert conversion relation of instruction `<id>` in function `<f>` maps operand to result |
| `ERR-PANIC-SITE` | `VR-ERR` | error | Panic class of instruction `<id>` in function `<f>` is declared / Panic termination of instruction `<id>` in function `<f>` matches the module termination / Panic runtime check of instruction `<id>` in function `<f>` is attributed to the function |
| `ERR-FAILURE-PATH` | `VR-ERR` | error | Failure path `<path_id>` in function `<f>` declares a coherent category, exit kind, node and conversion relation |
| `ERR-MODEL-DISCIPLINE` | `VR-ERR` | error | Error propagation, conversion relations, panic site attribution and failure paths in function `<f>` are coherent |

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
`proof_rejected:<code>` and never remains `proven_static`.

| Rule id | Unknown trigger | Reason |
|---|---|---|
| `LIFE-ALIASING-UNSUPPORTED` | module `aliasing` != `tree_borrows` | `aliasing model outside declared Tree Borrows subset` |
| `RGN-LOWLEVEL-UNKNOWN` | module `low_level` is true or function contains `unsupported_construct` | `module is low_level or function contains unsupported_construct` |
| `SCP-TIMEOUT-UNIT-UNKNOWN` | a scope region timeout `unit` is `seconds` | `scope timeout unit seconds is outside the modeled millisecond subset` |
| `CONC-INTERPROCEDURAL-UNKNOWN` | a `call` or `dispatch` occurs in a block of a `task` region | `call or dispatch instruction occurs in a task region` |
| `EFF-ANALYSIS-INCOMPLETE` | function or region `coverage.effects` is `incomplete` | `coverage.effects is incomplete` |
| `EFF-DISPATCH-UNKNOWN` | function contains a `dispatch` instruction and effects are not incomplete | `dispatch callee effects are unknown` |
| `CAP-ANALYSIS-INCOMPLETE` | function or region `coverage.capabilities` is `incomplete` | `coverage.capabilities is incomplete` |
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
|-- themis-diag v0.0.1 (compiler/crates/diag)
`-- themis-tir v0.0.1 (compiler/crates/tir)
    `-- themis-diag v0.0.1 (compiler/crates/diag)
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
{"cases":1000,"corpus_fixtures":81,"crashes":0,"duration_ms":22,"hangs":0,"mutations":2131,"random":149,"seed":1}
```

The corpus is 81 fixtures: 49 positive `TIR-01`..`TIR-49` and 32 negative
`TIR-N01`..`TIR-N32`.

Defects found: none (crashes 0, hangs 0). Seeded deterministic xorshift64* PRNG
with seed 1; see [verifier-fuzz-report.md](verifier-fuzz-report.md) for the full
report.

## Verification commands and limitations

Verified with `cargo test -q -p themis-verify` (95 tests: 9 in
`tests/verify.rs`, 70 in `tests/obligations.rs`, 7 in
`tests/primitive_instructions.rs` and 9 in `tests/change_class.rs`), full workspace
`cargo test --quiet`, the CLI `--json` and `--claims` modes, the `--fuzz` mode,
and `cargo fmt --check`. Scope-block fixture validation uses
`python3 scripts/tir_ref.py validate`; `TIR-OBL-01`, `TIR-OBL-02` and
`TIR-OBL-03` are accepted by the compiler schema validator and the independent
verifier schema, and fail with `OWN-LINEAR-USE-TWICE`, `EFF-OUTSIDE-SET` and
`CAP-LINEAR-TWICE` respectively.

Limitations of this WP-10 release, by design of the closed declared rule set:

- Tree Borrows support is a named-region and moved-value subset; aliasing
  outside `tree_borrows` is `unknown`, and impl lifetime parameter inheritance
  is omitted (function lifetime parameters are checked directly).
- DRF-SC concurrency checking is a single-function block-order subset using
  direct use sites; there is no full CFG/dominance analysis and atomics are
  excluded from data-race crossing.
- The RC11 / atomic memory model is not model-checked; atomic rules check
  declaration place/tier typing and the DRF-SC crossing subset only.
- Interprocedural effects are only callee effect-set inclusion (by function id
  or specialization identity symbol id before `[`); dynamic `dispatch` effects
  are `unknown`.
- The proof checker is the in-crate small `themis-proof.v1` checker with
  negative-proof tests (`PROOF-MALFORMED`, `PROOF-WRONG-LOGIC`,
  `PROOF-WRONG-FORMAT`, `PROOF-WRONG-PROPOSITION`, `PROOF-EMPTY`); external
  kernel selection (E25) is not done yet.
- The `proven_static` label is emitted per the WP-10 proof-object format v1 and
  requires a checked proof object; no stronger external kernel claim is made.
- Structural schema checking is independent of `themis_tir::validate_document`
  but shares the `themis-tir` Value/canonical JSON/hash TCB and the `themis-diag`
  diagnostic registry; `themis_tir::check_bytes` is called only by the
  differential harness.
