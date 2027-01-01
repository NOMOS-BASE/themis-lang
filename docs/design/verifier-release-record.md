# Independent TIR Verifier Release Record (WP-10, WP-32)

Status: non-normative design and release record.

## Release identity

- Tool: themis-verify/tir-verify 0.1.0 (`verifier_version` and report identity).
- Package name in the Cargo workspace: `themis-verify` (the verifier report carries tool version `0.1.0`; workspace package metadata remains `0.0.1`).
- Source commit: the commit that last revised this file; verify with
  `git log -1 -- docs/design/verifier-release-record.md`. The hash cannot be
  embedded before that commit exists.
- TIR schema version: the published TIR schema artifact is `0.0.10` (schema and
  canonical form `0.0.10`, 54 instruction kinds). The verifier report identity
  fields `tir_schema_version` and `canonical_form_version` carry `0.0.9`
  (`compiler/crates/verify/src/verify.rs`, constants in
  `compiler/crates/verify/src/schema.rs`): `0.0.9` is the verifier's own
  report/ruleset tuple, not the input document tuple. The independent
  structural schema check covers the `0.0.7`-`0.0.9` tuples and accepts the
  additive compatibility window `0.0.7`, `0.0.8`, `0.0.9` and `0.0.10`
  (`ACCEPTED_SCHEMA_VERSIONS` in `compiler/crates/verify/src/schema.rs`).
  Documents declaring `"0.0.10"` (module.imports, external `module_id` types,
  `dispatch_external`) are structurally validated through the shared
  `themis-tir` validator bridge; the independent checker owns `0.0.7`-`0.0.9`.
  Every emitted and hashed report document uses the `0.0.9` report tuple
  (`TIR_SCHEMA_VERSION`, `CANONICAL_FORM_VERSION`), while the reported
  `tir_hash` binds the verified document's own tuple (`0.0.9` or `0.0.10`).
  V1 no-import documents keep emitting `0.0.9`; only import-using per-module
  TIR emits `0.0.10`.
- Ruleset: `themis-verify.obligations.v3`, ruleset version `0.2.0`
  (`RULESET`, `RULESET_VERSION` in `compiler/crates/verify/src/verify.rs`;
  the differential record uses the same ruleset identity).
- Report JSON identity: `verifier: "themis-verify"`, `verifier_version: "0.1.0"`, `ruleset: "themis-verify.obligations.v3"`, `ruleset_version: "0.2.0"`.
- Proof format: `themis-proof.v1` (WP-10 proof-object format v1, closed key set `checker_id`, `checker_version`, `conclusion`, `format`, `logic`, `logic_version`, `premises`, `proposition`, `rule_id`).
- Related decisions: [DR-ASR-D03](../decisions/DR-ASR-D03.md) (independent verifier obligation split; compiler and verifier are independently implemented and the verifier result is authoritative for its fragment), [DR-ASR-D17](../decisions/DR-ASR-D17.md) (proof-carrying split; small checker against a fixed logic; `proven_static` requires a checked proof object), [DR-LDS-O13](../decisions/DR-LDS-O13.md) (capability and authority model) and [DR-LDS-O14](../decisions/DR-LDS-O14.md) (closed V1 supported subset: one Tree Borrows aliasing model; low-level boundary constructs are outside the checked subset).
- WP-32 pass-3 closure identity: `VR-EXH` and `VR-ABI` are defect-checked
  fragments; `low_level` functions are analyzed with the same canonical-TIR
  rules as any other function, and only `unsupported_construct` (the
  `load`/`unload` low-level boundary construct) remains `unknown`; every
  remaining `unknown` trigger is explicitly classified as out-of-subset,
  out-of-fragment, or an internal proof-checker consistency failure (see
  "Explicit out-of-subset and out-of-fragment classification").
- TIR surface accepted by the structural schema and the obligation rules:
  the 0.0.9 V1.1/V1.2 closure surface (`requires` on `grant` capability
  arguments with non-empty, unique, closed rights in canonical order `read`,
  `write`, `call`, `attenuate`; `bytes_from_text`, `text_from_bytes`,
  `bytes_eq`, `fn_ref`, `call_indirect`; the allocating one-byte constructor
  `byte_text`; 53 closed instruction kinds at 0.0.8/0.0.9) plus the additive
  0.0.10 external-reference surface: optional `module.imports` contracts,
  external `module_id` on named enum/record/capability types and
  `dispatch_external` (54 closed instruction kinds). Obligations treat
  `dispatch_external` as an external call edge with no local target; full
  effect/capability obligations for imported calls remain later work. The TIR
  schema has 22 type kinds, 54 instruction kinds in 0.0.10, 11 switch pattern
  kinds, 5 terminator kinds and 7 region kinds.

## Obligation ids and disposition

The verifier reports all 11 obligation ids and never reports `absent`:

`VR-STRUCT`, `VR-OWN`, `VR-LIFE`, `VR-RGN`, `VR-SCP`, `VR-CONC`, `VR-EFF`, `VR-CAP`, `VR-ERR`, `VR-EXH`, `VR-ABI`.

- All 11 are defect-checked fragments: `VR-STRUCT` (canonical structural
  check, own v0.0.9 implementation, not `themis_tir::validate_document`),
  `VR-OWN`, `VR-LIFE`, `VR-RGN`, `VR-SCP`, `VR-CONC`, `VR-EFF`, `VR-CAP`,
  `VR-ERR`, `VR-EXH` and `VR-ABI`.
- `VR-EXH` and `VR-ABI` are independently re-derived from canonical TIR and
  emit per-function/per-module proven summary claims (`EXH-MATCH-DISCIPLINE`,
  `ABI-CONTRACT-DISCIPLINE`) or failed/unknown claims with rule ids.
- `VR-STRUCT` is the structural/canonical gate; its proven claim uses rule
  `STRUCT-CANONICAL` and its rejection claim uses the rejecting code
  (`TIR-18`, `TIR-20`, `TIR-21`, `TIR-22`, or a `VR-DECODE-*` code).
- An unresolved `call` or `dispatch` target is a structural violation:
  `VR-STRUCT` rejects it with `TIR-22` before semantic evaluation. On the
  public `evaluate` entry point the semantic rules report it as a failed
  `VR-STRUCT`/`TIR-22` claim, never as a semantic `unknown`.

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
| `RGN-LOWLEVEL-UNKNOWN` | `VR-RGN` | region | Region behavior of function `<f>` is analyzed without unsupported constructs |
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
| `CONC-ATOMIC-OPERAND-TYPE` | `VR-CONC` | concurrency | Atomic operands of instruction `<id>` in function `<f>` match its atomic place element type and declared result type |
| `CONC-DATA-RACE` | `VR-CONC` | concurrency | Shared mutable value `<v>` does not cross task boundaries in function `<f>` / Non-atomic shared place `<p>` is not ordered by a synchronization edge in function `<f>` |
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
| `ERR-LOWLEVEL-UNKNOWN` | `VR-ERR` | error | Error model of function `<f>` is analyzed without unsupported constructs |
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
In addition to the rule ids above, an unresolved `call` or `dispatch` callee is
reported by `evaluate` as a failed `VR-STRUCT`/`TIR-22` claim; on the canonical
`verify_bytes` path `VR-STRUCT` rejects the document first.

## Unknown criteria and reasons

Unknown claims do not make the document verdict fail; they make the obligation
status `unknown` and suppress the summary claim for that function. If a proof
checker rejects an emitted proof, the claim becomes `unknown` with reason
`proof_rejected:<code>` and never remains `proven_static`.

A `low_level` module or function is **not** an unknown trigger. `VR-RGN`,
`VR-EFF`, `VR-CAP` and `VR-ERR` analyze a `low_level` function with the same
canonical-TIR rules as any other function; only the `load`/`unload`
`unsupported_construct` instruction (`construct` in the closed set `load`,
`unload`) leaves those four analyses incomplete. The rule ids
`RGN-LOWLEVEL-UNKNOWN` and `ERR-LOWLEVEL-UNKNOWN` are retained for stability;
their single trigger is `unsupported_construct`.

| Rule id | Unknown trigger | Reason | Classification |
|---|---|---|---|
| `LIFE-ALIASING-UNSUPPORTED` | module `aliasing` != `tree_borrows` | `aliasing model outside declared Tree Borrows subset` | out-of-subset (DR-LDS-O14 fixes exactly one aliasing model `tree_borrows`) |
| `RGN-LOWLEVEL-UNKNOWN` | function contains `unsupported_construct` | `function contains unsupported_construct` | out-of-subset (`unsupported_construct` is the `load`/`unload` low-level boundary, outside checked code) |
| `EFF-ANALYSIS-INCOMPLETE` | function contains `unsupported_construct` | `function contains unsupported_construct` | out-of-subset |
| `CAP-ANALYSIS-INCOMPLETE` | function contains `unsupported_construct`; or a `call_indirect` callee's statically known `fn` type matches zero module functions | `function contains unsupported_construct` / `indirect call callee value <v> has a statically known fn type matching no module function; no closed-world V1 fn_ref can supply such a value (out-of-fragment)` | first out-of-subset; second out-of-fragment (uninhabited fn type) |
| `CONC-INTERPROCEDURAL-UNKNOWN` | a `call_indirect` whose statically known `fn` type matches zero module functions while the function may run tasks | `indirect call callee has a statically known fn type matching no module function while tasks may run; no closed-world V1 fn_ref can supply such a value (out-of-fragment)` | out-of-fragment (uninhabited fn type) |
| `EFF-DISPATCH-UNKNOWN` | a `call_indirect` whose statically known `fn` type matches zero module functions (a direct `call`/`dispatch` target that does not resolve is structural `TIR-22`, not unknown) | `indirect call callee value <v> has a statically known fn type matching no module function; no closed-world V1 fn_ref can supply such a value (out-of-fragment)` | out-of-fragment (uninhabited fn type) |
| `CAP-AMBIENT` | a capability operand's origin cannot be derived from grant/argument/derive/`let`/`move`/block-parameter/checked-call-result/locally-constructed-composite provenance | `capability provenance of value <v> cannot be established from canonical TIR` | unrecoverable provenance (no incoming capability producer, unmodeled instruction kind) |
| `CAP-ATTENUATION` | the parent capability's rights cannot be derived, or a capability component is selected from a composite argument or composite call result | `capability value <v> is selected from a composite argument or call result whose component rights are not recorded in canonical TIR (composite-carried capability is outside the declared V1 capability flow)` / `parent rights of capability value <v> cannot be established from canonical TIR` | out-of-subset (composite-carried capability) / unrecoverable provenance (unmodeled carrier) |
| `CAP-REQUIRED-RIGHT` | the argument capability's rights cannot be derived, or a capability component is selected from a composite argument or composite call result | `capability value <v> is selected from a composite argument or call result whose component rights are not recorded in canonical TIR (composite-carried capability is outside the declared V1 capability flow)` / `required rights of capability value <v> cannot be established from canonical TIR` | out-of-subset (composite-carried capability) / unrecoverable provenance (unmodeled carrier) |
| `ERR-LOWLEVEL-UNKNOWN` | function contains `unsupported_construct` | `function contains unsupported_construct` | out-of-subset |
| proof rejection | `check_proof` returns `Err(code)` for a proof emitted by `build_proof` | `proof_rejected:<code>` (`PROOF-MALFORMED`, `PROOF-WRONG-LOGIC`, `PROOF-WRONG-FORMAT`, `PROOF-WRONG-PROPOSITION`, `PROOF-EMPTY`) | internal proof-checker consistency failure, not a V1 semantic unknown |

### Explicit out-of-subset and out-of-fragment classification

The following are outside the V1 closure criterion, not residual V1 unknowns:

1. **Non-`tree_borrows` aliasing** (`LIFE-ALIASING-UNSUPPORTED`): DR-LDS-O14
   fixes exactly one declared aliasing model, `tree_borrows`, and excludes
   alternatives from the V1 subset.
2. **`unsupported_construct`** (`RGN-LOWLEVEL-UNKNOWN`,
   `EFF-ANALYSIS-INCOMPLETE`, `CAP-ANALYSIS-INCOMPLETE`, `ERR-LOWLEVEL-UNKNOWN`):
   the `load`/`unload` construct is the declared low-level boundary and is by
   definition outside the checked-code subset. `low_level` functions using
   modeled instructions are fully analyzed (TIR-49 is `pass`).
3. **Composite-carried capability components** (`CAP-ATTENUATION`,
   `CAP-REQUIRED-RIGHT`, and `CAP-AMBIENT` where provenance is unmodeled):
   canonical TIR records parent/rights only for capability-typed SSA values
   (`capability_grant`, `capability_derive`, grant arguments with `requires`).
   A capability selected from a composite argument or composite call result
   has no rights record; this is outside the declared V1 capability flow
   (DR-LDS-O13) and is reported as an explicit `unknown` with the exact
   composite reason. Locally constructed composites (`record_literal`,
   `ok`/`err`/`some`, `variant`) are followed precisely.
4. **Uninhabited `fn` type** (`EFF-DISPATCH-UNKNOWN`,
   `CAP-ANALYSIS-INCOMPLETE`, `CONC-INTERPROCEDURAL-UNKNOWN`): in a closed V1
   module every `fn` value originates from a `fn_ref`, and `fn_ref` must name a
   module function whose signature matches the `fn` type. A statically known
   `fn` type matching zero module functions therefore cannot be supplied by
   any closed-world V1 program; no ABI-level external function-pointer value is
   defined. It is reported as out-of-fragment `unknown` with the exact
   condition.
5. **ABI object-file contract** (`LOAD-01` object metadata, symbol binding,
   dispatch slots, native symbol naming): outside the TIR verifier fragment;
   `VR-ABI` re-derives only the canonical-TIR export table, entry signature,
   visibility, capability grant boundary and module contract.
6. **External proof kernel** (E25) and **full RC11 model checking**: the
   in-crate `themis-proof.v1` checker is used; RC11 axioms, full atomic
   ordering model checking and the low-level-only policy for `relaxed`
   accesses are accepted verification-depth limitations, not unknown triggers.
   `relaxed` is accepted as a declared tier because TIR-18/TIR-40 are positive
   canonical fixtures.

`VR-SCP`, `VR-EXH` and `VR-ABI` have no unknown triggers.

### Unknown trigger closure (pass 3 before/after)

| Area | Before pass 3 | After pass 3 |
|---|---|---|
| `low_level` | blanket unknown in `VR-RGN`, `VR-EFF`, `VR-CAP`, `VR-ERR` for module/function `low_level` | removed; `low_level` analyzed with the same rules; only `unsupported_construct` remains unknown |
| unresolved `call` / `dispatch` | `EFF-DISPATCH-UNKNOWN` / `CAP-ANALYSIS-INCOMPLETE` / `CONC-INTERPROCEDURAL-UNKNOWN` unknown | structural `VR-STRUCT`/TIR-22 rejection; on `evaluate` a failed `VR-STRUCT`/TIR-22 claim, no semantic unknown |
| `call_indirect` with known `fn` type | direct `fn_ref` only; otherwise `EFF-DISPATCH-UNKNOWN` | all module functions matching the `fn` type are candidates for EFF (union of effects), CAP (union of required rights) and CONC (union of access summaries); zero matching functions is the explicit out-of-fragment unknown |
| capability provenance | grant/argument/derive/`let`/block param; `move`, call results, composites unknown or failed; CAP-AMBIENT rejected block params and `let` | provenance through `move`, block params, capability-returning calls (callee return-rights fixed point), local composites and field/payload extraction; CAP-AMBIENT accepts the same origins; composite argument/return components are the explicit out-of-subset unknown |
| scope timeout seconds | `SCP-TIMEOUT-UNIT-UNKNOWN` (removed in pass 2) | both units modeled; no unknown trigger |
| coverage markers | `incomplete` marker alone yielded `EFF-ANALYSIS-INCOMPLETE`/`CAP-ANALYSIS-INCOMPLETE` | markers re-derived; only `unsupported_construct` or an uninhabited `fn` type triggers these |
| proof rejection | defensive `proof_rejected:<code>` | retained and documented as an internal proof-checker consistency failure; every supported V1 proof is checked accepted by the in-crate checker (150-test crate suite + conformance fixtures) |

### Exact remaining unknown triggers

For a canonical, structurally valid V1 module (all `low_level` functions with
modeled instructions, no `unsupported_construct`, `aliasing: tree_borrows`,
non-composite-carried capabilities, and `call_indirect` callees with a
supplied closed-world `fn` value), **no V1-in-scope unknown remains** for
`VR-OWN`, `VR-LIFE` (within the declared Tree Borrows subset), `VR-RGN`,
`VR-SCP`, `VR-CONC`, `VR-EFF`, `VR-CAP`, `VR-ERR`, `VR-EXH` or `VR-ABI`.
The complete list of conditions that still produce `unknown` is:

1. `aliasing != tree_borrows` -> `LIFE-ALIASING-UNSUPPORTED` (out-of-subset).
2. `unsupported_construct` -> `RGN-LOWLEVEL-UNKNOWN`,
   `EFF-ANALYSIS-INCOMPLETE`, `CAP-ANALYSIS-INCOMPLETE`,
   `ERR-LOWLEVEL-UNKNOWN` (out-of-subset).
3. `call_indirect` callee `fn` type matching zero module functions ->
   `EFF-DISPATCH-UNKNOWN`, `CAP-ANALYSIS-INCOMPLETE`, and
   `CONC-INTERPROCEDURAL-UNKNOWN` (when tasks may run) (out-of-fragment
   uninhabited `fn` type).
4. Capability component selected from a composite argument or composite call
   result -> `CAP-ATTENUATION` / `CAP-REQUIRED-RIGHT` (out-of-subset
   composite-carried capability); `CAP-AMBIENT` if the provenance chain is
   otherwise unmodeled.
5. Capability provenance through an instruction kind not in the provenance
   model (no reachable V1 instruction kind currently: all capability-producing
   V1 instructions are followed; `atomic<T>` with a capability element is
   outside the ABI atomic profile and yields the same unmodeled-carrier
   unknown).
6. Internal proof-checker rejection -> `unknown` with `proof_rejected:<code>`
   (never reported `proven_static`; not a semantic unknown).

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
{"cases":1000,"corpus_fixtures":81,"crashes":0,"duration_ms":11,"hangs":0,"mutations":2131,"random":149,"seed":1}
```

The corpus is 81 fixtures: 49 positive `TIR-01`..`TIR-49` and 32 negative
`TIR-N01`..`TIR-N32`.

Defects found: none (crashes 0, hangs 0). Seeded deterministic xorshift64* PRNG
with seed 1; see [verifier-fuzz-report.md](verifier-fuzz-report.md) for the full
report. The tracked conformance suite adds a 200-case deterministic fuzz case
(V37) with the same corpus.

## Coverage matrix (WP-32)

Legend: **P** = proven summary claim on pass, **F** = failed claim rule,
**U** = unknown trigger. "Suite" is a tracked case in
`tests/verify/run_verify_suite.py`; "Crate" is a rule test in
`compiler/crates/verify/tests/`.

| Obligation | Rules | P | F cases (suite / crate) | U triggers | Residual gap |
|---|---|---|---|---|---|
| `VR-STRUCT` | `STRUCT-CANONICAL`, rejecting `TIR-*`/`VR-DECODE-*` codes | `STRUCT-CANONICAL` | suite V17, V29-V35, V36, V37, V38; crate `verify.rs`, `primitive_instructions.rs`, `coverage_v3.rs` (structural failures) | none (structural rejection is `fail`) | independent v0.0.9 implementation shares the `themis-tir` JSON/canonical/hash TCB and `themis-diag` registry; canonical projection is strict (a trailing newline is `TIR-18`) |
| `VR-OWN` | `OWN-LINEAR-USE-TWICE`, `OWN-PANIC-LIVE-LINEAR`, `OWN-USE-AFTER-MOVE`, `OWN-LINEAR-DISCIPLINE` | `OWN-LINEAR-DISCIPLINE` | V01, V02, V36; crate `coverage_v3.rs` `own_*`, `obligations.rs` `own_*` | none | linear-value analysis is per-function SSA use counting, not a CFG dataflow; moved values are checked in program order |
| `VR-LIFE` | `LIFE-ALIASING-UNSUPPORTED` (U), `LIFE-BORROW-REGION-UNDECLARED`, `LIFE-BORROW-RESULT-TYPE`, `LIFE-BORROW-AFTER-MOVE`, `LIFE-TREE-BORROWS-SUBSET` | `LIFE-TREE-BORROWS-SUBSET` | V36; crate `obligations.rs` `life_*` | module `aliasing` != `tree_borrows` (out-of-subset) | named-region and moved-value Tree Borrows subset only; no alias-model state machine, no impl lifetime parameter inheritance |
| `VR-RGN` | `RGN-LOWLEVEL-UNKNOWN` (U), `RGN-ALLOCATOR-MISMATCH`, `RGN-REGION-UNKNOWN`, `RGN-ESCAPE`, `RGN-REGION-DISCIPLINE` | `RGN-REGION-DISCIPLINE` | V14-V16, V29, V30, V36; crate `coverage_v3.rs` `rgn_*`, `lowlevel_*`, `obligations.rs` `rgn_*` | `unsupported_construct` in function (out-of-subset); `low_level` is analyzed | escape is a use-site region membership check; no nested-region liveness or allocator semantics beyond the declaration match |
| `VR-SCP` | `SCP-SCOPE-REGION-FIELDS`, `SCP-JOIN-MISSING`, `SCP-CANCEL-MISUSE`, `SCP-STRUCTURED-DISCIPLINE` | `SCP-STRUCTURED-DISCIPLINE` | V26, V36; crate `obligations.rs` `scp_*`, `coverage_v3.rs` `scp_seconds_timeout_is_proven` | none | milliseconds and seconds are both modeled declarations; timeout values are not compared with a clock budget |
| `VR-CONC` | `CONC-INTERPROCEDURAL-UNKNOWN` (U), `CONC-ATOMIC-PLACE-TYPE`, `CONC-ATOMIC-OPERAND-TYPE`, `CONC-DATA-RACE`, `CONC-DR-SUBSET` | `CONC-DR-SUBSET` | V20, V25, V35, V36; crate `coverage_v3.rs` `conc_*` | uninhabited `call_indirect` `fn` type while tasks may run (out-of-fragment) | interprocedural access summaries over direct calls, export-table dispatch and fn-type candidates; block-order DRF-SC subset; RC11 axioms and relaxed low-level policy are accepted verification-depth limitations |
| `VR-EFF` | `EFF-ANALYSIS-INCOMPLETE` (U), `EFF-DISPATCH-UNKNOWN` (U), `EFF-OUTSIDE-SET`, `EFF-INCLUSION` | `EFF-INCLUSION` | V18, V19, V21, V22, V23, V27-V31, V34, V35, V36; crate `coverage_v3.rs` `eff_*`, `lowlevel_*` | `unsupported_construct` (out-of-subset); uninhabited `call_indirect` `fn` type (out-of-fragment); unresolved `call`/`dispatch` is structural TIR-22 | `incomplete` coverage markers are re-derived; boundary `capability_grant` is not a host effect; dispatch targets resolve through the export table; indirect effects use direct `fn_ref`/`let` alias or all matching module functions |
| `VR-CAP` | `CAP-ANALYSIS-INCOMPLETE` (U), `CAP-GRANT-DECLARED`, `CAP-AMBIENT` (F/U), `CAP-ATTENUATION` (F/U), `CAP-REQUIRED-RIGHT` (F/U), `CAP-LINEAR-TWICE`, `CAP-DISCIPLINE` | `CAP-DISCIPLINE` | V12, V13, V24, V27-V35, V36; crate `coverage_v3.rs` `cap_*`, `lowlevel_*` | `unsupported_construct`; uninhabited `call_indirect` `fn` type; composite-carried capability component rights; unmodeled capability carrier (out-of-subset/out-of-fragment) | authority flow follows grant/plain arguments, grant, derive, `let`, `move`, block parameters (intersected), local composites and capability-returning calls (callee return-rights fixed point); composite argument/return component rights have no TIR record; no class fallback beyond TIR values |
| `VR-ERR` | `ERR-LOWLEVEL-UNKNOWN` (U), `ERR-PROPAGATE-OPERAND`, `ERR-CONVERSION-RELATION`, `ERR-PANIC-SITE`, `ERR-FAILURE-PATH`, `ERR-MODEL-DISCIPLINE` | `ERR-MODEL-DISCIPLINE` | V29, V30, V36; crate `coverage_v3.rs` `lowlevel_*`, `obligations.rs` `err_*` | `unsupported_construct` (out-of-subset); `low_level` is analyzed | failure-path node pairing is checked as declared category/exit-kind/node/relation coherence, not full path enumeration |
| `VR-EXH` | `EXH-PATTERN-KIND`, `EXH-CLOSED-COVERAGE`, `EXH-DEFAULT-DISPOSITION`, `EXH-ARM-UNIQUE`, `EXH-PAYLOAD-ATTRIBUTION`, `EXH-MATCH-DISCIPLINE` | `EXH-MATCH-DISCIPLINE` | V03, V04, V05, V20, V30, V35, V36; crate `coverage_v3.rs` `exh_*` | none | closed coverage, default disposition, arm uniqueness and pattern kind overlap `VR-STRUCT`'s TIR-22 rules; they are only reachable through `evaluate` on a structurally invalid document and provide independent defense in depth |
| `VR-ABI` | `ABI-ENTRY-SIGNATURE`, `ABI-ENTRY-SHAPE`, `ABI-EXPORT-VISIBILITY`, `ABI-EXPORT-RESOLUTION`, `ABI-CAPABILITY-GRANT`, `ABI-DISPATCH-TARGET`, `ABI-MODULE-CONTRACT`, `ABI-CONTRACT-DISCIPLINE` | `ABI-CONTRACT-DISCIPLINE` | V06-V11, V29, V31, V36; crate `coverage_v3.rs` `abi_*` | none | export resolution, dispatch target and module contract overlap TIR-21/TIR-22; semantic-only rules are the `themis_main` `() -> i64` entry contract, entry export kind, exported-function visibility and exported-capability grant boundary. Object-file symbol binding (`LOAD-01`) is outside the TIR verifier fragment |

### Additional coverage notes

- TIR 0.0.9 `requires` declarations: the structural schema independently checks
  the closed/unique/canonical-order rule, and `CAP-REQUIRED-RIGHT` re-checks it
  on the `evaluate` path (crate test
  `cap_requires_declaration_order_is_rechecked`).
- Coverage markers are compiler metadata: `eval_eff` and `eval_cap` re-derive
  the analysis from canonical TIR and ignore an `incomplete` marker. A
  `low_level` function is analyzed with the same rules (TIR-49 is `pass`);
  only `unsupported_construct` yields `EFF-ANALYSIS-INCOMPLETE` /
  `CAP-ANALYSIS-INCOMPLETE` / `RGN-LOWLEVEL-UNKNOWN` / `ERR-LOWLEVEL-UNKNOWN`.
- `dispatch` effects resolve through the export table; all exported fn
  signatures are checked by `VR-ABI` and all dispatch arguments/types by
  `VR-STRUCT`. A `call` or `dispatch` target that does not resolve is rejected
  structurally with TIR-22; `evaluate` emits a failed `VR-STRUCT`/TIR-22 claim.
- `call_indirect` effect/capability/concurrency resolution uses a direct
  `fn_ref`/`let` alias when present; otherwise every module function whose
  signature equals the callee's statically known `fn` type is a possible
  target (union of effects, union of required rights, union of access
  summaries). Zero matching module functions is the explicit out-of-fragment
  uninhabited-`fn`-type unknown.
- Interprocedural concurrency: a summary per function records, for each
  parameter, whether the function or its transitive callees read or write
  through it; calls, dispatches and indirect calls map the summary onto the
  caller's shared place through the actual argument value. A callee write
  through a shared argument races a parent or sibling access (V25).
- Capability provenance: `let`, `move`, block parameters (rights intersected
  over incoming edges; loops contribute no extra constraint), locally
  constructed composites (`record_literal`, `ok`/`err`/`some`, `variant`), and
  capability-returning calls (intersection of every matching callee's returned
  rights, computed from its `return` instructions; a recursive call cycle
  contributes the greatest-fixed-point top, i.e. no extra constraint beyond
  the non-recursive return paths). `CAP-AMBIENT` accepts the same origin forms.
  A capability component selected from a composite argument or composite call
  result has no rights record; that is the explicit out-of-subset unknown.
- `VR-SCP` models both `milliseconds` and `seconds` timeout units and checks
  timeout value >= 1 and unit shape; no clock comparison is performed.
- The 81-fixture canonical corpus and the 35 tracked rule fixtures all report
  all 11 obligation ids with no `absent` status; the corpus case V36 asserts
  `VR-EXH=pass` and `VR-ABI=pass` on all 49 positive fixtures.

## Verification commands and limitations

Verified with `cargo test -q -p themis-verify` (150 tests: 9 in
`tests/verify.rs`, 53 in `tests/coverage_v3.rs`, 72 in
`tests/obligations.rs`, 7 in `tests/primitive_instructions.rs` and 9 in
`tests/change_class.rs`), the tracked conformance suite
`python3 tests/verify/run_verify_suite.py` (38 cases: 35 rule fixtures, the
81-fixture corpus differential, the 200-case fuzz determinism case and the
`--claims` mode-parity case), the CLI `--json` and `--claims` modes, the
release `--fuzz` mode, `cargo fmt -p themis-verify -- --check`, and
`scripts/check-docs.py`. All 12 native TIR fixtures under `tests/native/`
(10 pre-existing plus `wp27/bytes_conversion` and `wp27/call_indirect`) were
run through `tir-verify --json`; all report `pass` under ruleset v3. The eight
`tests/stdlib/modules/std.agent.{policy,tool}/reloadable/load_05/*.tir.json`
documents report `pass`, and `--pair` reports `rejected TIR-CHANGE-CLASS-01
export` for the export pair and `allowed` for the control pair. The canonical
projection stays strict: a trailing newline is rejected as non-canonical
`TIR-18`.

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
  An uninhabited `call_indirect` `fn` type while tasks may run is
  `CONC-INTERPROCEDURAL-UNKNOWN` `unknown`. The RC11 axioms and atomic ordering
  model are not model-checked; what is checked statically is atomic place
  typing, the closed `seq`/`relaxed` tier set, atomic operand and result typing
  (`CONC-ATOMIC-OPERAND-TYPE`) and non-atomic crossing direct or through
  resolved callees. `relaxed` is accepted as a declared tier because
  TIR-18/TIR-40 are positive canonical fixtures; the V1 low-level-only policy
  for relaxed accesses is not enforced from TIR alone (accepted
  verification-depth limitation).
- Interprocedural effects: a host-provisioned boundary `capability_grant` is
  exempt from class-effect coverage (it is not a host access);
  `capability_derive`/`capability_revoke` still require the class effect.
  `dispatch` targets resolve through the export table and `call_indirect`
  through a direct `fn_ref`/`let` alias or all module functions matching the
  callee's `fn` type. A `fn` type with no matching module function is the
  out-of-fragment `EFF-DISPATCH-UNKNOWN` `unknown`; unresolved `call`/`dispatch`
  is structural TIR-22. `incomplete` coverage markers are re-derived; only
  `unsupported_construct` forces `EFF-ANALYSIS-INCOMPLETE`.
- `VR-CAP` required-rights checking follows canonical TIR value provenance:
  grant/plain arguments, `capability_grant`, `capability_derive`, `let`,
  `move`, block parameters (rights intersected over incoming edges), locally
  constructed composites and capability-returning calls (intersection of
  matching callees' returned rights with a greatest-fixed-point treatment of
  recursive calls). A capability selected from a composite argument or
  composite call result has no rights record in canonical TIR; it is the
  explicit out-of-subset unknown. Direct calls, dispatches and indirect calls
  check callee grant `requires` against the actual argument values; for a
  fn-type indirect call the required rights are the union over all matching
  candidate functions. The rule checks the capability argument actually passed
  in TIR; it does not reconstruct the source-level class-based fallback of the
  type checker. `CAP-AMBIENT` accepts the same origin forms and remains
  `unknown` only for unmodeled provenance.
- `VR-RGN` reports `unknown` only for functions containing `unsupported_construct`;
  `low_level` modules/functions are analyzed with the same rules.
- `VR-SCP` models both `milliseconds` and `seconds` timeout units and does not
  compare timeout values with a runtime budget.
- The proof checker is the in-crate small `themis-proof.v1` checker with
  negative-proof tests (`PROOF-MALFORMED`, `PROOF-WRONG-LOGIC`,
  `PROOF-WRONG-FORMAT`, `PROOF-WRONG-PROPOSITION`, `PROOF-EMPTY`); external
  kernel selection (E25) is not done yet. `build_proof` emits the closed
  format and every supported V1 proven claim is checked accepted by
  `check_proof` (crate tests `proof_present_iff_proven_static_and_checks_on_all_fixtures`
  and `supported_v1_proofs_are_accepted_by_the_proof_checker`); a checker
  rejection would become `unknown` with reason `proof_rejected:<code>` and is
  an internal consistency failure, never reported `proven_static`.
- The `proven_static` label is emitted per the WP-10 proof-object format v1 and
  requires a checked proof object; no stronger external kernel claim is made.
- Structural schema checking is independent of `themis_tir::validate_document`
  for the 0.0.7-0.0.9 tuples but shares the `themis-tir` Value/canonical
  JSON/hash TCB and the `themis-diag` diagnostic registry; 0.0.10 documents are
  structurally validated through the shared `themis-tir` bridge until the
  independent copy grows the external-reference rules (documented in
  `compiler/crates/verify/src/schema.rs`). `themis_tir::check_bytes` is called
  by the differential harness (`--json`/directory mode and V36). Suite case V39
  exercises the published 0.0.10 external-reference fixture `TIR-EXT-01.json`
  (pass, 0.0.10 `tir_hash`) and `TIR-EXT-N13.json` (`fail(TIR-22)`).
- V1-in-scope unknown count after pass 3: zero. Every remaining unknown reason
  is listed in "Exact remaining unknown triggers" and classified as
  out-of-subset, out-of-fragment, or internal proof-checker consistency.
