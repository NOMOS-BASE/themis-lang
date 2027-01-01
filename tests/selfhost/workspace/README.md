# Selfhost workspace bridge fixture

This fixture is the stage-5 bridge for multi-file selfhost compilation:

1. Stage0 `themis-build --workspace` resolves the manifest/import graph, enforces
   visibility and merges the reachable modules into one canonical synthetic module
   (`--emit-merged-source`).
2. The selfhost compiler (stage1, then stage2) compiles that merged single module
   and emits TIR; the runner checks TIR validity, native build/run exit 42 and
   stage1==stage2 TIR identity.

It is **not** language-level selfhost import support: the selfhost parser does not
consume `import`, qualified names or interface records. Stage0 remains the module
resolver; the merged source is the contract until the per-module interface driver
and selfhost import/qualified-name support land.

Run from the repository root:

```sh
python3 tests/selfhost/run_workspace_suite.py
```

The runner builds stage1 and stage2 from the current generated aggregate, uses
the same launcher resource flags as the main selfhost runners (`--jobs`,
`--memory-limit`), and writes deterministic `RESULTS.json` / `RESULTS.md` here.
