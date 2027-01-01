# tests/runtime-resources

Conformance suite for the application runtime resource manager:
`themis-run` (package `themis-runner`) and its policy, detection, environment
contract, configuration, run record, watchdog and signal handling.

- `run_runtime_resources_suite.py` builds the release `themis-run` and
  `themis-run-probe` binaries and runs the checks in `FEATURE-MAP.md` against
  the probe fixture.
- `FEATURE-MAP.md` maps the owner requirement and
  [`docs/design/runtime-resource-manager.md`](../../docs/design/runtime-resource-manager.md)
  sections to checks now and to planned native host-runtime cases (R1) after
  the host-runtime memory-quota change lands.
- `RESULTS.md` / `RESULTS.json` record the run
  (`python3 tests/runtime-resources/run_runtime_resources_suite.py --write-results`).

The Rust unit and black-box tests of the wrapper are run separately:
`cargo test -p themis-runner`.

The native memory-quota evidence (explicit `STD-E-MEM-01/03/04`, arena and
host-buffer credits, implicit fail-fast exit 70) is not claimed by this record;
it requires the host-runtime change described in the design.
