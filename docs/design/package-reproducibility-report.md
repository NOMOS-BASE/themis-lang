# Package tooling report: `themis-pkg`, WP-20 / D-09

Status: historical implementation report for artifact [THEMIS-PKG-001](../../spec/packaging/themis-package-manifest.md) version 0.0.1 (current package artifact: version 0.1.1 PATCH, see the owning specification). Non-normative; the owning specification remains the single normative definition.

## 1. What landed

Crate `themis-pkg` at `compiler/crates/pkg/` (std-only, depends only on the workspace crate `themis-tir` for the shared SHA-256, JCS canonical JSON and strict JSON parser), binary `themis-pkg`, library `themis_pkg`.

| Module | Responsibility |
|---|---|
| `error.rs` | Closed `PKG-ERR-*` / `PKG-WARN-*` code table of section 10.1. |
| `digest.rs` | D-01 digest record `{canonicalization_version, hash_algorithm, digest}` (bare string rejected), relative-path rule, section 2.3 package content hash. |
| `semver.rs` | Numeric `major.minor.patch` SemVer and the closed `=` / `^` requirement grammar. |
| `manifest.rs` | Closed `themis.package_manifest.v1` parser and manifest body hash (top-level `provenance` removed, never zeroed). |
| `lock.rs` | Closed `themis.package_lock.v1` parser requiring the exact canonical bytes, fixed resolver policy and tie-break, exact pins, null attestation. |
| `yank.rs` | `themis.package_yank.v1` and `themis.package_yank_index.v1`. |
| `resolver.rs` | Deterministic MVS resolver (max lower bound, smallest available non-yanked version at or above it, ascending name pin order) with recorded resolver identity and version. |
| `store.rs` | Content-addressed immutable store `<store>/<hash_algorithm>/<digest[0..2]>/<digest>/` with `manifest.json`, `content/`, optional `provenance.json`, write-once and verify-on-read. |
| `provenance.rs` | Closed `themis.package_provenance.v1` (SLSA-style) generator and validator with the pinned toolchain values. |
| `repro.rs` | Two-build content hash comparison and `themis.reproducibility_report.v1`. |
| `verify.rs` | Lock verification rules of section 4.3, 6.3, 7.3 and 8.3. |
| `cli.rs` | `resolve`, `verify-lock`, `add|put`, `build-provenance`, `repro`. |

## 2. Format decisions (cross-checked against the artifact)

| Decision | Value | Artifact reference |
|---|---|---|
| Manifest file | `themis.manifest.json`, UTF-8 ASCII JSON, closed record | section 1, section 3 |
| Lock file | `themis.lock.json`, exact canonical bytes of the record, reader rejects non-canonical bytes (`PKG-ERR-SCHEMA`) | section 4 |
| Canonical JSON | `jcs-rfc8785-1`, same profile as the TIR/ABI records | D-19, section 2.1 |
| Digest record | `{canonicalization_version, hash_algorithm, digest}`; bare string -> `PKG-ERR-BARE-DIGEST` | D-01, section 2.1 |
| Hash algorithms | `sha-256` computed; `blake3` accepted by the schema parser but not computed by this implementation (documented limitation) | section 2.1 |
| Resolver echo | `identity = "themis-pkg-resolver"`, `version = "0.1.0"`, `policy = "mvs"`, `tie_break = "max-lower-bound-smallest-available-ascending-name"` | section 4.1, section 5.1 |
| Store layout | `<store>/<hash_algorithm>/<digest[0..2]>/<digest>/{manifest.json, content/, provenance.json}` | section 7.2 |
| Provenance toolchain | `llvm_pin = "21.0.0"`, `llvm_build = "clang-2100.5.3.3"`, seed `rustc 1.101.0 (4fe83d837 2026-12-22)` minimum `1.101.0`, host macOS `27.3.1 (26C91)` `arm64`, target `arm64-apple-macosx14.0.0` ABI `0.0.1` | section 8.2 |
| Reports | `reproducibility-report.json` (`themis.reproducibility_report.v1`) written by `repro` | section 9.2 |

Cross-implementation hash check: the crate reproduces the seed package digests computed by `spec/packaging/check-package.py` (content hash `2275ed63ab71e9cfb0bcf9860b900674dc9eabd2e5bf636101ff66d03a00b0eb`, manifest body hash `4e593fcbc4a77a8ac6c2cdddbccd012ad7f5a6533b47107f7c021a089f7f1eb4`) in the test `package_content_hash_seed_conformance`.

## 3. Scenario to result table

| Scenario | Expected | Result |
|---|---|---|
| MVS max lower bound (`^1.0.0` + `^1.2.0`, available 1.0.0/1.2.0/1.4.0) | pin 1.2.0 | pass |
| MVS smallest available at or above bound (`^1.0.0`, 1.0.0/1.1.0) | pin 1.0.0 | pass |
| `^0.2.0` upper bound `0.3.0` | 0.2.5 selected, 0.3.0 rejected, only 0.3.0 -> conflict | pass |
| Distinct exact requirements `=1.0.0` and `=1.1.0` | `PKG-ERR-MVS-CONFLICT` | pass |
| Exact below caret lower bound | `PKG-ERR-MVS-CONFLICT` | pass |
| No satisfying / unavailable exact version | `PKG-ERR-MVS-CONFLICT` | pass |
| Same name+version, two sources, different `content_hash` | `PKG-ERR-AMBIGUOUS-SOURCE` | pass |
| Same name+version, same `content_hash`, two sources | one pin, deterministic source | pass |
| Resolve twice over the same graph | byte-identical lock (`cmp` exit 0) | pass |
| Yank hides version from caret resolution | next available selected, `yank_status: current` | pass |
| Exact requirement naming yanked version, new resolution | `PKG-ERR-YANKED-EXACT` | pass |
| Existing lock pin to yanked version | resolves, `yank_status: yanked`, `PKG-WARN-YANKED-PIN` | pass |
| Release resolution with `local_path` dependency | `PKG-ERR-MUTABLE-DEP` | pass |
| Lock non-canonical bytes / wrong policy / wrong tie-break / non-exact pin / unsorted pins / non-null attestation | `PKG-ERR-SCHEMA` | pass |
| Verify-lock on valid release package | OK, 0 warnings | pass |
| Verify-lock after package content mutation | exit 1, `PKG-ERR-HASH-MISMATCH` | pass |
| Verify-lock after store entry content mutation | `PKG-ERR-HASH-MISMATCH` | pass |
| Verify-lock, dependency absent from pins (release) | `PKG-ERR-UNPINNED-DEP` | pass |
| Verify-lock, lock `build_profile: development` in release | `PKG-ERR-UNPINNED-DEP` | pass |
| Verify-lock, `local_path` pin in release | `PKG-ERR-MUTABLE-DEP` | pass |
| Verify-lock, changed manifest without lock regeneration | `PKG-ERR-LOCK-STALE` | pass |
| Verify-lock, yanked pin with yank index | warning `PKG-WARN-YANKED-PIN`, exit 0 | pass |
| Store entry path `<algo>/<first2>/<digest>`, same payload re-add | no-op, manifest.json + content/ present | pass |
| Store entry exists with a different payload | `PKG-ERR-STORE-IMMUTABLE` | pass |
| Store entry corrupted | `verify_entry` -> `PKG-ERR-HASH-MISMATCH` | pass |
| Provenance record fields, clang pin `21.0.0`, seed identity and minimum | all required members, validate OK, identical bytes on repeat | pass |
| Provenance `llvm_pin` floating / minor-only / pre-release or missing seed minimum | `PKG-ERR-UNPINNED-TOOLCHAIN` | pass |
| Provenance absolute artifact path | `PKG-ERR-PATH-ABSOLUTE` | pass |
| Two builds from identical inputs | equal `content_hash`, report `result: identical` | pass |
| Report claims `identical` with differing build hashes | `PKG-ERR-HASH-MISMATCH` | pass |
| CLI `resolve` twice, then `verify-lock` | lock files identical, verify exit 0 | pass |
| CLI `verify-lock` after content mutation | exit 1, `PKG-ERR-HASH-MISMATCH` on stderr | pass |
| CLI `build-provenance`, `repro`, `add` | valid provenance, identical report, store entry written | pass |

## 4. Test counts and commands

Commands from `compiler/` with `export PATH="$HOME/.cargo/bin:$PATH"`:

- `cargo fmt --check` -> pass.
- `cargo test --quiet -p themis-pkg` -> 40 tests pass, 0 failed: `cli` 3, `digest_manifest` 8, `resolver` 14, `store_provenance` 7, `verify` 8.
- `cargo test --quiet` (workspace) -> pass.

Seed package and evidence records remain checked by `python3 spec/packaging/check-package.py` (unchanged by this card).

## 5. CLI probe results

| Probe | Result |
|---|---|
| `add --package m --store store` | `stored sha-256:0a3567... at sha-256/0a/0a3567...` |
| `resolve` twice | `cmp` exit 0, lock sha256 `81558581b8c976f623d6ff3a96c08362fb33f8c993f6001b56925685077ce8a1` both runs |
| `verify-lock --profile release` | `verify-lock: OK (1 pin(s), profile release)` |
| `verify-lock` with yank index entry for the pin | `warning[PKG-WARN-YANKED-PIN]: pin m 1.0.0 is yanked; resolves from the content-addressed store`, exit 0 |
| `verify-lock` with the pin removed from the lock | `error[PKG-ERR-UNPINNED-DEP]: release build dependency 'm' is not pinned in the lock`, exit 1 |
| `verify-lock` after mutating `root/src/main.ans` | `error[PKG-ERR-HASH-MISMATCH]: manifest content_hash ... != recomputed ...`, exit 1 |
| `repro` over the same input | content hash `dc8ddcf8af75b0dab314d276d7dbd0577d95f3c06835623506f712091e9722ef` for both builds, `result identical` |
| `build-provenance --artifact src/main.ans` | provenance hash `f6facfa5c055a1eeb6b06cae05675bb056bc28576e8a1ea4e5814610d39e3766`, `llvm_pin` `21.0.0`, lock hash `81558581...` equals sha256 of the lock file |

## 6. Deliberate scope limits

- V1 has no network or registry resolution; `--offline` is accepted as a no-op. Remote package resolution stays out of scope per section 10.3.
- `blake3` digest records parse but are not computed; computation paths return `PKG-ERR-SCHEMA`.
- No signing or attestation chain; `attestation` is reserved and `null` (section 10.3).
- `resolver-determinism-report.json` generation and `yanks.json` maintenance commands are not emitted by this card; the determinism requirement is exercised by repeated `resolve` byte comparison and the yank index is read from `<store>/yanks.json`.
- `verify-lock` with a `local_path` pin is a development-profile only check; release rejects any `local_path` source.
