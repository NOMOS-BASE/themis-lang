# Independent TIR verifier conformance suite (WP-32)

Tracked black-box conformance suite for `tir-verify` under ruleset
`themis-verify.obligations.v3` (ruleset version `0.2.0`, verifier version
`0.1.0`) over canonical TIR schema `0.0.9` (compatibility window
`0.0.7`/`0.0.8`/`0.0.9`).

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
per case and `ALL 31 CASES PASS`. Any failure prints the failing case and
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

Twenty-eight fixture cases, V01-V28:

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
- V17: `bytes_eq` accepted with both operands `bytes` (`VR-STRUCT`; malformed
  operand types are rejected by the same rule in `coverage_v3.rs`).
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
- V27: a host-provisioned boundary `capability_grant` inside an effects-none
  function is allowed (`VR-EFF` pass, `CAP-DISCIPLINE` proven).
- V28: `capability_derive` without the capability class effect is still
  rejected with `EFF-OUTSIDE-SET`.

Three suite-level cases:

- V29: runs `tir-verify spec/tir/fixtures` (directory differential mode) over
  all 81 canonical fixtures (49 positive `TIR-01`..`TIR-49`, 32 negative
  `TIR-N01`..`TIR-N32`); every record carries the 11 obligations, none
  `absent`, compiler and verifier agree, every positive is `pass` with
  `VR-EXH=pass` and `VR-ABI=pass`, and every negative rejects with its
  recorded stable code on both sides.
- V30: `tir-verify --fuzz 200 --seed 1 --fixtures spec/tir/fixtures` is
  deterministic in its counters with zero crashes and zero hangs, and emits
  one canonical JSON line.
- V31: `--claims` output is byte-identical to `--json` output on a passing
  fixture.

## Observed behaviour and known limitations

Locked by this suite (evidence in `RESULTS.md`):

- `VR-EXH` and `VR-ABI` are defect-checked fragments with proven summary
  claims (`EXH-MATCH-DISCIPLINE`, `ABI-CONTRACT-DISCIPLINE`) instead of
  `unsupported`; the corpus case V29 asserts `pass` on all 49 positive
  fixtures.
- `VR-EXH`'s closed-coverage, default-disposition, arm-uniqueness and
  pattern-kind rules re-derive facts that `VR-STRUCT` also enforces (TIR-22).
  A document that violates them is therefore rejected by `VR-STRUCT` before
  semantic evaluation through `tir-verify`; V05 exercises the payload
  attribution rule end to end, and the remaining negative paths are exercised
  at the `evaluate` level in `coverage_v3.rs`. A closed match with a `default`
  fallback is accepted when a value is otherwise uncovered; `EXH-CLOSED-COVERAGE`
  fails only when the value has neither a catch-all arm nor a `default`, and
  `EXH-DEFAULT-DISPOSITION` rejects a redundant `default` on an exhaustive or
  catch-all match.
- `VR-ABI`'s export-resolution, dispatch-target and module-contract rules
  likewise overlap `VR-STRUCT` (TIR-21/TIR-22); V06-V11 exercise the
  semantic-only ABI rules end to end, and the overlapping negatives are
  exercised at the `evaluate` level in `coverage_v3.rs`.
- Coverage markers are not trusted as evidence: `VR-EFF` and `VR-CAP`
  re-derive the analysis from canonical TIR. An `incomplete` marker alone does
  not force `unknown`; only `low_level`/`unsupported_construct` or an
  unresolved call target does.
- `VR-EFF` resolves `dispatch` targets through the export table and
  `call_indirect` through a direct `fn_ref`/`let` alias or every module
  function whose signature equals the callee's statically known `fn` type. A
  `fn` type with no matching module function reports
  `EFF-DISPATCH-UNKNOWN` `unknown`.
- `VR-CONC` builds per-function parameter access summaries over direct calls,
  export-table dispatch and fn-type candidates. A callee write through a
  shared argument is attributed to the caller's place (V25). A call-like
  target with no statically matching module function while tasks may run keeps
  `CONC-INTERPROCEDURAL-UNKNOWN` `unknown`; the document verdict stays `pass`
  because unknown claims do not fail verification.
- `VR-EFF` exempts a host-provisioned boundary `capability_grant` from the
  capability-class effect rule: it is not a host access (THEMIS-STDLIB-001
  §14.4). `capability_derive` and `capability_revoke` still require the
  declared class effect.
- `VR-CAP` follows canonical TIR capability provenance including block
  parameters (rights intersected over all incoming edges); direct calls,
  dispatches and indirect calls check callee grant `requires` against the
  actual argument values, with the union of required rights over all fn-type
  candidates for an indirect call. A capability value whose rights cannot be
  derived from those forms reports the rule as `unknown`, not `pass`.
  `CAP-ATTENUATION` re-checks derived rights against the parent's rights for
  the same provenance forms, so a `requires` grant boundary cannot be widened
  by attenuation.
- `VR-SCP` models both `milliseconds` and `seconds` timeout units; it does not
  compare timeout values with a runtime budget.
- `VR-CONC` checks atomic place typing, the closed `seq`/`relaxed` tier set,
  atomic operand and result typing (`CONC-ATOMIC-OPERAND-TYPE`) and
  non-atomic crossing direct or through resolved callees. The RC11 axioms and
  the low-level-only policy for `relaxed` accesses are not model-checked.
- Structural and compatibility limits of the v3 release are recorded in
  `docs/design/verifier-release-record.md`; fuzz details are in
  `docs/design/verifier-fuzz-report.md`.
