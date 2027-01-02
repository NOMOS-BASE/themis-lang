# tests/imports results

Recorded run of `python3 tests/imports/run_imports_suite.py --write-results`.

- Base commit: `ded2715`
- Binary profile: `release` (`compiler/target/release`)
- Recorded (UTC): 2027-01-02T00:33:29Z
- Cases: 54/54 passed

| Case | Kind | Result | Evidence |
|---|---|---|---|
| `positive/alias_disambiguation` | run | PASS | modules=imports.alias.alpha,imports.alias.beta,imports.alias.app; exit=37; tir=2ce5aa6fd1ed42e5; module-tir=imports.alias.alpha,imports.alias.beta,imports.alias.app; separate=yes; deterministic=yes |
| `positive/entry_flag` | run | PASS | modules=imports.entry.b; exit=11; tir=a3ee759bd4a68292; module-tir=imports.entry.b; separate=yes; deterministic=yes |
| `positive/external_enum_collision` | run | PASS | modules=imports.collide.provider,imports.collide.app; exit=7; tir=413915d873d8360b; module-tir=imports.collide.provider,imports.collide.app; separate=yes; deterministic=yes |
| `positive/external_enum_order` | tir-equal | PASS | modules=imports.enum.alpha,imports.enum.beta,imports.enum.app; exit=35; tir=28f7670c4d74dbbb; executable-equal=yes; module-tir=imports.enum.alpha,imports.enum.beta,imports.enum.app; separate=yes |
| `positive/import_order_independent` | tir-equal | PASS | modules=imports.order.alpha,imports.order.beta,imports.order.app; exit=7; tir=a6b67c4b4db2163f; executable-equal=yes; module-tir=imports.order.alpha,imports.order.beta,imports.order.app; separate=yes |
| `positive/import_types` | run | PASS | modules=imports.types.core,imports.types.app; exit=32; tir=07414d0cb0dad511; module-tir=imports.types.core,imports.types.app; separate=yes; deterministic=yes |
| `positive/import_values` | run | PASS | modules=imports.values.limits,imports.values.app; exit=22; tir=f47194a65ba41255; module-tir=imports.values.limits,imports.values.app; separate=yes; deterministic=yes |
| `positive/interface_pins` | run | PASS | modules=imports.pins.lib,imports.pins.app; exit=13; tir=d4d1739ab31e7c83; module-tir=imports.pins.lib,imports.pins.app; separate=yes; deterministic=yes |
| `positive/manifest_modules` | run | PASS | modules=imports.manifest.tool,imports.manifest.app; exit=42; tir=a4ea077ad65def83; module-tir=imports.manifest.tool,imports.manifest.app; separate=yes; deterministic=yes |
| `positive/package_local_import` | run | PASS | modules=pkg.local.lib,pkg.local.app; exit=42; tir=219ede17f95dda55; module-tir=pkg.local.lib,pkg.local.app; build-record=yes; separate=yes; deterministic=yes |
| `positive/package_store_import` | run | PASS | modules=pkg.store.lib,pkg.store.app; exit=42; tir=73cbf27867b0802c; module-tir=pkg.store.lib,pkg.store.app; build-record=yes; separate=yes; deterministic=yes |
| `positive/three_module_chain` | run | PASS | modules=imports.chain.base,imports.chain.middle,imports.chain.app; exit=16; tir=83ffe375eb80c023; module-tir=imports.chain.base,imports.chain.middle,imports.chain.app; separate=yes; deterministic=yes |
| `positive/two_module_fn` | run | PASS | modules=imports.pos.math,imports.pos.app; exit=42; tir=7d8fdba29e3ebcb3; module-tir=imports.pos.math,imports.pos.app; separate=yes; deterministic=yes |
| `negative/alias_collision_decl` | check-error | PASS | diagnostics=MOD-ERR-ALIAS-COLLISION |
| `negative/alias_collision_import` | check-error | PASS | diagnostics=MOD-ERR-ALIAS-COLLISION |
| `negative/alias_collision_local` | check-error | PASS | diagnostics=MOD-ERR-ALIAS-COLLISION |
| `negative/cycle` | check-error | PASS | diagnostics=MOD-ERR-CYCLE |
| `negative/duplicate_id` | check-error | PASS | diagnostics=MOD-ERR-DUPLICATE-ID |
| `negative/duplicate_import` | check-error | PASS | diagnostics=MOD-ERR-DUPLICATE-IMPORT |
| `negative/entry_ambiguous` | check-error | PASS | diagnostics=MOD-ERR-ENTRY |
| `negative/entry_missing` | check-error | PASS | diagnostics=MOD-ERR-ENTRY |
| `negative/entry_no_main` | check-error | PASS | diagnostics=MOD-ERR-ENTRY |
| `negative/external_enum_missing_witness` | tir-build-error | PASS | build-error=LLVM-E-ABI external-enum missing layout witness |
| `negative/import_after_item` | check-error | PASS | diagnostics=SYN-UNEXPECTED-TOKEN |
| `negative/interface_export_version` | check-error | PASS | diagnostics=MOD-ERR-INTERFACE-MISMATCH |
| `negative/interface_mismatch` | check-error | PASS | diagnostics=MOD-ERR-INTERFACE-MISMATCH |
| `negative/interface_pin_version` | check-error | PASS | diagnostics=MOD-ERR-INTERFACE-VERSION |
| `negative/legacy_import_rejected` | legacy-check-error | PASS | diagnostics=MOD-ERR-WORKSPACE-REQUIRED |
| `negative/manifest_duplicate_id` | check-error | PASS | diagnostics=MOD-ERR-DUPLICATE-ID |
| `negative/manifest_id_mismatch` | check-error | PASS | diagnostics=MOD-ERR-ID-MISMATCH |
| `negative/manifest_missing_modules` | check-error | PASS | diagnostics=MOD-ERR-MANIFEST |
| `negative/manifest_path_escape` | check-error | PASS | diagnostics=MOD-ERR-MANIFEST |
| `negative/missing_as` | check-error | PASS | diagnostics=SYN-EXPECTED-KEYWORD |
| `negative/missing_module` | check-error | PASS | diagnostics=MOD-ERR-MISSING |
| `negative/package_missing_lock` | check-error | PASS | diagnostics=MOD-ERR-MANIFEST |
| `negative/package_module_duplicate` | check-error | PASS | diagnostics=MOD-ERR-MANIFEST |
| `negative/package_module_header_mismatch` | check-error | PASS | diagnostics=MOD-ERR-ID-MISMATCH |
| `negative/package_module_missing_file` | check-error | PASS | diagnostics=MOD-ERR-MANIFEST |
| `negative/package_stale_lock` | check-error | PASS | diagnostics=MOD-ERR-MANIFEST |
| `negative/private_fn` | check-error | PASS | diagnostics=MOD-ERR-PRIVATE |
| `negative/private_public_record` | check-error | PASS | diagnostics=MOD-ERR-PRIVATE |
| `negative/private_public_type` | check-error | PASS | diagnostics=MOD-ERR-PRIVATE |
| `negative/private_type` | check-error | PASS | diagnostics=MOD-ERR-PRIVATE |
| `negative/private_variant` | check-error | PASS | diagnostics=MOD-ERR-PRIVATE |
| `negative/self_import` | check-error | PASS | diagnostics=MOD-ERR-SELF-IMPORT |
| `negative/separate_third_module_type` | check-error | PASS | diagnostics=MOD-ERR-UNSUPPORTED |
| `negative/separate_unsupported` | check-error | PASS | diagnostics=MOD-ERR-UNSUPPORTED |
| `negative/two_segment_variant` | check-error | PASS | diagnostics=MOD-ERR-UNKNOWN-MEMBER |
| `negative/unknown_alias` | check-error | PASS | diagnostics=MOD-ERR-UNKNOWN-ALIAS |
| `negative/unknown_member` | check-error | PASS | diagnostics=MOD-ERR-UNKNOWN-MEMBER |
| `negative/unqualified_foreign_fn` | check-error | PASS | diagnostics=TYP-UNKNOWN-NAME |
| `negative/unqualified_foreign_type` | check-error | PASS | diagnostics=TYP-UNKNOWN-TYPE |
| `legacy/multi_file_check` | legacy-check-ok | PASS | ok |
| `legacy/single_build` | legacy-build-run | PASS | exit=5 |

## What each group covers

- `positive/`: contributions from `themis-build --workspace`; exit codes are the value returned by `themis_main`. `two_module_fn`, `three_module_chain`, `import_values`, `import_types`, `alias_disambiguation`, `manifest_modules` and `entry_flag` rebuild twice and require byte-identical TIR, build plan and executable. `import_order_independent` builds two workspaces whose import declaration orders differ and requires identical TIR, plan, executable and module order. `external_enum_order` builds a two-provider external-enum workspace in both import orders and requires identical TIR, plan, executable and per-module TIR/objects; `external_enum_collision` pins the prefixed local fallback when an imported enum name collides with a local enum. `package_local_import` (development lock, `local_path` dependency) and `package_store_import` (release lock, verified content-addressed store entry) are canonical package workspaces resolved through `themis-pkg`'s module table; they rebuild deterministically and emit per-module TIR and `--separate` artifacts.
- `negative/`: exact `MOD-ERR-*` / parser / type-checker diagnostics from the workspace driver, asserted as code + file + line + column + actual/expected/constraint substrings using `--diagnostics-json`. The `package_*` cases cover missing lock, duplicate module ID across packages, module header ID mismatch, missing listed module file and stale lock. `separate_third_module_type` pins the remaining third-module provider-type limit (`MOD-ERR-UNSUPPORTED`); `external_enum_missing_witness` is a `tir-build-error` case where a hand-written external enum TIR with no local layout witness fails lowering with `LLVM-E-ABI` and produces no artifact.
- `legacy/`: the existing single-file `themis-build` path and legacy multi-file unqualified `themis-check FILE...` behavior remain unchanged. `negative/legacy_import_rejected` records that legacy checking refuses to silently ignore an import declaration.

Not run here: full conformance, mutation, stdlib, selfhost and release gates.
