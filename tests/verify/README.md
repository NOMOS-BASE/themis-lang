# Independent TIR verifier conformance suite (WP-32)

Tracked black-box conformance suite for `tir-verify` under ruleset
`themis-verify.obligations.v3` (ruleset version `0.2.0`, verifier version
`0.1.0`) over canonical TIR schema `0.0.9` for its emitted report identity
(compatibility window `0.0.7`/`0.0.8`/`0.0.9`/`0.0.10`; the published TIR
schema artifact is 0.0.10, and 0.0.10 external-reference documents are accepted
structurally through the shared `themis-tir` bridge with `dispatch_external`
treated as an external call edge).

The suite exercises the released binary only. It never inspects compiler
internals and never calls `themis_tir::validate_document`; the verifier's own
structural schema check, obligation rules, decoder bounds, differential mode
and fuzz mode are driven through `tir-verify` arguments. Rules that cannot be
observed through `tir-verify` because `VR-STRUCT` rejects the input first are
covered at the `evaluate` level in
`compiler/crates/verify/tests/coverage_v3.rs`; see `FEATURE-MAP.md`.

## Run

From any working directory:

```sh
python3 tests/verify/run_verify_suite.py
```

The runner builds `tir-verify` in `compiler/target/debug` (`cargo build
--quiet -p themis-verify --bin tir-verify`), runs every case, prints one line
per case and `ALL 38 CASES PASS`. Any failure prints the failing case and
exits 1. Python 3 standard library only; every tracked file is ASCII.
`RESULTS.json` and `RESULTS.md` are deterministic (no timestamps, durations,
absolute paths or process ids); two consecutive runs produce byte-identical
files.

## Layout

```text
tests/verify/run_verify_suite.py          runner
tests/verify/fixtures/manifest.json       case id, title, fixture, expected verdict/obligations/rules, spec
tests/verify/fixtures/*.json              tracked canonical TIR 0.0.9 fixtures
tests/verify/RESULTS.json                 recorded per-case checks
tests/verify/RESULTS.md                   recorded run summary and case table
tests/verify/FEATURE-MAP.md               rule to suite-case and crate-test map
tests/verify/README.md                    this file
```

Each manifest case runs `tir-verify --json <fixture>` twice and checks:

- exit code (`0` for `pass`, `1` for `fail(...)`) and byte-identical stdout
  across the two runs;
- one-line canonical JSON report with verifier identity (`themis-verify`
  0.1.0), ruleset `themis-verify.obligations.v3` 0.2.0, TIR schema `0.0.9`
  and canonical form `0.0.9`;
- sequential `clm_`/`evd_` ids with one-to-one matching evidence, `tir_span`
  evidence, and a proof object present exactly for `proven_static` claims;
- every one of the 11 obligation ids is reported and none is `absent`;
- the expected obligation status map, failed rule set, unknown rule set and
  proven rule set.

## Cases

Thirty-five fixture cases, V01-V35:

- V01-V02: `OWN-USE-AFTER-MOVE` negative; moved result used once proven
  (`VR-OWN`).
- V03-V05: closed switch and open default matches proven (`EXH-MATCH-DISCIPLINE`);
  a closed match whose arms leave values uncovered but declare a `default`
  fallback is also proven (crate test
  `exh_partial_closed_match_with_default_is_proven`); an arm payload reading a
  different scrutinee is rejected with `EXH-PAYLOAD-ATTRIBUTION` (`VR-EXH`).
- V06-V11: `themis_main` fixed `() -> i64` entry accepted; non-unit entry,
  non-function entry name, private exported function and exported capability
  without a grant boundary rejected with `ABI-ENTRY-SIGNATURE`,
  `ABI-ENTRY-SHAPE`, `ABI-EXPORT-VISIBILITY`, `ABI-CAPABILITY-GRANT`; mixed
  fn/capability/const export table proven (`VR-ABI`).
- V12-V13: grant capability with sufficient derived rights proven; attenuated
  capability missing a required `write` right rejected with
  `CAP-REQUIRED-RIGHT` (`VR-CAP`).
- V14-V16: `bytes_from_text`/`text_from_bytes`/`byte_text` in a declared
  region proven; allocator mismatch rejected with `RGN-ALLOCATOR-MISMATCH`;
  value used outside its region rejected with `RGN-ESCAPE` (`VR-RGN`).
- V17: `bytes_eq` accepted with both operands `bytes` (`VR-STRUCT`).
- V18-V19: `call_indirect` through a direct `fn_ref` includes the target
  function effects; target effect outside the declared set rejected with
  `EFF-OUTSIDE-SET` (`VR-EFF`).
- V20: `call_indirect` inside a task region is analyzed interprocedurally
  (`VR-CONC` pass, `CONC-DR-SUBSET` proven).
- V21-V23: `dispatch` effects resolved through the export table; dispatch
  target effect outside the set rejected; an indirect call through a
  function-typed parameter uses every module function matching the `fn` type
  as a candidate and rejects an undeclared candidate effect (`VR-EFF`).
- V24: capability rights flowing through a block-parameter join are
  intersected; the write-requiring callee is rejected with
  `CAP-REQUIRED-RIGHT` (`VR-CAP`).
- V25: a callee that writes through a shared argument races a parent read;
  rejected with `CONC-DATA-RACE` (`VR-CONC`).
- V26: a scope timeout in `seconds` is modeled and proven
  (`SCP-STRUCTURED-DISCIPLINE`).
- V27-V28: a host-provisioned boundary `capability_grant` inside an
  effects-none function is allowed; `capability_derive` without its class
  effect is still rejected with `EFF-OUTSIDE-SET`.
- V29-V30: a `low_level` function with modeled instructions is analyzed with
  the same rules and proven (`VR-RGN/EFF/CAP/ERR`); a `low_level` function
  containing `unsupported_construct` remains `unknown` for those obligations.
- V31-V33: a capability returned from a call keeps the rights of the callee's
  returned value; a callee that returns a capability narrowed to `read` cannot
  satisfy a `write` requirement (`CAP-REQUIRED-RIGHT`) and cannot be widened
  by attenuation (`CAP-ATTENUATION`).
- V34: a capability component selected from a composite argument has no
  recorded rights in canonical TIR; reported as the explicit out-of-subset
  `CAP-ATTENUATION` `unknown` (no failed CAP claim).
- V35: a `call_indirect` whose statically known `fn` type matches no module
  function is an uninhabited closed-world type; reported as explicit
  out-of-fragment `unknown` (`CONC-INTERPROCEDURAL-UNKNOWN`,
  `EFF-DISPATCH-UNKNOWN`, `CAP-ANALYSIS-INCOMPLETE`) with the function verdict
  `pass`.

Four suite-level cases:

- V36: runs `tir-verify spec/tir/fixtures` (directory differential mode) over
  all 96 canonical fixtures (50 positive: `TIR-01`..`TIR-49` on the frozen
  0.0.9 tuple plus `TIR-EXT-01` on 0.0.10; 46 negative: `TIR-N01`..`TIR-N32`
  plus `TIR-EXT-N01`..`TIR-EXT-N14`); every record carries the 11 obligations,
  none `absent`, compiler and verifier agree, every positive is `pass` with
  `VR-EXH=pass` and `VR-ABI=pass`, and every negative rejects with its
  recorded stable code on both sides. TIR-49 (`low_level` module) is `pass`
  for `VR-RGN`, `VR-EFF`, `VR-CAP` and `VR-ERR`; TIR-23/TIR-24
  (`unsupported_construct`) remain `unknown` for those four. External 0.0.10
  negatives reject with `TIR-21` (version-gated constructs, ordering,
  interface-hash shape) or `TIR-22` (unresolved import/export/version/type);
  the populated report identity still carries the verifier report tuple 0.0.9.
- V37: `tir-verify --fuzz 200 --seed 1 --fixtures spec/tir/fixtures` is
  deterministic in its counters over the 96-fixture corpus with zero crashes
  and zero hangs, and emits one canonical JSON line.
- V38: `--claims` output is byte-identical to `--json` output on a passing
  fixture.
- V39: the published TIR 0.0.10 external-reference fixture `TIR-EXT-01.json`
  verifies as `pass` with its 0.0.10 `tir_hash`; `TIR-EXT-N13.json` (unknown
  imported module) is rejected with `fail(TIR-22)`. The report identity stays
  the verifier report tuple 0.0.9; 0.0.10 documents are structurally validated
  through the shared `themis-tir` bridge and obligations treat
  `dispatch_external` as an external call edge with no local target.

## Observed behaviour and known limitations

Locked by this suite (evidence in `RESULTS.md`):

- `VR-EXH` and `VR-ABI` are defect-checked fragments with proven summary
  claims (`EXH-MATCH-DISCIPLINE`, `ABI-CONTRACT-DISCIPLINE`) instead of
  `unsupported`; the corpus case V36 asserts `pass` on all 50 positive
  fixtures.
- `VR-EXH`'s closed-coverage, default-disposition, arm-uniqueness and
  pattern-kind rules re-derive facts that `VR-STRUCT` also enforces (TIR-22);
  the semantic-only payload-attribution rule is exercised end to end by V05.
  A closed match with a `default` fallback is accepted when a value is
  otherwise uncovered; `EXH-DEFAULT-DISPOSITION` rejects a redundant
  `default` on an exhaustive or catch-all match.
- `VR-ABI`'s export-resolution, dispatch-target and module-contract rules
  likewise overlap `VR-STRUCT` (TIR-21/TIR-22); V06-V11 exercise the
  semantic-only ABI rules end to end, and the overlapping negatives are
  exercised at the `evaluate` level in `coverage_v3.rs`.
- `low_level` is no longer a blanket unknown: `VR-RGN`, `VR-EFF`, `VR-CAP` and
  `VR-ERR` analyze a `low_level` function with the same canonical-TIR rules.
  Only `unsupported_construct` (the `load`/`unload` low-level boundary
  construct, by definition outside the checked-code subset) makes them
  `unknown`. TIR-49 is `pass`; TIR-23/TIR-24 remain `unknown` for the four
  obligations.
- Coverage markers are not trusted as evidence: `VR-EFF` and `VR-CAP`
  re-derive the analysis from canonical TIR. An `incomplete` marker alone does
  not force `unknown`.
- `VR-EFF` resolves `dispatch` targets through the export table and
  `call_indirect` through a direct `fn_ref`/`let` alias or every module
  function whose signature equals the callee's statically known `fn` type.
  A `call` or `dispatch` target that does not resolve is a structural
  violation: `VR-STRUCT` rejects it with TIR-22 before semantic evaluation,
  and `evaluate` reports a failed `VR-STRUCT`/TIR-22 claim (never a semantic
  `unknown`). A `call_indirect` whose `fn` type matches zero module functions
  is the only remaining EFF/CAP/CONC indirect-target unknown, classified
  out-of-fragment (V35).
- `VR-CONC` builds per-function parameter access summaries over direct calls,
  export-table dispatch and fn-type candidates. A callee write through a
  shared argument is attributed to the caller's place (V25). An uninhabited
  `call_indirect` fn type while tasks may run keeps
  `CONC-INTERPROCEDURAL-UNKNOWN` `unknown` (V35); the document verdict stays
  `pass` because unknown claims do not fail verification.
- `VR-CAP` follows canonical TIR capability provenance through grant and
  plain arguments, `capability_grant`, `capability_derive`, `let`, `move`,
  block parameters (rights intersected over all incoming edges), locally
  constructed composites (`record_literal`, `ok`/`err`/`some`, `variant`),
  and capabilities returned by calls (the intersection of the rights returned
  by every matching callee, computed from the callee's `return`
  instructions). Direct calls, dispatches and indirect calls check callee
  grant `requires` against the actual argument values (union of required
  rights over fn-type candidates); `CAP-ATTENUATION` re-checks derived rights
  against the parent's rights. A capability component selected from a
  composite argument or composite call result has no rights record in
  canonical TIR: that is the explicit out-of-subset `CAP-ATTENUATION` /
  `CAP-REQUIRED-RIGHT` `unknown` (V34). `CAP-AMBIENT` accepts the same
  provenance forms and keeps `unknown` only when provenance cannot be derived
  (no incoming producer, a cycle, or an unmodeled instruction kind).
  `CAP-ATTENUATION` re-checks derived rights against parent rights for the
  same provenance forms, so a `requires` grant boundary cannot be widened.
- `VR-SCP` models both `milliseconds` and `seconds` timeout units; it does not
  compare timeout values with a runtime budget.
- `VR-CONC` checks atomic place typing, the closed `seq`/`relaxed` tier set,
  atomic operand and result typing (`CONC-ATOMIC-OPERAND-TYPE`) and
  non-atomic crossing direct or through resolved callees. The RC11 axioms and
  the low-level-only policy for `relaxed` accesses are not model-checked; that
  is an accepted verification-depth limitation, not an unknown trigger.
- `proof_rejected:<code>` is an internal proof-checker rejection: every
  `proven_static` claim is produced by `build_proof` in the closed
  `themis-proof.v1` format and accepted by `check_proof` for every supported
  V1 obligation claim (crate test
  `supported_v1_proofs_are_accepted_by_the_proof_checker` over all tracked
  fixtures, and the 49-fixture corpus loop). If the checker ever rejects a
  generated proof, the claim becomes `unknown` with reason
  `proof_rejected:<code>` and is never reported `proven_static`; this is an
  internal consistency failure, not a V1 semantic unknown.
- Explicit out-of-subset classification: non-`tree_borrows` aliasing
  (`LIFE-ALIASING-UNSUPPORTED`); `unsupported_construct`
  (`RGN-LOWLEVEL-UNKNOWN`, `EFF-ANALYSIS-INCOMPLETE`,
  `CAP-ANALYSIS-INCOMPLETE`, `ERR-LOWLEVEL-UNKNOWN`); composite-carried
  capability component rights (`CAP-ATTENUATION`, `CAP-REQUIRED-RIGHT`,
  `CAP-AMBIENT`); an uninhabited `call_indirect` fn type
  (`EFF-DISPATCH-UNKNOWN`, `CAP-ANALYSIS-INCOMPLETE`,
  `CONC-INTERPROCEDURAL-UNKNOWN`); and unmodeled capability provenance
  (unreachable/cyclic block producer, unmodeled instruction kind). ABI
  object-file `LOAD-01`/symbol binding, the external proof kernel and full
  RC11 model checking are accepted out-of-fragment or verification-depth
  limitations.
- Structural and compatibility limits of the v3 release are recorded in
  `docs/design/verifier-release-record.md`; fuzz details are in
  `docs/design/verifier-fuzz-report.md`.
