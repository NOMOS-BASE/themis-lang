# tests/effects -- run results

## Source state

- Base revision: `a2edf6df5daf3c5233b44fdda0dd0830f57a228e`, with only
  `tests/effects/**` added.
- Binaries: `themis-check`, `themis-lower`, `tir-check` (release, built by the
  runner).
- Registry schema `1.2` from `spec/diagnostics/registry.json`; TIR schema and
  canonical form `0.0.9` from `spec/tir/themis-tir-schema.md`.
- Date: 2027-01-01 (Asia/Ho_Chi_Minh).
- Re-run for F4f on HEAD `fc9f00d`: the TIR 0.0.8 recursion budget (LDS 4.6)
  makes the per-function `resource_quota` check fail with `panic_record`; the
  runner now asserts `failure_behavior` per check_kind (overflow `trap`,
  resource_quota `panic_record`) instead of forcing `trap` on every mandatory
  check. No expected file changed.
- WP-27 re-baseline for TIR 0.0.9 (1 January 2027): the `requires` annotation
  on grant capability parameters adds the static right check
  (`CAP-RIGHT-ABSENT`, negative n17_capability_right_absent) and the accepted
  boundary-right case positive/e11_capability_requires_satisfied; the former
  gap witness `gap_witness/e09_fn_value_indirect_call_lower_reject` is closed
  by the TIR 0.0.9 `call_indirect` instruction and now runs as
  positive/e10_function_value_indirect_call (`lower: ok`, no gap witness
  left). Two consecutive runs `ALL 28 CASES PASS` (registry 1.2, TIR schema
  and canonical form 0.0.9).

## Replay

```
python3 tests/effects/run_effects_suite.py
```

## Result

```
ALL 28 CASES PASS
```

Two consecutive runs ended with `ALL 28 CASES PASS`, exit code 0. Each
fixture runs `themis-check` twice and lowered fixtures run `themis-lower
--json` twice; stdout, stderr and exit codes were identical between runs.

| Group | Cases | Pass | Fail |
|---|---:|---:|---:|
| positive | 11 | 11 | 0 |
| negative | 17 | 17 | 0 |
| gap_witness | 0 | 0 | 0 |
| total | 28 | 28 | 0 |

Every expected and emitted code is in the registry with matching category and
severity; every check document carries the registry schema version; every
lowered document was validated by `tir-check --document`.

## WP-08 exit criteria map

| Exit criterion | Fixtures |
|---|---|
| Callee effect outside the caller's declared effect set is rejected | negative/n01_effect_outside_set, n02_effect_outside_set_nested, n03_effect_outside_set_dispatch, n04_effect_outside_set_different_class (EFX-OUTSIDE-SET) |
| Access without the required capability on the call path is rejected | negative/n05_capability_absent_on_call_path, n06_callee_missing_capability_signature, n13_capability_forge_no_grant, n14_grant_outside_boundary (CAP-ABSENT, CAP-UNTRACEABLE-PARENT) |
| Attenuation widens rights is rejected | negative/n07_capability_rights_widen (CAP-RIGHTS-WIDEN) |
| Static capability right required by a grant parameter is absent | negative/n17_capability_right_absent (CAP-RIGHT-ABSENT: read-only attenuated binding calls a `requires write` operation); accepted boundary-right case positive/e11_capability_requires_satisfied |
| Derived non-attenuable class rejected | negative/n08_capability_derived_non_attenuable (CAP-DERIVED-NON-ATTENUABLE) |
| Use after lexical revocation rejected | negative/n09_capability_use_after_revoke_scope (CAP-SCOPE-ESCAPE) |
| Linear capability consumed once | negative/n10_capability_double_use, n11_capability_copy_without_move, n12_capability_leak_unconsumed |
| Boundary grant with audit marker for non-attenuable class | negative/n15_non_attenuable_missing_audit (SYN-MISSING-AUDIT-MARKER); positive/e03_capability_grant_boundary (lowered capability_grant boundary main) |
| TIR records effect sets | positive/e01_subset_call (`function_effects` inner logging, outer logging+clock), positive/e08_absent_vs_incomplete_markers, and the lowered fixtures in tests/ownership/concurrency |
| TIR records capability coverage markers distinguishing absent from incomplete | positive/e02_effect_none_empty and e08 show function coverage `absent`; e01/e03/e04/e05/e06/e07 show `present` and `obligations: proven`; every lowered region carries `incomplete` (e08 asserts both markers in one document) |
| Derivation record, rights subset, parent link, root grant | positive/e03_capability_grant_boundary (`capability_grants`), positive/e04/e05/e06 (`capability_derives`: capability, parent, rights) |
| A failed static capability check is never downgraded to a runtime check | negative/n16_static_capability_not_downgraded: check exits 1 with CAP-ABSENT and its output contains neither `rc.` nor `runtime_check` |
| Partial analysis marker in TIR JSON | positive/e09_partial_marker_incomplete_markers: lowered low_level function `raw` carries `{effects, capabilities, regions}` all `incomplete`, dispatch function `call_dispatch` carries `effects` and `capabilities` `incomplete`, and the normal function `target` stays `absent` (former gap witness gap_witness/e09_partial_marker_unreachable, resolved in TIR 0.0.7) |

## TIR inspection notes

- `themis-lower --json` emits `functions[].effects` in declared order and
  `functions[].coverage = {effects, capabilities, regions}` plus optional
  `obligations`. `effects`, `capabilities` and `regions` are from `{absent,
  present, incomplete}`; `obligations` is from `{proven, absent, partial}`
  (TIR schema 0.0.7 section 1.8).
- Lowered regions always carry `{effects: incomplete, capabilities: incomplete}`;
  `e08_absent_vs_incomplete_markers` checks both the function `absent` markers
  and the region `incomplete` markers in the same lowered document.
- `e09_partial_marker_incomplete_markers` checks the function-level
  `incomplete` markers: all three markers on a `low_level` function, `effects`
  and `capabilities` on a `dispatch` function, and `absent` on a plain
  function in the same document.
- Lowered fixtures carry the DB-0.1 mandatory runtime checks introduced by
  7c3a0a7: one `resource_quota` call-depth check per non-low_level function and
  one `overflow` check per i64 add/sub/mul binop (`e09` carries 1 overflow + 2
  resource_quota; the other lowered positives carry only the per-function depth
  checks), asserted by `mandatory_runtime_checks` in each positive
  expected.json.

## Gap witness status after TIR 0.0.7

| Witness | Before | Status at this revision |
|---|---|---|
| Function-level partial/incomplete coverage marker unreachable from the CLI | gap (`gap_witness/e09_partial_marker_unreachable`, lowering rejected indirect calls and dropped `low_level` blocks; schema side was spec fixture TIR-43) | resolved: `low_level` and `dispatch` functions stay in `module.functions` and carry `incomplete` markers; converted to positive case `positive/e09_partial_marker_incomplete_markers` |
| Low-level function bodies omitted from TIR silently | gap (only normal functions kept; a `low_level`-only module failed lowering) | resolved: `low_level` functions stay in `module.functions` with the `low_level` marker; covered by `positive/e09_partial_marker_incomplete_markers` |
| Call through a function value (fn pointer parameter) | rejected by lowering | remaining limitation, not a TIR 0.0.7 coverage gap: TIR has no instruction for a fn-value indirect call. Kept as `gap_witness/e09_fn_value_indirect_call_lower_reject` (lower rc=2, message `indirect call through a function value`); the partial coverage marker gap itself is closed above |
| Legacy effect keywords | `io`, `state`, `heap` were accepted by the parser before F13 | resolved by F13: parser rejects them with `SYN-UNKNOWN-EFFECT`; the closed effect set is the only accepted spelling |

Every tracked file in this suite is ASCII and free of repository-internal
markers.
