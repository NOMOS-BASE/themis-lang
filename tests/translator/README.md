# Translator report and TCTL suite (Stage E, WP-17)

Independent black-box suite for the Stage E translator report, TCTL
validation and review workflow (THEMIS-REPORT-001 and
THEMIS-TRANSLATION-SPEC-001) driven through the released `themis-translate`
binary and a small QA probe under `probe/`.

The runner starts from the tracked TIR fixture `spec/tir/fixtures/TIR-01.json`
(`tir_schema_version` 0.0.9, the frozen V1 tuple under the published 0.0.10
schema artifact) and the tracked evidence mock
`fixtures/evidence-mock.json` (the seed evidence package aligned to TIR-01
through the probe). It mutates reports and evidence per case and asserts the
JSON output of `themis-translate generate`, `validate`, `tctl`,
`review-validate` and `review-delta`. It never modifies compiler sources,
specs or fixtures.

## Run

```sh
export PATH="$HOME/.cargo/bin:$PATH"
python3 tests/translator/run_translator_suite.py
```

No third-party packages, no network. Python 3 standard library only; the
probe needs cargo, which the runner also uses to build missing binaries.
The runner builds `themis-translate` in `compiler/target/debug` when missing
and builds the probe into a temporary target directory removed at exit.

A passing run prints one line per case and `ALL 51 CASES PASS`; any failure
prints `N/51 CASES PASS, K FAILED` and exits 1. `RESULTS.json` and
`RESULTS.md` are deterministic (no timestamps, durations, absolute paths or
process ids); two consecutive runs produce byte-identical files.

## Layout

```text
tests/translator/run_translator_suite.py     runner
tests/translator/probe/Cargo.toml            QA probe manifest (path deps only)
tests/translator/probe/src/main.rs           QA probe (align, refresh, report-hash, package-hash)
tests/translator/fixtures/evidence-mock.json tracked evidence mock aligned to TIR-01
tests/translator/RESULTS.json                recorded per-case checks
tests/translator/RESULTS.md                  recorded run summary and case table
tests/translator/FEATURE-MAP.md              requirement to case map
tests/translator/README.md                   this file
```

## Cases

51 cases, T01-T40 and REV-04-REV-14:

- T01-T06: one case per translator profile (`human_review`, `security`,
  `performance`, `architecture`, `compliance`, `debug`): report valid with
  exactly the required sections in order.
- T07-T08: all eight statuses preserved exact with consistent counts; report
  generation byte-identical twice and `report_content_hash` recomputes.
- T09-T11: coverage omission declaration without evidence; unreferenced
  evidence listed as `not_material` with count consistency; provenance
  block complete and hashes consistent.
- T12-T14: semantic diff with no baseline; effect change classified
  `capability_effect_change`; textual revision-only change recorded as
  textual diff without semantic change (D-19).
- T15-T21: TCTL positive pass against the live registry; negative corpus
  (banned term, unknown term, status term mismatch, missing coverage,
  missing reference, revision mismatch) each invalidating the report with a
  closed `rule_id`.
- T22-T25: dangling claim id (`TRP-VR-04`), dangling evidence id
  (`TRP-VR-05`), ninth status value (`TRP-VR-06`), and status preservation
  mismatch (`TRP-VR-06`).
- T26-T28: adversarial injection in TIR text, claim proposition, evidence
  limitations and assumption scope: semantic fingerprint unchanged, statuses
  preserved, untrusted text mirrored as data only, review stays
  `needs_review`.
- T29: write refusal for forbidden flags and for output paths naming
  evidence, policy, ANS or review decision records, including directory
  paths under `policy/` and `evidence/`.
- T30-T32: review workflow positive comment and decision; negatives (missing
  comment field, agent reviewer, unknown comment citation, hash/transition
  mismatch); reviewed state without a review record rejected (`TRP-VR-14`).
- T33-T34: translator run from TIR without ANS source produces a valid
  report; profile outside the closed enum rejected.
- T35-T36: write into a `policy/` or `evidence/` directory refused with
  exit 2, write restriction message, no file or directory created, neutral
  path still works; `review-delta --out` writes a canonical deterministic
  delta record equal to the stdout form.
- T37-T38: `review-delta --out` into a `policy/` or `evidence/` directory
  (including nested paths) refused with exit 2, write restriction message,
  no file or directory created; a neutral `review-delta --out` still writes
  the delta record equal to the stdout form.
- REV-04-REV-05: aggregate review approval from per-claim decisions: partial
  coverage (1/N) with declared reviewed is invalid `needs_review` with
  `TRP-VR-14`, full coverage is valid `reviewed`; a rejected decision
  computes `rejected` and never `reviewed`.
- REV-06-REV-09: revision delta: changed claim reopens while unchanged
  claims carry forward with `prior_review_id`; changed claim approved by a
  new decision reaches `reviewed`; missing current decision for a changed
  claim invalidates with `TRP-VR-14`; an agent comment or agent decision is
  never approval.
- REV-10: translator `evidence_package_hash` equals
  `themis_assurance::package_hash_digest` on the same package, including a
  new top-level semantic field, and the report `assurance_package_hash`
  matches.
- REV-11-REV-12: `review-delta --decisions DIR` and `review-validate
  --decisions DIR` aggregate decision files; an unchanged report carries
  forward the prior approved decisions with `prior_review_id`; an empty
  decisions directory on a reviewed report is invalid `needs_review` with
  `TRP-VR-14`.
- REV-13-REV-14: silence is never approval: a report declaring `reviewed`
  with zero decisions is invalid `needs_review` with `TRP-VR-14`, while a
  `needs_review` report with zero decisions stays valid; partial decision
  coverage is invalid `needs_review` with `TRP-VR-14`, full coverage is
  valid `reviewed`.
- T39: summary count consistency (`TRP-VR-18`): a `counts_by_status` entry
  that disagrees with `queue_items` and a missing status key each make the
  report invalid with `TRP-VR-18`; the clean report validates valid.
- T40: rendered summary-first page view (`TRP-VR-19`): a page view whose
  `queue_items` keeps only the first three material claim statements while
  `page_size` is 3 is rejected (exit 1, status invalid) and every omitted
  material claim is named in a finding; a rendered page view without
  `page_size` is rejected with `TRP-VR-19`.

## Observed behaviour and known limitations

Locked by this suite (evidence in `RESULTS.md`):

- `themis-translate validate` trusts the embedded `tctl_validation` block and
  checks its internal consistency (`TRP-VR-07`). The TCTL negative cases
  therefore run `tctl` on the mutated report, embed the returned
  `tctl_validation` and then run `validate`, which is the workflow that
  marks a report invalid after a TCTL finding (T16-T18, T20-T21).
- The write guard rejects any output path whose name carries the `ans`
  token (for example `no-ans.report.json`); T33 uses a neutral output name.
- The semantic diff compares TIR semantic facts; changing only
  `source_revision` produces a textual change entry marked semantically
  equivalent at both entry and diff level (T14).
- The report queue contains 18 items for TIR-01 and the mock package (10
  claim statements and 8 evidence digests); counts sum to
  `total_claim_count` and every claim status equals the mock status.
- A rendered page view that removes a material claim from `queue_items` is
  rejected through the count and reference rules (`TRP-VR-18`, `TRP-VR-04`,
  `TRP-VR-02`); the validator does not emit a `TRP-VR-19` finding for that
  omission. The `TRP-VR-19` finding is emitted for the page view fields
  (`page_size`, `ordering`, `large_report_threshold`, `cursor`). T40 asserts
  both: rejection of the omitted page view and `TRP-VR-19` for a page view
  missing `page_size`.
