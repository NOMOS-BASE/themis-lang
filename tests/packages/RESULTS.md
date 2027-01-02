# Packages conformance results

## Recorded run

- Date: 2027-01-02 (Asia/Ho_Chi_Minh)
- Command (from the repository root):
  `export PATH="$HOME/.cargo/bin:$PATH"; python3 tests/packages/run_packages_suite.py`
- Cases: 81, all pass (`ALL 81 PACKAGE CASES PASS`, exit 0)
- Repeat run: same 81 pass results.

## Group summary

| Group | Cases | Pass | Fail |
|---|---|---|---|
| resolve and lock record | 6 | 6 | 0 |
| MVS selection and conflicts | 7 | 7 | 0 |
| verify-lock and hard errors | 9 | 9 | 0 |
| yank handling | 4 | 4 | 0 |
| content-addressed store | 3 | 3 | 0 |
| build provenance | 4 | 4 | 0 |
| bare digest rejection | 2 | 2 | 0 |
| reproducibility | 3 | 3 | 0 |
| seed evidence records | 3 | 3 | 0 |
| module manifest and table | 13 | 13 | 0 |
| published module seed records and check tool | 2 | 2 | 0 |
| package-aware build driver | 10 | 10 | 0 |
| package build record | 7 | 7 | 0 |
| package build record verification | 8 | 8 | 0 |
| total | 81 | 81 | 0 |

## Case results

| Case | Result | Evidence |
|---|---|---|
| `pkg_resolve_release_exit0` | PASS | release resolve exit 0, 4 pins |
| `pkg_resolve_twice_byte_identical` | PASS | lock sha256 a7c2526a4d7fa1e32fcb226c777ad1ed916d47f777b0b5a742cf840ada0a22dd both runs |
| `pkg_lock_resolver_echo` | PASS | identity themis-pkg-resolver, version 0.1.0, policy mvs, fixed tie_break |
| `pkg_lock_canonical_bytes` | PASS | lock bytes equal compact sorted JSON |
| `pkg_lock_root_binding` | PASS | root manifest hash recomputed from manifest body |
| `pkg_lock_pins_shape_sorted` | PASS | 4 pins exact, sorted, store-keyed |
| `pkg_mvs_max_lower_bound_pick` | PASS | lib_c 1.2.0 selected from 1.0.0/1.2.0/1.4.0 |
| `pkg_mvs_smallest_available` | PASS | lib_c 1.0.0 selected from 1.0.0/1.1.0 |
| `pkg_mvs_exact_requirement` | PASS | =1.2.0 pinned 1.2.0 |
| `pkg_mvs_exact_conflict` | PASS | PKG-ERR-MVS-CONFLICT |
| `pkg_mvs_caret_zero_major` | PASS | ^0.2.0 selected 0.2.5, rejected 0.3.0 |
| `pkg_mvs_caret_zero_major_conflict` | PASS | only 0.3.0 available -> PKG-ERR-MVS-CONFLICT |
| `pkg_mvs_ambiguous_source` | PASS | PKG-ERR-AMBIGUOUS-SOURCE |
| `pkg_verify_lock_release_ok` | PASS | verify-lock OK (4 pins, release) |
| `pkg_verify_lock_content_hash_mismatch` | PASS | PKG-ERR-HASH-MISMATCH |
| `pkg_verify_lock_store_entry_mismatch` | PASS | PKG-ERR-HASH-MISMATCH |
| `pkg_resolve_local_path_hash_mismatch` | PASS | PKG-ERR-HASH-MISMATCH |
| `pkg_release_mutable_dep_fail` | PASS | PKG-ERR-MUTABLE-DEP |
| `pkg_development_local_path_resolve` | PASS | development resolves local_path pin lib_c 1.0.0 |
| `pkg_release_lock_development_profile_fail` | PASS | PKG-ERR-UNPINNED-DEP |
| `pkg_release_unpinned_dep_fail` | PASS | PKG-ERR-UNPINNED-DEP |
| `pkg_lock_stale_fail` | PASS | PKG-ERR-LOCK-STALE |
| `pkg_yanked_exact_new_resolve_fail` | PASS | PKG-ERR-YANKED-EXACT |
| `pkg_yanked_pin_verify_lock_warning` | PASS | PKG-WARN-YANKED-PIN, exit 0 |
| `pkg_yanked_pin_resolve_existing_warning` | PASS | PKG-WARN-YANKED-PIN, pin yank_status yanked, exit 0 |
| `pkg_yanked_caret_hides_version` | PASS | caret skipped 1.2.0 yanked, selected 1.4.0 current |
| `pkg_store_entry_layout` | PASS | sha-256/be/bec1feb6... entry with canonical manifest and content |
| `pkg_store_add_idempotent` | PASS | unchanged no-op |
| `pkg_store_overwrite_rejected` | PASS | PKG-ERR-STORE-IMMUTABLE |
| `pkg_provenance_fields_required` | PASS | builder, recipe, clang 21.0.0, seed 1.101.0, inputs/outputs, epoch 1700000000 |
| `pkg_provenance_bindings` | PASS | manifest/lock/artifact/output bindings |
| `pkg_provenance_deterministic` | PASS | sha256 fe2f4077b618f7f1787f1379373c68cc0d77f6e433563c1527e0f38fef97e93d both runs |
| `pkg_provenance_digest_record_shape` | PASS | 3-member digest records, no bare strings |
| `pkg_bare_digest_manifest_rejected` | PASS | PKG-ERR-BARE-DIGEST |
| `pkg_bare_digest_lock_rejected` | PASS | PKG-ERR-BARE-DIGEST |
| `pkg_repro_identical_equal_hash` | PASS | two builds content hash b84f429f2d402fadef1bf63801b10898b9f774ffce3ca0c2f08536f49eb10dc8 |
| `pkg_repro_report_fields` | PASS | report fields bound to manifest and lock hashes, epoch 1700000000 |
| `pkg_repro_deterministic` | PASS | sha256 ee0fb76c942824aaf9378e3850a0fd90a46211d7688beb09fa5f807b0d603a8e both runs |
| `pkg_example_evidence_repro_report` | PASS | seed report identical, equal content hashes |
| `pkg_example_package_lock_canonical` | PASS | seed lock canonical, resolver echo, root binding |
| `pkg_example_package_content_hash` | PASS | seed content hash 2275ed63ab71e9cfb0bcf9860b900674dc9eabd2e5bf636101ff66d03a00b0eb |
| `pkg_module_single_table` | PASS | single package modules app.alpha,app.main; table_hash e81262318b5e5472 |
| `pkg_module_table_deterministic_portable` | PASS | two-run bytes identical; table_hash e81262318b5e5472 portable across roots |
| `pkg_module_mvs_selection` | PASS | pins mod_alpha 1.0.0, mod_core 1.0.0, mod_lib 1.2.0 -> modules mvs.app,mvs.util,pkg.mod.alpha,pkg.mod.core,pkg.mod.lib |
| `pkg_module_duplicate_id_fail` | PASS | duplicate pkg.mod.core across mod_core and mod_dup -> PKG-ERR-MODULE-DUPLICATE |
| `pkg_module_invalid_path_fail` | PASS | `../escape.themis` and `/tmp/escape.themis` -> PKG-ERR-PATH-ABSOLUTE |
| `pkg_module_missing_file_fail` | PASS | listed absent src/missing.themis -> PKG-ERR-MODULE-MISSING |
| `pkg_module_missing_listing_fail` | PASS | schema 1.1 root without modules -> PKG-ERR-MODULE-MISSING |
| `pkg_module_schema_1_0_not_module_aware` | PASS | schema 1.0 root resolves; module-table -> PKG-ERR-MODULE-MISSING |
| `pkg_module_data_only_dependency` | PASS | data_only with modules: [] accepted; table lists only dataonly.app |
| `pkg_module_store_content_verified` | PASS | tampered mod_lib 1.2.0 content and missing mod_core store entry -> PKG-ERR-HASH-MISMATCH |
| `pkg_module_local_path_development` | PASS | dev.app+pkg.mod.core+pkg.mod.lib; local drift -> PKG-ERR-HASH-MISMATCH; missing local_lib -> PKG-ERR-PACKAGE-MISSING |
| `pkg_module_stale_lock_fail` | PASS | manifest changed without lock regeneration -> PKG-ERR-LOCK-STALE |
| `pkg_module_cli_out_and_human` | PASS | --out canonical bytes without newline; stdout JSON equals file; human projection includes table_hash |
| `pkg_spec_module_seed_records` | PASS | spec example-module-package lock and example-module-evidence/module-table.json reproduce byte-for-byte; table_hash 1db36022722576b7 |
| `pkg_spec_packaging_check_tool` | PASS | spec/packaging/check-package.py: 12 seed records valid, 68 negative probes rejected |
| `pkg_build_store_separate_plan` | PASS | package separate build exit 17; plan v2 root/lock/table/packages/module bindings; modules pkg.mod.lib,build.app |
| `pkg_build_store_deterministic_portable` | PASS | plan/executable/object bytes deterministic and portable across checkout and store roots |
| `pkg_build_local_path_separate_merged` | PASS | local_path development package builds via --separate and merged default; check ok; mod_core store pin transitive |
| `pkg_build_header_mismatch_fail` | PASS | module header id mismatch rejected with MOD-ERR-ID-MISMATCH before type checking |
| `pkg_build_missing_lock_fail` | PASS | package workspace without themis.lock.json rejected with MOD-ERR-MANIFEST and resolve guidance |
| `pkg_build_duplicate_module_fail` | PASS | duplicate module ID across packages rejected through module table with PKG-ERR-MODULE-DUPLICATE |
| `pkg_build_missing_module_fail` | PASS | missing listed module file rejected through module table with PKG-ERR-MODULE-MISSING |
| `pkg_build_stale_lock_fail` | PASS | manifest change without lock regeneration rejected with PKG-ERR-LOCK-STALE |
| `pkg_build_store_tamper_fail` | PASS | tampered store package content rejected with PKG-ERR-HASH-MISMATCH before building |
| `pkg_build_local_drift_missing_fail` | PASS | local_path drift and missing package rejected with PKG-ERR-HASH-MISMATCH and PKG-ERR-PACKAGE-MISSING |
| `pkg_build_record_store_separate` | PASS | separate store build record binds root/lock/table/plan, package bindings, TIR/object and executable hashes; plan/exe bytes unchanged |
| `pkg_build_record_store_portable_deterministic` | PASS | build record, plan and artifacts deterministic and byte-identical across roots and repeated builds |
| `pkg_build_record_local_merged` | PASS | merged local_path build record binds root/lock/table/plan, package bindings and merged TIR/executable hashes |
| `pkg_build_record_local_separate_standalone` | PASS | separate local_path build record without --emit-build-plan-json binds the same plan hash and per-module TIR/object hashes |
| `pkg_build_record_tamper_missing_failure` | PASS | record verification rejects tampered executable/object and missing executable/object artifacts |
| `pkg_build_record_rejections` | PASS | --emit-build-record rejected with --check (no artifact), on prototype/scan workspaces and on single-file builds |
| `pkg_build_record_store_merged` | PASS | merged store build record binds store package/tables, root/lock/table/plan, merged TIR and executable hashes |
| `pkg_verify_record_store_separate` | PASS | verify-build-record OK for store separate build (canonical record, plan/TIR/object/executable) |
| `pkg_verify_record_store_merged` | PASS | verify-build-record OK for store merged build (recomputed merged TIR and executable) |
| `pkg_verify_record_local_separate_merged` | PASS | verify-build-record OK for local_path separate and merged builds against root-dir/store |
| `pkg_verify_record_evidence_tamper_fail` | PASS | tampered executable/object/module TIR/merged TIR/plan rejected with PKG-ERR-HASH-MISMATCH; missing artifacts/objects/TIR with PKG-ERR-BUILD-RECORD |
| `pkg_verify_record_binding_tamper_fail` | PASS | record hash/non-canonical/invalid record and recomputed-hash tamper of every binding, module and link tamper rejected |
| `pkg_verify_record_wrong_inputs_fail` | PASS | wrong manifest, wrong lock and tampered store content rejected |
| `pkg_verify_record_missing_evidence_fail` | PASS | missing plan/TIR/record/artifact/--module-objects and mode-mismatched evidence rejected; --record accepted |
| `pkg_verify_record_two_builds_reproducible` | PASS | two builds produce identical record/plan/executable/object/TIR bytes and both verify |

## Numerical notes

- Lock determinism: two resolves over the same graph produce byte-identical
  lines; lock sha256
  `a7c2526a4d7fa1e32fcb226c777ad1ed916d47f777b0b5a742cf840ada0a22dd`.
- Reproducibility content hash on the base release fixture:
  `b84f429f2d402fadef1bf63801b10898b9f774ffce3ca0c2f08536f49eb10dc8`.
- Provenance record sha256
  `fe2f4077b618f7f1787f1379373c68cc0d77f6e433563c1527e0f38fef97e93d`;
  reproducibility report sha256
  `ee0fb76c942824aaf9378e3850a0fd90a46211d7688beb09fa5f807b0d603a8e`.
- Module table on `fixtures/modules/single`: `table_hash`
  `e81262318b5e5472ebc83ed5d505bd11345cf582e2ae4acfd804a7365351f168`;
  the same digest is produced after copying the fixture to a second absolute
  root, while `resolved_path` changes. MVS over `fixtures/modules/mvs_root`
  selects `mod_alpha` 1.0.0, `mod_core` 1.0.0 and `mod_lib` 1.2.0, and the
  module table lists five modules with `pkg.mod.lib` from the 1.2.0 content
  hash `120d4740501379b0cec6141243e159c1b6f7a33a08d1faca6c5dd9f5891c9863`.
- Published schema 1.1 seed `spec/packaging/example-module-package/`:
  content hash
  `18ae8fdf215d15669ef5c6ea15799d7e76b57e00bb8d34753e5e68d5c6915da9`,
  manifest body hash
  `94d35a538926fa022cd963da7ae997a9004c3016d27adacea4168b6b402b7e0d`,
  lock hash
  `c7f439145b4e195505a222eab1a98c6033c0c25f44039a9c1ed2b7d60d9a0f77`
  and module `table_hash`
  `1db36022722576b7811577c98d6fbd3c53f02abdf34ae3828e8b02e7f6b213de`.
  `spec/packaging/check-package.py` reports 12 schema-valid seed records,
  68 rejected negative probes and matching THEMIS-PKG-001 0.2.1 artifact
  metadata in the Markdown header and JSON Schema title/description; record
  schemas remain manifest 1.0/1.1, `themis.package_module_table.v1` and
  `themis.package_build_record.v1`.
- Published module build-record seed
  `spec/packaging/example-module-evidence/build-record.json`: `record_hash`
  `a709c0b2c03d73868b290a26b6f9d6e58cf83d3c5d788f8bf497aef3d62f8ce9`,
  bound to the module-table seed root, lock and table hashes; its plan,
  interface, TIR, object and executable digests are illustrative shape values.
- Package-aware driver run: `pkg_build_store_separate_plan` verifies the canonical
  `themis.build_plan.v2` against an independent `themis-pkg module-table` run
  (root manifest/content hashes, lock hash, `module_table_hash`, package
  records, module package/table bindings and interface/import hashes);
  `pkg_build_store_deterministic_portable` requires byte-identical plan,
  executable and object bytes across a repeated build and across a copied
  workspace and store at different absolute roots. The `local_path`
  development case builds via `--separate` and the merged default, and the
  driver failure cases assert exit 1 with the `MOD-ERR-*`/`PKG-ERR-*` codes
  listed above. The new cases reuse the module package fixtures; no additional
  tracked package fixtures were added.
- Package build record run: the seven `pkg_build_record_*` emission cases cover the
  opt-in `themis.package_build_record.v1` sidecar in separate and merged modes
  for store and `local_path` packages. `pkg_build_record_store_separate`
  requires the plan and executable bytes to be unchanged by
  `--emit-build-record`; `pkg_build_record_store_portable_deterministic`
  requires identical record, plan, executable and object bytes across a copied
  workspace/store and a repeated build; the tamper/missing case verifies
  artifact SHA-256 against the record and detects modified/missing executable
  and object files; the rejection case requires exit 2 and no record for
  `--check`, prototype/scan workspaces and single-file builds. The record
  carries `record_hash` over canonical bytes minus `record_hash`, `plan_hash`
  over canonical `themis.build_plan.v2` bytes, package/table bindings and
  interface hashes, per-module TIR/object hashes in separate mode, the merged
  TIR hash in merged mode, and the executable hash; no checkout or store path
  appears in the record.
- Consumer verifier run: the eight `pkg_verify_record_*` cases cover
  `themis-pkg verify-build-record` over store/`local_path` and
  separate/merged builds. Positive cases pass `--artifact`, `--module-objects`
  (separate), `--plan` and `--module-tir`/`--tir` evidence and require
  `verify-build-record: OK`; the verifier recomputes `record_hash`, the root
  manifest and lock hashes, the module table from the manifest/lock/store,
  the module graph and interface hashes, canonical `themis.build_plan.v2`
  bytes, per-module or merged TIR hashes and artifact/object hashes. Negative
  cases assert `PKG-ERR-HASH-MISMATCH` for tampered executable/object/TIR/
  merged TIR/plan/record hashes and for recomputed-hash tamper of each
  binding or package/link-order binding, `PKG-ERR-BUILD-RECORD` for missing
  artifacts/objects/TIR/plan and mode-mismatched evidence, and `PKG-ERR-SCHEMA`
  for non-canonical or invalid records, a missing record file and missing
  `--artifact`. The two-build case requires
  byte-identical record, plan, executable, object and module TIR bytes across
  two independent builds and verifies both records.

## Replay

From any working directory:

```text
export PATH="$HOME/.cargo/bin:$PATH"
python3 /path/to/repo/tests/packages/run_packages_suite.py
```
