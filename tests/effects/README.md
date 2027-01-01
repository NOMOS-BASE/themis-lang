# tests/effects -- effects, capabilities and authority conformance suite

Conformance suite for WP-08 (GATE-04, LDS 8.1 explicit effects, LDS 8.2
capabilities, DR-LDS-O13). Every fixture lives in
`tests/effects/<group>/<name>/` with `main.themis` and `expected.json`.

## Layout

- `positive/` -- accepted programs: call-site effect inclusion, empty effect
  set, boundary capability grant, attenuation with subset and full rights,
  inferred attenuation type, capability move, and TIR coverage markers
  (absent vs incomplete, effect sets, derivation records).
- `negative/` -- rejected programs: callee effect outside the caller set
  (call, nested call, dispatch, wrong class), capability absent on the call
  path, callee signature missing its capability parameter, rights widening,
  derived non-attenuable capability, use after lexical revocation, linear
  capability double use/copy/leak, forged capability, grant outside a declared
  boundary, missing audit marker, and the static-capability no-downgrade
  witness.
- `gap_witness/` -- lowering witness for a recorded compiler gap (empty since WP-27: the last witness, e09 function-value indirect-call lowering, is closed by TIR 0.0.9 and now runs as positive/e10_function_value_indirect_call).

## expected.json

Same schema as `tests/ownership/README.md`: `ok`, `codes`, optional `lower`
(`ok` or `reject`), optional `tir` assertions and optional `lower_contains` /
`lower_rc` for rejection witnesses. `forbid_substring` asserts that the check
output contains no named substring (used by the static-capability witness to
prove no runtime check id is produced).

## Replay

```
python3 tests/effects/run_effects_suite.py
```

Runs from any working directory, builds the release binaries it needs,
runs each tool twice for determinism, and prints a group table plus
`ALL <N> CASES PASS`. Exits 1 on any failure. ASCII and standard library only.
