# tests/effects -- run results

## Source state

- Base revision: `a2edf6df5daf3c5233b44fdda0dd0830f57a228e`, with only
  `tests/effects/**` added.
- Binaries: `themis-check`, `themis-lower`, `tir-check` (release, built by the
  runner).
- Registry schema `1.2` from `spec/diagnostics/registry.json`; TIR schema and
  canonical form `0.0.6` from `spec/tir/themis-tir-schema.md`.
- Date: 2026-12-31 (Asia/Ho_Chi_Minh).

## Replay

```
python3 tests/effects/run_effects_suite.py
```

## Result

```
ALL 25 CASES PASS
```

Two consecutive runs ended with `ALL 25 CASES PASS`, exit code 0. Each
fixture runs `themis-check` twice and lowered fixtures run `themis-lower
--json` twice; stdout, stderr and exit codes were identical between runs.

| Group | Cases | Pass | Fail |
|---|---:|---:|---:|
| positive | 8 | 8 | 0 |
| negative | 16 | 16 | 0 |
| gap_witness | 1 | 1 | 0 |
| total | 25 | 25 | 0 |

Every expected and emitted code is in the registry with matching category and
severity; every check document carries the registry schema version; every
lowered document was validated by `tir-check --document`.

## WP-08 exit criteria map

| Exit criterion | Fixtures |
|---|---|
| Callee effect outside the caller's declared effect set is rejected | negative/n01_effect_outside_set, n02_effect_outside_set_nested, n03_effect_outside_set_dispatch, n04_effect_outside_set_different_class (EFX-OUTSIDE-SET) |
| Access without the required capability on the call path is rejected | negative/n05_capability_absent_on_call_path, n06_callee_missing_capability_signature, n13_capability_forge_no_grant, n14_grant_outside_boundary (CAP-ABSENT, CAP-UNTRACEABLE-PARENT) |
| Attenuation widens rights is rejected | negative/n07_capability_rights_widen (CAP-RIGHTS-WIDEN) |
| Derived non-attenuable class rejected | negative/n08_capability_derived_non_attenuable (CAP-DERIVED-NON-ATTENUABLE) |
| Use after lexical revocation rejected | negative/n09_capability_use_after_revoke_scope (CAP-SCOPE-ESCAPE) |
| Linear capability consumed once | negative/n10_capability_double_use, n11_capability_copy_without_move, n12_capability_leak_unconsumed |
| Boundary grant with audit marker for non-attenuable class | negative/n15_non_attenuable_missing_audit (SYN-MISSING-AUDIT-MARKER); positive/e03_capability_grant_boundary (lowered capability_grant boundary main) |
| TIR records effect sets | positive/e01_subset_call (`function_effects` inner logging, outer logging+clock), positive/e08_absent_vs_incomplete_markers, and the lowered fixtures in tests/ownership/concurrency |
| TIR records capability coverage markers distinguishing absent from incomplete | positive/e02_effect_none_empty and e08 show function coverage `absent`; e01/e03/e04/e05/e06/e07 show `present` and `obligations: proven`; every lowered region carries `incomplete` (e08 asserts both markers in one document) |
| Derivation record, rights subset, parent link, root grant | positive/e03_capability_grant_boundary (`capability_grants`), positive/e04/e05/e06 (`capability_derives`: capability, parent, rights) |
| A failed static capability check is never downgraded to a runtime check | negative/n16_static_capability_not_downgraded: check exits 1 with CAP-ABSENT and its output contains neither `rc.` nor `runtime_check` |
| Partial analysis marker in TIR JSON | gap_witness/e09_partial_marker_unreachable: see gaps below |

## TIR inspection notes

- `themis-lower --json` emits `functions[].effects` in declared order and
  `functions[].coverage = {effects, capabilities, obligations}`. `effects` and
  `capabilities` are from `{absent, present, incomplete}`; `obligations` is
  from `{proven, absent, partial}` (TIR schema 0.0.6 section 1.8).
- Lowered regions always carry `{effects: incomplete, capabilities: incomplete}`;
  `e08_absent_vs_incomplete_markers` checks both the function `absent` markers
  and the region `incomplete` markers in the same lowered document.
- No lowered fixture produced a `runtime_checks` entry, which is expected:
  static effect and capability checks are not runtime checks.

## Gaps found while building this suite

- **Function-level partial/incomplete capability marker is unreachable from
  the CLI.** The typed model sets `capabilities=incomplete` and
  `obligations=partial` only when the function is inside a `low_level` block
  (`compiler/crates/typeck/src/capability.rs:574,1354`) or contains an
  indirect call (`capability.rs:1354`). Typed lowering skips `low_level` blocks
  (`compiler/crates/typeck/src/typed.rs:937-941`,
  `compiler/crates/tir-lower/src/lower.rs:59-64`) and rejects indirect calls
  (`compiler/crates/tir-lower/src/lower.rs:2028`). So `themis-lower --json`
  can only emit `absent`/`present`/`proven` on functions. This is witnessed by
  `gap_witness/e09_partial_marker_unreachable`, and the schema side is covered
  by the spec fixture TIR-43.
- **Low-level function bodies are omitted from TIR silently.** A module with
  a normal function plus a `low_level` function keeps only the normal function
  in `module.functions` (`lower.rs:59-64` drops the whole block); a module
  whose only functions are inside a `low_level` block fails lowering with
  `TIR schema requires at least one function in module.functions`
  (`lower.rs:978`). This is a lowerer gap reported in the suite comment
  thread.
- **Legacy effect keywords.** `io`, `state`, `heap` are accepted by the
  parser (`compiler/crates/parser/src/parser.rs:48,938`) but are not in the
  closed TIR effect set (`compiler/crates/tir/src/validate.rs:132-143`), so
  accepted checked programs using them cannot lower. This suite uses only
  the closed keywords.

Every tracked file in this suite is ASCII and free of repository-internal
markers.
