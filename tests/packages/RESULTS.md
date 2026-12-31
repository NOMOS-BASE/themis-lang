# Packages conformance results

## Recorded run

- Date: 2026-12-31 (Asia/Ho_Chi_Minh)
- Command (from the repository root):
  `export PATH="$HOME/.cargo/bin:$PATH"; python3 tests/packages/run_packages_suite.py`
- Cases: 41, all pass (`ALL 41 PACKAGE CASES PASS`, exit 0)
- Repeat run: same 41 pass results.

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
| total | 41 | 41 | 0 |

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

## Replay

From any working directory:

```text
export PATH="$HOME/.cargo/bin:$PATH"
python3 /path/to/repo/tests/packages/run_packages_suite.py
```
