# Packages conformance feature map

## Requirement to case

| Requirement (THEMIS-PKG-001 version 0.2.1 / WP-20) | Case(s) |
|---|---|
| Resolve twice over the same manifest graph produces byte-identical lock bytes (PKG-LOCK-01, PKG-MVS-01) | `pkg_resolve_release_exit0`, `pkg_resolve_twice_byte_identical`, `pkg_lock_canonical_bytes` |
| Resolver identity, version, policy `mvs` and fixed tie-break recorded in the lock | `pkg_lock_resolver_echo` |
| Lock root binds manifest body hash and `source_revision` | `pkg_lock_root_binding` |
| Exact pins with digest-record content hashes, sorted ascending by name | `pkg_lock_pins_shape_sorted` |
| MVS max lower bound pick (not newest available) | `pkg_mvs_max_lower_bound_pick` |
| MVS smallest available at or above the lower bound | `pkg_mvs_smallest_available` |
| Exact requirement selection | `pkg_mvs_exact_requirement` |
| Distinct exact requirements conflict (`PKG-ERR-MVS-CONFLICT`) | `pkg_mvs_exact_conflict` |
| `^0.2.0` upper bound rejects `0.3.0` and selects `0.2.5`; conflict when only `0.3.0` is offered | `pkg_mvs_caret_zero_major`, `pkg_mvs_caret_zero_major_conflict` |
| Ambiguous source: same name and version with different content hash (`PKG-ERR-AMBIGUOUS-SOURCE`) | `pkg_mvs_ambiguous_source` |
| Valid release lock verification | `pkg_verify_lock_release_ok` |
| Hash mismatch on content mutation, store entry mutation, local_path drift (`PKG-ERR-HASH-MISMATCH`) | `pkg_verify_lock_content_hash_mismatch`, `pkg_verify_lock_store_entry_mismatch`, `pkg_resolve_local_path_hash_mismatch` |
| Release profile rejects `local_path` dependency (`PKG-ERR-MUTABLE-DEP`) | `pkg_release_mutable_dep_fail` |
| Development profile resolves a `local_path` pin | `pkg_development_local_path_resolve` |
| Release build rejects a development lock (`PKG-ERR-UNPINNED-DEP`) | `pkg_release_lock_development_profile_fail` |
| Release build rejects a dependency absent from pins (`PKG-ERR-UNPINNED-DEP`) | `pkg_release_unpinned_dep_fail` |
| Changed manifest without lock regeneration (`PKG-ERR-LOCK-STALE`) | `pkg_lock_stale_fail` |
| Yank: new exact resolution fails (`PKG-ERR-YANKED-EXACT`) | `pkg_yanked_exact_new_resolve_fail` |
| Yank: existing lock pin warns `PKG-WARN-YANKED-PIN` and resolves (exit 0) | `pkg_yanked_pin_verify_lock_warning`, `pkg_yanked_pin_resolve_existing_warning` |
| Yank: caret resolution skips yanked version and picks the next available | `pkg_yanked_caret_hides_version` |
| Store entry path convention, canonical manifest, content copy | `pkg_store_entry_layout` |
| Store write-once: identical re-add no-op, differing payload rejected (`PKG-ERR-STORE-IMMUTABLE`) | `pkg_store_add_idempotent`, `pkg_store_overwrite_rejected` |
| Build provenance fields: builder, recipe, pinned toolchain clang 21.0.0, seed compiler, host, target, inputs/outputs, epoch, attestation null | `pkg_provenance_fields_required` |
| Provenance bindings to manifest, lock, input artifacts and output content hash | `pkg_provenance_bindings` |
| Provenance deterministic across identical runs | `pkg_provenance_deterministic` |
| Digest record shape `{canonicalization_version, hash_algorithm, digest}`; bare digest rejected | `pkg_provenance_digest_record_shape`, `pkg_bare_digest_manifest_rejected`, `pkg_bare_digest_lock_rejected` |
| Reproducibility: two builds equal content hash, report `identical` | `pkg_repro_identical_equal_hash` |
| Reproducibility report fields and fixed `source_date_epoch` | `pkg_repro_report_fields`, `pkg_repro_deterministic` |
| Seed evidence records and seed package hashes from `example-evidence/` and `example-package/` | `pkg_example_evidence_repro_report`, `pkg_example_package_lock_canonical`, `pkg_example_package_content_hash` |
| Schema 1.1 optional sorted `modules` array with closed `{id, path}` entries; schema 1.0 remains accepted; 1.0 with modules rejected | `pkg_module_single_table`, `pkg_module_schema_1_0_not_module_aware`; unit tests `manifest_1_1_modules_parse_and_1_0_remains_accepted`, `manifest_modules_reject_unsorted_duplicate_malformed_and_bad_paths` |
| Deterministic `themis.package_module_table.v1`: sorted module IDs, package/version/content-hash binding, unlisted files excluded, portable `table_hash`, canonical JSON and `--out` bytes | `pkg_module_single_table`, `pkg_module_table_deterministic_portable`, `pkg_module_cli_out_and_human` |
| MVS stays package-level; module table lists only the selected package version and transitive packages | `pkg_module_mvs_selection` |
| Duplicate module IDs across selected packages rejected (`PKG-ERR-MODULE-DUPLICATE`) | `pkg_module_duplicate_id_fail` |
| Invalid module paths: parent escape, absolute, non-ASCII, malformed (`PKG-ERR-PATH-ABSOLUTE`); excluded content-tree paths and symlink escapes rejected | `pkg_module_invalid_path_fail`; unit tests `manifest_modules_reject_unsorted_duplicate_malformed_and_bad_paths`, `module_path_outside_content_tree_is_rejected`, `module_path_traversing_a_symlink_is_rejected` |
| Missing `modules` listing or missing listed module file (`PKG-ERR-MODULE-MISSING`); data-only `modules: []` accepted | `pkg_module_missing_listing_fail`, `pkg_module_missing_file_fail`, `pkg_module_data_only_dependency` |
| Store module content verified before resolution; tamper and missing store entry fail (`PKG-ERR-HASH-MISMATCH`); missing local package (`PKG-ERR-PACKAGE-MISSING`) | `pkg_module_store_content_verified`, `pkg_module_local_path_development` |
| Development `local_path` module resolution and drift detection; stale lock rejected before module resolution (`PKG-ERR-LOCK-STALE`) | `pkg_module_local_path_development`, `pkg_module_stale_lock_fail` |
| Module table CLI: positional or `--manifest` manifest, inferred or explicit profile, `--json`, `--out`, human projection, `PKG-ERR-*` stderr and exit 1 | `pkg_module_cli_out_and_human`, `pkg_module_missing_file_fail`, `pkg_module_stale_lock_fail` |
| Driver consumes `themis_pkg::module_table` for canonical package manifest schema 1.1 workspaces (local_path development and verified content-addressed store), maps module IDs to resolved sources, checks module header ID against the manifest entry and uses `<package>:<path>` display | `pkg_build_store_separate_plan`, `pkg_build_local_path_separate_merged`, `pkg_build_header_mismatch_fail` |
| Multi-package workspace builds and runs via `--separate` and via the merged default; plain `--check` uses the package-aware loader | `pkg_build_store_separate_plan`, `pkg_build_local_path_separate_merged` |
| Canonical `themis.build_plan.v2`: root manifest/content hashes, lock hash, module-table hash, sorted package records, module package/table bindings, computed interface hashes, direct-import hashes, entry and link order; `themis.build_plan.v1` unchanged for prototype/scan workspaces | `pkg_build_store_separate_plan`, `pkg_build_local_path_separate_merged` |
| Deterministic repeated builds and portability: identical plan, executable and object bytes across rebuilds and across copied checkout/store roots (no absolute paths in plan) | `pkg_build_store_deterministic_portable` |
| Driver build failures: module header ID mismatch (`MOD-ERR-ID-MISMATCH`), missing lock (`MOD-ERR-MANIFEST` + `themis-pkg resolve`), duplicate module ID (`PKG-ERR-MODULE-DUPLICATE`), missing listed module file (`PKG-ERR-MODULE-MISSING`), stale lock (`PKG-ERR-LOCK-STALE`), tampered store (`PKG-ERR-HASH-MISMATCH`), local drift (`PKG-ERR-HASH-MISMATCH`) and missing local package (`PKG-ERR-PACKAGE-MISSING`) | `pkg_build_header_mismatch_fail`, `pkg_build_missing_lock_fail`, `pkg_build_duplicate_module_fail`, `pkg_build_missing_module_fail`, `pkg_build_stale_lock_fail`, `pkg_build_store_tamper_fail`, `pkg_build_local_drift_missing_fail` |
| `themis.package_build_record.v1` sidecar: canonical bytes without trailing newline, `record_hash` over the canonical record minus `record_hash`; binds `plan_hash`, root manifest/content, lock and module-table hashes, profile, entry/link order, compiler/ABI/TIR identity, per-module package/table binding, interface hash, per-module TIR/object hashes (separate) or merged TIR hash (merged), and executable/object hash; `--emit-build-record` alone or with `--emit-build-plan-json`; plan v2 and executable bytes unchanged by the flag | `pkg_build_record_store_separate`, `pkg_build_record_local_merged`, `pkg_build_record_local_separate_standalone`, `pkg_build_record_store_merged` |
| Build-record determinism and portability: record, plan, executable and object bytes identical across repeated builds and across copied checkout/store roots; no paths in the record | `pkg_build_record_store_portable_deterministic` |
| Build-record tamper/missing artifact verification: recomputing artifact SHA-256 detects a modified executable or object and a missing executable or object; record emission rejected with `--check` (no artifact), on prototype/scan workspaces and on single-file builds (exit 2, no record) | `pkg_build_record_tamper_missing_failure`, `pkg_build_record_rejections` |
| Published schema 1.1 seed package and canonical `themis.package_module_table.v1` seed table; lock and table reproduce from `themis-pkg`; unlisted source not a module; root/lock/content/table_hash bindings | `pkg_spec_module_seed_records` |
| Published `themis.package_build_record.v1` seed sidecar: canonical bytes without trailing newline, `record_hash`, root/lock/module-table bindings, module package/table bindings, separate/executable shape and illustrative digest fields | `pkg_spec_packaging_check_tool` (with `pkg_spec_module_seed_records` for the module table) |
| `spec/packaging/check-package.py` validates 12 seed records, rejects 68 negative probes (1.0/1.1 compatibility, module paths, duplicates, body-hash coverage, table bindings, `resolved_path` exclusion, build-record modes/artifacts, `record_hash`, root/lock/table/module bindings, TIR hash record shape) and checks THEMIS-PKG-001 0.2.1 metadata lockstep while manifest 1.0/1.1, module table v1 and build record v1 remain the record schemas | `pkg_spec_packaging_check_tool` |
| `themis-pkg verify-build-record` positive: store and `local_path` builds, separate and merged; recomputes record hash, root/lock/module-table/plan/interface/TIR/object/artifact hashes with optional plan/TIR evidence | `pkg_verify_record_store_separate`, `pkg_verify_record_store_merged`, `pkg_verify_record_local_separate_merged` |
| Verifier tamper/failure detection: tampered or missing executable/module object/module TIR/plan; tampered merged TIR; record hash tamper; non-canonical or invalid record; recomputed-hash tamper of root/lock/table/plan/interface/TIR/object/executable bindings and module/link tamper; wrong manifest/lock/store content; missing record/evidence or mode-mismatched evidence; missing `--artifact`; `--record` flag | `pkg_verify_record_evidence_tamper_fail`, `pkg_verify_record_binding_tamper_fail`, `pkg_verify_record_wrong_inputs_fail`, `pkg_verify_record_missing_evidence_fail` |
| Verifier two-build reproducible check: identical record/plan/executable/object/TIR bytes across two builds and both records verify | `pkg_verify_record_two_builds_reproducible` |

## Fixture map

| Fixture directory | Package | Versions and role |
|---|---|---|
| `fixtures/packages/lib_c_100` | `lib_c` | 1.0.0, base library candidate |
| `fixtures/packages/lib_c_110` | `lib_c` | 1.1.0, smallest-available upper candidate |
| `fixtures/packages/lib_c_120` | `lib_c` | 1.2.0, base release pin and yanked version |
| `fixtures/packages/lib_c_140` | `lib_c` | 1.4.0, newer available candidate |
| `fixtures/packages/lib_c_025` | `lib_c` | 0.2.5, zero-major caret candidate |
| `fixtures/packages/lib_c_030` | `lib_c` | 0.3.0, zero-major caret exclusion candidate |
| `fixtures/packages/lib_c_100_alt` | `lib_c` | 1.0.0 with different content hash, ambiguous source probe |
| `fixtures/packages/pkg_x_100` | `pkg_x` | requires `lib_c ^1.0.0` from the 1.0.0 store entry |
| `fixtures/packages/pkg_y_100` | `pkg_y` | requires `lib_c ^1.2.0` from the 1.2.0 store entry |
| `fixtures/packages/pkg_z_100` | `pkg_z` | requires `lib_c ^1.0.0` from the 1.4.0 store entry |
| `fixtures/packages/pkg_w1_100` | `pkg_w1` | requires `lib_c ^1.0.0` from the 1.0.0 entry |
| `fixtures/packages/pkg_w2_100` | `pkg_w2` | requires `lib_c ^1.0.0` from the 1.1.0 entry |
| `fixtures/packages/pkg_e1_100` | `pkg_e1` | requires `lib_c =1.0.0` |
| `fixtures/packages/pkg_e2_100` | `pkg_e2` | requires `lib_c =1.1.0` |
| `fixtures/packages/pkg_amb_100` | `pkg_amb` | requires `lib_c =1.0.0` from the alternate content |
| `fixtures/packages/pkg_0x_100` | `pkg_0x` | requires `lib_c ^0.2.0` from the 0.3.0 entry |
| `fixtures/packages/pkg_0x2_100` | `pkg_0x2` | requires `lib_c ^0.2.0` from the 0.2.5 entry |
| `fixtures/root/src/main.ans` | `cert_root` | root content template for generated scenario manifests |
| `fixtures/packages/mod_core_100` | `mod_core` | 1.0.0, module `pkg.mod.core` at `src/core.themis`; transitive MVS package |
| `fixtures/packages/mod_lib_100` | `mod_lib` | 1.0.0, module `pkg.mod.lib`; unselected MVS candidate and local development dependency |
| `fixtures/packages/mod_lib_120` | `mod_lib` | 1.2.0, module `pkg.mod.lib`; MVS-selected version and store-tamper target |
| `fixtures/packages/mod_lib_140` | `mod_lib` | 1.4.0, module `pkg.mod.lib`; newer available candidate that MVS does not select |
| `fixtures/packages/mod_alpha_100` | `mod_alpha` | 1.0.0, requires `mod_lib ^1.2.0`; raises the MVS lower bound |
| `fixtures/packages/mod_dup_100` | `mod_dup` | 1.0.0, declares `pkg.mod.core`; duplicate-ID probe against `mod_core` |
| `fixtures/modules/single` | `mod_app` | schema 1.1 root with `app.alpha` and `app.main` modules and an unlisted source file |
| `fixtures/modules/mvs_root` | `mod_root` | schema 1.1 root requiring `mod_alpha =1.0.0` and `mod_lib ^1.0.0`; MVS module selection and store verification |
| `fixtures/modules/local_root` | `dev_root` | schema 1.1 development root requiring `mod_lib` from `local_path` `local_lib` |
| `spec/packaging/example-module-package` | `demo_mod_app` | published schema 1.1 seed package: modules `demo_mod.alpha`/`demo_mod.main`, unlisted `src/unlisted.themis`, canonical empty-pin release lock |
| `spec/packaging/example-module-evidence/module-table.json` | `demo_mod_app` | published canonical module table seed with `table_hash` |
