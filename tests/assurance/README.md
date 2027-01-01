# Evidence package assurance suite (Stage E, WP-16)

Independent black-box suite for the Stage E evidence package and assurance
status model (THEMIS-EVIDENCE-001) driven through the released
`themis-assurance` binary and a small QA probe under `probe/`.

The runner starts from the tracked fixture `fixtures/base-package.json` (a
copy of the published seed package), mutates it per case, recomputes the
package hash through the probe (public library API `package_hash_digest` and
`canonical_json` only) and asserts the JSON report of
`themis-assurance verify-package`, `validate-package` and
`mutation-report`. The campaign cases validate the tracked E14 report
`docs/design/mutation-campaign-report.json` through the probe
(`themis_mutate::engine::CampaignReport::validate_json_value`) and its class
payloads through `themis-assurance mutation-report` as E0a mutation evidence
records. It never modifies compiler sources, specs or fixtures.

## Run

```sh
export PATH="$HOME/.cargo/bin:$PATH"
python3 tests/assurance/run_assurance_suite.py
```

No third-party packages, no network. Python 3 standard library only; the
probe needs cargo, which the runner also uses to build missing binaries.
The runner builds `themis-assurance` in `compiler/target/debug` when missing
and builds the probe into a temporary target directory removed at exit.

A passing run prints one line per case and `ALL 34 CASES PASS`; any failure
prints `N/34 CASES PASS, K FAILED` and exits 1. `RESULTS.json` and
`RESULTS.md` are deterministic (no timestamps, durations, absolute paths or
process ids); two consecutive runs produce byte-identical files.

## Layout

```text
tests/assurance/run_assurance_suite.py        runner
tests/assurance/probe/Cargo.toml              QA probe manifest (path deps only)
tests/assurance/probe/src/main.rs             QA probe (package hash refresh/digest, campaign report validation)
tests/assurance/fixtures/base-package.json    tracked seed evidence package
tests/assurance/fixtures/mutation-report.valid.json   D-15 mutation record valid
tests/assurance/fixtures/mutation-report.invalid.json D-15 mutation record with bad counts
tests/assurance/RESULTS.json                  recorded per-case checks
tests/assurance/RESULTS.md                    recorded run summary and case table
tests/assurance/FEATURE-MAP.md                requirement to case map
tests/assurance/README.md                     this file
```

## Cases

34 cases, A01-A34:

- A01-A02: seed package validates; `package_hash` reproduces the recorded
  digest across two runs and two probe calls; all eight statuses appear with
  `declared_status` equal to `effective_status` and a `status_basis` kind.
- A03-A06: `status_basis` negative probes (missing `checker_id` on
  `proven_static`, `not_applicable` with missing or unresolvable `rule_id`,
  `not_applicable` with non-tool `basis_kind`).
- A07-A10: no-collapse probes (mutation evidence under `proven_static`,
  translation-validation evidence under `proven_static`, differential
  evidence above `tested`, runtime-check evidence above `checked_runtime`).
- A11-A13: rejected and unknown status dominance; valid dependency chain.
- A14-A17: dependency graph cycle rejection with the cycle path; transitive
  invalidation through invalidated evidence; dependent of a rejected claim;
  pending assumption invalidating direct and transitive dependents.
- A18-A21: source revision staleness; TIR hash mismatch; matching revision
  and TIR hash pass with empty stale list; package revision change without
  record rebind rejected.
- A22-A25: package hash reproducibility and stability across
  `created_at`/`provenance`/`operational_log`; proposition change without
  recompute rejected; closed-world unknown member and bare digest rejected;
  duplicate claim id and unsorted claims rejected.
- A26-A28: D-15 mutation score record validates with exact rational
  aggregates; inconsistent counts rejected; substituted `output_digest`
  rejected.
- A29-A35: tracked E14 V1 full-rule-coverage campaign report validates and
  its declared operator set, equivalent-mutant policy, counts, score formula,
  three-class scope and duration match DR-ASR-D15 revision 3 Annex A (pinned
  report hash `cc5e49a8...` and measured revision `e2039a17...`); real campaign
  class payloads of all three V1 classes validate as E0a mutation evidence
  records and aggregate to 129/129 (57 verifier, 42 TCTL, 30 mapping mutants);
  score formula numerator or denominator mismatch rejected; equivalent
  exclusion with empty or null justification rejected; campaign report naming
  `application_code` as a target class rejected for the V1 gate; campaign
  report class or root `scope_targets` naming `application_code`
  (case-insensitive) rejected by the report validator and by the E0a mutation
  payload validator (`EVP-VR-13`); A35 checks the full declared rule
  coverage (125 rules: 55 verifier, 40 TCTL, 30 mapping, 125 fully killed,
  0 uncovered) and the recorded DECIDED application-code scope decision with
  its measured cost basis.

## Observed behaviour and known limitations

Locked by this suite (evidence in `RESULTS.md`):

- `not_applicable` with a missing `rule_id` is schema-invalid (A04), while an
  `unresolvable` rule id keeps the package schema-valid and normalizes the
  effective status to `unknown` with `reason_code`
  `unresolved_applicability_rule` (A05), matching EVP-03.
- Mutation evidence declared `proven_static` is rejected with `EVP-VR-13`
  (plus conditional reference errors) and never becomes `proven_static`
  (A07); translation-validation and differential evidence raise `EVP-VR-14`
  (A08, A09).
- The `mutation-report` aggregate output carries `mutation_score` and
  `total` counts plus per-record summaries; `survived_mutant_ids` is a
  member of the D-15 input record and is asserted from the tracked fixture
  (A26).
- The runner sorts claim/evidence/assumption arrays before refreshing the
  package hash for cases that isolate non-ordering rules; ordering is tested
  from raw unsorted bytes in A25.
