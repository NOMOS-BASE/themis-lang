# Promotion policy suite (Stage E, WP-18)

Independent black-box suite for the Stage E fail-closed promotion policy
engine (THEMIS-POLICY-001) driven through the released `themis-policy`
binary and a small QA probe under `probe/`.

The runner starts from the published fixtures under
`spec/policy/fixtures`, mutates policy, evaluation input or evidence package
per case, refreshes the package hash or the policy hash and signature digests
through the probe (public library API only) and asserts the JSON summary and
the machine-readable decision record from `themis-policy evaluate`,
`validate-policy` and `verify-decision`. It never modifies compiler sources,
specs or fixtures.

## Run

```sh
export PATH="$HOME/.cargo/bin:$PATH"
python3 tests/policy/run_policy_suite.py
```

No third-party packages, no network. Python 3 standard library only; the
probe needs cargo, which the runner also uses to build missing binaries.
The runner builds `themis-policy` in `compiler/target/debug` when missing
and builds the probe into a temporary target directory removed at exit.

A passing run prints one line per case and `ALL 38 CASES PASS`; any failure
prints `N/38 CASES PASS, K FAILED` and exits 1. `RESULTS.json` and
`RESULTS.md` are deterministic (no timestamps, durations, absolute paths or
process ids); two consecutive runs produce byte-identical files.

## Layout

```text
tests/policy/run_policy_suite.py     runner
tests/policy/probe/Cargo.toml        QA probe manifest (path dep only)
tests/policy/probe/src/main.rs       QA probe (refresh-package, refresh-policy)
tests/policy/RESULTS.json            recorded per-case checks
tests/policy/RESULTS.md              recorded run summary and case table
tests/policy/FEATURE-MAP.md          requirement to case map
tests/policy/README.md               this file
```

## Cases

38 cases, P01-P38:

- P01-P05: development baseline allow with 22 rule outcomes; decision record
  fields; content hash, decision signature digest and `verify-decision`;
  audit store path convention `decisions/<date>/<id>.json` plus index entry;
  determinism for a fixed `--now` and change with another `--now`.
- P06-P12: truth-table block cases over the default V1 rules: rejected
  claim, unknown claim, insufficient `proven_static`, missing runtime check,
  failing test, pending assumption, assumption absent from accepted list.
- P13-P16: stale package, package hash tamper, revision source mismatch, TIR
  hash mismatch.
- P17-P19: unsigned policy; withdrawn `default` profile rejected with no
  rule outcomes; unrecognized target profile.
- P20-P23: policy weakening rejected (`POL-E-WEAKEN`) for freshness floor,
  test failure threshold and staging mutation threshold without
  `threshold_reference`; development, staging and production policies
  validate with 22 rules and V1 mutation thresholds.
- P24-P26: translator report presented as evidence rejected; missing
  evidence package blocks `POL-INPUT-MISSING`; unevaluable added rule yields
  outcome `unknown` and blocks `POL-RULE-UNEVALUABLE`.
- P27-P31: missing mandatory domain, dependency on unknown claim, undeclared
  capability grant, unexcluded critical advisory, policy/input profile
  mismatch.
- P32-P33: append-only audit store keeps earlier record intact and appends
  index entries; tampered decision record rejected by `verify-decision`.
- P34-P38: staging and production policies declare the calibrated per-domain
  mutation thresholds (verifier_rules 21/25, tctl_validator_rules 19/25,
  claim_mapping_rules 59/100, threshold_reference dr-asr-d15-rev1-e14-v1) and
  a staging evaluation with the real E14 campaign evidence allows; missing or
  empty thresholds fail closed (`POL-E-WEAKEN`) and absent mutation evidence
  blocks `POL-MUTATION`; undeclared threshold reference and scores just below
  a threshold block while the exact threshold allows; an application-code
  threshold equal to or above a gated class threshold is rejected and a
  strictly lower 1/2 threshold passes; development requires no mutation
  evidence and `POL-MUTATION` stays `not_applicable`.

## Observed behaviour and known limitations

Locked by this suite (evidence in `RESULTS.md`):

- `themis-policy evaluate` exits 0 when it writes a decision record, even
  when the decision is `block`; the decision and `blocking[]` carry the
  outcome. Only usage and store write errors return non-zero.
- A rejected policy yields a decision record with `decision: block`, an
  empty `rules_evaluated` array and the `POL-E-*` code in `blocking[]` and in
  `policy_errors`.
- The audit store is rooted at `--store-root` when supplied and defaults to
  the `--out` parent directory otherwise; the store also creates
  `decisions/index.jsonl` next to the per-day decision files.
- Production and staging evaluation inputs require the TCB manifest and,
  for production, provenance and independent reviewer records; the suite
  exercises their policy validation, weakening floors and profile mismatch
  rather than building full production allow inputs.
- The runner creates one temporary directory per invocation and writes no
  shared path, so two concurrent suite runs do not race each other. The
  double-run case for two `themis-policy` invocations in parallel is an
  audit-store write race; it lives in the policy crate test (unique per pid
  and nanosecond directories) and is not duplicated here. P32-P33 cover the
  append-only store sequentially and the suite stays deterministic.
