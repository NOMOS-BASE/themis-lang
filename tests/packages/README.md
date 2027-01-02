# Package manifest, resolver, store and provenance conformance suite (WP-20)

Tracked conformance suite for the package tool `themis-pkg`, the record
formats of `spec/packaging/themis-package-manifest.md` (THEMIS-PKG-001,
artifact version 0.2.1; manifest record schema 1.0 and 1.1; module table
`themis.package_module_table.v1`; build record `themis.package_build_record.v1`),
package-aware workspace builds through
`themis-build --workspace` using the verified module table and
`themis.build_plan.v2`, and the opt-in `themis.package_build_record.v1`
build-record sidecar.

The suite drives the released `themis-pkg` binary over tracked package
fixtures, checks lock determinism, MVS selection, hard errors, yank handling,
store immutability, build provenance, reproducibility and the
`themis.package_module_table.v1` module table, drives the released
`themis-build` binary for end-to-end multi-package builds (store and
`local_path`, `--separate` and merged default, plan v2, build record and
failure modes), drives `themis-pkg verify-build-record` as the consumer-side
verifier for records/plans/TIR/objects/artifacts,
and cross-checks the seed records under `spec/packaging/example-package/`,
`spec/packaging/example-evidence/`, `spec/packaging/example-module-package/`
and `spec/packaging/example-module-evidence/`. It also runs
`spec/packaging/check-package.py`. It never modifies compiler sources, specs
or recorded evidence.

## Layout

```
tests/packages/run_packages_suite.py          runner (python3 stdlib)
tests/packages/fixtures/packages/<name>/      package fixtures with manifests
tests/packages/fixtures/modules/<root>/       module-aware root fixtures (schema 1.1)
tests/packages/fixtures/root/src/main.ans     root package content template
tests/packages/RESULTS.md                     recorded run results
tests/packages/FEATURE-MAP.md                 requirement to case map
```

The fixture packages cover library versions `lib_c` 1.0.0, 1.1.0, 1.2.0,
1.4.0, 0.2.5, 0.3.0 plus an alternate content for 1.0.0, and intermediate
packages (`pkg_x`, `pkg_y`, `pkg_z`, `pkg_w1`, `pkg_w2`, `pkg_e1`, `pkg_e2`,
`pkg_amb`, `pkg_0x`, `pkg_0x2`) whose dependency entries reference store
locators. The runner populates a temporary content-addressed store from these
fixtures and generates root manifests per scenario from the root content
template; manifest body hashes and package content hashes are recomputed in
Python independently of the tool.

The module fixtures add schema 1.1 packages `mod_core` 1.0.0, `mod_lib`
1.0.0/1.2.0/1.4.0, `mod_alpha` 1.0.0 and `mod_dup` 1.0.0, each with a sorted
`modules` list, plus root fixtures under `fixtures/modules/`:
`single` (two modules and one unlisted source), `mvs_root` (MVS over
`mod_alpha` and `mod_lib`, selecting `mod_lib` 1.2.0 and transitive
`mod_core` 1.0.0) and `local_root` (a `local_path` development root). The
runner also generates temporary schema 1.1 and schema 1.0 roots for the
negative, data-only and stale-lock cases.

The published seed records under `spec/packaging/` are covered by the same
runner: `example-module-package/` is a schema 1.1 package (`demo_mod_app`
0.1.0, modules `demo_mod.alpha` and `demo_mod.main`, one unlisted source) with
its canonical empty-pin release lock,
`example-module-evidence/module-table.json` is the canonical module table and
`example-module-evidence/build-record.json` is the illustrative build-record
seed bound to that table's root, lock and table hashes.
`pkg_spec_module_seed_records` regenerates the lock and table with the current
`themis-pkg` binary and requires byte equality with the tracked records;
`pkg_spec_packaging_check_tool` runs `spec/packaging/check-package.py` and
requires 12 schema-valid seed records (including the build-record seed) and
68 rejected negative probes.

## Runner

```text
export PATH="$HOME/.cargo/bin:$PATH"
python3 tests/packages/run_packages_suite.py
```

The runner builds `themis-pkg` with `cargo build --release -p themis-pkg` and
`themis-build` with `cargo build --release -p themis-llvm --bin themis-build`,
and works from any working directory. Temporary stores and workspaces live in
a scratch directory removed at exit.

Checks:

- Release resolution over a multi-package graph: exit 0, two runs produce
  byte-identical canonical lock bytes, resolver identity/version/policy and
  tie-break are recorded, pins are exact and sorted, and root/manifest hashes
  bind.
- MVS scenarios: max lower bound wins over newer available versions; smallest
  available at or above the bound is selected; exact requirements pin; distinct
  exact requirements conflict; `^0.2.0` rejects `0.3.0`; ambiguous same
  name/version with different content hash fails.
- Hard errors: content mutation and store-entry mutation fail `verify-lock`
  with `PKG-ERR-HASH-MISMATCH`; local_path drift fails resolve; release profile
  rejects mutable dependencies (`PKG-ERR-MUTABLE-DEP`), a development lock
  (`PKG-ERR-UNPINNED-DEP`), a missing pin (`PKG-ERR-UNPINNED-DEP`) and a stale
  lock (`PKG-ERR-LOCK-STALE`); development profile resolves a local_path pin.
- Yank handling: exact requirement on a yanked version fails for a new
  resolution (`PKG-ERR-YANKED-EXACT`); an existing lock pin warns
  `PKG-WARN-YANKED-PIN` and still resolves; resolve with an existing lock keeps
  the pin with `yank_status: yanked`; a caret requirement skips the yanked
  version for the next available one.
- Store: entry path `<algorithm>/<first-two>/<digest>`, canonical
  `manifest.json`, `content/` copy, identical re-add is a no-op, overwrite
  attempt is rejected (`PKG-ERR-STORE-IMMUTABLE`).
- Provenance: closed record with builder, recipe, pinned toolchain
  (`llvm_pin` 21.0.0, `clang-2100.5.3.3`, seed compiler with minimum), host,
  target, input/output bindings, fixed `source_date_epoch`, null `recorded_at`,
  reproducible true, null attestation, byte-identical across runs; every hash
  is the three-member digest record and a bare digest is rejected in manifests
  and locks.
- Reproducibility: `repro` returns `identical` with equal content hashes on
  both builds, report fields bind manifest and lock hashes, fixed
  `source_date_epoch`, deterministic report bytes; seed evidence records from
  `spec/packaging/example-evidence/` and `example-package/` are cross-checked,
  including the recomputed seed content hash.
- Module table: `module-table --json` emits the canonical
  `themis.package_module_table.v1` record. Cases check the schema, sorted
  module IDs, unlisted-file exclusion, root and lock bindings, `table_hash`
  recomputation and portability across checkout roots, two-run byte identity,
  MVS-selected package versions, a data-only dependency with `modules: []`,
  `local_path` development resolution and store resolution, and the
  `--out`/human-readable projections.
- Module hard errors: duplicate module IDs across packages
  (`PKG-ERR-MODULE-DUPLICATE`), parent and absolute module paths
  (`PKG-ERR-PATH-ABSOLUTE`), missing module file and missing `modules` listing
  (`PKG-ERR-MODULE-MISSING`), schema 1.0 manifests not module-aware, store
  module content tamper and missing store entry (`PKG-ERR-HASH-MISMATCH`),
  local module drift (`PKG-ERR-HASH-MISMATCH`), missing local package
  (`PKG-ERR-PACKAGE-MISSING`) and a stale lock (`PKG-ERR-LOCK-STALE`).
- Package-aware build driver: a store-backed multi-package workspace
  (`mod_lib` 1.2.0 plus transitive `mod_core` 1.0.0) builds and runs via
  `--separate` with exit 17 and emits canonical `themis.build_plan.v2`; the
  plan is checked for the root manifest/content hashes, lock hash, module-table
  hash, package records (root `local_path` `.`, store packages with content
  hashes and locators), per-module package bindings, computed interface hashes,
  direct-import bindings and absence of absolute paths. A `local_path`
  development workspace builds and runs via both `--separate` and the merged
  default with a transitive store pin, and plain `--check` succeeds. Repeated
  builds and builds from copied workspaces/stores produce byte-identical plans,
  executables and objects. Driver-level failures assert exit 1 and stderr:
  module header ID mismatch (`MOD-ERR-ID-MISMATCH` with `<package>:<path>`
  display), missing lock (`MOD-ERR-MANIFEST` with `themis-pkg resolve`
  guidance), duplicate module ID (`PKG-ERR-MODULE-DUPLICATE`), missing module
  file (`PKG-ERR-MODULE-MISSING`), stale lock (`PKG-ERR-LOCK-STALE`), tampered
  store and local drift (`PKG-ERR-HASH-MISMATCH`), and missing local package
  (`PKG-ERR-PACKAGE-MISSING`). These cases use the module package fixtures
  above; `pkg_build_local_path_separate_merged` stages a development root
  dynamically.
- Published seed records: the generated schema 1.1 seed lock bytes and
  canonical module table bytes equal the tracked files under
  `spec/packaging/example-module-package/` and
  `spec/packaging/example-module-evidence/`; the table root, lock, content and
  `table_hash` bindings are recomputed independently in Python; unlisted
  `src/unlisted.themis` is not a module; `check-package.py` validates the
  schema 1.0 and 1.1 seed records, the module table and the build-record seed
  (root/lock/module-table bindings, `record_hash`, mode/artifact shape),
  rejects its negative probes and checks that the Markdown header and JSON
  Schema title/description name THEMIS-PKG-001 artifact version 0.2.1 while
  the record schemas remain manifest 1.0/1.1, module table
  `themis.package_module_table.v1` and build record
  `themis.package_build_record.v1`.
- Package build record: `--emit-build-record <file>` (alone or with
  `--emit-build-plan-json`) writes canonical `themis.package_build_record.v1`
  bytes without a trailing newline. Cases check the record against an
  independent `themis-pkg module-table` run and the emitted plan: root
  manifest/content, lock, module-table and plan hashes, build profile/mode,
  entry/link order, compiler/ABI/TIR identity, per-module package/table
  bindings and interface hashes, per-module TIR/object hashes for `--separate`
  or the merged TIR hash for the default build, and the executable/object
  hash. The store and `local_path` records, plan and artifacts are
  byte-identical across copied checkout/store roots and repeated builds; the
  plan and executable bytes are unchanged by adding `--emit-build-record`.
  Tampering with or removing the recorded executable or a per-module object is
  detected by recomputing their SHA-256 against the record; `--check`,
  prototype/scan workspaces and single-file builds reject
  `--emit-build-record` with exit 2 and no record.
- Consumer-side build-record verification: `themis-pkg verify-build-record`
  is exercised against store and `local_path` builds in both `--separate` and
  merged modes. Positive cases pass the artifact, module objects, plan and
  module/merged TIR evidence; the verifier recomputes `record_hash`, the root
  manifest/lock/module-table hashes, the module graph/interface hashes, the
  canonical `themis.build_plan.v2` bytes, per-module or merged TIR hashes and
  the artifact/object hashes. Tamper cases cover an appended artifact byte,
  tampered or missing module objects, tampered or missing module TIR,
  tampered merged TIR, tampered plan, record-hash tamper, non-canonical or invalid records,
  recomputed-hash tamper of every binding, wrong manifest/lock/store content,
  missing evidence and mode-mismatched evidence; a two-build case requires
  identical record/plan/executable/object/TIR bytes and verifies both builds.

See `RESULTS.md` for the recorded run and `FEATURE-MAP.md` for the mapping.
