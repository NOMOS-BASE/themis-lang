# Preservation and TCB conformance suite (WP-13)

Tracked conformance suite for the critical TIR pass preservation evidence, the
per-profile TCB manifests and the tir-opt preservation contract defined by
`spec/preservation/themis-preservation-and-tcb.md` (THEMIS-PRES-001) and the
artifacts recorded under `docs/design/`.

The suite drives the released `tir-opt` binary and validates the tracked
records with a standard-library checker that mirrors the closed-world schema
rules of `spec/preservation/themis-preservation-and-tcb.schema.json`. It never
modifies compiler sources, specs or recorded evidence.

## Layout

```
tests/preservation/run_preservation_suite.py   runner (python3 stdlib)
tests/preservation/RESULTS.md                  recorded run results
tests/preservation/FEATURE-MAP.md              requirement to case map
tests/preservation/cases/negative-preserve-check-removal/  negative preservation fixtures
```

## Runner

```text
export PATH="$HOME/.cargo/bin:$PATH"
python3 tests/preservation/run_preservation_suite.py
```

The runner builds `tir-opt` with `cargo build --release -p themis-tir-opt` and
works from any working directory (all repository paths derive from the runner
file location). Temporary reports go into a scratch directory removed at exit.

Checks:

- `tir-opt --diff-corpus spec/tir/fixtures`: exit 0, cases 49, defect_count 0,
  unsupported_count 44, result `no_disagreement`; two runs produce a
  deterministic report apart from `duration_ms`; the report matches the
  recorded `docs/design/preservation-report-tir-opt-corpus.json` apart from
  `duration_ms`; the closed run-record shape of section 4.3 is valid.
- `tir-opt --fuzz --cases 2000 --seed 1`: exit 0, cases 2000, defect_count 0,
  seeds `[1]`, deterministic generator identity; two runs are identical apart
  from `duration_ms`; the report matches the recorded
  `docs/design/preservation-report-tir-opt-fuzz-2000-s1.json` apart from
  `duration_ms`.
- `--inject-mismatch` on the corpus and on a bounded fuzz run: the harness
  reports a non-zero defect count, result `disagreement` and exit code 1.
- The three TCB manifests under `docs/design/` (`development`, `staging`,
  `production`): closed fields, enums, profile rules, content-hash recompute,
  base members, `TCB-TIR-OPT` validated with evidence references, LLVM
  lowering/passes/toolchain membership per profile, six assumption record
  classes with the pinned LLVM 21.0.0 and other pins, profile delta partition,
  production acceptance package and independent reviewer. The LLVM entries
  `TCB-LLVM-LOWER` and `TCB-LLVM-PASSES` must record a real version (`0.0.1`,
  never `unimplemented`/`pending`), coverage `uncovered`, a non-null
  `content_hash` (`source-files-sorted`, `sha-256`) whose digest recomputes
  to the `compiler/crates/llvm/src/**/*.rs` source snapshot, and the profile
  state (`development_only` for development, `explicitly_accepted` for
  staging/production).
- `docs/design/preservation-report-tir-opt-contract.json`: closed contract
  fields, mechanisms, evidence fields, digest-record shape, and binding of the
  evidence digest to the recorded corpus report and of the TCB justification
  to the corpus and fuzz reports.
- Negative preservation `pres_negative_preserve_check_removal`: fixture
  `cases/negative-preserve-check-removal/TIR-90-check-control.json` carries a
  mandatory `overflow` runtime check (`rc.f0.b0.0`, `trap`) inside DB-0.1.
  Control: `tir-opt --diff-corpus` over that fixture exits 0 with
  `defect_count=0` and `result=no_disagreement`, and the real optimized output
  keeps the check. Mutant A (`TIR-91-check-removed.json`) removes the check
  record and its function reference, stays schema-valid (`tir-opt <file>` exits
  0), and the suite differential oracle reports the defect
  `PRES-DEFECT-MANDATORY-CHECK-REMOVED rc.f0.b0.0`. Mutant B
  (`TIR-92-check-dangling.json`) removes the record while the function
  reference survives; the released differential harness exits 1 with
  `defect_count=1`, `result=disagreement` and the diagnostic `unresolved
  runtime check rc.f0.b0.0`.
- Negative probes: the local validators reject a planned production entry, an
  explicitly accepted staging entry without independent approval, an assumption
  record without review trigger or expiry, validated coverage without
  validated acceptance, an unknown field, a manifest hash mismatch and six
  invalid contract shapes.

See `RESULTS.md` for the recorded run and `FEATURE-MAP.md` for the mapping.
