# Changelog

All notable changes to Themis Lang are recorded in this file.

The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/). The project follows [Semantic Versioning 2.0.0](https://semver.org/spec/v2.0.0.html); all versions stay below 1.0.0 until the project owner approves 1.0.0. See [GOVERNANCE.md](GOVERNANCE.md).

## [Unreleased]

_No unreleased changes yet._

## [0.6.0] - 2027-01-02

The 0.6.0 release set. Release set 0.6.0 is a MINOR release-set milestone under [THEMIS-VERSION-001 §5.1](spec/compatibility/versioning-policy.md), using the release-set milestone clause: it consolidates the additive work landed after the `v0.5.0` tag while keeping the V1 subset, all V1 decisions, the V1 preservation contract, the V1 promotion scope, every V1 gate condition and the calibrated promotion thresholds unchanged. No new decision record, work package or plan-level gate is created; the decision register remains 82 rows, 82 DECIDED and 0 OPEN with 49 decision records. No 1.0.0 version exists. Release set 0.6.0 is final at this commit; the annotated tag `v0.6.0` and GitHub release are created by the maintainer after the independent 0.6.0 audit addendum is appended. Final release-engine verification at source revision `a46ea4c` records **39 of 39 conformance suites passed, 0 failed, 949.2 s total** and `cargo test --workspace --no-fail-fast` **2235 passed, 0 failed, 0 ignored across 175 test binaries**. The E14 mutation campaign is clean at `a46ea4c` (report commit `ab1bddb`): **129 generated / 129 killed / 0 survived / 0 equivalent**, **125/125 declared rules**, **311207 ms** (verifier 156538, TCTL 92894, claim mapping 61758), report SHA-256 `a75449db13db5ef8418ecc114fc7a06ff3157e538d10089b12bd73d67fd5e71a`. `cargo fmt --all --check` is not clean on several new files; no formatting-clean claim is made.

### Added

- Selfhost R6.6 continuation and THEMIS-SELFHOST-001 0.7.0 at `79a8e95`/`8da0494`: multi-module source bundle mode with `COH-ORPHAN`; cross-module `COH-OVERLAP` and `TYP-IMPL-SIGNATURE-MISMATCH`; trait/impl method-body checks; generic nominal record/enum declarations and type arguments with arity and instantiation checks; structural record field-unification fix; force-appended pattern/exhaustiveness accumulation. The typecheck corpus grows to **81 of 81** cases (16 positive, 65 negative; 37 distinct codes; 7 multi-module; 5 built+ran, 11 check-only positives) on the stage0 oracle and selfhost stage1/stage2. Option A generates 7 fragments, **385,620 bytes**, sha256 `368c66d81238aa7850672370659d8fcab7859246c78ab171ece3cf1cade7f45a`. Fixed point: stage1==stage2 TIR **25,480,539 bytes** sha256 `4b6c87a6b02f1309f148966a378d87236eeacebe3e45c84b7742cafdf315dd7f`; stage2==stage3 object sha256 `d14f5702762fb4fb3f5a22b4a8d73e3de3c69fe3ef29b2b7f95c0ae9866d430f` (14,476,520 bytes); stage1 lowered TIR `d1b3398e79aa684a8ff21717044c9cb5fb702babb5df74f0871b801ba685130b` (24,752,691 bytes); stage1 object `b40a2cea7920c6f67eb7ceaae83a7299b2037cbe23445f36854ddec2f57af2c6`. Clean records: canonical **447/447** at `ab1bddb` (`RESULTS` committed `8c9c584`), full-language corpus **340/340** at `97067b4` (`RESULTS` committed `c9c4770`), workspace bridge **16/16** at `8c9c584` (`RESULTS` committed `97067b4`). Limits: `COH-GEN-OVERLAP`, monomorphization caps and const-evaluation budgets, diagnostic-text/exact-span parity, full registered-diagnostics parity, TIR spans/source maps, cross-module duplicate names/imports and interface tables remain open; no full V1 self-hosting claim.
- R9 C0 source-subset compiler CLI and compile-only chain at `c8cfb59`/`ebee15a`: `selfhost/selfcontained/frontend.themis` is a Themis, line-oriented front end for the documented `themis.selfcontained_source.v1` subset (module/fn, Int/Bool/Text, let/ret, arithmetic/comparisons/`not`, expression `if`, local/runtime calls, `text_len`, `text_concat`, `alloc`, structural region/arena lines). `themis-driver compile <source.themis> -o <output.macho>` compiles that subset to 66,560-byte Tier A0 signed arm64 Mach-O targets with no `LC_LOAD_DYLIB`/undefined symbols and tamper kill; `tests/selfcontained/run_source_test.py` records **15 source cases** (14 audited targets + 1 fail-closed record), clean-env compile and run, deterministic outputs and 0 source findings. The driver is the stage0/clang-built Themis bootstrap tool (751,328 bytes, sha256 `1f45392f024da798144571ab58bbf1205b893ac2ce151881b0d48a683be869bd`). `run_selfcontained_chain.py --compile-only` records C0 → C1 compile and audit PASS in a stripped environment with `chain.complete=false`; the full chain exits 1 at C1 → C2 `COMPILE-FAIL` because C1 is the hello application, not a compiler. The chain mock self-test records 25/25. No C1/C2/C3 fixed point, clean-env compiler self-compile or clean VM is claimed.
- Automatic-parallelization Stage A analysis at `9b8c3cb`: `themis-parallel-analyze` and `themis_tir_opt::parallel` report conservative pure-total TIR candidates for independent let RHS and call arguments, with proof facts and explicit `do_not_parallelize` reasons (effects, checked-arithmetic traps, loops, recursion, structured tasks, dependencies and cost-threshold rejections) in deterministic canonical `themis.auto_parallel_report.v1`. `tests/auto-parallel` records 11 fixtures + 7 CLI checks and 9 Rust integration tests. Every report records `auto_spawn: false` and `codegen_enabled: false`; `tir-opt` defaults, TIR schema, ABI, scheduler, host runtime and explicit structured tasks are unchanged. Limits: no bounded-loop/bounded-recursion proof, no fixed-range reductions, constants-only i64 checked-arithmetic proof, f64 accepted as total because TIR emits no check, not wired into `themis-build`, and Stage B auto-spawn/code generation is not implemented.
- Package build record sidecar at `33edf87` and THEMIS-PKG-001 0.2.0 MINOR publication at `a46ea4c`: `themis-build --workspace ... --emit-build-record <file>` writes canonical JCS path-free `themis.package_build_record.v1` for canonical package workspaces in merged or separate mode (alone or with `--emit-build-plan-json`). The closed record binds root manifest/content hashes, lock hash, module-table hash, `themis.build_plan.v2` hash, build profile/mode, artifact kind, entry/link order, compiler/ABI/TIR identity, per-module package/table/interface/TIR/object bindings and executable/object/merged-TIR outputs, with `record_hash` over the canonical record minus `record_hash`; `record_kind` is `package_build_record`. The flag is workspace-only, requires a canonical package manifest and a built artifact, and is rejected with `--check`, prototype/scan workspaces and single-file builds; a missing/unreadable artifact fails emission with no record. Manifest schema 1.0/1.1, the module table record and all other record schemas are unchanged; `themis-pkg` 0.1.0 and `themis-modules` 31 tests are recorded. `tests/packages` records **73/73** cases (including 7 build-record cases); `tests/imports` remains 50/50; check-package validates 12 seed records and 67 probes.
- Distributed runtime THEMIS-DIST-001 0.1.4 at `39c70df`/`a2a231b`: executable-bridge child polling is adaptive — 1 ms for the first four checks after spawn, then at most 5 ms, with every sleep clamped to the remaining deadline (PATCH; record schema 1.0, endpoints, error codes, timeout/cancellation bounds and the 0.1.3 resource contract unchanged). Executable path validation stays at configuration load and the uncanonicalized path is retained with no metadata/symlink-target cache, so removal, chmod or symlink repoint after load is observed at spawn as `DIST-ERR-EXEC` or the new result while the node stays healthy; process isolation, `#![forbid(unsafe_code)]`, no FFI/`dlopen` remain. `tests/distributed` records 49 Python cases and **54 crate tests** (44 unit + 10 integration, including 3 `exec_bridge` tests); measured immediate-exit dispatch median 9.01 ms → 6.02 ms (1.50x), p95 10.8 → 7.5 ms, direct spawn floor 3.84 → 3.83 ms against baseline `2cda6c5` on Apple M4 arm64.
- Compiler build performance (task-56) at `801bc5a`/`a8ef6da`/`79dcb95`: stage0 `themis-build --lib --tir` removes duplicate TIR validation and lowering and the redundant clang probe assembly pass while preserving byte-identical object, IR, provenance, span-table and source-map outputs. On the same clean v0.5.0 selfhost source the stage0 build falls from 36.485 s to 19.759 s (**1.85x**) with peak RSS 1.965 GB → 1.836 GB; the current capture at `79a8e95` (larger R6.6 source) records 20.387 s / 1.909 GB and selfhost stage1 compile 15.777 s (1.10x with the opt2 archive on the same object, byte-identical TIR). `tests/runtime-perf` records **25/25** deterministic checks, including `perf_stage0_build_output_identity`; the preserved same-source captures are `BASELINE-before-task56.json` and `BASELINE-task56-after.json`. Thin LTO was evaluated (19.78 s vs 19.72 s median) and not adopted; PGO was not run. The baseline remains non-normative and archive bytes are repeat-build deterministic only in the recorded environment.
- TCB and assurance refresh: the three design and three seed TCB manifests are refreshed for the changed LLVM source digest `3a0b711896e5acb5a4abd3cb54d7859ea85ca514f976863c35ee11fc156b0de0` and the new TIR-OPT Stage A analyzer source (8 non-recursive files, digest `e3dd3eaae3d8474ba170a4ce90281c140319c7936bbe178d821069bf3b5e66fc`) at `a8ef6da`/`f9812ff`. Native records 147/147 cases with unchanged stable hashes; preservation records 22/22 cases. The E14 V1 mutation campaign is clean at measured revision `a46ea4c0f6ad4a18e07e9bb798ae4c73982f1461` (report commit `ab1bddb`): 129 generated, 129 killed, 0 survived, 0 equivalent; 125/125 declared rules; 311207 ms (156538 / 92894 / 61758); report SHA-256 `a75449db13db5ef8418ecc114fc7a06ff3157e538d10089b12bd73d67fd5e71a`. [DR-ASR-D15](docs/decisions/DR-ASR-D15.md) revision 3 is re-anchored; [THEMIS-POLICY-001](spec/policy/themis-promotion-policy.md) remains 0.0.6 (release-set pin 0.6.0 candidate; rule set, thresholds and formats unchanged).

### Changed

- Companion-artifact inventory at release set 0.6.0: grammar 0.0.40 (grammar v1.3), TIR schema 0.0.10 (no-import V1 emission 0.0.9; import-using TIR 0.0.10), diagnostics registry 0.0.8 (140 codes), ABI 0.6.0 (69 host runtime symbols; 149 bindings; current consumed TIR pin 0.0.9 within accepted window 0.0.7-0.0.10; 22 type kinds / 54 instruction kinds published, 53 consumed), bytecode 0.0.2, preservation 0.0.6 (PATCH; DB-1.0, TIR consumed 0.0.9, bytecode 0.0.2, seeds unchanged), standard library 0.0.9 (367 fixtures), runtime evolution 0.1.0, benchmark 0.0.5, promotion policy 0.0.6 (release-set pin 0.6.0 candidate, E14 re-anchor; no version bump), LSP 0.1.0, registry 0.1.2, distributed runtime 0.1.4 (PATCH; adaptive exec poll), post-V1 language extensions 0.1.0, self-hosted bootstrap 0.7.0 and package manifest 0.2.0 (MINOR; `themis.package_build_record.v1`; manifest schemas 1.0 and 1.1 and module table record unchanged). The six release-set documents and the release-set version move from 0.5.0 to 0.6.0; the build plan moves from 0.0.38 to 0.0.39; the 0.5.0 release record and artifacts remain history.
- General release, roadmap and reference pages align to release set 0.6.0 (2 January 2027): `README.md`, `docs/README.md`, `docs/landing.md`, `docs/feature-roadmap.md`, `docs/technical-roadmap.md`, `docs/manual.md`, `docs/getting-started.md`, `docs/plan/build-plan.md` (plan document 0.0.39), `spec/documentation-index.md` (§1 inventory and §10), `docs/design/post-v1-closure.md` (§13) and the release notes `docs/releases/v0.6.0.md`. The 0.5.0/0.4.0/0.3.0 gate records, revision identities, audit addenda and E14 mutation pins remain as history; the 0.6.0 freeze verification pins are recorded above and in the release notes. The workspace builds 29 release binaries (adds `themis-parallel-analyze`).
- Final verification pins recorded across the release docs: conformance 39/39 suites, 0 failed, 949.2 s at `a46ea4c`; `cargo test --workspace --no-fail-fast` 2235 passed, 0 failed, 0 ignored across 175 test binaries at `a46ea4c`; E14 mutation clean at `a46ea4c` (129/129/0/0; 125/125 rules; 311207 ms; report SHA-256 `a75449db...`; report commit `ab1bddb`); formatting residual declared (`cargo fmt --all --check` is not clean on several new files; no formatting-clean claim). The 0.5.0 pins (37/37, 1028.8 s; 2217/172; `a6a24bf`/`f8dbebd3...`/275856 ms) and 0.4.0/0.3.0 pins remain historical.
- The E14 mutation report and DR-ASR-D15 revision 3 now point at `a46ea4c`; the policy artifact remains 0.0.6 and the six TCB manifests carry the refreshed LLVM/TIR-OPT digests `3a0b7118...`/`e3dd3eaa...`. TIR, verifier, diagnostics, stdlib, native and zero-copy counts are unchanged from 0.5.0 (61 fixtures; 39/39 cases and 352 checks; 150 cases and 140 codes; 367 fixtures; 147/147 native cases; 12/12 zero-copy fixtures); host-runtime 152, VM 35, post 23 crate tests.
- Release-set history preserved: 0.5.0 documentation, `docs/releases/v0.5.0.md`, the 0.5.0 audit addendum in section 11 of [docs/design/post-v1-audit.md](docs/design/post-v1-audit.md), and the `v0.5.0`/`v0.4.0`/`v0.3.0` tags remain unchanged.

### Declared limitations

- Release set 0.6.0 is final at this commit; the annotated tag `v0.6.0` and GitHub release are created by the maintainer after the independent 0.6.0 audit addendum is appended, and `v0.5.0`/`v0.4.0`/`v0.3.0` and all V1 gate records remain unchanged. The release is a MINOR release-set milestone; no new decision record, work package or gate is created.
- Selfhost 0.7.0 limits: `COH-GEN-OVERLAP`, monomorphization caps and const-evaluation budgets, diagnostic-text/exact-span parity, full registered-diagnostics parity, TIR spans/source maps, cross-module duplicate names/imports and interface tables remain open; bounded acceptance corpus only; no full V1 self-hosting claim; stage0 remains the trusted seed.
- R9 limits: C0 is a stage0/clang-built bootstrap tool linked with `libSystem`, not a Tier A0 target; its source front end covers only the documented subset; C0 → C1 compile/audit passes but C1 is the hello application and C1 → C2 fails `COMPILE-FAIL`; the `--compile-only` record is partial (`complete=false`) and is not evidence of a self-compiled compiler; no clean-env compiler self-compile, clean VM, self-contained compiler or C1/C2/C3 fixed point; R9.0–R9.7 remain unimplemented.
- Automatic parallelization limits: Stage A is opt-in and report-only (`auto_spawn: false`, `codegen_enabled: false`); no Stage B auto-spawn/code generation, not wired into `themis-build`, no bounded-loop/bounded-recursion proof, no fixed-range reductions, constants-only i64 checked-arithmetic proof, f64 accepted as total because TIR emits no check; scheduler/default outputs unchanged.
- Package build record limits: the sidecar is unsigned and not embedded in `themis.provenance.json` or ABI-closed `themis.build_provenance.v1`; no later re-verification by the driver; host bindings, toolchain and host environment are not separately bound; object artifact kind is unit-tested only; `--emit-build-record` is rejected for `--check`, prototype/scan workspaces and single-file builds; `--lib --separate` unsupported; no package fields in per-module TIR/object metadata or link-verifier checks; data-only packages omitted from plan `packages`; `themis-interface workspace` does not consume the table; default remains merged and no runtime loader exists. The existing `themis-pkg` 0.1.0 single-module provenance and 0.1.1 build-plan limits still apply.
- Distributed 0.1.4 limits: loopback only; does not execute TIR, bytecode or standard-library modules; memory/jobs/task/thread caps and per-invocation overrides remain unenforced; no TLS or non-loopback networking; no FFI/`dlopen`/in-process native loading; adaptive poll changes observation latency within the unchanged 5 ms steady bound; path validation happens at configuration load and is re-resolved at spawn without metadata caching.
- Performance is non-normative: timings/RSS are environment-dependent and excluded from hashes/provenance; thin LTO was evaluated and not adopted; PGO was not run; SIMD/target-feature changes not adopted; the stage0 build remains clang-dominated (~77% of the optimized 19.8 s profile); stage0 `--memory-limit` is enforced for the driver process by the 50 ms RSS watchdog (exit 70 `RES-E-COMPILER-MEMORY`) and clang/linker children are not sampled; archive bytes are repeat-build identical only in the recorded environment and vary across build environments; no automatic-parallelization, PGO or general zero-copy claim is made.
- Unchanged limits: zero-copy is limited to the declared direct-into paths with host-buffer fallback; V1-in-scope verifier unknown count 0; model-arm benchmark baseline is the deterministic built-in stub; native target is macOS Apple Silicon ARM64 only.
- Audit: the independent 0.5.0 audit addendum is recorded in section 11 of [docs/design/post-v1-audit.md](docs/design/post-v1-audit.md) (commit `3b4bb4b`; audited release commit `1b28e63`; no blocking finding; limits declared) and remains history. The independent 0.6.0 audit addendum is not yet recorded at this commit; reviewer-dev appends it after this release commit and the lead replaces the build-plan lead-update line with the recorded confirmation.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.6.0 |
| Date | 2027-01-02 |
| Change class | MINOR (release-set milestone under THEMIS-VERSION-001 §5.1; no incompatible change to the V1 public surface) |
| Approval | maintainer; annotated tag `v0.6.0` and GitHub release created after the independent 0.6.0 audit addendum is appended |

- Release-set version: 0.6.0. Date: 2027-01-02. Change class: MINOR. Basis: the release-set milestone clause of [THEMIS-VERSION-001 §5.1](spec/compatibility/versioning-policy.md); recorded here as the change record. The MAJOR component stays 0; no 1.0.0 version exists and the project owner approval gate of §9 is unchanged.
- Incompatible changes: none to the V1 subset, decisions, gate conditions, verifier obligations, assurance statuses or thresholds. Companion-artifact changes: THEMIS-SELFHOST-001 moves from 0.6.0 to 0.7.0 (R6.6 continuation; 81/81 typecheck corpus; 7-fragment 385,620-byte aggregate; fixed point TIR `4b6c87a6...`/object `d14f5702...`); THEMIS-PKG-001 moves from 0.1.1 to 0.2.0 (MINOR; adds `themis.package_build_record.v1`; manifest schemas 1.0/1.1 and module-table record unchanged; `themis-pkg` 0.1.0); THEMIS-DIST-001 moves from 0.1.3 to 0.1.4 (PATCH; adaptive exec-bridge poll and path-resolution wording; record schema 1.0 and 0.1.3 resource contract unchanged); the three design and three seed TCB manifests are refreshed for the LLVM source digest `3a0b7118...` and the TIR-OPT Stage A analyzer source digest `e3dd3eaa...` (8 files). The remaining companion artifacts are unchanged as artifact versions: grammar 0.0.40, TIR schema 0.0.10 (54 instruction kinds; no-import V1 emission 0.0.9), diagnostics 0.0.8 (140 codes), ABI 0.6.0 (69 symbols, 149 bindings; consumed TIR pin 0.0.9), preservation 0.0.6 (DB-1.0, TIR consumed 0.0.9, bytecode 0.0.2; seeds unchanged), standard library 0.0.9 (367 fixtures), registry 0.1.2, runtime evolution 0.1.0, benchmark 0.0.5, policy 0.0.6 (release-set pin 0.6.0 candidate; E14 pointers re-anchored; no version bump), LSP 0.1.0, post-V1 language extensions 0.1.0, bytecode 0.0.2.
- Deprecated or removed elements: none.
- Affected specification documents: the six release-set documents move to 0.6.0 and add 0.6.0 revision-history rows: [THEMIS-LANG-LDS-001](spec/language/themis-language-design-spec.md), [THEMIS-ARCH-LANG-001](spec/architecture/themis-architecture-spec.md), [THEMIS-ASSURANCE-SPEC-001](spec/assurance/themis-assurance-spec.md), [THEMIS-TRANSLATION-SPEC-001](spec/translation/themis-translation-spec.md), [THEMIS-INDEX-001](spec/documentation-index.md) (§1 inventory, §10 changes, §11 history) and [THEMIS-VERSION-001](spec/compatibility/versioning-policy.md) (§0, §10, revision history); the non-normative build plan adds its 0.0.39 revision row and the 0.6.0 release record; [THEMIS-SELFHOST-001](spec/selfhost/themis-selfhost-bootstrap.md) moves to 0.7.0, [THEMIS-PKG-001](spec/packaging/themis-package-manifest.md) to 0.2.0 and [THEMIS-DIST-001](spec/distributed/themis-distributed-runtime.md) to 0.1.4 with their revision rows.
- Conformance and gate records: no new gate or acceptance criterion is recorded. Gate records GATE-01 to GATE-16 remain as in the [build plan](docs/plan/build-plan.md); GATE-16 remains the 0.3.0 record at revision `5e0b7e6370dbee59295868286e095ae80abc1324`. Tracked release-set 0.6.0 suite records include imports 50/50 (11 positive, 37 negative and 2 legacy), packages 73/73 (including 7 build-record cases), TIR 61 fixtures (spec corpus 50 positive + 46 negative = 96 files), verifier 39/39 cases (352 checks, 150 crate tests), diagnostics 150 cases (140 codes), registry 55/55 (36 crate tests), distributed 49/49 cases (54 crate tests: 44 unit + 10 integration), stdlib 367/367, zero-copy 12/12, runtime-resources 26 checks, runtime-perf 25/25 deterministic checks, auto-parallel 11 fixtures + 7 CLI checks (9 Rust integration tests), host-runtime 152/152, VM/post/dist 35/23/54 crate tests, native 147/147 (unchanged stable hashes), preservation 22/22, self-contained target 13 cases + driver 13 cases + source 15 cases + audit 45 self-tests + chain 25/25 mock self-tests, selfhost 447/447 (340/340 corpus; R6 checker 81/81; workspace 16/16), and typecheck oracle 81/81. Final release-run evidence at source revision `a46ea4c`: conformance 39/39 suites passed, 0 failed, 949.2 s total; `cargo test --workspace --no-fail-fast` 2235 passed, 0 failed, 0 ignored across 175 test binaries. E14 mutation campaign clean at `a46ea4c` (report commit `ab1bddb`): 129 generated / 129 killed / 0 survived / 0 equivalent, 125/125 declared rules, 311207 ms (156538 / 92894 / 61758), report SHA-256 `a75449db13db5ef8418ecc114fc7a06ff3157e538d10089b12bd73d67fd5e71a`. `cargo fmt --all --check` is not clean on several new files (formatting residual; no formatting-clean claim). The 0.5.0 pins (conformance 37/37, 1028.8 s; cargo 2217/172; E14 `a6a24bf`/`f8dbebd3...`/275856 ms) and 0.4.0/0.3.0 pins (GATE-16 revision `5e0b7e6370dbee59295868286e095ae80abc1324`; cargo 2203/170 and 1995/143; E14 `e2039a1`/`cc5e49a8...`/298859 ms and `06b0ae4d...`/271069 ms) remain historical and are not restated as 0.6.0 measurements.
- OPEN decisions touched: none. The register remains 82 rows, 82 DECIDED and 0 OPEN, with 49 decision records.
- Declared limitations of release set 0.6.0: see the Declared limitations section above, including selfhost 0.7.0 limits, R9 no C1/C2/C3 or clean-env compiler self-compile, Stage A report-only auto-parallelization with no Stage B/auto-spawn, package build-record sidecar limits, dist 0.1.4 loopback/adaptive-poll limits, non-normative performance baseline with LTO/PGO investigation only, unchanged zero-copy/verifier/benchmark/native limits, formatting residual, and the 0.6.0 independent audit addendum pending reviewer.

## [0.5.0] - 2027-01-02

The 0.5.0 release set. Release set 0.5.0 is a MINOR release-set milestone under [THEMIS-VERSION-001 §5.1](spec/compatibility/versioning-policy.md), using the release-set milestone clause: it consolidates the additive work landed after the `v0.4.0` tag while keeping the V1 subset, all V1 decisions, the V1 preservation contract, the V1 promotion scope, every V1 gate condition and the calibrated promotion thresholds unchanged. No new decision record, work package or plan-level gate is created; the decision register remains 82 rows, 82 DECIDED and 0 OPEN with 49 decision records. No 1.0.0 version exists. Release set 0.5.0 is final at this commit; the annotated tag `v0.5.0` and GitHub release are created by the maintainer from this release commit. Final release-engine verification at source revision `a6a24bf` records **37 of 37 conformance suites passed, 0 failed, 1028.8 s total** and `cargo test --workspace --no-fail-fast` **2217 passed, 0 failed, 0 ignored across 172 test binaries**. The E14 mutation campaign is clean at `a6a24bf`: **129 generated / 129 killed / 0 survived / 0 equivalent**, **125/125 declared rules**, **275856 ms** (verifier 132592, TCTL 85432, claim mapping 57814), report SHA-256 `f8dbebd3ae4394ba7a71b22280dc3e113b6c8bcb17a0a648907d28051e6d0fd6` (report commit `f9b935e`). `cargo fmt --all --check` is not clean on several new files; no formatting-clean claim is made.

### Added

- Package-aware workspace build driver and build plan v2 at `c258d9a`: `themis-build --workspace` detects canonical package manifests (schema 1.0 or 1.1), resolves `themis_pkg::module_table::resolve_from_files` with `--lock`/`--store`/`--root-dir` (defaults `<manifest dir>/themis.lock.json`, `<root-dir>/.themis/store`, workspace directory), maps each module to its verified source path with `<package>:<path>` display, checks duplicate IDs and module header `id` against the table (`MOD-ERR-ID-MISMATCH`), and emits canonical JCS `themis.build_plan.v2` with `root` (manifest and content hashes), `lock_hash`, `module_table_hash`, `build_profile`, `link_order`, sorted `packages` and sorted `modules` carrying package/version/content/source/package-path bindings, extracted `interface_hash` and `import_hash` values. `themis.build_plan.v1` is unchanged for prototype-manifest and directory-scan workspaces; `--emit-build-plan` keeps its text projection. `tests/imports` records 50 of 50 cases (11 positive, 37 negative and 2 legacy, including 2 positive package build cases and 5 negative package cases: missing lock, duplicate package module, module/header ID mismatch, tampered store, local_path drift/missing package); `tests/packages` records 66 of 66 cases, including 10 end-to-end driver build, determinism, `local_path`/merged and failure cases. Limits: the plan is not a build-provenance record, object digests and package fields inside per-module TIR/objects are not bound, data-only packages are omitted from plan `packages`, schema 1.1 module entries carry no interface pins, `themis-interface workspace` does not consume the table, the default remains merged, and there is no runtime loader.
- R9 native backend syscall target runtime and Themis-owned driver at `ca00452`: `selfhost/backend/macho_emit.themis` emits a syscall-only target runtime core (startup/argv capture from `LC_MAIN`, `rt_write`, `rt_alloc` via `mmap`, `rt_text_concat`, `rt_argc`, `rt_argv`, `rt_exit`; no libSystem or host-runtime symbol is referenced) and TIR-mode images are 66,560 bytes (64 KiB `__TEXT`, string pool at `0xC000`, `__LINKEDIT` at `0x10000`, 16-page ad-hoc signature). The TIR subset grows with string constants/string pools, `text_len`, `text_concat`, `alloc`/`region_alloc`, `unreachable`, multiple regions/blocks and reserved runtime calls; unsupported TIR fails closed. `tests/selfcontained/run_backend_subset.py` records 13 cases (12 TIR targets plus 1 fail-closed unsupported case), 13 audited artifacts PASS (12 TIR-mode images at 66,560 bytes plus 1 template image at 16,640 bytes) with 0 source findings, and 12 target hashes. The Themis-owned driver (`selfhost/backend/driver_fragment.themis`, `driver_entry.s`, `driver_bindings.json`, `driver_runtime.s`, built by `scripts/build_backend_driver.py`; `themis-driver` 477,088 bytes sha256 `8ad11e3c...` reads up to 1 MiB TIR) passes 13 driver cases (12 audited artifacts) and its 12 supported outputs are byte-identical to the C-harness path. The R9 bootstrap chain verifier (`scripts/run_selfcontained_chain.py`, `2d27957`) records 24/24 mock self-tests only; its real run fails closed with `COMPILE-FAIL` because `macho_emit` lacks the `compile <source> -o <output>` CLI. No `C1`/`C2`/`C3` fixed point, clean-environment compile path or clean VM exists; R9.0–R9.7 remain unimplemented.
- Runtime R3 memory accounting at `ff04900`: the VM accounts module/frame/environment/value memory and fails fast with exit 70 (`RES-E-MEMORY-QUOTA`); `themis-post` accounts environment/frame/value memory and exits 70; `themis-dist` accounts request/result payload memory and maps overrun to `DIST-ERR-RESOURCE` with the node alive; the host runtime adds memory-pressure/swap sampling at task checkpoints (macOS `vm.swapusage`, Linux `/proc/meminfo`, 250 ms cache, unit-tested emergency floor/swap-growth decision) and `try_reserve` for argument/environment copies and handle-table growth. Low-cap memory tests cover VM/post/dist with stdout preservation and zero-drift ledger assertions. `cargo test -p themis-host-runtime` records 152 passing tests; VM/post/dist record 35/23/49 crate tests. Remaining gaps: exact per-allocation tracking and `try_reserve` for VM/post values and maps, post replay traces/task records/report JSON, dist parsed JSON/HTTP buffers and temporary expression values, distributed per-invocation overrides and invocation record fields, real system-memory-pressure tests (the decision is unit-tested; no host-destabilizing test), low-cap soak across VM/post/dist, and the optional budget-aware allocator study or process isolation.
- Optimized host-runtime archive and performance investigation at `a6963c1`/`f4892e0`/`4b824ff`: production host-runtime static archives are built with `-C opt-level=2 -C codegen-units=1` in `compiler/crates/llvm/build.rs` and `scripts/selfhost-bootstrap.sh`; in the recorded environment the archive was repeat-build byte-identical for the fixed `libthemis_host_runtime.a` basename (archive bytes can vary across build environments; 19,663,496 B observed at `a6963c1` and 19,663,504 B at `5da600a`; no absolute cross-environment identity claim), exports the same 69 ABI 0.6.0 `_themis_rt_*` symbols, and shrank from 21,457,168 to 19,663,496 bytes in the recorded environment. `tests/runtime-perf` records 24 of 24 deterministic checks. The non-normative before/after baseline at clean revision `a6963c1` (prior task-24 snapshot kept as `BASELINE-before.json`) records archive-linked scheduler 1.304 s → 1.038 s (1.26x), fallback filesystem read 0.119 s → 0.076 s (1.56x), TCP 0.114 s → 0.097 s (1.17x), TLS 0.488 s → 0.466 s (1.05x), direct filesystem read 0.036 s → 0.034 s (1.07x, effectively parity), allocator churn 0.015 s → 0.0075 s (2.0x on small absolute time), and selfhost stage1 compile 13.23 s → 11.85 s (1.12x) with byte-identical TIR `adfd1b66...`. `tests/native` records 147 of 147 cases; 65 executable hash pins are refreshed at `a6a24bf` while non-executable hashes are unchanged. `lto=fat` is documented as a measured candidate but not adopted; PGO, SIMD/target-feature tuning, async I/O and exec-bridge poll changes are investigation only.
- Selfhost R6.6 traits/impls/coherence and generic-inference slice at `b84a745`: THEMIS-SELFHOST-001 moves from 0.5.0 to 0.6.0. A new `55_r66_traits.themis` fragment adds trait declaration/impl/coherence and generic-inference acceptance with `COH-*`/`TYP-*` diagnostics force-appended and deduplicated; the typecheck corpus grows from 40 to **59 of 59** cases (9 positive, 50 negative; 36 distinct registered codes; 5 positive build/run checks and 4 check-only positives) on both stage1 and stage2. Clean selfhost records: canonical suite **447/447** at `f9b935e` (105 SB-0.1 + 340 full-language corpus + 1 generator check + 1 gate; `RESULTS` committed at `0ae29f0`), full-language corpus **340/340** at `b4e198f` (committed at `87dc24e`), workspace bridge **16/16** at `0ae29f0` (committed at `b4e198f`). Option A generates 7 fragments, **369,295 bytes**, sha256 `7f3dba60deea1c365fef6dbd5774753bd35e8ce3aacf37b1aeddb5f9fb3308b5`. Fixed point: stage1==stage2 TIR **24,810,615 bytes** sha256 `af024902272ea5813f1fe983f9d16c27e70cd1ebecd468d3de42c83c4e26b2de`; stage2==stage3 object sha256 `dcbc015eef8aa4c8632b57dfb6cc964e4ed2836c7efdc0cbb8f1932d43e13ff8`. Declared R6 limits: `COH-ORPHAN` (requires a multi-module build), `COH-GEN-OVERLAP` (generation-reload API not emitted by single-source `themis-check`), trait/impl method body checking, generic record/enum types, monomorphization caps, const-evaluation budgets, diagnostic-text/exact-span parity, full registered-diagnostics parity, TIR spans/source maps and full checker acceptance on the compiler source remain open; no full V1 self-hosting claim.
- Package manifest companion artifact THEMIS-PKG-001 moves from 0.1.0 to 0.1.1 (PATCH, descriptive integration update; 0.1.0 manifest record schemas 1.0 and 1.1 and the `themis.package_module_table.v1` record are unchanged; `themis-pkg` crate stays 0.1.0). Version 0.1.1 records that `themis-build --workspace` consumes `themis_pkg::module_table` for canonical package manifests after lock/MVS (`local_path` development and verified store entries), maps module IDs to resolved sources with `<package>:<path>` display, checks module header IDs (`MOD-ERR-ID-MISMATCH`), and emits `themis.build_plan.v2` with root manifest/content hashes, lock hash, `module_table_hash`, package records, module package/table bindings and extracted interface/import hashes; `themis.build_plan.v1` is unchanged for prototype-manifest and directory-scan workspaces. The PATCH updates the artifact header/schema metadata, driver-integration and out-of-scope/limit sections, adds `PKG-BUILD-01`, and records packages 66/66 (10 driver cases) and imports 50/50 (2 positive and 5 negative package cases); the schema JSON title/description and `check-package.py` metadata checks move to 0.1.1. Retained limits: no build-provenance binding of plan/table/interface/object digests; no package fields in per-module TIR/object metadata or link-verifier checks; data-only packages omitted from plan `packages`; canonical schema 1.1 module entries carry no interface pins; `themis-interface workspace` does not consume the table; default build remains merged; no runtime loader; `--separate` keeps its export subset and `--lib --separate` remains unsupported. `docs/module-imports.md` and `docs/design/package-module-table.md` are updated with the same state; the 0.1.0 publication remains the 0.4.0 history.
- TCB and assurance refresh: the three design and three seed TCB manifests are refreshed for the changed LLVM driver source (`c258d9a`), with `TCB-LLVM-LOWER` / `TCB-LLVM-PASSES` source digest `0eac7bc46b774db9d1c0aa4bed838de1c2be47778ed19743720a443dc808d8ef`. The E14 V1 mutation campaign is re-run cleanly at measured revision `a6a24bf270d839ad80de9378d43d921295f30437` (report commit `f9b935e`): 129 generated, 129 killed, 0 survived, 0 equivalent; 125/125 declared rules; 275856 ms (132592 / 85432 / 57814); report SHA-256 `f8dbebd3ae4394ba7a71b22280dc3e113b6c8bcb17a0a648907d28051e6d0fd6`. [DR-ASR-D15](docs/decisions/DR-ASR-D15.md) revision 3 is re-anchored to this run; [THEMIS-POLICY-001](spec/policy/themis-promotion-policy.md) remains version **0.0.6** (text-only PATCH; release-set pin set to the 0.5.0 candidate; rule set, thresholds and formats unchanged).

### Changed

- Companion-artifact inventory at release set 0.5.0: grammar 0.0.40 (grammar v1.3), TIR schema 0.0.10 (no-import V1 emission 0.0.9; import-using TIR 0.0.10), diagnostics registry 0.0.8 (140 codes), ABI 0.6.0 (69 host runtime symbols; 149 bindings; current consumed TIR pin 0.0.9 within accepted window 0.0.7-0.0.10; 22 type kinds / 54 instruction kinds published, 53 consumed), bytecode 0.0.2, preservation 0.0.6 (PATCH; DB-1.0, TIR consumed 0.0.9, bytecode 0.0.2, seeds unchanged), standard library 0.0.9 (367 fixtures), runtime evolution 0.1.0, benchmark 0.0.5, promotion policy 0.0.6 (release-set pin 0.5.0 candidate, E14 re-anchor; no version bump), LSP 0.1.0, registry 0.1.2, distributed runtime 0.1.3, post-V1 language extensions 0.1.0, self-hosted bootstrap 0.6.0 and package manifest 0.1.1 (PATCH; manifest schemas 1.0 and 1.1; module table record; package-aware driver integration). The six release-set documents and the release-set version move from 0.4.0 to 0.5.0; the build plan moves from 0.0.37 to 0.0.38; the 0.4.0 release record and artifacts remain history.
- General release, roadmap and reference pages align to release set 0.5.0 (2 January 2027): `README.md`, `docs/README.md`, `docs/landing.md`, `docs/feature-roadmap.md`, `docs/technical-roadmap.md`, `docs/manual.md`, `docs/getting-started.md`, `docs/plan/build-plan.md` (plan document 0.0.38), `spec/documentation-index.md` (§1 inventory and §10), `docs/design/post-v1-closure.md` (§12) and the release notes `docs/releases/v0.5.0.md`. The 0.4.0/0.3.0 gate records, revision identities, audit addendum and E14 mutation pins remain as history; the 0.5.0 freeze verification pins are recorded above and in the release notes.
- Final verification pins recorded across the release docs: conformance 37/37 suites, 0 failed, 1028.8 s at `a6a24bf`; `cargo test --workspace --no-fail-fast` 2217 passed, 0 failed, 0 ignored across 172 test binaries at `a6a24bf`; E14 mutation clean at `a6a24bf` (129/129/0/0; 125/125 rules; 275856 ms; report SHA-256 `f8dbebd3...`); formatting residual declared (`cargo fmt --all --check` is not clean on several new files; no formatting-clean claim). The 0.4.0 pins (36/36, 1017.2 s; 2203/170; `e2039a1`/`cc5e49a8...`/298859 ms) and 0.3.0 pins (GATE-16 `5e0b7e63...`; 1995/143; `06b0ae4d...`) remain historical.
- The E14 mutation report and DR-ASR-D15 revision 3 now point at `a6a24bf`; the policy artifact remains 0.0.6 and the six TCB manifests carry the refreshed LLVM digest `0eac7bc4...`. The TIR, verifier, diagnostics, stdlib and zero-copy suites are unchanged from 0.4.0 (61 fixtures; 39/39 cases and 352 checks; 150 cases and 140 codes; 367 fixtures; 12/12 fixtures).

### Declared limitations

- Release set 0.5.0 is final at this commit; the annotated tag `v0.5.0` and GitHub release are created by the maintainer from this release commit, and `v0.4.0`/`v0.3.0` and all V1 gate records remain unchanged. The release is a MINOR release-set milestone; no new decision record, work package or gate is created.
- Package build v2 limits: not a build-provenance record (no binding of plan, module table, interface hashes or object digests); no object digests in the plan; no package fields in per-module TIR/object metadata or link-verifier checks; data-only packages omitted from plan `packages`; schema 1.1 module entries carry no interface pins; `themis-interface workspace` does not consume the table; default remains merged; no runtime loader; `--separate` still excludes generic exports, traits/impls, cross-module function values and third-module provider types; `--lib --separate` unsupported.
- R9 prototype limits: driver is stage0/clang-built with `libSystem` and is not a Tier A0 artifact; no Themis source-to-file driver built without stage0/clang; no `compile <source> -o` CLI; chain verifier real run `COMPILE-FAIL`; no `C1`/`C2`/`C3`, clean-env compile path or clean VM; TIR mode lacks `text_slice`/`text_byte_at`, bytes, records, enums, arrays, match/switch, imports and external calls; mmap-per-allocation with no free/reuse; integer-only normal function arguments; R9.0–R9.7 unimplemented; no self-contained compiler claim.
- Runtime R3 remains partial: exact per-allocation tracking/`try_reserve` for VM/post values and maps, post replay traces/task records/report JSON, dist parsed JSON/HTTP buffers and temporary expression values, distributed per-invocation overrides and invocation record fields, real system-memory-pressure tests, low-cap soak across VM/post/dist, and the budget-aware allocator study or process isolation remain open. R1/R2 remain native-only; the distributed suite's tracked narrative records 47 crate tests before the two R3 resource-memory tests; the current tree records 49.
- Performance baseline is non-normative and environment-dependent; `lto=fat` is a measured archive candidate but not adopted; PGO, SIMD/target-feature tuning, async I/O and exec-bridge poll changes are investigation only; no automatic-parallelization, PGO or general zero-copy claim is made. Stage0 `--memory-limit` is enforced for the driver process by the 50 ms in-process RSS watchdog (exit 70 `RES-E-COMPILER-MEMORY`); clang/linker children are not sampled and per-child admission remains future work.
- Selfhost R6.6 remains bounded: `COH-ORPHAN`, `COH-GEN-OVERLAP`, trait/impl method body checking, generic record/enum types, monomorphization caps, const-evaluation budgets, diagnostic-text/exact-span parity, full registered-diagnostics parity, TIR spans/source maps and full checker acceptance on the compiler source remain open; no full V1 self-hosting claim; stage0 remains the trusted seed.
- Zero-copy is limited to the declared direct-into paths with host-buffer fallback; the V1-in-scope verifier unknown count remains 0; the model-arm benchmark baseline remains the deterministic built-in stub; the native target remains macOS Apple Silicon ARM64 only.
- Audit: the independent 0.4.0 audit addendum is recorded in section 10 of [docs/design/post-v1-audit.md](docs/design/post-v1-audit.md) (commit `6c45e91`; no blocking finding) and remains history. The independent 0.5.0 audit addendum is recorded in section 11 of [docs/design/post-v1-audit.md](docs/design/post-v1-audit.md) (commit `3b4bb4b`; audited release commit `1b28e63`; verification source `a6a24bf`; mutation `a6a24bf`; no blocking finding; limits declared); no pending audit addendum remains.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.5.0 |
| Date | 2027-01-02 |
| Change class | MINOR (release-set milestone under THEMIS-VERSION-001 §5.1; no incompatible change to the V1 public surface) |
| Approval | maintainer; annotated tag `v0.5.0` and GitHub release created from this release commit |

- Release-set version: 0.5.0. Date: 2027-01-02. Change class: MINOR. Basis: the release-set milestone clause of [THEMIS-VERSION-001 §5.1](spec/compatibility/versioning-policy.md); recorded here as the change record. The MAJOR component stays 0; no 1.0.0 version exists and the project owner approval gate of §9 is unchanged.
- Incompatible changes: none to the V1 subset, decisions, gate conditions, verifier obligations, assurance statuses or thresholds. Companion-artifact changes: THEMIS-SELFHOST-001 moves from 0.5.0 to 0.6.0 (bounded R6.6 traits/impls/coherence and generic-inference slice; 59/59 typecheck corpus; clean canonical 447/447, corpus 340/340 and workspace 16/16 records; 7-fragment Option A aggregate 369,295 bytes; fixed point TIR `af024902...`/object `dcbc015e...`), and THEMIS-PKG-001 moves from 0.1.0 to 0.1.1 (PATCH; 0.1.0 manifest record schemas 1.0 and 1.1 and the module-table record are unchanged; driver integration and limits recorded). The remaining companion artifacts are unchanged as artifact versions: grammar 0.0.40, TIR schema 0.0.10 (54 instruction kinds; no-import V1 emission 0.0.9), diagnostics 0.0.8 (140 codes), ABI 0.6.0 (69 symbols, 149 bindings; consumed TIR pin 0.0.9), preservation 0.0.6 (DB-1.0, TIR consumed 0.0.9, bytecode 0.0.2; seeds unchanged), standard library 0.0.9 (367 fixtures), registry 0.1.2, distributed 0.1.3, runtime evolution 0.1.0, benchmark 0.0.5, policy 0.0.6 (release-set pin and E14 pointers updated in place; no version bump), LSP 0.1.0, post-V1 language extensions 0.1.0, bytecode 0.0.2. The three design and three seed TCB manifests are refreshed for the changed LLVM driver source (`c258d9a`; `TCB-LLVM-LOWER`/`TCB-LLVM-PASSES` digest `0eac7bc4...`).
- Deprecated or removed elements: none.
- Affected specification documents: the six release-set documents move to 0.5.0 and add 0.5.0 revision-history rows: [THEMIS-LANG-LDS-001](spec/language/themis-language-design-spec.md), [THEMIS-ARCH-LANG-001](spec/architecture/themis-architecture-spec.md), [THEMIS-ASSURANCE-SPEC-001](spec/assurance/themis-assurance-spec.md), [THEMIS-TRANSLATION-SPEC-001](spec/translation/themis-translation-spec.md), [THEMIS-INDEX-001](spec/documentation-index.md) (§1 inventory, §10 changes, §11 history) and [THEMIS-VERSION-001](spec/compatibility/versioning-policy.md) (§0, §10, revision history); the non-normative build plan adds its 0.0.38 revision row and the 0.5.0 release record; [THEMIS-SELFHOST-001](spec/selfhost/themis-selfhost-bootstrap.md) moves to 0.6.0 with its 0.6.0 revision row.
- Conformance and gate records: no new gate or acceptance criterion is recorded. Gate records GATE-01 to GATE-16 remain as in the [build plan](docs/plan/build-plan.md); GATE-16 remains the 0.3.0 record at revision `5e0b7e6370dbee59295868286e095ae80abc1324`. Tracked release-set 0.5.0 suite records include imports 50/50 (11 positive, 37 negative and 2 legacy), packages 66/66 (including 10 package-aware driver cases), TIR 61 fixtures (spec corpus 50 positive + 46 negative = 96 files), verifier 39/39 cases (352 checks, 150 crate tests), diagnostics 150 cases (140 codes), registry 55/55 (36 crate tests), distributed 49/49 cases (49 crate tests in the current tree; the suite narrative records 47 before the two R3 resource-memory tests), stdlib 367/367, zero-copy 12/12, runtime-resources 26 checks, runtime-perf 24/24 deterministic checks, host-runtime 152/152, VM/post/dist 35/23/49 crate tests, native 147/147 (65 executable hash pins refreshed at `a6a24bf`), self-contained target 13 cases (12 TIR + 1 unsupported), driver 13 cases (12 audited), audit toolkit 45 self-tests plus 24/24 chain-verifier mock self-tests, selfhost 447/447 (340/340 corpus; R6 checker 59/59; workspace bridge 16/16), and typecheck oracle 59/59. Final release-run evidence at source revision `a6a24bf`: conformance 37/37 suites passed, 0 failed, 1028.8 s total; `cargo test --workspace --no-fail-fast` 2217 passed, 0 failed, 0 ignored across 172 test binaries. E14 mutation campaign clean at `a6a24bf`: 129 generated / 129 killed / 0 survived / 0 equivalent, 125/125 declared rules, 275856 ms (verifier 132592, TCTL 85432, claim mapping 57814), report SHA-256 `f8dbebd3ae4394ba7a71b22280dc3e113b6c8bcb17a0a648907d28051e6d0fd6`. `cargo fmt --all --check` is not clean on several new files (formatting residual; no formatting-clean claim). The 0.4.0 pins (conformance 36/36, 1017.2 s; cargo 2203/170; E14 `e2039a1`/`cc5e49a8...`/298859 ms) and 0.3.0 pins (GATE-16 revision `5e0b7e6370dbee59295868286e095ae80abc1324`; cargo 1995/143; E14 report SHA-256 `06b0ae4d05659bd0f90dcf2e0810bd5936a74e820016df77e50d1fa76eea4eaa`) remain historical and are not restated as 0.5.0 measurements.
- OPEN decisions touched: none. The register remains 82 rows, 82 DECIDED and 0 OPEN, with 49 decision records.
- Declared limitations of release set 0.5.0: see the Declared limitations section above, including package build v2/provenance limits, R9 prototype/driver limits with no C1/C2/C3 or clean-env path, partial R3 memory accounting, non-normative performance baseline with LTO/PGO/SIMD/async/exec-bridge investigation only, R6.6 limits (COH-ORPHAN/COH-GEN-OVERLAP/trait bodies/generic nominal types/spans), unchanged zero-copy/verifier/benchmark/native-target limits, formatting residual, and the independent 0.5.0 audit addendum recorded in section 11 of [docs/design/post-v1-audit.md](docs/design/post-v1-audit.md) (commit `3b4bb4b`; audited release commit `1b28e63`; verification source `a6a24bf`; mutation `a6a24bf`; no blocking finding; limits declared).

## [0.4.0] - 2027-01-02

The 0.4.0 release set. Release set 0.4.0 is a MINOR release-set milestone under [THEMIS-VERSION-001 §5.1](spec/compatibility/versioning-policy.md), using the release-set milestone clause: it consolidates the additive work landed after the `v0.3.0` tag while keeping the V1 subset, all V1 decisions, the V1 preservation contract, the V1 promotion scope, every V1 gate condition and the calibrated promotion thresholds unchanged. No new decision record, work package or plan-level gate is created; the decision register remains 82 rows, 82 DECIDED and 0 OPEN with 49 decision records. No 1.0.0 version exists. The release is final at this commit; the annotated tag `v0.4.0` and GitHub release are created by the maintainer from this release commit. Final release-engine verification records 36 of 36 conformance suites passed with 0 failures (1017.2 s total) and `cargo test --workspace --no-fail-fast` 2203 passed, 0 failed, 0 ignored across 170 test binaries, both measured at source revision `a354fa3`; the E14 mutation campaign is clean at `e2039a1` (129 generated, 129 killed, 0 survived, 0 equivalent; 125/125 declared rules; 298859 ms: verifier 150578, TCTL 87883, claim mapping 60380) with report SHA-256 `cc5e49a897bdfe28f3cdfbbad3dd94474954ef62b352dad237a76f68466a6282`. `cargo fmt --all --check` is not clean on several new files; no formatting-clean claim is made.

### Added

- ABI companion artifact THEMIS-ABI-001 moves from 0.5.0 to 0.6.0: the closed host runtime symbol set grows from 61 to 69 symbols and `std/host-bindings.json` records schema `themis.host_bindings` 0.0.2 with 149 bindings. The eight additive symbols are four direct-into reads (`_themis_rt_net_recv_into`, `_themis_rt_net_udp_recv_into`, `_themis_rt_net_resolve_addr_into`, `_themis_rt_fs_dir_name_into`), the explicit checked allocator `_themis_rt_alloc_checked`, and three bootstrap output-sink symbols (`_themis_rt_output_open_path`, `_themis_rt_output_append`, `_themis_rt_output_close`) bound only to `selfhost.compiler`. The 0.5.0 symbols are unchanged.
- TIR companion artifact THEMIS-TIR-SCHEMA-001 moves from 0.0.9 to 0.0.10: schema version and canonical form version 0.0.10, 22 type kinds, 54 instruction kinds (adding `dispatch_external`), 11 switch pattern kinds, 5 terminator kinds, 7 region kinds, 8 declaration kinds, 3 export kinds and 5 import-contract export kinds, plus the `module.imports`, external `module_id` named-type and `dispatch_external` external-reference surface. Validators accept the compatibility window `0.0.7`, `0.0.8`, `0.0.9` and `0.0.10`; the new constructs require 0.0.10 and are rejected in 0.0.7-0.0.9 (TIR-21). V1 no-import modules keep emitting 0.0.9/0.0.9 with unchanged bytes and hashes; only import-using per-module TIR emits 0.0.10/0.0.10. The published fixture corpus is 50 positive + 46 negative = 96 files: TIR-01 to TIR-49 positive (0.0.9, frozen bytes/digests) plus TIR-EXT-01 positive (0.0.10), and TIR-N01 to TIR-N32 negative (0.0.9) plus TIR-EXT-N01 to TIR-EXT-N14 negative (0.0.10); `expected-tir-hashes.json` carries the 0.0.10 top-level tuple with per-fixture canonicalization versions. `python3 scripts/tir_ref.py verify-dir spec/tir/fixtures` reports 50 verified, 46 negative rejected, 0 failures and `--self-test` reports 147 passed. The TIR suite records `ALL 61 FIXTURES PASS` (28 roundtrip, 2 unsupported, 16 negative, 15 external).
- Diagnostics registry moves from 0.0.6 (122 codes) to 0.0.8 (140 codes across 14 categories, schema 1.2): registry 0.0.7 adds the `module` category and 16 `MOD-ERR-*` codes, and 0.0.8 adds `MOD-ERR-INTERFACE-MISMATCH` and `MOD-ERR-INTERFACE-VERSION` for stage 2a interface pins. The diagnostics suite records `ALL 150 CASES PASS` (122 tracked snapshots plus 18 library-only codes).
- Explicit module imports and multi-file workspace builds: `import "STABLE.MODULE.ID" as alias`, qualified references and exported types; module interface extraction (`themis-interface`) and manifest `interface_hash` pins with canonical `themis.module_interface.v1` records (stage 2a); TIR 0.0.10 external references and per-module TIR (stage 2b); per-module objects, deterministic link, link verifier and `themis.build_plan.v1` (`--emit-build-plan-json`) with opt-in `--separate` (stage 2c, `e75659d`); and stage 3a (`bff4c2a`) per-module checking against provider interface records with a broadened separate surface. In stage 3a each reachable module is checked and lowered from its own AST plus stub declarations materialized from direct providers' interfaces, never from merged whole-program type checking or provider bodies; `--separate`/`--emit-module-tir` support non-generic exported functions, records, enums, constants and capabilities (including imported capability grants and cross-module record/enum values). All 9 positive imports workspaces emit validated per-module TIR and build/run via `--separate` with byte-identical objects, executable and build plan across runs and reversed import order. The imports suite records 43 of 43 cases (9 positive, 34 negative). Merged lowering remains the default and plain `--check` still type checks the merged module; generic exported functions, traits/impls, conversion relations, cross-module function values, third-module provider types, `--lib --separate`, external enum layout in per-module TIR and a runtime loader remain unsupported, and binding per-module object digests into build plan/provenance is not yet implemented.
- Package tooling: THEMIS-PKG-001 moves from 0.0.1 to 0.1.0 and publishes manifest record schemas 1.0 and 1.1: schema 1.1 adds an optional sorted `modules` array of `{id, path}` entries while schema 1.0 manifests still parse and schema 1.0 with `modules` is rejected. It publishes the derived `themis.package_module_table.v1` record (root, lock, profile, sorted module records and `table_hash` excluding `resolved_path`), the module ID/path and content-tree coverage rules, module-table failure codes, determinism, the Rust API and the `themis-pkg module-table` command, and adds error codes `PKG-ERR-MODULE-DUPLICATE`, `PKG-ERR-MODULE-MISSING` and `PKG-ERR-PATH-ABSOLUTE`. The schema JSON, `check-package.py` (11 seed records and 47 probes), `example-module-package` and `example-module-evidence` seeds are updated. The packages suite records 56 of 56 cases, including 13 module manifest and table cases and 2 published module seed/check-tool cases. The build driver does not yet consume the table; package imports end to end are not claimed.
- Runtime resource manager wrapper `themis-run` (R0: policy, hardware detection, flags/environment/config precedence, pass-through, exit mapping, wrapper watchdog and run records) and native R1 memory quota (budget/ledger, explicit `_themis_rt_alloc_checked`, implicit-allocation fail-fast exit 70, `THEMIS_RESOURCE_*` parsing, five stdlib allocator rebindings and ABI 0.6.0 bindings). The runtime-resources suite records `ALL 26 CHECKS PASS` for the wrapper and R1 slice.
- Native R2 CPU budget/rate and task/thread admission at revision `363eb07`: `getrusage` CPU accounting with a monotonic-clock fallback, runtime checkpoints and cached host-call checks, a 50 ms monitor, fail-fast exit 71 with `RES-E-CPU-BUDGET`, cooperative CPU-rate throttling, and live-task/thread caps (`THEMIS_RESOURCE_MAX_TASKS`, `THEMIS_RESOURCE_MAX_THREADS`). Task-30/R3 fixes at `99d7c3f` invalidate arena-owned host-buffer handles on `arena_destroy`/`finish_runtime`, enforce the `fs_read` `1..=1_048_576` capacity bound before any read, reject an explicit CPU-budget `0` with `RES-E-CPU-BUDGET-FORMAT` (wrapper writes `auto` for no cap), and mirror `TOTAL_CORES`/`USABLE_CORES` into scheduler configuration. `cargo test -p themis-host-runtime` records 151 passing tests (17 `resource_limits`, 8 `resource_stress`, 10 `zero_copy`, 11 resources unit and 16 scheduler unit tests). The task-32 R3 slice at `faf76e7` adds native low-cap/soak stress (16/17/64 MiB matrix, 15 MiB below-minimum rejection with exit 2, exit 70 implicit fail-fast with preserved stdout and no signal/abort, output-sink charge/refusal and a 400-iteration zero-drift soak), VM and post startup contract validation plus CPU-budget/rate checkpoints (fail-fast exit 71 with `RES-E-CPU-BUDGET`), post detached-task caps from `MAX_TASKS`/`MAX_THREADS`, distributed node startup contract validation and CPU-budget overrun mapped to `DIST-ERR-RESOURCE` without killing the node, and the shared `themis-runner::runtime_contract` module. VM/post/dist crate tests record VM 31, post 19 and dist 47. Full VM/post/dist value/heap memory accounting and implicit memory fail-fast, distributed per-invocation overrides/refusal records, runtime-side memory-pressure/swap checks and extended low-cap/soak matrices remain open R3 gaps.
- Bounded work-stealing application task scheduler: worker pool with per-worker deques, work stealing, join helping, 85 percent default core/memory policy, live-task/queue/memory admission bounds, best-effort macOS affinity and priority, and scheduler logging. Automatic parallelization is not implemented; the post-V1 detached-task runtime remains real-OS-thread-per-task and unchanged.
- Zero-copy direct-into host-buffer reads for ABI 0.6.0: `std.fs.file/file_read_into`, `std.fs.dir/dir_entry_name_into`, `std.net.socket/net_recv_bytes`, `std.net.socket/net_udp_recv_bytes`, `std.net.tls/tls_recv_bytes`, `std.net.dns/dns_resolve_addr` and the HTTP/WebSocket receive paths. The zero-copy suite records 12 of 12 fixtures with `host_buf_allocations=0` and `buf_copy_calls=0`; the 1 MiB network/file cap, host-buffer fallback and caller-uniqueness obligation remain. This is not a general zero-copy claim beyond these paths.
- Remote package registry THEMIS-REG-001 0.1.2 and distributed runtime THEMIS-DIST-001 0.1.3: `--max-connections` admission with default 128 and range 1 to 4096, accept-path HTTP 503 `REG-ERR-OVERLOADED`/`DIST-ERR-OVERLOADED` with `Retry-After: 1`, no handler thread or request parse for over-limit connections, and bounded overload write/drain. The registry suite records 55 of 55 cases with 36 crate tests (33 unit, 2 roundtrip integration and 1 write_timeout). Distribution 0.1.3 adds the runtime resource contract slice: ambient `THEMIS_RESOURCE_*` validation at node startup (invalid values map to `DIST-ERR-USAGE`, exit 2, with the `RES-E-*` code; config errors remain `DIST-ERR-CONFIG`, exit 1), in-process evaluator CPU-budget checkpoints at the first step and every 64 steps with overrun mapped to 422 `DIST-ERR-RESOURCE` (distinct deterministic CPU-budget message, active request removed, node stays alive; the independent 100000-step `DIST-ERR-RESOURCE` budget remains), explicit-rate cooperative checkpoint throttling, and exec-bridge environment inheritance; memory quota/value accounting, jobs/task/thread caps and per-invocation overrides remain unenforced. The distributed suite records 49 of 49 cases with 47 crate tests (41 unit and 6 integration: 2 engine, 2 resource_contract, 1 write_timeout and 1 cancel_helper).
- Standard library THEMIS-STDLIB-001 0.0.9: the tracked suite records 367 of 367 fixtures with 27 modules and 53 conformance IDs. Version 0.0.9 records the ABI 0.6.0 direct-into reads and maps host-buffer `-11` to `STD-E-MEM-01`.
- Compiler resource policy, flags and reports (R1): `themis-build`, `themis-lower`, `themis-check` and `tir-check` accept `--jobs`/`-j`, `--memory-limit` and `--resource-report`, with the 85 percent default policy, 64 MiB minimum, clamps, summary output and `themis.build_resources.v1` reports; a 50 ms in-process RSS watchdog enforces the effective memory budget (explicit or default 85 percent) on each of the four stage0 driver processes, emits `RES-E-COMPILER-MEMORY` and exits 70 with no abort or signal, and reports move to schema 1.1 with the watchdog plan. Residuals: clang/linker children are not sampled, the 50 ms window and asynchronous exit may leave partial outputs or no report, non-macOS/Linux sampling is inactive, and per-child `RLIMIT`/admission, the clang-child budget, the full module-graph scheduler and the default `<output>.resources.json` sidecar remain R2. Workspace `--separate` builds run up to `--jobs` independent module-object workers with byte-identical objects and executable. `tests/runtime-perf` records `ALL 21 CHECKS PASS` for deterministic checks (schema, counters, artifact identity, policy arithmetic, validation, default auto-policy watchdog arming and low-cap clean exit 70 for lower/build/check). The measured baseline at clean revision `1e569b0aa762c1e27dd9880d7c497496cab17967` on Apple M4 / 10 CPU / 16 GiB is recorded as explicitly non-normative in `tests/runtime-perf/BASELINE.*` and `docs/design/runtime-performance-baseline.md` (stage0 lower 3.03 s, stage1 object build 36.24 s, selfhost stage1 compile 17.17 s / 1.63 GB RSS; parallel `--separate` 0.572 s at jobs=1 vs 0.243 s at jobs=3, 2.35x; 262144 explicit scheduler tasks; zero-copy 26,116 vs 10,911 MiB/s (2.39x); 438 TLS handshakes/s; 1 GiB TCP loopback (9,811 MiB/s)). Timings/RSS are environment-dependent run evidence excluded from hashes and provenance, not thresholds. Stage0 `--memory-limit` is enforced for the driver process by the RSS watchdog, not for clang/linker children; single-file stage0 flags do not create parallelism; the full module-graph scheduler, per-child memory admission and the default `<output>.resources.json` sidecar remain future work. No PGO claim is made.
- Self-hosted compiler bootstrap extension R3 to R6: R3 adds capability/grant declarations, attenuation and lexical `capability_revoke`, conversion relations, move/borrow/atomic/slice/Region types, function values and scope regions; R4 adds `export const` and low-level/dispatch coverage plus reviewer fixes; R5 accepts and erases `secret T`/`declassify`/`refine` while honestly rejecting the remaining post-V1 surface; R6.0-R6.5 adds the self-host checker acceptance corpus with registered diagnostic codes (span-free through R6.0-R6.5) and `--json --check`. THEMIS-SELFHOST-001 moves to 0.5.0. The canonical suite records 447 of 447 checks (105 SB-0.1 + 340 full-language corpus + 1 generator check + 1 gate) at revision `c2818d63fd896131c14b44b5a0bb612e51291602`, the full-language corpus records 340 of 340 at `86cbf8cf7f1a97929b8c59ee1e0d133205a09f12`, and both are dirty-tree working records with the clean-tree refresh not completed. The R6 checker acceptance is 40 of 40 (6 positives, 34 negatives) on both stage1 and stage2 (`tests/selfhost/typecheck-corpus/RESULTS-selfhost.md`; stage1 checker sha256 `3e291be65b811d8aa46da3f1931698037bc3b0187578cb0853b6c7382067b86d`), with five positives built and run and one (`positive_scope_task`) check-only because the native backend rejects `CancelToken`; the stage0 oracle records the same 40 of 40. R6.6 traits/impls/generics/coherence, full registered-diagnostics parity, TIR spans/source maps and full checker acceptance on the compiler source remain open; no full V1 self-hosting claim is made.
- Self-host fixed point, Option A and resource flags: stage1==stage2 TIR is 22,917,571 bytes sha256 `adfd1b669eafcbb6d7730ebe4483b45073b5b2d874078ea6ca486709b764f02d`; stage2==stage3 object is sha256 `d78e17175dbe7a998b4875e5f7ad997af25f76c896e1011f919c5e59fcf050a6`; stage1 lowered TIR is 22,259,585 bytes sha256 `232e51b13691d26ab54a168d68189fda536e1712395c23674ce6d781483d465d`; stage1 object is sha256 `5edb7c4ed88569371e43f39f6e67682742d39c0f68c09caa1488cc23f49de169`. Option A generates the aggregate `selfhost/compiler.themis` (321,855 bytes, sha256 `12f277d972f44af80395d856439bf5ce70d823484d90569d995b878f9c9a6db7`, six fragments) from `selfhost/src/` and `ORDER.txt` through `scripts/build_selfhost.py`, with a `--check` gate in both runners. The launcher accepts `--jobs N|auto` and `--memory-limit SIZE|auto`; current-tree self-compile measured stage1 2,034,991,104 bytes peak RSS / 12.778 s and stage2 2,035,040,256 bytes / 12.602 s (~2.04 GB, 12.6-12.8 s).
- R9 native backend subset and independent audit toolkit: the S2/S3 Mach-O emitter in `selfhost/backend/macho_emit.themis` (template mode and TIR subset mode) grew in `ec50dee` to ingest a broader TIR subset: `const` (i64/bool), `let`, integer `binop` and comparisons, unary `not`, local calls with up to 8 arguments and recursion, `return`, `br` and `cond_br` with block arguments; Text/bytes, allocator/arenas, records/enums/arrays/tuples/match/switch, imports and host calls fail closed. `tests/selfcontained/` records 8 cases: 7 supported TIR programs (`ret42`, `arith`, `cmp`, `if`, `call2`, `fib`, `negative`) all exit with the expected status, plus one `unsupported_text` case that fails closed without an artifact; template mode is also checked. All generated artifacts are 16,640-byte signed arm64 Mach-O with no `LC_LOAD_DYLIB` or undefined symbols, valid ad-hoc signatures, deterministic and tamper-rejected; the independent audit toolkit (`scripts/audit-selfcontained.py`, `tests/selfcontained-audit/`) reports 45/45 self-tests, all 8 audited artifacts PASS and the generator/seed boundary FAIL with 32 errors (3 forbidden dylibs, 254 undefined symbols, tool/runtime strings) because the generator still uses the C driver, Rust host runtime, stage0 `themis-build` and clang. C1/C2/C3 fixed-point evidence does not exist; R9.0-R9.7 are not implemented, the emitter is not a general source/TIR compiler (stage0 still produces the TIR input), and no self-contained compiler or full self-hosting claim is made.
- Compiler resource manager R1 and runtime performance documentation: `docs/design/compiler-resource-manager.md` records the stage0 policy/flags/report implementation and its R2 limits; `docs/design/runtime-performance-plan.md` and `docs/design/runtime-performance-baseline.md` record the method and the non-normative measured baseline; `docs/design/package-module-table.md` records the package manifest 1.1 / module table slice and its freeze pins.

### Changed

- Companion-artifact inventory at release set 0.4.0: grammar 0.0.40 (grammar v1.3), TIR schema 0.0.10 (no-import V1 emission 0.0.9; import-using TIR 0.0.10), diagnostics registry 0.0.8 (140 codes), ABI 0.6.0 (69 host runtime symbols; 149 bindings; current consumed TIR pin 0.0.9 within accepted window 0.0.7-0.0.10; current published surface 22 type kinds / 54 instruction kinds, 53 in the consumed 0.0.9 tuple), bytecode 0.0.2, preservation 0.0.6 (PATCH; DB-1.0, TIR consumed 0.0.9, bytecode 0.0.2, seeds unchanged), standard library 0.0.9 (367 fixtures), runtime evolution 0.1.0, benchmark 0.0.5, promotion policy 0.0.6, LSP 0.1.0, registry 0.1.2, distributed runtime 0.1.3, post-V1 language extensions 0.1.0, self-hosted bootstrap 0.5.0 and package manifest 0.1.0 (manifest schemas 1.0 and 1.1; module table record). The six release-set documents and the release-set version move from 0.3.0 to 0.4.0; the 0.3.0 release record and artifacts remain history.
- General release, roadmap and reference pages align to release set 0.4.0 (2 January 2027): `README.md`, `docs/README.md`, `docs/landing.md`, `docs/feature-roadmap.md`, `docs/technical-roadmap.md`, `docs/manual.md`, `docs/getting-started.md`, `docs/plan/build-plan.md` (plan document 0.0.37), `spec/documentation-index.md` (§1 inventory and §10), and the release notes `docs/releases/v0.4.0.md`. The 0.3.0 gate records, revision identities and E14 mutation pins remain as history; the 0.4.0 freeze verification pins are recorded above.
- `docs/design/post-v1-closure.md` PV-4 task wording states that a spawned task runs on a pool worker or a helping joiner (the 0.3.0 measured record was one OS thread per task), and its §11 records the post-0.3.0 runtime/import/selfhost/self-contained status.
- The TIR suite is re-baselined to 61 fixtures, the diagnostics suite to 150 cases and 140 codes, the stdlib suite to 367 fixtures at 0.0.9, the registry suite to 55 cases and 36 crate tests, the distributed suite to 49 cases and 47 crate tests, and the packages suite to 56 cases; the imports suite records 43 cases and `--separate` on all 9 positive workspaces.
- The runtime performance report distinguishes deterministic checks (21/21 in `tests/runtime-perf/RESULTS.*`, including stage0 watchdog checks) from the non-normative measured baseline (`BASELINE.*`), which is excluded from hashes and provenance.
- The selfhost spec and results at `ec50dee` record the bounded launcher check-mode scanning, last `--memory-limit` wins, the 40/40 selfhost R6 evidence and the expanded native backend subset; `a5790e3` passes the ABI 0.6.0 host-bindings manifest in the bootstrap script; `697b69d` makes the no-argument audit wrapper run the 45-check self-test.

- ABI/preservation alignment (B1/B2 corrections): THEMIS-ABI-001 0.6.0 now records the current consumed TIR tuple as the V1 no-import emission `0.0.9` within the accepted `0.0.7`-`0.0.10` window, states that the additive `0.0.10` external-reference constructs (`module.imports`, external `module_id` named types, `dispatch_external`) are outside the ABI record literals fixed by the profile, and records the current published `0.0.10` surface (22 type kinds, 54 instruction kinds; 53 in the consumed `0.0.9` tuple). All current literals remain `0.0.9` (`DW_AT_producer` `Themis TIR 0.0.9`, `module_meta`/`export_table`/span table); schema title/description are `0.6.0` with consumed TIR `0.0.9`; §9.3 records current native evidence (147/147, ABI-01..25 pass) with historical rows preserved and no ABI version bump. THEMIS-PRES-001 is republished as PATCH `0.0.6` (2 January 2027): §8.1 artifact `0.0.6`, subset `DB-1.0`, TIR consumed `0.0.9`, bytecode consumed `0.0.2`; §8.2 requires a TIR tuple in the accepted `0.0.7`-`0.0.10` window equal to the current V1 no-import emission tuple `0.0.9` and places `0.0.10` external constructs outside `DB-1.0`; seed manifests and hashes are unchanged; schema title/description `0.0.6`; revision row added. `tests/preservation` 22/22 and `spec/preservation/check-preservation.py` pass.

### Fixed

- Task-30/R3 runtime fixes at `99d7c3f`: arena-owned host buffers are invalidated before arena blocks are freed (stale `buf_len`/`buf_copy`/`buf_release` return `-1`, never read freed memory); direct-into `fs_read` rejects zero/negative/>1 MiB capacities with `-4` before reading; explicit `THEMIS_RESOURCE_CPU_BUDGET_US=0` is rejected with `RES-E-CPU-BUDGET-FORMAT` and the wrapper writes `auto` for no cap; the resource/scheduler config mirrors whenever shared core variables are present.
- The `mut_ver_13` mutation anchor is kept local after the imports TIR changes (`d5bbc61`), with a regression test; the recorded 0.3.0 E14 campaign pins remain those of 0.3.0.
- Selfhost launcher check-mode scanning is length-bounded and the last `--memory-limit` flag wins; the bootstrap script passes the 0.6.0 host-bindings manifest so `output_append` is not lowered as a stub.

### Declared limitations

- Release set 0.4.0 is final at this commit; the annotated tag `v0.4.0` and GitHub release are created by the maintainer from this release commit, and `v0.3.0` and all V1 gate records remain unchanged. The 0.4.0 release is a MINOR release-set milestone; no new decision record, work package or gate is created.
- The selfhost bootstrap covers the declared SB-0.1 plus R1-R4, R5 IFC/refinement subset and R6.0-R6.5 checker acceptance only; R6.6 traits/impls/generics/coherence, full registered-diagnostics parity, TIR spans/source maps and full checker acceptance on the compiler source remain open. Full V1 self-hosting is not claimed.
- Module imports stage 3a supports non-generic exported functions, records, enums, constants and capabilities on the opt-in `--separate`/`--emit-module-tir` paths; merged lowering remains the default and plain `--check` still type checks the merged module. Generic exported functions, traits/impls, conversion relations, cross-module function values, third-module provider types, `--lib --separate`, external enum layout, a runtime loader, full separate compilation and package/MVS/store integration in the driver are not claimed.
- Package manifest schema 1.1 and `themis.package_module_table.v1` are published in THEMIS-PKG-001 0.1.0 and implemented in `themis-pkg`, covered by the 56-case packages suite; the build driver does not yet consume the table and package imports are not end to end.
- TIR schema 0.0.10 is published with the full schema and fixture corpus; validators accept 0.0.7-0.0.10, import constructs require 0.0.10, and V1 no-import emission stays 0.0.9/0.0.9 with unchanged bytes/hashes. Full external-call effect/capability obligations in the independent verifier remain later work.
- Runtime R1/R2 are native-only, with the task-32 R3 slice covering native low-cap/soak stress and VM/post/dist startup contract validation + CPU-budget checks (post task caps; dist CPU-budget mapping). Full VM/post/dist value/heap accounting and implicit memory fail-fast, distributed per-invocation overrides/refusal records, runtime-side memory-pressure/swap checks and extended low-cap/soak matrices remain open R3 gaps. Stage0 `--memory-limit` is enforced for the driver process by the 50 ms in-process RSS watchdog (exit 70 `RES-E-COMPILER-MEMORY`); clang/linker children are not sampled, and per-child admission/RLIMIT, the full module-graph scheduler and the default sidecar remain future work. Zero-copy is limited to the declared direct-into paths with host-buffer fallback, not a general zero-copy claim. Automatic parallelization and PGO are not claimed.
- The self-contained compiler is a design and native backend prototype only; C1/C2/C3 fixed point does not exist, the generator still depends on the C driver, Rust host runtime, stage0 and clang, R9.0-R9.7 are not implemented, and no self-contained compiler or full self-hosting claim is made.
- The measured performance baseline is non-normative, environment-dependent and not a threshold. Final release-run evidence: conformance 36/36 suites passed, 0 failed, 1017.2 s total and `cargo test --workspace --no-fail-fast` 2203 passed, 0 failed, 0 ignored across 170 test binaries, both at source revision `a354fa3`; E14 mutation campaign clean at `e2039a1` with 129 generated / 129 killed / 0 survived / 0 equivalent, 125/125 declared rules, 298859 ms (verifier 150578, TCTL 87883, claim mapping 60380), report SHA-256 `cc5e49a897bdfe28f3cdfbbad3dd94474954ef62b352dad237a76f68466a6282`. `cargo fmt --all --check` is not clean on several new files; no formatting-clean claim is made. The independent 0.3.0 whole-repo audit remains the recorded audit at [docs/design/post-v1-audit.md](docs/design/post-v1-audit.md); the independent 0.4.0 audit addendum is recorded in section 10 of [docs/design/post-v1-audit.md](docs/design/post-v1-audit.md) (commit `6c45e91`; no blocking finding).

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.4.0 |
| Date | 2027-01-02 |
| Change class | MINOR (release-set milestone under THEMIS-VERSION-001 §5.1; no incompatible change to the V1 public surface) |
| Approval | maintainer; annotated tag `v0.4.0` and GitHub release created from this release commit |

- Release-set version: 0.4.0. Date: 2027-01-02. Change class: MINOR. Basis: the release-set milestone clause of [THEMIS-VERSION-001 §5.1](spec/compatibility/versioning-policy.md); recorded here as the change record. The MAJOR component stays 0; no 1.0.0 version exists and the project owner approval gate of §9 is unchanged.
- Incompatible changes: none to the V1 subset, decisions, gate conditions, verifier obligations, assurance statuses or thresholds. Additive companion-artifact changes: ABI 0.6.0 adds eight host runtime symbols (61→69) and `std/host-bindings.json` moves to 149 bindings; diagnostics 0.0.6→0.0.8 adds the `module` category and 18 codes (140 total); standard library 0.0.8→0.0.9 adds ABI 0.6.0 direct-into reads and maps `-11` to `STD-E-MEM-01`; registry 0.1.1→0.1.2 and distributed 0.1.1→0.1.3 add connection admission and the dist runtime resource contract slice; selfhost 0.2.0→0.5.0 adds the bounded R3-R6 working records; package manifest 0.0.1→0.1.0 publishes record schemas 1.0 and 1.1 and the module-table record; grammar stays 0.0.40. TIR schema moves from 0.0.9 to 0.0.10 (additive MINOR; 54 instruction kinds; 50 positive + 46 negative fixture corpus; validators accept 0.0.7-0.0.10; import constructs require 0.0.10; V1 no-import modules keep emitting 0.0.9/0.0.9 with unchanged hashes; import-using per-module TIR emits 0.0.10/0.0.10). THEMIS-ABI-001 0.6.0 corrects its current consumed TIR pin to the V1 no-import emission 0.0.9 within the accepted 0.0.7-0.0.10 window, states that 0.0.10 external-reference constructs are outside the profile record literals, and records the current published surface (22 type kinds, 54 instruction kinds; 53 in the consumed 0.9 tuple) while preserving historical rows; no ABI version bump. THEMIS-PRES-001 is published as PATCH 0.0.6 (DB-1.0, TIR consumed 0.0.9, bytecode 0.0.2; 0.0.10 external constructs outside DB-1.0; seed manifests/hashes unchanged).
- Deprecated or removed elements: none.
- Affected specification documents: the six release-set documents move to 0.4.0 and add 0.4.0 revision-history rows: [THEMIS-LANG-LDS-001](spec/language/themis-language-design-spec.md), [THEMIS-ARCH-LANG-001](spec/architecture/themis-architecture-spec.md), [THEMIS-ASSURANCE-SPEC-001](spec/assurance/themis-assurance-spec.md), [THEMIS-TRANSLATION-SPEC-001](spec/translation/themis-translation-spec.md), [THEMIS-INDEX-001](spec/documentation-index.md) (§1 inventory, §10 changes, §11 history) and [THEMIS-VERSION-001](spec/compatibility/versioning-policy.md) (§0, §10, revision history); the non-normative build plan adds its 0.0.37 revision row and the 0.4.0 release record. Companion artifacts changed as listed above (ABI 0.6.0 with the B1 current-TIR-pin correction, TIR schema 0.0.10, diagnostics 0.0.8, stdlib 0.0.9, registry 0.1.2, distributed 0.1.3, package manifest 0.1.0, preservation 0.0.6 PATCH, selfhost 0.5.0); LSP 0.1.0, grammar 0.0.40, policy 0.0.6, benchmark 0.0.5, runtime evolution 0.1.0, post-V1 language extensions 0.1.0, bytecode 0.0.2, evidence 0.0.1, report 0.0.1 and agent 0.0.1 are unchanged.
- Conformance and gate records: no new gate or acceptance criterion is recorded. Gate records GATE-01 to GATE-16 remain as in the [build plan](docs/plan/build-plan.md); GATE-16 remains the 0.3.0 record at revision `5e0b7e6370dbee59295868286e095ae80abc1324`. Tracked release-set 0.4.0 suite records include imports 43/43 (9 positive, 34 negative), TIR 61 fixtures (spec corpus 50 positive + 46 negative = 96 files), verifier 39/39 cases (352 checks, 150 crate tests), diagnostics 150 cases (140 codes), packages 56/56, registry 55/55 (36 crate tests), distributed 49/49 (47 crate tests: 41 unit and 6 integration), stdlib 367/367, zero-copy 12/12, runtime-resources 26 checks, runtime-perf 21/21 deterministic checks, host-runtime 151/151 (including 8 `resource_stress` tests), VM/post/dist 31/19/47 crate tests, typecheck oracle 40/40 and selfhost checker 40/40, selfhost 447/447 (340/340 corpus), packages 56/56, and the R9 backend subset 8 cases with 8 audited artifacts PASS and 45 audit self-tests. Final release-run evidence at source revision `a354fa3`: conformance 36/36 suites passed, 0 failed, 1017.2 s total; `cargo test --workspace --no-fail-fast` 2203 passed, 0 failed, 0 ignored across 170 test binaries. E14 mutation campaign clean at `e2039a1`: 129 generated / 129 killed / 0 survived / 0 equivalent, 125/125 declared rules, 298859 ms (verifier 150578, TCTL 87883, claim mapping 60380), report SHA-256 `cc5e49a897bdfe28f3cdfbbad3dd94474954ef62b352dad237a76f68466a6282`. `cargo fmt --all --check` is not clean on several new files (formatting residual; no formatting-clean claim). The 0.3.0 `cargo test` total (1995 passing across 143 test binaries), GATE-16 revision `5e0b7e6370dbee59295868286e095ae80abc1324` and mutation report SHA-256 `06b0ae4d05659bd0f90dcf2e0810bd5936a74e820016df77e50d1fa76eea4eaa` remain historical 0.3.0 pins and are not restated as 0.4.0 measurements.
- OPEN decisions touched: none. The register remains 82 rows, 82 DECIDED and 0 OPEN, with 49 decision records.
- Declared limitations of release set 0.4.0: see the Declared limitations section above, including merged lowering default/no full separate compilation, package driver not wired, native R1/R2 plus the partial R3 slice with heap/per-invocation gaps, no automatic parallelization or PGO, R6.6/diagnostics/span gaps, R9.0-R9.7 unimplemented with no C1/C2/C3 fixed point, non-normative performance baseline, and the 0.3.0 independent audit remaining the recorded whole-repo audit.

## [0.3.0] - 2027-01-01

The post-V1 expansion release set. Release set 0.3.0 is a MINOR release-set milestone under decision [DR-IDX-D34](docs/decisions/DR-IDX-D34.md): it opens the additive, bounded post-V1 track while keeping the V1 subset, all V1 decisions, the V1 preservation contract and the V1 promotion scope unchanged. GATE-16 records the post-V1 expansion with declared limitations; the V1 gates GATE-01 to GATE-15 remain `Passed` and no V1 decision value, acceptance criterion, verifier obligation, assurance status or calibrated mutation threshold changes. No 1.0.0 version exists.

### Added

- Bounded post-V1 language and runtime surfaces under D-34: information-flow control with `secret T` and `declassify`, the bounded `refine T where` and `array T n` fragment, user-defined effect handlers (`effect`, `perform`, `handler ... with`, `resume`), trait specialization (`impl special`), detached tasks, and the post-V1 AST runtime `themis-post-run` (package `themis-post`). Grammar artifact 0.0.40 publishes grammar v1.3 (125 keywords, 11 reserved excluded words); the executed slices, their declared fragments and their limits are recorded in the GATE-16 record and the post-V1 language, static-semantics and runtime design notes. The tracked static-semantics suites record IFC 19 of 19 cases (7 accept, 12 reject, including 2 detached-task fixtures), refinement 41 of 41 and trait specialization 10 of 10; the effect-handler suite records 42 of 42 cases (20 positive, 22 negative), the detached-task suite 28 of 28 cases (14 positive, 14 negative) and `themis-post` 13 crate tests. General dependent types (Pi types, arbitrary term indices, theorem proving), TIR lowering of user effects and full self-hosting are not claimed.
- LSP completion and navigation in `themis-lsp`: `textDocument/completion`, definition, references, documentSymbol, hover and workspace/symbol with UTF-16 position mapping, a symbol index over compiler symbols and tolerant recovery for incomplete source; retained diagnostics parity. The tracked LSP suite records 38 of 38 cases (C01 to C38) and the crate tests 71 passing; companion artifact THEMIS-LSP-001 0.1.0 is published under `spec/lsp/`. Bounded workspace/index limits: JSON nesting depth 256 (`C36`), symlinks inside workspace roots are skipped and roots are canonicalized (`C37`), and the workspace index enforces a 16 MiB total-bytes budget and a 1 MiB per-file budget (`C38`).
- Remote package registry `themis-registry`: loopback HTTP/1.1, content-addressed, token-gated registry with publish, fetch, verify and yank and deterministic `REG-ERR-*` failures; no TLS, non-loopback networking or remote dependency resolution. The tracked registry suite records 52 of 52 cases and the crate tests 32 passing (29 unit and 3 integration); companion artifact THEMIS-REG-001 0.1.1 is published under `spec/registry/`. Bounded limits include a 256-level JSON nesting bound, Host/Origin/Content-Type validation, non-blocking request handling, a separate `--response-timeout-ms` response-write deadline (default 5000 ms, range 1 to 3600000) and a client transport deadline (`--timeout-ms`, default 10000 ms) that starts before connect and bounds connect and the response read, with each request write phase bounded by a write timeout derived from the remaining budget; path validation is applied to registry paths. TLS, non-loopback networking and remote dependency resolution are not claimed.
- Distributed runtime `themis-dist`: loopback nodes with remote dispatch, caller-bound capability tokens, class and rights policy checks, deadlines, cancellation, the deterministic expression evaluator and the process-isolated native executable bridge; it does not execute TIR, bytecode or standard-library modules and is not a cluster scheduler. The tracked distributed suite records 46 of 46 cases with 0 skipped and the crate tests 37 passing (33 unit and 4 integration); companion artifact THEMIS-DIST-001 0.1.1 is published under `spec/distributed/`. Bounded limits include a 256-level JSON nesting bound, Host/Origin/Content-Type validation, child-process kill on exec cancellation, a separate `--response-timeout-ms` response-write deadline (default 5000 ms, range 1 to 3600000) and a client transport deadline (`--client-timeout-ms`, default 10000 ms) that starts before connect and bounds connect and the response read, with each request write phase bounded by a write timeout derived from the remaining budget; it does not execute TIR, bytecode or standard-library modules.
- Bounded self-hosted bootstrap under `selfhost/`, `scripts/selfhost-bootstrap.sh` and `tests/selfhost` for the declared SB-0.1 subset plus the R1/R2 full-language extension (R1: Result, enums, general patterns, Float, general Option and Bytes; R2: const, field assignment, panic, effect lists, arena/alloc, let inference, tuple/array): the canonical suite records 262 of 262 checks (105 SB-0.1 + 156 R1/R2 corpus + 1 gate) and the full-language corpus 156 of 156 checks (14 positive: 12 native and the `bytes_lib`/`arena_alloc_lib` libraries; 8 negatives). Stage1 and stage2 emit byte-identical TIR for `selfhost/compiler.themis` (7,162,329 bytes, sha256 `9abdb3504be77f1abb0915672d808634d442261eecaa40e9e9088d6d4a11369b`); stage2 and stage3 object files are byte-identical (sha256 `6bd135c5f60114c8d2ff143d6faa6a5b1c3ceefd99aec939a8a264d71f2451cd`); stage1_lowered TIR is 6,882,429 bytes (sha256 `dfbb1ae7b328330b43f40831fb484e7fc5528beb5d996c34a19a9b647bd79f37`) and the stage1 object sha256 is `35b31412d0525390ac2653e73c59d8b59311556f6fefb8b0980505a2dd0678be`; the 9-program SB-0.1 corpus and the 14-positive/8-negative R1/R2 corpus exit identically at stage0/stage1/stage2 with stage1/stage2 TIR byte-identical; the declared negative programs are rejected with exit 1 and no output. Stage0-to-stage1 is a declared structural projection for the SB-0.1 corpus (not byte equality); R1/R2 programs are verified by execution agreement, `tir-check` and byte-identical stage1/stage2 TIR. The clean evidence is recorded at canonical-suite revision `8814a865ee31b8a0a07d3dc1ab6c4f975ac78588` (262 of 262 checks) and full-language corpus revision `eb688c745bc1b2e98f20b610c0fa198e910485c8` (156 of 156 checks), both with `working_tree_dirty: false`; the coverage matrix and staged plan are in `docs/design/selfhost-full-language-coverage.md`. The compiler self-build declares a recursion budget of 4,000,000 frames versus the default 1024 for user programs. Only the SB-0.1 + R1/R2 compiler front end is self-hosted; the backend, LLVM, linker, verifier, diagnostics and full V1 language are not, the V1 compiler remains Rust and non-self-hosted, and stage0 remains the trusted seed. R1/R2 is published in THEMIS-SELFHOST-001 0.2.0, a MINOR additive extension of 0.1.0; full V1 self-hosting is not claimed.
- Post-V1 closure evidence audit `tests/post-v1`: 7 of 7 items pass with 99 of 99 checks (TLS provider, Bytes construction/SHA-1/base64/codec encode, host read-back bytes, thread/deadline task runtime, capability class query, `capability_derive` lowering and the process-isolated native executable bridge), recorded in `docs/design/post-v1-closure.md`.
- Capability revocation closure (WP-29 residual): automatic lexical `capability_revoke` is emitted only for straight-line non-composite `attenuate`-derived handles at function, region, task or `scope` exit after pending joins. Handles returned or forwarded through calls, capability-typed call results, branch-derived handles, handles embedded in or extracted through composites, and provisioned root grants are left live and are outside automatic ownership tracking (program lifetime). This closes the earlier "absence of automatic `capability_revoke` emission" limitation; the boundary-grant carrier and the absence of a distinct runtime capability value representation remain recorded limits.
- Standard-library closure refresh: the tracked suite records 363 of 363 fixtures with 27 of 27 modules and 53 of 53 conformance IDs at THEMIS-STDLIB-001 0.0.8. The fixture additions cover automatic lexical `capability_revoke`, real LOAD-02 to LOAD-04 bindings and the new gap-closure cases; the artifact version stays 0.0.8 and its sections 14.4 and 14.5 record the conservative widened capability-revocation wording.
- Decision D-34 recorded as [DR-IDX-D34](docs/decisions/DR-IDX-D34.md); the decision register now counts 82 rows, 82 DECIDED and 0 OPEN with 49 decision records. New build-plan work packages WP-36 to WP-41 and gate GATE-16 are recorded in [docs/plan/build-plan.md](docs/plan/build-plan.md).

### Changed

- Release-set alignment to 0.3.0: the six release-set specification headers (THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001, THEMIS-INDEX-001, THEMIS-VERSION-001) move to 0.3.0; the documentation index header, release-set line, inventory and §10/§11 record the release; the public pages and the documentation hub align to 0.3.0.
- Grammar artifact THEMIS-GRAMMAR-001 moves from 0.0.39 to 0.0.40 (grammar v1.3: 125 keywords, 11 reserved excluded words, the bounded post-V1 syntax surface); five grammar suites pass with 146 positive inputs, 151 negative rejects, 2 ambiguity probes, 146 round-trip inputs and 146 deterministic canonical inputs.
- Companion-artifact inventory records THEMIS-LSP-001 0.1.0, THEMIS-REG-001 0.1.1 and THEMIS-DIST-001 0.1.1 alongside grammar 0.0.40 and the updated promotion policy artifact.
- GATE-11 and GATE-15 re-recorded at release revision `5e0b7e6370dbee59295868286e095ae80abc1324` for release set 0.3.0: GATE-11 records 12 of 12 items with item 11 citing the closed E14 mutation campaign (129 generated / 129 killed / 0 survived / 0 equivalent; 125 of 125 rules fully killed; report SHA-256 `06b0ae4d05659bd0f90dcf2e0810bd5936a74e820016df77e50d1fa76eea4eaa`; thresholds unchanged); GATE-15 retains its declared limitations with the mutation-survivor limitation removed. The 0.2.1 records at revision `531b349` and the 0.2.0 records at `4632291` are kept as history.
- E14 V1 mutation campaign: the 11 surviving mutants are closed by strengthened tests (per-mutant review of `mut_ver_02` found an observable difference through the public `evaluate` boundary, so it is killed rather than excluded); the clean campaign at measured revision `5e0b7e6370dbee59295868286e095ae80abc1324` records 129 generated, 129 killed, 0 survived, 0 equivalent, verifier 57/57 (126636 ms), TCTL 42/42 (86095 ms), claim mapping 30/30 (58320 ms), total 271069 ms, 125 of 125 declared rules fully killed, and report SHA-256 `06b0ae4d05659bd0f90dcf2e0810bd5936a74e820016df77e50d1fa76eea4eaa`. The pins are recorded in [DR-ASR-D15](docs/decisions/DR-ASR-D15.md) revision 3, the annex and [docs/design/mutation-campaign-report.json](docs/design/mutation-campaign-report.json); thresholds are unchanged. Application-code mutation remains DECIDED out of scope for V1.

### Declared limitations

- Release set 0.3.0 remains early design; no 1.0.0 version exists and the project is not production-ready.
- Post-V1 capabilities are bounded slices only: no general dependent types or theorem proving; user-defined effect handlers execute in the post-V1 AST runtime and are not lowered to TIR; the remote registry is loopback-only with no TLS or remote dependency resolution; the distributed runtime is loopback-only and does not execute TIR, bytecode or standard-library modules; the self-hosted bootstrap covers only the declared SB-0.1 + R1/R2 full-language extension compiler front end (stage0 is the trusted seed; stage0-to-stage1 is a structural projection on the SB-0.1 corpus; R1 adds Result, enums, general patterns, Float, general Option and Bytes; R2 adds const, field assignment, panic, effect lists, arena/alloc, let inference, tuple/array; the backend, LLVM, linker, verifier, diagnostics and full V1 language are not self-hosted); LSP navigation is a declared subset with recorded limits. V1 verifier scope limits, the RC11 model-checking depth and ABI `LOAD-01` out-of-fragment limits, the process-isolated native bridge, the absence of a real-model benchmark baseline, the application-code mutation scope and the single macOS Apple Silicon ARM64 native target are retained.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.3.0 |
| Date | 2027-01-01 |
| Change class | MINOR (release-set milestone: post-V1 expansion, new companion artifacts and grammar MINOR) |
| Approval | maintainer |

- Release-set version: 0.3.0. Date: 2027-01-01. Change class: MINOR. Basis: the release-set milestone clause of [THEMIS-VERSION-001 §5.1](spec/compatibility/versioning-policy.md) and the additive post-V1 expansion scope of [DR-IDX-D34](docs/decisions/DR-IDX-D34.md). The MAJOR component stays 0; no 1.0.0 version exists and the project owner approval gate of §9 is unchanged.
- Incompatible changes: grammar artifact THEMIS-GRAMMAR-001 moves from 0.0.39 to 0.0.40 (grammar v1.2 to v1.3): 13 new keywords take the keyword count from 112 to 125 (`refine`, `where`, `secret`, `dependent`, `special`, `detached`, `handler`, `declassify`, `effect`, `with`, `perform`, `resume`, `return`), and seven words leave the reserved excluded list (18 to 11). Existing V1 grammar inputs remain accepted; no V1 production, keyword meaning, TIR field, schema version, ABI entry, standard-library module, error code, record kind, rule id, threshold value or decision value is removed, renamed or changed in meaning.
- New companion artifacts: THEMIS-LSP-001 0.1.0 (`spec/lsp/themis-lsp.md`), THEMIS-REG-001 0.1.1 (`spec/registry/themis-registry.md`), THEMIS-DIST-001 0.1.1 (`spec/distributed/themis-distributed-runtime.md`), THEMIS-POST-LANG-001 0.1.0 (`spec/language/themis-post-v1-extensions.md`) and THEMIS-SELFHOST-001 0.2.0 (`spec/selfhost/themis-selfhost-bootstrap.md`). THEMIS-POLICY-001 is refreshed at 0.0.6 (text-only pin refresh) with release set 0.3.0; its calibrated thresholds, operator set, equivalent-mutant policy, truth table, schema and fixtures are unchanged.
- Companion artifacts: grammar 0.0.40 is the only MINOR bump (grammar 0.0.39 to 0.0.40, described in the incompatible-changes bullet); the existing companion artifacts are unchanged: TIR schema/canonical form 0.0.9, diagnostics registry 0.0.6 (schema 1.2, 122 codes), ABI 0.5.0, bytecode 0.0.2, preservation 0.0.5, standard library 0.0.8, runtime evolution 0.1.0 (record schema 1.1), benchmark 0.0.5, and evidence/report/package/agent artifacts 0.0.1.
- Deprecated or removed elements: none.
- Affected specification documents: the six release-set documents move to 0.3.0 ([THEMIS-LANG-LDS-001](spec/language/themis-language-design-spec.md), [THEMIS-ARCH-LANG-001](spec/architecture/themis-architecture-spec.md), [THEMIS-ASSURANCE-SPEC-001](spec/assurance/themis-assurance-spec.md), [THEMIS-TRANSLATION-SPEC-001](spec/translation/themis-translation-spec.md), [THEMIS-INDEX-001](spec/documentation-index.md), [THEMIS-VERSION-001](spec/compatibility/versioning-policy.md)); the policy artifact is refreshed at 0.0.6 and [DR-ASR-D15](docs/decisions/DR-ASR-D15.md) revision 3 pins are refreshed; the public pages, documentation hub and release records are aligned to 0.3.0.
- Conformance and gate records: GATE-16 records the post-V1 expansion at release set 0.3.0 with declared limitations. The GATE-16 record is captured at revision `5e0b7e6370dbee59295868286e095ae80abc1324`, and GATE-11 and GATE-15 are re-recorded at the same revision; cargo test records 1995 passing tests across 143 test binaries and `cargo fmt --all --check` is clean; the E14 mutation campaign records 129 generated / 129 killed / 0 survived / 0 equivalent at the same revision (report SHA-256 `06b0ae4d05659bd0f90dcf2e0810bd5936a74e820016df77e50d1fa76eea4eaa`, durations 126636 / 86095 / 58320 ms, total 271069 ms), with [DR-ASR-D15](docs/decisions/DR-ASR-D15.md) revision 3 pins refreshed; V1 records: `tests/verify` 38 of 38 cases and 346 checks; LSP 38 of 38 cases (71 crate tests), registry 52 of 52 cases (32 crate tests: 29 unit and 3 integration), distributed 46 of 46 cases (37 crate tests: 33 unit and 4 integration), IFC 19 of 19, refinement 41 of 41, specialization 10 of 10, effect handlers 42 of 42 (20 positive, 22 negative; `themis-post` 13 tests), detached tasks 28 of 28 (14 positive, 14 negative), self-hosted bootstrap 262 of 262 checks (105 SB-0.1 + 156 R1/R2 corpus + 1 gate; full-language corpus 156 of 156: 14 positive and 8 negative), standard library 363 of 363 fixtures (27 modules, 53 conformance IDs at THEMIS-STDLIB-001 0.0.8), post-V1 closure audit 7 of 7 items and 99 of 99 checks; all 28 conformance suites pass at the recorded release tree.
- OPEN decisions touched: none. The register counts 82 rows, 82 DECIDED and 0 OPEN, with 49 decision records; D-34 is recorded in [DR-IDX-D34](docs/decisions/DR-IDX-D34.md).
- Declared limitations of release set 0.3.0: bounded post-V1 language and runtime slices only (no general dependent types or theorem proving; user-defined effect handlers execute in the post-V1 AST runtime and are not lowered to TIR; refinement/dependent and specialization cover the declared cases; self-hosted bootstrap covers only the SB-0.1 + R1/R2 full-language extension subset and does not self-host the backend, LLVM, linker, verifier or full V1 language; the R1/R2 register/effect/slice and type/borrow and diagnostics/span tiers beyond R2 remain declared gaps in the coverage matrix); loopback-only registry and distributed runtime with no TLS, non-loopback access or remote dependency resolution, and no TIR/bytecode/stdlib execution in the distributed runtime; LSP subset limits (256-level JSON depth, workspace symlinks skipped with canonical roots, 16 MiB total and 1 MiB per-file budgets); retained V1 verifier scope limits that are out-of-subset/out-of-fragment (non-`tree_borrows` aliasing; `unsupported_construct`; uninhabited `call_indirect` dispatch; composite capability provenance; `proof_rejected` internal consistency), accepted RC11 model-checking depth and ABI `LOAD-01` limits, no real-language-model benchmark baseline (the model-arm baseline is the deterministic stub), the process-isolated native executable bridge of THEMIS-REVEVO-001 §9.3 item 8, application-code mutation out of V1 scope, and the single macOS Apple Silicon ARM64 native target.

## [0.2.1] - 2027-01-01

The WP-32 pass-3 verifier closure release set. Release set 0.2.1 is a PATCH, compatible release on branch `wp32-closure`: GATE-11 and GATE-15 are re-recorded at revision `531b349`: GATE-15 with the V1-in-scope verifier unknown count = 0, the tracked verifier suite at 38 of 38 cases and 346 checks with 150 verifier crate tests, and GATE-11 with the pass-3 campaign evidence (12 of 12 items unchanged); the E14 mutation campaign pins are re-anchored after the pass-3 re-run with counts, survivors, scores and thresholds unchanged. No companion-artifact public surface changes; the promotion policy text is refreshed at 0.0.5. Release set 0.2.0 and its records remain history. No 1.0.0 version exists.

### Added

- WP-32 pass-3 verifier closure: the independent verifier now analyzes `low_level` functions with the same canonical-TIR rules (only `unsupported_construct`, the `load`/`unload` boundary, remains unknown); an unresolved `call`/`dispatch` is a structural TIR-22 failure; `call_indirect` with a statically known `fn` type resolves all matching module functions for effects, required rights and concurrency, with zero matching functions the explicit out-of-fragment unknown; capability provenance is followed through `move`, block parameters, capability-returning calls, locally constructed composites and field/payload extraction; the scope timeout in seconds is modeled. Ruleset identity is unchanged: `themis-verify.obligations.v3` 0.2.0 with no rule id added, removed or renamed.

### Changed

- GATE-11 and GATE-15 re-recorded at revision `531b349` for release set 0.2.1: GATE-15 has the V1-in-scope verifier unknown count = 0, `tests/verify` 38 of 38 cases and 346 checks and `cargo test -p themis-verify` 150 tests; GATE-11 has the pass-3 mutation-campaign evidence (12 of 12 items unchanged); `cargo test` records 1846 passing tests; all 19 conformance suites pass. The 0.2.0 GATE-11 and GATE-15 records at revision `4632291` are kept as history.
- Declared limitations of GATE-15 are restated: the remaining conditions that can produce `unknown` are explicitly out-of-subset or out-of-fragment — non-`tree_borrows` aliasing; `unsupported_construct` in `VR-RGN`, `VR-EFF`, `VR-CAP` and `VR-ERR`; an uninhabited `call_indirect` `fn` type matching zero module functions; capability components carried through composite arguments or call results; and `proof_rejected:<code>` internal proof-checker consistency. Accepted verification-depth and fragment limitations are RC11 model-checking depth (with the low-level-only policy for `relaxed` accesses) and the ABI `LOAD-01` object-file contract. GATE-15 remains `Passed` with declared limitations (including no real-model benchmark baseline, the THEMIS-REVEVO-001 §9.3 item 8 process-isolated bridge, the 11 mutation survivors remaining suite-strengthening work with `mut_ver_02` an equivalence candidate requiring per-mutant review, and the application-code mutation scope out of V1); GATE-14's residual WP-22/WP-23 decisions and absence of automatic `capability_revoke` emission stand.
- E14 mutation campaign re-run after verifier pass 3: measured revision `0d3607c18b039f87ef2b8a4d84ca7724d81aae48`, tracked report SHA-256 `be2351709846cb0a31216b0fc8291d7ff61c3110bd75316116dee54fb3cf580d`, class durations 125484 / 118780 / 91212 ms (total 335508 ms). Counts, scores and survivors are unchanged (129 generated, 118 killed, 11 survived, 0 equivalent; verifier 56/57, TCTL 37/42, claim mapping 25/30; 125 of 125 declared rules covered); the calibrated thresholds are unchanged. [DR-ASR-D15](docs/decisions/DR-ASR-D15.md) revision 3 pins are refreshed at document version 0.0.4.
- Promotion policy artifact [THEMIS-POLICY-001](spec/policy/themis-promotion-policy.md) 0.0.5 (PATCH, text-only): §14.2 and the §15.2 calibration limitation cite the re-anchored campaign pins; calibrated thresholds, operator set, equivalent-mutant policy, truth table, schema and fixtures are unchanged.
- Release set and specification headers: the six normative documents ([THEMIS-LANG-LDS-001](spec/language/themis-language-design-spec.md), [THEMIS-ARCH-LANG-001](spec/architecture/themis-architecture-spec.md), [THEMIS-ASSURANCE-SPEC-001](spec/assurance/themis-assurance-spec.md), [THEMIS-TRANSLATION-SPEC-001](spec/translation/themis-translation-spec.md), [THEMIS-INDEX-001](spec/documentation-index.md) and [THEMIS-VERSION-001](spec/compatibility/versioning-policy.md)) move to 0.2.1 with 0.2.1 revision rows; the Index release-set line and §1 inventory record 0.2.1, with §10 and §11 recording the release; the policy row records 0.0.5. The decision register still counts 81 rows, 81 DECIDED and 0 OPEN with 48 records.
- Documentation aligned to release set 0.2.1: [README.md](README.md), [docs/README.md](docs/README.md), [docs/landing.md](docs/landing.md), [docs/feature-roadmap.md](docs/feature-roadmap.md), [docs/technical-roadmap.md](docs/technical-roadmap.md), [docs/getting-started.md](docs/getting-started.md) and [docs/manual.md](docs/manual.md) record the PATCH release, GATE-15 re-recorded at revision `531b349`, the V1-in-scope verifier unknown count 0, tests/verify 38 cases / 346 checks / 150 verifier crate tests, and the re-anchored mutation campaign pins; the 0.1.0 and 0.2.0 records are kept as history.

### Fixed

- Verifier pass 3 closes the remaining V1-in-scope `unknown` triggers: `low_level` functions are analyzed with the same rules; unresolved `call`/`dispatch` targets are structural TIR-22 failures; `call_indirect` with a statically known `fn` type resolves all matching module functions for effect inclusion, required rights and concurrency; capability provenance through `move`, block parameters, capability-returning calls, local composites and field/payload extraction is followed; scope timeout seconds are modeled. The ruleset identity and rule ids are unchanged.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.2.1 |
| Date | 2027-01-01 |
| Change class | PATCH (compatible; verifier pass-3 closure, mutation campaign re-anchor and release-set alignment) |
| Approval | maintainer |

- Release-set version: 0.2.1. Date: 2027-01-01. Change class: PATCH. Basis: compatible change without an incompatible public-surface change under [THEMIS-VERSION-001 §5.1](spec/compatibility/versioning-policy.md). The MAJOR component stays 0; no 1.0.0 version exists and the project owner approval gate of §9 is unchanged.
- Incompatible changes: none. No grammar production, keyword, TIR field, schema version, ABI entry, standard-library module, error code, record kind, rule id, threshold value or decision value is removed, renamed or changed in meaning. The verifier ruleset identity remains `themis-verify.obligations.v3` 0.2.0 with no rule id added, removed or renamed.
- Companion artifacts: grammar 0.0.39, TIR schema/canonical form 0.0.9, diagnostics registry 0.0.6 (schema 1.2, 122 codes), ABI 0.5.0, bytecode 0.0.2, preservation 0.0.5, standard library 0.0.8, runtime evolution 0.1.0 (record schema 1.1), benchmark 0.0.5 and evidence/report/package/agent artifacts 0.0.1 are unchanged. Promotion policy [THEMIS-POLICY-001](spec/policy/themis-promotion-policy.md) is refreshed at 0.0.5 (PATCH, text-only) to cite the re-anchored campaign pins; its calibrated thresholds, operator set, equivalent-mutant policy, truth table, schema and fixtures are unchanged.
- Deprecated or removed elements: none.
- Affected specification documents: the six release-set documents at 0.2.1 ([THEMIS-LANG-LDS-001](spec/language/themis-language-design-spec.md), [THEMIS-ARCH-LANG-001](spec/architecture/themis-architecture-spec.md), [THEMIS-ASSURANCE-SPEC-001](spec/assurance/themis-assurance-spec.md), [THEMIS-TRANSLATION-SPEC-001](spec/translation/themis-translation-spec.md), [THEMIS-INDEX-001](spec/documentation-index.md), [THEMIS-VERSION-001](spec/compatibility/versioning-policy.md)) and [THEMIS-POLICY-001](spec/policy/themis-promotion-policy.md) 0.0.5; [DR-ASR-D15](docs/decisions/DR-ASR-D15.md) revision 3 pins are refreshed; the public pages and the documentation hub are aligned to 0.2.1.
- Conformance test IDs and acceptance criteria: GATE-11 re-recorded at revision `531b349` with 12 of 12 assurance items (campaign report SHA-256 `be2351709846cb0a31216b0fc8291d7ff61c3110bd75316116dee54fb3cf580d`, measured revision `0d3607c18b039f87ef2b8a4d84ca7724d81aae48`, thresholds unchanged) and GATE-15 re-recorded at the same revision with `tests/verify` 38 of 38 cases (346 checks) and `cargo test -p themis-verify` 150 tests; `cargo test` records 1846 passing tests; all 19 conformance suites pass (grammar 5 suites, type 104, TIR 46, diagnostics 132, ownership 60, effects 28, errors 37, native 147, preservation 22, packages 41, assurance 35, translator 51, policy 38, agent 52, bench 28, runtime-evolution 58, LSP 24, standard library 358, verifier 38); `scripts/check-docs.py` 12 rules; the DCO check `scripts/check-dco.py`.
- OPEN decisions touched: none. The register counts 81 rows, 81 DECIDED and 0 OPEN, with 48 decision records. [DR-ASR-D15](docs/decisions/DR-ASR-D15.md) revision 3 (document version 0.0.4) has its campaign pins refreshed at the pass-3 re-run with counts, scores, survivors and thresholds unchanged.
- Declared limitations of release set 0.2.1: the 11 mutation survivors remain suite-strengthening work (`mut_ver_02` is an equivalence candidate requiring per-mutant review; test evidence is `tested` only); verifier scope limits that are out-of-subset or out-of-fragment classifications, not V1-in-scope unknowns (non-`tree_borrows` aliasing; `unsupported_construct`, the `load`/`unload` boundary; an uninhabited `call_indirect` `fn` type matching zero module functions; capability components carried through composite arguments or call results; `proof_rejected` internal proof-checker consistency) and accepted verification-depth and fragment limitations (RC11 model-checking depth and the ABI `LOAD-01` object-file contract); no real-language-model benchmark baseline (the schema 2.0 model-arm baseline is the deterministic stub); the process-isolated native executable bridge of THEMIS-REVEVO-001 §9.3 item 8; application-code mutation out of scope for V1; the GATE-14 residual WP-22/WP-23 design decisions and the absence of automatic `capability_revoke` emission (revocation is explicit through the runtime symbol); and the native target macOS Apple Silicon ARM64 only.

## [0.2.0] - 2027-01-01

The V1.1/V1.2 closure release set. Release set 0.2.0 consolidates the additive V1.1 and V1.2 closure tracks into one release: all fifteen gates GATE-01 to GATE-15 are `Passed` at revision `4632291` (GATE-15 with declared limitations), the closure work packages WP-26 to WP-30 (V1.1) and WP-31 to WP-35 (V1.2) are complete, and the 0.1.0 V1 release facts in `[0.1.0]` remain history. The release set moves from 0.1.0 to 0.2.0 as a MINOR release under the release-set milestone clause of [THEMIS-VERSION-001 §5.1](spec/compatibility/versioning-policy.md), recorded in the compatibility record below. The MAJOR component stays 0; no 1.0.0 version exists and the project owner approval gate of THEMIS-VERSION-001 §9 is unchanged. The closure carries incompatible companion-artifact changes in the grammar (new keyword `requires`), TIR (schema 0.0.9), ABI (host runtime symbol set) and standard library (0.0.8), recorded below. The decision register counts 81 rows, 81 DECIDED and 0 OPEN, with 48 decision records.

### Added

- Decision record [DR-LDS-D32](docs/decisions/DR-LDS-D32.md) (decision `D-32`): the standard-library delivery is a normative V1 acceptance criterion. [THEMIS-LANG-LDS-001 §20](spec/language/themis-language-design-spec.md) gains AC-15, [THEMIS-ARCH-LANG-001 §20](spec/architecture/themis-architecture-spec.md) gains criterion 11, and GATE-13 becomes the normative standard-library gate; GATE-09 and GATE-10 are re-recorded at the V1.1 revision with 15 and 11 criteria.
- Decision record [DR-LDS-D33](docs/decisions/DR-LDS-D33.md) (decision `D-33`): the grammar-selection measurement scope is fixed permanently. GATE-02 keeps syntax-surface metrics for all six candidate families and semantic metrics on the selected candidate C2 only; the per-family semantic metric obligation for the five rejected candidates is retired and `BP-CHG-01` becomes the permanent GATE-02 definition; GATE-02 is re-recorded under that scope.
- Public work package `WP-26` (editor language server) and gates `GATE-14` (V1.1) and `GATE-15` (V1.2) in the [build plan](docs/plan/build-plan.md); the `themis-lsp` 0.0.1 diagnostic server records 24 of 24 conformance cases and the editor-integration rows of the [feature roadmap](docs/feature-roadmap.md) record the implemented and planned rows.
- **WP-27 language and runtime prerequisites.** TIR schema 0.0.9 and canonical form 0.0.9 ([THEMIS-TIR-SCHEMA-001](spec/tir/themis-tir-schema.md)): 53 instruction kinds after adding `bytes_from_text`, `text_from_bytes`, `bytes_eq`, `fn_ref`, `call_indirect` and `byte_text`, plus an optional `requires` right list on `grant` capability arguments (unique, canonical order `read`/`write`/`call`/`attenuate`); 49 positive and 32 negative fixtures re-baselined. Grammar artifact 0.0.39 ([THEMIS-GRAMMAR-001](spec/grammar/themis-grammar-v1.md), grammar v1.2, 112 keywords) adds the keyword `requires` and the `grant_requires` production `grant c: capability CAP requires RIGHT (, RIGHT)*`; the grammar conformance suites pass with 141 positive and 144 negative inputs. Diagnostics registry 0.0.6 ([THEMIS-DIAG-REG-001](spec/diagnostics/themis-diagnostics-registry.md), schema 1.2, 122 codes) adds `CAP-RIGHT-ABSENT`, enforced by the type checker. The host task runtime gains real thread execution, child-failure propagation and the deadline setter.
- **WP-28 network closure.** ABI artifact [THEMIS-ABI-001](spec/abi/themis-abi-arm64.md) 0.5.0 extends the closed host runtime symbol set from 47 to 61 symbols with the portable host-buffer convention (`_themis_rt_buf_len`, `_themis_rt_buf_copy`, `_themis_rt_buf_release`) and its receive, file-read and directory-name producers, a real TLS 1.2 provider on macOS Security.framework for `tls_handshake` and `tls_accept` (certificate verification by default against explicit anchors, explicit opt-in disable, server-name policy), the in-process loopback TLS peer `tls_loopback`, DNS address formatting `net_resolve_addr`, the task deadline `task_set_deadline` and the runtime capability symbols `capability_class`, `capability_derive` and `capability_revoke`. The host-bindings table `std/host-bindings.json` records 137 bindings at ABI 0.5.0; the host runtime and the network modules are updated; the standard-library suite records 358 of 358 fixtures at THEMIS-STDLIB-001 0.0.8.
- **WP-29 system and Agent SDK closure.** Filesystem byte reads, process signal delivery, crypto `Bytes` entry points, `Bytes` equality, task deadlines, Agent SDK handler function values, typed input records and lists, clock-based invocation timeout, the capability right checks (`CAP-RIGHT-ABSENT`), runtime attenuation and revocation with the capability class query (ABI 0.5.0 `capability_derive`, `capability_revoke`, `capability_class`) and first-class handler function values in `std.http.router` and `std.http.middleware`; fixtures under `tests/stdlib/modules/` pass inside the 358 of 358 recorded run.
- **WP-31 native execution closure.** `themis-build` accepts `--opt O0` (default), `O1` and `O2`; each level's pass set is declared in the build record and in the three TCB manifests (`TCB-LLVM-PASSES`). The linked Mach-O executable is byte-reproducible (`provenance.reproducible` and `build.json.reproducible_binary` are `true`). The native suite records 147 of 147 cases: 22 e2e (including the canonical TIR row), 45 opt, 26 ABI, 10 debug, 4 provenance, 3 negative, 35 WP-12 and 2 WP-27 three-path cases. `DB-1.0` is reached: [THEMIS-PRESERVATION-AND-TCB-001](spec/preservation/themis-preservation-and-tcb.md) 0.0.5, [THEMIS-BYTECODE-001](spec/bytecode/themis-bytecode.md) 0.0.2 (DB-1.0 type tokens and opcodes), and the reference evaluator, VM path and native path agree on the WP-27 constructs.
- **WP-32 verifier coverage closure.** The independent verifier moves to ruleset `themis-verify.obligations.v3` 0.2.0 over TIR 0.0.9, reports all 11 obligation ids with `VR-EXH` and `VR-ABI` re-derived semantically, and accepts the TIR 0.0.9 kinds (`requires`, bytes primitives, `fn_ref`, `call_indirect`, `byte_text`). The new tracked conformance suite [`tests/verify`](tests/verify/RESULTS.md) records 31 of 31 cases and 279 checks, and `cargo test -p themis-verify` records 141 passing tests. [The verifier release record](docs/design/verifier-release-record.md) publishes the rule table and coverage matrix with the residual `unknown` triggers by design; the fuzz report is updated.
- **WP-33 benchmark and mutation closure.** Benchmark artifact [THEMIS-BENCH-001](spec/benchmark/themis-benchmark.md) 0.0.5 adds report schema 2.0 and the `model_runner_arm` external runner protocol (`--model-runner <cmd>`, `themis-bench-runner-v1`) with a built-in deterministic stub for CI; the benchmark suite records 28 of 28 cases. The recorded model-arm baseline is the stub, **not a real language-model baseline**; a real-model baseline is not measured (declared limitation: no model credentials). The expanded E14 V1 mutation campaign records 129 mutants generated, 118 killed, 11 survived and 0 equivalent, covering 125 of 125 declared rules of the three V1 target classes; the calibrated thresholds are unchanged and application-code mutation is DECIDED out of scope for V1. [DR-ASR-D15](docs/decisions/DR-ASR-D15.md) revision 3 (document version 0.0.4) and [DR-LDS-O15](docs/decisions/DR-LDS-O15.md) revision 2 (document version 0.0.3) are recorded; the mutation campaign report is [docs/design/mutation-campaign-report.json](docs/design/mutation-campaign-report.json).
- **WP-34 runtime evolution closure.** Runtime artifact [THEMIS-REVEVO-001](spec/runtime/themis-runtime-evolution.md) 0.1.0 (record schema 1.1) registers the runtime-side `aot_native` loader for L0 to L3, adds the optional manifest `field_layout` member and entry-by-entry `LOAD-05` field-layout detection, and executes `LOAD-02` to `LOAD-04` on the native path. The runtime-evolution suite records 58 of 58 cases and 537 checks, including a real LLVM-built executable scenario through the native executable bridge; the DECIDED limitation of §9.3 item 8 stands (process-isolated bridge, nullary `i64` entry points, no in-process Mach-O loading).
- **WP-35 grammar-selection measurement scope.** Decision [DR-LDS-D33](docs/decisions/DR-LDS-D33.md) and the permanent GATE-02 definition; the GATE-02 re-record at revision `4632291` cites the Stage 0 syntax metrics for all six candidate families and the C2 semantic metrics.
- Promotion policy artifact [THEMIS-POLICY-001](spec/policy/themis-promotion-policy.md) 0.0.4 records the [DR-ASR-D15](docs/decisions/DR-ASR-D15.md) revision 3 campaign narrative and source digest; the calibrated thresholds are unchanged.

### Changed

- **Release set and specification headers.** The `Version` header of the six normative documents ([THEMIS-LANG-LDS-001](spec/language/themis-language-design-spec.md), [THEMIS-ARCH-LANG-001](spec/architecture/themis-architecture-spec.md), [THEMIS-ASSURANCE-SPEC-001](spec/assurance/themis-assurance-spec.md), [THEMIS-TRANSLATION-SPEC-001](spec/translation/themis-translation-spec.md), [THEMIS-INDEX-001](spec/documentation-index.md) and [THEMIS-VERSION-001](spec/compatibility/versioning-policy.md)) moves to 0.2.0; the Documentation Index release-set line and §1 inventory record 0.2.0; each document records its 0.2.0 revision row; the companion-artifact versions are aligned in the Index to grammar 0.0.39, diagnostics 0.0.6, TIR 0.0.9, bytecode 0.0.2, ABI 0.5.0, preservation 0.0.5, standard library 0.0.8, runtime evolution 0.1.0, benchmark 0.0.5 and promotion policy 0.0.4; the Index records 81 register rows, 81 DECIDED and 0 OPEN with 48 decision records.
- Closed build plan open item `BP-Q-09` by decision `D-32` and open item `BP-Q-11` by the landed language-prerequisite cards (`c2e852d`, `ed649a3`, `b1e07fc`); the build plan records the V1.1/V1.2 closure work packages and the `GATE-14`/`GATE-15` gate records at revision `4632291`.
- Closed the contribution-process open items: [CONTRIBUTING.md](CONTRIBUTING.md) records the `spec/` review and approval rule, the issue triage process and response times, and the scope of automated checks; [GOVERNANCE.md](GOVERNANCE.md) records the maintainer appointment and removal process; [SECURITY.md](SECURITY.md) updates the supported-version statement and the security response commitment.
- [THEMIS-LANG-LDS-001 §1, §19.1 and §20 AC-12](spec/language/themis-language-design-spec.md) align to [DR-LDS-O15](docs/decisions/DR-LDS-O15.md) revision 2: the oracle pins move to TIR 0.0.9 and verifier ruleset v3 0.2.0, the seed-1 baseline is `report_content_hash` `b1f599bd4e30fb8ce4347d7fd178726b737907d4cadec357603d6fad8e210aa4` (seed-2 `db49608f38829559d4b7699cc175bfc5481c5edd73eed47bf8eb7a01ca88ffcc`, seed-3 `530b977e160eca76e373411a72792679e173d88712789d04da6601874461d1c8`), the eight threshold rows are unchanged, and report schema 2.0 adds the model-backed arm whose recorded baseline is the deterministic stub. [THEMIS-ARCH-LANG-001 §7.1](spec/architecture/themis-architecture-spec.md) records TIR schema 0.0.9; the [Index](spec/documentation-index.md) §10 and §11 record the 0.2.0 changes.
- [THEMIS-POLICY-001](spec/policy/themis-promotion-policy.md) 0.0.4: the current normative narrative of §14.2 records the full-rule-coverage E14 campaign (129 generated, 118 killed, 11 survived, 0 equivalent; verifier 56/57, TCTL 37/42, claim mapping 25/30; 125/125 rules covered), measured revision `7ac434ef96fc57efb2920028337148b14240d93c`, report file SHA-256 `70c866f2e16e0ceda42041ec5061c9669a9dfc80d4cffc249c210fdcc9394e18` and the DECIDED application-code out-of-scope decision; calibrated thresholds and fixtures are unchanged.
- Documentation aligned to release set 0.2.0: [README.md](README.md), [docs/README.md](docs/README.md), [docs/landing.md](docs/landing.md), [docs/feature-roadmap.md](docs/feature-roadmap.md), [docs/technical-roadmap.md](docs/technical-roadmap.md), [docs/getting-started.md](docs/getting-started.md) and [docs/manual.md](docs/manual.md) record the 0.2.0 release, all 15 gates `Passed` at revision `4632291` (GATE-15 with declared limitations), the closure work packages WP-26 to WP-35 complete, the current companion-artifact versions and suite results, and the declared limitations; the 0.1.0 records are kept as history.
- Test result records updated for the closure: grammar 5 suites (141 positive, 144 negative), type 104, effects 28, native 147, benchmark 28, runtime-evolution 58 (537 checks), assurance 35, diagnostics (registry 0.0.6, 122 codes), new `tests/verify` 31 (279 checks) and standard library 358 of 358 fixtures (27 of 27 modules, 53 of 53 conformance IDs); all 19 suites pass and `cargo test` records 1837 passing tests.
- Live specification artifacts updated by the closure work: [THEMIS-TIR-SCHEMA-001](spec/tir/themis-tir-schema.md) 0.0.9 and its fixtures and expected hashes; [THEMIS-GRAMMAR-001](spec/grammar/themis-grammar-v1.md) 0.0.39 and the grammar EBNF, reference, allowlist and conformance artifacts; [THEMIS-DIAG-REG-001](spec/diagnostics/themis-diagnostics-registry.md) 0.0.6; [THEMIS-ABI-001](spec/abi/themis-abi-arm64.md) 0.5.0 and its schema; [THEMIS-STDLIB-001](spec/stdlib/themis-stdlib.md) 0.0.8; [THEMIS-REVEVO-001](spec/runtime/themis-runtime-evolution.md) 0.1.0 and its schema and fixtures; [THEMIS-BENCH-001](spec/benchmark/themis-benchmark.md) 0.0.5 and its schema and fixtures; [THEMIS-PRESERVATION-AND-TCB-001](spec/preservation/themis-preservation-and-tcb.md) 0.0.5 and the TCB manifests for `DB-1.0` and the new optimisation pass sets; [THEMIS-BYTECODE-001](spec/bytecode/themis-bytecode.md) 0.0.2; [THEMIS-POLICY-001](spec/policy/themis-promotion-policy.md) 0.0.4.

### Fixed

- `std.http.router` and `std.http.middleware` dispatch first-class handler function values through `fn_ref`/`call_indirect` rather than caller-supplied handler tags; the recorded WP-24 Q5 limitation is superseded by the WP-29 closure.
- The TLS boundary is no longer policy-only: `_themis_rt_tls_handshake` performs a real TLS 1.2 handshake with certificate verification by default against explicit anchors, and `_themis_rt_tls_accept`/`_themis_rt_tls_loopback` provide the in-process server and loopback peers; the recorded 0.1.0 TLS policy-only limitation and the DNS address-formatting gap are closed by ABI 0.5.0 and standard library 0.0.8.
- `themis-build` produces a byte-reproducible linked Mach-O executable and accepts `-O1`/`-O2` with declared pass sets; the 0.1.0 non-reproducible linked executable limitation is closed.
- The `tir-opt` preservation evidence is re-baselined to the `DB-1.0` subset and the `-O1`/`-O2` pass sets; the preservation corpus records 6 executable fixtures in `DB-1.0` (43 unsupported) with defect count 0, and the 2000-case fuzz run with seed 1 records defect count 0.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.2.0 |
| Date | 2027-01-01 |
| Change class | MINOR (release-set milestone under THEMIS-VERSION-001 §5.1; the closure carries incompatible companion-artifact changes in grammar, TIR, ABI and the standard library, recorded below) |
| Approval | maintainer |

- Release-set version: 0.2.0. Date: 2027-01-01. Change class: MINOR. Basis: the third bullet of [THEMIS-VERSION-001 §5.1](spec/compatibility/versioning-policy.md) allows a MINOR increment without an incompatible change when a release-set milestone is recorded in the change record; the milestone is the consolidated V1.1/V1.2 closure release set (all fifteen gates GATE-01 to GATE-15 `Passed` at revision `4632291`, GATE-15 with declared limitations). The MAJOR component stays 0; no 1.0.0 version exists and the project owner approval gate of §9 is unchanged.
- Incompatible changes: **grammar** 0.0.38 to 0.0.39: grammar v1.2 adds the keyword `requires` and the `grant_requires` production, so source that uses `requires` as an ordinary identifier is no longer accepted; the 13-token punctuation allowlist and the 18 reserved excluded words are unchanged. **TIR** 0.0.8 to 0.0.9: the schema and canonical form version tuple moves to 0.0.9, adds `bytes_from_text`, `text_from_bytes`, `bytes_eq`, `fn_ref`, `call_indirect` and `byte_text` (53 instruction kinds) and the optional `requires` right list on grant capability arguments; consumers of canonical TIR must accept the 0.0.9 tuple (the verifier and translator keep a 0.0.7/0.0.8/0.0.9 compatibility window). **ABI** 0.4.1 to 0.5.0: the closed host runtime symbol set is extended from 47 to 61 symbols with the host-buffer convention, real TLS 1.2 provider, DNS address formatting, TLS loopback, task deadline and the capability class/derive/revoke symbols; native artifacts built against 0.4.1 must be rebuilt against 0.5.0. **Standard library** 0.0.5 to 0.0.8: the network and system/Agent SDK closure, the capability runtime class/attenuation/revocation surface and the HTTP handler-function-value closure change module contracts and fixtures (358 fixtures at 0.0.8); rebuilds against the new artifact are required.
- Deprecated or removed elements: none removed or renamed. The 0.1.0 policy-only TLS limitation, the DNS address-formatting gap, the router/middleware handler-tag workaround, the non-reproducible linked executable and the `DB-0.1`-only shared execution subset are superseded as stated above; `DB-0.1` remains documented as history in THEMIS-PRES-001 and the source compatibility window of the verifier/translator is unchanged.
- Affected specification documents: [THEMIS-LANG-LDS-001](spec/language/themis-language-design-spec.md), [THEMIS-ARCH-LANG-001](spec/architecture/themis-architecture-spec.md), [THEMIS-ASSURANCE-SPEC-001](spec/assurance/themis-assurance-spec.md), [THEMIS-TRANSLATION-SPEC-001](spec/translation/themis-translation-spec.md), [THEMIS-INDEX-001](spec/documentation-index.md) and [THEMIS-VERSION-001](spec/compatibility/versioning-policy.md), all at version 0.2.0; [THEMIS-POLICY-001](spec/policy/themis-promotion-policy.md) at 0.0.4; companion artifacts [THEMIS-GRAMMAR-001](spec/grammar/themis-grammar-v1.md) 0.0.39, [THEMIS-TIR-SCHEMA-001](spec/tir/themis-tir-schema.md) 0.0.9, [THEMIS-ABI-001](spec/abi/themis-abi-arm64.md) 0.5.0, [THEMIS-DIAG-REG-001](spec/diagnostics/themis-diagnostics-registry.md) 0.0.6, [THEMIS-BYTECODE-001](spec/bytecode/themis-bytecode.md) 0.0.2, [THEMIS-PRESERVATION-AND-TCB-001](spec/preservation/themis-preservation-and-tcb.md) 0.0.5, [THEMIS-STDLIB-001](spec/stdlib/themis-stdlib.md) 0.0.8, [THEMIS-REVEVO-001](spec/runtime/themis-runtime-evolution.md) 0.1.0 and [THEMIS-BENCH-001](spec/benchmark/themis-benchmark.md) 0.0.5. Unchanged at 0.0.1: THEMIS-EVIDENCE-001, THEMIS-REPORT-001, THEMIS-PKG-001, THEMIS-AGENT-001.
- Conformance test IDs and acceptance criteria: the gate records of [`docs/plan/build-plan.md`](docs/plan/build-plan.md) §Gate records GATE-01 to GATE-15 at the revisions named there, including the GATE-09 re-record at 15 of 15 criteria, GATE-10 at 11 of 11 criteria, GATE-11 at 12 of 12 items, GATE-12 at 12 of 12 items, GATE-13 at 358 of 358 standard-library fixtures, GATE-14 and GATE-15 at revision `4632291`; the 19 conformance suites under `tests/` each record their passing run in their `RESULTS.md` (grammar 5 suites, type 104, TIR 46, diagnostics 132, ownership 60, effects 28, errors 37, native 147, preservation 22, packages 41, assurance 35, translator 51, policy 38, agent 52, bench 28, runtime-evolution 58, LSP 24, standard library 358, verifier 31); `cargo test` records 1837 passing tests; documentation checks `scripts/check-docs.py` (12 rules, self-test) and the DCO check `scripts/check-dco.py`.
- OPEN decisions touched: none. The decision register counts 81 rows, 81 DECIDED and 0 OPEN, with 48 decision records. Decision revisions recorded in this release: [DR-LDS-D32](docs/decisions/DR-LDS-D32.md) (D-32) and [DR-LDS-D33](docs/decisions/DR-LDS-D33.md) (D-33) added; [DR-ASR-D15](docs/decisions/DR-ASR-D15.md) revision 3 (document version 0.0.4) and [DR-LDS-O15](docs/decisions/DR-LDS-O15.md) revision 2 (document version 0.0.3).
- Declared limitations of release set 0.2.0: the GATE-14 residual WP-22/WP-23 design decisions and the absence of automatic `capability_revoke` emission (revocation is explicit through the runtime symbol); residual verifier `unknown` triggers by design (non-`tree_borrows` aliasing, low-level or unsupported constructs, unresolved dispatch or indirect-call targets, unavailable capability provenance and rejected proofs; `VR-SCP`, `VR-EXH` and `VR-ABI` have no unknown triggers); no real-language-model benchmark baseline (the schema 2.0 model-arm baseline is the deterministic stub, declared as an evidence gap because no model credentials were available); the process-isolated native executable bridge of THEMIS-REVEVO-001 §9.3 item 8 (no in-process Mach-O loading, nullary `i64` entry points); application-code mutation out of scope for V1; the native target is macOS Apple Silicon ARM64 only. The 0.1.0 declared limitations that remain in force are the verifier's bounded declared logic and the benchmark's deterministic arms; the standard-library QA gaps, TLS policy-only, router/middleware handler-tag, non-reproducible executable, `DB-0.1`-only shared subset and DNS address-formatting limitations are closed or superseded as recorded above.

## [0.1.0] - 2027-01-01

The V1 release set. The release set moves from 0.0.71 to 0.1.0 as a MINOR release under the release-set milestone clause of [THEMIS-VERSION-001 §5.1](spec/compatibility/versioning-policy.md): the V1 implementation program is complete, all thirteen gates GATE-01 to GATE-13 are `Passed` and the V1 release condition of the build plan is met. The release is compatible: no declared public surface is removed, renamed or changed in meaning, no companion artifact version changes, and the decision register still counts 79 rows, 79 DECIDED and 0 OPEN. The MAJOR component stays 0; no 1.0.0 version exists and the project owner approval gate of THEMIS-VERSION-001 §9 is unchanged. This release records the delivered V1 implementation (Stages A to F), the V1 standard library (GATE-13), the V1 acceptance gate records (GATE-09 to GATE-12) and the V1 documentation set in a release for the first time, together with the ecosystem policies, the `NOTICE` file and the DCO 1.1 check that were held under `## [Unreleased]` and are released here.

### Added

- V1 implementation of Stages A to F in the 24 workspace crates under `compiler/crates/` (22 release binaries): `themis-lexer` 0.0.1; `themis-parser` 0.0.1 (`themis-parse`, `themis-fuzz`); `themis-typeck` 0.0.1 (`themis-check`); `themis-tir` 0.0.1; `themis-tir-lower` 0.0.1 (`themis-lower`, `themis-print`); `themis-tir-check` 0.0.1 (`tir-check`); `themis-verify` 0.0.1 (`tir-verify`, ruleset `themis-verify.obligations.v2` 0.1.0, independent verifier that reads canonical TIR only); `themis-llvm` 0.0.1 (`themis-llc`, `themis-build`, Apple ARM64 native path with DWARF 5 and ECMA-426 source maps from one TIR span table and pinned-toolchain provenance); `themis-bytecode` 0.0.1 and `themis-vm` 0.0.1 (bytecode container, load-time validator, interpreter and reference TIR evaluator); `themis-tir-opt` 0.1.0 (`tir-opt`, critical TIR-to-TIR pass with differential harness and TCB manifests); `themis-pkg` 0.1.0 (`themis-pkg`, manifest, MVS lock, content-addressed store, provenance and reproducible build tools); `themis-assurance` 0.0.1 (`themis-assurance`, evidence package validation, effective-status propagation, staleness and JCS package hash); `themis-translator` 0.1.0 (`themis-translate`, translator reports for the six profiles, TCTL checks and review records); `themis-policy` 0.0.1 (`themis-policy`, fail-closed promotion engine with the default V1 rule set, weakening rejection and append-only audit store); `themis-agent` 0.0.1 (`themis-agent`); `themis-bench` 0.0.1 (`themis-bench`); `themis-runtime` 0.0.1 (`themis-runtime-demo`, L4 bytecode-tier replace, rollback and unload engine) and `themis-supervisor` 0.0.1 (`themis-supervisor`, `themis-supervisor-stub`); `themis-lsp` 0.0.1 (`themis-lsp`); `themis-diag` 0.0.1 and `themis-diag-adapt` 0.0.1 (`themis-diag`, schema `1.2` emitters and lossless LSP 3.17 and SARIF 2.1.0 adapters); `themis-host-runtime` 0.0.1; `themis-mutate` 0.1.0 (`themis-mutate`, E14 V1 mutation campaign runner).
- V1 standard library under `std/`: 27 modules in four published parts of THEMIS-STDLIB-001 (version 0.0.5, 80 error codes, 53 conformance IDs) with fixtures under `tests/stdlib/`; the standard-library suite records status `complete`, exit 0, 318 of 318 fixtures passed, 27 of 27 modules, 53 of 53 conformance IDs with fixture rows, 13 of 13 clusters and 7 of 7 network API MUST rows ([`tests/stdlib/RESULTS.md`](tests/stdlib/RESULTS.md)); the QA gaps recorded in `tests/stdlib/README.md` are declared limitations.
- V1 gate records in [`docs/plan/build-plan.md`](docs/plan/build-plan.md) §Gate records: GATE-01 (Readiness) `Passed` at revision `2e9b86f9537de0f11448b7bceba87a5a269545c1`; GATE-02 (Stage 0) `Passed` at revision `cc729ae63890291baa779357d33dcc7a8d33abce` (under plan change record `BP-CHG-01`); GATE-03 (Stage A) `Passed` at revision `9e90d495532c7cba83bec16cb3bb5704cc46d6e7`; GATE-04 (Stage B) `Passed` at revision `3755fdc7c3445e61cb8deaa93683ff11f742d76b`; GATE-05 (Stage C) `Passed` at revision `6631d406d85d20bd5cc29c9f57ad8aaa8c09caad`; GATE-06 (Stage D) `Passed` at revision `5007c4661a69cf8cf634c8348be62e4dd982d28c`; GATE-07 (Stage E) `Passed` at revision `331b82e0b818e0d003d2f41d4966f371493ba215`; GATE-08 (Stage F) `Passed` at revision `f7deb2f65d6c9d18b8a3f1da0f68a20afccab82f`; GATE-09, GATE-10, GATE-11 and GATE-12 (V1 acceptance of THEMIS-LANG-LDS-001 §20, THEMIS-ARCH-LANG-001 §20, THEMIS-ASSURANCE-SPEC-001 §20 and THEMIS-TRANSLATION-SPEC-001 §14) `Passed` at revision `88c5583d55d4bfb9c5b58a9add6798b80e2927d1` (the `74cfe9dde42179d5b9388afa524f132590571447` records kept as superseded records); GATE-13 (V1 standard library) `Passed` at revision `88c5583d55d4bfb9c5b58a9add6798b80e2927d1`. Verdicts: GATE-09 14 of 14 criteria PASS, GATE-10 10 of 10 criteria PASS, GATE-11 12 of 12 items PASS, GATE-12 12 of 12 items PASS; declared limitations carried with the records are `BP-CHG-01`, the AC-12 deterministic template-proxy benchmark arms, the E14 mutation campaign scope and the standard-library QA gaps.
- Conformance suites under `tests/`: agent 52 of 52, assurance 34 of 34, bench 23 of 23, diagnostics 132 cases (`ALL 132 CASES PASS`), effects 26 of 26, errors 37 of 37, grammar 5 suites (`ALL 5 SUITES PASS`), lsp 24 of 24, native 98 of 98 (`21` e2e cases agree three ways, ABI-01 to ABI-25, 35 WP-12 cases), ownership 60 of 60, packages 41 of 41, policy 38 of 38, preservation 22 of 22 (49 inspected fixtures, 5 executable in `DB-0.1`, 2000-case fuzz run with seed 1, defect count 0), runtime-evolution 54 of 54, stdlib 318 of 318 fixtures, TIR 46 fixtures (`ALL 46 FIXTURES PASS`), translator 51 of 51, type 100 fixtures (`ALL 100 FIXTURES PASS`).
- Documentation set for V1: [`docs/getting-started.md`](docs/getting-started.md) (first native ARM64 binary walkthrough), [`docs/manual.md`](docs/manual.md) (tool and command reference for all 22 release binaries), `examples/`, [`docs/README.md`](docs/README.md) (documentation hub listing every tracked document), the reorganized [`README.md`](README.md) and [`docs/landing.md`](docs/landing.md), and reading-order headers on [`docs/feature-roadmap.md`](docs/feature-roadmap.md) and [`docs/technical-roadmap.md`](docs/technical-roadmap.md).
- Ecosystem policies in `policy/`: `THEMIS-IP-OWNERSHIP-POLICY.md`, `THEMIS-LICENSING-POLICY.md`, `THEMIS-EXCLUSIVE-PUBLISHING-POLICY.md`, `THEMIS-TRADEMARK-POLICY.md`, `THEMIS-CONTRIBUTION-POLICY.md` and `THEMIS-GOVERNANCE-POLICY.md`, with the index in `policy/README.md`.
- `NOTICE`: copyright, attribution and trademark notice.
- DCO 1.1 sign-off check in `scripts/check-dco.py` and the `dco` GitHub Actions workflow in `.github/workflows/dco.yml`.

### Changed

- Release set 0.1.0: the `Version` header lines of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 are aligned to 0.1.0; the `Release set` header line of THEMIS-POLICY-001 is aligned to 0.1.0 (artifact version 0.0.3); `spec/documentation-index.md` (THEMIS-INDEX-001, version 0.1.0) §1 inventory, §10 and §11 record 0.1.0; the 0.1.0 revision-history rows are added to THEMIS-VERSION-001, THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001 and THEMIS-TRANSLATION-SPEC-001 (THEMIS-ASSURANCE-SPEC-001 carries no revision-history table at this version; the table is a recorded gap that predates this release).
- `spec/compatibility/versioning-policy.md` (THEMIS-VERSION-001, version 0.1.0) §10 "Starting version": records that the V1 milestone release uses 0.1.0 under the release-set milestone clause of §5.1 and that the MAJOR component stays 0; no bump rule, tag rule, changelog rule or approval gate changed.
- `README.md`, `docs/README.md`, `docs/landing.md`, `docs/feature-roadmap.md`, `docs/technical-roadmap.md`, `docs/getting-started.md` and `docs/manual.md`: aligned to release set 0.1.0.
- `GOVERNANCE.md` roles: the individual IP owner and the exclusive Publisher replace the project owner role; a new section points to the decision authority table in `policy/THEMIS-GOVERNANCE-POLICY.md`.
- `CONTRIBUTING.md`: DCO 1.1 sign-off on every commit; contributors retain copyright; no CLA or copyright assignment.
- `docs/repo-organization.md`: layout, path inventory and checks updated for `NOTICE`, `policy/` and the DCO check; REPO-Q-05 answered; version 0.0.2.
- `README.md`: `NOTICE` and the ecosystem policies added to the project documents and repository layout.

### Fixed

- `docs/repo-organization.md`: version references aligned with the 0.0.2 document header; the specification set version reference updated to 0.0.3 (as recorded when the change was made; the release set is 0.1.0 at this release).
- `policy/THEMIS-EXCLUSIVE-PUBLISHING-POLICY.md`: the continuity effect on the Publisher trademark use right now reads "may end", matching the source wording; policy version raised to 0.0.2 with a revision-history row, and the version recorded in `policy/README.md`.
- `NOTICE`: repository content description extended to the ecosystem policies (`policy/`), repository checks (`scripts/`), workflows (`.github/workflows/`) and project documents; Contributor Covenant 2.1 (CC BY 4.0) attribution added for `CODE_OF_CONDUCT.md`.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.1.0 |
| Date | 2027-01-01 |
| Change class | MINOR (release-set milestone under THEMIS-VERSION-001 §5.1; compatible) |
| Approval | maintainer |

- Release-set version: 0.1.0. Date: 2027-01-01.
- Change class: MINOR. Basis: the third bullet of [THEMIS-VERSION-001 §5.1](spec/compatibility/versioning-policy.md) allows a MINOR increment without an incompatible change when a release-set milestone is recorded in the change record; the milestone is the V1 release set (all thirteen gates GATE-01 to GATE-13 `Passed` in [`docs/plan/build-plan.md`](docs/plan/build-plan.md) §Gate records and the V1 release condition of the plan met). The MAJOR component stays 0; no 1.0.0 version exists and the project owner approval gate of §9 is unchanged. The open-question item "Starting version" of THEMIS-VERSION-001 §10 is aligned in the same change record.
- Incompatible changes: none. No grammar production, token, semantic rule, TIR field, schema element, ABI entry, interface, diagnostic code, record kind, schema version, threshold value or decision value is removed, renamed or changed in meaning. The companion artifact versions of this release set are unchanged: THEMIS-GRAMMAR-001 0.0.38, THEMIS-TIR-SCHEMA-001 0.0.8 (canonical form version 0.0.8), THEMIS-DIAG-REG-001 0.0.5 (diagnostics `schema_version` 1.2, 121 codes), THEMIS-ABI-001 0.4.1, THEMIS-PRES-001 0.0.3, THEMIS-REVEVO-001 0.0.2, THEMIS-EVIDENCE-001 0.0.1, THEMIS-REPORT-001 0.0.1, THEMIS-POLICY-001 0.0.3, THEMIS-AGENT-001 0.0.1, THEMIS-BENCH-001 0.0.4, THEMIS-BYTECODE-001 0.0.1, THEMIS-PACKAGE-001 0.0.1 and THEMIS-STDLIB-001 0.0.5.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/documentation-index.md` (THEMIS-INDEX-001, version 0.1.0) §1 inventory, §10 and §11; `spec/compatibility/versioning-policy.md` (THEMIS-VERSION-001, version 0.1.0) §10 and revision history; the `Version` header lines and 0.1.0 revision-history rows of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001 and THEMIS-TRANSLATION-SPEC-001; the `Version` header line of THEMIS-ASSURANCE-SPEC-001 (no revision-history table exists in that document at this version); the `Release set` header line of `spec/policy/themis-promotion-policy.md` (THEMIS-POLICY-001, version 0.0.3, artifact version unchanged); `README.md`, `docs/README.md`, `docs/landing.md`, `docs/feature-roadmap.md`, `docs/technical-roadmap.md`, `docs/getting-started.md` and `docs/manual.md`. No decision row, decision value or decision status changed: the register stays at 79 rows, 79 DECIDED and 0 OPEN.
- Conformance test IDs and acceptance criteria: the gate records of [`docs/plan/build-plan.md`](docs/plan/build-plan.md) §Gate records GATE-01 to GATE-13 at the revisions named above (acceptance criteria AC-01 to AC-14 of THEMIS-LANG-LDS-001 §20, the 10 criteria of THEMIS-ARCH-LANG-001 §20, the 12 items of THEMIS-ASSURANCE-SPEC-001 §20 and the 12 items of THEMIS-TRANSLATION-SPEC-001 §14); the test suites `tests/agent`, `tests/assurance`, `tests/bench`, `tests/diagnostics`, `tests/effects`, `tests/errors`, `tests/grammar`, `tests/lsp`, `tests/native`, `tests/ownership`, `tests/packages`, `tests/policy`, `tests/preservation`, `tests/runtime-evolution`, `tests/stdlib`, `tests/tir`, `tests/translator` and `tests/type` each record their passing run in their `RESULTS.md`; documentation checks `scripts/check-docs.py` (12 rules) and its self-test, and the DCO check `scripts/check-dco.py`.
- OPEN decisions touched: none. The decision register counts 79 rows, 79 DECIDED and 0 OPEN. The open-question item "Starting version" of `spec/compatibility/versioning-policy.md` §10 is not a decision ID; it is aligned in this change record as stated above.

## [0.0.71] - 2027-01-01

Refreshed the current normative narrative of THEMIS-POLICY-001 to the regenerated E14 V1 mutation campaign report and republished the promotion policy companion artifact at version 0.0.3 (PATCH, text-only). The release set moves to 0.0.71 (PATCH, compatible); the decision register still counts 79 rows, 79 DECIDED and 0 OPEN.

### Changed

- `spec/policy/themis-promotion-policy.md` (THEMIS-POLICY-001, version 0.0.3): the current normative narrative of §14.2 now cites the regenerated E14 V1 mutation campaign report `docs/design/mutation-campaign-report.json` at measured revision `518dfb3f03c5991202f256fb92f87bec91e0ecb2`, tracked report file SHA-256 `9bdc222ce8b54c2c25e2abaf417e2631c7742aa48dff3cc14340438291010376` and class durations 17215 / 62926 / 80009 ms, matching the tracked report and revision 2 of DR-ASR-D15. The campaign counts (52 mutants generated, 37 killed, 15 survived, 0 equivalent; scores 11/13, 13/17 and 13/22) and the calibrated thresholds (`verifier_rules` 21/25, `tctl_validator_rules` 19/25, `claim_mapping_rules` 59/100; `threshold_reference` `dr-asr-d15-rev1-e14-v1`) are unchanged. The §15.4 revision history adds the 0.0.3 row and keeps the 0.0.2 row as history; the header, §15.1 version fields and §15.3 out-of-scope heading record 0.0.3.
- `spec/documentation-index.md` (THEMIS-INDEX-001, version 0.0.71): §10 and the §11 revision history record 0.0.71 and the THEMIS-POLICY-001 0.0.3 artifact row; the version header, release-set line and §1 inventory are aligned to 0.0.71.
- Release set 0.0.71: the `Version` header lines of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 are aligned to 0.0.71; the `Release set` header line of THEMIS-POLICY-001 is aligned to 0.0.71 (artifact version 0.0.3).
- `README.md`, `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md`: aligned to release set 0.0.71 and record the THEMIS-POLICY-001 0.0.3 artifact version.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.71 |
| Date | 2027-01-01 |
| Change class | PATCH (compatible; text-only correction in one companion artifact and a release-set alignment) |
| Approval | maintainer |

- Incompatible changes: none. No record kind, field, schema version, rule ID, threshold value or decision value changed.
- Affected specification documents: `spec/policy/themis-promotion-policy.md` (THEMIS-POLICY-001, version 0.0.3), `spec/documentation-index.md` (THEMIS-INDEX-001, version 0.0.71), and the `Version` header lines of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 and the `Release set` header line of THEMIS-POLICY-001 aligned to 0.0.71.
- Removed or deprecated elements: none.

## [0.0.70] - 2027-01-01

Recorded revision 2 of DR-ASR-D15: the `domain` cell of the `verifier_rules` mutation target class is corrected from the illegal `verify` to the legal domain code `trans` and the Annex A campaign report reference is refreshed to the regenerated report `docs/design/mutation-campaign-report.json`. The campaign counts (52 mutants generated, 37 killed, 15 survived, 0 equivalent) and the calibrated per-profile per-domain thresholds are unchanged. The release set moves to 0.0.70 (PATCH, compatible); the decision register still counts 79 rows, 79 DECIDED and 0 OPEN.

### Changed

- `docs/decisions/DR-ASR-D15.md` (document version 0.0.3, revision 2): revision line, revision intro, revision history row and Annex A. The `domain` cell of the `verifier_rules` target class is corrected from `verify` (not a code of the closed E0a verification-domain enum) to the legal domain code `trans`, matching the regenerated report and the verifier-rules mutation record of the evidence example package. Annex A is refreshed to the regenerated report: file SHA-256 `9bdc222ce8b54c2c25e2abaf417e2631c7742aa48dff3cc14340438291010376`, measured revision `518dfb3f03c5991202f256fb92f87bec91e0ecb2`, class durations 17215 / 62926 / 80009 ms and total duration 160163 ms. The campaign counts (52 mutants generated, 37 killed, 15 survived, 0 equivalent; scores 11/13, 13/17 and 13/22 per class) are unchanged; the calibrated thresholds (`verifier_rules` 21/25, `tctl_validator_rules` 19/25, `claim_mapping_rules` 59/100; `threshold_reference` `dr-asr-d15-rev1-e14-v1`), the threshold policy, the operator-set requirement, the equivalent-mutant policy, the score formula, the `tested`-only rule, the V1 scope and status DECIDED are unchanged. Revision 2 records that the V1 scope rule rejecting a `scope_targets` entry that names application code (any entry containing the substring `application_code`, case-insensitive) with `EVP-VR-13` matches the implementation in the mutation campaign report validator and the assurance mutation payload validator; the three declared class targets `themis-verify:ruleset:v2`, `themis-translate:validate:tctl:v1` and `themis-translate:claim-mapping:v1` are accepted.
- `spec/documentation-index.md` (THEMIS-INDEX-001, version 0.0.70): §10 and the §11 revision history record 0.0.70 and revision 2 of DR-ASR-D15; the version header, release-set line and §1 inventory are aligned to 0.0.70.
- Release set 0.0.70: the `Version` header lines of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 are aligned to 0.0.70; the `Release set` header line of THEMIS-POLICY-001 is aligned to 0.0.70 (artifact version remains 0.0.2, text, fixtures and thresholds unchanged).
- `README.md`, `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md`: aligned to release set 0.0.70.
- `docs/design/mutation-campaign-report.json`: regenerated in the preceding change to record the legal domain code `trans` for the `verifier_rules` class; the generated, killed, survived and equivalent counts (52/37/15/0), the scores and the operator set are unchanged.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.70 |
| Date | 2027-01-01 |
| Change class | PATCH (compatible; revision 2 of a decision record and a release-set alignment) |
| Approval | maintainer |

- Incompatible changes: none. No record kind, field, schema version, rule ID, threshold value or decision value changed.
- Affected specification documents: `docs/decisions/DR-ASR-D15.md` (document version 0.0.3), `spec/documentation-index.md` (THEMIS-INDEX-001, version 0.0.70), and the `Version` header lines of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 and the `Release set` header line of THEMIS-POLICY-001 aligned to 0.0.70.
- Removed or deprecated elements: none.

## [0.0.69] - 2027-01-01

Recorded revision 1 of DR-ASR-D15 with the E14 V1 mutation campaign results and the calibrated per-profile per-domain mutation thresholds, and republished the promotion policy companion artifact THEMIS-POLICY-001 at version 0.0.2 with the calibrated staging and production thresholds. The release set moves to 0.0.69 (PATCH, compatible); the decision register still counts 79 rows, 79 DECIDED and 0 OPEN.

### Changed

- `docs/decisions/DR-ASR-D15.md` (document version 0.0.2, revision 1): revision row plus Annex A records the E14 V1 mutation campaign (report `docs/design/mutation-campaign-report.json`, measured revision `717f642e07ff569a8488a44023dbc24589833b03`, seed `seed=20270101-e14-v1`, operator set `ops-assurance-v1` version `1.0`, 52 mutants generated / 37 killed / 15 survived / 0 equivalent, per-class scores 11/13, 13/17 and 13/22, duration 170593 ms, declared equivalent-mutant policy with zero exclusions) and the calibrated per-profile per-domain thresholds: development does not require mutation evidence; staging and production declare `verifier_rules` 21/25 (0.84), `tctl_validator_rules` 19/25 (0.76) and `claim_mapping_rules` 59/100 (0.59), each strictly above the application-code baseline 1/2 (0.50), with `threshold_reference` `dr-asr-d15-rev1-e14-v1`; the placeholder reference `e14-campaign-pending-uncalibrated` is retired. The threshold policy, operator-set requirement, equivalent-mutant policy, score formula, `tested`-only rule, V1 mutation scope, revisit condition and status DECIDED are unchanged.
- `spec/policy/themis-promotion-policy.md` (THEMIS-POLICY-001, version 0.0.2): the `POL-MUTATION` default table (§5.1) and floor (§5.4), `POL-VR-12`, negative conditions `N21` (the retired placeholder reference) and `N22` (a gated class threshold at or below the baseline 1/2 or below the calibrated value), §14.2 design decision 15, §15.2 limitation, §15.3 out-of-scope list and §12 example rows are updated; the staging and production fixtures carry the calibrated `mutation_thresholds` with recomputed `policy_record_hash` and policy signature digest.
- `spec/policy/fixtures/policy.staging.json` and `spec/policy/fixtures/policy.production.json`: calibrated thresholds and `threshold_reference` `dr-asr-d15-rev1-e14-v1`; `policy_record_hash` recomputed (`1918772a1085a01b6773422bc7ecd84f1927aad4e0ec4d35d56db76d5b5af59d` for staging and `0bec157abfd87e3dad00532ae7c7e9faf2f1e193dea9a8879ca688ba17db2725` for production) and the policy signature placeholder and signed input digest updated with the recomputed hash.
- `spec/policy/check-policy.py`: validates each gated class threshold at or above the calibrated value and strictly above the application-code baseline 1/2, rejects the pending placeholder reference and adds probes N30 to N33 (34/34 probes pass).
- `spec/documentation-index.md` (THEMIS-INDEX-001, version 0.0.69): the §1.1 and §1.2 THEMIS-POLICY-001 rows record version 0.0.2, the calibrated thresholds and `N01` to `N22`; §10 and the §11 revision history record 0.0.69; the version header, release-set line and §1 inventory are aligned to 0.0.69.
- Release set 0.0.69: the `Version` header lines of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 are aligned to 0.0.69.
- `README.md`, `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md`: aligned to release set 0.0.69 and record THEMIS-POLICY-001 at version 0.0.2 with the calibrated mutation thresholds.
- `spec/evidence/themis-evidence-package.md` and `spec/evidence/themis-evidence-package.schema.json` (THEMIS-EVIDENCE-001, version 0.0.1): unchanged; the mutation record schema already declares `mutation_operator_set` (operator set id, version, operators) and `equivalent_mutant_policy` (triage rule, exclusions), so no evidence schema field or revision row changed.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.69 |
| Date | 2027-01-01 |
| Change class | PATCH (compatible; THEMIS-POLICY-001 is a PATCH 0.0.1 to 0.0.2 of the artifact text and fixtures, record schema version 1.0 unchanged) |
| Approval | maintainer |

- Incompatible changes: none. No record kind, field, schema version, rule ID, truth-table case or decision value changed.
- Affected specification documents: `docs/decisions/DR-ASR-D15.md` (document version 0.0.2), `spec/policy/themis-promotion-policy.md` (THEMIS-POLICY-001, version 0.0.2), `spec/policy/fixtures/policy.staging.json`, `spec/policy/fixtures/policy.production.json`, `spec/policy/check-policy.py`, `spec/documentation-index.md` (THEMIS-INDEX-001), and the `Version` header lines of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 aligned to 0.0.69.
- Removed or deprecated elements: the `threshold_reference` placeholder `e14-campaign-pending-uncalibrated` is retired.

## [0.0.68] - 2026-12-31

Republished the Apple ARM64 ABI profile and execution model companion artifact THEMIS-ABI-001 at version 0.4.1 under `spec/abi/` (PATCH correction, compatible, ABI profile version 0.0.1 unchanged) to correct the TIR schema version the artifact records as consumed: the artifact pinned TIR schema version 0.0.7 while the published TIR schema is 0.0.8 and [THEMIS-TIR-SCHEMA-001 §1.1](spec/tir/themis-tir-schema.md) requires `tir_schema_version` `"0.0.8"` and rejects every earlier version tuple (TIR-21), so the pin and the literals the artifact bound to it were unimplementable; the release set moves to 0.0.68, PATCH, compatible; the decision register still counts 79 rows, 79 DECIDED and 0 OPEN.

### Changed

- `spec/abi/themis-abi-arm64.md` (THEMIS-ABI-001, version 0.4.1, ABI profile version 0.0.1 unchanged): the §9.1 version-field table records TIR schema version consumed `0.0.8`; every literal the artifact binds to the consumed TIR schema version is aligned to `0.0.8` — the §0 boundary statement, recorded limitation 1 of §9.3 (per-instruction source spans are not TIR 0.0.8 fields, TIR-12 coverage fact still partial), the §5.1 span-table narrative and the `themis.span_table.v1` example `tir_schema_version`, the §5.2 `DW_AT_producer` compile-unit version (`Themis TIR 0.0.8`) and the §7.1 `themis.module_meta.v1` `tir_schema_version`; the §0 TIR ownership line records the 47 instruction kinds of TIR schema 0.0.8; §9.1 adds the consumed-version-pin correction sentence and §9.3 adds recorded limitation 9 (the tracked native conformance evidence of §8 was captured on the TIR 0.0.7 tuple and its fixtures and producer expectation are re-baselined to 0.0.8 under the Stage C work packages); the §10 revision-history row 0.4.1 is added.
- `spec/abi/themis-abi-arm64.schema.json`: title 0.4.1, description TIR schema consumed 0.0.8, `tir_schema_version` const `0.0.8` in the `module_meta` and `span_table` records and `export_table.schema_version` const `0.0.8` (ABI profile version const 0.0.1 unchanged).
- `spec/documentation-index.md` (THEMIS-INDEX-001, version 0.0.68): the §1.1 Apple ARM64 ABI profile row and the `spec/abi/` entry in §1.2 record artifact version 0.4.1 and consumed TIR schema version 0.0.8; §10 changes and §11 revision-history row added; version header, release-set line and §1 inventory versions aligned to 0.0.68.
- Release set 0.0.68: the `Version` header lines of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 aligned to 0.0.68.
- `docs/plan/build-plan.md` (version 0.0.22): the ABI companion artifact row records version 0.4.1 with consumed TIR schema version 0.0.8; the TIR schema companion artifact row records schema version 0.0.8, canonical form version 0.0.8 and 47 instruction kinds; the specification-set version in Purpose and status is aligned to 0.0.68; revision-history row added.
- `README.md`, `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md`: aligned to release set 0.0.68 and record THEMIS-ABI-001 at version 0.4.1.
- `spec/preservation/themis-preservation-and-tcb.md` (THEMIS-PRES-001, version 0.0.3): the TIR schema version the artifact records as consumed is corrected from `0.0.7` to `0.0.8` in the section 1 introductory paragraph, the P-01, P-02, P-03 and P-05 inventory rows, section 1.3, the `tir_schema_version` field rows of sections 2.1 and 3.1, sections 5, 5.1, 5.3 and 5.4 and the section 8.1 version-field table, because [THEMIS-TIR-SCHEMA-001 §1.1](spec/tir/themis-tir-schema.md) requires `tir_schema_version` `"0.0.8"` and rejects every earlier version tuple (TIR-21); section 8.2 adds the consumed-version-pin rule; section 9 adds revision row 0.0.3.
- `spec/preservation/themis-preservation-and-tcb.schema.json`: title version 0.0.3 and description TIR schema consumed 0.0.8.
- `spec/preservation/tcb-manifest.development.json`, `tcb-manifest.staging.json` and `tcb-manifest.production.json` (seed manifests): `tir_schema_version` and the `TCB-TIR-DECODER` entry version moved to `0.0.8` (development justification text aligned) and the `manifest_hash` digests recomputed (`098b24f0...`, `8cf71dbb...`, `87a093a1...`).
- `spec/preservation/check-preservation.py`: seed preservation contract `tir_schema_version` and seed run oracle `tir_schema_version` moved to `0.0.8`; the seed run `corpus_digest` canonicalization version now names the canonical JSON profile `jcs-rfc8785-1` as the tracked run records do.
- `compiler/crates/tir-opt/` (`themis-tir-opt` 0.1.0): `TIR_SCHEMA_VERSION` moved to `0.0.8`, the run record oracle version now reads that constant, the subset generator emits the 0.0.8 version tuple, the frozen-corpus identifier is `frozen-corpus-tir-fixtures-0.0.8-db01` and the crate and manifest tests assert the 0.0.8 tuple.
- `docs/design/preservation-report-tir-opt-corpus.json`, `preservation-report-tir-opt-fuzz-2000-s1.json`, `preservation-report-tir-opt-contract.json` and `tcb-manifest.development.json`, `tcb-manifest.staging.json`, `tcb-manifest.production.json`: re-generated and re-recorded on the TIR 0.0.8 tuple (49 inspected fixtures, 5 executable in DB-0.1, 44 unsupported, defect_count 0; 2000 fuzz cases seed 1, defect_count 0), with the contract run-record and fuzz report digests and the manifest hashes recomputed.
- `tests/preservation/run_preservation_suite.py` and `tests/preservation/RESULTS.md`: the oracle TIR schema assertion is `0.0.8`; the suite re-ran 21 of 21 cases pass and the recorded manifest, corpus-report and fuzz-report digests were refreshed.
- `tests/tir/RESULTS.md` and `README.md`: the tracked TIR round-trip suite was re-run on schema `0.0.8` (`schema=0.0.8 canonical=0.0.8`, 46 fixtures: roundtrip 28, unsupported 2, negative 16, all pass, two consecutive runs equal) and the recorded run text and the README status paragraph now read `0.0.8`.
- `spec/documentation-index.md`, `docs/plan/build-plan.md`, `README.md`, `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md`: THEMIS-PRES-001 recorded at version 0.0.3 and the WP-13 evidence manifest hashes refreshed.
- `docs/design/verifier-release-record.md` (WP-10 release record, non-normative): the TIR schema version pin is corrected from `0.0.7` to `0.0.8` in the release identity, the `VR-STRUCT` fragment wording and the `STRUCT-CANONICAL` proposition, matching the independent structural schema check (`compiler/crates/verify/src/schema.rs`, `TIR_SCHEMA_VERSION` and `CANONICAL_FORM_VERSION` `0.0.8`) and the report identity emitted by `compiler/crates/verify/src/verify.rs`; the compatibility-window sentence for the accepted `0.0.7` tuple is recorded, the source-commit wording now names the commit that last revised the file, and the verifier test count is corrected to 95 tests (9 `tests/verify.rs`, 70 `tests/obligations.rs`, 7 `tests/primitive_instructions.rs`, 9 `tests/change_class.rs`) from a re-run of `cargo test -q -p themis-verify`.
- `tests/diagnostics/fixtures/tir_19_document.json` and `tests/diagnostics/fixtures/tir_change_class_gen2.json`: re-baselined to the TIR schema 0.0.8 tuple (`tir_schema_version`, `canonical_form_version`, `export_table.schema_version`) so `python3 scripts/tir_ref.py validate` accepts the pair fixture and reports only the intended `TIR-19` terminator fault on the negative fixture; the diagnostics suite re-ran `ALL 132 CASES PASS` (121 registry codes, 103 snapshots, 18 library-only) and `tests/diagnostics/README.md` and `tests/diagnostics/RESULTS.md` record the 0.0.8 tuple and the re-run.
- `docs/plan/build-plan.md` and `docs/technical-roadmap.md`: the citations of the verifier release record read TIR schema 0.0.8.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.68 |
| Date | 2026-12-31 |
| Change class | PATCH (compatible; the ABI artifact is a PATCH correction of its own text under its §9.1) |
| Approval | maintainer |

- Incompatible changes: none. No layout, register rule, passing rule, tag value, symbol grammar or entry/exit contract of the ABI profile changed; the ABI profile version remains 0.0.1 and no existing host runtime symbol row, record shape or record schema version changed.
- Affected specification documents: `spec/abi/themis-abi-arm64.md` (THEMIS-ABI-001, version 0.4.1), `spec/abi/themis-abi-arm64.schema.json`, `spec/documentation-index.md` (THEMIS-INDEX-001), `docs/plan/build-plan.md` (version 0.0.22), and the `Version` header lines of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 aligned to 0.0.68.
- Removed or deprecated elements: none.

## [0.0.67] - 2026-12-31

Republished the Apple ARM64 ABI profile and execution model companion artifact THEMIS-ABI-001 at version 0.4.0 under `spec/abi/` (MINOR, compatible, ABI profile version 0.0.1 unchanged) to add the eleven WP-24 network-layer host runtime symbols of `std.net.socket`, `std.net.tls` and `std.net.dns` — `_themis_rt_net_bind` (packed success return `(bound_port << 32) | handle`), `_themis_rt_net_listen`, `_themis_rt_net_accept`, `_themis_rt_net_connect`, `_themis_rt_net_send`, `_themis_rt_net_recv`, `_themis_rt_net_close`, `_themis_rt_net_udp_send`, `_themis_rt_net_udp_recv`, `_themis_rt_tls_handshake` (V1 policy-only: closed `verify_mode` and `entropy_source`, anchors guard, host returns `-8` for any real handshake attempt with no fabricated handshake) and `_themis_rt_net_resolve` (bounded address count, cap 8) — extending the closed host runtime symbol set from thirty-six to forty-seven symbols; the release set moves to 0.0.67, PATCH, compatible; the decision register still counts 79 rows, 79 DECIDED and 0 OPEN.

### Changed

- `spec/abi/themis-abi-arm64.md` (THEMIS-ABI-001, version 0.4.0, ABI profile version 0.0.1 unchanged): §3.4 adds the eleven network-layer host runtime rows with their AAPCS64 integer-class signatures and contracts, the common rules paragraph for the eleven rows (integer class only, failure ordinals `-1` to `-10` matching `STD-E-NET-01` to `STD-E-NET-10`, the `network` capability right-mask rule (`call` for bind, listen, accept, connect, resolve and handshake; `write` for send and udp_send; `read` for recv and udp_recv; refused capability `-10`), the text argument convention `(ptr, len)`, the timeout and cancellation parameter pair (`timeout_ms`, `cancel_scope`; zero timeout `-3`, cancelled `-4`) and the host runtime handle-table rule) and updates the closed-set sentence to forty-seven rows; adds recorded limitation 8 of §9.3 (V1 TLS boundary is policy-only, the DNS symbol returns the bounded address count only); updates §9.1 artifact version and adds the §10 revision-history row.
- `spec/abi/themis-abi-arm64.schema.json`: title 0.4.0 (ABI profile version const 0.0.1 unchanged).
- `spec/documentation-index.md` (THEMIS-INDEX-001, version 0.0.67): §1.1 and §1.2 updated for THEMIS-ABI-001 v0.4.0; §10 changes and §11 revision-history row added; version header, release-set line and §1 inventory versions aligned to 0.0.67.
- Release set 0.0.67: the `Version` header lines of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 aligned to 0.0.67.
- `README.md`, `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md`: aligned to release set 0.0.67 and record THEMIS-ABI-001 at version 0.4.0 with the forty-seven-symbol host runtime set.
- `docs/plan/build-plan.md` (version 0.0.21): the ABI companion artifact row records version 0.4.0 and the forty-seven-symbol host runtime set; the specification-set version in Purpose and status is aligned to 0.0.67; revision-history row added.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.67 |
| Date | 2026-12-31 |
| Change class | PATCH (compatible release-set bump; the ABI artifact itself is a MINOR bump of its own version under its §9.1) |
| Approval | maintainer |

- Incompatible changes: none. No layout, register rule, passing rule, tag value, symbol grammar or entry/exit contract of the ABI profile changed; the ABI profile version remains 0.0.1 and no existing host runtime symbol row was altered.
- Affected specification documents: `spec/abi/themis-abi-arm64.md` (THEMIS-ABI-001, version 0.4.0), `spec/abi/themis-abi-arm64.schema.json`, `spec/documentation-index.md` (THEMIS-INDEX-001), `docs/plan/build-plan.md` (version 0.0.21), and the `Version` header lines of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 aligned to 0.0.67.
- Removed or deprecated elements: none.

## [0.0.66] - 2026-12-31

Republished the agent benchmark companion artifact THEMIS-BENCH-001 at version 0.0.4 under `spec/benchmark/` to close the single-arm run gap: a single-arm harness run (`themis-bench run --arm <arm_id>`) is a partial run artifact and not a `themis.benchmark_report.v1` record, and a valid report schema version 1.0 record never carries a `null` threshold row `value` (the release set moves to 0.0.66, PATCH, compatible; the decision register still counts 79 rows, 79 DECIDED and 0 OPEN).

### Changed

- `spec/benchmark/themis-benchmark.md` (THEMIS-BENCH-001, version 0.0.4, record schema version 1.0 unchanged): §5.1, §6.1, §6.2, `BR-VR-14` and `BR-VR-16` state that the closed two-arm report record is the only report shape, that a single-arm harness run (`--arm <arm_id>`) is a partial run artifact which fails report schema version 1.0 validation and `BR-VR-14` and MUST NOT be published as an AC-12 report, and that the `null` threshold row `value` clause of `BR-VR-16` cannot occur in a valid schema version 1.0 report; §10 decision 16 and the revision history row added.
- `spec/benchmark/check-benchmark.py`: negative semantic probe rejecting a `null` threshold row `value` in a two-arm report; 123 checks pass.
- `spec/documentation-index.md` (THEMIS-INDEX-001, version 0.0.66): §1.1 and §1.2 updated for THEMIS-BENCH-001 v0.0.4; §10 changes and §11 revision-history row added; version header, release-set line and §1 inventory versions aligned to 0.0.66.
- Release set 0.0.66: the `Version` header lines of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 aligned to 0.0.66.
- `README.md`, `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md`: aligned to release set 0.0.66 and record THEMIS-BENCH-001 at version 0.0.4.
- `compiler/crates/bench/README.md` and `tests/bench/README.md`: the single-arm `--arm` output is documented as a partial run artifact, not a `themis.benchmark_report.v1` record.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.66 |
| Date | 2026-12-31 |
| Change class | PATCH (compatible clarification of the benchmark artifact; no record shape change) |
| Approval | maintainer |

- Incompatible changes: none. No record kind, record member, record schema version, threshold row, operator, seed, corpus manifest, seed manifest, metric definition, fixture or decision row is removed or changed.
- Affected specification documents: `spec/benchmark/themis-benchmark.md` (THEMIS-BENCH-001, version 0.0.4), `spec/benchmark/check-benchmark.py`, `spec/documentation-index.md` (THEMIS-INDEX-001), and the `Version` header lines of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 aligned to 0.0.66.
- Removed or deprecated elements: none.

## [0.0.65] - 2026-12-31

Republished the agent benchmark companion artifact THEMIS-BENCH-001 at version 0.0.3 under `spec/benchmark/` so that the artifact side is canonical RFC 8785 (report template fixture and check tool) and the recorded template digest matches an RFC 8785 recompute (the release set moves to 0.0.65, PATCH, compatible; the decision register still counts 79 rows, 79 DECIDED and 0 OPEN).

### Changed

- `spec/benchmark/themis-benchmark.md` (THEMIS-BENCH-001, version 0.0.3, record schema version 1.0 unchanged): the JSON example of §9.7 and the fixture `spec/benchmark/fixtures/report.template.fixed.json` are canonical RFC 8785 (integral numbers written without a fractional part; `report_content_hash.digest` `49b4a38ef9ffaf18976f21457f0d9205af0996dcf55f4f9957373d8341916877`); §7.3 states the serializer, the pinned digest and the rejected superseded digest; `BR-VR-16` states the live parse of the threshold table from `docs/decisions/DR-LDS-O15.md`; §10 decision 15 and the revision history row added.
- `spec/benchmark/check-benchmark.py`: `jcs()` and `report_content_hash()` serialize numbers under ECMAScript `Number::toString` (UTF-16 key order, string escaping of RFC 8785); the BR-VR-16 fixed threshold table is parsed live from `docs/decisions/DR-LDS-O15.md`; canonicalization probes cover the RFC 8785 number vectors (including `1e-7`), the pinned template digest and the superseded Python `json.dumps` digest `08e74c13597795341171dd83ecfa9773e1113ada311f47965dfc8938056cba4d` as a negative vector; 122 checks pass.
- `spec/documentation-index.md` (THEMIS-INDEX-001, version 0.0.65): §1.1 and §1.2 updated for THEMIS-BENCH-001 v0.0.3; §10 changes and §11 revision-history row added; version header, release-set line and §1 inventory versions aligned to 0.0.65.
- Release set 0.0.65: the `Version` header lines of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 aligned to 0.0.65.
- `README.md`, `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md`: aligned to release set 0.0.65 and record THEMIS-BENCH-001 at version 0.0.3.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.65 |
| Date | 2026-12-31 |
| Change class | PATCH (compatible fix of the benchmark artifact serialization and check tool) |
| Approval | maintainer |

- Incompatible changes: none. No record kind, record member, record schema version, threshold row, operator, seed, corpus manifest, seed manifest, metric definition or decision row is removed or changed; the report template fixture keeps the same record content with canonical RFC 8785 numbers.
- Affected specification documents: `spec/benchmark/themis-benchmark.md` (THEMIS-BENCH-001, version 0.0.3), `spec/benchmark/fixtures/report.template.fixed.json`, `spec/benchmark/check-benchmark.py`, `spec/documentation-index.md` (THEMIS-INDEX-001), and the `Version` header lines of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 aligned to 0.0.65.
- Removed or deprecated elements: none.

## [0.0.64] - 2026-12-31

Aligned THEMIS-LANG-LDS-001 §1, §19.1 and §20 AC-12 to revision 1 of decision record `docs/decisions/DR-LDS-O15.md` (harness `0.0.3`, RFC 8785 `report_content_hash` `1d65b66eab05f70d954a8e0cd3d765e45bd1b04389ae3a3dfd5451be97c793a9`, candidate proxy arm `cold_start_arm` 8 of 8 rows on the recorded seed-1 baseline, AC-12 outcome `pass`) and aligned the public pages to the release set (the release set moves to 0.0.64, PATCH, compatible; the decision register still counts 79 rows, 79 DECIDED and 0 OPEN).

### Changed

- `spec/language/themis-language-design-spec.md` (THEMIS-LANG-LDS-001, version 0.0.64): §19.1 row O-15 and §20 AC-12 record the revision-1 baseline of [DR-LDS-O15](docs/decisions/DR-LDS-O15.md): the seed-1 run `report-seed-1-arm-both` of harness `0.0.3` (`harness_sha256` `37b6dc6f841030cb712671849462f70bff8a5143de7ba8f3d5fe28bc2a53d718`) at `report_content_hash` `1d65b66eab05f70d954a8e0cd3d765e45bd1b04389ae3a3dfd5451be97c793a9`; the candidate proxy arm `cold_start_arm` meets 8 of 8 threshold rows on the seed-1 baseline (seeds 2 and 3 also 8 of 8) and the recorded AC-12 outcome is `pass`, with the GATE-06 gate verdict recorded by the gate process in the build plan; every threshold row, operator, the corpus `v1`, the seeds and the metric set are unchanged; §1 cross-reference unchanged; revision history row added.
- `docs/feature-roadmap.md`: the agent benchmark row records the revision-1 baseline (candidate proxy arm 8 of 8 rows, AC-12 outcome `pass`, GATE-06 not passed) and the page is aligned to release set 0.0.64.
- `spec/documentation-index.md` (THEMIS-INDEX-001, version 0.0.64): §10 changes and §11 revision-history row added; version header, release-set line and §1 inventory versions aligned to 0.0.64.
- Release set 0.0.64: the `Version` header lines of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 aligned to 0.0.64.
- `README.md`, `docs/landing.md` and `docs/technical-roadmap.md`: aligned to release set 0.0.64.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.64 |
| Date | 2026-12-31 |
| Change class | PATCH (compatible, specification text aligned to a decision-record revision) |
| Approval | maintainer |

- Incompatible changes: none. No language rule, MUST rule, decision value, decision status, threshold row, operator, seed, corpus manifest, metric definition, TIR field, bytecode field or ABI field is removed or changed; the specification text now records the revision-1 baseline and AC-12 outcome of DR-LDS-O15.
- Affected specification documents: `spec/language/themis-language-design-spec.md` (THEMIS-LANG-LDS-001), `spec/documentation-index.md` (THEMIS-INDEX-001), and the `Version` header lines of THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 aligned to 0.0.64.
- Removed or deprecated elements: none.

## [0.0.55] - 2026-12-31

Published the runtime evolution and supervisor companion artifact THEMIS-REVEVO-001 (version 0.0.1) under `spec/runtime/` for WP-19 and Stage F: reloadable units and generations, reachability registry with the unload prohibition, state migration contract, external supervisor contract with the rollback limitation, the D-13 fixtures `LOAD-01` to `LOAD-05` plus `MIG-01` and `SUP-01`, runtime evidence and a JSON Schema with example records (the specification set moves to 0.0.55, PATCH, compatible).

### Added

- `spec/runtime/themis-runtime-evolution.md` (THEMIS-REVEVO-001, version 0.0.1, record schema version 1.0) and `spec/runtime/themis-runtime-evolution.schema.json` (draft 2020-12, thirteen record definitions, root `oneOf`, every object closed): the reloadable-unit manifest `themis.reloadable_unit_manifest.v1` (`module_id`, `generation`, `tier`, `carrier`, `tir_hash`, `bytecode_version`, `abi_profile` with `abi_profile_version`, `target_triple` and `structures`, `dispatch_slots`), the generation identity format `<module_id>@g<n>`, the tier table read from DR-ARCH-D29 (L0-L1 AOT native blue-green, L2-L3 versioned AOT native version switch, L4 validated bytecode hot-load and hot-swap), the two-generation `current` and `old` bound, the loading order with the verifier change-class check `TIR-CHANGE-CLASS-01` and the quiesce/drain rules; the reachability registry over the six closed handle categories (`stack_frame`, `callback`, `thread`, `task`, `function_reference`, `external_handle`) with `themis.reachability_handle.v1` registration and removal, the `themis.reachability_report.v1` report with `reachable_resources[]`, the unload prohibition (MUST NOT reclaim a resource reachable from any category), the single release gate for code, metadata and the generation arena, reclamation only after an empty report plus an accepted quiescence record, and the quiescence levels `process`, `version` and `generation`; the state migration contract `themis.state_migration_contract.v1` with `direction` `forward`, `reverse` or `irreversible`, `transform_rules`, `validation_checks` and `incompatible_fields`, the validation record `themis.migration_validation.v1` validated before traffic shift, abort replacing the old-generation keep on failure, reject-switch-rollback on state incompatibility and fail-closed irreversible rollback; the external supervisor contract with the health-check request and response records, restart policy, retained generation archives, durable supervisor state written before traffic shift, fault-injection points (SIGKILL supervisor and worker) and recovery behaviour, and the rollback limitation for external side effects recorded in `themis.deployment_record.v1`; the runtime evidence record `themis.runtime_evidence.v1` (`runtime_evidence_version`, `evidence_class` `test`, `build_artifact_hash`, `module_generations`, `replacement_events`, `rollback_events`, `supervisor_events`) and the `POL-ROLLBACK-READINESS` policy input conditions; the D-13 fixtures `LOAD-01` to `LOAD-05` quoted and defined with `MIG-01` and `SUP-01`; the stable `REVO-ERR-*` error codes.
- `spec/runtime/fixtures/`: thirteen example records, one per record kind, validated against the schema.

### Changed

- Release set 0.0.55: version header, release-set line and §1 inventory versions of `spec/documentation-index.md`; the §1.1 runtime evolution and supervisor companion artifact row and the `spec/runtime/` entry in §1.2; §10 changes, §11 revision history row; headers of the six specification documents aligned.
- `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md`: aligned to release set 0.0.55 and record the published `spec/runtime/` artifact.
- `README.md`: aligned to release set 0.0.55; runtime evolution and supervisor companion artifact added to the artifact table and the repository layout.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.55 |
| Date | 2026-12-31 |
| Change class | PATCH (compatible, additive companion artifact) |
| Approval | maintainer |

- Incompatible changes: none. No existing specification text, MUST rule, decision row, decision value, decision status, TIR field, TIR schema version, bytecode field or ABI field is removed or changed. The published artifact is version 0.0.1 and its record schema version is 1.0.
- Affected specification documents: `spec/runtime/themis-runtime-evolution.md` (new, THEMIS-REVEVO-001), `spec/runtime/themis-runtime-evolution.schema.json` (new), `spec/runtime/fixtures/` (new), `spec/documentation-index.md` (THEMIS-INDEX-001), and the `Version` header lines of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 aligned to 0.0.55. No decision row, decision value or decision status changed: the register stays at 78 DECIDED and 1 OPEN (O-15).
- Removed or deprecated elements: none.

## [0.0.56] - 2026-12-31

Evidence package companion artifact THEMIS-EVIDENCE-001 under `spec/evidence/` for WP-16 (the specification set moves to 0.0.56, PATCH, compatible): claim, evidence, assumption and package record schemas, the eight assurance statuses with `status_basis`, the D-14 applicability binding, the D-15 mutation record, revision binding and staleness, the dependency graph with cycle rejection and transitive invalidation, and the JCS package hash rule.

### Added

- `spec/evidence/themis-evidence-package.md` (THEMIS-EVIDENCE-001, version 0.0.1, record schema version 1.0) and `spec/evidence/themis-evidence-package.schema.json` (JSON Schema draft 2020-12, closed-world):
  - Claim record `themis.claim.v1`: `claim_id`, `claim_kind` and `domain` from the fourteen closed domain codes of [THEMIS-ASSURANCE-SPEC-001 §4.2](spec/assurance/themis-assurance-spec.md), `proposition`, `subject_id` and the structured `subject` object `{component, module?, function?, obligation?}`, `status` from the eight assurance statuses quoted verbatim from §4, `status_basis` with the §4.1 required fields and the closed `basis_kind` enum (`proof`, `static_analysis`, `runtime`, `test`, `mutation`, `assumption`, `manual_review`, `tool`), `required_status`, `assurance_profile`, `target_profile`, `policy_version`, digest-bound `evidence_refs`, `assumption_ids`, `scope`, `exclusions`, `owner`, `producer_id` and `producer_version`, `validity_conditions`, `invalidation_triggers`, `derived_from`.
  - Evidence record `themis.evidence_record.v1` with seven payload kinds: `proof` (obligation, verifier and rule-set versions, verdict), `test` (suite, case ids, run digest, coverage, failure count), `runtime_check` (plan, schema version, per-check records), `mutation` (the D-15 record: `mutation_operator_set`, `equivalent_mutant_policy`, generated/killed/survived/equivalent counts, `survived_mutant_ids`, `excluded_equivalent_mutant_ids`, exact rational `mutation_score`, `scope_targets`, `target_class`, `domain`, `assurance_profile`, `threshold_reference`; `tested` only), `tcb` (TCB manifest ref and accepted assumptions), `transformation` (critical-pass transformation record and bounded translation validation), `operational` (versioned runtime-evidence schema reference, coverage classes, `operational_log`); plus the assumption record `themis.assumption_record.v1` with the §12 fields (owner, scope, rationale, review trigger or expiry, dependent claim ids, acceptance state, provenance).
  - Package record `themis.evidence_package.v1` (`record_kind`, `package_hash`, `schema_version`, `canonicalization_version: "jcs-rfc8785-1"`, `package_id`, `package_version`, revision binding, `claims`, `evidence`, `assumptions`, `tcb_manifest_ref`, `coverage`, `promotion_relevant_configuration`, `provenance`, freshness).
  - Revision binding `source_revision` + `tir_hash` (D-01 digest record) + `tir_schema_version` on every claim and evidence record, evidence digest binding `evidence_refs`, and staleness rules.
  - Dependency graph: claim `derived_from`, evidence `dependencies` and `evidence_refs`; cycle rejected at ingest; transitive invalidation; effective-status propagation (declared `rejected` and `unknown` dominate; `not_applicable` fails closed to `unknown` without a resolvable `rule_id` and `registry_version`; an unaccepted assumption fails closed; a dependent of a not-established dependency fails closed to `unknown` with `reason_code: "dependency_not_established"`).
  - Package hash: digest over the JCS canonical bytes of the package hash input (`schema_version`, `canonicalization_version`, `package_id`, `package_version`, profile, `target_profile`, `policy_version`, revision triple, sorted `claims`, `evidence`, `assumptions`, `tcb_manifest_ref`, `coverage`, `promotion_relevant_configuration`), excluding `package_hash`, `provenance`, `created_at`, `supersedes`, the freshness projection and the `operational_log` timestamps and durations; reproducible.
  - Validation rules `EVP-VR-01` to `EVP-VR-19` and conformance IDs `EVP-01` to `EVP-15`.
- `spec/evidence/example-evidence-package.json`: schema-valid seed package with nine claims covering all eight statuses, eleven evidence records covering all seven evidence kinds, three assumption records and a TCB manifest reference, with a recomputable `package_hash`.
- `spec/evidence/check-evidence.py`: validates the seed against the schema, recomputes `package_hash`, checks ordering, references, digest binding, revision binding, acyclicity and the status rules, runs the reproducibility and negative probes.

### Changed

- `spec/documentation-index.md`: added the evidence package companion artifact row in §1.1 and the `spec/evidence/` entry in §1.2; added the §10 change record and the §11 revision row; aligned the version header, release-set line and inventory to 0.0.56.
- `README.md`, `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md`: release set 0.0.56 and the published evidence package companion artifact.
- Headers of the six normative specification documents aligned to 0.0.56.

## [0.0.57] - 2026-12-31

Translator report and review records companion artifact THEMIS-REPORT-001 under `spec/translation/` for WP-17 and Stage E (the specification set moves to 0.0.57, PATCH, compatible): translator report record, queue items over the closed rendering classes with the eight assurance statuses preserved exactly, coverage and omission declaration, provenance, the closed TCTL rule ID set with the validator output, the semantic diff partition, review comment and review decision records with the closed workflow transition enum, the write restriction and validation rules.

### Added

- `spec/translation/themis-report.md` (THEMIS-REPORT-001, version 0.0.1, record schema version 1.0) and `spec/translation/themis-report.schema.json` (JSON Schema draft 2020-12, closed-world, root `oneOf` over the three record kinds):
  - Translator report record `themis.translation_report.v1`: `report_id`, `profile` (the six profiles of [THEMIS-TRANSLATION-SPEC-001 §4](spec/translation/themis-translation-spec.md)), `scope`, revision binding `source_revision` + `tir_hash`, `assurance_package_id` and `assurance_package_hash`, `assumptions`, `sections` with the closed required `section_id` list per profile, `queue_items`, `coverage_summary`, `summary` counts by status, domain, severity and coverage with `total_claim_count` and `omitted_claim_count`, the pagination view fields `page_size`, `cursor`, `ordering` and `large_report_threshold` of §5.1, `semantic_diff`, `review`, `tctl_validation`, `validation`, `provenance`, `generation_status`, `generation_timestamp`, `report_content_hash` and the reserved `rendering_metadata` object.
  - Queue items: the §5 claim fields (`claim_id`, `report_id`, `profile`, `subject_id`, `statement`, `claim_kind`, `assurance_status`, `assurance_claim_ids`, `semantic_fact_ids`, `evidence_ids`, `assumption_ids`, `coverage`, `limitations`) with the closed `rendering_class` enum (`claim_statement`, `evidence_digest`, `decision_pointer`, `review_pointer`), `status_basis` projected as `basis_kind` plus `assurance_claim_id`, digest-bound `evidence_refs` with the exact three-state `retrieval_status` (`present`, `unretrievable`, `absent`) and `retrieval_attempt` of D-23, `source_ref` with `ref_kind`, `ref_id`, `source_revision` and `tir_hash`, sentence provenance `rendered` (`template_id`, `template_version`, `claim_ids`), and optional `translation_confidence` that never replaces or upgrades a status. The eight assurance statuses are quoted verbatim from [THEMIS-ASSURANCE-SPEC-001 §4](spec/assurance/themis-assurance-spec.md).
  - Coverage and omission declaration: required `coverage_summary` with `coverage_status`, `scope_hash`, `covered_items`, `omitted_items` with the closed reason enum (`out_of_scope`, `not_material`, `semantic_query_incomplete`, `evidence_not_available`, `profile_excluded`, `unavailable_metadata`), included and excluded modules, unresolved dependencies, analysis boundaries, unavailable metadata, uncovered paths, missing or stale evidence and `coverage_basis`; `complete` requires both coverage inputs complete and a matching `scope_hash`.
  - Provenance: `generated_from` (`tir`, `evidence_package`, `semantic_query`, `tctl_registry`), `tir_hash`, `tir_schema_version`, `evidence_package_hash`, `source_revision`, `translator_version`, `semantic_query_version`, the TCTL registry reference, `validator_version`, `template_id` and `template_version`, `staleness_state`, `report_schema_version`, `report_content_hash` and `supersedes`; `report_content_hash` covers the JCS canonical bytes of the report without `generation_timestamp`, the reserved `rendering_metadata` object and the hash member itself (recorded in §12.2).
  - TCTL rule IDs and validator output: `tctl_validation` `{registry_id, registry_path, registry_version, validator_version, findings[], status}` against the registry `schema_version` 0.0.2, the §8.4 finding record (`rule_id`, `severity`, `subject`, `message_id`, `message`, `location`, `term_id` and `registry_version` for terminology findings), the closed twenty-rule set (twelve mechanical report errors `TCTL-UNKNOWN-TERM`, `TCTL-DEPRECATED-TERM`, `TCTL-BANNED-TERM`, `TCTL-STATUS-WORDING`, `TCTL-STATUS-TERM-MISMATCH`, `TCTL-MISSING-REF`, `TCTL-MISSING-COVERAGE`, `TCTL-MISSING-ASSUMPTION`, `TCTL-MISSING-LIMITATION`, `TCTL-COMPLETENESS-UNSUPPORTED`, `TCTL-INCONSISTENT-NAME`, `TCTL-REVISION-MISMATCH`; the warning-only `TCTL-AMBIGUOUS-WORDING`; seven registry self-validation rules `TCTL-REG-JSON`, `TCTL-REG-FIELD`, `TCTL-REG-DEFINITION`, `TCTL-REG-DUPLICATE-ID`, `TCTL-REG-STATUS`, `TCTL-REG-DEPRECATED-SINCE`, `TCTL-REG-CHANGELOG`) and the rule that the status is `invalid` if and only if an error finding exists.
  - Semantic diff section: `{diff_schema_version, baseline, before, after, semantic_equivalent, semantic_changes, textual_changes}` with the semantic-versus-textual partition of the nine change classes of [THEMIS-TRANSLATION-SPEC-001 §10](spec/translation/themis-translation-spec.md), the closed `symbol_change` enum (`added`, `removed`, `changed`), the closed seven fact classes (`kind`, `signature`, `types`, `effects`, `capabilities`, `ownership`, `lifetime`), the fact snapshots and the `wording_only_change` rule `semantic_equivalent` true.
  - Review records: `themis.review_comment.v1` (`comment_id`, `target {report_id, item_id}`, `comment_class`, `author_role` `human` or `agent`, `author_id`, `status`, `body`, `created_at`, optional `due_date` and `sla_hours`) and `themis.review_decision.v1` (the §13 fields `review_id`, `review_schema_version`, `reviewer_id`, `producer_id`, `claim_ids`, `report_content_hash`, `reviewed_report_hash`, `source_revision`, `decision` `approved`/`rejected`/`changes_requested`/`deeper_evidence_requested`, `rationale`, `decided_at`, `prior_review_id`, plus `reviewer_kind: "human"`, `target {report_id, item_id}`, `producer_version`, `transition` and `reviews_considered`), the closed workflow transition enum (`submit_for_review`, `comment_added`, `approve`, `request_changes`, `reject`, `deepen_evidence`, `reopen_revision`) with the decision-to-transition mapping, and the normative rules that an agent-authored comment is never a human decision, a decision cites the comment ids of its target, a reviewer is human, silence is never approval and reopening is a new record.
  - Write restriction and policy-engine relationship: the translator writes only its own output record, never a human review comment, a review decision, an evidence package, an assurance claim or a policy record; a report is not assurance evidence and the policy engine reads it as review material only.
  - Validation rules `TRP-VR-01` to `TRP-VR-20`, conformance IDs `TRP-01` to `TRP-16` and three example records (the report, a review comment and a review decision bound to the same `report_content_hash`, all validated against the schema; the report `report_content_hash` recomputes to `22eb5253a1fb91af51850beb7f6ebc6a6b2d12766555d50f476f82a5aebbedfa`).

### Changed

- `spec/documentation-index.md`: added the translator report and review records companion artifact row in §1.1 and the `spec/translation/themis-report.md` entry in §1.2; added the §10 change record and the §11 revision row; aligned the version header, release-set line and inventory to 0.0.57.
- `README.md`, `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md`: release set 0.0.57, the published translator report and review records artifact and the WP-17 roadmap row.
- Headers of the six normative specification documents aligned to 0.0.57.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.57 |
| Date | 2026-12-31 |
| Change class | PATCH (compatible, additive companion artifact) |
| Approval | maintainer |

- Incompatible changes: none. No existing specification text, MUST rule, decision row, decision value, decision status, TIR field, TIR schema version, bytecode field or ABI field is removed or changed. The published artifact is version 0.0.1 and its record schema version is 1.0. `spec/translation/themis-translation-spec.md` changes in its version header only.
- Affected specification documents: `spec/translation/themis-report.md` (new, THEMIS-REPORT-001), `spec/translation/themis-report.schema.json` (new), `spec/documentation-index.md` (THEMIS-INDEX-001), and the `Version` header lines of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 aligned to 0.0.57. No decision row, decision value or decision status changed: the register stays at 78 DECIDED and 1 OPEN (O-15).
- Removed or deprecated elements: none.

## [0.0.58] - 2026-12-31

Promotion policy and decision record companion artifact THEMIS-POLICY-001 under `spec/policy/` for WP-18 and Stage E (the specification set moves to 0.0.58, PATCH, compatible): the policy record, the evaluation input, the default V1 rule set of twenty-two `rule_id` values, the fail-closed decision rule, the decision record, the append-only audit storage convention, the truth table, the JSON Schema, fixtures and check tool.

### Added

- `spec/policy/themis-promotion-policy.md` (THEMIS-POLICY-001, version 0.0.1, record schema version 1.0) and `spec/policy/themis-promotion-policy.schema.json` (JSON Schema draft 2020-12, closed-world, four record kinds):
  - Policy record `themis.promotion_policy.v1`: `policy_id`, `policy_version`, `policy_record_hash`, `assurance_profile` (closed set `development`, `staging`, `production`; `default` and any other name rejected), `target_profile`, `supported_target_profiles`, `signature_policy` (role-separated `policy` and `decision_record` roles with `threshold` and `key_ids`, `root` with `offline: true`, `key_record_ref`), `rules`, `rationale`, `created_at`, `signatures`. Rule object: `rule_id` (stable; pattern `^POL(-[A-Z0-9]+)+$`), `requirement` from the closed seventeen-value enum (`mandatory_domain`, `min_status`, `status_prohibition`, `dependency_status`, `capability_grant`, `target_compatibility`, `tests_pass`, `mutation_score`, `assumptions_accepted`, `freshness`, `signature`, `rollback_readiness`, `provenance_level`, `tcb_manifest`, `independent_reviewer`, `evidence_source`, `rule_evaluability`), `subject` from the closed twenty-value subject enum, `min_status`, closed `parameters` per requirement, `rationale` required for an added rule. `policy_record_hash` over the canonical bytes with `policy_record_hash`, `signatures` and `created_at` removed.
  - Default V1 rule set closed at twenty-two `rule_id` values with the per-requirement evaluation operation, the per-profile applicability table and permitted `not_applicable` reasons (closed enum `profile_excludes_requirement`, `no_claim_with_required_status`, `no_runtime_change`, `no_capability_grants_declared`, `no_dependency_advisories`), the default floor table and the weakening rejection codes (`POL-E-WEAKEN`, `POL-E-LEVEL-NAME`, `POL-E-RULE-ID`, `POL-E-SIGNATURE`, `POL-E-PROFILE`, `POL-E-FIELD`, `POL-E-VERSION`, `POL-E-HASH`). Rules: `POL-REJECTED-BLOCKS`, `POL-UNKNOWN-BLOCKS`, `POL-PROVEN-STATIC`, `POL-RUNTIME-CHECK`, `POL-TESTS-PASS`, `POL-ASSUMPTIONS-ACCEPTED`, `POL-STALE-BLOCK`, `POL-UNSIGNED-BLOCK`, `POL-MUTATION`, `POL-KNOWN-VULN-EXCLUSIONS`, `POL-ROLLBACK-READINESS`, `POL-PROVENANCE`, `POL-MANDATORY-DOMAIN`, `POL-DEPENDENCY-STATUS`, `POL-CAPABILITY-GRANT`, `POL-TARGET-COMPATIBILITY`, `POL-TRANSLATOR-NOT-EVIDENCE`, `POL-INPUT-MISSING`, `POL-RULE-UNEVALUABLE`, `POL-INDEPENDENT-VERIFIER`, `POL-TCB-MANIFEST`, `POL-INDEPENDENT-REVIEWER`. Added rules carry a rationale; a policy cannot waive or weaken a default rule; a policy that names DO-178C, IEC 61508 or ISO 26262 levels is rejected.
  - Evaluation input `themis.policy_evaluation_input.v1`: `input_id`, profiles, `policy_ref`, embedded `evidence_package`, `tcb_manifest`, `runtime_evidence`, `deployment_record`, `revision`, `target`, `evaluated_artifact_hash`, `capability_grants`, `dependency_advisories`, `provenance_declaration`, `independent_reviewer`, `runtime_change`, `presented_records`, `created_at`. A translator report (`themis.translation_report.v1`, `themis.review_comment.v1`, `themis.review_decision.v1`) presented as assurance evidence is rejected under `POL-TRANSLATOR-NOT-EVIDENCE`, never ignored.
  - Fail-closed evaluation semantics over the D-08 outcome enum (`satisfied`, `violated`, `unknown`, `not_applicable`): `allow` if and only if policy validation produced no error and every rule is `satisfied` or permitted `not_applicable`; any `violated`, `unknown`, missing, stale, unsigned, unresolvable input, unknown profile, unknown `rule_id` or unevaluable rule blocks and appears in `blocking[]` with the rule id and input references.
  - Decision record `themis.promotion_decision_record.v1`: `decision_id`, `decision`, `policy_id`, `policy_version`, `policy_record_hash`, profiles, `subject_revision`, `tir_hash`, `tir_schema_version`, `artifacts` (artifact kind, content hash, revision, `tir_hash`), `assurance_package_hash`, `input_record_hash`, `claims_considered`, `rules_evaluated` (`rule_id`, `requirement`, `outcome`, `not_applicable_reason`, `reason`, `inputs`), `blocking`, `explanation_reference`, `independent_reviewer_reference`, `timestamp`, `supersedes_decision_id`, `record_content_hash` and `signatures`. `record_content_hash` over the canonical bytes with `record_content_hash`, `signatures`, `timestamp` and `explanation_reference` removed.
  - Append-only audit storage convention under §17.1 and D-08: record path `decisions/<YYYY-MM-DD>/<decision_id>.json`, write-once, correction records naming the superseded `decision_id`, and the append-only index `decisions/index.jsonl` with the entry record kind `themis.promotion_decision_index_entry.v1`.
  - Truth table `T01` to `T24` (every default block condition and one allow) and negative conditions `N01` to `N20` (weakening, forbidden level name, translator report, decision-record conventions).
  - Validation rules `POL-VR-01` to `POL-VR-24` and the conformance ID mapping for `POL-01` to `POL-13` (D-07) and `PDS-01` to `PDS-14` (D-08).
  - Recorded design decisions and the field mapping from the work item sketch to owning-specification names, including that the promotion decision audit store is owned by §17.1 and D-08 while D-18 owns the `docs/decisions/` Markdown registry, and that TCB composition is owned by D-06 and THEMIS-PRES-001 §3.
  - Declared limitations: no key infrastructure in V1 (signature entries carry `signed_by` and `signed_input_digest`; cryptographic verification pending), placeholder mutation thresholds marked `threshold_reference: "e14-campaign-pending-uncalibrated"` pending the D-15 E14 campaign, no policy engine in this publication, opaque `target_profile` with a policy-declared supported set.
- `spec/policy/fixtures/`: `policy.development.json`, `policy.staging.json`, `policy.production.json`, `evaluation-input.development.json`, `evaluation-input.development.block.json`, `decision-record.allow.json`, `decision-record.block.json` and `index-entry.json`, all schema-valid, with recomputable hashes.
- `spec/policy/check-policy.py`: validates the schema (draft 2020-12), validates every fixture, recomputes `policy_record_hash`, `record_content_hash` and `signed_input_digest`, checks the policy floor table and the decision record conventions, and runs the negative probes.

### Changed

- `spec/documentation-index.md`: replaced the promotion policy placeholder row in §1.1 with the published artifact row, added the `spec/policy/` entry in §1.2, added the §10 change record and the §11 revision row, and aligned the version header, release-set line and inventory to 0.0.58.
- `README.md`, `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md`: release set 0.0.58 and the published promotion policy companion artifact (WP-18).
- Headers of the six normative specification documents aligned to 0.0.58.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.58 |
| Date | 2026-12-31 |
| Change class | PATCH (compatible, additive companion artifact) |
| Approval | maintainer |

- Incompatible changes: none. No existing specification text, MUST rule, decision row, decision value, decision status, TIR field, TIR schema version, bytecode field, ABI field, evidence field or report field is removed or changed. The published artifact is version 0.0.1 and its record schema version is 1.0.
- Affected specification documents: `spec/policy/themis-promotion-policy.md` (new, THEMIS-POLICY-001), `spec/policy/themis-promotion-policy.schema.json` (new), `spec/policy/fixtures/` (new), `spec/policy/check-policy.py` (new), `spec/documentation-index.md` (THEMIS-INDEX-001), and the `Version` header lines of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 aligned to 0.0.58. No decision row, decision value or decision status changed: the register stays at 78 DECIDED and 1 OPEN (O-15).
- Removed or deprecated elements: none.

## [0.0.59] - 2026-12-31

Republished the runtime evolution and supervisor companion artifact THEMIS-REVEVO-001 at version 0.0.2 under `spec/runtime/` for the GATE-08 spec-to-implementation findings: the §8 stable code table now registers every error code returned by the `themis-runtime` and `themis-supervisor` crates, and the `LOAD-05` layout change-detection basis and its explicit limitation are stated (the specification set moves to 0.0.59, PATCH, compatible).

### Changed

- `spec/runtime/themis-runtime-evolution.md` (THEMIS-REVEVO-001, version 0.0.1 to 0.0.2, record schema version 1.0 unchanged): §8 is closed over every code the `themis-runtime` and `themis-supervisor` crates return and gains thirteen rows (`REV-E-REACHABLE`, `REVO-ERR-UNKNOWN-MODULE`, `REVO-ERR-UNKNOWN-EXPORT`, `REVO-ERR-UNKNOWN-GENERATION`, `REVO-ERR-INVALID-HANDLE`, `REVO-ERR-INVALID-CONTAINER`, `REVO-ERR-ROLLBACK-UNAVAILABLE`, `REVO-ERR-ROLLBACK-IRREVERSIBLE`, `REVO-ERR-INVALID-STATE`, `REVO-ERR-VM`, `REVO-ERR-DURABLE-STATE`, `REVO-ERR-PROTOCOL`, `REVO-ERR-WORKER-SPAWN`); records the supervisor reuse of `BC-GEN-THIRD-LOAD`, `REVO-ERR-MIGRATION` and `REVO-ERR-MIGRATION-VALIDATION`; records that `REV-E-MIGRATION` is a message prefix and not an error code; records that `REV-E-REACHABLE` is both the unload-rejection code and its message prefix. §6.2 `LOAD-05` expected behaviour and §9.3 scope limit item 7 state the layout change-detection basis (`abi_profile.structures` of `themis.reloadable_unit_manifest.v1`, the only layout-bearing member of the manifest, rejected with `REVO-ERR-ABI` by the §1.4 step 6 ABI compatibility check; export entries and function signatures rejected with `TIR-CHANGE-CLASS-01` by the §1.4 step 5 change-class check) and the explicit limitation that a field-level record layout change is detected only when it also changes `abi_profile.structures`, an export entry or a function signature. §9.1, §9.2 and §10 record the additive PATCH revision and the revision-history row.
- `spec/documentation-index.md`: §1.1 runtime evolution row and §1.2 `spec/runtime/` entry to artifact version 0.0.2 with the closed code table; §10 change record and §11 revision row; version header, release-set line and §1 inventory to 0.0.59.
- Headers of the six normative specification documents aligned to 0.0.59.
- `README.md`, `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md`: release set 0.0.59 and the runtime evolution artifact at version 0.0.2.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.59 |
| Date | 2026-12-31 |
| Change class | PATCH (compatible, additive artifact revision) |
| Approval | maintainer |

- Incompatible changes: none. No existing specification text, MUST rule, error code meaning, record kind, record field, schema version, fixture, decision row, decision value or decision status is removed or changed. No error code appears in `spec/runtime/themis-runtime-evolution.schema.json` or `spec/runtime/fixtures/`, so no schema or fixture change is required. The artifact is version 0.0.2 and its record schema version stays 1.0.
- Affected specification documents: `spec/runtime/themis-runtime-evolution.md` (THEMIS-REVEVO-001, version 0.0.2), `spec/documentation-index.md` (THEMIS-INDEX-001), and the `Version` header lines of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 aligned to 0.0.59. No decision row, decision value or decision status changed: the register stays at 78 DECIDED and 1 OPEN (O-15).
- Removed or deprecated elements: none.

## [0.0.63] - 2026-12-31

Republished the agent benchmark companion artifact THEMIS-BENCH-001 at version 0.0.2 under `spec/benchmark/` with the fixed thresholds of O-15 DECIDED, and revised decision record `docs/decisions/DR-LDS-O15.md` (document version 0.0.2, revision 1) to re-pin the harness, the RFC 8785 report content hash and the candidate-arm baseline (the release set moves to 0.0.63, PATCH, compatible; the decision register still counts 79 rows, 79 DECIDED and 0 OPEN).

### Changed

- `spec/benchmark/themis-benchmark.md` (THEMIS-BENCH-001, version 0.0.2, record schema version 1.0): §1 rule 8 now states that O-15 is DECIDED by DR-LDS-O15 and that a report evaluated for AC-12 carries `thresholds.threshold_state` `fixed`, the `DR-LDS-O15` identifier and the eight evaluated rows; §6.2 publishes the evaluated row shape `{metric, operator, threshold, value, outcome}`, the eight-row fixed table of DR-LDS-O15, the candidate-arm evaluation rule (`cold_start_arm` for report schema version 1.0, `ac12_outcome` `pass` exactly when all eight rows pass) and the per-seed evaluation rule; §6.1 and `BR-VR-12` state the report seed rule (one run seed per report, a member of the fixed seed manifest); §1 rule 1 and §7 state the RFC 8785 ECMAScript number serialization and define `harness_sha256` as a definition digest; §7.3, `BR-VR-17` and `BR-VR-18` add the exclusion of the measured-class threshold row `value` from the hashed body; `BR-VR-16` no longer forbids the `fixed` state; §8.2 `BR-06` and `BR-09`, §10 design decisions 11 to 14 and §11 revision history updated; the report template example is the fixed-state template.
- `spec/benchmark/themis-benchmark.schema.json`: `threshold_row` requires `value` (number or null) and `outcome` (`pass` or `fail`); report `seeds` is exactly one element.
- `spec/benchmark/fixtures/report.template.fixed.json` replaces `spec/benchmark/fixtures/report.template.open.json` (report template with `threshold_state` `fixed`, the eight DR-LDS-O15 rows evaluated on the template's `cold_start_arm` row and the re-pinned `report_content_hash`).
- `spec/benchmark/check-benchmark.py`: validates the fixed eight-row table against DR-LDS-O15, each row `value` against the candidate arm and each row `outcome` and `ac12_outcome` against the operator comparison, the report seed rule, the hash rule with the measured-class row exclusion, and the `open_report_only` record shape as a positive probe; 102 checks.
- `docs/decisions/DR-LDS-O15.md` (document version 0.0.2, revision 1, status DECIDED): `Revision: 1` added to the header; Annex A re-pins `report_content_hash` under RFC 8785 numbers (seed-1 `1d65b66eab05f70d954a8e0cd3d765e45bd1b04389ae3a3dfd5451be97c793a9`, seed-2 `14e2d2ac537ac70e4bc44ba7dc7a8e61490117a86fa8193bf6a62a1fec964a1d`, seed-3 `352e4b0ad44d8ec970cfe5e2176b0b50879e9c3840a8ac53cdd1c237e14b3a08`), defines and pins `harness_sha256` (`themis-bench` `0.0.3`, `37b6dc6f841030cb712671849462f70bff8a5143de7ba8f3d5fe28bc2a53d718`), records the candidate arm improvement before and after on the seed-1 baseline (`cold_start_arm` 3 of 8 rows to 8 of 8 rows, solved 23 of 24 to 24 of 24, defect modulus 1/3 to 1/16 with the arm strategy unchanged), records that the thresholds, operators, corpus `v1`, seeds `1`, `2`, `3`, metric set, oracle pins, pass rule and status are unchanged, and records the AC-12 outcome `pass` on the recorded seed-1 baseline (seeds 2 and 3 also 8 of 8) with the revisit notes; the body baseline tables, pass rule and limitations are updated to revision 1 and a revision-history table is added.
- `spec/documentation-index.md` (THEMIS-INDEX-001, version 0.0.63): §1.1 and §1.2 updated for THEMIS-BENCH-001 v0.0.2 and DR-LDS-O15 revision 1; §7 updated for the revised baseline and AC-12 outcome; §10 changes and §11 revision-history row added; version header, release-set line and §1 inventory versions aligned to 0.0.63.
- Release set 0.0.63: the `Version` header lines of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 aligned to 0.0.63.
- `README.md`, `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md`: aligned to release set 0.0.63, record THEMIS-BENCH-001 at version 0.0.2 and the DR-LDS-O15 revision 1 baseline (candidate proxy arm 8 of 8 rows, AC-12 outcome `pass`; the GATE-06 gate verdict is recorded by the gate process).

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.63 |
| Date | 2026-12-31 |
| Change class | PATCH (compatible, companion artifact revision and decision record revision) |
| Approval | maintainer |

- Incompatible changes: none. No threshold row, operator, seed, corpus manifest, metric definition, metric formula, oracle pin, decision value or DECIDED status is removed or changed. The record schema version stays `1.0`; the artifact version moves 0.0.1 to 0.0.2. O-15 stays DECIDED; the decision register still counts 79 DECIDED and 0 OPEN rows.
- Affected specification documents: `spec/benchmark/themis-benchmark.md` (THEMIS-BENCH-001, version 0.0.2), `spec/benchmark/themis-benchmark.schema.json`, `spec/benchmark/fixtures/` (`report.template.fixed.json` replaces `report.template.open.json`), `spec/benchmark/check-benchmark.py`, `docs/decisions/DR-LDS-O15.md` (document version 0.0.2, revision 1), `spec/documentation-index.md` (THEMIS-INDEX-001), and the `Version` header lines of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 aligned to 0.0.63.
- Removed or deprecated elements: none.

## [0.0.62] - 2026-12-31

Closed the last open decision row O-15 with decision record `docs/decisions/DR-LDS-O15.md` (agent benchmark pass thresholds: metric set, sealed corpus `v1`, fixed seeds `1`, `2`, `3`, seed-1 baseline, eight numeric threshold rows, revisit condition; gate GATE-D; AC-12 outcome `fail` on the recorded baseline, GATE-06 not passed) (the release set moves to 0.0.62, PATCH, compatible; the decision register now counts 79 rows, 79 DECIDED and 0 OPEN).

### Added

- `docs/decisions/DR-LDS-O15.md` (`Record ID: DR-LDS-O15`, `Decision ID: O-15`, `Status: DECIDED`, `Gate: GATE-D`, `Approver: maintainer`): the metric set (the eight metrics of [THEMIS-BENCH-001 §4 and §6.3](spec/benchmark/themis-benchmark.md), token rule `ws-token-1`); the sealed harness corpus `v1` at `corpus_sha256` `0be5c9931ca3ba9249f001c7d961ceb393f35533cb9a17fbd7d4b3d4850cee3d` (24 tasks: `unit_level` 8, `repository_level` 6, `contamination_free_contest` 5, `terminal_agentic` 5); the fixed seed manifest `v1` at `seed_manifest_sha256` `5f7aba63bf1dd1cdcf0a39fa57cce5f196066aec7a4a958c3858ef9eb3a5be22` (seeds `1`, `2`, `3`, derivation `task-seed-v1`, PRNG `xorshift32-v1`); the harness identity (`themis-bench` 0.0.1, `harness_sha256` `5587e916863ea959153e211822fa92e6ed4ec404cc87dc643a178f874513d55d`) and the oracle pins; the seed-1 baseline report `report-seed-1-arm-both` at `report_content_hash` `d139e762b877c2b5e47e9401169eb33c81ab48be4f222e968ecce90ced9ef61f` with the metric-by-arm table (`syntax_reference_arm` 24/24 solved, `cold_start_arm` 23/24 solved) and seeds 2 and 3 recorded as cross-seed observations; the eight numeric threshold rows (`first_pass_parse_rate` `ge` 0.875, `first_pass_verification_success` `ge` 0.75, `generation_tokens` `le` 60.0, `context_size` `le` 800.0, `repair_iterations` `le` 0.25, `regression_rate` `le` 0.0, `build_time` `le` 5.0, `verification_cost` `le` 5.0) each with its basis in the measured seed-1 numbers, the metric priority order and the candidate-arm pass rule; the alternatives A1 to A6, the test corpus, the benchmark section, the implementation cost, the correctness and safety analysis, the evidence link, the blocked acceptance criteria (AC-12, GATE-06), the recorded limitations and the owner approval.

### Changed

- `docs/plan/open-decisions.md` (THEMIS-PLAN-OD-001, version 0.0.6): row O-15 OPEN to DECIDED with record DR-LDS-O15; the row set is 47 rows, all DECIDED, and the total decision register 79 rows, 79 DECIDED and 0 OPEN; Section 2, Section 4 and Section 5 counts updated; revision row added.
- `docs/decisions/README.md`: added DR-LDS-O15 to the records table.
- `spec/documentation-index.md` (THEMIS-INDEX-001, version 0.0.62): §3 row O-15 DECIDED with record DR-LDS-O15; §7 states that no OPEN row remains; §1.1, §1.2, §10 and §11 updated; version header, release-set line and §1 inventory versions aligned to 0.0.62.
- `spec/language/themis-language-design-spec.md` (THEMIS-LANG-LDS-001, version 0.0.62): §1, §19.1 and §20 AC-12 now state that O-15 is DECIDED by DR-LDS-O15 with the eight threshold rows fixed and the candidate-arm pass rule; revision-history row added; no DECIDED value changed.
- Release set 0.0.62: the `Version` header lines of THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 aligned to 0.0.62.
- `README.md`, `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md`: aligned to release set 0.0.62 and record O-15 as DECIDED with 0 OPEN rows.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.62 |
| Date | 2026-12-31 |
| Change class | PATCH (compatible, decision-record closure) |
| Approval | maintainer |

- Incompatible changes: none. No existing MUST rule, grammar production, TIR field, schema version, error code, record kind, conformance ID or DECIDED decision value is removed or changed. O-15 moves OPEN to DECIDED in the Index §3 and the open decisions plan, as the decision-record process requires. The thresholds are eight new numeric rows for AC-12; the recorded seed-1 baseline outcome is `fail` on the candidate proxy arm, so AC-12 is not claimed.
- Affected specification documents: `docs/decisions/DR-LDS-O15.md` (new), `docs/decisions/README.md`, `docs/plan/open-decisions.md`, `spec/documentation-index.md` (THEMIS-INDEX-001), `spec/language/themis-language-design-spec.md` (THEMIS-LANG-LDS-001), and the `Version` header lines of THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 aligned to 0.0.62. The register now counts 79 DECIDED and 0 OPEN rows.
- Removed or deprecated elements: none.

## [0.0.61] - 2026-12-31

Published the agent benchmark companion artifact THEMIS-BENCH-001 (version 0.0.1, record schema version 1.0) under `spec/benchmark/` for WP-15 and Stage D of the build plan: the four closed corpus strata, the sealed corpus manifest at `corpus_version` `0.0.1`, the fixed seed manifest at `seed_manifest_version` `0.0.1`, the eight-metric set with formulas, oracles and determinism classes, the two deterministic arms `syntax_reference_arm` and `cold_start_arm`, the report template with the thresholds shape and the report-only rule while O-15 is OPEN, and the reproducibility rules (the release set moves to 0.0.61, PATCH, compatible).

### Added

- `spec/benchmark/themis-benchmark.md` (THEMIS-BENCH-001, version 0.0.1, record schema version 1.0) and `spec/benchmark/themis-benchmark.schema.json` (draft 2020-12, root `oneOf` over four record kinds, every object closed): the task record `themis.benchmark_task.v1` with `task_id`, the closed four-stratum `stratum` enum (`unit_level`, `repository_level`, `contamination_free_contest` with `held_out: true`, `terminal_agentic`), ASCII `prompt`, `seed_program`, optional `seed_files` for repository-level multi-module tasks, `expected_checks` (closed kinds `parse`, `typecheck`, `tir_verify`, `build`, `run`, each mapped to an oracle operation of [THEMIS-AGENT-001](spec/agent/themis-agent-api.md): `parse_validate`, `run_compiler`, `run_verifier`, `run_tests`) and `max_repair_iterations` capped at 5; the sealed corpus manifest `themis.benchmark_corpus.v1` at `corpus_version` `0.0.1` with `sealed: true`, `strata_counts`, `task_count`, per-task `task_sha256` and the `decision_record` rule (`null` only for `0.0.1`, a decision-record identifier for every later version); the fixed seed manifest `themis.benchmark_seed_manifest.v1` at `seed_manifest_version` `0.0.1` with `seeds` `[101, 202, 303]`, derivation `task-seed-v1` (`task_seed = 1 + ((seed * 2654435761 + task_index) mod 2147483647)`) and PRNG `xorshift32-v1`; the eight-metric set of [THEMIS-LANG-LDS-001 §20 AC-12](spec/language/themis-language-design-spec.md) (`first_pass_parse_rate`, `first_pass_verification_success`, `generation_tokens`, `context_size`, `repair_iterations`, `regression_rate`, `build_time`, `verification_cost`) with formula, measure and oracle, unit and determinism class, the token counting rule `ws-token-1`, six deterministic metrics and two measured metrics (`build_time`, `verification_cost`); the two deterministic arms `syntax_reference_arm` (grammar reference, diagnostic template list and diagnostics catalogue in the context; diagnostics-directed repair) and `cold_start_arm` (no syntax reference; blind reseed from the seed manifest PRNG), both defined without any model call and with a closed `arm_definition` pair; the report template `themis.benchmark_report.v1` binding the corpus and seed manifests by `corpus_sha256` and `seed_manifest_sha256`, the closed `run_record` (`harness_version`, `harness_sha256`, `oracle` pins and a `measured` record), the thresholds shape (`open_report_only` with a null decision record, empty rows and `report_only` while O-15 is OPEN; `fixed` with a decision-record identifier, eight rows and `pass` or `fail`), the per-arm `metrics` and `tasks[]` rows, `summary` with `limitations[]` and the `report_content_hash` digest record of [DR-ARCH-D01](docs/decisions/DR-ARCH-D01.md) excluding every member named `measured`; the reproducibility rules; validation rules `BR-VR-01` to `BR-VR-20`, conformance IDs `BR-01` to `BR-12` and recorded design decisions; O-15 remains OPEN and this artifact fixes no threshold (AC-12 cannot pass).
- `spec/benchmark/fixtures/`: seven fixture records validated against the schema: one task per stratum (`task-unit-0001.json`, `task-repo-0001.json`, `task-contest-0001.json`, `task-terminal-0001.json`), the sealed corpus manifest `corpus.v0.0.1.json`, the fixed seed manifest `seed_manifest.v0.0.1.json` and the report template `report.template.open.json` (a template record whose `summary.limitations[]` states that no benchmark run has been executed at v0.0.1).
- `spec/benchmark/check-benchmark.py`: schema check, fixture validation, Markdown example validation, semantic checks (task hashes, corpus and seed hashes, metric aggregates recomputed from the rows, report content hash and its member-order invariance, measured separation, summary derivation, derivation samples) and negative probes (91 checks).

### Changed

- Release set 0.0.61: version header, release-set line and §1 inventory versions of `spec/documentation-index.md`; the §1.1 agent benchmark companion artifact row and the `spec/benchmark/` entry in §1.2; the O-15 note in §7; §10 changes and §11 revision-history row; headers of the six specification documents aligned.
- `README.md`, `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md`: aligned to release set 0.0.61 and record the published agent benchmark companion artifact; the technical roadmap gains the WP-15 row and the feature roadmap records the benchmark artifact on the agent benchmark row.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.61 |
| Date | 2026-12-31 |
| Change class | PATCH (compatible, additive companion artifact) |
| Approval | maintainer |

- Incompatible changes: none. No existing specification text, MUST rule, record kind, schema version, fixture, decision row, decision value or decision status is removed or changed. The published artifact is version 0.0.1 and its record schema version is 1.0.
- Affected specification documents: `spec/benchmark/themis-benchmark.md` (new, THEMIS-BENCH-001), `spec/benchmark/themis-benchmark.schema.json` (new), `spec/benchmark/fixtures/` (new, seven fixtures), `spec/benchmark/check-benchmark.py` (new), `spec/documentation-index.md` (THEMIS-INDEX-001), and the `Version` header lines of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 aligned to 0.0.61. No decision row, decision value or decision status changed: the register stays at 78 DECIDED and 1 OPEN (O-15).
- Removed or deprecated elements: none.

## [0.0.60] - 2026-12-31

Published the agent interface companion artifact THEMIS-AGENT-001 (version 0.0.1, envelope schema version 1.0) under `spec/agent/` for WP-14 and Stage D of the build plan: the typed request and response envelope, the closed operation enum of seventeen operations covering every required operation of Architecture §5.1, the closed error code enum of nine `AGENT-ERR-*` codes, the agent authority rules and negative list of the Architecture §5.10 matrix, the typed patch contract, the structured TIR canonicalization contract, the separate semantic and textual diff sections and the JSON Schema with ten fixture records and a check tool (the release set moves to 0.0.60, PATCH, compatible).

### Added

- `spec/agent/themis-agent-api.md` (THEMIS-AGENT-001, version 0.0.1, envelope schema version 1.0) and `spec/agent/themis-agent-api.schema.json` (draft 2020-12, root `oneOf` over 35 closed branches, every object closed): the request envelope `themis.agent_request.v1` (`record_kind`, `schema_version` `1.0`, `canonicalization_version` `jcs-rfc8785-1`, `request_id`, `op`, `parameters`) and the response envelope `themis.agent_response.v1` (`record_kind`, the same version members, verbatim `request_id`, `op`, `ok` and exactly one of `result` or `error`); the closed operation enum of seventeen operations covering every required operation of [THEMIS-ARCH-LANG-001 §5.1](spec/architecture/themis-architecture-spec.md) (`parse_validate`, `query_symbols`, `query_references`, `query_call_graph`, `query_dependencies`, `inspect_types`, `inspect_effects_capabilities`, `inspect_ownership_lifetimes`, `apply_typed_patch`, `semantic_diff`, `run_compiler`, `run_verifier`, `run_tests`, `query_diagnostics_remediation`, `tir_validate_canonicalize`, `translator_report`, `runtime_state_trace`) with closed per-operation parameters and result shapes; the closed error code enum of nine `AGENT-ERR-*` codes (`AGENT-ERR-SCHEMA`, `AGENT-ERR-UNKNOWN-OP`, `AGENT-ERR-UNAUTHORIZED`, `AGENT-ERR-INVALID-PATCH`, `AGENT-ERR-NON-CANONICAL-TIR`, `AGENT-ERR-NOT-FOUND`, `AGENT-ERR-UNSUPPORTED`, `AGENT-ERR-INTERNAL`, `AGENT-ERR-TIMEOUT`) and the fixed request validation order of seven stages; the agent authority rules of the [THEMIS-ARCH-LANG-001 §5.10](spec/architecture/themis-architecture-spec.md) matrix with the closed negative list `N-01` to `N-07` (write source outside `apply_typed_patch`, write promotion policy or decision record, write assurance evidence, write TIR file text or edit TIR textually, write translator report, write runtime generation, write governance review record), each rejected with `AGENT-ERR-UNAUTHORIZED` before the operation runs; the typed patch contract (`replace`, `insert`, `delete` over one of `symbol_id`, `span` or a relative source `path`, atomic apply-and-revalidate, `AGENT-ERR-INVALID-PATCH` on failure, no `allow_invalid` in version `1.0`); the `tir_validate_canonicalize` contract that accepts a structured TIR 0.0.8 object only, rejects non-canonical TIR with `AGENT-ERR-NON-CANONICAL-TIR` and records provenance, source revision and the versioned `tir_hash`; `semantic_diff` with separate `semantic` and `textual` sections over the nine change classes of [THEMIS-TRANSLATION-SPEC-001 §10](spec/translation/themis-translation-spec.md) and the wording-only rule; deterministic responses with verbatim `request_id` echo and no time, duration or host data; the diagnostics projection of schema `1.2` with the four remediation grades; the `translator_report` and `runtime_state_trace` bridge operations returning `supported: false` until Stage E and Stage F implementations exist; validation rules `AG-VR-01` to `AG-VR-18`, conformance IDs `AG-01` to `AG-14`, five record pairs and the mapping that the semantic-versus-textual partition is owned by [THEMIS-TRANSLATION-SPEC-001 §10](spec/translation/themis-translation-spec.md) while D-19 owns the shared canonical JSON serialization.
- `spec/agent/fixtures/`: ten example records (five request and response pairs) validated against the schema.
- `spec/agent/check-agent-api.py`: schema check, fixture validation, Markdown example validation and twenty-seven negative and positive probes (50 checks).

### Changed

- Release set 0.0.60: version header, release-set line and §1 inventory versions of `spec/documentation-index.md`; the §1.1 agent API companion artifact row and the `spec/agent/` entry in §1.2; §10 changes and §11 revision-history row; headers of the six specification documents aligned.
- `README.md`, `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md`: aligned to release set 0.0.60 and record the published agent interface companion artifact; the technical roadmap gains the WP-14 row and the feature roadmap gains the typed agent interface row.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.60 |
| Date | 2026-12-31 |
| Change class | PATCH (compatible, additive companion artifact) |
| Approval | maintainer |

- Incompatible changes: none. No existing specification text, MUST rule, operation, error code meaning, record kind, schema version, fixture, decision row, decision value or decision status is removed or changed. The published artifact is version 0.0.1 and its envelope schema version is 1.0.
- Affected specification documents: `spec/agent/themis-agent-api.md` (new, THEMIS-AGENT-001), `spec/agent/themis-agent-api.schema.json` (new), `spec/agent/fixtures/` (new), `spec/agent/check-agent-api.py` (new), `spec/documentation-index.md` (THEMIS-INDEX-001), and the `Version` header lines of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 aligned to 0.0.60. No decision row, decision value or decision status changed: the register stays at 78 DECIDED and 1 OPEN (O-15).
- Removed or deprecated elements: none.

## [0.0.54] - 2026-12-31

V1 language prerequisites for the pure-source standard-library modules `std.fs.path` and `std.crypto.digest` (build plan item BP-Q-11): fourteen predeclared core functions for Text, Bytes and Int bitwise operations, a documented recursion depth budget as the bounded-iteration rule, and TIR schema 0.0.8 with nine primitive instruction kinds (the specification set moves to 0.0.54, PATCH, compatible; TIR schema additive MINOR 0.0.7 to 0.0.8).

### Added

- `spec/language/themis-language-design-spec.md` (THEMIS-LANG-LDS-001) §4.5: predeclared core functions of the core prelude written with the existing call syntax: `text_len(t) -> Int`, `text_byte_at(t, index) -> Option <Int>`, `text_slice(t, start, end, allocator) -> Option <Text>`, `text_concat(a, b, allocator) -> Text`, `bytes_len(b) -> Int`, `bytes_get(b, index) -> Option <Int>`, `bytes_slice(b, start, end, allocator) -> Option <Bytes>`, `bytes_concat(a, b, allocator) -> Bytes`, `int_xor`, `int_and`, `int_or`, `int_not(a) -> Int`, `int_shl`, `int_shr`. Text and Bytes are byte-oriented; an out-of-range index or an invalid slice range (negative bound, `start > end`, `end > len`) returns `none` under the `Option` absence rule of §7.1 and never traps, panics or wraps; the four allocating functions take the explicit allocator argument of §6.4 and must be called inside a `region` or `arena` block; the six bitwise functions wrap over 64-bit two's-complement patterns, `int_shr` is arithmetic (sign-propagating) and the shift count is reduced modulo 64; the design choices (byte-oriented text, `Option` for range failure, modulo-64 shift count, arithmetic right shift) are recorded with their reasons and reopening conditions. The grammar artifact (version 0.0.38) is unchanged: the surface is predeclared functions, not new productions, keywords or punctuation tokens, following the predeclared-constructor precedent of grammar v1.1 part 2.
- `spec/language/themis-language-design-spec.md` §4.6: bounded iteration as function recursion with a declared, overridable recursion depth budget recorded in canonical TIR module metadata under `recursion_budget` `{limit, source}` (provisional default 1024 active frames) and recorded in the TIR metadata; exhaustion fails closed as a `resource_exhaustion` panic of DR-LDS-O09 reported by a runtime check of kind `resource_quota` with `panic_record` failure behavior; no loop construct, keyword or instruction kind is added.
- `spec/tir/themis-tir-schema.md` and `spec/tir/themis-tir-schema.schema.json` version 0.0.8 (schema version 0.0.8, canonical form version 0.0.8): nine new primitive instruction kinds `text_len`, `text_byte_at`, `text_slice`, `text_concat`, `bytes_len`, `bytes_get`, `bytes_slice`, `bytes_concat` and `int_bitwise` (closed `op` set `xor`, `and`, `or`, `not`, `shl`, `shr`; 47 instruction kinds) with their field and typing rules in the new §1.6.4, and the optional module metadata field `recursion_budget` `{limit, source}` with the depth-exhaustion `resource_quota`/`panic_record` runtime check rule; migration record from 0.0.7 to 0.0.8 and the revision-history row.
- `spec/tir/fixtures/`: all 49 positive and 32 negative fixtures re-baselined under the 0.0.8 version tuple with `expected-tir-hashes.json` recomputed; `scripts/tir_ref.py` version constants aligned to the 0.0.8 tuple so `verify-dir` and `--self-test` (136 checks) pass; validation rules for the new instruction kinds and the `recursion_budget` record are carried by the follow-up card `STD-LANG-PRIM-TIR`.
- `docs/plan/build-plan.md` (version 0.0.19): open item BP-Q-11 records the published language prerequisites (predeclared-function route with the grammar unchanged, recursion budget, TIR schema 0.0.8) and stays open until the language prerequisite cards `STD-LANG-PRIM-TIR` and `STD-LANG-PRIM-COMP` land.

### Changed

- Release set 0.0.54: headers of the six specification documents and the release-set lines aligned; `spec/documentation-index.md` section 1.1 and section 1.2 companion-artifact rows (TIR schema version 0.0.8, 47 instruction kinds, the nine primitive instruction kinds and the `recursion_budget` record), section 10 and revision history updated; public pages and `README.md` aligned.
- `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md`: aligned to release set 0.0.54; the TIR schema artifact reference records schema version 0.0.8 and canonical form version 0.0.8.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.54 |
| Date | 2026-12-31 |
| Change class | PATCH (compatible, additive language prerequisites); TIR schema MINOR additive 0.0.7 to 0.0.8 |
| Approval | maintainer |

- Release-set version: 0.0.54. Date: 2026-12-31.
- Change class: PATCH (compatible) for the specification set; the TIR schema moves MINOR 0.0.7 to 0.0.8 under THEMIS-VERSION-001 section 5 and DR-ARCH-D10, and the canonical form version moves to 0.0.8 with a full fixture hash re-baseline.
- Incompatible changes: none. No existing grammar production, keyword, punctuation token, instruction kind, field, rule or closed-set member is removed or renamed; the grammar artifact stays at version 0.0.38. Implementation note: the tracked compiler crates, the TIR round-trip suite under `tests/tir/` and the standard-library modules `std.fs.path` and `std.crypto.digest` still target the earlier schema 0.0.7 and the pre-prerequisite language surface; they are updated by the follow-up cards `STD-LANG-PRIM-TIR`, `STD-LANG-PRIM-COMP` and the module cards.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/language/themis-language-design-spec.md` (THEMIS-LANG-LDS-001), `spec/tir/themis-tir-schema.md` (THEMIS-TIR-SCHEMA-001), `spec/tir/themis-tir-schema.schema.json`, `spec/tir/fixtures/`, `scripts/tir_ref.py`, `spec/documentation-index.md` (THEMIS-INDEX-001), `docs/plan/build-plan.md`; the `Version` headers of THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 are aligned to 0.0.54. No decision row, decision value or decision status changed: the register stays at 78 DECIDED and 1 OPEN (O-15).

## [0.0.53] - 2026-12-31

Closed decision D-31 with decision record DR-LDS-D31, fixing the cryptographic digest and keyed message authentication algorithms of `std.crypto.digest` to SHA-256 (FIPS 180-4) and HMAC-SHA-256 (RFC 2104), and republished the standard library companion artifact at version 0.0.5 with the additive algorithm traceability (the specification set moves to 0.0.53, PATCH, compatible).

- `docs/decisions/DR-LDS-D31.md` (new): decision record D-31, owning specification THEMIS-STDLIB-001 §10.2, §10.5 and THEMIS-LANG-LDS-001 §11, status DECIDED, gate GATE-13, approver `maintainer`; records the V1 suite SHA-256 (FIPS 180-4) and HMAC-SHA-256 (RFC 2104) over the 64-byte SHA-256 block with inner pad `0x36` and outer pad `0x5c`, the closed primitive selectors, the key acceptance range 0 to 64 bytes, the 32-byte tag length and the constant-time tag comparison, the error-code mapping of THEMIS-STDLIB-001 §10.3 and that the module stays pure source with no host symbol and no capability value; FNV-1a-64 is rejected as a cryptographic claim (non-cryptographic checksum); the record carries the published FIPS 180-4 and RFC 4231 test vectors, the test corpus, the `not_applicable` agent task benchmark with reason, the implementation cost, the correctness and safety analysis, the evidence links, the blocked acceptance criteria (none) and the owner approval; the language prerequisite for byte-slice access, integer bitwise operations and bounded iteration is recorded as the build plan open item `BP-Q-11`.
- `docs/decisions/README.md`: the registry table gains the row `DR-LDS-D31` (decision D-31, owning specification THEMIS-STDLIB-001, DECIDED, GATE-13).
- `spec/stdlib/themis-stdlib.md` (THEMIS-STDLIB-001, version 0.0.5): the header gains record DR-LDS-D31 in the decision-record list; §10.2 adds the algorithm item fixed by DR-LDS-D31 and notes that the reopening condition of the primitive-family design choice is satisfied for hash and keyed message authentication; §10.5 adds the fixture sentence for the SHA-256 and HMAC-SHA-256 vectors; §15 records the algorithm traceability; revision history row 0.0.5 added. No MUST text, module ID, error code, conformance ID or capability rule changed.
- `spec/documentation-index.md`: §3 adds the D-31 DECIDED row (owner THEMIS-STDLIB-001, reference record DR-LDS-D31), §1.1 and §1.2 record the standard library artifact at version 0.0.5 and the algorithm suite fixed by record DR-LDS-D31, §3, §7 and §10 record the closure; version header, release-set line and §1 inventory aligned to 0.0.53; §11 adds the 0.0.53 row. The register now counts 78 DECIDED and 1 OPEN rows (O-15).
- `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md`: aligned to release set 0.0.53; the decision-register count updated to 78 DECIDED and 1 OPEN; the standard library artifact reference records version 0.0.5 (parts 1, 2, 3 and 4) and the algorithm suite fixed by record DR-LDS-D31.
- `README.md`: the specification-set versions, status line and the standard library artifact reference aligned to 0.0.53 and artifact version 0.0.5.
- `docs/plan/build-plan.md` (version 0.0.18): the Decision gates intro counts 47 rows (46 DECIDED and 1 OPEN) and the decision gates table gains the D-31 row (WP-23 `std.crypto.digest`, GATE-13); the standard library companion artifact row records version 0.0.5 and the algorithm suite fixed by D-31; new open item BP-Q-11 records the V1 language prerequisites for the pure-source standard-library modules (Text and Bytes primitives, Int bitwise wrapping operations, bounded loop or documented recursion budget; grammar MINOR, TIR schema version bump and language cards proposed; owner ratification requested); the BP-Q-09 text names "a further decision record" instead of D-31; the specification-set version in Purpose and status is aligned to 0.0.53.
- `docs/plan/open-decisions.md` (version 0.0.5): adds the D-31 row and the D-01 to D-31 summary row; the row count is 47 and the total register row is 79 rows (78 DECIDED, 1 OPEN: O-15).
- Updated the version header, the release-set line, the section 1 inventory versions, the three public pages and `README.md` to 0.0.53; aligned the headers of the six specification documents to 0.0.53. No existing decision row, decision value or status changed.

## [0.0.52] - 2026-12-31

Minor bump of the Apple ARM64 ABI profile and execution model companion artifact THEMIS-ABI-001 from version 0.2.0 to 0.3.0, adding the eighteen host runtime symbols of the WP-23 system layer and the startup step `_themis_rt_process_init`, reconciling the `entry_grants` record and stating the `Text` argument convention (the specification set moves to 0.0.52, PATCH, compatible).

- `spec/abi/themis-abi-arm64.md` (THEMIS-ABI-001, version 0.3.0, ABI profile version 0.0.1): the closed host runtime symbol set of §3.4 grows from eighteen to thirty-six symbols with the seventeen WP-23 system-layer symbols — `_themis_rt_fs_open`, `_themis_rt_fs_read`, `_themis_rt_fs_write`, `_themis_rt_fs_seek`, `_themis_rt_fs_stat`, `_themis_rt_fs_close`, `_themis_rt_fs_dir_open`, `_themis_rt_fs_dir_next`, `_themis_rt_fs_dir_create` and `_themis_rt_fs_dir_remove` for `std.fs.file` and `std.fs.dir` (class `filesystem`), `_themis_rt_process_init` (startup object, step 1b), `_themis_rt_process_arg_count`, `_themis_rt_process_args`, `_themis_rt_process_env`, `_themis_rt_process_identity` and `_themis_rt_process_terminate` for `std.os.process` (class `process_control`, V1 scope `target == 0`, `signal` `{15}`), `_themis_rt_random` for `std.crypto.random` (no capability; explicit source) — plus the enabling `_themis_rt_capability_grant` (compiler-emitted `capability_grant` lowering), traced to THEMIS-STDLIB-001 §8, §9 and §10, each with its AAPCS64 integer-class signature, contract and common failure-code, rights-mask and handle rules. §3.2 adds startup step 1b `_themis_rt_process_init(argc: i64, argv: i64) -> i32` between `_themis_rt_init` and `_themis_main`, with a nonzero return handled like step 1 (stderr line, exit status 125); `_themis_main` and the exit-status rule are unchanged. §3.5 and §7.1 reconcile `entry_grants` to the closed record `{capability_symbol_id, boundary, class, audit}` (dropped `handle_register`), state that `_themis_rt_init` provisions the root grants on behalf of the startup object for any object — program or library — that declares an exported capability grant, that `audit` MUST be `true` for non-attenuable classes with default rights `filesystem` 3 and `process_control` 15, and that module code obtains a handle only through the `_themis_rt_capability_grant` lowering. §3.4 states the text argument convention: a `Text` argument of a host symbol is passed as two i64 registers `(ptr, len)` (manifest `schema_version` 0.0.2). The `ABI-24` expected observation of §8.2 and recorded limitation 3 of §9.3 are aligned to step 1b. The bump is a MINOR bump under §9.1: no layout, register rule, passing rule, tag value, symbol grammar or entry/exit contract changed and the ABI profile version remains 0.0.1; no new decision record. Revision history row 0.3.0 added at 31 December 2026.
- `spec/abi/themis-abi-arm64.schema.json`: title updated to version 0.3.0; the `entry_grants` item of the `module_meta` record is the closed `{capability_symbol_id, boundary, class, audit}` (required `class` and `audit` added; `handle_register` absent); `abi_profile_version` remains const 0.0.1 and every other record schema is unchanged.
- `spec/documentation-index.md`: the §1.1 Apple ARM64 ABI profile row and the `spec/abi/` entry in §1.2 record artifact version 0.3.0, the thirty-six-symbol host runtime set, step 1b, the reconciled `entry_grants` record and the text argument convention; §10 and §11 updated.
- `docs/plan/build-plan.md` (version 0.0.17): the Apple ARM64 ABI profile companion artifact row records version 0.3.0 with the thirty-six-symbol host runtime set; the specification-set version in Purpose and status is aligned to 0.0.52.
- The ABI artifact version references in `README.md`, `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md` record version 0.3.0.
- Updated the version header, the release-set line, the section 1 inventory versions, the three public pages and `README.md` to 0.0.52; aligned the headers of the six specification documents to 0.0.52. No decision row, decision value or status changed (77 DECIDED and 1 OPEN, O-15).

## [0.0.51] - 2026-12-31

Minor bump of the Apple ARM64 ABI profile and execution model companion artifact THEMIS-ABI-001 from version 0.1.0 to 0.2.0, adding two host runtime symbols for the read-only module introspection of `std.test.introspect` (the specification set moves to 0.0.51, PATCH, compatible).

- `spec/abi/themis-abi-arm64.md` (THEMIS-ABI-001, version 0.2.0, ABI profile version 0.0.1): the closed host runtime symbol set of §3.4 grows from sixteen to eighteen symbols with `_themis_rt_module_meta_self` (`(out_ptr: i64, out_cap: i64) -> i64`: copy the `themis.module_meta.v1` bytes of the module registered by the most recent `_themis_rt_init` call into `out_ptr`, return the byte length, or 0 when no module is registered, `out_ptr` is 0, or `out_cap` is smaller than the record) and `_themis_rt_module_meta_value` (`(field: i64) -> i64`: field 1 is the FNV-1a-64 hash of the UTF-8 `module_id` string with offset basis `0xcbf29ce484222325` and prime `0x100000001b3`, field 2 the same hash of the UTF-8 `generation_id` string, field 3 the export count, field 4 the metadata record byte length, `-1` for an unknown field or when no module is registered), both traced to `std.test.introspect` (THEMIS-STDLIB-001 §7.2, `spec/stdlib/themis-stdlib.md`). The extended table keeps the closed-set discipline: a native artifact MUST NOT reference a host-provided symbol outside the table and the set may grow only by a further MINOR version. The bump is a MINOR bump under §9.1: no layout, register rule, passing rule, tag value, symbol grammar or entry/exit contract changed and the ABI profile version remains 0.0.1; no new decision record. Revision history row 0.2.0 added at 31 December 2026. The standard library artifact is unchanged.
- `spec/abi/themis-abi-arm64.schema.json`: title updated to version 0.2.0; `abi_profile_version` and every record schema unchanged.
- `spec/documentation-index.md`: the §1.1 Apple ARM64 ABI profile row and the `spec/abi/` entry in §1.2 record artifact version 0.2.0 and the eighteen-symbol host runtime set; §10 and §11 updated.
- `docs/plan/build-plan.md` (version 0.0.15): the Apple ARM64 ABI profile companion artifact row records version 0.2.0 with the eighteen-symbol host runtime set; the specification-set version in Purpose and status is aligned to 0.0.51.
- The ABI artifact version references in `README.md`, `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md` record version 0.2.0.
- Updated the version header, the release-set line, the section 1 inventory versions, the three public pages and `README.md` to 0.0.51; aligned the headers of the six specification documents to 0.0.51. No decision row, decision value or status changed (77 DECIDED and 1 OPEN, O-15).

## [0.0.50] - 2026-12-31

Additive registry change to the diagnostics schema and code registry for the `LOAD-05` module load-time change-class rule of DR-ARCH-D13, with the release set moved to 0.0.50 (PATCH, compatible).

- `spec/diagnostics/registry.json` (registry version 0.0.5, `schema_version` 1.2 unchanged): adds the single `tir` code `TIR-CHANGE-CLASS-01`, 121 codes across the same 13 categories (syntax 41, type 20, coherence 3, budget 5, monomorphization 5, tir 9, ownership 5, borrow 4, region 4, scope 4, effect 3, capability 6, error 12), sorted by code; no existing code, category member or meaning changed.
- `spec/diagnostics/themis-diagnostics-registry.md` (THEMIS-DIAG-REG-001, version 0.0.5): §2 table row and counts for `TIR-CHANGE-CLASS-01` (two TIR documents of the same `module_id` differ in a layout, export or signature change class; a body-only change is allowed; emitted by the verifier module load-time change-class check; remediation is never `MachineApplicable`), new §3.9 code map traced to DR-ARCH-D13 `LOAD-05` and `spec/stdlib/themis-stdlib.md` §1.5, §3.6 and §1/§2/§4/§6.5 count references, and revision history row 0.0.5. Naming choice: category `tir` with a `TIR-<AREA>-01` name instead of a new `VER-` family because the verifier already emits `tir` registry codes (`TIR-18`, `TIR-21`, `TIR-22`) and no `VER-` prefix exists in the registry.
- `spec/documentation-index.md`: the §1.1 diagnostics row records artifact version 0.0.5, registry version 0.0.5, 121 codes with the tir 9 breakdown and the new code; the `spec/diagnostics/` entry in §1.2 records the same; §10 and §11 updated. No decision row, decision value or status changed (77 DECIDED and 1 OPEN, O-15).
- The diagnostics schema and registry references in `README.md`, `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md` record registry version 0.0.5 and 121 codes.
- Updated the version header, the release-set line, the section 1 inventory versions, the three public pages and `README.md` to 0.0.50; aligned the headers of the six specification documents to 0.0.50. No implementation change: the verifier change-class rule lands in a separate card; `docs/decisions/` and `docs/plan/build-plan.md` unchanged.

## [0.0.49] - 2026-12-31

Minor bump of the Apple ARM64 ABI profile and execution model companion artifact THEMIS-ABI-001 from version 0.0.2 to 0.1.0, adding the eight host runtime symbols required by the V1 standard library to the closed host runtime symbol set (the specification set moves to 0.0.49, PATCH, compatible).

- `spec/abi/themis-abi-arm64.md` (THEMIS-ABI-001, version 0.1.0, ABI profile version 0.0.1): the closed host runtime symbol set of §3.4 grows from eight to sixteen symbols with `_themis_rt_clock_monotonic` and `_themis_rt_clock_wall` (monotonic and wall-clock readings for `std.time.clock`), `_themis_rt_log_write` (explicit sink write for `std.log.trace`), `_themis_rt_task_spawn`, `_themis_rt_task_join`, `_themis_rt_task_cancel` and `_themis_rt_task_checkpoint` (structured task scope, cancel token and checkpoint for `std.sync.task`) and `_themis_rt_module_meta` (loaded module metadata introspection for `std.test.introspect`), with AAPCS64 integer-class signatures and contracts traced to `spec/stdlib/themis-stdlib.md` §4, §5, §6 and §7. The extended table keeps the closed-set discipline: a native artifact MUST NOT reference a host-provided symbol outside the table and the set may grow only by a further MINOR version. The bump is a MINOR bump under §9.1: no layout, register rule, passing rule, tag value, symbol grammar or entry/exit contract changed and the ABI profile version remains 0.0.1; no new decision record. Revision history row 0.1.0 added at 31 December 2026.
- `spec/abi/themis-abi-arm64.schema.json`: title updated to version 0.1.0; `abi_profile_version` and every record schema unchanged.
- `spec/documentation-index.md`: the §1.1 Apple ARM64 ABI profile row and the `spec/abi/` entry in §1.2 record artifact version 0.1.0 and the sixteen-symbol host runtime set; §10 and §11 updated.
- `docs/plan/build-plan.md` (version 0.0.14): the Apple ARM64 ABI profile companion artifact row records version 0.1.0; the specification-set version in Purpose and status is aligned to 0.0.49.
- Updated the version header, the release-set line, the section 1 inventory versions, the three public pages and `README.md` to 0.0.49; aligned the headers of the six specification documents to 0.0.49. No decision row, decision value or status changed (77 DECIDED and 1 OPEN, O-15).

## [0.0.48] - 2026-12-31

Part 4 of the standard library companion artifact published for the Agent SDK cluster of the V1 standard library, with the three Agent SDK components stated as MUST text and each mapped to a fixture row, plus the refusal fixture for a tool call outside its capability policy (PATCH, compatible).

- `spec/stdlib/themis-stdlib.md` (THEMIS-STDLIB-001, version 0.0.4, parts 1, 2, 3 and 4): the normative companion artifact now adds the Agent SDK cluster of WP-25 (Agent SDK) with two new modules (`std.agent.tool`, `std.agent.policy`), closed error-code tables `STD-E-AGT-01` to `STD-E-AGT-11` (eleven new codes) and conformance IDs `STD-AGT-01` to `STD-AGT-06` (six new IDs). A structured tool is declared with a name, a typed parameter type, a result type, a declared effect set and a capability policy, registered in a closed tool table and dispatched deterministically by name; typed inputs are validated against the declared parameter type and rejected through `Result` without panic with explicit input size and text length bounds (`STD-E-AGT-04` to `STD-E-AGT-07`); a capability policy is declared over the closed capability class and rights sets of grammar v1.1, with a static compile and verification refusal under DR-LDS-O13 and a runtime dispatch refusal returning `STD-E-AGT-08` when the supplied capability value does not satisfy the policy. The three components of the Agent SDK line of `THEMIS-LANG-LDS-001` section 11 (structured tools, typed inputs, capability policies) are stated as MUST text with their sources and each has at least one fixture row, mapped in section 14.6; the WP-25 refusal fixture for a tool call outside its capability policy is `STD-AGT-04`. A scope guard distinguishes the Agent SDK cluster from the compiler agent interface of `THEMIS-ARCH-LANG-001` section 5.1. The artifact now covers all thirteen clusters of `THEMIS-ARCH-LANG-001` section 14 (twenty-seven modules, eighty error codes, fifty-three conformance IDs); the common conventions, scope, limitations and revision history are updated; GATE-13 still does not pass because no module or fixture exists in code; part 4 publishes no machine-readable schema file or check tool.
- `spec/documentation-index.md`: updated the standard library companion artifact row in section 1.1 and the `spec/stdlib/` entry in section 1.2; updated section 10 and the revision history.
- `docs/plan/build-plan.md` (version 0.0.13): the standard library artifact row records v0.0.4 parts 1, 2, 3 and 4; the specification-set version in Purpose and status is aligned to 0.0.48.
- `docs/technical-roadmap.md`: the WP-22, WP-23, WP-24 and WP-25 rows record the published artifact parts and the Agent SDK cluster; the work packages remain `Not started` and GATE-13 remains `Not passed` because no module or fixture exists in code.
- Updated the version header, the release-set line, the section 1 inventory versions, the three public pages and `README.md` to 0.0.48; aligned the headers of the six specification documents to 0.0.48. No decision row, decision value or status changed (77 DECIDED and 1 OPEN, O-15).

## [0.0.47] - 2026-12-31

Part 3 of the standard library companion artifact published for the three network-layer clusters of the V1 standard library, with the seven network API MUST items stated as MUST text and each mapped to a fixture row (PATCH, compatible).

- `spec/stdlib/themis-stdlib.md` (THEMIS-STDLIB-001, version 0.0.3, parts 1, 2 and 3): the normative companion artifact now adds the three network-layer clusters of WP-24 (Network transport, Network protocols, HTTP framework) with nine new modules (`std.net.socket`, `std.net.tls`, `std.net.dns`, `std.proto.http`, `std.proto.websocket`, `std.proto.codec`, `std.http.router`, `std.http.middleware`, `std.http.server`), closed error-code tables `STD-E-NET-01` to `STD-E-HTT-10` (thirty new codes) and conformance IDs `STD-NET-01` to `STD-HTT-05` (fifteen new IDs). The seven network API MUST items of `THEMIS-LANG-LDS-001` section 11 (streaming, cancellation, timeouts, pooling, body limits, certificate verification by default, graceful shutdown) are stated as MUST text with their sources and each has at least one fixture row, mapped in section 11.6; HTTP is stated as a standard-library capability with the sources of Language Design section 11 and Architecture section 14. Every network access operation declares a capability of class `network`, an attenuable class of DR-LDS-O13 with rights from the closed grammar v1.1 rights set; the TLS module takes an explicit trust anchor parameter with certificate verification by default and an explicit opt-in to disable it, and an explicit entropy source with the effect `random`; the pure routing, middleware and codec modules require no capability. The common conventions, scope, limitations and revision history are updated (twenty-five modules, sixty-nine error codes, forty-seven conformance IDs); the Agent SDK cluster of WP-25 is left to part 4; part 3 publishes no machine-readable schema file or check tool.
- `spec/documentation-index.md`: updated the standard library companion artifact row in section 1.1 and the `spec/stdlib/` entry in section 1.2; updated section 10 and the revision history.
- `docs/plan/build-plan.md` (version 0.0.12): the standard library artifact row records v0.0.3 parts 1, 2 and 3; the specification-set version in Purpose and status is aligned to 0.0.47.
- `docs/technical-roadmap.md`: the WP-22, WP-23 and WP-24 rows record the published artifact parts and the network API MUST coverage; the work packages remain `Not started` because no module or fixture exists in code.
- Updated the version header, the release-set line, the section 1 inventory versions, the three public pages and `README.md` to 0.0.47; aligned the headers of the six specification documents to 0.0.47. No decision row, decision value or status changed (77 DECIDED and 1 OPEN, O-15).

## [0.0.46] - 2026-12-31

Part 2 of the standard library companion artifact published for the three system-layer clusters of the V1 standard library, with the part-1 negative fixture expectations completed (PATCH, compatible).

- `spec/stdlib/themis-stdlib.md` (THEMIS-STDLIB-001, version 0.0.2, parts 1 and 2): the normative companion artifact now adds the three system-layer clusters of WP-23 (Filesystem, Process and OS, Crypto) with seven new modules (`std.fs.path`, `std.fs.file`, `std.fs.dir`, `std.os.process`, `std.os.system`, `std.crypto.digest`, `std.crypto.random`), closed error-code tables `STD-E-FS-01` to `STD-E-CRY-05` (seventeen new codes), and conformance IDs `STD-FS-01` to `STD-CRY-03` (eleven new IDs). The Filesystem cluster requires an explicit capability of class `filesystem` with attenuation and lexical revocation under DR-LDS-O13 and an explicit allocator on every allocating operation; the Process and OS cluster requires a non-attenuable `process_control` root grant with an audit marker, declares the V1 macOS Apple Silicon ARM64 profile limit, and defines the exit-status range 0 to 255; the Crypto cluster provides hash, keyed message authentication, tag verification and random byte generation with an explicit entropy source and the `random` effect, and fixes no concrete algorithm or standard. The common conventions, scope, limitations and revision history are updated (sixteen modules, thirty-nine error codes, thirty-two conformance IDs); the four remaining clusters of WP-24 and WP-25 are left to later parts; part 2 publishes no machine-readable schema file or check tool.
- Completed the negative fixture expectations for the four part-1 error codes `STD-E-COR-02`, `STD-E-MEM-01`, `STD-E-SYN-02` and `STD-E-SYN-05` in the fixture rows `STD-COR-03`, `STD-MEM-03` and `STD-SYN-03`. No published module ID, error code or conformance ID of part 1 was removed or renamed.
- `spec/documentation-index.md`: updated the standard library companion artifact row in section 1.1 and the `spec/stdlib/` entry in section 1.2; updated section 10 and the revision history.
- `docs/plan/build-plan.md` (version 0.0.11): reconciled the companion normative artifacts table with the live index (the grammar artifact row now records THEMIS-GRAMMAR-001 version 0.0.38, the TIR schema row records schema and canonical form version 0.0.7, the TCTL terminology registry row records `schema_version` 0.0.2, the package manifest and lock record row records the published THEMIS-PKG-001 version 0.0.1, the ABI profile row THEMIS-ABI-001 version 0.0.2 and the preservation and TCB row THEMIS-PRES-001 version 0.0.2 are added, and the TCB and assumption records row records the published per-profile TCB manifests while keeping the remaining WP-16 context); the standard library artifact row now records v0.0.2 parts 1 and 2.
- Updated the version header, the release-set line, the section 1 inventory versions, the three public pages and `README.md` to 0.0.46; aligned the headers of the six specification documents to 0.0.46. No decision row, decision value or status changed (77 DECIDED and 1 OPEN, O-15).

## [0.0.45] - 2026-12-31

Part 1 of the standard library companion artifact published for the six foundation clusters of the V1 standard library (PATCH, compatible).

- `spec/stdlib/themis-stdlib.md` (THEMIS-STDLIB-001, version 0.0.1, part 1): the normative companion artifact for language design section 11 and architecture section 14, covering the six foundation clusters of WP-22 (Core and collections, Memory and allocators, Sync and task, Time, Logging and tracing, Test and introspection). It publishes the common conventions for every standard-library module (a stable module ID, a generation ID, a versioned export table and the reloadable-unit rule of DR-ARCH-D13; module and API naming; the closed `STD-E-<AREA>-NN` error-code namespace; capability and effect declaration with no OS capability for the foundation clusters; conformance IDs `STD-<AREA>-NN` and the fixture rule of at least one positive, one negative and one reloadable-unit fixture per module against `LOAD-01` to `LOAD-05`), a module inventory of nine modules, API surface requirements traced to the owning sections, closed error-code tables per cluster, capability and effect rules and conformance IDs `STD-COR-01` to `STD-TST-03`. The seven clusters of WP-23, WP-24 and WP-25 are left to later parts; part 1 defines no API for them and publishes no machine-readable schema file or check tool.
- `spec/documentation-index.md`: added the standard library companion artifact row in section 1.1 and the `spec/stdlib/` entry in section 1.2; updated section 10 and the revision history.
- Updated the version header, the release-set line and section 1 inventory versions to 0.0.45; aligned the headers of the six specification documents to 0.0.45. No decision row, decision value or status changed (77 DECIDED and 1 OPEN, O-15).

## [0.0.44] - 2026-12-31

Specification corrections for GATE-05 findings F4 (defined-behaviour subset) and F6 (ABI symbol naming), with
the `themis.abi_suite.v1` record rules completed for F5 (PATCH, compatible).

- `spec/preservation/themis-preservation-and-tcb.md` (THEMIS-PRES-001, version 0.0.2): DB-0.1 is aligned with the
  executable subset of bytecode 0.0.1. Section 5.1 terminators are the closed pair `return` and `cond_br` over
  blocks with no block arguments and no block parameters; section 5.3 names `br`, `switch`, `unreachable`, block
  arguments and block parameters as outside DB-0.1; section 5.4 states that a gate classifying such a document as
  inside DB-0.1 violates `PRES-04`. No record kind, field, manifest rule or subset identifier changed. The JSON
  schema title and description carry artifact version 0.0.2.
- `spec/abi/themis-abi-arm64.md` (THEMIS-ABI-001, version 0.0.2, ABI profile version 0.0.1): the name grammar of
  section 3.3 that required identifiers to consist only of `[A-Za-z0-9_]` and rejected other modules is replaced
  by the total deterministic identifier escaping rule `esc` — bytes outside `[A-Za-z0-9]` are emitted as `_xHH`
  lowercase hex (`_x2e` for `.`, `_x2f` for `/`, `_x23` for `#`, `_x5f` for `_`), encoded segments are joined by
  `__`, literal symbol prefixes are not escaped. The rule is total, injective and keeps every emitted symbol
  inside `[A-Za-z0-9_]`; an examples table covers `pkg.c1` and `pkg.c1/fn#2`; the `themis_const` local constant
  row, the `themis_meta`/`themis_pv`/`themis_rc` templates, the section 5.1/6.2/7.1 mentions and the `ABI-18`
  expected observation follow the escaped names; the schema `symbol_native` pattern is
  `^[A-Za-z_][A-Za-z0-9_]*$`; section 9.1 states the PATCH-correction class; section 9.3 item 7 records that
  `themis-llvm` 0.0.1 still emits the pre-0.0.2 unescaped shape.
- Section 8.3 of the ABI artifact (the `themis.abi_suite.v1` output record): `cases` ids are `ABI-NN` for ABI-01
  to ABI-25, `evidence_ref` is `<artifact-path>#<locator>` and must resolve to tracked evidence, the record must
  validate against the `abi_suite` definition of the ABI JSON schema, `suite_hash` is SHA-256 over the
  `jcs-rfc8785-1` canonical JSON bytes without `suite_hash`, and a case is never dropped, merged or skipped.
- Release set bumped to 0.0.44: the version header, the release-set line and the section 1 inventory of the
  Documentation Index, the six specification headers, the public pages and `README.md` aligned to 0.0.44. No
  decision value or status changed: the register stays at 77 DECIDED and 1 OPEN (O-15). No compiler crate,
  fixture or tracked suite changed in this publication.

## [0.0.43] - 2026-12-31

Package manifest, lock record, content-addressed store, build provenance and reproducible build
companion artifact release (Stage C, WP-20).
The new companion artifact (THEMIS-PKG-001, version 0.0.1, record schema version 1.0, fixed by
DR-ARCH-D09 and consuming DR-ARCH-D01, DR-ARCH-D11 and DR-TRL-D19) is published under
`spec/packaging/`: the on-disk file names and encoding decision (authored manifest
`themis.manifest.json` and machine-generated committed lock `themis.lock.json` in ASCII canonical
JSON under `jcs-rfc8785-1`, with TOML and extensionless lock files rejected); the digest record
`{canonicalization_version, hash_algorithm, digest}` and the package content hash rule over the
sorted content tree; the manifest record `themis.package_manifest.v1` with `schema_version`
separate from package SemVer, the closed caret and exact dependency requirement grammar, the
`store` and `local_path` source kinds, targets, capability requirements and provenance binding;
the lock record `themis.package_lock.v1` with resolver identity, version, policy `mvs` and the
fixed tie-break over the exact resolved build list; the deterministic MVS selection rule and yank
rules (`themis.package_yank.v1`, `themis.package_yank_index.v1`: hide from new resolutions,
existing pin resolves with warning, artifact not deleted); the content-addressed immutable store
layout; the SLSA-style `themis.package_provenance.v1` record with builder, recipe version and
commands, exact `major.minor.patch` LLVM pin, seed compiler identity and minimum version, input
and output digest records and the reserved `attestation` field; the reproducible build rule with
the `themis.reproducibility_report.v1` and `themis.resolver_determinism_report.v1` evidence
records; the closed error and warning code table; the JSON Schema, seed package, seed evidence
records and the check tool `check-package.py`. No decision value or status changed: the register
stays at 77 DECIDED and 1 OPEN (O-15). No compiler crate, fixture or tracked suite changed in this
publication.

## [0.0.42] - 2026-12-31

Preservation contract and trusted computing base manifest companion artifact release (Stage C, WP-13).
The new companion artifact (THEMIS-PRES-001, version 0.0.1, record schema version 1.0, fixed by
DR-ARCH-D05 and DR-ASR-D06, with DR-ASR-D17 and DR-TRL-D19) is published under `spec/preservation/`:
the critical pass inventory for the pipeline from TIR down to execution (P-01 to P-18) with the
designated critical TIR-to-TIR pass `tir-opt`; the per-pass preservation contract record
`themis.preservation_contract.v1` with mandatory differential execution on the defined-behaviour
TIR subset `DB-0.1`; the differential compiler fuzzing contract and the `themis.preservation_run.v1`
record carrying corpus, seeds, duration and defect count; the TCB manifest record
`themis.tcb_manifest.v1` with the D-06 base members, per-profile rules for development, staging
and production, the assumption record `themis.assumption_record.v1` and the manifest content hash
rule; the JSON Schema, three seed manifests and the check tool. No decision value or status
changed: the register stays at 77 DECIDED and 1 OPEN (O-15). No compiler crate, fixture or tracked
suite changed in this publication.

## [0.0.41] - 2026-12-31

Apple ARM64 ABI profile and execution model companion artifact release (Stage C opening).
The new companion artifact (THEMIS-ABI-001, version 0.0.1, ABI profile version 0.0.1, fixed
by DR-ARCH-D11) is published under `spec/abi/` and fixes the boundary between canonical
TIR 0.0.7 and native ARM64 execution on macOS Apple Silicon: the AAPCS64 Apple ARM64
profile, the 22-kind TIR type-to-ABI mapping, the entry point and host boundary, the trap
and undefined-behaviour boundary, one TIR source-span table feeding the DWARF 5 and
ECMA-426 projections, the pinned toolchain provenance record, module metadata and
transformation records, and the assembly-level conformance suite `CMP-ABI-01`. No decision
value or status changed: the register stays at 77 DECIDED and 1 OPEN (O-15). No compiler
crate, fixture or tracked suite changed in this publication.

### Added

- `spec/abi/themis-abi-arm64.md` (THEMIS-ABI-001, version 0.0.1, ABI profile version 0.0.1): the Apple ARM64 ABI profile (register roles, parameter passing with independent integer `x0`-`x7` and floating-point `d0`-`d7` sequences, result passing including the `x8` indirect result register, 16-byte stack alignment, frame record layout, no red zone, `x18` reserved, variadic exclusion, Mach-O `_` symbol naming, target triple `arm64-apple-macosx14.0.0` and LLVM data layout string); the 22-kind TIR type-to-ABI mapping (`i64`, `bool` 0/1 byte, `unit`, `f64`, `text`/`bytes` 16-byte `{ptr, len}` fat values, `allocator`, `region`, `arena` and `capability` 8-byte handles, `result`/`option`/`enum` tag `i32` at offset 0 with payload at offset 8, `record`/`tuple` natural-alignment layout, `array`, `slice`, `linear`, `atomic` over `{i64, f64, bool}` with `seq_cst`/`monotonic` mapping, `borrow` pointer, `fn` code pointer, `param` not a runtime type) with the HFA classification; the entry point `_themis_main` (`() -> i64`), the host startup sequence (`_themis_rt_init`, `_themis_main`, `_themis_rt_fini`, `exit(status & 0xFF)`), the symbol naming and visibility table, dispatch slots and the closed host runtime symbol set (`_themis_rt_alloc`, `_themis_rt_free`, `_themis_rt_arena_create`, `_themis_rt_arena_destroy`, `_themis_rt_capability_check`, `_themis_rt_panic`); the capability and entry-grant boundary; the trap and undefined-behaviour boundary with 16 UB rows, the runtime-check lowering rule per `failure_behavior`, the panic abort rule and the native `themis.runtime_check.v1` record string; one `themis.span_table.v1` TIR source-span table with the DWARF 5 projection (compile unit, file table, line rows, subprogram and type DIEs) and the ECMA-426 version 3 source-map projection, with the artifact-to-map-to-TIR-to-source trace chain and the negative test; `themis.build_provenance.v1` with the pinned values read on the build machine (Apple clang 21.0.0 (clang-2100.5.3.3), SDK 27.3, macOS 27.3.1 (26C91), rustc 1.101.0 (4fe83d837 2026-12-22) seed) and the exact `major.minor.patch` pin rule; `themis.module_meta.v1` with symbol bindings and dispatch slots; `themis.transform_record.v1` transformation records; the assembly conformance suite `CMP-ABI-01` with cases ABI-01 to ABI-25 and the `themis.abi_suite.v1` output record, plus conformance IDs `CMP-PROV-01`, `CMP-MAP-01` and `LOAD-01`.
- `spec/abi/themis-abi-arm64.schema.json`: JSON Schema (draft 2020-12) for the five record kinds of THEMIS-ABI-001 (`build_provenance`, `module_meta`, `span_table`, `transform_record`, `abi_suite`), closed objects, with 15 definitions.

### Changed

- Release set 0.0.41: headers of the six specification documents and the release-set lines aligned; `spec/documentation-index.md` section 1.1 companion artifact row and section 1.2 `spec/abi/` entry, section 10 and revision history updated; public pages and `README.md` aligned.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.41 |
| Date | 2026-12-31 |
| Change class | PATCH (compatible, new companion artifact; no existing normative text changed) |
| Approval | maintainer |

- Release-set version: 0.0.41. Date: 2026-12-31.
- Change class: PATCH (compatible) for the specification set. A new normative companion artifact is added under `spec/abi/` with its own version 0.0.1 and ABI profile version 0.0.1; no existing clause, TIR field, schema, fixture, compiler crate or tracked suite changed.
- Incompatible changes: none. The artifact records limitations that are not gaps fixed here: TIR 0.0.7 does not carry per-instruction source spans, so the span table is a companion build record bound to TIR node ids (see THEMIS-ABI-001 section 9.3); the conformance suite of section 8 is specified and not yet executed, and its run is Stage C evidence.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/abi/themis-abi-arm64.md` (THEMIS-ABI-001), `spec/abi/themis-abi-arm64.schema.json`, `spec/documentation-index.md` (THEMIS-INDEX-001); the `Version` headers of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 are aligned to 0.0.41.

## [0.0.40] - 2026-12-31

TIR schema 0.0.7 release (Stage B gap closure). The TIR schema companion artifact
(THEMIS-TIR-SCHEMA-001, version 0.0.7, schema version 0.0.7, canonical form version 0.0.7)
closes the seven TIR representation gaps measured by the Stage B conformance suites
(`tests/ownership`, `tests/effects`, `tests/errors`) for the WP-07, WP-08 and WP-09 exit
criteria: Result/Option switch patterns `ok`/`err`/`some`/`none` with payload bindings and
the `payload` instruction, failure-branch records with `path_id` on `propagate`/`convert`
and `failure_path` on every `err`/`none` arm, the per-function `coverage` triple with
`incomplete` markers for `low_level` and `dispatch`, the per-function `low_level` marker,
the `propagate` conversion-relation rule of DR-LDS-O07/O-08, the region-handle borrow rule
of DR-LDS-O06, and the legacy effect-name clarifying note. No decision value or status
changed: the register stays at 77 DECIDED and 1 OPEN (O-15).

### Added

- `spec/tir/themis-tir-schema.md` and `spec/tir/themis-tir-schema.schema.json` version 0.0.7: four Result/Option switch pattern kinds `ok`, `err`, `some`, `none` (11 switch pattern kinds) with optional `binding` on `ok`/`err`/`some`, recursive nested Result/Option sub-patterns, scrutinee-type agreement and exhaustiveness; the new `payload` instruction (38 instruction kinds); required `path_id` on `propagate` and `convert`; a required `failure_path` on every `err` and `none` switch arm with the arm record and its `propagate`/`convert` node sharing one D-16 path id, one `conversion_relation_id` and the node value id; the per-function `coverage` triple `{effects, capabilities, regions}` (region coverage keeps the required `{effects, capabilities}` pair) with `incomplete` required on `low_level` functions (`effects`, `capabilities`, `regions`) and on functions with an indirect `dispatch` call (`effects`, `capabilities`); the optional per-function `low_level` marker with the `module.low_level` consistency rule; the `propagate` return rule aligned with DR-LDS-O07/O-08; the borrow region rule admitting the `region_alloc`/`arena` region handle of the same function (DR-LDS-O06); and the clarifying note that TIR accepts only the closed eleven-name effect keyword set (no legacy `io`, `state`, `heap`).
- `spec/tir/fixtures/`: positive fixtures TIR-45 to TIR-49 (Result switch with failure_path, Option switch, propagate/convert with a declared `Text -> Bytes` relation, arena region-handle borrow, low_level function with incomplete coverage markers and a dispatch function) and negative fixtures TIR-N29 to TIR-N32 (propagate return error with no matching relation, `some` pattern on a result scrutinee, `err` arm without failure_path, `dispatch` function with `present` coverage); all 49 positive and 32 negative fixtures re-baselined under the 0.0.7 version tuple with `expected-tir-hashes.json`.
- `scripts/tir_ref.py`: schema 0.0.7 validation rules for the Result/Option switch patterns, `payload` instruction, failure-branch path-id/relation agreement, per-function coverage triple with `low_level`/`dispatch` incomplete rules, per-function `low_level` marker, propagate conversion-relation rule and region-handle borrow rule; `--self-test` extended (136 checks).
- TIR revision row 0.0.7, entity coverage matrix updates (TIR-05, TIR-06, TIR-07, TIR-09, TIR-16) and the migration record from 0.0.6 to 0.0.7 with the documented compatibility notes.
- `spec/grammar/themis-grammar-v1.md`: clarifying note in the revision history that the grammar v1.1 effect keyword set is closed and the legacy `io`, `state` and `heap` effect names are rejected with `SYN-UNKNOWN-EFFECT` (no grammar production changed).

### Changed

- Release set 0.0.40: headers of the six specification documents and the release-set lines aligned; `spec/documentation-index.md` section 1.1 and section 1.2 companion-artifact rows (TIR schema version 0.0.7, 22 type kinds, 38 instruction kinds, 11 switch pattern kinds, fixtures TIR-01 to TIR-49 and TIR-N01 to TIR-N32), section 10 and revision history updated; public pages and `README.md` aligned.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.40 |
| Date | 2026-12-31 |
| Change class | PATCH (compatible, additive TIR schema extension); TIR schema MINOR additive 0.0.6 to 0.0.7 |
| Approval | maintainer |

- Release-set version: 0.0.40. Date: 2026-12-31.
- Change class: PATCH (compatible) for the specification set; the TIR schema moves MINOR 0.0.6 to 0.0.7 under THEMIS-VERSION-001 section 5 and DR-ARCH-D10, and the canonical form version moves to 0.0.7 with a full fixture hash re-baseline.
- Incompatible changes: none at the specification level. Tightenings follow the closed-world model closure: `path_id` becomes required on `propagate` and `convert`; `regions` becomes required in the function `coverage` object; `failure_path` becomes required on `err` and `none` switch arms and must agree with its propagate/convert node; a `low_level` function requires all three coverage markers `incomplete` and a `dispatch` function requires `effects` and `capabilities` `incomplete`. Implementation note: the tracked compiler crates and the TIR round-trip suite under `tests/tir/` still target schema 0.0.6 / release set 0.0.39 and are expected to be synced to schema 0.0.7 by the next implementation work (F12); the parser still accepts the legacy effect shim until F13; TIR fixtures were re-baselined to 0.0.7 and the compiler crates are untouched by this publication.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/tir/themis-tir-schema.md` (THEMIS-TIR-SCHEMA-001), `spec/tir/themis-tir-schema.schema.json`, `spec/tir/fixtures/`, `scripts/tir_ref.py`, `spec/documentation-index.md` (THEMIS-INDEX-001), `spec/grammar/themis-grammar-v1.md` (revision-history clarifying note); the `Version` headers of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 are aligned to 0.0.40.

## [0.0.39] - 2026-12-31

TIR schema 0.0.6 release (Stage B). The TIR schema companion artifact (THEMIS-TIR-SCHEMA-001, version 0.0.6, schema version 0.0.6, canonical form version 0.0.6) publishes the Stage B constructs of grammar v1.1 so that lowering and an independent verifier can re-check the Stage B obligations (WP-07 to WP-10): named lifetime/region parameter lists and named-region borrows (DR-LDS-O05), region/arena regions with the explicit allocator and the `alloc` instruction (DR-LDS-O06), the structured scope region with failure policy, timeout and cancel token plus task regions and task spawn/join/cancel instructions (DR-LDS-O10), the two-tier atomic surface (DR-LDS-D04), the closed effect keyword set (DR-LDS-O14), capability classes, grant audit marker and capability instructions (DR-LDS-O13), `Result`/`Option` constructors and `propagate`/`convert` with `conversion_relation_id` (DR-LDS-O07, DR-LDS-O08), the closed panic classes with termination behavior and runtime-check identities (DR-LDS-O09), per-branch `failure_path` path-id records (DR-ASR-D16) and obligation coverage markers (DR-ASR-D17). No decision value or status changed: the register stays at 77 DECIDED and 1 OPEN (O-15).

### Added

- `spec/tir/themis-tir-schema.md` and `spec/tir/themis-tir-schema.schema.json` version 0.0.6: five new type kinds (`region`, `arena`, `capability`, `result`, `option`; 22 type kinds total); optional `lifetime_params` on function, record, enum, trait, trait method and impl declarations; optional module `termination`, `low_level`, `runtime_checks` and `conversion_relations`; optional capability `class` and grant `audit` with the non-attenuable class audit rule; optional function `runtime_check_ids`; optional coverage `obligations` marker (`proven`, `absent`, `partial`); optional switch-arm `failure_path` record (`path_id`, `category`, `exit_kind`, optional `node` and `conversion_relation_id`) with module-unique path ids; optional `path_id` on `cancel` and `panic`; `arena` and `task` region kinds (7 region kinds) with required scope `policy`, `timeout` and `cancel_token`; argument modifiers `region` and `cancel`; fifteen new instruction kinds (`alloc`, `task_spawn`, `task_join`, `scope_join`, `cancel`, `propagate`, `convert`, `ok`, `err`, `some`, `none`, `capability_grant`, `capability_derive`, `capability_revoke`, `panic`; 37 instruction kinds); the closed effect keyword set on function and trait method effect lists; the JSON Schema `const_value` disjunction corrected from an overlapping `oneOf` to `anyOf`.
- `spec/tir/fixtures/`: positive fixtures TIR-37 to TIR-44 (named lifetime reference, region/arena with allocator, scope/task/cancel/timeout, atomic seq/relaxed, Result propagate/convert, capability attenuation, panic site and runtime check, failure_path branch) and negative fixtures TIR-N25 to TIR-N28 (effect outside the closed set, `convert` missing `conversion_relation_id`, atomic tier outside `seq`/`relaxed`, scope missing `timeout` and `policy`); all 44 positive fixtures and 28 negative fixtures re-baselined under the 0.0.6 version tuple with `expected-tir-hashes.json`.
- `scripts/tir_ref.py`: schema 0.0.6 validation rules for the Stage B types, declarations, regions, instructions, failure_path records, runtime-check identities, conversion relations and coverage obligations, plus the extended `--self-test` (118 checks).
- TIR revision row 0.0.6, entity coverage matrix updates (TIR-05, TIR-06, TIR-07, TIR-09, TIR-10, TIR-11, TIR-14, TIR-16) and the migration record from 0.0.5 to 0.0.6 with four documented rule tightenings.

### Changed

- Release set 0.0.39: headers of the six specification documents and the release-set lines aligned; `spec/documentation-index.md` section 1.1 and section 1.2 companion-artifact rows (TIR schema version 0.0.6, 22 type kinds, 37 instruction kinds, fixtures TIR-01 to TIR-44 and TIR-N01 to TIR-N28), section 10 and revision history updated; public pages and `README.md` aligned.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.39 |
| Date | 2026-12-31 |
| Change class | PATCH (compatible, additive TIR schema extension); TIR schema MINOR additive 0.0.5 to 0.0.6 |
| Approval | maintainer |

- Release-set version: 0.0.39. Date: 2026-12-31.
- Change class: PATCH (compatible) for the specification set; the TIR schema moves MINOR 0.0.5 to 0.0.6 under THEMIS-VERSION-001 section 5 and DR-ARCH-D10, and the canonical form version moves to 0.0.6 with a full fixture hash re-baseline.
- Incompatible changes: none at the specification level. Four rule tightenings follow the grammar v1.1 closed sets: the function and trait method effect list accepts only the eleven closed effect names; a borrow region must be `static` or a declared lifetime parameter; a scope region requires `policy`, `timeout` and `cancel_token`; and the JSON Schema `const_value` uses `anyOf`. Implementation note: the tracked compiler crates and the TIR round-trip suite under `tests/tir/` still target schema 0.0.5 / release set 0.0.36 and are expected to fail until the implementation work syncs to schema 0.0.6 and grammar v1.1; fixtures were re-baselined to 0.0.6 and the compiler crates are untouched by this publication.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/tir/themis-tir-schema.md` (THEMIS-TIR-SCHEMA-001), `spec/tir/themis-tir-schema.schema.json`, `spec/tir/fixtures/`, `scripts/tir_ref.py`, `spec/documentation-index.md` (THEMIS-INDEX-001); the `Version` headers of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 are aligned to 0.0.39.

## [0.0.38] - 2026-12-31

Grammar v1.1 part 2 release. The V1 grammar artifact (THEMIS-GRAMMAR-001, version 0.0.38) publishes the syntax families fixed by DR-LDS-O14 and DR-LDS-O13 (explicit effect sets over a closed effect keyword set, the capability type, capability classes, the root-grant audit marker and capability attenuation, lexical revocation), DR-LDS-O07 (the `Result` and `Option` builtin types and the postfix `propagate` keyword), DR-LDS-O08 (the `convert_to` conversion expression) and DR-LDS-O09 (the three closed panic classes and the module boundary `termination abort` / `termination unwind` clause). The diagnostics schema and code registry companion artifact is republished at version 0.0.4 with schema_version 1.2 (MINOR additive) and 120 codes across 13 categories. No decision value or status changed: the register stays at 77 DECIDED and 1 OPEN (O-15).

### Added

- `spec/grammar/themis-grammar-v1.ebnf`: grammar v1.1 part 2 productions: closed effect keyword set and effect sets (`effects none` or `effects E, ...` over `memory_mutate`, `filesystem`, `network`, `process_control`, `clock`, `random`, `logging`, `device`, `environment`, `task_control`, `cancel`); `capability NAME CLASS?` with the closed class set `filesystem`, `network`, `process_control`, `ffi`, `device`; `grant NAME at boundary BOUNDARY audit?`; `attenuate NAME { rights }` with the closed rights set `read`, `write`, `call`, `attenuate`; the `capability NAME` type; `Result <T, E>` and `Option <T>` builtin types, the `none` atom and pattern and the predeclared constructor names `ok`, `err`, `some`; postfix `expr propagate`; `convert_to TYPE (expr)`; `panic invariant_violation|resource_exhaustion|explicit_abort expr`; the module header clause `termination abort|unwind?`. The 27 new keywords are `memory_mutate`, `filesystem`, `network`, `process_control`, `clock`, `random`, `logging`, `device`, `environment`, `task_control`, `attenuate`, `audit`, `read`, `write`, `call`, `ffi`, `propagate`, `convert_to`, `panic`, `invariant_violation`, `resource_exhaustion`, `explicit_abort`, `termination`, `abort`, `unwind`, `Result` and `Option` (111 keywords in total); the punctuation allowlist stays at 13 tokens and the 18 reserved excluded words are unchanged. No question-mark punctuation token exists and `convert` stays a reserved excluded word.
- `spec/grammar/lexer-allowlist.json`: keyword list updated to 111 entries with the updated IDENT exclusion list and notes for the effect set, capability, attenuation, error-model, panic and boundary termination forms.
- `spec/grammar/canonical-format.md`: canonical rules for every new production (module boundary termination clause, effect sets, capability declaration, type, grant and attenuation, `Result`/`Option` types and constructors, postfix `propagate`, `convert_to`, panic expression); section 3 canonical rules added and section 6 revision row.
- `spec/grammar/diagnostics.md`: 9 new syntax templates, 32 to 41 templates in total (SYN-UNKNOWN-EFFECT, SYN-DUPLICATE-EFFECT, SYN-INVALID-CAPABILITY-CLASS, SYN-MISSING-AUDIT-MARKER, SYN-INVALID-CAPABILITY-RIGHT, SYN-DUPLICATE-RIGHT, SYN-INVALID-PANIC-CLASS, SYN-PROPAGATE-MISPLACED, SYN-UNWIND-MISPLACED); the expected sets of SYN-EXPECTED-TYPE and SYN-EXPECTED-EXPR are extended and the SYN-EXPECTED-KEYWORD note names the panic classes; the envelope `schema_version` is aligned to 1.2.
- `spec/grammar/themis-grammar-v1.md`: section 4.2 construct summary for grammar v1.1 part 2; published files table updated to 41 diagnostic templates.
- `spec/grammar/conformance.md` section 6 and `spec/grammar/conformance.json` `grammar_v1_1_part2_plan`: positive, negative and round-trip fixture plan for the six new feature families; `conformance.json` `schema_version` 0.0.38.
- `spec/grammar/grammar-reference.md`: updated quick reference and diagnostic template id list for the new productions and templates.
- `spec/diagnostics/registry.json` and `spec/diagnostics/themis-diagnostics-registry.md` version 0.0.4: schema_version 1.2 (MINOR additive from 1.1) adds seven closed `category` members (`ownership`, `borrow`, `region`, `scope`, `effect`, `capability`, `error`), the category decision is recorded as option A with the option B rejection in section 1.6, and 47 codes are added: 9 syntax codes for grammar v1.1 part 2 and 38 semantic Stage B codes (ownership 5, borrow 4, region 4, scope 4, effect 3, capability 6, error 12), 120 codes in total (syntax 41, type 20, coherence 3, budget 5, monomorphization 5, tir 8, ownership 5, borrow 4, region 4, scope 4, effect 3, capability 6, error 12), sorted by code; section 3.7 maps the new syntax templates and section 3.8 maps the seven Stage B obligation groups to their conformance test IDs, codes and VGATE-03 or VGATE-04 gate.
- `spec/diagnostics/fixtures/diagnostic-1.2.json` (renamed from `diagnostic-1.1.json`): one schema 1.2 diagnostic envelope with `subject: null`, the rendered formula and a `MaybeIncorrect` remediation; `remediation-grades.json` and `runtime-check-record.json` moved to schema 1.2.

### Changed

- Release set 0.0.38: headers of the six specification documents, the five V1 grammar artifact documents and `conformance.json` aligned; `spec/documentation-index.md` section 1.1 and section 1.2 companion-artifact rows (grammar artifact version 0.0.38, diagnostics registry version 0.0.4, schema 1.2, 120 codes), section 10 and revision history updated; public pages and `README.md` aligned.
- Diagnostics schema 1.2: the `category` enumeration grows from six to 13 members; the envelope fields, `severity`, span shape, remediation grades and the rendered formula are unchanged from 1.1.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.38 |
| Date | 2026-12-31 |
| Change class | PATCH (compatible, additive grammar extension) and diagnostics schema MINOR additive 1.1 to 1.2 |
| Approval | maintainer |

- Release-set version: 0.0.38. Date: 2026-12-31.
- Change class: PATCH (compatible, additive) for the grammar and the registry; the diagnostics schema moves MINOR 1.1 to 1.2 under THEMIS-VERSION-001 section 5.1. The grammar gains new productions and 27 keywords; every previously valid program that does not use one of the new keywords as an identifier keeps its parse. The 13 punctuation tokens and 18 reserved excluded words are unchanged. The registry adds 47 codes and seven categories; no existing code, category or field was removed, renamed or changed in meaning.
- Incompatible changes: none at the specification level. Implementation note: the diagnostics schema moves from 1.1 to 1.2 and the fixture `diagnostic-1.1.json` is renamed to `diagnostic-1.2.json`. The tracked schema 1.1 emitters in `compiler/crates/diag/` and the diagnostics adapters in `compiler/crates/diag-adapt/` still emit and read schema 1.1 and reference the old fixture path; they are expected to fail until the next implementation work syncs the emitters to schema 1.2. The tracked grammar conformance fixtures and the Stage A lexer/parser still target the earlier grammar; fixtures that use the new keywords as identifiers, an effect name outside the closed effect keyword set such as `effects io`, or another new form are expected to be updated with the compiler work that follows this publication.
- Deprecated or removed elements: none; the fixture rename `diagnostic-1.1.json` to `diagnostic-1.2.json` keeps the same document with `schema_version` 1.2.
- Affected specification documents: `spec/grammar/themis-grammar-v1.md` (THEMIS-GRAMMAR-001), `spec/grammar/themis-grammar-v1.ebnf`, `spec/grammar/lexer-allowlist.json`, `spec/grammar/canonical-format.md` (THEMIS-GRAMMAR-CANON-001), `spec/grammar/diagnostics.md` (THEMIS-GRAMMAR-DIAG-001), `spec/grammar/conformance.md` (THEMIS-GRAMMAR-CONF-001), `spec/grammar/conformance.json`, `spec/grammar/grammar-reference.md` (THEMIS-GRAMMAR-REF-001), `spec/diagnostics/themis-diagnostics-registry.md` (THEMIS-DIAG-REG-001), `spec/diagnostics/registry.json`, `spec/diagnostics/fixtures/diagnostic-1.2.json`, `spec/documentation-index.md` (THEMIS-INDEX-001); the `Version` headers of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 are aligned to 0.0.38.

## [0.0.37] - 2026-12-31

Grammar v1.1 part 1 release. The V1 grammar artifact (THEMIS-GRAMMAR-001, version 0.0.37) publishes the syntax families fixed by DR-LDS-O05 (named lifetime/region parameters, named lifetime references and restricted elision), DR-LDS-O06 (lexical region and arena blocks with an explicit allocator argument), DR-LDS-O10 (the structured scope with failure policy, timeout, cancel token, child task and join marker) and DR-LDS-D04 (two-tier atomic operations), plus the module-level `low_level` marker of THEMIS-LANG-LDS-001 section 6.3. The diagnostics schema and code registry companion artifact is republished at version 0.0.3 with 73 codes (schema_version 1.1 unchanged). No decision value or status changed: the register stays at 77 DECIDED and 1 OPEN (O-15).

### Added

- `spec/grammar/themis-grammar-v1.ebnf`: grammar v1.1 part 1 productions: lifetime/region parameter list `[region r, region s]` on fn, record, enum, trait, trait signature and impl declarations and `borrow r T` / `borrow r mut T` / `borrow static T` references; `arena r alloc a do ... end`; `alloc a T`; keyword-form scope `scope NAME fail_fast|collect_all timeout N milliseconds|seconds cancel TOKEN do ... task NAME do ... end ... join ... end`; `checkpoint TOKEN`; the `region` and `cancel` parameter modifiers and the `cancel` effect value; two-tier atomic operations `atomic seq|relaxed load place`, `atomic tier store place = atom` and `atomic tier cas place atom atom`; module-level `low_level do ... end`. The 13 new keywords are `low_level`, `arena`, `task`, `join`, `cancel`, `checkpoint`, `timeout`, `milliseconds`, `seconds`, `fail_fast`, `collect_all`, `static` and `Region` (84 keywords in total); the punctuation allowlist stays at 13 tokens and the 18 reserved excluded words are unchanged.
- `spec/grammar/lexer-allowlist.json`: keyword list updated to 84 entries with the updated IDENT exclusion list and notes for the lifetime/region, allocator, scope, atomic and low-level forms.
- `spec/grammar/canonical-format.md`: canonical rules for every new production (lifetime and region parameter order, named lifetime references, region and arena blocks, alloc expression, scope header clause order, task block, join marker, checkpoint, parameter modifiers, two-tier atomic forms, low-level block); the atomic operations bullet replaces the former `load`/`store`/`cas` forms; section 3 canonical rules added and section 6 revision row.
- `spec/grammar/diagnostics.md`: 13 new syntax templates, 19 to 32 templates in total (SYN-MISSING-LIFETIME-PARAM, SYN-AMBIGUOUS-LIFETIME, SYN-LIFETIME-UNDECLARED, SYN-MISSING-ALLOCATOR, SYN-REGION-HANDLE-OUT-OF-SCOPE, SYN-MISSING-SCOPE-POLICY, SYN-MISSING-SCOPE-TIMEOUT, SYN-SCOPE-TIMEOUT-INVALID, SYN-MISSING-SCOPE-JOIN, SYN-TASK-OUTSIDE-SCOPE, SYN-CHILD-HANDLE-ESCAPE, SYN-LOW-LEVEL-MISPLACED, SYN-CANCEL-TOKEN-UNDECLARED); the expected sets of SYN-EXPECTED-TYPE and SYN-EXPECTED-EXPR are extended for the new type and expression forms.
- `spec/grammar/themis-grammar-v1.md`: section 4.1 construct summary for grammar v1.1 part 1; published files table updated to 32 diagnostic templates.
- `spec/grammar/conformance.md` section 5 and `spec/grammar/conformance.json` `grammar_v1_1_part1_plan`: positive, negative and round-trip fixture plan for the five new feature families; `conformance.json` `schema_version` 0.0.37.
- `spec/grammar/grammar-reference.md`: updated quick reference and diagnostic template id list for the new productions and templates.
- `spec/diagnostics/registry.json` and `spec/diagnostics/themis-diagnostics-registry.md` version 0.0.3: 13 new syntax codes, 73 codes in total (syntax 32, type 20, coherence 3, budget 5, monomorphization 5, tir 8), sorted by code, with the section 3.7 conformance-ID map for the grammar v1.1 part 1 codes; schema_version stays 1.1.

### Changed

- Release set 0.0.37: headers of the six specification documents, the five V1 grammar artifact documents and `conformance.json` aligned; `spec/documentation-index.md` section 1.1 and section 1.2 companion-artifact rows (grammar artifact version 0.0.37, diagnostics registry version 0.0.3), section 10 and revision history updated; public pages and `README.md` aligned.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.37 |
| Date | 2026-12-31 |
| Change class | PATCH (compatible, additive grammar extension) |
| Approval | maintainer |

- Release-set version: 0.0.37. Date: 2026-12-31.
- Change class: PATCH (compatible, additive). The grammar gains new productions and 13 keywords; every previously valid program that does not use one of the new keywords as an identifier keeps its parse. The 13 punctuation tokens and 18 reserved excluded words are unchanged. The diagnostics registry adds 13 syntax codes; schema_version 1.1 is unchanged and no existing code changed.
- Incompatible changes: none at the specification level. Implementation note: the tracked grammar conformance fixtures and the Stage A lexer/parser still target the 0.0.36 grammar; fixtures that use `arena` or the former `load`/`store`/`cas` forms as identifiers or operations are expected to be updated with the compiler work that follows this publication.
- Deprecated or removed elements: the former atomic operation forms `load tier place`, `store tier place expr` and `cas tier place expr expr` are replaced by the `atomic` keyword prefix forms; no code in the diagnostics registry was removed or renamed.
- Affected specification documents: `spec/grammar/themis-grammar-v1.md` (THEMIS-GRAMMAR-001), `spec/grammar/themis-grammar-v1.ebnf`, `spec/grammar/lexer-allowlist.json`, `spec/grammar/canonical-format.md` (THEMIS-GRAMMAR-CANON-001), `spec/grammar/diagnostics.md` (THEMIS-GRAMMAR-DIAG-001), `spec/grammar/conformance.md` (THEMIS-GRAMMAR-CONF-001), `spec/grammar/conformance.json`, `spec/grammar/grammar-reference.md` (THEMIS-GRAMMAR-REF-001), `spec/diagnostics/themis-diagnostics-registry.md` (THEMIS-DIAG-REG-001), `spec/diagnostics/registry.json`, `spec/documentation-index.md` (THEMIS-INDEX-001); the `Version` headers of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 are aligned to 0.0.37.

## [0.0.36] - 2026-12-30

Documentation consistency release. The remaining `OPEN` wording for decisions that are DECIDED is replaced by the decision record and the artifact publication status across the Architecture Specification, the Versioning Policy, the Documentation Index, the Language Design Specification, the build plan, the open-decisions plan, the repository organization document and the TIR schema design draft; the decision-gate counts and the open-decisions register are refreshed for D-29 and D-30. No decision value or status changed: the register stays at 77 DECIDED and 1 OPEN (O-15).

### Changed

- `spec/architecture/themis-architecture-spec.md` §18: the package manifest and lock record schema now reads decided by D-09 (record DR-ARCH-D09) with the artifact not yet published (WP-20); §24 and §25 record the change.
- `spec/compatibility/versioning-policy.md` §4 and §10: the TIR schema publication and bump procedure (D-10, published under `spec/tir/`), the ABI profile (D-11, not yet published, WP-11), the package manifest and lock record schema (D-09, not yet published, WP-20), the toolchain pins (D-11), the V1 standard-library scope (D-13) and the VM bytecode format (D-02 and D-29, published as THEMIS-BYTECODE-001) replace the OPEN wording.
- `spec/documentation-index.md` §1.1, §3.2 X-03, §5.2 and §7: the manifest and lock record schema (D-09), the TIR schema row and the publication procedure (D-10), the TIR canonical serialization and hash algorithm (D-01) and the architecture decision list replace the OPEN wording; §10 and revision history updated.
- `spec/language/themis-language-design-spec.md` §0.1, §6.2 and §16: the V1 supported subset (O-14, record DR-LDS-O14), the compiler preservation mechanism and TCB composition (D-05 and D-06, records DR-ARCH-D05 and DR-ASR-D06) and the compiler host, bootstrap and LLVM pinning (D-11, record DR-ARCH-D11) replace the OPEN wording; O-15 remains OPEN.
- `docs/plan/build-plan.md` at version 0.0.5: the companion normative artifacts table replaces the OPEN wording and updates the TIR schema row to the published `spec/tir/` artifact (THEMIS-TIR-SCHEMA-001, schema version 0.0.5, WP-05 complete); the Decision gates introduction counts 46 rows (L-05, O-01 to O-15, D-01 to D-30) against the authoritative Index §3 register (45 DECIDED, 1 OPEN: O-15); the D-29 row (WP-12, GATE-05) and the D-30 row (WP-07 Stage B and WP-19 Stage F, GATE-04 and GATE-08) are added.
- `docs/plan/open-decisions.md` at version 0.0.4: notes that the authoritative decision register is [THEMIS-INDEX-001 §3]; counts 46 rows; adds the D-29 and D-30 rows, the D-29 to D-30 summary row and the corrected total row (78 rows, 77 DECIDED, 1 OPEN).
- `docs/repo-organization.md` at version 0.0.9: the six companion artifact rows in §4 replace the OPEN wording with the decision records and publication status; `docs-check` is recorded as a required status check on `main` (§8, REPO-Q-04).
- `docs/design/tir-schema-draft.md`: the draft header and the status paragraphs record that D-01 and D-10 are DECIDED and the artifact is published under `spec/tir/` (THEMIS-TIR-SCHEMA-001).
- Release set 0.0.36: headers of the six specification documents, the five V1 grammar artifact documents and `conformance.json` aligned; public pages, `README.md` and `spec/documentation-index.md` §1 aligned.

## [0.0.35] - 2026-12-30

Diagnostics schema and registry release. The diagnostics schema and code registry companion artifact (THEMIS-DIAG-REG-001, version 0.0.2) publishes diagnostics schema_version 1.1 (MINOR additive from 1.0), registry_version 0.0.2 with 60 codes across six categories (eight `tir` codes added), the runtime-check diagnostic record shape, the golden snapshot scheme and the lossless LSP 3.17 and SARIF 2.1.0 adapter mapping. No decision changed.

### Added

- `spec/diagnostics/fixtures/diagnostic-1.1.json`: one schema 1.1 diagnostic envelope with `subject: null`, the rendered formula and a `MaybeIncorrect` remediation.
- `spec/diagnostics/fixtures/remediation-grades.json`: one remediation object per applicability grade (four examples).
- `spec/diagnostics/fixtures/runtime-check-record.json`: one `runtime_check` record with the eight THEMIS-ASSURANCE-SPEC-001 §14 items and an embedded schema 1.1 diagnostic.
- `spec/diagnostics/themis-diagnostics-registry.md` §5: runtime-check diagnostic record shape with closed `check_kind`, `inputs[].role` and `failure_behavior` enumerations and exactly one of `mandatory` and `policy_selected` true.
- `spec/diagnostics/themis-diagnostics-registry.md` §6: golden snapshot scheme `tests/diagnostics/snapshots/<category>/<code>.json` and the lossless LSP 3.17 and SARIF 2.1.0 projection and round-trip rules.

### Changed

- Diagnostics schema 1.1: mandatory `subject` key of type string or null, `category` gains `tir`, and one rendered formula `line <start_line>:<start_col>: <code>: expected ..., found <actual>` for every emitter.
- Registry version 0.0.2: 60 codes (syntax 19, type 20, coherence 3, budget 5, monomorphization 5, tir 8) with the eight TIR codes TIR-18, TIR-19, TIR-20, TIR-21, TIR-22, TIR-23, TIR-CBOR-01 and TIR-HASH-01, sorted by code in `registry.json`.
- `spec/grammar/diagnostics.md` §1 aligned to schema 1.1 (subject field and rendered formula).
- Release set 0.0.35: headers of the six specification documents, the five V1 grammar artifact documents and `conformance.json` aligned; `spec/documentation-index.md` §1, §1.1, §10 and revision history updated; `spec/compatibility/versioning-policy.md` §4 records the diagnostics artifact; public pages and README aligned.

## [0.0.34] - 2026-12-30

Documentation wiring release. The published VM bytecode format companion artifact (THEMIS-BYTECODE-001, version 0.0.1, `spec/bytecode/`, parts 1 and 2, fixed by D-02 and recorded in DR-ARCH-D02) is wired into the build plan, the Architecture Specification §8.2 link, the Documentation Index inventory and the site navigation. No decision changed.

### Added

- `docs/plan/build-plan.md`: the companion normative artifacts table gains the Themis VM bytecode format row (required by D-02, record DR-ARCH-D02; location `spec/bytecode/`; published v0.0.1; work package WP-12).
- `spec/documentation-index.md` §1.1 and §1.2: the VM bytecode format companion artifact rows (Document ID THEMIS-BYTECODE-001, version 0.0.1, format version 0.0.1, schema version 0.0.1; records DR-ARCH-D02 and DR-ARCH-D29).
- `mkdocs.yml`: the VM Bytecode Format navigation entry under Specification, after TIR Schema.
- `README.md`: the VM bytecode format companion artifact row in the artifact table and the `spec/bytecode/` entry in the repository layout.

### Changed

- `docs/plan/build-plan.md`: WP-12 deliverables name the published artifact THEMIS-BYTECODE-001, the decoder and the load-time validator, the interpreter as execution tier 0 of the dynamic tier L4 and bytecode as the carrier of hot-load, hot-reload and hot-swap (D-29, D-02); plan revision 0.0.4; the specification-set version reference in Purpose and status aligned to 0.0.34.
- `spec/architecture/themis-architecture-spec.md`: §8.2 links the normative companion artifact THEMIS-BYTECODE-001 under `spec/bytecode/` (version 0.0.1) for the VM bytecode format fixed by D-02; §24 and §25 record the change.
- `spec/compatibility/versioning-policy.md`: §4 records the published bytecode artifact and its version in place of the format marked OPEN; §0 and §4 record the grammar artifact version 0.0.34; a 0.0.34 revision row is added.
- `spec/grammar/` at version 0.0.34: the five grammar artifact headers aligned to the 0.0.34 release set and `conformance.json` carries `schema_version` 0.0.34 with the suite definitions unchanged.
- `spec/language/themis-language-design-spec.md`, `spec/assurance/themis-assurance-spec.md`, `spec/translation/themis-translation-spec.md` and `spec/documentation-index.md`: version headers aligned to 0.0.34; revision rows and the §10 change record added where the document carries them.
- `docs/landing.md`, `docs/technical-roadmap.md`, `docs/feature-roadmap.md` and `README.md` aligned to release set 0.0.34.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.34 |
| Date | 2026-12-30 |
| Change class | PATCH (compatible, documentation wiring) |
| Approval | maintainer |

- Release-set version: 0.0.34. Date: 2026-12-30.
- Change class: PATCH (compatible). The change wires an already published companion artifact into the plan, the index and the navigation; no specification rule, decision value or decision status changed.
- Incompatible changes: none. D-02, D-13, D-11, D-04, D-29 and D-30 keep their value and status; no grammar production, terminal, keyword, punctuation allowlist, typing rule, canonical rule, diagnostic template or conformance suite changed; the TIR schema and canonical form versions remain 0.0.5; the bytecode format version remains 0.0.1.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/architecture/themis-architecture-spec.md` (THEMIS-ARCH-LANG-001), `spec/grammar/themis-grammar-v1.md` (THEMIS-GRAMMAR-001), `spec/grammar/canonical-format.md` (THEMIS-GRAMMAR-CANON-001), `spec/grammar/conformance.md` (THEMIS-GRAMMAR-CONF-001), `spec/grammar/conformance.json`, `spec/grammar/diagnostics.md` (THEMIS-GRAMMAR-DIAG-001), `spec/grammar/grammar-reference.md` (THEMIS-GRAMMAR-REF-001), `spec/language/themis-language-design-spec.md` (THEMIS-LANG-LDS-001), `spec/documentation-index.md` (THEMIS-INDEX-001), `spec/compatibility/versioning-policy.md` (THEMIS-VERSION-001); the `Version` headers of THEMIS-ASSURANCE-SPEC-001 and THEMIS-TRANSLATION-SPEC-001 are aligned to 0.0.34.

## [0.0.33] - 2026-12-30

Decision closure release. D-30 (record DR-ARCH-D30) fixes the lifetime rule of a module generation's arena: the arena has the lifetime of its generation, the reachability registry of D-13 is the only release gate, a swap that would change the lifetime of an existing value across a generation boundary is rejected fail-closed, and runtime ownership or lifetime promotion is prohibited. Reference counting and shared ownership are not part of V1. D-02, D-13, D-11 and D-04 keep their status and value; no language rule, grammar production, TIR schema version, canonical rule, diagnostic template or conformance suite changed.

### Added

- `docs/decisions/DR-ARCH-D30.md`: decision record D-30 with the four decision clauses, alternatives A1 to A4, test corpus (`LOAD-02`, `LOAD-03`, `LOAD-04`, `VER-LIFE-01`, `VER-OWN-01`, `VER-CELL-01`), `not_applicable` agent task benchmark with reason, implementation cost, correctness and safety analysis, evidence link, blocked acceptance criteria and owner approval.
- `docs/decisions/README.md`: D-30 registry row (GATE-A, `maintainer`).

### Changed

- `spec/architecture/themis-architecture-spec.md`: §9 binds arena lifetime to the module generation, keeps lexical region and arena blocks under THEMIS-LANG-LDS-001 §6.4, makes the reachability registry of D-13 the only release gate, prohibits static escape analysis alone as the release reason and prohibits runtime ownership or lifetime promotion and reference counting or shared ownership in V1; §11.3 states the same release gate and fail-closed swap rule for a generation arena; §24 and §25 record the closure; version header aligned to 0.0.33.
- `spec/documentation-index.md`: §3 adds the D-30 DECIDED row (owner THEMIS-ARCH-LANG-001, reference record DR-ARCH-D30), §7 and §10 record the closure, §11 adds the 0.0.33 row; version header, release-set line and §1 inventory aligned to 0.0.33. The register now counts 77 DECIDED and 1 OPEN rows (O-15).
- `spec/grammar/` at version 0.0.33: the five grammar artifact headers aligned to the 0.0.33 release set and `conformance.json` carries `schema_version` 0.0.33 with the suite definitions unchanged.
- `spec/compatibility/versioning-policy.md` §0 and §4 record the grammar artifact version 0.0.33 and a 0.0.33 revision row; `spec/language/themis-language-design-spec.md` §3.4 aligns the grammar artifact version reference and adds a 0.0.33 revision row; `spec/translation/themis-translation-spec.md` adds a 0.0.33 revision row; the `Version` headers of THEMIS-ASSURANCE-SPEC-001 and THEMIS-TRANSLATION-SPEC-001 are aligned to 0.0.33.
- `docs/landing.md`, `docs/technical-roadmap.md` and `docs/feature-roadmap.md` aligned to release set 0.0.33 (decision register count updated to 77 DECIDED and 1 OPEN); `README.md` specification-set versions aligned to 0.0.33.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.33 |
| Date | 2026-12-30 |
| Change class | PATCH (compatible, decision closure and profile alignment) |
| Approval | maintainer |

- Release-set version: 0.0.33. Date: 2026-12-30.
- Change class: PATCH (compatible). D-30 states the lifetime rule of a generation arena and records it as DECIDED; no public surface is removed or altered incompatibly; D-02, D-13, D-11 and D-04 keep their status and value and the memory model is unchanged.
- Incompatible changes: none. No earlier decision value or status changed; no grammar production, terminal, keyword, punctuation allowlist, typing rule, canonical rule, diagnostic template or conformance suite changed; the TIR schema and canonical form versions remain 0.0.5.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/architecture/themis-architecture-spec.md` (THEMIS-ARCH-LANG-001), `spec/grammar/themis-grammar-v1.md` (THEMIS-GRAMMAR-001), `spec/grammar/canonical-format.md` (THEMIS-GRAMMAR-CANON-001), `spec/grammar/conformance.md` (THEMIS-GRAMMAR-CONF-001), `spec/grammar/conformance.json`, `spec/grammar/diagnostics.md` (THEMIS-GRAMMAR-DIAG-001), `spec/grammar/grammar-reference.md` (THEMIS-GRAMMAR-REF-001), `spec/language/themis-language-design-spec.md` (THEMIS-LANG-LDS-001), `spec/documentation-index.md` (THEMIS-INDEX-001), `spec/compatibility/versioning-policy.md` (THEMIS-VERSION-001); the `Version` headers of THEMIS-ASSURANCE-SPEC-001 and THEMIS-TRANSLATION-SPEC-001 are aligned to 0.0.33.

## [0.0.32] - 2026-12-30

Decision closure release. D-29 (record DR-ARCH-D29) fixes the two-tier execution model of the V1 profile at the change-frequency boundary: AOT native (LLVM) for L0–L3 and performance-critical code, validated bytecode on the verified VM whose interpreter is tier 0 for the dynamic tier L4 (hot-load, hot-reload and hot-swap), with the D-13 two-generation contract and memory model unchanged and no JIT, deoptimization or in-place swap in V1. No earlier decision is reopened and no language rule, grammar production, TIR schema version, canonical rule, diagnostic template or conformance suite changed.

### Added

- `docs/decisions/DR-ARCH-D29.md`: decision record D-29 with the five decision points, alternatives A1 to A3, test corpus (`VM-DEC-01`, `VM-DEC-02`, `VM-VAL-01`, `VM-VAL-02`, `VM-SEC-01`, `VM-DBG-01`, `VM-GEN-01`, `VM-OBJ-01`, `VM-FUZZ-01`, `VM-DIFF-01`), `not_applicable` agent task benchmark with reason, implementation cost, correctness and safety analysis, evidence link, blocked acceptance criteria and owner approval.
- `docs/decisions/README.md`: D-29 registry row (GATE-A, `maintainer`).

### Changed

- `spec/architecture/themis-architecture-spec.md`: §8.1 and §8.2 state the two-tier execution model at the change-frequency boundary L0–L4, bytecode as the carrier of hot-load, hot-reload and hot-swap for L4 and the verified VM interpreter as tier 0, with the hot-swap contract of D-13 unchanged; §8.3 keeps JIT "MAY be added after verification" and out of V1; §18 states the Execution line as the two modes at the L0–L4 tiers; §19 lets the WP-12 bytecode container, validator and interpreter proceed before or in parallel with WP-11 without changing the Stage C gate; §24 and §25 record the closure; version header aligned to 0.0.32.
- `spec/documentation-index.md`: §3 adds the D-29 DECIDED row (owner THEMIS-ARCH-LANG-001, reference record DR-ARCH-D29), §7 and §10 record the closure, §11 adds the 0.0.32 row; version header, release-set line and §1 inventory aligned to 0.0.32. The register now counts 76 DECIDED and 1 OPEN rows (O-15).
- `docs/plan/build-plan.md`: the V1 target Execution row states the two execution modes at the L0–L4 change-frequency tiers of D-29; WP-12 names the interpreter as tier 0 and bytecode as the carrier of L4 hot-load, hot-reload and hot-swap and may proceed before or in parallel with WP-11 without changing its dependencies or GATE-05; revision history adds 0.0.3; header aligned to 0.0.3.
- `docs/feature-roadmap.md`: the Native execution and verified VM row states the two-tier model and cites DR-ARCH-D29; release set aligned to 0.0.32.
- `spec/grammar/` at version 0.0.32: the five grammar artifact headers aligned to the 0.0.32 release set and `conformance.json` carries `schema_version` 0.0.32 with the suite definitions unchanged.
- `spec/compatibility/versioning-policy.md` §0 and §4 record the grammar artifact version 0.0.32 and a 0.0.32 revision row; `spec/language/themis-language-design-spec.md` §3.4 aligns the grammar artifact version reference and adds a 0.0.32 revision row; `spec/translation/themis-translation-spec.md` adds a 0.0.32 revision row; the `Version` headers of THEMIS-ASSURANCE-SPEC-001 and THEMIS-TRANSLATION-SPEC-001 are aligned to 0.0.32.
- `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md` aligned to release set 0.0.32 (decision register count updated to 76 DECIDED and 1 OPEN); `README.md` specification-set versions aligned to 0.0.32.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.32 |
| Date | 2026-12-30 |
| Change class | PATCH (compatible, decision closure and profile alignment) |
| Approval | maintainer |

- Release-set version: 0.0.32. Date: 2026-12-30.
- Change class: PATCH (compatible). D-29 adds the execution tiering of the V1 profile and records it as DECIDED; no public surface is removed or altered incompatibly; D-02, D-13 and D-11 keep their status and value and the memory model is unchanged.
- Incompatible changes: none. No earlier decision value or status changed; no grammar production, terminal, keyword, punctuation allowlist, typing rule, canonical rule, diagnostic template or conformance suite changed; the TIR schema and canonical form versions remain 0.0.5.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/architecture/themis-architecture-spec.md` (THEMIS-ARCH-LANG-001), `spec/grammar/themis-grammar-v1.md` (THEMIS-GRAMMAR-001), `spec/grammar/canonical-format.md` (THEMIS-GRAMMAR-CANON-001), `spec/grammar/conformance.md` (THEMIS-GRAMMAR-CONF-001), `spec/grammar/conformance.json`, `spec/grammar/diagnostics.md` (THEMIS-GRAMMAR-DIAG-001), `spec/grammar/grammar-reference.md` (THEMIS-GRAMMAR-REF-001), `spec/language/themis-language-design-spec.md` (THEMIS-LANG-LDS-001), `spec/documentation-index.md` (THEMIS-INDEX-001), `spec/compatibility/versioning-policy.md` (THEMIS-VERSION-001); the `Version` headers of THEMIS-ASSURANCE-SPEC-001 and THEMIS-TRANSLATION-SPEC-001 are aligned to 0.0.32.
- Conformance test IDs and acceptance criteria: `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` pass; D-29 cites `VM-DEC-01`, `VM-DEC-02`, `VM-VAL-01`, `VM-VAL-02`, `VM-SEC-01`, `VM-DBG-01`, `VM-GEN-01`, `VM-OBJ-01`, `VM-FUZZ-01` and `VM-DIFF-01`.
- Decisions touched: D-29 added to the decision register as DECIDED (record DR-ARCH-D29); D-02, D-13 and D-11 unchanged.
- Approval: approver role `maintainer`.

## [0.0.31] - 2026-12-30

Documentation closure release. The Architecture Specification §23.1 now records OD-03, OD-05, OD-09, OD-10 and OD-11 as DECIDED by the records that already carried those decisions, removing the drift against the decision register of the Documentation Index. No decision value, normative clause, grammar production, TIR schema version, canonical rule, diagnostic template or conformance suite changed.

### Changed

- `spec/architecture/themis-architecture-spec.md`: §10 and §19 record the V1 memory model, atomic ordering set and verified concurrency subset as DECIDED by D-04 (record DR-LDS-D04) and the V1 supported subset as DECIDED by O-14 (record DR-LDS-O14); §23.1 records OD-03 as DECIDED by D-04 (record DR-LDS-D04), OD-05 by O-14 (record DR-LDS-O14), OD-09 by D-11 (record DR-ARCH-D11), OD-10 by O-13 (record DR-LDS-O13) and OD-11 by D-12 (record DR-LDS-D12); §23.2 A-01 states the host fixed by D-11 (Rust, memory-safe, non-self-hosted in V1); §24 and §25 record the closure; version header aligned to 0.0.31.
- `spec/documentation-index.md`: §10 and §11 record the closure; version header, release-set line and §1 inventory aligned to 0.0.31. The decision register is unchanged: 75 DECIDED and 1 OPEN rows (O-15).
- `spec/grammar/` at version 0.0.31: the five grammar artifact headers aligned to the 0.0.31 release set and `conformance.json` carries `schema_version` 0.0.31 with the suite definitions unchanged.
- `spec/compatibility/versioning-policy.md` §0 and §4 record the grammar artifact version 0.0.31 and a 0.0.31 revision row; `spec/language/themis-language-design-spec.md` §3.4 aligns the grammar artifact version reference; the `Version` headers of THEMIS-ASSURANCE-SPEC-001 and THEMIS-TRANSLATION-SPEC-001 are aligned to 0.0.31.
- `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md` aligned to release set 0.0.31; `README.md` specification-set versions aligned to 0.0.31.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.31 |
| Date | 2026-12-30 |
| Change class | PATCH (compatible, status alignment) |
| Approval | maintainer |

- Release-set version: 0.0.31. Date: 2026-12-30.
- Change class: PATCH (compatible). Editorial alignment of five open-decision rows of the Architecture Specification to the DECIDED status already recorded in the decision register and in the decision records; no public surface is added, removed or altered.
- Incompatible changes: none. No decision value or decision status changed; the decision register remains 75 DECIDED and 1 OPEN rows; no grammar production, terminal, keyword, punctuation allowlist, typing rule, canonical rule, diagnostic template or conformance suite changed; the TIR schema and canonical form versions remain 0.0.5.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/architecture/themis-architecture-spec.md` (THEMIS-ARCH-LANG-001), `spec/grammar/themis-grammar-v1.md` (THEMIS-GRAMMAR-001), `spec/grammar/canonical-format.md` (THEMIS-GRAMMAR-CANON-001), `spec/grammar/conformance.md` (THEMIS-GRAMMAR-CONF-001), `spec/grammar/conformance.json`, `spec/grammar/diagnostics.md` (THEMIS-GRAMMAR-DIAG-001), `spec/grammar/grammar-reference.md` (THEMIS-GRAMMAR-REF-001), `spec/language/themis-language-design-spec.md` (THEMIS-LANG-LDS-001), `spec/documentation-index.md` (THEMIS-INDEX-001) and `spec/compatibility/versioning-policy.md` (THEMIS-VERSION-001); the `Version` headers of THEMIS-ASSURANCE-SPEC-001 and THEMIS-TRANSLATION-SPEC-001 are aligned to 0.0.31.
- Conformance test IDs and acceptance criteria: `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` pass; the Architecture Specification §23.1 rows now name the record that closes each of OD-03, OD-05, OD-09, OD-10 and OD-11.
- Decisions touched: no row opened, closed or changed in the decision register; the Architecture Specification §23.1 rows aligned to the existing DECIDED rows D-04, O-14, D-11, O-13 and D-12.
- Approval: approver role `maintainer`.

## [0.0.30] - 2026-12-30

TIR companion artifact release. `spec/tir/` moves to schema version 0.0.5 and canonical form version 0.0.5, aligning the `switch` rules with the type checker record-match semantics: an irrefutable record arm may be followed by other arms (unreachable but well-formed), the rule that an irrefutable record arm must be the only arm is removed, two catch-all `wildcard`/`ident` arms in one `switch` are rejected, and a switch is exhaustive when every enum variant or both `bool` values are covered or a catch-all arm is present. Every positive fixture digest is re-baselined under the 0.0.5 version tuple. No grammar production, terminal, keyword, punctuation token, canonical rule, diagnostic template, conformance suite, decision row or language rule changed.

### Added

- `spec/tir/themis-tir-schema.md` (THEMIS-TIR-SCHEMA-001, schema version 0.0.5, canonical form version 0.0.5): irrefutable arm definition (`wildcard`, `ident`, or a `record` arm whose every sub-pattern is irrefutable); an irrefutable record arm MAY be followed by other arms (unreachable but well-formed); at most one catch-all `wildcard`/`ident` arm and at most one irrefutable record arm per `switch`; exhaustive match definition covering enum variants, `bool` values and catch-all arms; the `default` presence rule unchanged.
- Golden fixture `spec/tir/fixtures/TIR-36.json` (irrefutable record pattern arm `card { num: k, tag: _ }` followed by an unreachable `wildcard` arm).

### Changed

- `spec/tir/themis-tir-schema.schema.json` updated (JSON Schema draft 2020-12, `$id` `urn:themis:tir-schema:0.0.5`): record pattern arm and match terminator descriptions carry the new switch rule.
- `scripts/tir_ref.py`: schema version 0.0.5 switch validation (irrefutable record arm may have following arms; two catch-all `wildcard`/`ident` arms rejected; at most one irrefutable record arm); `--self-test` extended (101 checks).
- All positive fixtures `TIR-01.json` to `TIR-35.json` and negative fixtures `TIR-N01.json` to `TIR-N19.json` and `TIR-N21.json` to `TIR-N24.json` re-baselined for the 0.0.5 version tuple; `TIR-N20.json` changed to the two catch-all `wildcard`/`ident` arms negative fixture; `TIR-36.json` added; `expected-tir-hashes.json` recomputed for 36 positive fixtures and 24 negative fixtures.
- `spec/documentation-index.md`: §1.1 TIR row and §1.2 entry updated to schema version 0.0.5, canonical form version 0.0.5, fixtures TIR-01 to TIR-36 and TIR-N01 to TIR-N24; §10 and §11 record the change; version header, release-set line and §1 inventory aligned to 0.0.30.
- `spec/grammar/` at version 0.0.30: the five grammar artifact headers aligned to the 0.0.30 release set and `conformance.json` carries `schema_version` 0.0.30 with the suite definitions unchanged.
- `spec/architecture/themis-architecture-spec.md` §7.1 records the TIR companion artifact publication at schema version 0.0.5 and canonical form version 0.0.5; `spec/language/themis-language-design-spec.md` §3.4 aligns the grammar artifact version reference and records the TIR companion artifact; `spec/compatibility/versioning-policy.md` §0 and §4 record the grammar artifact version 0.0.30 and the TIR companion artifact.
- `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md` aligned to release set 0.0.30; `README.md` specification-set versions aligned to 0.0.30. The decision register is unchanged: 75 DECIDED and 1 OPEN rows.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.30 |
| Date | 2026-12-30 |
| Change class | PATCH (compatible, additive companion artifact) |
| Approval | maintainer |

- Release-set version: 0.0.30. Date: 2026-12-30.
- Change class: PATCH (compatible). The TIR schema companion artifact publishes schema version 0.0.5 as a MINOR bump under DR-ARCH-D10; the canonical form version moves to 0.0.5 in the same release and all fixture digests are re-baselined. A document declaring schema or canonical form version 0.0.4, 0.0.3, 0.0.2 or 0.0.1 is rejected (TIR-21).
- Incompatible changes: none. No grammar production, terminal, keyword, punctuation allowlist, typing rule of the language, canonical ANS rule, diagnostic template, conformance suite, decision value or decision status changed; the decision register remains 75 DECIDED and 1 OPEN rows.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/tir/themis-tir-schema.md` (THEMIS-TIR-SCHEMA-001, version 0.0.5), `spec/tir/themis-tir-schema.schema.json`, `spec/tir/fixtures/`, `scripts/tir_ref.py`, `spec/grammar/themis-grammar-v1.md` (THEMIS-GRAMMAR-001), `spec/grammar/canonical-format.md` (THEMIS-GRAMMAR-CANON-001), `spec/grammar/conformance.md` (THEMIS-GRAMMAR-CONF-001), `spec/grammar/conformance.json`, `spec/grammar/diagnostics.md` (THEMIS-GRAMMAR-DIAG-001), `spec/grammar/grammar-reference.md` (THEMIS-GRAMMAR-REF-001), `spec/architecture/themis-architecture-spec.md` (THEMIS-ARCH-LANG-001), `spec/language/themis-language-design-spec.md` (THEMIS-LANG-LDS-001), `spec/documentation-index.md` (THEMIS-INDEX-001) and `spec/compatibility/versioning-policy.md` (THEMIS-VERSION-001). The `Version` headers of THEMIS-ASSURANCE-SPEC-001 and THEMIS-TRANSLATION-SPEC-001 are aligned to 0.0.30.
- Conformance test IDs and acceptance criteria: the TIR fixture set exercises `TIR-HASH-01`, `TIR-HASH-02`, `TIR-CBOR-01`, `TIR-JCS-01`, `TIR-SCHEMA-01`, `TIR-SCHEMA-02`, `TIR-18` to `TIR-21`, `TIR-23`, `LOAD-01`, `BUDGET-META-01`, `MONO-CAP-META-01` and the V1 subset IDs `SUB-KW-01`, `SUB-OWN-01`, `SUB-REG-01`, `SUB-LIN-01`, `SUB-SCOPE-01`, `SUB-ATOM-01`, `SUB-EFF-01`, `SUB-CAP-01`, `SUB-GEN-01`, `SUB-CONST-01`, `SUB-MOD-01` and `SUB-EXCL-01`; `python3 scripts/tir_ref.py verify-dir spec/tir/fixtures` and `python3 scripts/check-docs.py` pass.
- Decisions touched: none; no row opened, closed or changed.
- Approval: approver role `maintainer`.

## [0.0.29] - 2026-12-30

TIR companion artifact release. `spec/tir/` moves to schema version 0.0.4 and canonical form version 0.0.4, closing the three remaining information losses of the ANS to TIR to ANS round trip over the V1 closed subset: trait method parameter names, impl method generic parameters and parameter modifiers. Every positive fixture digest is re-baselined under the 0.0.4 version tuple. No grammar production, terminal, keyword, punctuation token, canonical rule, diagnostic template, conformance suite, decision row or language rule changed.

### Added

- `spec/tir/themis-tir-schema.md` (THEMIS-TIR-SCHEMA-001, schema version 0.0.4, canonical form version 0.0.4): trait method signatures carry required named parameters (`{name, type}`, identifier, unique within the method); optional `functions[].arguments[].modifier` closed set (`move`, `allocator`, `grant`, any other value rejected); impl method function generic parameter scope `impl.generic_params ++ own generic_params` with own names that MUST NOT duplicate the impl names (TIR-21); canonical printer rule that the impl header prints the impl parameters and a method function prints only its own parameters.
- `spec/tir/themis-tir-schema.schema.json` updated (JSON Schema draft 2020-12, `$id` `urn:themis:tir-schema:0.0.4`): `trait_signature` definition with required parameter `name`, and the argument `modifier` enum.
- Golden fixtures `spec/tir/fixtures/TIR-33.json` to `TIR-35.json` (named trait signature parameter with a generic impl method, `move`/`allocator`/`grant` argument modifiers, and an impl method with its own generic parameter distinct from the impl parameter) and negative fixtures `TIR-N21.json` to `TIR-N24.json` (trait signature parameter missing name, impl method generic parameter duplicating an impl parameter, argument modifier outside the closed set, duplicate trait signature parameter name).

### Changed

- `scripts/tir_ref.py`: schema version 0.0.4 validation for trait method parameter names, argument modifiers and impl method generic parameter scope; `--self-test` extended (98 checks).
- All positive fixtures `TIR-01.json` to `TIR-32.json` and negative fixtures `TIR-N01.json` to `TIR-N20.json` re-baselined for the 0.0.4 version tuple (trait method signature parameters carry a name); `expected-tir-hashes.json` recomputed for 35 positive fixtures and 24 negative fixtures.
- `spec/documentation-index.md`: §1.1 TIR row and §1.2 entry updated to schema version 0.0.4, canonical form version 0.0.4, fixtures TIR-01 to TIR-35 and TIR-N01 to TIR-N24; §10 and §11 record the change; version header, release-set line and §1 inventory aligned to 0.0.29.
- `spec/grammar/` at version 0.0.29: the five grammar artifact headers aligned to the 0.0.29 release set and `conformance.json` carries `schema_version` 0.0.29 with the suite definitions unchanged.
- `spec/architecture/themis-architecture-spec.md` §7.1 records the TIR companion artifact publication at schema version 0.0.4 and canonical form version 0.0.4; `spec/language/themis-language-design-spec.md` §3.4 aligns the grammar artifact version reference and records the TIR companion artifact; `spec/compatibility/versioning-policy.md` §0 and §4 record the grammar artifact version 0.0.29 and the TIR companion artifact.
- `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md` aligned to release set 0.0.29; `README.md` specification-set versions aligned to 0.0.29. The decision register is unchanged: 75 DECIDED and 1 OPEN rows.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.29 |
| Date | 2026-12-30 |
| Change class | PATCH (compatible, additive companion artifact) |
| Approval | maintainer |

- Release-set version: 0.0.29. Date: 2026-12-30.
- Change class: PATCH (compatible). The TIR schema companion artifact publishes schema version 0.0.4 as an additive MINOR bump under DR-ARCH-D10; the canonical form version moves to 0.0.4 in the same release and all fixture digests are re-baselined. A document declaring schema or canonical form version 0.0.3, 0.0.2 or 0.0.1 is rejected (TIR-21).
- Incompatible changes: none. No grammar production, terminal, keyword, punctuation allowlist, typing rule of the language, canonical ANS rule, diagnostic template, conformance suite, decision value or decision status changed; the decision register remains 75 DECIDED and 1 OPEN rows.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/tir/themis-tir-schema.md` (THEMIS-TIR-SCHEMA-001, version 0.0.4), `spec/tir/themis-tir-schema.schema.json`, `spec/tir/fixtures/`, `scripts/tir_ref.py`, `spec/grammar/themis-grammar-v1.md` (THEMIS-GRAMMAR-001), `spec/grammar/canonical-format.md` (THEMIS-GRAMMAR-CANON-001), `spec/grammar/conformance.md` (THEMIS-GRAMMAR-CONF-001), `spec/grammar/conformance.json`, `spec/grammar/diagnostics.md` (THEMIS-GRAMMAR-DIAG-001), `spec/grammar/grammar-reference.md` (THEMIS-GRAMMAR-REF-001), `spec/architecture/themis-architecture-spec.md` (THEMIS-ARCH-LANG-001), `spec/language/themis-language-design-spec.md` (THEMIS-LANG-LDS-001), `spec/documentation-index.md` (THEMIS-INDEX-001) and `spec/compatibility/versioning-policy.md` (THEMIS-VERSION-001). The `Version` headers of THEMIS-ASSURANCE-SPEC-001 and THEMIS-TRANSLATION-SPEC-001 are aligned to 0.0.29.
- Conformance test IDs and acceptance criteria: the TIR fixture set exercises `TIR-HASH-01`, `TIR-HASH-02`, `TIR-CBOR-01`, `TIR-JCS-01`, `TIR-SCHEMA-01`, `TIR-SCHEMA-02`, `TIR-18` to `TIR-21`, `TIR-23`, `LOAD-01`, `BUDGET-META-01`, `MONO-CAP-META-01` and the V1 subset IDs `SUB-KW-01`, `SUB-OWN-01`, `SUB-REG-01`, `SUB-LIN-01`, `SUB-SCOPE-01`, `SUB-ATOM-01`, `SUB-EFF-01`, `SUB-CAP-01`, `SUB-GEN-01`, `SUB-CONST-01`, `SUB-MOD-01` and `SUB-EXCL-01`; `python3 scripts/tir_ref.py verify-dir spec/tir/fixtures` and `python3 scripts/check-docs.py` pass.
- Decisions touched: none; no row opened, closed or changed.
- Approval: approver role `maintainer`.

## [0.0.28] - 2026-12-30

TIR companion artifact release. `spec/tir/` moves to schema version 0.0.3 and canonical form version 0.0.3, closing the four information losses of v0.0.2 that prevented a lossless ANS to TIR to ANS round trip (source parameter names, record type aliases and specialization identity text, variant payload binder names and record patterns) and adding record patterns with recursive nested sub-patterns; every positive fixture digest is re-baselined under the 0.0.3 version tuple. No grammar production, terminal, keyword, punctuation token, canonical rule, diagnostic template, conformance suite, decision row or language rule changed.

### Added

- `spec/tir/themis-tir-schema.md` (THEMIS-TIR-SCHEMA-001, schema version 0.0.3, canonical form version 0.0.3): required `functions[].arguments[].name` (unique source parameter name); optional record type alias `name` + `args` on `record` types (both-or-neither, resolves a declared record, generic argument arity, structural `fields` equality after substitution, alias text rendering in specialization identities and alias printing rule); optional `variant_payload.name` payload binder; `switch` pattern kind `record` with closed recursive nested patterns (`wildcard`, `ident`, `int`, `text`, `bool`, `variant`, `record`) and irrefutability rules; new `scrutinee_field` instruction (22 instruction kinds, 7 switch pattern kinds); `dispatch.callee` keeps the `export_name` of an export kind `fn`.
- `spec/tir/themis-tir-schema.schema.json` updated to JSON Schema draft 2020-12 (`$id` `urn:themis:tir-schema:0.0.3`): closed-world record alias fields with `dependentRequired`, required argument `name`, optional `variant_payload.name`, `scrutinee_field_instruction`, recursive `switch_pattern` definitions and `switch_arm_record`.
- Golden fixtures `spec/tir/fixtures/TIR-29.json` to `TIR-32.json` (named record alias `box<Int>` in a signature, record pattern arm `card { num: k, tag: _ }` with `scrutinee_field`, nested record/variant sub-patterns with `variant_payload.name`, and a variant payload binder name) and negative fixtures `TIR-N15.json` to `TIR-N20.json` (record alias shape mismatch, missing argument name, duplicate argument name, refutable record arm without `default`, `scrutinee_field` bad path, irrefutable record arm with another arm).

### Changed

- `scripts/tir_ref.py`: schema version 0.0.3 validation for argument names, record aliases (structural field equality and record declaration resolution), `variant_payload.name`, recursive record patterns and `scrutinee_field`; record type equality uses the structural `fields` (alias annotations ignored); `--self-test` extended (88 checks).
- All positive fixtures `TIR-01.json` to `TIR-28.json` and negative fixtures `TIR-N01.json` to `TIR-N14.json` re-baselined for the 0.0.3 version tuple with argument names added; `expected-tir-hashes.json` recomputed for 32 positive fixtures and 20 negative fixtures.
- `spec/documentation-index.md`: §1.1 TIR row and §1.2 entry updated to schema version 0.0.3, canonical form version 0.0.3, 22 instruction kinds, 7 switch pattern kinds, fixtures TIR-01 to TIR-32 and TIR-N01 to TIR-N20; §10 and §11 record the change; version header, release-set line and §1 inventory aligned to 0.0.28.
- `spec/grammar/` at version 0.0.28: the five grammar artifact headers aligned to the 0.0.28 release set and `conformance.json` carries `schema_version` 0.0.28 with the suite definitions unchanged.
- `spec/architecture/themis-architecture-spec.md` §7.1 records the TIR companion artifact publication at schema version 0.0.3 and canonical form version 0.0.3; `spec/language/themis-language-design-spec.md` §3.4 aligns the grammar artifact version reference and records the TIR companion artifact; `spec/compatibility/versioning-policy.md` §0 and §4 record the grammar artifact version 0.0.28 and the TIR companion artifact.
- `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md` aligned to release set 0.0.28; `README.md` specification-set versions aligned to 0.0.28. The decision register is unchanged: 75 DECIDED and 1 OPEN rows.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.28 |
| Date | 2026-12-30 |
| Change class | PATCH (compatible, additive companion artifact) |
| Approval | maintainer |

- Release-set version: 0.0.28. Date: 2026-12-30.
- Change class: PATCH (compatible). The TIR schema companion artifact publishes schema version 0.0.3 as an additive MINOR bump under DR-ARCH-D10; the canonical form version moves to 0.0.3 in the same release and all fixture digests are re-baselined. A document declaring schema or canonical form version 0.0.2 or 0.0.1 is rejected (TIR-21).
- Incompatible changes: none. No grammar production, terminal, keyword, punctuation allowlist, typing rule of the language, canonical ANS rule, diagnostic template, conformance suite, decision value or decision status changed; the decision register remains 75 DECIDED and 1 OPEN rows.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/tir/themis-tir-schema.md` (THEMIS-TIR-SCHEMA-001, version 0.0.3), `spec/tir/themis-tir-schema.schema.json`, `spec/tir/fixtures/`, `scripts/tir_ref.py`, `spec/grammar/themis-grammar-v1.md` (THEMIS-GRAMMAR-001), `spec/grammar/canonical-format.md` (THEMIS-GRAMMAR-CANON-001), `spec/grammar/conformance.md` (THEMIS-GRAMMAR-CONF-001), `spec/grammar/conformance.json`, `spec/grammar/diagnostics.md` (THEMIS-GRAMMAR-DIAG-001), `spec/grammar/grammar-reference.md` (THEMIS-GRAMMAR-REF-001), `spec/architecture/themis-architecture-spec.md` (THEMIS-ARCH-LANG-001), `spec/language/themis-language-design-spec.md` (THEMIS-LANG-LDS-001), `spec/documentation-index.md` (THEMIS-INDEX-001) and `spec/compatibility/versioning-policy.md` (THEMIS-VERSION-001). The `Version` headers of THEMIS-ASSURANCE-SPEC-001 and THEMIS-TRANSLATION-SPEC-001 are aligned to 0.0.28.
- Conformance test IDs and acceptance criteria: the TIR fixture set exercises `TIR-HASH-01`, `TIR-HASH-02`, `TIR-CBOR-01`, `TIR-JCS-01`, `TIR-SCHEMA-01`, `TIR-SCHEMA-02`, `TIR-18` to `TIR-21`, `TIR-23`, `LOAD-01`, `BUDGET-META-01`, `MONO-CAP-META-01` and the V1 subset IDs `SUB-KW-01`, `SUB-OWN-01`, `SUB-REG-01`, `SUB-LIN-01`, `SUB-SCOPE-01`, `SUB-ATOM-01`, `SUB-EFF-01`, `SUB-CAP-01`, `SUB-GEN-01`, `SUB-CONST-01`, `SUB-MOD-01` and `SUB-EXCL-01`; `python3 scripts/tir_ref.py verify-dir spec/tir/fixtures` and `python3 scripts/check-docs.py` pass.
- Decisions touched: none; no row opened, closed or changed.
- Approval: approver role `maintainer`.

## [0.0.27] - 2026-12-30

TIR companion artifact release. `spec/tir/` moves from the minimal v0.0.1 core to schema version 0.0.2 and canonical form version 0.0.2, covering the V1 closed subset of DR-LDS-O14 so that ANS to TIR to ANS round trip over the subset is representable; every positive fixture digest is re-baselined under the 0.0.2 version tuple. No grammar production, terminal, keyword, punctuation token, canonical rule, diagnostic template, conformance suite, decision row or language rule changed.

### Added

- `spec/tir/themis-tir-schema.md` (THEMIS-TIR-SCHEMA-001, schema version 0.0.2, canonical form version 0.0.2): closed-world model with 17 type kinds (`i64`, `bool`, `unit`, `f64` with canonical decimal string values, `text`, `bytes`, `allocator`, structural `record`, nominal `enum`, `tuple`, `array`, `slice`, `linear`, `atomic`, `borrow`, `fn`, `param`); 8 declaration kinds (record, enum, trait, impl, capability, grant, const, fn) in source order with reconstructable module header (`module_name`, `aliasing`); required `metadata` (`compile_time_budgets` with 128/1048576/1000000 defaults and `source`, `monomorphization_caps` with 128/1024/67108864/300 defaults where `build_time_seconds` is recorded only and never enforced, sorted `specializations` with canonical identities); `effects` and `generic_params` on functions; 21 instruction kinds (adding `const_ref`, `unary`, `tuple`, `record_literal`, `variant`, `field`, `array_literal`, `borrow`, `atomic`, `move`, `load_atomic`, `store_atomic`, `cas`, `dispatch`, `region_alloc`, `variant_payload` and `unsupported_construct` permitted only for `load "path"` and `unload NAME`, with the 13-operator `binop` closed set and typing rules); 5 terminator kinds including `switch` for `match` with variant/literal/catch-all arms and the exhaustive/default rule; 5 region kinds including `region_alloc` with `name` and `allocator`; block parameters for value-producing `if` and `match` joins with matching edge `args`; optional `scope_name` on the first block of a `scope` region.
- `spec/tir/themis-tir-schema.schema.json` updated to JSON Schema draft 2020-12 (`$id` `urn:themis:tir-schema:0.0.2`), closed-world with `additionalProperties: false` at every object, required fields and short comments.
- Golden fixtures `spec/tir/fixtures/TIR-01.json` to `TIR-28.json` (28 positive: record, enum/switch/payload, tuple, array, slice, borrow, linear/atomic, fn type, generic specialization, const/const_ref and Float/Text/Bytes literals, seq and relaxed atomics, dispatch, region_alloc, scope, full declaration module, load/unload markers, if-expression join, match-expression join, loop block parameter and all `binop` operators) and negative fixtures `TIR-N01.json` to `TIR-N14.json`, with `expected-tir-hashes.json` re-computed for the 0.0.2 version tuple.

### Changed

- `scripts/tir_ref.py`: schema version 0.0.2 validation for every new node, type, declaration, metadata, instruction, `switch` rule, block parameter edge rule, `scope_name` rule and specialization sort/identity; float values are accepted only as canonical decimal strings; `--self-test` extended (76 checks).
- `spec/documentation-index.md`: §1.1 TIR row and §1.2 entry updated to schema version 0.0.2 and canonical form version 0.0.2, fixtures TIR-01 to TIR-28 and TIR-N01 to TIR-N14; §10 and §11 record the change; version header, release-set line and §1 inventory aligned to 0.0.27.
- `spec/grammar/` at version 0.0.27: the five grammar artifact headers aligned to the 0.0.27 release set and `conformance.json` carries `schema_version` 0.0.27 with the suite definitions unchanged.
- `spec/architecture/themis-architecture-spec.md` §7.1 records the TIR companion artifact publication at schema version 0.0.2 and canonical form version 0.0.2; `spec/language/themis-language-design-spec.md` §3.4 aligns the grammar artifact version reference and records the TIR companion artifact; `spec/compatibility/versioning-policy.md` §0 and §4 record the grammar artifact version 0.0.27 and the TIR companion artifact.
- `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md` aligned to release set 0.0.27; `README.md` specification-set versions aligned to 0.0.27. The decision register is unchanged: 75 DECIDED and 1 OPEN rows.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.27 |
| Date | 2026-12-30 |
| Change class | PATCH (compatible, additive companion artifact) |
| Approval | maintainer |

- Release-set version: 0.0.27. Date: 2026-12-30.
- Change class: PATCH (compatible). The TIR schema companion artifact publishes schema version 0.0.2 as an additive MINOR bump under DR-ARCH-D10; the canonical form version moves to 0.0.2 in the same release and all fixture digests are re-baselined. A document declaring schema or canonical form version 0.0.1 is rejected (TIR-21).
- Incompatible changes: none. No grammar production, terminal, keyword, punctuation allowlist, typing rule of the language, canonical ANS rule, diagnostic template, conformance suite, decision value or decision status changed; the decision register remains 75 DECIDED and 1 OPEN rows.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/tir/themis-tir-schema.md` (THEMIS-TIR-SCHEMA-001, version 0.0.2), `spec/tir/themis-tir-schema.schema.json`, `spec/tir/fixtures/`, `scripts/tir_ref.py`, `spec/grammar/themis-grammar-v1.md` (THEMIS-GRAMMAR-001), `spec/grammar/canonical-format.md` (THEMIS-GRAMMAR-CANON-001), `spec/grammar/conformance.md` (THEMIS-GRAMMAR-CONF-001), `spec/grammar/conformance.json`, `spec/grammar/diagnostics.md` (THEMIS-GRAMMAR-DIAG-001), `spec/grammar/grammar-reference.md` (THEMIS-GRAMMAR-REF-001), `spec/architecture/themis-architecture-spec.md` (THEMIS-ARCH-LANG-001), `spec/language/themis-language-design-spec.md` (THEMIS-LANG-LDS-001), `spec/documentation-index.md` (THEMIS-INDEX-001) and `spec/compatibility/versioning-policy.md` (THEMIS-VERSION-001). The `Version` headers of THEMIS-ASSURANCE-SPEC-001 and THEMIS-TRANSLATION-SPEC-001 are aligned to 0.0.27.
- Conformance test IDs and acceptance criteria: the TIR fixture set exercises `TIR-HASH-01`, `TIR-HASH-02`, `TIR-CBOR-01`, `TIR-JCS-01`, `TIR-SCHEMA-01`, `TIR-SCHEMA-02`, `TIR-18` to `TIR-21`, `TIR-23`, `LOAD-01`, `BUDGET-META-01`, `MONO-CAP-META-01` and the V1 subset IDs `SUB-KW-01`, `SUB-OWN-01`, `SUB-REG-01`, `SUB-LIN-01`, `SUB-SCOPE-01`, `SUB-ATOM-01`, `SUB-EFF-01`, `SUB-CAP-01`, `SUB-GEN-01`, `SUB-CONST-01`, `SUB-MOD-01` and `SUB-EXCL-01`; `python3 scripts/tir_ref.py verify-dir spec/tir/fixtures` and `python3 scripts/check-docs.py` pass.
- Decisions touched: none; no row opened, closed or changed.
- Approval: approver role `maintainer`.

## [0.0.26] - 2026-12-30

Companion artifact release for the diagnostics schema and the diagnostic code registry. `spec/diagnostics/` publishes the versioned JSON diagnostics schema and the additive-only code registry decided by DR-LDS-D12, covering 52 codes across the five categories; no grammar production, terminal, keyword, punctuation token, canonical rule, conformance suite, golden corpus text or hash changed, and no decision row changed.

### Added

- `spec/diagnostics/themis-diagnostics-registry.md` (Document ID THEMIS-DIAG-REG-001, version 0.0.1): the diagnostics schema (`schema_version` 1.0), the envelope field list (syntax and span rules owned by `spec/grammar/diagnostics.md` §1 and §2), the closed `severity` enumeration `{error, warning, info, hint}`, the closed `category` enumeration `{syntax, type, coherence, budget, monomorphization}`, the four-grade remediation applicability `{MachineApplicable, MaybeIncorrect, HasPlaceholders, Unspecified}` with only `MachineApplicable` auto-applied, the additive-only registry rule, the registry table `code | category | severity | title | emitted by`, the conformance-ID to code map for DR-LDS-O04, DR-LDS-O11, DR-LDS-O12, DR-LDS-D12 and DR-LDS-O14, and a revision-history row.
- `spec/diagnostics/registry.json`: the machine-readable registry with 52 codes sorted by code (`registry_version` 0.0.1, `schema_version` 1.0), each entry carrying `category`, `code` and `severity` `error`; the code set is the 19 syntax templates of `spec/grammar/diagnostics.md` plus 33 codes for `type` (20), `coherence` (3), `budget` (5) and `monomorphization` (5) used by the later stages.

### Changed

- `spec/documentation-index.md`: added the diagnostics schema and code registry companion artifact row to §1.1 and the `spec/diagnostics/` entry to §1.2; §10 and §11 record the change; version header, release-set line and §1 inventory aligned to 0.0.26.
- `spec/grammar/` at version 0.0.26: the five grammar artifact headers aligned to the 0.0.26 release set; `conformance.json` carries `schema_version` 0.0.26 with the suite definitions unchanged; `diagnostics.md` notes in its revision history that its 19 syntax templates are registry rows of THEMIS-DIAG-REG-001; no grammar production, terminal, keyword or punctuation token changed.
- `spec/language/themis-language-design-spec.md` §3.4 grammar artifact version reference aligned to 0.0.26; `spec/compatibility/versioning-policy.md` §0 and §4 record the grammar artifact version 0.0.26 and the diagnostics companion artifact; revision histories add 0.0.26.
- `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md` aligned to release set 0.0.26; `README.md` release-set version references aligned to 0.0.26. The decision register is unchanged: 75 DECIDED and 1 OPEN rows.
- The `Version` headers of THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001 and THEMIS-TRANSLATION-SPEC-001 are aligned to 0.0.26 with no content change except the Architecture and Translation revision-history rows.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.26 |
| Date | 2026-12-30 |
| Change class | PATCH (compatible, additive companion artifact) |
| Approval | maintainer |

- Release-set version: 0.0.26. Date: 2026-12-30.
- Change class: PATCH (compatible). A new normative companion artifact is published with its own version 0.0.1; the registry is additive-only and no existing code is removed or renamed.
- Incompatible changes: none. No grammar production, terminal, keyword, punctuation allowlist, typing rule, canonical rule, diagnostic template or conformance suite changed; no decision value or decision status changed; the decision register remains 75 DECIDED and 1 OPEN rows.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/diagnostics/themis-diagnostics-registry.md` (THEMIS-DIAG-REG-001, version 0.0.1), `spec/diagnostics/registry.json`, `spec/grammar/themis-grammar-v1.md` (THEMIS-GRAMMAR-001), `spec/grammar/canonical-format.md` (THEMIS-GRAMMAR-CANON-001), `spec/grammar/conformance.md` (THEMIS-GRAMMAR-CONF-001), `spec/grammar/conformance.json`, `spec/grammar/diagnostics.md` (THEMIS-GRAMMAR-DIAG-001), `spec/grammar/grammar-reference.md` (THEMIS-GRAMMAR-REF-001), `spec/language/themis-language-design-spec.md` (THEMIS-LANG-LDS-001), `spec/documentation-index.md` (THEMIS-INDEX-001) and `spec/compatibility/versioning-policy.md` (THEMIS-VERSION-001). The `Version` headers of THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001 and THEMIS-TRANSLATION-SPEC-001 are aligned to 0.0.26.
- Conformance test IDs and acceptance criteria: the diagnostics schema and registry conformance IDs `DIAG-SCHEMA-01`, `DIAG-REG-01`, `DIAG-ENUM-01`, `DIAG-REMED-01` and `DIAG-SNAP-01` of DR-LDS-D12, the coherence IDs of DR-LDS-O04, the budget IDs of DR-LDS-O11 and the monomorphization IDs of DR-LDS-O12 map to registry codes as recorded in §3 of THEMIS-DIAG-REG-001; the Stage 0 grammar suites are unchanged. `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` pass.
- Decisions touched: none; no row opened, closed or changed.
- Approval: approver role `maintainer`.

## [0.0.25] - 2026-12-30

Errata release for the canonical format description. The prose of `spec/grammar/canonical-format.md` section 2 contradicted the canonical printer and the golden corpus on two whitespace and layout rules; the prose is corrected to match the accepted canonical text. No canonical rule, grammar production, terminal, keyword, punctuation token, diagnostic template, conformance suite, golden corpus text or hash changed, and no decision row changed.

### Fixed

- `spec/grammar/canonical-format.md` section 2 token spacing bullet: a generic parameter list or generic argument list attaches to the preceding name with one space before `[` or `<`; the existing no-space-after `(`/`[`/`<` and no-space-before `)`/`]`/`>` rule is kept.
- `spec/grammar/canonical-format.md` section 2 function header bullet: the header is `fn NAME (params) -> Type effects ... do`; with generic parameters the list follows NAME with one space before `[` (`fn NAME [T] (params) -> Type effects ... do`, `record NAME [T]`, `trait NAME [T]`, `impl [T] NAME for T`); generic arguments attach to the type name with one space before `<` (`Map <Text, Int>`-style, measured `duo <t>`, `holder <t>`, `couple <t>`); inside brackets no space after `[` or `<` and no space before `]` or `>` (`[t]`, `<t, u>`).
- `spec/grammar/canonical-format.md` section 2 top-level layout bullet: no blank line separates top-level items; each top-level item ends with its own end-of-line and the next item starts on the very next line.
- `spec/grammar/canonical-format.md` section 3 generics bullet: declaration parameters use `[T: Bound]` with one space before `[` after the declared name and type application uses `Name <A, B>` with one space before `<` only in type position.

### Changed

- `spec/grammar/` at version 0.0.25: `canonical-format.md` carries the errata and two revision-history rows (0.0.24 alignment and 0.0.25 errata); `themis-grammar-v1.md` records the errata in §7 and its revision history; `conformance.md`, `diagnostics.md` and `grammar-reference.md` carry the 0.0.25 version header with no content change beyond revision-history rows in `conformance.md` and `diagnostics.md`; `conformance.json` carries `schema_version` 0.0.25 with the suite definitions unchanged.
- `spec/language/themis-language-design-spec.md` §3.4 records the canonical format prose errata and the grammar artifact version 0.0.25; revision history adds 0.0.25.
- `spec/documentation-index.md` §1 inventory, §1.1 and §1.2 align the grammar artifact to version 0.0.25; §10 and §11 record the change; version header and release-set line updated to 0.0.25.
- `spec/compatibility/versioning-policy.md` §0 and §4 record the grammar artifact version 0.0.25; no bump rule changed; revision history adds 0.0.25.
- `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md` aligned to release set 0.0.25; `README.md` release-set version references aligned to 0.0.25. The decision register is unchanged: 75 DECIDED and 1 OPEN rows.
- The `Version` headers of THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001 and THEMIS-TRANSLATION-SPEC-001 are aligned to 0.0.25 with no content change except the Architecture and Translation revision-history rows.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.25 |
| Date | 2026-12-30 |
| Change class | PATCH (compatible errata) |
| Approval | maintainer |

- Release-set version: 0.0.25. Date: 2026-12-30.
- Change class: PATCH (compatible errata: descriptive prose corrected against the canonical printer and the golden corpus; the accepted canonical text is unchanged).
- Incompatible changes: none. Section 1 of `canonical-format.md` makes the accepted canonical text the oracle and the golden corpus is the byte-level oracle; the corrected prose describes what the canonical printer and the 96 full and 12 pilot golden canonical texts already emit. No canonical rule, grammar production, terminal, keyword, punctuation allowlist, typing rule, diagnostic template, conformance suite, corpus text or hash changed; no decision value or decision status changed; the decision register remains 75 DECIDED and 1 OPEN rows.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/grammar/canonical-format.md` (THEMIS-GRAMMAR-CANON-001), `spec/grammar/themis-grammar-v1.md` (THEMIS-GRAMMAR-001), `spec/grammar/conformance.md` (THEMIS-GRAMMAR-CONF-001), `spec/grammar/conformance.json`, `spec/grammar/diagnostics.md` (THEMIS-GRAMMAR-DIAG-001), `spec/grammar/grammar-reference.md` (THEMIS-GRAMMAR-REF-001), `spec/language/themis-language-design-spec.md` (THEMIS-LANG-LDS-001), `spec/documentation-index.md` (THEMIS-INDEX-001) and `spec/compatibility/versioning-policy.md` (THEMIS-VERSION-001). The `Version` headers of THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001 and THEMIS-TRANSLATION-SPEC-001 are aligned to 0.0.25.
- Conformance test IDs and acceptance criteria: the Stage 0 suites `GX-CON-POS-01`, `GX-CON-NEG-01`, `GX-CON-AMB-01`, `GX-CON-RT-01` and `GX-CON-CAN-01`, and the 0.0.23 local re-check fixtures `GX-CON-ID-01` and `GX-CON-STR-01`, are unchanged; the `tests/grammar/` suites required by AC-01 of THEMIS-LANG-LDS-001 §20 remain Stage A work. `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` pass.
- Decisions touched: none; no row opened, closed or changed.
- Approval: approver role `maintainer`.

## [0.0.24] - 2026-12-30

Additive diagnostic registry release for the parser nesting depth guard. The V1 grammar artifact gains one diagnostic template, `SYN-NESTING-DEPTH`, and no grammar production, terminal, keyword, punctuation token or decision row changed.

### Added

- Diagnostic template `SYN-NESTING-DEPTH` in `spec/grammar/diagnostics.md` (registry row 19; trigger: expression, type, pattern or block nesting exceeds the parser's declared maximum nesting depth of 128; expected: nesting depth at most 128; actual: the depth reached and the offending token spelling; remediation applicability: Unspecified; fix: reduce nesting below the limit, split into a helper declaration or a named record or const). The addition was prompted by a parser fuzz finding in which a source of 996 nested parentheses exhausted the stack; the parser maximum nesting depth is 128 and exceeding it is reported with the new template instead of exhausting the stack.

### Changed

- `spec/grammar/` at version 0.0.24: `diagnostics.md` adds the `SYN-NESTING-DEPTH` row, a variant note for the nesting depth guard and the 19-template coverage count; `grammar-reference.md` lists the new template id and records the new size (3,473 bytes, proxy 869 tokens, below the 2,500-token limit); `conformance.md` and `conformance.json` carry the 0.0.24 version with the suite definitions unchanged; `themis-grammar-v1.md` records the new template in §7 and notes that no production, terminal, keyword or punctuation token changed; `canonical-format.md` carries the version header only.
- `spec/language/themis-language-design-spec.md` §3.4 records the additive `SYN-NESTING-DEPTH` diagnostic template and the grammar artifact version 0.0.24; revision history adds 0.0.24.
- `spec/documentation-index.md` §1 inventory, §1.1 and §1.2 align the grammar artifact to version 0.0.24; §10 and §11 record the change; version header and release-set line updated to 0.0.24.
- `spec/compatibility/versioning-policy.md` §0 and §4 record the grammar artifact version 0.0.24; no bump rule changed; revision history adds 0.0.24.
- `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md` aligned to release set 0.0.24; `README.md` release-set version references aligned to 0.0.24. The decision register is unchanged: 75 DECIDED and 1 OPEN rows.
- The `Version` headers of THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001 and THEMIS-TRANSLATION-SPEC-001 are aligned to 0.0.24 with no content change except the Architecture and Translation revision-history rows.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.24 |
| Date | 2026-12-30 |
| Change class | PATCH (compatible addition) |
| Approval | maintainer |

- Release-set version: 0.0.24. Date: 2026-12-30.
- Change class: PATCH (compatible addition: one additive entry in the diagnostics template registry).
- Incompatible changes: none. The diagnostic template registry is additive-only, so adding `SYN-NESTING-DEPTH` removes or redefines no existing code; the 19 templates include the 18 templates of 0.0.23 unchanged. No grammar production, terminal, keyword, punctuation allowlist, range, typing rule, decision value or decision status changed; the decision register remains 75 DECIDED and 1 OPEN rows.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/grammar/diagnostics.md` (THEMIS-GRAMMAR-DIAG-001), `spec/grammar/grammar-reference.md` (THEMIS-GRAMMAR-REF-001), `spec/grammar/conformance.md` (THEMIS-GRAMMAR-CONF-001), `spec/grammar/conformance.json`, `spec/grammar/themis-grammar-v1.md` (THEMIS-GRAMMAR-001), `spec/grammar/canonical-format.md` (THEMIS-GRAMMAR-CANON-001), `spec/language/themis-language-design-spec.md` (THEMIS-LANG-LDS-001), `spec/documentation-index.md` (THEMIS-INDEX-001) and `spec/compatibility/versioning-policy.md` (THEMIS-VERSION-001). The `Version` headers of THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001 and THEMIS-TRANSLATION-SPEC-001 are aligned to 0.0.24.
- Conformance test IDs and acceptance criteria: the Stage 0 suites `GX-CON-POS-01`, `GX-CON-NEG-01`, `GX-CON-AMB-01`, `GX-CON-RT-01` and `GX-CON-CAN-01`, and the 0.0.23 local re-check fixtures `GX-CON-ID-01` and `GX-CON-STR-01`, are unchanged; the `tests/grammar/` suites required by AC-01 of THEMIS-LANG-LDS-001 §20 remain Stage A work. `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` pass.
- Decisions touched: none; no row opened, closed or changed.
- Approval: approver role `maintainer`.

## [0.0.23] - 2026-12-30

Decision-closure release for the canonical identifier naming policy and the text literal escape form, and artifact refinement of the V1 grammar terminals under `spec/grammar/`. No implementation exists in this release; no previously DECIDED value changed.

### Added

- Decision record `docs/decisions/DR-LDS-O02.md` (closes O-02 canonical identifier naming policy; selects flat `lower_snake_case` for every identifier kind, regex `[a-z][a-z0-9]*(_[a-z0-9]+)*`, lexical `IDENT` terminal unchanged, fallback `N2_kind_case`; Stage 0 token-cost and rename-stability measurement evidence across `N1_flat_snake`, `N2_kind_case`, `N3_kind_case_const_caps` and `N4_kind_case_lower_camel`; alternatives, test corpus, agent task benchmark, implementation cost, correctness and safety analysis, residual open items and revisit conditions recorded).
- Decision record `docs/decisions/DR-LDS-O03.md` (closes O-03 text literal escape form; selects `E2_u_brace` `u{HEX}` with uppercase hex 1 to 6 digits and no leading zeros, literal `u{` written `u{75}{`, no backslash escape, fallback `E3_u_angle`; 1,172-string round-trip corpus evidence (1,172 of 1,172 lossless), 118-string ambiguity test clean, encoded token-cost comparison; alternatives, test corpus, agent task benchmark, implementation cost, correctness and safety analysis, residual open items and revisit conditions recorded).

### Changed

- `spec/grammar/` refined to version 0.0.23: `lexer-allowlist.json` records `identifier_naming_policy` and `string_escape_form` and the updated `IDENT`/`STRING` token class descriptions; `themis-grammar-v1.ebnf` `STRING` terminal becomes `/"(?:u\{(?:0|[1-9A-F][0-9A-F]{0,5})\}|(?!u\{)[ !#-~])*"/`; `themis-grammar-v1.md` adds §4 Identifier naming policy and string literal escape form; `diagnostics.md` reconciles `SYN-INVALID-ESCAPE` from the old backslash list to `u{HEX}` (18 templates unchanged); `canonical-format.md` adds the canonical identifier and string rules; `grammar-reference.md` updated within the 2,500-token limit (3,376 bytes, proxy 844 tokens); `conformance.md` and `conformance.json` add the 0.0.23 local re-check (samples 4/4, rejects 7/7, positive golden modules 120/120, ambiguity 2/2 clean, O-03 corpus 1,172/1,172, invalid escape shapes 5/5 rejected).
- `docs/decisions/DR-LDS-O01.md` records the second reviewer result (profile `docs`, verdict CONFIRM C2, 0/42 dimension cells different, 0/6 totals, Efficiency top-two operationalisation accepted, overlap 100 percent) and the artifact refinement interpretation: the `IDENT`/`STRING` refinement by DR-LDS-O02 and DR-LDS-O03 does not change the grammar family, the 13-token punctuation allowlist, the ranking or the selection, so O-01 stays DECIDED; Decision values and numbers unchanged.
- `spec/language/themis-language-design-spec.md` §3.3 fixes the canonical identifier naming policy and the `u{HEX}` text literal escape form; §3.4 and §19.1 record the closure of O-02 and O-03 and the grammar artifact version 0.0.23; §18 unchanged; revision history adds 0.0.23.
- `spec/documentation-index.md` §3 rows O-02 and O-03 are DECIDED with records DR-LDS-O02 and DR-LDS-O03; §1.1, §1.2, §2 and §7 updated; version header, release-set line and §1 inventory aligned to 0.0.23; §11 revision history adds 0.0.23.
- `docs/plan/open-decisions.md` rows O-02 and O-03 are DECIDED and the count, domain and gate tables reflect 1 open row (O-15); the `GATE-00` rows are closed.
- `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md` aligned to release set 0.0.23 and 75 DECIDED and 1 OPEN rows; the feature roadmap records the identifier naming and escape form closures; `README.md` release-set version references aligned to 0.0.23.
- `spec/compatibility/versioning-policy.md` §0 and §4 record the closure of O-02 and O-03 and the refined grammar artifact; no bump rule changed; revision history adds 0.0.23. The `Version` headers of THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001 and THEMIS-TRANSLATION-SPEC-001 are aligned to 0.0.23 with no content change except the Architecture and Translation revision-history rows.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.23 |
| Date | 2026-12-30 |
| Change class | PATCH (compatible documentation change) |
| Approval | maintainer |

- Release-set version: 0.0.23. Date: 2026-12-30.
- Change class: PATCH (compatible documentation change: closure of two OPEN decisions, refinement of two grammar terminals, recorded in decision records).
- Incompatible changes: none. O-02 and O-03 were OPEN and are now fixed. The `IDENT` terminal regex is unchanged; the `STRING` terminal gains the `u{HEX}` escape form and rejects malformed `u{...}` and raw `u{`, and `SYN-INVALID-ESCAPE` now describes that form instead of a backslash list that the allowlist and terminal never had. No grammar family, punctuation allowlist, decision value, ranking, selection, schema or status of a DECIDED row was removed or redefined; O-01 stays DECIDED and the 0.0.23 artifact refinement does not trigger its revisit condition. The selection remains provisional on Stage 0 syntax-surface metrics and the semantic verification obligation carries to O-15.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/language/themis-language-design-spec.md` (THEMIS-LANG-LDS-001, §3.3, §3.4, §19.1, revision history and header); `spec/documentation-index.md` (THEMIS-INDEX-001, §1, §1.1, §1.2, §2, §3, §7, §10, §11, header and release-set line); `spec/compatibility/versioning-policy.md` (THEMIS-VERSION-001, §0, §4, revision history and header); `spec/grammar/` (THEMIS-GRAMMAR-001, version 0.0.23); `docs/decisions/DR-LDS-O01.md`, `docs/decisions/DR-LDS-O02.md` and `docs/decisions/DR-LDS-O03.md`; `docs/plan/open-decisions.md`. The `Version` headers of THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001 and THEMIS-TRANSLATION-SPEC-001 are aligned to 0.0.23.
- Conformance test IDs and acceptance criteria: `GX-CON-ID-01` (O-02 naming policy fixture) and `GX-CON-STR-01` (O-03 string escape fixture) in the 0.0.23 local re-check, plus the existing Stage 0 suites `GX-CON-POS-01`, `GX-CON-NEG-01`, `GX-CON-AMB-01`, `GX-CON-RT-01`, `GX-CON-CAN-01`; AC-01 of THEMIS-LANG-LDS-001 §20 remains unblocked for the published grammar artifact and grammar determinism evidence (the `tests/grammar/` suites remain Stage A work); AC-12 thresholds remain OPEN under O-15. `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` pass.
- Decisions touched: O-02 and O-03 closed as DECIDED (records DR-LDS-O02 and DR-LDS-O03); O-01 stays DECIDED with its second-review and refinement note; no other decision status changed and no DECIDED row reopened.
- Approval: approver role `maintainer`.

## [0.0.22] - 2026-12-30

Decision-closure release for the V1 source grammar and exact punctuation allowlist, and publication of the V1 grammar artifact under `spec/grammar/`. No implementation exists in this release; no previously DECIDED value changed.

### Added

- Decision record `docs/decisions/DR-LDS-O01.md` (closes O-01 complete source grammar and L-05 exact punctuation allowlist; selects candidate C2 `kw-record-delimited` of Family 1 from the Stage 0 grammar experiment, provisional Stage 0 syntax-only selection pending semantic verification under O-15; one global 13-token ASCII punctuation allowlist `( ) { } , : = -> . [ ] < >` with angle brackets only in type position and word operators; ranking, rubric, conformance and limitations evidence; tie-break rule 2 against C1 at a 3.505 percent cost gap; alternatives C1, C3, C4, C5, C6 and a no-decision alternative; residual open items, limitations, blocked acceptance criteria and owner approval recorded).
- Published V1 grammar artifact under `spec/grammar/` (Document ID `THEMIS-GRAMMAR-001`, version 0.0.22, language version Themis V1 supported subset): `themis-grammar-v1.md`, `themis-grammar-v1.ebnf`, `lexer-allowlist.json`, `canonical-format.md`, `diagnostics.md`, `grammar-reference.md`, `conformance.md` and `conformance.json` (positive, negative, ambiguity, round-trip and canonical determinism suites `GX-CON-POS-01` to `GX-CON-CAN-01`).

### Changed

- `spec/language/themis-language-design-spec.md` §3.2 fixes the 13-token ASCII punctuation allowlist and §3.4 publishes the V1 grammar artifact and records the closure of L-05 and O-01; §18 row L-05 is DECIDED; §19.1 and §20 AC-01 updated; §6.4, §7.2 and §10 token-spelling pointers updated to the grammar decision; revision history adds 0.0.22.
- `spec/architecture/themis-architecture-spec.md` §3.1 records the grammar and punctuation decision and the published grammar artifact; §19 Stage 0 points to the record and artifact; revision history adds 0.0.22.
- `spec/compatibility/versioning-policy.md` §0, §4 and §10 record the closure of L-05 and O-01 and the published grammar artifact; no bump rule changed; revision history adds 0.0.22.
- `spec/documentation-index.md` §3 rows L-05 and O-01 are DECIDED with record DR-LDS-O01; §1.1, §1.2, §2, §7 and §10 updated; version header, release-set line and §1 inventory aligned to 0.0.22; §11 revision history adds 0.0.22.
- `docs/plan/open-decisions.md` rows L-05 and O-01 are DECIDED and the count, domain and gate tables reflect 3 open rows (O-02, O-03 and O-15); `docs/decisions/README.md` records table extended.
- `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md` aligned to release set 0.0.22 and 73 DECIDED and 3 OPEN rows; the feature roadmap records the grammar closure; `README.md` release-set version references aligned to 0.0.22.
- `spec/assurance/themis-assurance-spec.md` and `spec/translation/themis-translation-spec.md` version headers aligned to 0.0.22; the Translation Specification revision history adds 0.0.22.

### Compatibility record

| Field | Value |
|---|---|
| Release-set version | 0.0.22 |
| Date | 2026-12-30 |
| Change class | PATCH (compatible documentation change) |
| Approval | maintainer |

- Release-set version: 0.0.22. Date: 2026-12-30.
- Change class: PATCH (compatible documentation change: closure of two OPEN decisions, publication of the grammar artifact, recorded in a decision record).
- Incompatible changes: none. No specification clause, decision value, public syntax, schema, status or diagnostic was removed or redefined; L-05 and O-01 were OPEN and are now fixed. The selection is provisional on Stage 0 syntax-surface metrics and the semantic verification obligation carries to O-15. No DECIDED row (including L-03) was reopened.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/language/themis-language-design-spec.md` (THEMIS-LANG-LDS-001, §3.2, §3.4, §6.4, §7.2, §10, §18, §19.1, §20, revision history and header); `spec/architecture/themis-architecture-spec.md` (THEMIS-ARCH-LANG-001, §3.1, §19, revision history and header); `spec/compatibility/versioning-policy.md` (THEMIS-VERSION-001, §0, §4, §10, revision history and header); `spec/documentation-index.md` (THEMIS-INDEX-001, §1, §1.1, §1.2, §2, §3, §7, §10, §11, header and release-set line); `spec/grammar/` (THEMIS-GRAMMAR-001, version 0.0.22). The `Version` headers of THEMIS-ASSURANCE-SPEC-001 and THEMIS-TRANSLATION-SPEC-001 are aligned to 0.0.22 with no content change except the Translation revision-history row.
- Conformance test IDs and acceptance criteria: `GX-CON-POS-01`, `GX-CON-NEG-01`, `GX-CON-AMB-01`, `GX-CON-RT-01`, `GX-CON-CAN-01`; AC-01 of THEMIS-LANG-LDS-001 §20 is unblocked for the published grammar artifact and grammar determinism evidence (the `tests/grammar/` suites remain Stage A work); AC-12 thresholds remain OPEN under O-15. `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` pass.
- Decisions touched: L-05 and O-01 closed as DECIDED (record DR-LDS-O01); no other decision status changed and no DECIDED row reopened.
- Approval: approver role `maintainer`.

## [0.0.21] - 2026-12-29

Decision-closure release for the TCTL terminology registry path, owner, versioning, changelog, deprecation and validator test. No implementation exists in this release; no previously DECIDED value changed.

### Added

- Decision record `docs/decisions/DR-TRL-D20.md` (registry at fixed path `spec/tctl/terminology-registry.json`, owner THEMIS-TRANSLATION-SPEC-001 §8.2 and §15; `schema_version` bump under THEMIS-VERSION-001 §5.1: term addition, errata and editorial clarification = PATCH, meaning change, deprecation and removal = MINOR; the conflict with the earlier proposal that term addition increments MINOR resolved in favour of §5.1; registry `changelog` array; deprecated term kept with `status: deprecated` and `deprecated_since`; validator test inside the existing `docs-check` workflow with fixtures `TCTL-V01` to `TCTL-V10`; alternatives, test corpus, `not_applicable` agent task benchmark with reason, implementation cost, correctness and safety analysis recorded).
- `spec/tctl/terminology-registry.json` `path` field and `changelog` array; `schema_version` 0.0.1 to 0.0.2 (PATCH, compatible addition: field addition only, the 50 terms and definitions unchanged); the `owner` field names Section 8.2 and Section 15.

### Changed

- `spec/translation/themis-translation-spec.md` §8.2, §12 and §15 fix the TCTL terminology registry path, owner, versioning, changelog, deprecation and validator test (D-20); §16 revision history adds 0.0.21.
- `spec/compatibility/versioning-policy.md` §4 records the closure of D-20 for the TCTL terminology registry (path, owner and bump rule under §5.1); §5.1 is unchanged; revision history adds 0.0.21.
- `spec/documentation-index.md` §3 row D-20 is DECIDED with its record identifier; §1.1, §7, §10 and §11 updated; version header, release-set line and §1 inventory aligned to 0.0.21.
- `docs/plan/open-decisions.md` row D-20 is DECIDED and the counts, domain and gate tables reflect 5 open rows; `docs/decisions/README.md` records table extended.
- `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md` aligned to release set 0.0.21 and 71 DECIDED and 5 OPEN rows; the feature roadmap records the TCTL registry closure; `README.md` release-set version references aligned to 0.0.21; `docs/repo-organization.md` version 0.0.8.
- Release-set version 0.0.21 in the headers of the six specification documents.

### Compatibility record

- Release-set version: 0.0.21. Date: 2026-12-29.
- Change class: PATCH (compatible documentation change: closure of one OPEN decision, recorded in a decision record).
- Incompatible changes: none. No specification clause, decision value, public syntax, schema, status or diagnostic was removed or redefined; D-20 was OPEN and is now fixed. The registry change adds the `path` field and the `changelog` array and bumps registry `schema_version` 0.0.1 to 0.0.2 as a PATCH compatible addition; the 50 terms and definitions are unchanged. No DECIDED row (including L-03) was reopened.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/translation/themis-translation-spec.md` (THEMIS-TRANSLATION-SPEC-001, §8.2, §12, §15, §16 and header); `spec/documentation-index.md` (THEMIS-INDEX-001, §1, §1.1, §3, §7, §10, §11, header and release-set line); `spec/compatibility/versioning-policy.md` (THEMIS-VERSION-001, §4, revision history and header); `spec/tctl/terminology-registry.json` (`schema_version` 0.0.2). The `Version` headers of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001 and THEMIS-ASSURANCE-SPEC-001 are aligned to 0.0.21 with no content change.
- Conformance test IDs and acceptance criteria: `TCTL-V01` to `TCTL-V10`; the Stage E exit criterion on the TCTL terminology registry and Translation §8.2 are unblocked; the `TCTL-V*` fixtures remain to be run inside the `docs-check` CI workflow once the translator or the extended checker exists. `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` pass.
- Decisions touched: D-20 closed as DECIDED (record DR-TRL-D20); no other decision status changed and no DECIDED row reopened.
- Approval: approver role `maintainer`.

## [0.0.20] - 2026-12-29

Decision-closure release for claim-level review decisions, summary-first report presentation and the deterministic canonical renderer with mechanical TCTL validation. No implementation exists in this release; no previously DECIDED value changed.

### Added

- Decision record `docs/decisions/DR-TRL-D21.md` (review unit is the claim; a review decision references `claim_ids`, `report_content_hash` and `source_revision`; report-level approval is an aggregate of per-claim decisions; a new revision reopens only claims whose proposition or statement, assurance status, evidence references, `tir_hash` or `report_content_hash` changed, with unchanged claims carrying `prior_review_id`; reviewer identity, producer identity and rationale are mandatory; generation or reviewer silence is never approval; reopening is a new append-only record; alternatives, test corpus `REV-01` to `REV-12`, `not_applicable` agent task benchmark with reason and E23/E21/D-19 evidence, implementation cost, correctness and safety analysis recorded).
- Decision record `docs/decisions/DR-TRL-D22.md` (summary-first report with counts by assurance status, domain, severity and coverage before the detail, then a paginated claim list with deterministic ordering and stable cursors; explicit `total_claim_count` and `omitted_claim_count`; no material claim omitted from the canonical structured report; `page_size`, claim limit and show-all expansion path; `large_report_threshold` warning requiring an explicit deeper-report or show-all request; alternatives, test corpus `RPT-01` to `RPT-12`, `not_applicable` agent task benchmark with reason and E23/D-19 evidence, implementation cost, correctness and safety analysis recorded).
- Decision record `docs/decisions/DR-TRL-D24.md` (V1 canonical translator is a deterministic renderer from the structured report IR using versioned templates with `template_id` and `template_version`; no LLM in the authoritative path; every rendered sentence carries `claim_ids` and `template_id`; identical inputs produce an equal `report_content_hash`; optional LLM paraphrase is separate, non-authoritative, anchored to `claim_ids` with `model_config_hash`, gated by TCTL and claim validators and disabled by default; mechanical TCTL checks are errors and undecidable checks are warnings only; alternatives, test corpus `REN-01` to `REN-14` plus E21 and E23, `not_applicable` agent task benchmark with reason and E21/E23/D-19 evidence, implementation cost, correctness and safety analysis recorded).

### Changed

- `spec/translation/themis-translation-spec.md` §3, §5.1, §8.3, §12, §12.1, §13, §14 and §15 fix claim-level review decisions (D-21), summary-first report presentation (D-22) and the deterministic renderer with mechanical TCTL validation (D-24); §14 items 7, 8 and 11 extended; §16 revision history adds 0.0.20.
- `spec/documentation-index.md` §3 rows D-21, D-22 and D-24 are DECIDED with their record identifiers; §7, §10 and §11 updated; version header, release-set line and §1 inventory aligned to 0.0.20.
- `docs/plan/open-decisions.md` rows D-21, D-22 and D-24 are DECIDED and the counts, domain and gate tables reflect 6 open rows; `docs/decisions/README.md` records table extended.
- `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md` aligned to release set 0.0.20 and 70 DECIDED and 6 OPEN rows; the feature roadmap adds Specified (V1) rows for claim-level review decisions, summary-first report presentation and the deterministic canonical renderer; `README.md` release-set version references aligned to 0.0.20; `docs/repo-organization.md` version 0.0.7.
- Release-set version 0.0.20 in the headers of the six specification documents.

### Compatibility record

- Release-set version: 0.0.20. Date: 2026-12-29.
- Change class: PATCH (compatible documentation change: closure of three OPEN decisions, recorded in decision records).
- Incompatible changes: none. No specification clause, decision value, public syntax, schema, status or diagnostic was removed or redefined; D-21, D-22 and D-24 were OPEN and are now fixed. No DECIDED row (including L-03) was reopened.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/translation/themis-translation-spec.md` (THEMIS-TRANSLATION-SPEC-001, §3, §5.1, §8.3, §12, §12.1, §13, §14, §15, §16 and header); `spec/documentation-index.md` (THEMIS-INDEX-001, §1, §3, §7, §10, §11, header and release-set line). The `Version` headers of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001 and THEMIS-VERSION-001 are aligned to 0.0.20 with no content change.
- Conformance test IDs and acceptance criteria: `REV-01` to `REV-12`, `RPT-01` to `RPT-12`, `REN-01` to `REN-14`, `E21`, `E23`; the Stage E exit criteria on claim-level human review records, large-report presentation and deterministic report rendering with mechanical TCTL validation and Translation §14 items 7, 8 and 11 are unblocked; AC-13 remains subject to the published measurements. The `REV-*`, `RPT-*` and `REN-*` fixtures and the E21/E23 measurements remain to be run. `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` pass.
- Decisions touched: D-21, D-22 and D-24 closed as DECIDED (records DR-TRL-D21, DR-TRL-D22 and DR-TRL-D24); no other decision status changed and no DECIDED row reopened.
- Approval: approver role `maintainer`.

## [0.0.19] - 2026-12-29

Decision-closure release for the versioned applicability-rule registry and for the per-profile, per-domain mutation-score threshold policy. No implementation exists in this release; no previously DECIDED value changed.

### Added

- Decision record `docs/decisions/DR-ASR-D14.md` (versioned applicability-rule registry as the normative table of `THEMIS-ASSURANCE-SPEC-001` §4.2 with stable `NA-<domain>-<nnn>` IDs, owner, scope, definition, rule version and deprecation state `active`/`deprecated`/`retired`; every `not_applicable` claim carries `rule_id` and `registry_version` in the claim and its `status_basis`; missing, malformed, unresolvable, deprecated, retired or wrong-version rules fail closed to `unknown` with a `reason_code` and block promotion; registry validated like a public error-code index with no ID reuse, retired entries kept, PATCH bump for a new rule and MINOR bump for a meaning change, deprecated or retired rule; initial V1 registry `0.1.0` with `NA-mem-001`, `NA-life-001`, `NA-cap-001` and `NA-conc-001`; alternatives, test corpus `APR-01` to `APR-14` including negative `not_applicable` claims mapping to `unknown`, `not_applicable` agent task benchmark with reason and E10/E12/E14 evidence, implementation cost, correctness and safety analysis recorded).
- Decision record `docs/decisions/DR-ASR-D15.md` (no single global threshold; per-profile and per-domain thresholds recorded in the `mutation_thresholds` policy map; development does not require mutation evidence and staging/production fail closed without a declared threshold for a gated domain; verifier-rule, TCTL-validator and claim-mapping thresholds strictly higher than any declared application-code threshold; mutation evidence declares `mutation_operator_set` and `equivalent_mutant_policy` with per-mutant exclusion justification and unclassified survivors counted as survived; mutation score is `tested` evidence only and never `proven_static` or proof; thresholds calibrated from the V1 mutation campaign E14 with a `threshold_reference`; V1 runs mutation only on verifier rules, TCTL validator rules and translator claim-mapping rules and whole-codebase mutation is deferred; alternatives, test corpus `MUT-01` to `MUT-16`, `not_applicable` agent task benchmark with reason and E14/E10/E12 evidence, implementation cost, correctness and safety analysis recorded).

### Changed

- `spec/assurance/themis-assurance-spec.md` §4.1, §4.2, §7, §8, §15, §17.1, §17.2, §20 and §21 fix the applicability-rule registry and fail-closed `unknown` binding (D-14) and the mutation threshold, operator-set, equivalent-mutant-policy, calibration, `tested`-only and V1-scope rules (D-15); §4.2 is new.
- `spec/documentation-index.md` §3 rows D-14 and D-15 are DECIDED with their record identifiers; §7 and §11 updated; §10 adds the 0.0.19 change note; version header, release-set line and §1 inventory aligned to 0.0.19.
- `docs/plan/open-decisions.md` rows D-14 and D-15 are DECIDED and the counts, domain and gate tables reflect 9 open rows; `docs/decisions/README.md` records table extended.
- `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md` aligned to release set 0.0.19 and 67 DECIDED and 9 OPEN rows; the feature roadmap mutation and `not_applicable` row is now Specified (V1); `README.md` release-set version references aligned to 0.0.19; `docs/repo-organization.md` version 0.0.6.
- Release-set version 0.0.19 in the headers of the six specification documents.

### Compatibility record

- Release-set version: 0.0.19. Date: 2026-12-29.
- Change class: PATCH (compatible documentation change: closure of two OPEN decisions, recorded in decision records).
- Incompatible changes: none. No specification clause, decision value, public syntax, schema, status or diagnostic was removed or redefined; D-14 and D-15 were OPEN and are now fixed. No DECIDED row (including L-03) was reopened.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/assurance/themis-assurance-spec.md` (THEMIS-ASSURANCE-SPEC-001, §4.1, §4.2, §7, §8, §15, §17.1, §17.2, §20, §21 and header); `spec/documentation-index.md` (THEMIS-INDEX-001, §1, §3, §7, §10, §11, header and release-set line). The `Version` headers of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 are aligned to 0.0.19 with no content change.
- Conformance test IDs and acceptance criteria: `APR-01` to `APR-14`, `MUT-01` to `MUT-16`, `E14`; the Stage E exit criterion on applicability rules, conformance criterion 5 for the `not_applicable` status basis, the Stage E exit criterion on the mutation threshold and conformance criterion 11 for the V1 mutation suite scope are unblocked; AC-03 remains subject to the published metrics. The `APR-*` and `MUT-*` fixtures, the registry validator and the E14 mutation campaign remain to be run. `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` pass.
- Decisions touched: D-14 and D-15 closed as DECIDED (records DR-ASR-D14 and DR-ASR-D15); no other decision status changed and no DECIDED row reopened.
- Approval: approver role `maintainer`.

## [0.0.18] - 2026-12-29

Decision-closure release for the shared canonical JSON serialization profile of claims, reports and related structured artifacts and for the three-state evidence retrieval vocabulary. No implementation exists in this release; no previously DECIDED value changed.

### Added

- Decision record `docs/decisions/DR-TRL-D19.md` (one shared RFC 8785 (JCS) canonical JSON profile for claim, report, TCTL finding, diff, review, promotion policy and promotion decision-record schemas; UTF-8 without BOM, deterministic property order by UTF-16 code units, I-JSON subset with duplicate keys and non-I-JSON input rejected; explicit `schema_version` and `canonicalization_version` with profile identifier `jcs-rfc8785-1`; versioned `{canonicalization_version, hash_algorithm, digest}` hash record with SHA-256 default and BLAKE3 allowed; `report_content_hash` excludes `generation_timestamp` and `rendering_metadata` before canonicalization; strict closed-world schema evolution with `schema_version` bumps; TIR stays deterministic CBOR under DR-ARCH-D01 and the JCS TIR projection is review-only; alternatives, test corpus `CJS-01` to `CJS-14`, `not_applicable` agent task benchmark with reason and E12 evidence, implementation cost, correctness and safety analysis recorded).
- Decision record `docs/decisions/DR-TRL-D23.md` (three-state evidence retrieval vocabulary `present`, `unretrievable` and `absent` with `retrieval_status` and `retrieval_attempt` carrying `attempted_at`, `error_class` and `retry_after`; `present` is a hash-verified retrieval fact, not a validation; both non-present states block promotion when mandatory under fail-closed policy and are never reported as validated or as `present`; `unretrievable` and `absent` are never interchanged; retry escalation keeps `unretrievable` and never flips to `absent`; evidence health and retrieval status stay separate from the eight assurance statuses and the staleness states; alternatives, test corpus `EVS-01` to `EVS-12`, `not_applicable` agent task benchmark with reason and E10/E12 evidence, implementation cost, correctness and safety analysis recorded).

### Changed

- `spec/translation/themis-translation-spec.md` §5, §5.2, §5.3, §7, §12 and §15 fix the canonical JSON serialization profile and the three-state evidence retrieval vocabulary (D-19 and D-23); §16 revision history adds 0.0.18.
- `spec/documentation-index.md` §3 rows D-19 and D-23 are DECIDED with their record identifiers; §1.1, §7, §10 and §11 updated; version header, release-set line and §1 inventory aligned to 0.0.18.
- `docs/plan/open-decisions.md` rows D-19 and D-23 are DECIDED and the counts, domain and gate tables reflect 11 open rows; `docs/decisions/README.md` records table extended.
- `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md` aligned to release set 0.0.18 and 65 DECIDED and 11 OPEN rows; `README.md` release-set version references aligned to 0.0.18; `docs/repo-organization.md` version 0.0.5.
- Release-set version 0.0.18 in the headers of the six specification documents.

### Compatibility record

- Release-set version: 0.0.18. Date: 2026-12-29.
- Change class: PATCH (compatible documentation change: closure of two OPEN decisions, recorded in decision records).
- Incompatible changes: none. No specification clause, decision value, public syntax, schema, status or diagnostic was removed or redefined; D-19 and D-23 were OPEN and are now fixed. No DECIDED row (including L-03) was reopened.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/translation/themis-translation-spec.md` (THEMIS-TRANSLATION-SPEC-001, §5, §5.2, §5.3, §7, §12, §15, §16 and header); `spec/documentation-index.md` (THEMIS-INDEX-001, §1, §1.1, §3, §7, §10, §11, header and release-set line). The `Version` headers of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001 and THEMIS-VERSION-001 are aligned to 0.0.18 with no content change.
- Conformance test IDs and acceptance criteria: `CJS-01` to `CJS-14`, `EVS-01` to `EVS-12`, `E12`; AC-13, the Stage E exit criterion on report serialization and the claim/report hash precondition, the Stage E exit criterion on unavailable versus nonexistent evidence, the translation §7 rule and the assurance evidence retrieval fields of §8 are unblocked. The `CJS-*` fixtures and the `EVS-*` negative retrieval fixtures remain to be run. `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` pass.
- Decisions touched: D-19 and D-23 closed as DECIDED (records DR-TRL-D19 and DR-TRL-D23); no other decision status changed and no DECIDED row reopened.
- Approval: approver role `maintainer`.

## [0.0.17] - 2026-12-29

Decision-closure release for the three graded promotion profiles and the promotion policy, decision-record, append-only audit and signing schemas. No implementation exists in this release; no previously DECIDED value changed.

### Added

- Decision record `docs/decisions/DR-ASR-D07.md` (three graded promotion profiles named `development`, `staging` and `production` expressed in the §17.1 policy schema; development requires the §5.1 static checks, the required tests and an L1 provenance record; staging adds independent verifier evidence for the §5.2 obligation set, a per-domain mutation threshold declared in the policy and signed L2 provenance; production adds every assumption in scope accepted under §12, a TCB manifest with its hash bound into the assurance package and every non-base entry validated or accepted, an L3 provenance target with declared gaps carrying reviewer acceptance, and one human reviewer distinct from the author; the single `default` profile is withdrawn and the engine rejects `default` and unknown names; no DO-178C, IEC 61508 or ISO 26262 level is imported; a profile adds rules but never waives a blocking default rule; production independence is capped at the independent verifier and one human reviewer; alternatives, test corpus `POL-01` to `POL-13`, `not_applicable` agent task benchmark with reason and E10/E11/E12/E14/E25 evidence, implementation cost, correctness and safety analysis recorded).
- Decision record `docs/decisions/DR-ASR-D08.md` (one versioned closed-world canonical JSON schema family for the promotion policy and the promotion decision record, each carrying `schema_version` and `canonicalization_version`; the policy and decision-record fields; the per-rule outcomes `satisfied`, `violated`, `unknown` and `not_applicable`, with `allow` only when every mandatory rule is satisfied; the hash and signing input excludes `signatures` and is computed over canonical bytes; the append-only audit store keyed by `decision_id` with a correction record naming the superseded `decision_id`; TUF-style role-separated threshold signing with an offline root and no Sigstore keyless signing in V1; the policy engine stays separate from the compiler and the translator; alternatives, test corpus `PDS-01` to `PDS-14`, `not_applicable` agent task benchmark with reason and E10/E11/E12/E25 evidence, implementation cost, correctness and safety analysis recorded).

### Changed

- `spec/assurance/themis-assurance-spec.md` §17, §17.1 and §17.2 fix the fail-closed promotion policy, the policy and decision-record schemas, the append-only audit store, the signing rules and the three graded promotion profiles with the independence cap and the no-level-import rule (D-07 and D-08); §20 item 9 names the profiles and per-rule outcomes; §21 O-5 and O-6 record the closures.
- `spec/architecture/themis-architecture-spec.md` §5.8, §23.1 OD-07 and §24 record the closure of D-07 and D-08.
- `spec/documentation-index.md` §3 rows D-07 and D-08 are DECIDED with their record identifiers; §1.1, §7, §10 and §11 updated; version header, release-set line and §1 inventory aligned to 0.0.17.
- `docs/plan/open-decisions.md` rows D-07 and D-08 are DECIDED and the counts, domain and gate tables reflect 13 open rows; `docs/decisions/README.md` records table extended.
- `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md` aligned to release set 0.0.17 and 63 DECIDED and 13 OPEN rows; `README.md` release-set version references aligned to 0.0.17; `docs/repo-organization.md` version 0.0.4.
- Release-set version 0.0.17 in the headers of the six specification documents.

### Compatibility record

- Release-set version: 0.0.17. Date: 2026-12-29.
- Change class: PATCH (compatible documentation change: closure of two OPEN decisions, recorded in decision records).
- Incompatible changes: none. No specification clause, decision value, public syntax, schema, status or diagnostic was removed or redefined; D-07 and D-08 were OPEN and are now fixed. No DECIDED row (including L-03) was reopened.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/assurance/themis-assurance-spec.md` (THEMIS-ASSURANCE-SPEC-001, §17, §17.1, §17.2, §20 item 9, §21 O-5 and O-6); `spec/architecture/themis-architecture-spec.md` (THEMIS-ARCH-LANG-001, §5.8, §23.1 OD-07, §24); `spec/documentation-index.md` (THEMIS-INDEX-001, §1.1, §3, §7, §10, §11, header and §1). The `Version` headers of THEMIS-LANG-LDS-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 are aligned to 0.0.17 with no content change.
- Conformance test IDs and acceptance criteria: `POL-01` to `POL-13`, `PDS-01` to `PDS-14`, `E12`; the Stage E exit criterion on the promotion policy and conformance criterion 9 of THEMIS-ASSURANCE-SPEC-001 §20 are unblocked. The `POL-*` suite, the negative policy matrix, the `PDS-*` contract tests, the schema, canonicalization, audit and signing fixtures and the E12 measurements remain to be run. `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` pass.
- Decisions touched: D-07 and D-08 closed as DECIDED (records DR-ASR-D07 and DR-ASR-D08); no other decision status changed and no DECIDED row reopened.
- Approval: approver role `maintainer`.

## [0.0.16] - 2026-12-29

Public documentation release: landing page, feature roadmap and technical roadmap. No implementation exists in this release; no decision status and no normative clause changed.

### Added

- `docs/landing.md` — public landing page: what Themis Lang is, the six normative documents at release set 0.0.16, the ecosystem policies and decision records, the locked design positions with their sources, and the starting links (Documentation Index, feature roadmap, technical roadmap, Discussions, Issues, Security advisories).
- `docs/feature-roadmap.md` — public feature roadmap in user language with the status values `Specified (V1)`, `Open decision`, `Post-V1` and `Not planned for V1`; each capability row names the specification section, decision record or build plan section that states it, and the page states that no compiler, runtime or implementation exists yet.
- `docs/technical-roadmap.md` — public technical roadmap: stage gates GATE-01 to GATE-12 with short exit conditions and status read from the build plan, the decision gate counts measured from `spec/documentation-index.md` §3 at HEAD (76 register rows: 61 `DECIDED`, 15 `OPEN`) and links to the planning documents.

### Changed

- `spec/documentation-index.md` §1.2 lists `docs/landing.md`, `docs/feature-roadmap.md` and `docs/technical-roadmap.md` as supporting documentation; §10 and §11 record the change; the version header, release-set line and §1 inventory are aligned to 0.0.16.
- Release-set version 0.0.16 in the headers of all six specification documents.
- `docs/repo-organization.md` version 0.0.3: repository layout and path inventory add the landing page, the feature roadmap and the technical roadmap; the `docs/` description and the specification set version reference are aligned.
- `docs/documentation-style.md` version 0.0.2: the §6 review checklist adds an item for the `**Release set:**` and `**Updated:**` lines of landing and roadmap pages.
- `README.md`: the supporting documentation table adds the landing page, the feature roadmap and the technical roadmap; the release-set version references are aligned to 0.0.16.

### Compatibility record

- Release-set version: 0.0.16. Date: 2026-12-29.
- Change class: PATCH (compatible documentation change: public pages added and the release set bumped; no specification clause, decision value, public syntax, schema, status or diagnostic changed).
- Incompatible changes: none. No decision row changed status: the register holds 61 `DECIDED` and 15 `OPEN` rows before and after this release. No `DECIDED` row (including L-03) was reopened.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/documentation-index.md` (THEMIS-INDEX-001, §1.2, §10, §11, header and §1). The `Version` headers of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 are aligned to 0.0.16 with no content change.
- Conformance test IDs and acceptance criteria: no conformance test ID or acceptance criterion is affected; `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` pass.
- Decisions touched: none.
- Supporting documents changed: `docs/repo-organization.md` (0.0.2 to 0.0.3); `docs/documentation-style.md` (0.0.1 to 0.0.2); `README.md`.
- Approval: approver role `maintainer`.

## [0.0.15] - 2026-12-29

Decision-closure release for domain 9 error-path coverage over TIR path IDs and the proof-carrying split for `proven_static`. No implementation exists in this release; no previously DECIDED value changed.

### Added

- Decision record `docs/decisions/DR-ASR-D16.md` (domain 9 error-path coverage as a countable set over TIR path IDs in six categories — Result and Option failure-return edges, cancellation checkpoint edges, sibling-cancellation delivery, timeout-induced failure, cleanup-failure paths and abnormal termination paths; a claim cites `covered_path_ids` and `uncovered_path_ids` with per-category counts and not a percentage alone; cancellation and cleanup paths are mandatory coverage; the definition is bound to LDS §7.2 and TIR-09/TIR-10 and computed from canonical TIR without trusting the compiler; alternatives, test corpus `EPC-*`, `not_applicable` agent task benchmark with reason and E7 evidence, implementation cost, correctness and safety analysis recorded).
- Decision record `docs/decisions/DR-ASR-D17.md` (proof-carrying split: an untrusted producer emits a proof object and a small independent checker checks it against a fixed logic; `status_basis` records `proof_logic_name`, `proof_logic_version`, `proof_object_format`, `proof_object_format_version`, `checker_id` and `checker_version`; the checker kernel is a TCB member with logic and format versions; V1 claims `proven_static` only where a real checker exists and passed the negative-proof tests, all else `checked_static`, `tested` or `unknown`; an SMT certificate path puts the SMT checker and theory axioms in the TCB and labels bounded results `checked_static`, never `proven_static`; proof fields stay opaque until the checker prototype passes negative-proof tests; alternatives, test corpus `PROOF-*`, `not_applicable` agent task benchmark with reason and E25/E10/E11/E12/E14 evidence, implementation cost, correctness and safety analysis recorded).

### Changed

- `spec/assurance/themis-assurance-spec.md` §4.1 adds the proof-carrying `status_basis` fields and the D-17 proof-carrying split, gating, SMT-label and opaque-field rules; §6 fixes domain 9 coverage over TIR path IDs with covered and uncovered lists and mandatory cancellation and cleanup coverage (D-16); §11 records the proof-checker kernel with logic and format versions and the SMT checker and theory axioms where that path is used (D-17); §12 records logic and theory assumptions for a proof path; §21 O-9 records the closure of D-16.
- `spec/documentation-index.md` §3 rows D-16 and D-17 are DECIDED with their record identifiers; §1.1 claim and evidence schema row, §7 and §10 updated; version header, release-set line and §1 inventory aligned to 0.0.15.
- `docs/plan/open-decisions.md` rows D-16 and D-17 are DECIDED and the counts, domain and gate tables reflect 15 open rows; `docs/decisions/README.md` records table extended.
- Release-set version 0.0.15 in the headers of all six specification documents.

### Compatibility record

- Release-set version: 0.0.15. Date: 2026-12-29.
- Change class: PATCH (compatible documentation change: closure of two OPEN decisions, recorded in decision records).
- Incompatible changes: none. No specification clause, decision value, public syntax, schema, status or diagnostic was removed or redefined; D-16 and D-17 were OPEN and are now fixed. No DECIDED row (including L-03) was reopened.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/assurance/themis-assurance-spec.md` (THEMIS-ASSURANCE-SPEC-001, §4.1, §6, §11, §12, §21 O-9); `spec/documentation-index.md` (THEMIS-INDEX-001, revision-history row 0.0.15, §1.1, §3, §7, §10, header and §1). The `Version` headers of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 are aligned to 0.0.15 with no content change.
- Conformance test IDs and acceptance criteria: `EPC-01` to `EPC-12`, `PROOF-01` to `PROOF-08`, `E7`, `E25`; the domain 9 error-path coverage obligation of THEMIS-ASSURANCE-SPEC-001 §6, the O-9 closure, the `status_basis` proof fields of §4.1, the proof-checker kernel TCB entry of §11, the Stage E exit criterion on coverage reporting, the Stage E criterion on distinct proof evidence and conformance criterion 5 of THEMIS-ASSURANCE-SPEC-001 §20 are unblocked. `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` pass.
- Decisions touched: D-16 and D-17 closed as DECIDED (records DR-ASR-D16 and DR-ASR-D17); no other decision status changed.
- Approval: approver role `maintainer`.

## [0.0.14] - 2026-12-29

Decision-closure release for the per-pass preservation contract of critical compiler passes and the per-profile trusted computing base composition. No implementation exists in this release; no previously DECIDED value changed.

### Added

- Decision record `docs/decisions/DR-ARCH-D05.md` (per-pass preservation contract for critical TIR-to-TIR passes: mandatory differential execution against the reference TIR evaluator on the frozen corpus; bounded SMT translation validation Alive2-style where a validator exists; TIR-to-LLVM lowering and LLVM passes as explicit TCB members; alive-tv in CI as an evidence kind distinct from proof; every uncovered pass named in the TCB manifest; no fully verified compiler such as CompCert or CakeML in V1; alternatives, test corpus `PRES-*`, `not_applicable` agent task benchmark with reason and E11 evidence, implementation cost, correctness and safety analysis recorded).
- Decision record `docs/decisions/DR-ASR-D06.md` (minimal explicit TCB per assurance profile: canonical TIR decoder, independent verifier, proof-checker kernel where used, policy engine, decision-record emitter, uncovered compiler passes and the runtime-evolution components of DR-ARCH-D13 — module loader, generation-ID allocator, reachability registry, migration-contract validator and supervisor; development profile may carry unvalidated passes and the pinned LLVM toolchain in the TCB, staging and production validate or explicitly accept each entry; host toolchain, LLVM pin, seed compiler, OS, hardware and crypto as assumption records with provenance; published TCB manifest with identity, version, content hash, role and justification and its hash bound into the assurance package; the compiler is never authoritative for its own claims; alternatives, test corpus `TCB-*`, `not_applicable` agent task benchmark with reason and E11/E12/E19/E20 evidence, implementation cost, correctness and safety analysis recorded).

### Changed

- `spec/architecture/themis-architecture-spec.md` §6.3 fixes the per-pass preservation contract (mandatory differential execution, bounded SMT translation validation where a validator exists, TIR-to-LLVM lowering and LLVM passes as explicit TCB members, alive-tv in CI as an evidence kind distinct from proof, uncovered passes named in the TCB manifest, no fully verified compiler in V1); §19 Stage C, §23.1 OD-04 and §23.3 record the closure of D-05 and D-06; revision-history row 0.0.14 added.
- `spec/assurance/themis-assurance-spec.md` §10 binds critical compiler transformations to the D-05 per-pass preservation contract; §11 fixes the per-profile TCB composition, the development/staging/production profile rules, assumption records for host toolchain, LLVM pin, seed compiler, OS, hardware and crypto, the TCB manifest fields and the rule that the compiler is never authoritative for its own claims; §21 O-4 and O-10 record the closure of D-06 and D-05.
- `spec/documentation-index.md` §3 rows D-05 and D-06 are DECIDED with their record identifiers; §1.1 TCB artifact row, §7 and §10 updated; version header, release-set line and §1 inventory aligned to 0.0.14.
- `docs/plan/open-decisions.md` rows D-05 and D-06 are DECIDED and the counts, domain and gate tables reflect 17 open rows; `docs/decisions/README.md` records table extended.
- Release-set version 0.0.14 in the headers of all six specification documents.

### Compatibility record

- Release-set version: 0.0.14. Date: 2026-12-29.
- Change class: PATCH (compatible documentation change: closure of two OPEN decisions, recorded in decision records).
- Incompatible changes: none. No specification clause, decision value, public syntax, schema, status or diagnostic was removed or redefined; D-05 and D-06 were OPEN and are now fixed. No DECIDED row (including L-03) was reopened.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/architecture/themis-architecture-spec.md` (THEMIS-ARCH-LANG-001, revision-history row 0.0.14, §6.3, §19, §23.1, §23.3, §24); `spec/assurance/themis-assurance-spec.md` (THEMIS-ASSURANCE-SPEC-001, §10, §11, §21 O-4 and O-10); `spec/documentation-index.md` (THEMIS-INDEX-001, revision-history row 0.0.14, §1.1, §3, §7, §10, header and §1). The `Version` headers of THEMIS-LANG-LDS-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 are aligned to 0.0.14 with no content change.
- Conformance test IDs and acceptance criteria: `PRES-01` to `PRES-09`, `TCB-BASE-01`, `TCB-RT-01`, `TCB-DEV-01`, `TCB-STG-01`, `TCB-PRD-01`, `TCB-DELTA-01`, `TCB-MAN-01`, `TCB-HASH-01`, `TCB-ASM-01`, `TCB-AUTH-01`, `TCB-SIZE-01`, `E11`, `E12`, `E19`, `E20`; the Stage C exit criterion on preservation, the Stage E exit criterion on TCB reporting, AC-07 and conformance criterion 8 of THEMIS-ASSURANCE-SPEC-001 §20 are unblocked. `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` pass.
- Decisions touched: D-05 and D-06 closed as DECIDED (records DR-ARCH-D05 and DR-ASR-D06); no other decision status changed.
- Approval: approver role `maintainer`.

## [0.0.13] - 2026-12-29

Decision-closure release for the VM bytecode format and the compiler/verifier obligation split. No implementation exists in this release; no previously DECIDED value changed.

### Added

- Decision record `docs/decisions/DR-ARCH-D02.md` (Themis VM bytecode: typed bytecode with structured control flow, validated at load time, deterministic semantics and a specification owned independently of the native backend; V1 typed stack-based instruction set on the WebAssembly validation model with register allocation internal to the VM; versioned container sections/chunks with optional strippable debug chunks; decoder and validator in the TCB; generation identity on every bytecode module for safe reclamation consistent with DR-ARCH-D13; VM reused as candidate sandbox and differential oracle with the reference evaluator; alternatives, test corpus `VM-*`, `not_applicable` agent task benchmark with reason and E9 evidence, implementation cost, correctness and safety analysis recorded).
- Decision record `docs/decisions/DR-ASR-D03.md` (compiler performs the full §5.1 static checks; independent verifier re-derives a closed declared V1 obligation set from canonical TIR — structural/canonical validity, ownership, lifetime/region, effect inclusion, capability/authority, exhaustiveness, ABI-contract — with type re-checking only where cheap and complete; partial or out-of-fragment analysis reported `unknown`/`unsupported` and never `absent`; differential comparison recorded where both sides check; verifier result authoritative and a compiler assertion never accepted; alternatives, test corpus `VER-*` with the 4-cell absent/partial/unsupported/unknown matrix, `not_applicable` agent task benchmark with reason and E10 evidence, implementation cost, correctness and safety analysis recorded).

### Changed

- `spec/architecture/themis-architecture-spec.md` §8.2 fixes the verified VM bytecode model and §8.3 binds JIT to load-time-validated bytecode or verified TIR; §5.5 and §23.1 record the closure of D-03; revision-history row 0.0.13 added.
- `spec/assurance/themis-assurance-spec.md` §5.2 fixes the closed V1 verifier obligation matrix with per-row compiler check, verifier re-derivation, evidence type and comparison, and the `unknown`/`unsupported` never `absent` and verifier-authoritative rules; §21 O-2 records the closure of D-03.
- `spec/documentation-index.md` §3 rows D-02 and D-03 are DECIDED with their record identifiers; §7 and §10 updated; version header, release-set line and §1 inventory aligned to 0.0.13.
- `docs/plan/open-decisions.md` rows D-02 and D-03 are DECIDED and the counts, domain and gate tables reflect 19 open rows; `docs/decisions/README.md` records table extended.
- Release-set version 0.0.13 in the headers of all six specification documents.

### Compatibility record

- Release-set version: 0.0.13. Date: 2026-12-29.
- Change class: PATCH (compatible documentation change: closure of two OPEN decisions, recorded in decision records).
- Incompatible changes: none. No specification clause, decision value, public syntax, schema, status or diagnostic was removed or redefined; D-02 and D-03 were OPEN and are now fixed. No DECIDED row (including L-03) was reopened.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/architecture/themis-architecture-spec.md` (THEMIS-ARCH-LANG-001, revision-history row 0.0.13, §8.2, §8.3, §5.5, §23.1, §24); `spec/assurance/themis-assurance-spec.md` (THEMIS-ASSURANCE-SPEC-001, §5.2, §21 O-2); `spec/documentation-index.md` (THEMIS-INDEX-001, revision-history row 0.0.13, §3, §7, §10, header and §1). The `Version` headers of THEMIS-LANG-LDS-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 are aligned to 0.0.13 with no content change.
- Conformance test IDs and acceptance criteria: `VM-DEC-01`, `VM-DEC-02`, `VM-VAL-01`, `VM-VAL-02`, `VM-SEC-01`, `VM-DBG-01`, `VM-GEN-01`, `VM-DIFF-01`, `VM-FUZZ-01`, `VM-OBJ-01`, `VER-STR-01`, `VER-OWN-01`, `VER-LIFE-01`, `VER-EFF-01`, `VER-CAP-01`, `VER-EXH-01`, `VER-ABI-01`, `VER-CELL-01`, `VER-DIFF-01`, `VER-AUTH-01`, `VER-NOTRUST-01`, `VER-COST-01`, `E9`, `E10`, `E11`, `E18`; AC-07, AC-09, AC-10 and the Stage B and Stage C obligations are unblocked. `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` pass.
- Decisions touched: D-02 and D-03 closed as DECIDED (records DR-ARCH-D02 and DR-ASR-D03); no other decision status changed.
- Approval: approver role `maintainer`.

## [0.0.12] - 2026-12-29

Decision-closure release for capabilities and authority. No implementation exists in this release; no previously DECIDED value changed.

### Added

- Decision record `docs/decisions/DR-LDS-O13.md` (capability grant, attenuation and revocation model: capabilities as linear values passed explicitly with no ambient authority — consumed exactly once, not duplicable and not acquirable from thin air; every grant originating at a declared boundary with an origin grant traceable through a derivation record recorded in canonical TIR and re-derivable by the independent verifier; attenuation minting a new capability that records the parent link and a rights subset, seL4-style, with rights never a superset and implicit narrowing, implicit re-acquisition or rights widening rejected; revocation lexically scoped in V1 with a capability not outliving its grant region and runtime revocation on the derivation tree deferred to post-V1 with in-flight-operation semantics stated as a post-V1 obligation; process control, FFI and devices granted only as non-attenuable root grants carrying an explicit audit marker, with capability safety ending at the host boundary; interaction with DR-LDS-O09 — a capability value is a linear value, no destructor cleanup or revocation is promised on the abort path and a panic site reachable while a capability value is live is a compile-time error; effect sets stay explicit with call-site inclusion and no handler is added; alternatives, test corpus `CAP-*`, agent task benchmark on the E18 obligation pilot with authority-flow negative fixtures, implementation cost, threat model and in-flight revocation analysis recorded).

### Changed

- `spec/language/themis-language-design-spec.md` §8.2 fixes linear capability values, the declared-boundary origin grant, explicit attenuation with a derivation record and rights subset, lexically scoped revocation in V1, non-attenuable root grants with an audit marker for process control, FFI and devices, the DR-LDS-O09 interaction and the TIR derivation/audit fields; §19.1 marks O-13 as DECIDED with its record; revision-history row 0.0.12 added.
- `spec/documentation-index.md` §3 row O-13 is DECIDED with its record identifier; §7 and §10 updated; version header, release-set line and §1 inventory aligned to 0.0.12.
- `docs/plan/open-decisions.md` row O-13 is DECIDED and the counts, domain and gate tables reflect 21 open rows; `docs/decisions/README.md` records table extended.
- Release-set version 0.0.12 in the headers of all six specification documents; only the Language Design Specification and the Documentation Index carry content changes.

### Compatibility record

- Release-set version: 0.0.12. Date: 2026-12-29.
- Change class: PATCH (compatible documentation change: closure of an OPEN decision, recorded in a decision record).
- Incompatible changes: none. No specification clause, decision value, public syntax, schema, status or diagnostic was removed or redefined; O-13 was OPEN and is now fixed. The exact token spelling of capability, grant, attenuation and root-grant forms stays with the OPEN grammar decision O-01, D-03 (verifier obligation division) remains OPEN, and no DECIDED row (including L-03) was reopened.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/language/themis-language-design-spec.md` (THEMIS-LANG-LDS-001, revision-history row 0.0.12, §8.2, §19.1); `spec/documentation-index.md` (THEMIS-INDEX-001, revision-history row 0.0.12, §3, §7, §10, header and §1). The `Version` headers of THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 are aligned to 0.0.12 with no content change; ARCH, ASSUR and TRANSLATION content is not edited.
- Conformance test IDs and acceptance criteria: `CAP-GRANT-01`, `CAP-LINEAR-01`, `CAP-NO-AMBIENT-01`, `CAP-ATTEN-01`, `CAP-DERIV-01`, `CAP-REVOKE-01`, `CAP-ROOT-01`, `CAP-AUDIT-01`, `CAP-PANIC-01`, `CAP-COVERAGE-01`, `SUB-CAP-01`, `E18`; AC-04 and the Stage B safety-foundation obligation of THEMIS-LANG-LDS-001 §20 are unblocked; D-16 remains OPEN. `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` pass.
- Decisions touched: O-13 closed as DECIDED (record DR-LDS-O13); no other decision status changed.
- Approval: approver role `maintainer`.

## [0.0.11] - 2026-12-29

Decision-closure release for structured concurrency and the memory model. No implementation exists in this release; no previously DECIDED value changed.

### Added

- Decision records `docs/decisions/DR-LDS-O10.md` (one structured scope/task-group construct as the only task-creation form in the verified subset with explicit child spawn inside the scope block, join at scope exit, failure policy and timeout declared in syntax, cooperative cancellation through an explicit token threaded in effects/capabilities and delivered only at declared cancellation checkpoints with language-defined cleanup, detached tasks excluded — a task that must outlive its lexical scope requires a declared unverified boundary or a reified named scope object, long-lived agent tasks and hot-reload may use a reified named scope per THEMIS-ARCH-LANG-001 §11.3, scope tree recorded in TIR, exact token spelling left with grammar decision O-01 under L-03) and `DR-LDS-D04.md` (repaired RC11-style axiomatic memory model with the DRF-SC contract, racy non-atomic access rejected rather than given semantics, two-tier atomic ordering with `SeqCst`/`Acquire`/`Release`/`AcqRel` in the safe subset and `Relaxed` opt-in only in a declared low-level subset with litmus/model-check evidence, full C++11 ordering set and original C++11 axioms rejected, Tree Borrows aliasing family named with model and version in the TCB and aligned per optimizer pass, shared references immutable unless a declared interior-mutability marker and unique references exclusive, Send/Sync-like task-boundary classification re-derivable from TIR, evidence labelled by kind with bounded model checking and dynamic tools as test evidence only).

### Changed

- `spec/language/themis-language-design-spec.md` §10 adds §10.1 to §10.3 fixing the structured task scope, the memory model and two-tier atomic ordering, and the aliasing model, references and task-boundary classification; §19.1 marks O-10 as DECIDED and §19.2 marks D-04 as DECIDED with their records; revision-history row 0.0.11 added.
- `spec/documentation-index.md` §3 rows O-10 and D-04 are DECIDED with their record identifiers; §7, §10 and §11 updated; version header, release-set line and §1 inventory aligned to 0.0.11.
- `docs/plan/open-decisions.md` rows O-10 and D-04 are DECIDED and the counts, domain and gate tables reflect 22 open rows; `docs/decisions/README.md` records table extended.
- Release-set version 0.0.11 in the headers of all six specification documents; only the Language Design Specification and the Documentation Index carry content changes.

### Compatibility record

- Release-set version: 0.0.11. Date: 2026-12-29.
- Change class: PATCH (compatible documentation change: closure of OPEN decisions, recorded in decision records).
- Incompatible changes: none. No specification clause, decision value, public syntax, schema, status or diagnostic was removed or redefined; the two decisions were OPEN and are now fixed. The exact token spelling of the scope, spawn, failure-policy, timeout and checkpoint forms and of the atomic ordering annotations stays with the OPEN grammar decision O-01, and no DECIDED row (including L-03) was reopened.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/language/themis-language-design-spec.md` (THEMIS-LANG-LDS-001, revision-history row 0.0.11, §10.1 to §10.3, §19.1, §19.2); `spec/documentation-index.md` (THEMIS-INDEX-001, revision-history row 0.0.11, §3, §7, §10, header and §1). The `Version` headers of THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 are aligned to 0.0.11 with no content change; ARCH, ASSUR and TRANSLATION content is not edited.
- Conformance test IDs and acceptance criteria: `TASK-SCOPE-01`, `TASK-JOIN-01`, `TASK-POLICY-01`, `TASK-CANCEL-01`, `TASK-CHECKPOINT-01`, `TASK-CLEANUP-01`, `TASK-NO-DETACH-01`, `TASK-BOUNDARY-01`, `TASK-REIFIED-01`, `TASK-TIR-01`, `MM-DRFSC-01`, `MM-RACE-01`, `MM-TIER-01`, `MM-LITMUS-01`, `MM-MODEL-01`, `MM-ALIAS-01`, `MM-ALIAS-02`, `MM-SYNC-01`, `MM-EVID-01`, `MM-OPT-01`, `MM-FFI-01`, `E6`, `E18`; AC-03 and AC-10 and the Stage B safety-foundation obligations of THEMIS-LANG-LDS-001 §20 are unblocked. `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` pass.
- Decisions touched: O-10 and D-04 closed as DECIDED (records DR-LDS-O10, DR-LDS-D04); no other decision status changed.
- Approval: approver role `maintainer`.

## [0.0.10] - 2026-12-29

Decision-closure release for the error model. No implementation exists in this release; no previously DECIDED value changed.

### Added

- Decision records `docs/decisions/DR-LDS-O07.md` (postfix propagation operator accepted only on `Result<T,E>` and `Option<T>` inside a function whose declared result type matches; TIR desugaring to an explicit match with exactly one named conversion node on the failure path and a failure-path record per branch; no operator on `ControlFlow`/`Poll` or other types in V1; token spelling left with grammar decision O-01 under L-03), `DR-LDS-O08.md` (error conversion as a declared conversion relation expressed as a trait/interface constraint under the DR-LDS-O04 coherence model, checked at the conversion site and recorded in TIR as one explicit conversion node whose relation identifier enters the canonical TIR hash; no blanket implicit `From::from`; no implicit transitive chains; failure-path-only conversion) and `DR-LDS-O09.md` (closed panic classification of exactly three classes — invariant violation, resource exhaustion, explicit abort; abort as default termination behavior with no destructor cleanup and no linear value or capability release on the panic path; unwind only as a declared opt-in boundary contract; panic never on the ordinary `Result`/`Option` channel; a panic site reachable while a linear value or capability is live is a compile-time error under strict option (b); every panic site and runtime check carries a declared termination behavior and a traceable identifier; module/FFI abort coherence rule).

### Changed

- `spec/language/themis-language-design-spec.md` §7.2 fixes the propagation, conversion and panic/termination rules and references the ASSUR §5.1 cleanup-path obligation in the O-09 record without editing ASSUR; §19.1 marks O-07, O-08 and O-09 as DECIDED with their records; revision-history row 0.0.10 added.
- `spec/documentation-index.md` §3 rows O-07, O-08 and O-09 are DECIDED with their record identifiers; §7, §10 and §11 updated; version header, release-set line and §1 inventory aligned to 0.0.10.
- `docs/plan/open-decisions.md` rows O-07, O-08 and O-09 are DECIDED and the counts, domain and gate tables reflect 24 open rows; `docs/decisions/README.md` records table extended.
- Release-set version 0.0.10 in the headers of all six specification documents; only the Language Design Specification and the Documentation Index carry content changes.

### Compatibility record

- Release-set version: 0.0.10. Date: 2026-12-29.
- Change class: PATCH (compatible documentation change: closure of OPEN decisions, recorded in decision records).
- Incompatible changes: none. No specification clause, decision value, public syntax, schema, status or diagnostic was removed or redefined; the three decisions were OPEN and are now fixed. The exact token spelling of the postfix propagation operator stays with the OPEN grammar decision O-01, and no DECIDED row (including L-03) was reopened.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/language/themis-language-design-spec.md` (THEMIS-LANG-LDS-001, revision-history row 0.0.10, §7.2, §19.1); `spec/documentation-index.md` (THEMIS-INDEX-001, revision-history row 0.0.10, §3, §7, §10, header and §1). The `Version` headers of THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 are aligned to 0.0.10 with no content change.
- Conformance test IDs and acceptance criteria: `PROP-RES-01`, `PROP-TYPE-01`, `PROP-MATCH-01`, `PROP-DESUGAR-01`, `PROP-NODE-01`, `PROP-FAILPATH-01`, `PROP-SPAN-01`, `CONV-DECL-01`, `CONV-MISSING-01`, `CONV-AMBIG-01`, `CONV-NO-BLANKET-01`, `CONV-NO-CHAIN-01`, `CONV-NODE-01`, `CONV-SITE-01`, `PAN-CLASS-01`, `PAN-ABORT-01`, `PAN-UNWIND-01`, `PAN-NO-RESULT-01`, `PAN-LINEAR-01`, `PAN-CLEANUP-01`, `PAN-BOUNDARY-01`, `PAN-RTCHECK-01`, `E18`; AC-06 and the Stage B error-model obligations of THEMIS-LANG-LDS-001 §20 are unblocked. `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` pass.
- Decisions touched: O-07, O-08 and O-09 closed as DECIDED (records DR-LDS-O07, DR-LDS-O08, DR-LDS-O09); no other decision status changed.
- Approval: approver role `maintainer`.

## [0.0.9] - 2026-12-29

Decision-closure release for lifetimes, regions and allocators. No implementation exists in this release; no previously DECIDED value changed.

### Added

- Decision records `docs/decisions/DR-LDS-O05.md` (explicit named lifetime/region parameters as the baseline for references, narrow mechanical elision only in the total unambiguous restricted Rust cases, elision expanded to the named form before checking, syntax independent of the borrow-check algorithm, Hylo-style mutable value semantics as a bounded value-type experiment only) and `DR-LDS-O06.md` (explicit lexical `region`/`arena` blocks with a named region handle visible in signatures, static rejection of region escape with no global storage or return past the region, an explicit allocator value at every allocating operation with no implicit default allocator, bulk-free arena as the standard-library arena over an explicit region block, TIR obligations re-derivable by the independent verifier).

### Changed

- `spec/language/themis-language-design-spec.md` §6.4 fixes region/arena blocks, static region-escape rejection, explicit allocator values and the stdlib arena; new §6.6 fixes the named lifetime-parameter baseline, narrow elision and expansion; §19.1 marks O-05 and O-06 as DECIDED with their records; revision-history row 0.0.9 added.
- `spec/documentation-index.md` §3 rows O-05 and O-06 are DECIDED with their record identifiers; §7, §10 and §11 updated; version header, release-set line and §1 inventory aligned to 0.0.9.
- `docs/plan/open-decisions.md` rows O-05 and O-06 are DECIDED and the counts, domain and gate tables reflect 27 open rows; `docs/decisions/README.md` records table extended.
- Release-set version 0.0.9 in the headers of all six specification documents; only the Language Design Specification and the Documentation Index carry content changes.

### Compatibility record

- Release-set version: 0.0.9. Date: 2026-12-29.
- Change class: PATCH (compatible documentation change: closure of OPEN decisions, recorded in decision records).
- Incompatible changes: none. No specification clause, decision value, public syntax, schema, status or diagnostic was removed or redefined; the two decisions were OPEN and are now fixed. The exact token spelling of the lifetime and region notation stays with the OPEN grammar decision O-01, and no DECIDED row (including L-03) was reopened.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/language/themis-language-design-spec.md` (THEMIS-LANG-LDS-001, revision-history row 0.0.9, §6.4, §6.6, §19.1); `spec/documentation-index.md` (THEMIS-INDEX-001, revision-history row 0.0.9, §3, §7, §10, header and §1). The `Version` headers of THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 are aligned to 0.0.9 with no content change.
- Conformance test IDs and acceptance criteria: `LIF-NAMED-01`, `LIF-ELIDE-01`, `LIF-ELIDE-02`, `LIF-EXPAND-01`, `LIF-ALGO-01`, `LIF-MVS-01`, `REG-BLOCK-01`, `REG-ESCAPE-01`, `REG-ESCAPE-02`, `REG-ESCAPE-03`, `REG-ALLOC-01`, `REG-ARENA-01`, `REG-REVERIFY-01`, `E4`, `E5`; AC-03 and AC-10 of THEMIS-LANG-LDS-001 §20 are unblocked. `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` pass.
- Decisions touched: O-05 and O-06 closed as DECIDED (records DR-LDS-O05, DR-LDS-O06); no other decision status changed.
- Approval: approver role `maintainer`.

## [0.0.8] - 2026-12-29

Decision-closure release for the V1 type system. No implementation exists in this release; no previously DECIDED value changed.

### Added

- Decision records `docs/decisions/DR-LDS-O04.md` (Rust-style trait coherence for V1: orphan rule, overlap check, empty fundamental-type list, unique impl selection per type/trait pair, exclusion of specialization and negative impls, generation-scoped impl identity for hot reload), `DR-LDS-O11.md` (declared overridable compile-time evaluation budgets for recursion/expansion depth, type length and const-eval step/fuel, cycle diagnostics, TIR metadata, no Turing-complete type-level computation, no impl-generating macro) and `DR-LDS-O12.md` (monomorphization kept with three declared caps — instantiation depth per item, specializations per generic item, code-size/build-time cap — cap diagnostics, TIR metadata, no cap-exceeded fallback, explicit evidenced shared-code reduction).

### Changed

- `spec/language/themis-language-design-spec.md` §4.1, §4.2 and §5.1 to §5.3 fix the coherence, compile-time budget and generic-cap rules; §19.1 marks O-04, O-11 and O-12 as DECIDED with their records; revision-history row 0.0.8 added.
- `spec/documentation-index.md` §3 rows O-04, O-11 and O-12 are DECIDED with their record identifiers; §7, §10 and §11 updated; version header, release-set line and §1 inventory aligned to 0.0.8.
- `docs/plan/open-decisions.md` rows O-04, O-11 and O-12 are DECIDED and the counts and gate tables reflect 29 open rows; `docs/decisions/README.md` records table extended.
- Release-set version 0.0.8 in the headers of all six specification documents; only the Language Design Specification and the Documentation Index carry content changes.

### Compatibility record

- Release-set version: 0.0.8. Date: 2026-12-29.
- Change class: PATCH (compatible documentation change: closure of OPEN decisions, recorded in decision records).
- Incompatible changes: none. No specification clause, decision value, public syntax, schema, status or diagnostic was removed or redefined; the three decisions were OPEN and are now fixed, and the provisional numeric defaults are declared as provisional until experiment E15.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/language/themis-language-design-spec.md` (THEMIS-LANG-LDS-001, revision-history row 0.0.8, §4.1, §4.2, §5.1, §5.2, §5.3, §19.1); `spec/documentation-index.md` (THEMIS-INDEX-001, revision-history row 0.0.8, §3, §7, §10, header and §1). The `Version` headers of THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 are aligned to 0.0.8 with no content change.
- Conformance test IDs and acceptance criteria: `COH-ORPHAN-01`, `COH-OVERLAP-01`, `COH-FUND-01`, `COH-UNIQUE-01`, `COH-SPEC-NEG-01`, `COH-NEGIMPL-01`, `COH-GEN-01`, `E16`, `BUDGET-DEPTH-01`, `BUDGET-TYPE-01`, `BUDGET-FUEL-01`, `BUDGET-CYCLE-01`, `BUDGET-OVR-01`, `BUDGET-META-01`, `BUDGET-DET-01`, `MONO-DEPTH-01`, `MONO-SPEC-01`, `MONO-SIZE-01`, `MONO-CYCLE-01`, `MONO-CAP-META-01`, `MONO-OVR-01`, `MONO-SHARE-01`, `MONO-NOFALLBACK-01`, `E15`; AC-02 and AC-05 of THEMIS-LANG-LDS-001 §20 are unblocked. `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` pass.
- Decisions touched: O-04, O-11 and O-12 closed as DECIDED (records DR-LDS-O04, DR-LDS-O11, DR-LDS-O12); no other decision status changed.
- Approval: approver role `maintainer`.

## [0.0.7] - 2026-12-29

TIR schema companion artifact publication release. No decision value changed and no implementation exists in this release.

### Added

- TIR schema companion normative artifact under `spec/tir/` (Document ID `THEMIS-TIR-SCHEMA-001`, artifact version `0.0.1`, `schema_version` `0.0.1`, `canonical_form_version` `0.0.1`): `spec/tir/themis-tir-schema.md` with the closed-world model (i64, bool, unit; `const`, `let`, `binop`, `call`; `return`, `br`, `cond_br`, `unreachable`; explicit regions and blocks; typed SSA value ids; module identity with reserved `generation_id` and versioned `export_table` placeholders; required `coverage` marker pair), the RFC 8785 canonical JSON review projection, the RFC 8949 core deterministic CBOR hashed form, the `tir_hash` input formula with the 18-byte `themis-tir-hash-v0` domain tag and `u32be` length prefixes, the `{canonicalization_version, hash_algorithm, digest}` record (SHA-256 default, BLAKE3 allowed), the D-10 bump rules, the entity coverage matrix and the revision history.
- `spec/tir/themis-tir-schema.schema.json`: closed-world JSON Schema draft 2020-12 for the canonical JSON review projection (`additionalProperties: false` at every object).
- Golden fixture corpus `spec/tir/fixtures/`: positive fixtures `TIR-01.json` to `TIR-06.json` (hello with let and binop, if/else, call, block and region skeleton, module export table placeholder, coverage markers), negative fixtures `TIR-N01.json` to `TIR-N03.json` (missing version field, non-canonical projection, missing coverage marker) and `expected-tir-hashes.json` with the digest record of every positive fixture.
- `scripts/tir_ref.py`: standard-library reference tool with `hash`, `validate`, `verify-dir` and `--self-test` (55 self-test checks covering JCS key order and string escaping, number rule and duplicate keys, deterministic CBOR vectors and strict decode, hash prefix formula and version binding, structural validation).

### Changed

- `spec/documentation-index.md` §1.1 updates the TIR schema companion artifact row to the published `spec/tir/` artifact; §1.2 lists `spec/tir/`; §10 and §11 record the 0.0.7 changes; the header, release-set line and §1 inventory align to 0.0.7.
- Release-set version 0.0.7 in the headers of all six specification documents; only the Documentation Index carries content changes.

### Compatibility record

- Release-set version: 0.0.7. Date: 2026-12-29.
- Change class: PATCH (compatible documentation addition).
- Incompatible changes: none. The publication adds the TIR schema companion artifact at its own version tuple (`schema version 0.0.1`, `canonical form version 0.0.1`); no specification clause, decision value, public syntax, existing schema, status or diagnostic was removed or redefined and no previously recorded hash exists to invalidate.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/documentation-index.md` (THEMIS-INDEX-001, revision-history row 0.0.7, §1.1 companion artifact row, §1.2 entry, §10 changes); the `Version` headers of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 are aligned to 0.0.7 with no content change. New artifact: `spec/tir/themis-tir-schema.md` (THEMIS-TIR-SCHEMA-001 version 0.0.1, first publication).
- Conformance test IDs and acceptance criteria: `TIR-HASH-01`, `TIR-HASH-02`, `TIR-CBOR-01`, `TIR-JCS-01`, `TIR-SCHEMA-01`, `TIR-18`, `TIR-20`, `TIR-21`, `TIR-23`, `LOAD-01`; `python3 scripts/tir_ref.py --self-test` and `python3 scripts/tir_ref.py verify-dir spec/tir/fixtures` pass; `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` pass; none of AC-01 to AC-14 of the Language Design Specification §20 is changed.
- Decisions touched: none. D-01 and D-10 are DECIDED and are implemented by this publication under records DR-ARCH-D01 and DR-ARCH-D10.
- Approval: approver role `maintainer`.

## [0.0.6] - 2026-12-29

Documentation-tooling release. No decision value other than D-28 changed and no implementation exists in this release.

### Added

- Decision record `docs/decisions/DR-IDX-D28.md` (manifest and consistency check, advisory-first new rules, `--strict-consistency`, self-test fixtures and dry-run E22 evidence), registered in `docs/decisions/README.md`.
- Companion artifact row for `scripts/check-docs.py` in `spec/documentation-index.md` §1.1.

### Changed

- Decision D-28 is DECIDED in `spec/documentation-index.md` §3 and `docs/plan/open-decisions.md` §1, and each row names its decision record; the plan counts, domain grouping and gate grouping are re-counted after D-28 closed.
- `scripts/check-docs.py` adds four consistency rules: `release-set-version`, `decision-register`, `changelog-entry` and `reference-links` (reference-style definitions and usages resolved like inline links). The six existing rules keep their hard-fail behaviour; rule 1 stays scoped to `spec/**/*.md`, rule 3 keeps failing hard, and rule 4 keeps failing hard on tracked ignored files.
- The four new rules run in advisory mode (WARN, exit 0) by default and become required under `--strict-consistency`; the flip criterion is six-spec coverage with zero warnings on `main` (Q-RSK-03).
- `scripts/check-docs.py --self-test` grows from 13 to 28 fixtures covering PASS and FAIL expectations for the new rules, metadata scope and advisory versus strict exit behaviour.
- `.github/workflows/docs-check.yml` runs the self-test before the consistency check; every Actions dependency stays pinned to a full-length commit SHA.
- Release-set version 0.0.6 in the headers of all six specification documents; revision-history row added in the Documentation Index; the Documentation Index inventory and release-set line aligned to 0.0.6.

### Compatibility record

- Release-set version: 0.0.6. Date: 2026-12-29.
- Change class: PATCH (compatible documentation and tooling change).
- Incompatible changes: none. No specification clause, decision value other than D-28, public syntax, schema, status or diagnostic was removed or redefined; the four new checker rules are advisory by default and report zero warnings on `main`.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/documentation-index.md` (THEMIS-INDEX-001, revision-history row 0.0.6, §1.1 companion artifact row, §3 D-28 row, §7 cross-document list); the `Version` headers of THEMIS-LANG-LDS-001, THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 are aligned to 0.0.6 with no content change.
- Conformance test IDs and acceptance criteria: documentation acceptance criteria `DOC-01` to `DOC-04` of `docs/decisions/DR-IDX-D27.md`; `python3 scripts/check-docs.py`, `python3 scripts/check-docs.py --strict-consistency` and `python3 scripts/check-docs.py --self-test` pass; none of AC-01 to AC-14 of the Language Design Specification §20 is changed.
- Decisions touched: D-28 (OPEN to DECIDED).
- Approval: approver role `maintainer`.

## [0.0.5] - 2026-12-29

Language decision release. No prior decision value changed and no implementation exists in this release.

### Added

- Decision records `docs/decisions/DR-LDS-O14.md` (closed V1 supported subset) and `docs/decisions/DR-LDS-D12.md` (versioned JSON diagnostics schema, code registry, enumerations and remediation grading), registered in `docs/decisions/README.md`.

### Changed

- Decisions O-14 and D-12 are DECIDED in `spec/documentation-index.md` §3 and `docs/plan/open-decisions.md` §1, and each row names its decision record.
- Language Design Specification §13 fixes one versioned JSON diagnostics schema as the source of truth: `schema_version`, an additive-only versioned registry of stable codes, closed `severity` {error, warning, info, hint} and closed `category` enumerations, source range (file, byte offsets, line and column), semantic subject (symbol ID), expected and actual, constraints, related diagnostics, structured remediation `{span, replacement, applicability}` with the four-grade applicability enum where only `MachineApplicable` is auto-applied, golden snapshots keyed by stable code, lossless LSP 3.17 and SARIF 2.1.0 adapters, and no model hint as the primary remediation surface.
- Language Design Specification §19.1 and §19.2 record O-14 and D-12 as closed by their records; the closed V1 supported subset includes closed keyword and operator sets, ownership, move and named-region borrowing, lexical regions and arenas with an explicit allocator value, linear resources, one structured scope, two-tier atomics, a declared Tree Borrows-family aliasing model, explicit effect sets with linear capabilities and boundary grants, bidirectional checking with local HM inference and boundary annotations, generics and traits with Rust-style coherence, bounded const evaluation, and module, lifecycle and generation constructs (stable module ID, generation ID, versioned export table, dispatch indirection, reachability fail-closed); it excludes implicit conversions, user-defined operators and overload precedence, macros, abbreviations, refinement and dependent types, type-level programming, specialization, negative impls, user-defined effect handlers, row-polymorphic or Boolean effect inference, IFC labels and detached tasks.
- Language Design Specification gains a revision-history table.
- `spec/documentation-index.md` §7 open-decision lists remove the closed V1 supported subset and diagnostics schema clauses; §1 inventory versions aligned to 0.0.5.
- `docs/plan/open-decisions.md` counts and gate and domain groupings re-counted after O-14 and D-12 closed (DECIDED 43, OPEN 33; GATE-A open rows 3; early 17, late 16).
- Release-set version 0.0.5 in the headers of all six specification documents; revision-history rows added in the two specification documents with content changes (`THEMIS-LANG-LDS-001` and `THEMIS-INDEX-001`).

### Compatibility record

- Release-set version: 0.0.5. Date: 2026-12-29.
- Change class: PATCH (compatible documentation change).
- Incompatible changes: none. The V1 supported subset is now closed and the diagnostics schema, registry, enumerations, remediation grading and adapters are fixed; no public syntax, schema, status or diagnostic was removed or redefined and no conforming program or recorded artifact exists yet.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/language/themis-language-design-spec.md` (THEMIS-LANG-LDS-001, revision-history row 0.0.5), `spec/documentation-index.md` (THEMIS-INDEX-001, revision-history row 0.0.5); the `Version` headers of THEMIS-ARCH-LANG-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 are aligned to 0.0.5 with no content change.
- Conformance test IDs and acceptance criteria: `SUB-KW-01`, `SUB-OWN-01`, `SUB-REG-01`, `SUB-LIN-01`, `SUB-SCOPE-01`, `SUB-ATOM-01`, `SUB-ALIAS-01`, `SUB-EFF-01`, `SUB-CAP-01`, `SUB-INF-01`, `SUB-GEN-01`, `SUB-CONST-01`, `SUB-MOD-01`, `SUB-EXCL-01`, `DIAG-SCHEMA-01`, `DIAG-REG-01`, `DIAG-ENUM-01`, `DIAG-REMED-01`, `DIAG-SNAP-01`, `DIAG-LSP-01`, `DIAG-SARIF-01`, `DIAG-TEXT-01`, `E17`, `E18`; acceptance criteria AC-03, AC-08, AC-10 and AC-14 of the Language Design Specification §20 are unblocked; `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` pass.
- Decisions touched: O-14 and D-12 (OPEN to DECIDED).
- Approval: approver role `maintainer`.

## [0.0.4] - 2026-12-29

Architecture decision release. No language decision value changed and no implementation exists in this release.

### Added

- Decision records `docs/decisions/DR-ARCH-D01.md` (canonical TIR, deterministic CBOR hashed form and TIR hash), `docs/decisions/DR-ARCH-D10.md` (TIR schema companion artifact publication and version bump) and `docs/decisions/DR-ARCH-D09.md` (versioned manifest, lock record, MVS resolver, immutable store and build provenance), registered in `docs/decisions/README.md`.

### Changed

- Decisions D-01, D-09 and D-10 are DECIDED in `spec/documentation-index.md` §3 and `docs/plan/open-decisions.md` §1, and each row names its decision record.
- Architecture Specification §7.1 fixes canonical TIR as a control-flow graph with typed SSA values and explicit regions and blocks, separate from optimizer normal forms, reserves the generation ID and versioned export fields from the first schema version, and records the `spec/tir/` publication and bump procedure (additive change is a MINOR bump, a semantic change is a MAJOR-class bump under the `0.y.z` house rule, published canonical form immutable, golden fixtures and hash re-baseline).
- Architecture Specification §7.2 fixes deterministic CBOR (RFC 8949 core deterministic encoding) as the hashed form, canonical JSON (RFC 8785 JCS) as review projection only, the hash-input formula (domain-separation tag, TIR schema version, canonicalization version, source revision, canonical bytes) and the `{canonicalization_version, hash_algorithm, digest}` record with SHA-256 default and BLAKE3 allowed.
- Architecture Specification §13 fixes the versioned manifest and lock record with `schema_version` separate from package SemVer, versioned hash records, minimal version selection (MVS) over the complete requirement graph with the resolved build list pinned in the committed lock and resolver identity recorded, a content-addressed immutable store, yank without deletion with kept lock pins and a warning, SLSA-style build provenance with the pinned LLVM release and a reserved attestation field, and one shared source-revision identifier with TIR provenance.
- Architecture Specification §23.1 records OD-01, OD-06 and OD-08 as DECIDED and §23.2 assumption A-02 points at the closed decision.
- `docs/plan/open-decisions.md` counts, gate grouping and domain grouping re-counted after D-01, D-09 and D-10 closed.
- Release-set version 0.0.4 in the headers of all six specification documents; revision-history rows added in the two specification documents with content changes (`THEMIS-ARCH-LANG-001` and `THEMIS-INDEX-001`).

### Compatibility record

- Release-set version: 0.0.4. Date: 2026-12-29.
- Change class: PATCH (compatible documentation change).
- Incompatible changes: none. The TIR schema, canonical encoding, hash record, manifest and lock record schemas, resolver policy, store, yank policy and build provenance are fixed for the first schema version; no public syntax, schema, status or diagnostic was removed or redefined and no recorded hash exists yet.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/architecture/themis-architecture-spec.md` (THEMIS-ARCH-LANG-001, revision-history row 0.0.4), `spec/documentation-index.md` (THEMIS-INDEX-001, revision-history row 0.0.4); the `Version` headers of THEMIS-LANG-LDS-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 are aligned to 0.0.4 with no content change.
- Conformance test IDs and acceptance criteria: `TIR-HASH-01`, `TIR-HASH-02`, `TIR-CBOR-01`, `TIR-JCS-01`, `TIR-SCHEMA-01`, `TIR-SCHEMA-02`, `TIR-18`, `TIR-21`, `TIR-23`, `TIR-24`, `LOAD-01`, `PKG-MANIFEST-01`, `PKG-LOCK-01`, `PKG-MVS-01`, `PKG-STORE-01`, `PKG-YANK-01`, `PKG-PROV-01`, `CMP-PROV-01`; `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` pass; no acceptance criterion of the Language Design Specification §20 is changed.
- Decisions touched: D-01, D-09 and D-10 (OPEN to DECIDED).
- Approval: approver role `maintainer`.

## [0.0.3] - 2026-12-29

Architecture decision release. No language decision value changed and no implementation exists in this release.

### Added

- Decision records `docs/decisions/DR-ARCH-D11.md` (compiler host language, bootstrap, toolchain pin and ARM64 ABI) and `docs/decisions/DR-ARCH-D13.md` (runtime-evolution levels in V1, swap contract and reloadable units), registered in `docs/decisions/README.md`.
- Section 2 of `spec/documentation-index.md` gains the runtime-evolution bullet: hot-load, hot-reload and hot-swap are required from the start and all three levels belong to V1.
- Architecture Specification §19 adds Stage A1 (reloadable module foundation, immediately after Stage A) with its exit criteria and verification.
- Build plan Definition of Ready items 13 to 16: reloadable module boundary, live hot-load and hot-reload, reachability-guarded unload and rollback by generation switch.

### Changed

- Decisions D-11 and D-13 are DECIDED in `spec/documentation-index.md` §3 and `docs/plan/open-decisions.md` §1, and each row names its decision record. D-13 leaves `GATE-F` for the early batch.
- Architecture Specification §6.1 fixes the Rust memory-safe non-self-hosted host, seed and exact `major.minor.patch` LLVM pin provenance, gated post-V1 self-hosting, the Apple ARM64 ABI profile companion artifact and one TIR source-span table for DWARF 5 and ECMA-426 source maps.
- Architecture Specification §18 places hot-load, hot-reload and hot-swap in V1; the compiler and every V1 standard-library module are reloadable units; §19 keeps Stage F for the external supervisor, process-generation replacement and state migration.
- `docs/plan/build-plan.md` V1 target runtime-evolution row, the two non-goal statements on self-hosting and on the TCB manifest, and WP-19 re-map note.
- `docs/plan/open-decisions.md` counts, gate grouping and domain grouping re-counted after D-11 and D-13 closed.
- Release-set version 0.0.3 in the headers of all six specification documents; revision-history rows added in the two specification documents with content changes (`THEMIS-ARCH-LANG-001` and `THEMIS-INDEX-001`).

### Compatibility record

- Release-set version: 0.0.3. Date: 2026-12-29.
- Change class: PATCH (compatible documentation change).
- Incompatible changes: none. The V1 implementation profile now places hot-swap in V1 and fixes the compiler host and toolchain pin; no public syntax, schema, status or diagnostic was removed or redefined.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/architecture/themis-architecture-spec.md` (THEMIS-ARCH-LANG-001, revision-history row 0.0.3), `spec/documentation-index.md` (THEMIS-INDEX-001, revision-history row 0.0.3); the `Version` headers of THEMIS-LANG-LDS-001, THEMIS-ASSURANCE-SPEC-001, THEMIS-TRANSLATION-SPEC-001 and THEMIS-VERSION-001 are aligned to 0.0.3 with no content change.
- Conformance test IDs and acceptance criteria: `CMP-ABI-01`, `CMP-PROV-01`, `CMP-MAP-01`, `LOAD-01` to `LOAD-05`, `MIG-01`, `SUP-01`; `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` pass; no acceptance criterion of the Language Design Specification §20 is changed.
- Decisions touched: D-11 and D-13 (OPEN to DECIDED).
- Approval: approver role `maintainer`.

## [0.0.2] - 2026-12-29

Documentation-governance release. No language decision value changed and no implementation exists in this release.

### Added

- Decision record registry `docs/decisions/`: `README.md` with the record identifier convention `DR-<REG>-<ID>`, the machine-readable header, the record body and the closing procedure, and the four Batch 0 decision records `docs/decisions/DR-IDX-D18.md`, `docs/decisions/DR-IDX-D25.md`, `docs/decisions/DR-IDX-D26.md` and `docs/decisions/DR-IDX-D27.md`.
- Section 1.2 of `spec/documentation-index.md` lists the decision registry `docs/decisions/`.
- Section 6 of `spec/documentation-index.md` records the version-bump and compatibility-record convention and the decision record registry.
- Pre-release identifier rule `0.y.z-rc.N` and `0.y.z-alpha.N` in `spec/compatibility/versioning-policy.md` §5.4.

### Changed

- Decisions D-18, D-25, D-26 and D-27 are DECIDED in `spec/documentation-index.md` §3 and `docs/plan/open-decisions.md` §1, and each row names its decision record.
- `GOVERNANCE.md` names the decision registry, the single approver role `maintainer`, the house rule for releases below 1.0.0, annotated release tags and the compatibility record; the statement that the decision record format and location are OPEN is removed.
- `spec/compatibility/versioning-policy.md` records the closure of D-26 and D-18, the pre-release rule and the updated open questions.
- Release-set version 0.0.2 in the headers of all six specification documents; revision-history rows added in the four documents that carry a revision-history table.

### Compatibility record

- Release-set version: 0.0.2. Date: 2026-12-29.
- Change class: PATCH (compatible documentation change).
- Incompatible changes: none.
- Deprecated or removed elements: none.
- Affected specification documents: `spec/documentation-index.md` (THEMIS-INDEX-001, revision-history row 0.0.2), `spec/compatibility/versioning-policy.md` (THEMIS-VERSION-001, revision-history row 0.0.2), `spec/architecture/themis-architecture-spec.md` (THEMIS-ARCH-LANG-001, revision-history row 0.0.2, version header only) and `spec/translation/themis-translation-spec.md` (THEMIS-TRANSLATION-SPEC-001, revision-history row 0.0.2, version header only); the `Version` headers of THEMIS-LANG-LDS-001 and THEMIS-ASSURANCE-SPEC-001 are aligned to 0.0.2 with no content change, and neither document has a revision-history table at this revision.
- Conformance test IDs and acceptance criteria: documentation acceptance criteria DOC-01 to DOC-04 of `docs/decisions/DR-IDX-D27.md`; `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` pass; none of AC-01 to AC-14 of the Language Design Specification §20 is changed.
- Decisions touched: D-18, D-25, D-26 and D-27 (OPEN to DECIDED); D-28 remains OPEN.
- Approval: approver role `maintainer`.

## [0.0.1] - 2026-12-29

First public baseline of the documentation set. No implementation exists in this release.

### Added

- Themis Language Design Specification 0.0.1 in `spec/language/themis-language-design-spec.md`.
- Themis Language and AI-Native Systems Architecture 0.0.1 in `spec/architecture/themis-architecture-spec.md`.
- Themis Assurance Specification 0.0.1 in `spec/assurance/themis-assurance-spec.md`.
- Themis Translation Specification 0.0.1 in `spec/translation/themis-translation-spec.md`.
- Themis Lang Documentation Index 0.0.1 in `spec/documentation-index.md`: document inventory, consolidated decision register, specification relationships and change-management rules.
- Versionless specification paths for all six specification documents.
- Open-source `README.md` that introduces Agent-Native Source and links the specification set.
- Community documents: `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md` and `GOVERNANCE.md`.
- Themis Versioning Policy 0.0.1 in `spec/compatibility/versioning-policy.md`: Semantic Versioning 2.0.0, bump rules, release tagging, changelog and deprecation policy.
- Planning documents in `docs/plan/`: build plan, verification and test plan, grammar experiment plan, open decisions plan and risk register.
- Design drafts in `docs/design/`: TIR schema draft, claim and evidence schema draft and language design brief.
- TCTL terminology registry in `spec/tctl/terminology-registry.json`, schema version 0.0.1.
- Documentation guidance: documentation style standard in `docs/documentation-style.md` and repository organization and workflow in `docs/repo-organization.md`.
- Documentation consistency check in `scripts/check-docs.py` and the `docs-check` GitHub Actions workflow in `.github/workflows/docs-check.yml`.
- Supporting documentation section and versioning policy entry in `README.md`; versioning policy entry, X-13 and supporting documentation section in `spec/documentation-index.md`.

### Changed

- All specification documents reset to the shared 0.0.1 release-set version.

### License

- Project licensed under the Apache License 2.0 (`Apache-2.0`). See `LICENSE`.
