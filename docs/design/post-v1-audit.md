# Independent post-V1 audit for release 0.3.0

Status: non-normative independent audit record.

Auditor: independent audit agent (not an author of the post-V1 implementation);
independent audit assignment. Write scope: this file only.

Post-0.9.0 / release 0.10.0 note: this document remains the historical independent audit of release set 0.3.0 (section 9 sign-off), with the independent 0.4.0-0.9.0 audit addenda in sections 10-15 (all recorded; no blocking finding; limits declared). Release set 0.10.0 (2 January 2027) is an experimental/candidate MINOR release-set milestone for the Option A S38 rich compiler candidate and refreshed S38 selfhost records at release baseline HEAD `d5637c46` (S38 implementation `8536f7a4`; S38 selfhost records refreshed at `d5637c46`; 0.9.0 tag `8dcd7aa9` is history). Its new evidence is the S38 candidate: C1 compiles the rich source (406,185 B / 6,257 lines / 860 declarations sha256 `c2f1f595...`) to a 15,007,744 B target (sha256 `33084585...`); the recorded R6.7 source compiles to TIR 26,397,790 B sha256 `aea6d736...` (recorded fixed point) and the patched S38 source to TIR 26,433,726 B sha256 `52484409...`; Patch A makes rich `check_program` safe on malformed input while `compile_program`/valid-module TIR are unchanged. Final pins: C0' 1,478,560 B sha256 `fd56ac70...`; S 149,358 B / 2,502 lines / 280 functions sha256 `ff7b8701...`; C1=C2=C3 4,767,744 B sha256 `be2d7e7a...`; rich source 406,185 B / 6,257 lines / 860 declarations `c2f1f595...`; assembled 410,700 B sha256 `af444311...`; rich target 15,007,744 B sha256 `33084585...`; output_sink 1,064,960 B sha256 `cf8f1512...` (stacksize 0). Guarded C0'->C1 261,505,024 B / 3.608 s, C1->C2 371,376,128 B / 2.812 s and C2->C3 350,109,696 B / 2.794 s; rich target compiled twice at 15,007,744 B / 1,355,366,400 B; full-source TIR 22.567 s / 2,198,732,800 B and 22.535 s / 2,203,107,328 B; chain PASS in 26.61 s with 40 fixture stage runs, 40 app audits and 83 clean-env checks; host free 64-65%, swap stable. S32-S37 added the 12-register ABI, derived 280/512/640/900 tiers, 4 GiB reserve, SHA/seed-allocator memory cuts, the runner host-memory preflight (`17f29734`; 77 library + 27 integration tests) and the `rt_output_*` runtime sinks/TIR path. Refreshed S38 selfhost records at `d5637c46`: canonical 447/447 at `8536f7a4` (`RESULTS` `27b7f361`), corpus 340/340 at `3fe125aa` (`RESULTS` `0afbae6f`), workspace 16/16 at `400394e4` (`RESULTS` `c06713de`), typecheck 81/81 on stage0 and stage1/stage2, span sidecar 860 rows / 149,416 B sha256 `d0d68caf...`, stage1==stage2 TIR 26,433,726 B sha256 `52484409...`, stage2==stage3 object 15,058,168 B sha256 `437bbb17...`; pre-Patch-A values (`145363b0...`, `aea6d736...`, `581d83e0...`, `e356442d...`, old clean revisions) remain history. The TIR backend remains stage0/LLVM; the rich compiler remains SB-0.1 + R1-R6.6 (no imports/stdlib/full V1 checker); `coverage.obligations` rich `absent` vs stage0 `proven` is a known gap (Patch B not landed); compile mirrors compile_program (no typecheck); exports internal; `out_span=0`; no atomic rename; wrapper source <=1 MiB and streams <=32 MiB; 128 MiB stack out+wide only; R7 external/third-party sign-off and R8 clean-VM/hidden-dependency closure remain pending. It is not a full V1 self-hosted compiler, not a full release-grade claim and not production-ready. No full conformance, cargo or E14 mutation run was performed for 0.8.0, 0.9.0 or 0.10.0 after S28; the last full records remain v0.7.0 (conformance 39/39, 1054.1 s at `20decc6`; cargo 2253/0/176 at `9830f5c`; mutation 129/129/0/0 at `20decc6`, report `1c86268`, report SHA-256 `9c376969...`) and are historical, not 0.10.0 measurements. TCB manifests are unchanged; `cargo fmt --all --check` is not clean on several new files (formatting residual declared). The earlier audit addenda do not cover the 0.8.0, 0.9.0 or 0.10.0 increments. The independent 0.9.0 audit addendum is recorded in section 15 (commit `1a071e8f`; audited release commit `20600254`; source code `417d5665`; experimental candidate; `release_evidence=false`; no blocking finding; limits declared) and remains history. The independent 0.10.0 audit addendum is recorded in section 16 (commit `e10c0373`; audited release commit `36cd247d`; S38 implementation `8536f7a4`; selfhost refresh `d5637c46`; experimental candidate; `release_evidence=false`; no blocking finding; limits declared); no pending audit addendum remains. Release set 0.10.0 is finalized as an experimental candidate at this commit; the annotated tag `v0.10.0` and GitHub release are created by the maintainer from this release commit. It does not replace the 0.3.0 whole-repo audit or the 0.4.0-0.9.0 addenda. The 0.9.0 note below remains history.

Post-0.8.0 / release 0.9.0 note: this document remains the historical independent audit of release set 0.3.0 (section 9 sign-off), with the independent 0.4.0, 0.5.0, 0.6.0, 0.7.0 and 0.8.0 audit addenda in sections 10-14 (all recorded; no blocking finding; limits declared). Release set 0.9.0 (2 January 2027) is an experimental/candidate MINOR release-set milestone for the Option A C1 subset compiler at S31 (source code `417d5665`; release baseline `20041874`). Its new evidence is the S31 candidate: C0' 1,329,872 B sha256 `3ae1d5f5...`; S 133,096 B / 2,304 lines / 280 functions; C1=C2=C3 4,767,744 B sha256 `ceb7860c...`; chain `complete=True fixed_point=True`, `release_evidence=false`; Tier A0 PASS, 28 fixture stage runs, 59 clean-env checks; S31 spec-conformant `u{HEX}` escapes (S30 backslash escapes corrected); S29/S30 memory/scalability and wide bump-heap mmap fallback history; runner `--memory-metric` (`rss` or `footprint`) with dual reporting; guarded RSS C0'->C1 2,126,938,112 B / 7.95 s (2560MiB), C1->C2 1,210,499,072 B / 3.37 s and C2->C3 1,237,286,912 B / 3.16 s (3072MiB), swap unchanged, watchdog not triggered, with the C0'->C1 margin still tight (S30 natural peak 2,755,330,048 B); the rich `selfhost/compiler.themis` (404,716 B; 860 function declarations) is not compiled by C1 and the gap analysis is static planning only. R7 external sign-off and R8 clean VM remain pending. It is not a full V1 self-hosted compiler, not a full release-grade claim and not production-ready. No full conformance, cargo or E14 mutation run was performed for 0.8.0 or 0.9.0 after S28; the last full records remain v0.7.0 (conformance 39/39, 1054.1 s at `20decc6`; cargo 2253/0/176 at `9830f5c`; mutation 129/129/0/0 at `20decc6`, report `1c86268`, report SHA-256 `9c376969...`) and are historical, not 0.9.0 measurements. TCB manifests are unchanged; `cargo fmt --all --check` is not clean on several new files (formatting residual declared). The earlier audit addenda do not cover the 0.8.0 or 0.9.0 increments. The independent 0.8.0 audit addendum is recorded in section 14 (commit `f98d4fa`; audited release commit `8b323e8`; code/source `01209e9`; experimental candidate; `release_evidence=false`; no blocking finding; limits declared) and remains history. The independent 0.9.0 audit addendum is recorded in section 15 (commit `1a071e8f`; audited release commit `20600254`; source code `417d5665`; docs fix `20041874`; experimental candidate; `release_evidence=false`; no blocking finding; limits declared); no pending audit addendum remains. Release set 0.9.0 is finalized as an experimental candidate at this commit; the annotated tag `v0.9.0` and GitHub release are created by the maintainer from this release commit. It does not replace the 0.3.0 whole-repo audit or the 0.4.0-0.8.0 addenda. The earlier 0.8.0 note below remains history.

Post-0.7.0 / release 0.8.0 note: this document remains the historical independent
audit of release set 0.3.0 (section 9 sign-off), with the independent 0.4.0 audit
addendum in section 10, the 0.5.0 addendum in section 11, the 0.6.0 addendum in
section 12 and the 0.7.0 addendum in section 13 (all recorded; no blocking finding;
limits declared). Release set 0.8.0 (2 January 2027) is an experimental/candidate
MINOR release-set milestone for the Option A C1 subset compiler. Its new evidence is
the S28 candidate: C0' 1,180,544 B sha256 `53a9a77d...`; S 122,507 B / 2,203 lines /
272 functions; C1=C2=C3 4,767,744 B sha256 `c695bc46...`; chain `complete=True
fixed_point=True`, `release_evidence=false`; first independent audit `7433c64f` and
second independent review `60f0727a`; Tier A0 PASS, 35 clean-env checks; R7 external
sign-off and R8 clean VM pending. It is not a full V1 self-hosted compiler, not a
full release-grade claim and not production-ready. No full conformance, cargo or E14
mutation run was performed for 0.8.0 after S28; the last full records remain v0.7.0
(conformance 39/39, 1054.1 s at `20decc6`; cargo 2253/0/176 at `9830f5c`; mutation
129/129/0/0 at `20decc6`, report `1c86268`, report SHA-256 `9c376969...`) and are
historical, not 0.8.0 measurements. TCB manifests are unchanged; `cargo fmt --all
--check` is not clean on several new files (formatting residual declared). The earlier
audit addenda do not cover the 0.8.0 increments. Release set 0.8.0 is finalized as an
experimental candidate at this commit; the annotated tag `v0.8.0` and GitHub release
are created by the maintainer from this release commit. The independent 0.8.0 audit
addendum is recorded in section 14 (commit `f98d4fa`; audited release commit
`8b323e8`; code/source `01209e9`; experimental candidate; `release_evidence=false`;
no blocking finding; limits declared); no pending audit addendum remains. It is
scoped to the 0.8.0 experimental-candidate release at release commit `8b323e8`; it
does not replace
the 0.3.0 whole-repo audit or the 0.4.0-0.7.0 addenda. The S29 memory
optimization was not landed and was reverted; C1 compile S peaks at ~2.62 GB RSS and
the `themis-run` footprint guard currently blocks the C0'->C1 regression run.

Post-0.6.0 / release 0.7.0 note: this document remains the historical independent
audit of release set 0.3.0 (section 9 sign-off), with the independent 0.4.0 audit
addendum in section 10, the independent 0.5.0 audit addendum in section 11 and the
independent 0.6.0 audit addendum in section 12 (all recorded; no blocking finding;
limits declared). Release set 0.7.0 (2 January 2027) is a MINOR release-set milestone
that adds no gate; its increments are recorded in [CHANGELOG 0.7.0](../../CHANGELOG.md#070---2027-01-02),
the [build plan](../plan/build-plan.md) 0.7.0 record and the [release notes](../releases/v0.7.0.md):
selfhost 0.8.0 R6.7 diagnostic parity and function-span sidecar, R9 C0 extended
source-subset compiler, THEMIS-PKG-001 0.2.1 consumer build-record verification,
external enum references and layout witnesses in separate compilation, task-66
compiler build memory admission, task-67 network/TLS readiness optimization and the
TCB design-manifest refresh (LLVM digest `43d86024...`; TIR-OPT `e3dd3eaa...`). The
earlier audit addenda do not cover those 0.7.0 increments. Release set 0.7.0 is final
at this commit; the annotated tag `v0.7.0` and GitHub release are created by the
maintainer from this release commit. The independent 0.7.0 audit addendum is recorded
in section 13 (commit `6db4443`; audited release commit `d4730ea`; verification
source `20decc6`; cargo `9830f5c`; mutation `20decc6`; no blocking finding; limits
declared); no pending audit addendum remains. It is scoped to the 0.7.0 release
increments at release commit `d4730ea`; it does not replace the 0.3.0 whole-repo
audit or the 0.4.0/0.5.0/0.6.0 addenda. Final release-engine
evidence at source revision `20decc6`: conformance 39 of 39 suites passed, 0 failed, 1054.1 s total; `cargo test --workspace
--no-fail-fast` 2253 passed, 0 failed, 0 ignored across 176 test binaries at `9830f5c`; E14 mutation clean at `20decc6` (report
commit `1c86268`; 129 generated, 129 killed, 0 survived, 0 equivalent; 125/125 declared rules; 278008 ms: verifier 109994, TCTL 99783, claim mapping 68199; report SHA-256 `9c3769698672474f5a7e0d36e9e1b36087550af0e3f1e48da37ff078f0102256`); `cargo fmt --all
--check` is not clean on several new files (formatting residual declared).

Post-0.5.0 / release 0.6.0 note: this document remains the historical independent
audit of release set 0.3.0 (section 9 sign-off), with the independent 0.4.0 audit
addendum in section 10 and the independent 0.5.0 audit addendum in section 11 (both
recorded; no blocking finding; limits declared). Release set 0.6.0 (2 January 2027)
is a MINOR release-set milestone that adds no gate; its increments are recorded in
[CHANGELOG 0.6.0](../../CHANGELOG.md#060---2027-01-02), the
[build plan](../plan/build-plan.md) 0.6.0 record and the
[release notes](../releases/v0.6.0.md): selfhost 0.7.0 R6.6 continuation, R9 C0
source-subset compiler CLI and compile-only chain, automatic-parallelization Stage A
report-only analysis, THEMIS-PKG-001 0.2.0 package build-record sidecar,
THEMIS-DIST-001 0.1.4 adaptive exec-bridge poll, task-56 compiler build performance
and the TCB design-manifest refresh (three design manifests carry both LLVM and
TIR-OPT digests; the spec seed development manifest carries LLVM only and keeps
TIR-OPT pending; the seed staging/production manifests omit the bound entries).
The earlier audit addenda do not cover those 0.6.0
increments. Release set 0.6.0 is final at this commit; the annotated tag `v0.6.0`
and GitHub release are created by the maintainer from this release commit. The
independent 0.6.0 audit addendum is recorded in section 12 (commit `d089ea5`; audited
release commit `43649f0`; verification source `a46ea4c`; mutation `a46ea4c`; no
blocking finding; limits declared). It is scoped to the 0.6.0 release increments at
release commit `43649f0`; it does
not replace the 0.3.0 whole-repo audit or the 0.4.0/0.5.0 addenda. Final
release-engine evidence at source revision `a46ea4c`: 39/39 conformance suites
(0 failed, 949.2 s); `cargo test --workspace --no-fail-fast` 2235 passed / 0 failed /
0 ignored across 175 test binaries; E14 mutation clean at `a46ea4c` (report commit
`ab1bddb`; 129/129/0/0; 125/125 rules; 311207 ms; report SHA-256
`a75449db13db5ef8418ecc114fc7a06ff3157e538d10089b12bd73d67fd5e71a`);
`cargo fmt --all --check` is not clean on several new files (formatting residual
declared). TCB manifest scope: the three design manifests carry both refreshed LLVM
`3a0b7118...` and TIR-OPT `e3dd3eaa...` (8-file) digests;
`spec/preservation/tcb-manifest.development.json` carries the refreshed LLVM
digest but keeps `TCB-TIR-OPT` pending/uncovered with no digest, and the spec
seed staging/production manifests omit the bound entries; selfhost is THEMIS-SELFHOST-001 0.7.0 with
typecheck corpus 81/81 and clean canonical 447/447 (`ab1bddb`/`8c9c584`), corpus
340/340 (`97067b4`/`c9c4770`) and workspace 16/16 (`8c9c584`/`97067b4`) records.

Post-0.4.0 / release 0.5.0 note: this document remains the historical independent
audit of release set 0.3.0 (section 9 sign-off), with the independent 0.4.0 audit
addendum recorded in section 10 (commit `6c45e91`; no blocking finding). Release set
0.5.0 (2 January 2027) is a MINOR release-set milestone that adds no gate; its
increments are recorded in [CHANGELOG 0.5.0](../../CHANGELOG.md#050---2027-01-02),
the [build plan](../plan/build-plan.md) 0.5.0 record and the
[release notes](../releases/v0.5.0.md). The 0.3.0 audit and the 0.4.0 addendum do
not cover those 0.5.0 increments. Release set 0.5.0 is final at this commit; the
annotated tag `v0.5.0` and GitHub release are created by the maintainer from this
release commit. The independent 0.5.0 audit addendum is recorded in section 11
(commit `3b4bb4b`). It is scoped to the 0.5.0 release increments at the audited
release commit `1b28e63`; it does not replace this 0.3.0 whole-repo audit or the 0.4.0
addendum. Final release-engine evidence at source revision `a6a24bf`: 37/37 conformance
suites (0 failed, 1028.8 s); `cargo test --workspace --no-fail-fast` 2217 passed /
0 failed / 0 ignored across 172 test binaries; E14 mutation clean at `a6a24bf`
(129/129/0/0; 125/125 rules; 275856 ms; report SHA-256 `f8dbebd3...`; report commit
`f9b935e`); `cargo fmt --all --check` is not clean on several new files (formatting
residual declared). TCB manifests are refreshed for the LLVM driver source digest
`0eac7bc4...`; selfhost is THEMIS-SELFHOST-001 0.6.0 with clean canonical 447/447,
corpus 340/340 and workspace 16/16 records and R6.6 typecheck 59/59. Post-audit
PATCH publications recorded in the release docs: THEMIS-PKG-001 0.1.1 (package-aware
driver integration; 0.1.0 manifest/module-table record schemas unchanged) and the
archive-determinism scope (repeat builds in the recorded environment; archive bytes
can vary across build environments, observed 19,663,496 vs 19,663,504 bytes).

Post-0.3.0 / release 0.4.0 note: this document is the historical independent
audit of release set 0.3.0 at the frozen release tree. Release set 0.4.0
(2 January 2027) is a MINOR release-set milestone that adds no gate; its
increments are recorded in [CHANGELOG 0.4.0](../../CHANGELOG.md#040---2027-01-02),
the [build plan](../plan/build-plan.md) 0.4.0 record and the
[release notes](../releases/v0.4.0.md). This 0.3.0 audit does not cover
those increments. Release set 0.4.0 is final at this commit; final release-engine
evidence records 36/36 conformance suites (0 failed, 1017.2 s) and
`cargo test --workspace --no-fail-fast` 2203 passed / 0 failed / 0 ignored across
170 test binaries at `a354fa3`, plus a clean E14 mutation campaign at `e2039a1`
(129/129/0/0; 125/125 rules; 298859 ms; report SHA-256 `cc5e49a8...`);
`cargo fmt --all --check` is not clean on several new files (formatting residual
declared). The independent 0.4.0 audit addendum is recorded in section 10. It is
scoped to the 0.4.0 release increments at release commit `7964140`; it does not
replace this 0.3.0 whole-repo audit. The recorded 0.3.0 snapshot in this file cites TIR 0.0.9/53 kinds and 38 verifier cases/346 checks; release set 0.4.0 publishes TIR 0.0.10 (54 instruction kinds; 96 fixture files; V1 no-import emission remains 0.0.9), records 39 verifier cases/352 checks, records THEMIS-ABI-001 0.6.0 with the current consumed TIR pin 0.0.9 (54 published kinds; 0.0.10 external constructs outside the ABI record literals) and publishes THEMIS-PRES-001 PATCH 0.0.6 (DB-1.0, consumed TIR 0.0.9/bytecode 0.0.2, seeds unchanged).

Re-audit addendum: section 8 records the post-R4 re-audit and supersedes the
R4 measured state, the O-01 to O-07 statuses and the automatic
`capability_revoke` residual limit where stated. Final sign-off: section 9
records the final clean freeze measurement and release sign-off; it supersedes
the interim snapshot and conclusion in section 8 where they differ. Sections 0
to 7 remain the original R4 record.

Measured audit revision: `af62366d46f7ed1c8d1acb3de4c7f948033bd84a` (R4, clean
working tree), 1 January 2027.

Code revision of record: `a90e368d345a9c755f71f9451a709a7983ae4895` (R1). Pin
revision: `cf29734b683d7de0989e35f903b06ab6cb3d43a5` (R2). Evidence revision:
`b363053e8f367dd9fef5c0c03f2a838203be0663` (R3). R2, R3 and R4 change
documentation, pins and result records only; no compiler, runtime, test or
specification-production code differs between R1 and R4. At the time of the
R4 audit, later commits were expected to be documentation and governance rows
only; the re-audit addendum in section 8 records the post-R4 code, test and
evidence changes and supersedes that expectation.

## 0. Scope and method

This audit independently checks the post-V1 expansion released as release set
0.3.0 against the owner objective:

1. the loopback remote package registry and the loopback distributed runtime,
   including the review findings B1, B2, M1, M2 and M3 and the recorded minors
   and nits;
2. the bounded self-hosted SB-0.1 bootstrap, including the stage1/stage2 TIR
   fixed point, the stage2/stage3 object identity and the C launcher I/O
   boundary;
3. dependent and refinement types, information-flow control (IFC),
   user-defined effect handlers, trait specialization and detached tasks, with
   their real checks and execution and their declared fragments;
4. LSP completion and navigation (38 cases, including deep JSON, symlink
   containment and the workspace budgets);
5. the existing post-V1 list evidence (real TLS provider, byte constructor,
   SHA-1/base64, codec encode, host read-back bytes, thread/deadline task
   runtime, capability class and `capability_derive`, process-isolated native
   executable bridge);
6. closure of the 11 E14 mutation survivors and the final campaign pins;
7. retention of the declared limitations: RC11 model-checking depth, the ABI
   `LOAD-01` object-file fragment, application-code mutation out of V1 scope,
   the single macOS Apple Silicon ARM64 native target and no real-model
   benchmark baseline.

Method: read-only static review of the R1 diff, the R2 pin changes, the R3/R4
evidence and documentation, the specifications under `spec/`, the design
records, the test suites and the tracked results; then independent dynamic
verification at the frozen R4 tree:

- full `cargo test --quiet`, `cargo fmt --all -- --check`, `check-docs.py` and
  its `--self-test`;
- independent re-runs of the new and security-critical conformance suites
  (registry, distributed, LSP, effect handlers, detached tasks, IFC,
  refinement, specialization and assurance) with a byte-hash comparison of
  every `tests/*/RESULTS.*` file before and after;
- a no-write re-run of the post-V1 closure audit with the live standard-library
  and runtime-evolution suites (`--with-suites --json`), which writes no
  report file and restores the runtime-evolution result files;
- independent raw-socket probes of the registry for B1, B2 and M1;
- the independent `scripts/selfhost-bootstrap.sh` path for the stage1/stage2
  TIR and stage2/stage3 object equations;
- recomputation of the mutation report SHA-256, counts, durations, rule
  coverage and pin locations, plus the assurance suite and its A29 to A35
  cases;
- count and cross-reference checks across README, CHANGELOG, the documentation
  hub, landing page, roadmaps, manual, getting-started, specifications,
  decision register and gate records.

The full 28-suite conformance run was executed by the lead at R2
(`/tmp/final-conformance2.log`: `CONFORMANCE SUMMARY: 28/28 suites passed, 0
failed, 454.7s`, exit 0). The auditor read that log and independently re-ran
the suites listed above; the remaining suites were checked from their tracked
results and the log. The audit did not re-run the mutation campaign itself
(its runner mutates tracked production files); it verified the campaign report
hash, the counts, the rule coverage, the decision-record pins and the assurance
suite that validates the report against the pins. The audit is test evidence
at the measured revision, not a formal proof of the language, the verifier or
the toolchain.

Only this file was written in the repository. Probe inputs, outputs and build
products were placed in audit-controlled temporary directories.

## 1. Audit result

No blocker and no open major finding. All owner-objective areas are verified
within their declared scope. Six findings raised during the static pass were
documentation or evidence-integrity inconsistencies (two major and four
minor); all were corrected before the R4 freeze and are re-checked here.
Seven open items remain: six minor/nit documentation or hardening observations
and one release-owner documentation action for this audit record. None changes
a test verdict, a release gate, a numerical claim or the scope of a claim.

| Area | Audited question | Result |
|---|---|---|
| Distributed runtime and loopback registry | Real loopback behavior, declared limits and fixes B1/B2/M1/M2/M3 | Verified: registry 52/52, distributed 46/46, independent raw probes 7/7, code review |
| Self-hosted bootstrap | Genuine stage1/stage2 TIR fixed point, stage2/stage3 object identity, I/O-only C launcher, no fake I/O | Verified: suite 105/105 at R3 clean, independent bootstrap script PASS, launcher review |
| Post-V1 language static/runtime | Real checks and execution with declared fragments; no overclaim | Verified: IFC 19/19, refinement 41/41, specialization 10/10, effect handlers 39/39, detached tasks 28/28, `themis-post` 12 tests |
| LSP completion and navigation | 38 cases including deep JSON, symlink containment and budgets | Verified: LSP 38/38 (C01 to C38), 68 crate tests |
| Post-V1 closure list and native bridge | Seven closure items and process-isolated bridge evidence | Verified: 7/7 items, 99/99 checks at the frozen tree, 14 cargo runs and 156 tests |
| E14 mutation closure | 11 survivors closed, final pins, thresholds and scope | Verified: report SHA `a6679521...`, 129 generated / 129 killed / 0 survived / 0 equivalent, 125/125 declared rules fully killed, pins consistent |
| Retained limitations | RC11, `LOAD-01`, application-code mutation, target, real-model baseline | Present and consistent in README, CHANGELOG, specifications and gate records |
| Release documentation and checks | Release set, counts, pins, links and wording | Verified: `check-docs.py` 12/12, self-test 38/38, `cargo fmt` clean, count sweep clean after findings were fixed |

## 2. Measured state and artifacts

| Item | Measured value at R4 |
|---|---|
| Release set | 0.3.0 (1 January 2027), MINOR release-set milestone under D-34 |
| Audit tree revision | `af62366d46f7ed1c8d1acb3de4c7f948033bd84a` (R4), clean |
| Code revision of record | `a90e368d345a9c755f71f9451a709a7983ae4895` (R1) |
| Mutation pins revision | `cf29734b683d7de0989e35f903b06ab6cb3d43a5` (R2) |
| Conformance / closure / doc-fix revision | `b363053e8f367dd9fef5c0c03f2a838203be0663` (R3) |
| Normative release-set documents | 6 at version 0.3.0 |
| ABI artifact | 0.5.0, 61 closed host runtime symbols, 137 host bindings |
| TIR schema / canonical form | 0.0.9, 53 instruction kinds |
| Grammar artifact | 0.0.40, grammar v1.3, 125 keywords, 11 reserved excluded words |
| Standard library | 0.0.8, 27 modules, 53 conformance IDs, 358/358 fixtures |
| Runtime evolution | 0.1.0, record schema 1.1, 58/58 cases, 537 checks |
| Post-V1 language artifact | 0.1.0 (THEMIS-POST-LANG-001) |
| Self-host bootstrap artifact | 0.1.0 (THEMIS-SELFHOST-001) |
| LSP / registry / distributed artifacts | 0.1.0 / 0.1.1 / 0.1.1 |
| Promotion policy | 0.0.6, thresholds 21/25, 19/25 and 59/100 unchanged |
| Decision register | 82 rows, 82 DECIDED, 0 OPEN, 49 decision records |
| Workspace layout | 27 crates; 21 crates build 25 release binaries; 6 are library-only |
| E14 campaign report | SHA-256 `a6679521f2db63cf901d1403adf7483f77a12049135aecd056dab0616c5f734b`, measured code revision `a90e368d...`, 129/129/0/0, duration 362766 ms (154523 / 123565 / 84644 ms class durations) |

The campaign class durations are 154523 ms (verifier rules), 123565 ms (TCTL
validator rules) and 84644 ms (claim mapping); their sum is 362732 ms and the
report total is 362766 ms, which includes 34 ms of campaign overhead. The
report, DR-ASR-D15, the policy record, README, CHANGELOG, the build plan, the
technical roadmap, the landing page, the manual, the assurance specification
and the documentation index all state these values consistently; README cites
the short revision `a90e368d` and the full hash is recorded in the gate and
decision records.

## 3. Dynamic verification record

All commands below were run at R4 unless stated otherwise.

| Check | Command | Observed result |
|---|---|---|
| Full Rust tests | `cd compiler && cargo test --quiet` | exit 0; 140 test-result lines (test binaries); 1967 passed, 0 failed, 0 ignored |
| Formatting | `cd compiler && cargo fmt --all -- --check` | exit 0, no output |
| Documentation rules | `python3 scripts/check-docs.py` | 12/12 rules passed, 0 failed, 0 warnings, exit 0 |
| Documentation self-test | `python3 scripts/check-docs.py --self-test` | 38/38 self-tests passed, exit 0 |
| Full conformance (R2, lead run) | `python3 scripts/run-conformance.py` | 28/28 suites passed, 0 failed, 454.7 s, exit 0 |
| Registry suite (independent) | `python3 tests/registry/run_registry_suite.py` | 52/52 cases pass, exit 0, tracked results unchanged |
| Distributed suite (independent) | `python3 tests/distributed/run_distributed_suite.py` | 46/46 cases pass, 0 skipped, exit 0, tracked results unchanged |
| LSP suite (independent) | `python3 tests/lsp/run_lsp_suite.py` | 38/38 cases pass, exit 0, tracked results unchanged |
| Effect-handler suite (independent) | `python3 tests/effect-handlers/run_effect_handlers_suite.py` | 39/39 cases pass, exit 0 |
| Detached-task suite (independent) | `python3 tests/detached-tasks/run_detached_tasks_suite.py` | 28/28 cases pass, exit 0 |
| IFC suite (independent) | `python3 tests/ifc/run_ifc_suite.py` | 19 passed, 0 failed, exit 0 |
| Refinement suite (independent) | `python3 tests/refinement/run_refinement_suite.py` | 41 passed, 0 failed, exit 0 |
| Specialization suite (independent) | `python3 tests/specialization/run_specialization_suite.py` | 10 passed, 0 failed, exit 0 |
| Assurance suite (independent) | `python3 tests/assurance/run_assurance_suite.py` | 35/35 cases pass, exit 0 |
| Post-V1 closure audit (independent, no-write) | `python3 tests/post-v1/run_post_v1_suite.py --with-suites --json` | exit 0; status `complete`; 7/7 items, 99/99 checks, 0 failed, 0 skipped, 6 baseline checks; 14 cargo runs, 156 tests; stdlib 358/358; runtime-evolution 58/58; tracked results unchanged |
| Self-host bootstrap path (independent) | `bash scripts/selfhost-bootstrap.sh <temporary-dir>` | exit 0; stage1_out and stage2_out both 3,754,809 bytes, SHA-256 `2f591138c41c6fbb0ea68f83bbfaeff85e9c432b51ad3870908f1e859d724776`; `PASS stage1 == stage2 TIR (byte-identical) and stage2 == stage3 object (byte-identical)` |
| Raw registry probes (independent) | local socket probes against `themis-registry serve --request-timeout-ms 500` | 7/7 probes pass (see section 4.1) |
| Self-host recorded result | tracked `tests/selfhost/RESULTS.json` | 105/105 checks, revision `b363053e...`, working tree clean, elapsed 61.6 s |
| Post-V1 recorded result | tracked `tests/post-v1/RESULTS.json` | 7/7 items, 99/99 checks, 6 baseline checks, 2 suite runs, measured head `cf29734b...` with 19 tracked documentation/result updates pending at that run (now R3); closure record states this provenance |
| Mutation report and pins | report SHA-256 recomputation and pin grep | report SHA `a6679521...`, revision `a90e368d...`, 129/129/0/0, 125/125 rules fully killed, 362766 ms; all pin locations carry the refreshed SHA (README cites the short revision `a90e368d`); assurance runner constants match; old pins appear only in historical 0.2.x rows and annex history |

The independent registry probes used raw TCP connections and produced:

| Probe | Expected | Observed |
|---|---|---|
| B1: connect, wait 200 ms (budget 500 ms), send complete health request | 200 OK | `HTTP/1.1 200 OK` |
| B1: send head in two writes 100 ms apart | 200 OK | `HTTP/1.1 200 OK` |
| M1: `Host: evil.example` and `Origin: https://evil.example` on a read | 403 Forbidden | `HTTP/1.1 403 Forbidden` |
| M1: missing `Host` | 400 Bad Request | `HTTP/1.1 400 Bad Request` |
| M1: yank with `Content-Type: text/plain` | 400 without parsing | `HTTP/1.1 400 Bad Request` with the Content-Type message |
| B2: 30,000-deep JSON yank body | 400, nesting-depth message, process alive | `HTTP/1.1 400 Bad Request` with `nesting depth` |
| B2: health after the deep body | 200 OK, process still running | `HTTP/1.1 200 OK`, process alive |

## 4. Verification by owner-objective area

### 4.1 Distributed runtime and loopback remote registry

**What exists.** `themis-registry` (specification [THEMIS-REG-001](../../spec/registry/themis-registry.md) 0.1.1) is a
loopback HTTP/1.1, content-addressed, token-gated registry with publish,
fetch, verify, yank, list, info, health and shutdown commands. `themis-dist`
(specification [THEMIS-DIST-001](../../spec/distributed/themis-distributed-runtime.md) 0.1.1) is a set of loopback nodes with remote
dispatch and cancel, caller allowlists and caller-bound opaque capability
tokens, class/rights policy checks, invocation deadlines, cooperative
cancellation, a deterministic expression evaluator and a process-isolated
native executable bridge. Neither executes TIR, bytecode or standard-library
modules; the distributed runtime is not a cluster scheduler.

**Review fixes verified.**

- **B1 (non-blocking accepted sockets).** `compiler/crates/registry/src/http.rs`
  and `compiler/crates/dist/src/http.rs` switch the accepted socket back to
  blocking mode in `read_request`, apply one wall-clock deadline over the whole
  head and body, derive each read timeout from the remaining budget and write
  the `100 Continue` interim response before reading the body. The
  `read_until_head` loop never reads past the head budget. `server.rs` still
  accepts from a non-blocking listener, but the accepted stream is made
  blocking before any I/O. The regression cases
  `registry_segmented_requests_and_expect`,
  `registry_request_read_trickle_deadline`, `registry_request_read_timeout`
  and their `dist_*` counterparts pass; the independent raw probes confirm the
  delayed and segmented requests return 200 rather than an immediate 408.
- **B2 (unbounded JSON nesting).** `compiler/crates/tir/src/json.rs` bounds
  recursive descent with `MAX_DEPTH = 256` (an error at depth 257), with unit
  tests for excessive array and object nesting. Registry, distributed and LSP
  bodies parse through that strict parser; a deep `index.json` or node
  configuration fails closed at startup. Regression cases
  `registry_deep_json_rejected` and `dist_deep_json_rejected` pass; LSP C36
  passes (200-deep parses and yields -32600, 300-deep and 30,000-deep yield
  -32700 with `id: null`, process alive and shutdown clean). The independent
  raw probe returned 400 with the nesting-depth message and the server stayed
  healthy.
- **M1 (Host/Origin/Content-Type policy).** `validate_request_origin` runs
  before routing on reads and mutations: a loopback `Host` at the listener
  port is required, a present `Origin` must be the same loopback origin, and
  mutation/dispatch/cancel bodies require `Content-Type: application/json`
  (parameters allowed) before parsing. `registry_host_origin_policy`,
  `registry_content_type_policy`, `dist_host_origin_policy`,
  `dist_content_type_policy` pass; the independent probes returned 403, 400,
  400 and 400 as expected. THEMIS-REG-001 section 3.2 and THEMIS-DIST-001
  section 3.2 state the browser and DNS-rebinding threat model and that the
  policy is not authentication against other local processes.
- **M2 (`cluster --cancel-after-ms`).** `dist/src/cli.rs` parses the flag for
  both `call` and `cluster`, threads it through the shared dispatch helper and
  bounds the helper join wait on the success path. Specification section 5
  and the design record match; `dist_cluster_cancel_after_ms` passes.
- **M3 (workspace symlink containment and budgets).** `compiler/crates/lsp/src/workspace.rs`
  skips symlinks encountered inside roots using `DirEntry::file_type` and
  `symlink_metadata`, canonicalizes roots and candidate files, checks
  containment before indexing and before reads, de-duplicates canonical paths
  and enforces 1 MiB per file, 16 MiB total bytes, 2000 files, 4096 directories
  and 512 results. C37 (symlinked directory, symlinked file, nested symlink,
  symlinked configured root) and C38 (16 one-MiB files indexed, 17th excluded,
  oversize file skipped, deterministic and ordered results) pass; THEMIS-LSP-001
  section 6.7 and section 10 and `docs/design/lsp-symbols.md` state the policy.

**Minor and nit findings from the independent review.** Verified in code and
suites: token comparison now hashes both tokens with SHA-256 and XORs a fixed
32-byte loop with no length-dependent loop (m1, with the claim narrowed in the
specifications and design reports; dist scans the whole grant table without an
early exit); the registry client validates names, versions and list entries
before building request targets and `verify` does not follow a malicious
package-list version (m2); the dist client validates each response record
against its own closed member set, validates export entries and the closed
error record (m3); timeouts are bounded to 1 to 3,600,000 ms and drain to
`i64::MAX` with an `i64::MAX` echo case (m4, n6); state, blob and config reads
check metadata length and use a capped reader before allocation (m5); the
missing docs, reports and suites referenced by the review now exist (m6; see
open item O-02 for the optional machine-readable IFC/refinement/specialization
records); at drain expiry the node cancels remaining in-flight dispatches,
waits up to 500 ms of grace for executable children to be killed and reaped,
returns `DIST-ERR-CANCELLED` and exits with status 0; `dist_shutdown_drain_expiry_kills_exec`
passes (m7). Strict header parsing rejects signed, duplicate and spaced
`Content-Length` headers (n1); the head reader caps at limit plus four bytes
and the exact 8196-byte head case is rejected (n2); the dead dist client error
branch is replaced with a timeout-aware mapping (n3); the LSP cache fingerprint
is documented only as a text fingerprint (n4); the cancel helper join is
bounded to 250 ms and the fast-call-with-long-cancel-delay case passes (n5).

**Limits retained.** Loopback only, no TLS, no peer transport authentication
other than the loopback authority policy, no publisher identity or signing, no
dependency resolution, no replication or remote dependency resolution, no
TIR/bytecode/stdlib execution in the distributed runtime, no scheduler,
placement, retry or consensus, thread-per-connection without admission
control, and token lifecycle limits are declared in the two specifications and
the design reports. One minor hardening observation remains open (O-05).

### 4.2 Bounded self-hosted SB-0.1 bootstrap

[`selfhost/compiler.themis`](../../selfhost/compiler.themis) is a Themis-authored compiler front end for the
declared SB-0.1 subset: scanner, signature pre-scan, parser, TIR emission and
canonical JSON escaping. It exports
`compile_program(source: Text, allocator heap: Allocator) -> Text`.
[`selfhost/launcher.c`](../../selfhost/launcher.c) performs only file I/O around that call: it reads the
source file, calls the exported function with the default heap handle 0,
writes the returned Text on success, prints `ERROR: ...` to stderr and exits 1
on a compiler diagnostic, and exits 2 on usage or I/O errors. It performs no
lexing, parsing, checking or code generation; SB-0.1 has no file I/O builtin,
so the compiler cannot read or write files itself. No embedded expected TIR or
source-sized literal was found in the compiler source. The launcher's
documented limits (regular seekable files via `fseek`/`ftell`, no input-size
cap, no freeing of the returned Text) are recorded in THEMIS-SELFHOST-001
section 3.3.

The fixed-point equations are genuine and are built as documented:

1. stage1 is the library built by the Rust stage0 front end from
   `selfhost/compiler.themis` (with the 4,000,000-frame bootstrap recursion
   budget patched into the TIR metadata) and linked with the launcher;
2. stage1 compiles `selfhost/compiler.themis` to stage1 TIR;
3. stage2 is built by the Rust backend from stage1's TIR for the compiler,
   linked with the launcher, and stage2 compiles the compiler to stage2 TIR;
4. stage1 TIR and stage2 TIR are compared byte-for-byte;
5. stage3 is the object rebuilt from stage2's TIR and compared byte-for-byte
   with stage2's object.

Recorded and independently reproduced results: stage1 and stage2 self TIR are
identical at 3,754,809 bytes, SHA-256
`2f591138c41c6fbb0ea68f83bbfaeff85e9c432b51ad3870908f1e859d724776`; stage2 and
stage3 object files are identical at SHA-256
`ccb82e02d08318cfa3880a5f662d36fdd59cae2deb3aa99ac404fa29f0d1709a`; the
stage0-lowered self TIR is 3,604,596 bytes, SHA-256
`5767690e5e1fbe9a7452dfc9fee5a5f662697dbabf5253840924e0a9e8878ff6`; the
9-program corpus exits identically at stage0, stage1 and stage2 with
stage1/stage2 TIR byte-identical; the invalid program is rejected with exit 1
and no output; the trace, `tir-check` validation and `themis-build` execution
checks pass. The suite records 105/105 checks at clean R3
(`b363053e...`, working tree clean, elapsed 61.6 s); the independent
[`scripts/selfhost-bootstrap.sh`](../../scripts/selfhost-bootstrap.sh) run reproduced the TIR and object equations.

The stage0-to-stage1 comparison is a declared structural projection, not byte
equality; the differences (convert failure-path order, path ids, empty
`lifetime_params` arrays) are documented in the design record and CHANGELOG.
The stage2/stage3 object identity is the same-result comparison described by
DR-ARCH-D11's staged bootstrap shape; it follows from the byte-identical TIR
and deterministic `themis-build`, and the design record states this candidly.
Trust remains in stage0, the LLVM backend, clang, the host runtime and the C
launcher; only the SB-0.1 front end is self-hosted, the backend, LLVM, linker,
verifier, diagnostics, standard library and full V1 language are not, and the
V1 compiler remains Rust. The bootstrap build alone declares the 4,000,000
frame recursion budget; programs emitted by the compiler keep the default
1024. No fixed point, full self-hosting or assurance claim beyond this is made
or supported.

### 4.3 Dependent and refinement types, IFC, effect handlers, specialization and detached tasks

The static tier runs in `themis-check` after the V1 pipeline:
`compiler/crates/typeck/src/ifc.rs` (IFC), `refinement.rs` (the bounded
refinement and indexed-array/dependent slice) and `specialization.rs` (inside
coherence and selection); `check.rs`, `coherence.rs` and `call.rs` wire the
passes. The fixtures and results agree with the specifications:
IFC 19/19 (7 accept, 12 reject, including 2 detached-task fixtures),
refinement 41/41 (18 accept, 23 reject), trait specialization 10/10
(4 accept, 6 reject), and the independent re-run passed all three.

The declared fragments are real and bounded: IFC tracks a per-value label and
a secret PC, rejects explicit and implicit flows to public sinks and observable
operations under a secret PC with `TYP-MISMATCH`, and erases labels at TIR;
refinement proves only a bounded affine-interval/constant fragment over
`refine Int where P` at declared obligation sites and rejects unproven or
unsupported cases; the dependent layer is a declared indexed-array slice with
symbolic equality of parameter/local identities, not general dependent types;
specialization allows overlap only when one impl head is strictly more
specific and the more specific impl is special, with unique most-specific
selection; V1 non-special coherence is unchanged. General dependent types (Pi
types, arbitrary term indices, theorem proving), SMT, refinements in trait or
enum payloads, labels/refinements in TIR or the verifier, and static
data-race/scheduling analysis for detached tasks are not claimed. These
limits are stated in [`spec/language/themis-post-v1-extensions.md`](../../spec/language/themis-post-v1-extensions.md),
[`docs/design/post-v1-static-semantics.md`](post-v1-static-semantics.md) and
[`docs/design/post-v1-runtime-semantics.md`](post-v1-runtime-semantics.md).

The execution tier `themis-post-run` consumes the parser AST directly and
does not call the type checker or produce TIR. It executes deep,
replay-based handlers with multi-shot resumption, abortive and return clauses,
nested handlers and replay-purity checking, and detached tasks on real OS
threads with real `JoinHandle::join` calls (shared cells are mutex-protected;
there is no atomic ordering surface, no cancellation or timeout for detached
tasks, and no determinism guarantee for racing programs). Effect handlers
39/39, detached tasks 28/28 and `themis-post` 12 crate tests pass; the suites
assert real thread identities and overlapping task intervals, not counters
alone. `themis-lower` rejects the guarded post-V1 constructs (handlers,
`perform`, `resume`, detached tasks, user effects, `dependent fn`,
identifier-indexed arrays and `impl special`) before lowering; `secret` and
`refine` erase after static checking and `declassify` lowers as its operand.
The stale claims in [`docs/design/post-v1-language-syntax.md`](post-v1-language-syntax.md) that these
semantics were not implemented were corrected at R3 (finding A-02).

### 4.4 LSP completion and navigation

`themis-lsp` serves `textDocument/completion`, definition, references,
documentSymbol, hover and workspace/symbol with UTF-16 position mapping, a
compiler-symbol index, tolerant recovery for incomplete source and retained
diagnostics. The independent suite run passes 38/38 cases (C01 to C38); the
crate has 68 test functions. C25 covers the advertised capabilities and
encoding; C26 to C32 cover symbols, completion, definition, references, hover,
UTF-16 surrogate pairs and tolerant parsing; C33 to C35 cover workspace
indexing, overlay and cache invalidation and invalid parameters. C36 to C38
cover the review fixes: deep JSON returns -32700 without a crash and the
server stays alive; workspace/symbol never follows symlinked directories or
files outside the root, while a configured root that is itself a symlink is
canonicalized and followed; the 16 MiB total-bytes budget and 1 MiB per-file
cap are enforced with ordered deterministic results. [THEMIS-LSP-001](../../spec/lsp/themis-lsp.md) section 10
declares the limits (document-local references, lexical resolution, no
incremental sync, no semantic tokens, code actions, formatting, rename,
signature help or full LSP 3.17 compliance, 256-level JSON bound, budgets and
symlink policy).

### 4.5 Post-V1 closure list and process-isolated native bridge

`tests/post-v1` independently re-checks the seven items: real TLS provider;
`byte_text` constructor plus SHA-1/base64 in pure source plus codec encode;
host read-back bytes through the host-buffer convention; thread and deadline
task runtime; capability class query; `capability_derive` lowering; and the
process-isolated native executable bridge with the absence of in-process
`dlopen`/`unsafe` in `themis-runtime`. The tracked record at R2/R3 and the
auditor's independent no-write re-run at R4 both record 7/7 items, 99/99
checks, 6 baseline checks, 14 cargo runs (156 tests), 2 live suite runs
(standard library 358/358 and runtime-evolution 58/58) and no gaps. The
independent re-run measured head `af62366d...` and left every tracked
`tests/*/RESULTS.*` file byte-identical.

Key item evidence: TLS is a real macOS Security.framework SecureTransport and
SecTrust provider (TLS 1.2 fixed, explicit anchors only by default, hostname
policy; `tls_loopback` and `tls_accept` real peers; certificate fixtures under
`compiler/crates/host-runtime/tests/certs`). `byte_text` is in TIR 0.0.9,
typeck, lowering and LLVM with native LLVM primitive tests; SHA-1 and base64
are pure Themis source in `std/proto/websocket.themis` with RFC 6455 and RFC
3174 vectors; codec encode is over `byte_text`, `bytes_from_text` and
`bytes_concat`; standard-library fixtures run natively through the harness.
The host-buffer convention is implemented by the five producers and three
portable accessors with whole-value no-partial-copy semantics; the task
runtime uses real host threads, panic capture, idempotent join, cooperative
cancel and the deadline setter; capability class returns closed tags 0 to 5
and -1 for unknown or revoked handles and is bound in the Agent SDK modules;
`attenuate` lowers to TIR `capability_derive` and then to
`_themis_rt_capability_derive` with rights mask bits 1/2/4/8, with the LLVM
build test executing a binary that observes an injected revoke (before 1,
after 0); the runtime crate forbids unsafe code, has only local std-only
dependencies and no build script, and its comment-stripped source contains no
`unsafe`, `dlopen`, `dlsym`, `dlclose`, `libloading`, `extern "C"` or
transmute; `evolution.rs` rejects arguments and spawns the executable directly
with null stdin, mapping exit status to `Value::I64`. Residual limits
(no source-level `capability_revoke` emission, `byte_text` outside DB-1.0,
TLS 1.2/anchors/macOS arm64 only, host-buffer whole-value copy and handles
below 2^32, cooperative task cancellation and deadline, capability class
runtime-only in the Agent SDK modules, nullary `i64` bridge with exit status
0 to 255 and L4 bytecode on the VM) are recorded in
[`docs/design/post-v1-closure.md`](post-v1-closure.md) and remain open as declared limits.

### 4.6 E14 mutation closure and final pins

The 11 survivors of the 0.2.1 campaign were closed by strengthened tests; the
per-mutant review of `mut_ver_02` found an observable difference through the
public `evaluate` boundary, so it is killed and not excluded as equivalent.
The clean campaign at code revision `a90e368d...` records 129 generated, 129
killed, 0 survived and 0 equivalent; verifier rules 57/57, TCTL validators
42/42 and claim mapping 30/30; 125 of 125 declared rules fully killed; class
durations 154523 / 123565 / 84644 ms and total 362766 ms; report SHA-256
`a6679521f2db63cf901d1403adf7483f77a12049135aecd056dab0616c5f734b`.
The report, [DR-ASR-D15](../decisions/DR-ASR-D15.md) revision 3, the annex, policy 0.0.6, README, CHANGELOG,
GATE-11 and GATE-15 re-records at `a90e368d`, [GATE-16](../plan/build-plan.md), the technical roadmap,
the landing page, the manual, the assurance specification and the
documentation index carry the refreshed pins; the assurance runner pins the
same report hash, revision, counts and durations, and `tests/assurance` A29 to
A35 pass in the 35/35 suite. Old pins appear only in historical 0.2.x records,
the annex's history, the policy 0.0.5 revision row and the superseded gate
records. Application-code mutation remains DECIDED out of V1 scope (report
scope decision `out_of_scope`, `gated: false`); thresholds remain 21/25,
19/25 and 59/100 with `threshold_reference` `dr-asr-d15-rev1-e14-v1`; the
mutation evidence is `tested` only and is not proof.

### 4.7 Retained limitations and non-claims

The following are present and consistent in README, CHANGELOG, the landing
page, feature and technical roadmaps, GATE-13/GATE-14/GATE-15/GATE-16 records
and the owning specifications:

- verifier scope limits that are out-of-subset or out-of-fragment (non-Tree
  Borrows aliasing, `unsupported_construct` at the `load`/`unload` boundary, an
  uninhabited `call_indirect` target, composite capability provenance, and
  `proof_rejected` internal consistency), with V1-in-scope unknown count 0;
- RC11 model-checking depth limit and the ABI `LOAD-01` object-file
  out-of-fragment limit, retained without a new claim;
- the process-isolated native executable bridge of THEMIS-REVEVO-001 section
  9.3 item 8 (no in-process loading, nullary `i64` entry points only);
- no real-language-model benchmark baseline (the schema 2.0 model arm is the
  deterministic stub); this is an evidence gap, not a measured model;
- application-code mutation out of V1 scope under DR-ASR-D15 revision 3;
- macOS Apple Silicon ARM64 as the only native target (X-01);
- the absence of automatic source-level `capability_revoke` emission
  (revocation is explicit through the runtime symbol);
- the post-V1 bounded fragments: no general dependent types or theorem
  proving, no TIR lowering of user effects, loopback-only registry and
  distributed runtime with no TLS and no TIR/bytecode/stdlib execution,
  SB-0.1-only self-hosting, and LSP subset limits.

## 5. Findings register

Severity: major means a hard claim/evidence mismatch or a defect with
realistic impact; minor means documentation drift, bounded evidence hygiene or
hardening; nit means wording or optional polish. No blocker was found in the
code or in the claims.

### 5.1 Findings raised by this audit and resolved before the freeze

| ID | Severity | Finding and evidence | Resolution at R4 |
|---|---|---|---|
| A-01 | major (evidence integrity) | At R1 the committed `tests/post-v1/RESULTS.json` recorded 97/97 checks with `conformance_suites: false` and 4 baseline checks, while CHANGELOG, README, GATE-16, the documentation hub, landing page, roadmap and `docs/design/post-v1-closure.md` claimed 99/99 checks and live standard-library/runtime-evolution re-runs. A conformance run had overwritten the earlier 99-check record with a default run. | R3 re-recorded the closure audit with `--with-suites`: 7/7 items, 99/99 checks, 6 baseline checks, 14 cargo runs and 2 suite runs; `docs/design/post-v1-closure.md` records measured head `cf29734b...` and the 19 pending tracked documentation/result updates at that run. The auditor's independent R4 `--with-suites --json` re-run reproduced 99/99 with tracked results unchanged. |
| A-02 | major (design-record accuracy) | `docs/design/post-v1-language-syntax.md` still said "release set 0.2.1", that post-V1 semantics were not implemented here, that the refinement predicate was not enforced and that no secrecy flow analysis existed, contradicting the normative post-V1 extensions artifact, the static semantics record, CHANGELOG and the passing 19/19 IFC, 41/41 refinement and 10/10 specialization suites. | R3 rewrote the document to describe the final static and execution tiers, point to the static/runtime records and the normative artifact, and replace the stale limitations with the bounded-fragment limits. The auditor re-read the revised sections. |
| A-03 | minor (normative companion consistency) | The grammar artifact header and `spec/grammar/conformance.json` stated release set 0.2.1 for artifact 0.0.40, and `spec/grammar/conformance.md` was still version 0.0.38 with no grammar v1.3 fixture plan or recorded results while the grammar artifact cited it for conformance. | R3 changed the release set to 0.3.0, updated the conformance plan status, moved `conformance.md` to 0.0.40 with a v1.3 fixture plan and recorded 146/151/2/146/146 results, and added a 0.0.40 revision row. `check-docs.py` passes 12/12. |
| A-04 | minor (evidence revision and stale design figures) | Self-host evidence was recorded at `a9fae97...` with a dirty tree; `docs/design/selfhost-bootstrap.md` cited elapsed 57.97 s while the tracked result said 55.39 s and described a "~74 KB" module with 193 functions while the source is 80,583 bytes with 201 fn/export declarations. | R4 re-ran the self-host suite alone at clean R3 `b363053e...`: 105/105 checks, working tree clean, elapsed 61.6 s, stage1/stage2 TIR and stage2/stage3 object identities unchanged. The design record and specification record 61.6 s and 80,583 bytes / 201 declarations. The auditor's independent bootstrap script reproduced the fixed point. |
| A-05 | minor (release documentation consistency) | Current-release text still said "At release set 0.2.1 they include" (README); described 20 crates building 25 binaries and 7 library-only crates, and 22 release binaries (README and manual; actual 21 binary-building crates, 6 library-only crates and 25 binaries, with `themis-post` building `themis-post-run`); called grammar 0.0.40 "unchanged" in the CHANGELOG compatibility record; listed registry and distributed runtime as 0.1.0 in the architecture specification revision row; said registry limits were "out of scope for 0.1.0" in the landing page; and anchored current-state statements to 0.2.1 in getting-started and the manual. | R3 corrected all of these. The auditor recounted 27 crate directories, 25 `[[bin]]` entries across 21 crates and 6 library-only crates; README and manual list all 25 binaries; `check-docs.py` and the release-set rules pass. |
| A-06 | minor (evidence provenance wording) | The 99-check closure run measured the R2 commit with 19 tracked documentation/result updates pending; the closure record originally did not explain the working-tree state of the run. | R3 updated the measured-state paragraph in `docs/design/post-v1-closure.md` to name `cf29734b...` and the 19 pending tracked updates. The tracked [`tests/post-v1/RESULTS.json`](../../tests/post-v1/RESULTS.json) records the same measured head and working-tree digest. |

### 5.2 Open minor and nit observations at R4

| ID | Severity | Observation | Suggested action |
|---|---|---|---|
| O-01 | nit (documentation wording) | `docs/design/selfhost-bootstrap.md` section 6 says the result was recorded "on a clean working tree" and immediately adds "(the runner records the dirty working tree; commit this change to make the record clean)", a leftover from the earlier dirty run. The tracked record ([`tests/selfhost/RESULTS.json`](../../tests/selfhost/RESULTS.json), `b363053e...`, clean) is correct. | Open at R4; the release owner confirmed this wording will be fixed in the follow-up documentation/governance commit after R4. |
| O-02 | minor (optional machine-readable record) | `tests/ifc`, `tests/refinement` and `tests/specialization` ship `RESULTS.md` but no `RESULTS.json`, while the other new suites and the older suites provide both. The release makes no claim that these three have JSON records; the review's m6 asked for recorded results, which the Markdown records satisfy. | Optionally add deterministic `RESULTS.json` records for the three suites. |
| O-03 | minor (determinism) | `tests/selfhost/RESULTS.json` and `RESULTS.md` include a generated UTC timestamp and elapsed seconds, so rerunning the self-host suite changes the tracked bytes even when every check and artifact hash is unchanged. Most other suites are byte-deterministic. | Document the timestamps as run metadata or omit them from the tracked record for reproducible evidence. |
| O-04 | minor (documentation precision) | LSP `document_analysis` reads an unopened `file:` URI from disk up to 4 MiB regardless of workspace root containment; THEMIS-LSP-001 states that open documents outside roots are included and that unopened request documents over 4 MiB are not read, but does not explicitly say that unopened request URIs are exempt from root containment. This is the trusted-editor request model, not a demonstrated containment defect (C37 covers workspace/symbol discovery). | Add one sentence to THEMIS-LSP-001 section 10 and `docs/design/lsp-symbols.md` stating the unopened request-URI policy explicitly. |
| O-05 | minor (hardening) | Registry and distributed `write_response` errors are discarded (`let _ =`) and the response write timeout is the remaining time from the request-read deadline set in `read_request`. A large or slow response that finishes near the deadline could truncate silently. The specifications bound the request read and do not claim a response write contract, so this is not a claim mismatch. | Consider a separate response-write deadline and error observation; the B1 blocking-mode fix itself is verified. |
| O-06 | nit (documentation hygiene) | Tracked design records cited process task identifiers and the syntax design record's verification section mentioned a transient failure during concurrent authoring. These are working-record details, not user-facing claims. | Closed after R4: process task identifiers were removed from the tracked design records; the addendum records the closure. |
| O-07 | release-owner action | This audit record must be added to the documentation hub (`docs/README.md` design-record table), the GATE-16 evidence-artifact list / WP-41 row in `docs/plan/build-plan.md`, and optionally the `mkdocs.yml` navigation (which predates the post-V1 documents and does not list them). The auditor's write scope permits only this file. | Open at R4; the release owner confirmed the audit-record rows and link will be added in the follow-up documentation/governance commit after R4. No claim in this audit depends on them. |

## 6. Residual limitations (declared, not closed by this audit)

The audit accepts the release with these limitations, which are declared in
the owning specifications and gate records:

- **Verifier depth and fragment.** Non-Tree Borrows aliasing,
  `unsupported_construct` at the `load`/`unload` boundary, uninhabited
  `call_indirect` targets, capability components carried through composite
  arguments or call results, and `proof_rejected` internal consistency remain
  out-of-subset/out-of-fragment; RC11 full model checking and ABI `LOAD-01`
  remain depth/fragment limits. The V1-in-scope unknown count is 0.
- **Self-host scope.** Only the SB-0.1 compiler front end is self-hosted. The
  backend, LLVM, linker, verifier, diagnostics, standard library and full V1
  language are not; stage0 is the trusted seed; stage0-to-stage1 is a
  structural projection; stage2/stage3 object identity follows from identical
  TIR and deterministic build; the bootstrap recursion budget is 4,000,000
  frames.
- **Post-V1 language fragments.** No general dependent types (Pi types,
  arbitrary term indices, theorem proving), no SMT, no refinement enforcement
  at runtime, no labels or refinements in TIR or the verifier, no TIR lowering
  of user effects or detached tasks, no static data-race or join-discipline
  analysis for detached tasks, and no cross-module or cross-generation
  specialization.
- **Registry and distributed runtime.** Loopback-only HTTP/1.1, no TLS, no
  peer transport authentication beyond the Host/Origin policy, no replication,
  no remote dependency resolution, no TIR/bytecode/stdlib execution in the
  distributed runtime, no scheduler, placement, retry, consensus or
  multi-hop calls, no token lifecycle, and thread-per-connection without
  admission control.
- **LSP.** Declared subset only; no claim of full LSP 3.17, semantic tokens,
  code actions, formatting, rename, signature help, folding, inlay hints or
  pull diagnostics; limits on resolution, references, tolerant parsing,
  incremental sync, symlinks and budgets.
- **Benchmark and mutation.** No real-language-model baseline (the schema 2.0
  model arm is the deterministic stub); mutation score is `tested` evidence
  only, never proof; application-code mutation is out of V1 scope.
- **Native bridge and platform.** Process-isolated executable bridge with
  nullary `i64` entry points, OS exit-status truncation to 0..255, L4
  bytecode on the verified VM, and macOS Apple Silicon ARM64 as the only
  native target.

## 7. Independence, audit limits and conclusion

The auditor did not author the post-V1 implementation, tests or specifications
and wrote only this record. Static review covered the R1 commit (482 files,
about 54,000 inserted lines), the R2 pin changes, the R3/R4 evidence and the
new and changed specifications and design records. Dynamic verification
covered the full Rust test suite, all documentation checks, the new and
security-critical conformance suites, the post-V1 closure audit with live
suites, the independent self-host bootstrap path, raw registry probes and the
mutation report/pin and assurance checks. The full 28-suite conformance run
and the mutation campaign were executed by other agents and verified from
their logs, tracked results, hashes and pins; the auditor independently re-ran
the critical suites and did not re-run the five-minute mutation campaign
because its runner mutates tracked production files. The auditor did not
formally prove the IFC or refinement passes, the parser, the HTTP servers or
the compiler; the findings and verdict are test evidence at the measured
revision, with the review and conformance evidence attached.

No evidence of fabricated outputs, fake I/O, mocked transports or
pre-recorded results replacing execution was found: registry, distributed and
LSP suites drive real sockets and real server processes; the self-host
launcher performs only file I/O around a compiler that cannot access files
itself; detached tasks use real OS threads and joins; the post-V1 runtime
tests execute real `themis-build` Mach-O binaries; and the auditor reproduced
the key equations and probes independently. The remaining open items are
minor documentation, determinism and hardening observations (section 5.2);
none is a blocker, a false claim, a stale count, a stale pin or a security
regression in the implementation.

At release set 0.3.0, revision `af62366d46f7ed1c8d1acb3de4c7f948033bd84a`, the
owner objective is verified within the declared scope, and the release may
proceed with the declared limitations in section 6.

## 8. Re-audit addendum (post-R4 expansion round)

Status: interim independent re-audit record, not the final freeze measurement.

Snapshot: HEAD `2df98ea92f5ec51e2b6d2a2178e57ce2e8f47079` at the time this
addendum was finalized. HEAD moved during the re-audit: the R2 self-host
extension landed in `791d00d` with evidence and documentation commits
`6219404`, `5941bee` and `e898c4f`, and the docs-only release sweep `2df98ea`
followed; all code, test, evidence and result sources are identical between
`e898c4f` and `2df98ea`, which changes release documentation only. The working
tree was not clean at the snapshot: `tests/stdlib/RESULTS.*`,
`tests/bench/RESULTS.json` and `tests/post-v1/RESULTS.*` were being
re-recorded by their owners. In the working tree, `tests/post-v1/RESULTS.*`
show a default-mode re-record at `e898c4f` (97/97 checks, suites not re-run,
12 tracked updates pending), while the committed record still shows the
`c391302` with-suites run at 99/99. The tracked self-host R2 results still
record the earlier `f470a09` tree with `working_tree_dirty: true`. No final
release revision or clean-tree claim is pinned in this addendum; the release
owner will perform the final clean re-records, full conformance and gate
re-records at freeze.

Scope of the re-audit: the post-R4 commits and working-tree changes listed in
section 8.1, the five areas requested for focused review (conservative
capability revocation, record field assignment lowering, LLVM reverse-postorder
block layout, forwarded-handler replay safety and client transport deadlines),
the closed O-01 to O-07 and n4/n5 findings, the standard-library closure, the
R1 and R2 self-host extensions and the refreshed post-V1 closure evidence. The
auditor did not run the full 28-suite conformance campaign or the mutation
campaign; both remain for the release freeze. Dynamic checks were targeted and
read-only: cargo tests, no-write suite modes and temporary-directory probes.
Only this file was written.

### 8.1 Changes since the R4 audit

| Area | Commits / state at snapshot | What the re-audit checked |
|---|---|---|
| O-01 to O-07 and n4/n5 | `dab85a7`, `072c82a`, `43c0725`, `b545ef3`, `e4e4882`, `bfff4fd`, `d0d9600`, `942b0ad`, `3a110f6` | Each finding closure and its evidence (section 8.5) |
| Automatic lexical capability revocation | `3abf1ea`, `f6bce6a`, `fb0b12e`, `e2fbb21`, `d42aed9`; LLVM test updated in the same series | Policy, scope boundaries, escape and composite tracking, ordering, tests and docs |
| LLVM block layout and record field assignment | `4b1c0b3` (RPO layout), `22e55cb` (field assignment rebuild), TCB manifest refresh `ce17560` | Algorithm, TIR/LLVM test coverage, TCB source digests |
| Forwarded effect-handler replay safety | `cc02c42`, spec/design `7e308cd` | Perform resolution walker, clause replay-purity check, new fixtures and crate test |
| Client transport and response-write deadlines | `43c0725`, `3c3841c`, wording `f470a09` | Deadline start before connect, per-phase write timeouts, response-write loop and error observation, tests and narrowed claims |
| Standard-library closure | `1d83367`, `4d86b1b`, `c391302`, `4a310c5` | 363/363 fixtures, real LOAD-02 to LOAD-04 bindings for 7 modules, 20 projection modules, new gap-closure fixtures, harness tests |
| R1 and R2 self-host extensions | `58f0db8`, `12cd5c0`, `2302fac`, `791d00d`, `6219404`, `5941bee`, `e898c4f`; release docs sweep `2df98ea` | Scope and coverage matrix, corpus/gate counts, artifact hashes, honesty of declared gaps, evidence revision state |
| Post-V1 closure evidence | `e800381` (PV-6 checks and RESULTS), measured at `c391302` with 19 pending tracked updates; working-tree default re-record at `e898c4f` (97/97, 12 pending) | New PV-6 automatic-revoke checks, 99/99 full record, 97/97 default record and independent no-write runs |

Rust production code changed after R4 in `compiler/crates/tir-lower`,
`compiler/crates/llvm`, `compiler/crates/post`, `compiler/crates/registry`,
`compiler/crates/dist` and `compiler/crates/lsp`; the verifier and translator
production sources did not change (section 8.4).

### 8.2 Focused review of the new code

No blocker or major defect was found in the five requested areas.

**Conservative automatic capability revocation.** The policy implemented in
`compiler/crates/tir-lower/src/lower.rs` is narrower than the earlier general
lexical-lifetime wording and is consistent across code, tests, specifications
and gate/closure text:

- `capability_derive` instructions are recorded in the innermost lexical
  capability scope (function, region, task or `scope` statement). At scope exit
  and at `ret`, the scope's derived handles are revoked innermost-first after
  pending task joins and scope joins, except handles that are escaped,
  composite-tainted, branch-derived or not auto-revocable.
- `Ret` builds its escape set through `escape_set` whenever the returned type
  can carry a capability (`ty_can_carry_capability` covers capability types,
  records, tuples, enums, options, results, arrays, slices, linear/atomic and
  borrow types). The walker follows `let`/assignment/`move` aliases, aggregate
  and call operands, field bases and branch/join block parameters, so returned
  tuples, `Option` values, records and call-forwarded handles are not revoked
  (this closes the Round 2 composite-return defect).
- `mark_composite_handles` and `taint_derives_since` mark handles placed into
  composites, passed through composite-returning calls or record field rebuilds,
  and handles derived inside `if`/`match` branches. Branch-derived handles do
  not dominate the join block and are treated as opaque; a record rebuild
  (`rebuild_record`, `22e55cb`) taints every capability handle flowing through
  the rebuilt fields (`d42aed9`).
- A capability-typed call result is not auto-revoked because its provenance is
  unknown (it may alias a provisioned root grant or an outer-owned handle).
  Root grants are never added to the derived list. Transferred handles and
  composite-carried handles therefore remain live for program lifetime; this
  is a declared ownership boundary, not a use-after-revoke.
- The eight targeted `tir-lower` revoked/ownership tests and the LLVM native
  test pass: direct scope-exit revoke, returned transfer, move/identity-call
  forwarding, composite return (tuple and `Option` asserted by name), call
  result, root grant, extracted composite and branch join cases. The LLVM test
  now expects the automatic revoke in the library assembly and executes an
  executable with an additional injected mid-scope revoke; it observes before
  == 1, after == 0 and a clean idempotent automatic revoke at the return.
- Residual boundaries: no caller-side revocation of a transferred
  capability-typed call result or of composite-carried handles; derivations in
  branches are not auto-revoked; no distinct runtime capability value
  representation and the boundary-grant carrier remain unchanged. These are
  stated in CHANGELOG, `spec/stdlib/themis-stdlib.md` sections 14.4 and 14.5,
  `docs/design/post-v1-closure.md` section 10.6 and the post-V1 extensions
  artifact. No unsound revoke was found on the reviewed paths.

**Record field assignment desugaring.** `22e55cb` lowers `p.x = v` as
`record_literal` over the old record fields (`field` reads for unchanged
fields) followed by a `let` rebinding, because TIR has no field-write
instruction. Nested field steps recurse through `rebuild_record`. The TIR test
asserts two record literals (initial and rebuilt) and field reads; the LLVM
native test builds and runs the rebuilt record (exit 7). The TCB manifests
record the new LLVM source digests. The re-audit found no silent mutation of
the old value and no capability-revocation interaction defect; the rebuilt
record taints carried handles as composite.

**LLVM reverse-postorder block layout.** `4b1c0b3` replaces declaration-order
block emission with a reverse-postorder walk from the entry block. The
terminator walker covers `br`, both `cond_br` edges, `switch` arms and the
object-form default edge; unreachable blocks are appended in declaration order
and the entry block stays first. This fixes the use-before-def when a scope or
task body defines a value in its own region and a continuation block declared
earlier in the function region reads it. The new native test
`test_scope_body_value_used_by_continuation_block` builds and runs a scope that
reassigns an outer variable and reads it after the scope (exit 1); the
existing capability and record tests still build and run. The LLVM backend
still rejects task instructions as unsupported, so this layout affects
non-task scope/region programs; that native boundary is pre-existing.

**Forwarded effect-handler replay safety.** `cc02c42` adds
`check_forwarded_perform_replay_safe` before a handler body runs. The
`resolve_performs` walker in `compiler/crates/post/src/syntax.rs` resolves
every perform reachable from the handled body and return clause (following
direct calls transitively, bounded by an in-progress set, and nested handler
frames) to own, nested, enclosing or unhandled targets. Every forwarded target
resolved to an enclosing frame must have a clause that is replay-pure,
transitively over operations that clause forwards; an impure forwarded clause
is refused with `POST-RUN-REPLAY-UNSAFE` before the body runs, so no task,
dispatch or resume is executed. Pure forwarding still keeps the deep-handler
value. The new fixtures `e20_forwarded_outer_pure_clause`,
`n21_forwarded_outer_impure_clause` and `n22_forwarded_chain_impure_clause`
pass; the independent suite run records 42/42 cases (20 positive, 22 negative)
and `themis-post` has 13 tests. The specification and runtime design record
the rule and the residual replay-safety limits. No remaining duplicate-side-
effect path was found in the reviewed walker.

**Client transport and response-write deadlines.** `3c3841c` starts the client
deadline before `connect_timeout` and re-arms the blocking write timeout from
the remaining budget before the head and before the body; `43c0725` gives the
server response its own `--response-timeout-ms` deadline with a
remaining-budget write loop (`write_all_until`) and reports failures on standard
error. The earlier wording that the client transport deadline bounds all of
connect, write and read with one absolute wall-clock deadline was narrowed in
`f470a09`: the connect uses the remaining budget, each write phase sets its
blocking socket timeout from the remaining budget, and the response read is
absolute; a blocking write phase can still overshoot by up to one write timeout
when a peer stops reading a large body. This residual is now declared rather
than overclaimed. Registry 32 and dist 37 crate tests (including the
`write_timeout` and `cancel_helper` integration tests) pass; raw socket probes
confirm B1/M1/B2 still hold on the rebuilt release binaries.

### 8.3 O-01 to O-07 and n4/n5 closure status

| Finding | Status after re-audit | Evidence |
|---|---|---|
| O-01 | Closed | `docs/design/selfhost-bootstrap.md` no longer carries the contradictory dirty-tree parenthetical; the clean R4 sentence is retained. |
| O-02 | Closed | `tests/ifc/RESULTS.json` (19), `tests/refinement/RESULTS.json` (41) and `tests/specialization/RESULTS.json` (10) exist, are deterministic (no timestamp or elapsed fields) and match the tracked case directories; `RESULTS.md` files reference them. |
| O-03 | Closed | Tracked self-host records no longer contain `generated_utc` or `elapsed_seconds`; the records state deterministic output and print elapsed only to stdout. The remaining revision/dirty state is an evidence re-anchoring action (RA-05), not the determinism finding. |
| O-04 | Closed | THEMIS-LSP-001 section 10 and `docs/design/lsp-symbols.md` now state explicitly that an unopened `file:` URI supplied to a `textDocument/*` request is a trusted-editor request not required to lie under a configured root, while root containment and symlink skipping apply to `workspace/symbol` discovery. |
| O-05 | Closed | Registry and dist have a separate `--response-timeout-ms` (default 5000, range 1 to 3600000), `write_response` uses a deadline loop, failures are reported on stderr, `tests/registry/tests/write_timeout.rs` and `tests/dist/tests/write_timeout.rs` pass, and the manual, getting-started, CHANGELOG, README and specifications document the flag. |
| O-06 | Closed | Process task identifiers are removed from tracked design records and suite records; the addendum also removes them from the original audit row and header. `grep` over tracked docs, specs and tests finds no remaining `task-<n>` identifiers. Working notes under the untracked review area are out of scope. |
| O-07 | Closed | This audit record is listed in `docs/README.md` (design records), `docs/plan/build-plan.md` (GATE-16 evidence and WP-41 row), `mkdocs.yml` navigation and `README.md` evidence text. |
| n4 | Closed | LSP workspace cache keys use a versioned SHA-256 plus UTF-8 length fingerprint (`072c82a`) with vector/determinism/same-length-change tests; LSP 71 crate tests pass and the 38-case suite passes. |
| n5 | Closed | The dist cancel helper is detached on the success path with a bounded 250 ms wait; `dist_cluster_cancel_after_ms` and `tests/dist/tests/cancel_helper.rs` pass within the 37 dist crate tests. |

Round 2 review items: R2-1 (composite returns revoked) is fixed by the escape
and composite tainting described in section 8.2; R2-2 (transferred/call-result
handles never revoked by the receiver) is resolved by choosing and declaring
the program-lifetime boundary in CHANGELOG, the stdlib specification and the
closure record; R2-3 is mostly fixed in the current 0.3.0 docs but retains the
pending items RA-02 and RA-04; R2-4 is fixed by `3c3841c` and the narrowed
wording in `f470a09`; R2-5 is resolved by declaring composite capabilities
outside ownership tracking without a static rejection; R2-6 is resolved for
determinism by `e4e4882` and the R2 records, with the remaining evidence
re-anchoring tracked as RA-05.

### 8.4 Dynamic verification at the re-audit snapshot

All results below were observed by the auditor. No full 28-suite conformance
run and no mutation campaign were repeated; the post-R4 Rust changes in the
verifier and translator production sources are empty (`git diff a90e368d..HEAD
-- compiler/crates/verify/src compiler/crates/translator/src` is empty), so the
E14 campaign at `a90e368d` still targets unchanged production rules; the
release owner will confirm applicability and pins at freeze.

| Check | Result |
|---|---|
| Full `cargo test --quiet` (Rust sources unchanged through the re-audit commits) | 143 test binaries, 1995 passed, 0 failed, 0 ignored, exit 0 |
| `cargo fmt --all -- --check` | exit 0, clean |
| `check-docs.py` and `--self-test` | 12/12 rules passed; 38/38 self-tests passed |
| Targeted crate tests: tir-lower / post / registry / dist / lsp | 145 / 13 / 32 / 37 / 71 passed, 0 failed (matches the documented 145, 13, 32, 37, 71) |
| targeted LLVM native tests: capability derive/revoke, scope continuation, record field assignment | 3/3 pass; each builds and executes a real executable |
| Suites independently re-run: effect handlers / detached tasks / LSP / IFC / refinement / specialization / assurance | 42/42, 28/28, 38/38, 19/19, 41/41, 10/10, 35/35; all exit 0; tracked results unchanged by these runs |
| Independent standard-library run in `--json` no-write mode | exit 0, status `complete`, 363/363 fixtures, 27 modules, 53 conformance IDs; new revoke, task, os, crypto and real-binding fixtures pass; tracked results unchanged by this run |
| Standard-library harness tests and runner self-test | 52 crate tests passed (28 unit, 24 integration); 62/62 self-tests passed |
| Post-V1 closure `--json` (no-write, default) at `e800381` | 97/97 checks, 15 cargo runs, 0 failed, 0 gaps; includes the new PV-6 automatic-revoke and composite-ownership checks |
| Post-V1 closure `--with-suites --json` (no-write) at the snapshot | Independent re-run completed at head `2df98ea` with 6 tracked working-tree updates pending (this audit record and owner result re-records): exit 0, status `complete`, 7/7 items, 99/99 checks, 15 cargo runs / 164 tests passed, 2 suites re-run (standard library 363/363, runtime evolution 58/58) with tracked results unchanged by the run, 0 gaps |
| Raw registry probes on current release binaries | 7/7: B1 delayed request and segmented head 200; M1 hostile Host/Origin 403, missing Host 400, text/plain mutation 400; B2 30,000-deep body 400 with nesting-depth message and server alive 200 |
| Tracked result changes caused by the auditor | None. The tracked `tests/selfhost` result updates were committed by their owner during the session (`6219404`), and the pending `tests/stdlib`, `tests/bench` and `tests/post-v1` result updates were made by their owners; no auditor run in this table wrote a tracked file |

### 8.5 New findings at the re-audit snapshot

| ID | Severity | Finding | Status at snapshot |
|---|---|---|---|
| RA-01 | high (documentation integrity) | Before the R2 landing, tracked `docs/design/selfhost-bootstrap.md` and `spec/selfhost/themis-selfhost-bootstrap.md` contained literal `__R2_*__` placeholder tokens, and the tracked R1/R2 self-host records were dirty. | Resolved at freeze (section 9): the placeholder tokens are gone and the clean R2 records at `8814a86`/`eb688c7` supersede the dirty self-host records. |
| RA-02 | medium (evidence consistency) | `tests/post-v1/RESULTS.json` at the re-audit snapshot recorded `c3913022...` with 19 tracked updates pending, while `docs/design/post-v1-closure.md` still stated measured revision `cf29734b...`, 14 runs / 156 tests and 358 of 358 fixtures. | Resolved at freeze (section 9): `tests/post-v1/RESULTS.*` records a clean run at `2109ea5` (`measured_worktree.clean: true`, 7/7 items, 99/99 checks, 15 runs / 164 tests, stdlib 363/363, runtime-evolution 58/58); the closure record is updated to `2109ea5`, 363 of 363, 15 runs / 164 tests and a 363 baseline. |
| RA-03 | medium (carried counts) | Current release docs still stated 1967 passing tests across 140 test binaries while the independent run recorded 143 binaries / 1995 passed. | Resolved at freeze (section 9): current-release docs publish 143 test binaries and 1995 passed; the 0.2.x historical counts remain only in historical records. |
| RA-04 | medium (current gate wording) | The GATE-15 re-record at `a90e368d` in `docs/plan/build-plan.md` and the technical-roadmap GATE-15 row still listed "no automatic `capability_revoke` emission" unqualified. | Resolved at freeze (section 9): current-release capability wording in README, CHANGELOG, closure, landing, GATE-16 and WP-41 states the conservative automatic boundary. The GATE-15 limitation sentence is narrowed in the final freeze pass on `5e0b7e6`, staged with the mutation pins (lead/mutation-dev); historical GATE-13/GATE-14 rows keep their recorded text. |
| RA-05 | medium (evidence re-anchor) | Self-host R1 records were dirty at `22e55cb`/`e2fbb21`; R2 records were dirty at `f470a09` (262/262 and 156/156), and the specification and design cited `e800381` dirty=true for the canonical run or recorded hashes. | Resolved at freeze (section 9): clean R2 records at `8814a865ee31b8a0a07d3dc1ab6c4f975ac78588` (canonical, 262/262) and `eb688c745bc1b2e98f20b610c0fa198e910485c8` (corpus, 156/156), both `working_tree_dirty: false`; docs re-anchored at `36f1019`/`5e0b7e6`; THEMIS-SELFHOST-001 published as 0.2.0. The R1 records remain historical dirty runs superseded by the clean R2 records. |
| RA-06 | low (claim precision) | Client transport deadline and write-phase wording overclaimed the absolute write bound before `f470a09`. | Resolved: `f470a09` narrowed the wording; the specs and design records state the per-phase write timeout and the possible one-write-timeout overshoot. Confirmed in the final measurement. |
| RA-07 | info (fact check) | The lead summary described "six" real compiled-TIR LOAD modules; the tracked fixtures, README and design records correctly say **seven** real-binding modules (`std.core.types`, `std.agent.policy`, `std.agent.tool`, `std.mem.region`, `std.sync.task`, `std.log.trace`, `std.proto.websocket`, 21 fixtures) and 20 projection modules. | Closed: no code or doc change needed; external summaries should say seven. |
| RA-08 | low (record correction) | The R4 statement that later commits would be documentation/governance only was overtaken by the post-R4 code, test and evidence changes. | Superseded by the section 8 addendum and the final record in section 9. |

No new blocker or major finding was found in the new code. RA-02 to RA-05 were
documentation and evidence synchronization actions; all are resolved at the
final freeze (section 9), and none changed a test result or the scope of a
claim.

### 8.6 Updated residual limitations

The R4 residual list in section 6 is retained except where superseded below:

- **Capability revocation (supersedes the R4 "no automatic emission"
  limit).** Automatic lexical `capability_revoke` is now emitted for
  straight-line non-composite `attenuate`-derived handles at function, region,
  task or `scope` exit after pending joins. Handles returned or forwarded
  through calls, capability-typed call results, branch-derived handles,
  composite-embedded or composite-extracted handles and provisioned root grants
  stay live for program lifetime and are outside automatic ownership tracking.
  There is no distinct runtime capability value representation; the
  boundary-grant carrier remains a recorded limit. No source `revoke` operator
  exists.
- **Self-host (extends R4).** SB-0.1 plus the R1 and R2 front-end extensions
  (R1: Result, enums, general patterns, Float, general Option, Bytes; R2:
  const, field assignment, panic, effect lists, arena/alloc, let inference,
  tuple/array constructors) is self-hosted; full V1 is not. The compiler still
  has no type checker, borrow/ownership checker, registered diagnostics or
  source maps; `termination`, `Region`, traits/impls, generics, `low_level`,
  `dispatch`/`load`/`unload`, `fn` types and the post-V1 surface remain
  R3-R5/R6 gaps in the coverage matrix. Stage0 and the backend stay trusted.
- **Standard library (extends R4).** 363/363 fixtures pass. LOAD-02 to LOAD-04
  run real compiled TIR functions for 7 modules and the recorded scalar
  projection for the other 20; the genuine boundary is the VM value model and
  instruction set (no Result, record, enum, capability, atomic, float or
  host-call value/instruction), and LOAD-01/LOAD-05 remain real object/verifier
  evidence. Projection is declared, not presented as VM or native execution of
  rich-typed bodies.
- **Existing limits retained:** TLS 1.2/explicit anchors/macOS arm64 only;
  `byte_text` outside DB-1.0; host-buffer whole-value copy and handles below
  2^32; cooperative task cancellation/deadline; capability class runtime-only
  in Agent SDK modules; process-isolated nullary bridge; RC11 and `LOAD-01`
  depth/fragment limits; application-code mutation out of scope; no real-model
  benchmark baseline; single native platform; registry/distributed loopback
  limits; LSP subset limits.

### 8.7 Re-audit conclusion

At the snapshot, the post-R4 code changes are verified for the focused areas
with no remaining blocker or major defect; O-01 to O-07 and n4/n5 are closed;
the standard-library closure, the R1/R2 self-host extensions, the post-V1
PV-6 evidence and the regression fixes pass targeted dynamic checks. The
release is not yet signed off by this addendum: RA-02 to RA-05 require the
documentation/evidence synchronization and clean-tree re-records at the final
freeze, and the full 28-suite conformance, full cargo test and mutation
applicability check remain to be run at the final release revision. Section 9
records the final clean measurement and release sign-off and supersedes this
interim conclusion.

## 9. Final clean measurement and release sign-off

Status: final independent audit record for release set 0.3.0, 1 January 2027.
This section supersedes the interim snapshot and conclusion in section 8 where
they differ.

Final measured tree: HEAD `5e0b7e6370dbee59295868286e095ae80abc1324`, with the
freeze-pass documentation updates on top of it (mutation pins and the GATE-15
limitation wording staged or in the working tree at the time of writing,
committed by the release owner). Rust compiler, runtime and test sources are
unchanged since `e800381b80277fd860ccf198c01b5f7eb98c9a8f`. After `e800381`,
the R2 self-host extension landed in `791d00d` (Themis-authored compiler plus
self-host corpus and runners), `4a310c5` removed build timing from the tracked
standard-library result detail, and the freeze pass updates only the
assurance-campaign pin constants in `tests/assurance/run_assurance_suite.py`
(report SHA-256, measured revision and recorded durations). Documentation
commits after the clean evidence revisions (`2df98ea`, `2109ea5`, `36f1019`,
`5e0b7e6`) do not change the measured code, test scripts or result records.

The auditor did not re-run the full suites for this final section. The clean
records and final owner logs below were read and cross-checked against the
independent runs recorded in section 8, which used identical code and test
sources; no discrepancy was found. This is the audit basis for the sign-off,
not a claim that the auditor itself executed every final run.

### 9.1 Final evidence

| Check | Final measurement |
|---|---|
| Full conformance (`python3 scripts/run-conformance.py`) | 28/28 suites passed, 0 failed, 727.5 s, exit 0 at `2df98ea`/`e898c4f`, with code and test scripts identical at `5e0b7e6` (log `/tmp/conformance-v030.log`) |
| Full `cargo test` | 143 test binaries, 1995 passed, 0 failed, 0 ignored (independent run at `e898c4f`; unchanged at freeze) |
| Post-V1 closure | clean record at `2109ea5d2650d2d7aa164aa0920888daf4cf00aa`: `measured_worktree.clean: true`, 0 tracked changes; 7/7 items, 99/99 checks, 15 cargo runs / 164 tests, standard library 363/363, runtime evolution 58/58, 0 gaps, 0 failed |
| Standard library | 363/363 fixtures, 0 failed, 0 not implemented after the final changes (tracked run at `2df98ea`; re-run by the `2109ea5` post-V1 record) |
| Self-host canonical suite | clean record at `8814a865ee31b8a0a07d3dc1ab6c4f975ac78588`: 262/262 checks (105 SB-0.1 + 156 R1/R2 corpus + 1 gate), `working_tree_dirty: false` |
| Self-host R1/R2 full-language corpus | clean record at `eb688c745bc1b2e98f20b610c0fa198e910485c8`: 156/156 checks (14 positive, 8 negative), `working_tree_dirty: false` |
| E14 mutation campaign | accepted report measured at `5e0b7e6370dbee59295868286e095ae80abc1324`; report SHA-256 `06b0ae4d05659bd0f90dcf2e0810bd5936a74e820016df77e50d1fa76eea4eaa`; 129 generated / 129 killed / 0 survived / 0 equivalent; rule coverage 125/125 (verifier 55, tctl validator 40, claim mapping 30); durations 126636 + 86095 + 58320 = 271069 ms; assurance A29 to A35 pass and the assurance suite records 35/35. Docs-only commits occurred mid-run; the verifier/translator production and mutation-runner sources are unchanged at `5e0b7e6` |
| Release documents | THEMIS-SELFHOST-001 published as version 0.2.0; `docs/design/post-v1-closure.md` updated to clean `2109ea5` / 363 of 363 / 15 runs / 164 tests; cargo totals updated to 143 test binaries / 1995 passed; clean R2 revisions in the general and self-host docs (`36f1019`, `5e0b7e6`); client transport deadline wording narrowed in `f470a09` |

### 9.2 Findings closure at the final freeze

| ID | Final status | Closing evidence |
|---|---|---|
| RA-01 | Resolved | R2 placeholder tokens removed; clean R2 records at `8814a86`/`eb688c7` replace the dirty self-host records. |
| RA-02 | Resolved | Clean post-V1 record at `2109ea5` (7/7, 99/99, 15 runs / 164 tests, stdlib 363/363, runtime evolution 58/58, 0 gaps, clean working tree); closure record updated to the same measured state and 363 fixtures. |
| RA-03 | Resolved | Current-release docs publish 143 test binaries and 1995 passed; historical 0.2.x counts remain only as history. |
| RA-04 | Resolved | Current-release capability wording in README, CHANGELOG, closure, landing, GATE-16 and WP-41 states the conservative automatic revocation boundary; the GATE-15 limitation sentence is narrowed in the freeze pass on `5e0b7e6` together with the mutation pins (lead/mutation-dev); historical GATE-13/GATE-14 rows keep their recorded text. |
| RA-05 | Resolved | Clean R2 canonical record at `8814a865ee31b8a0a07d3dc1ab6c4f975ac78588` (262/262, dirty=false) and clean corpus record at `eb688c745bc1b2e98f20b610c0fa198e910485c8` (156/156, dirty=false); docs re-anchored at `36f1019`/`5e0b7e6`; THEMIS-SELFHOST-001 published as 0.2.0. R1 records remain historical dirty runs superseded by the clean R2 records. |
| RA-06 | Resolved | `f470a09` narrowed the client transport deadline wording; specs and design records state the per-phase write timeout and possible one-write-timeout overshoot. |
| RA-07 | Closed (info) | Seven real compiled-TIR LOAD modules and 20 projection modules; docs and fixtures consistent. External summaries should say seven. |
| RA-08 | Superseded | The section 8 addendum and this final record replace the R4 expectation that later commits would be documentation-only. |

### 9.3 Release sign-off

On the final evidence above, the auditor finds no blocker and no major defect
in the release scope. Release set 0.3.0 (v0.3.0) may proceed within the
declared R2 self-host scope and the residual limitations recorded in sections
6 and 8.6 and in the release records. This applies to the reviewed code, test
and evidence at the revisions above; the final freeze commit of the staged
mutation pins and GATE-15 wording is a documentation action owned by the
release owner.

This sign-off is bounded and does not claim full V1 self-hosting. The
self-hosted compiler covers SB-0.1 plus the R1/R2 front-end extensions (Result,
enums with payloads, general pattern matching, Float, general Option, Bytes;
const, single-level field assignment, panic, effect lists, arena/alloc, let
inference, tuple/array constructors) and is published as
THEMIS-SELFHOST-001 0.2.0. Full V1 self-hosting and the remaining R3 to R6
tiers (type checker, borrow/ownership checker, registered diagnostics and
source maps, and the remaining post-V1 language surface) are NOT complete and
are NOT claimed by this audit. The R4 residual limitations remain except as
updated in section 8.6; declared non-goals and limits include the conservative
capability-revocation ownership boundary, LOAD-02 to LOAD-04 projection for 20
of 27 standard-library modules, the loopback-only registry and distributed
runtime, the single native platform, the deterministic-stub model-arm baseline,
and application-code mutation being out of scope for V1.

## 10. Independent 0.4.0 audit addendum (2 January 2027)

### 10.1 Scope, revision and method

Status: non-normative independent audit addendum. Auditor: independent audit
agent (reviewer-dev), not an author of the post-V1 implementation; write scope
for this addendum: this file only.

This addendum records the independent 0.4.0 audit of the post-0.3.0 release
increments, the task-26 closure and the release documentation. It is not a new
whole-repo audit: sections 0 to 9 remain the independent 0.3.0 whole-repo audit,
and this review relies on those results, the tracked suite records and the
targeted checks below. The audit was read-only except for this addendum.

| Identity | Value |
|---|---|
| Release commit audited | `7964140217d3c67fc4d24f9c10481cb46d33d54f` (clean tree) |
| Verification source revision | `a354fa3` (final conformance and cargo runs) |
| Mutation campaign revision | `e2039a174f9138cf966439d9f3a4c8897886e65d` |
| Release-set date / addendum date | 2 January 2027 / 2 January 2027 |

`git diff --name-status a354fa3..7964140` contains documentation, specification,
preservation-result and preservation-schema changes only. After mutation
revision `e2039a1`, the only non-documentation changes are test count
alignments in `compiler/crates/verify/tests/verify.rs`,
`compiler/crates/tir-check/tests/` and `compiler/crates/dist/src/resource.rs`,
plus assurance/preservation records; the dist change is comment-only and no
verifier or translator production source changed. The mutation campaign was
measured at `e2039a1` and was not rerun at `a354fa3`.

### 10.2 Blocking findings and closure

The initial audit at `520ac33` found two blocking normative inconsistencies and
reported stale release-document pins. All were fixed and re-audited:

- **B1, ABI 0.6.0 TIR pin.** The ABI profile now records consumed TIR `0.0.9`
  (the V1 no-import emission within the accepted `0.0.7`-`0.0.10` window) in the
  artifact, its JSON Schema title/description/constants and the spec index;
  additive `0.0.10` external-reference constructs are declared outside the
  profile record literals. Native evidence is recorded on the `0.0.9` tuple.
- **B2, preservation artifact.** THEMIS-PRES-001 is republished as PATCH `0.0.6`:
  the header, section 8.1 version fields (`0.0.6`, `DB-1.0`, bytecode `0.0.2`,
  TIR consumed `0.0.9`), the consumed-version rule and the JSON Schema agree;
  the three seed manifests and hashes are unchanged. `check-preservation.py`
  and the 22-case preservation suite pass.
- **N1/N2, stale release-document pins.** The build-plan companion-artifact
  table, documentation-index preservation description (including the final
  `DB-1.0` wording in `7964140`), packaging TIR range and the historical
  evidence/policy pin notes were corrected; the preservation revision table is
  contiguous. The final release docs consistently record final freeze pins and
  mark formatting as a declared residual.
- **N4, distributed resource comment.** The comment now matches the explicit-rate
  checkpoint throttling implemented by the shared runtime contract.

No blocking finding remains in the scoped 0.4.0 release review.

### 10.3 Evidence

**Task-26 closure.** Previously verified at `8bf17c5`/`ec50dee` and unchanged
at the release source except for added tests and the comment-only dist edit:
arena-owned host-buffer invalidation on `arena_destroy`/`finish_runtime` (stale
`buf_len`/`buf_copy`/`buf_release` return `-1`, never read freed memory);
verifier effects/signature/record/capability tamper rejection as
`MOD-ERR-INTERFACE-MISMATCH`; launcher length-bounded output scanning
(`text_contains`) and last `--memory-limit` wins (5/5 launcher regression);
TOTAL_CORES/USABLE_CORES resource/scheduler mirroring; explicit
`THEMIS_RESOURCE_CPU_BUDGET_US=0` rejected with `RES-E-CPU-BUDGET-FORMAT`;
`fs_read` closed `1..=1_048_576` bound; and the 40/40 R6 selfhost checker
evidence/docs.

**New post-`ec50dee` work reviewed.** The 50 ms stage0 in-process RSS watchdog
is armed by `themis-build`, `themis-lower`, `themis-check` and `tir-check`,
emits `RES-E-COMPILER-MEMORY` and exits 70 with the declared residuals
(unsampled clang/linker children, 50 ms/asynchronous partial-output window,
sampling inactive outside macOS/Linux). The task-32 R3 slice validates the
ambient runtime contract at VM/post/dist startup, checks CPU budgets at
interpreter checkpoints, enforces post task caps and maps dist overruns to
`DIST-ERR-RESOURCE` without killing the node; value/heap accounting and the
remaining per-invocation/thread/cap gaps are declared. Stage 3a checks and
lowers modules against provider interface records, rejects tampered provider
TIR/contract records, and preserves provider-body independence; the external
enum caveat remains as documented. Package manifest 1.1 and the module table
are published and checked, while the build driver consumption is explicitly
not claimed. TIR 0.0.10 publishes 54 instruction kinds, 50 positive + 46
negative fixtures and the `0.0.7`-`0.0.10` window; the post-V1 closure record
and TCB manifests were refreshed.

Targeted checks run by this auditor:

| Check | Result |
|---|---|
| `cargo test -p themis-host-runtime --test resource_stress` | 8/8 passed |
| `cargo test -p themis-runner --test runner` | 16/16 passed |
| `cargo test -p themis-vm -p themis-post -p themis-dist --test resource_contract` | 2/2 VM, 6/6 post, 5/5 dist passed |
| `cargo test -p themis-modules --test permodule --test interface --test split --test separate` | 9/9, 5/5, 3/3, 3/3 passed |
| `python3 tests/imports/run_imports_suite.py` | 43/43 cases passed; reversed import order passes `tir-equal`/`executable-equal` |
| `python3 tests/preservation/run_preservation_suite.py` | 22/22 cases passed |
| `python3 spec/preservation/check-preservation.py` | PASS: 3 seed manifests hash-checked, 2 seed records, 7 negative probes rejected |
| `python3 scripts/tir_ref.py verify-dir spec/tir/fixtures` / `--self-test` | 50 verified, 46 negative rejected, 0 failures / 147 passed |
| `python3 spec/packaging/check-package.py` | PASS: 11 seed records, 47 negative probes rejected |
| `ABI_SUITE.json` validation against ABI 0.6.0 schema | valid |
| `python3 scripts/refresh-tcb-manifests.py --check` | all six TCB manifests unchanged |
| Mutation report | SHA-256 `cc5e49a897bdfe28f3cdfbbad3dd94474954ef62b352dad237a76f68466a6282`, revision `e2039a1`, 129/129/0/0, 125/125 rules, 298859 ms |
| `python3 scripts/run-conformance.py --list` | 36 suites discovered |
| `cargo fmt --all --check` | non-zero with diffs in multiple files; declared formatting residual |
| `python3 scripts/check-docs.py` | 12/12 rules passed |

**Final release totals.** The release-engine measurements recorded in the
release documentation at `7964140` and supplied to the auditor are: conformance
36 of 36 suites passed, 0 failed, 1017.2 s total; `cargo test --workspace
--no-fail-fast` 2203 passed, 0 failed, 0 ignored across 170 test binaries, both
at source revision `a354fa3`; and the E14 mutation campaign at `e2039a1` with
129 generated / 129 killed / 0 survived / 0 equivalent, 125/125 rules,
298859 ms and the report SHA-256 above. The auditor verified the 36-suite
inventory, the mutation report hash/counts and the consistency of these pins
across the release documents, but did **not** rerun the full conformance,
cargo or mutation campaigns and does not independently certify those totals.

### 10.4 Limits and conclusion

- The final conformance, cargo and mutation totals are the release engine's
  recorded measurements at the revisions above; they are not independently
  remeasured in this addendum.
- `cargo fmt --all --check` is not clean on several new files. This is a declared
  formatting residual; no formatting-clean claim is made for release set 0.4.0.
- The selfhost artifact remains the 0.5.0 working record with dirty-tree records
  at `c2818d63...` and `86cbf8cf...`; the clean-tree refresh was not completed.
  The R9 backend is a prototype TIR subset: R9.0-R9.7 and C1/C2/C3 fixed-point
  evidence do not exist and the generator still depends on the C driver, Rust
  host runtime, stage0 and clang. No full V1 self-hosting, self-contained
  compiler or PGO claim is made.
- This addendum does not re-audit the full 0.3.0 whole-repo scope or the R9
  Mach-O emitter implementation in depth; sections 0 to 9 remain the 0.3.0
  audit and its declared limits. The performance baseline is non-normative.
- The release documents at `7964140` correctly state that this addendum was not
  yet recorded at that commit and identify the build-plan lead-update item. The
  maintainer owns replacing that item and any release-document wording intended
  to describe the tagged revision after this addendum is committed.

On the evidence reviewed, the auditor finds no blocking finding in the 0.4.0
release increments and release set 0.4.0 may proceed within the declared
limitations, including the formatting residual and the selfhost/R9 gaps. This
addendum is bounded: it does not certify the final totals independently, does
not claim a clean-format release, and does not claim a full self-hosted or
self-contained compiler.

## 11. Independent 0.5.0 audit addendum (2 January 2027)

### 11.1 Scope, revision and method

Status: non-normative independent audit addendum. Auditor: independent audit
agent (reviewer-dev), not an author of the post-V1 implementation; write scope
for this addendum: this file only.

This addendum records the independent 0.5.0 audit of the post-0.4.0 release
increments, including the package-aware build driver, the R9 target runtime and
driver, R3 memory accounting, the optimized host-runtime archive, selfhost R6.6,
the TCB/mutation refresh and the release documentation. It is not a new
whole-repo audit: sections 0 to 9 remain the independent 0.3.0 whole-repo audit
and section 10 remains the independent 0.4.0 audit addendum. This review relies
on those results, the tracked suite records and the targeted checks below. The
audit was read-only except for this addendum.

| Identity | Value |
|---|---|
| Release commit audited | `1b28e633c1ec050725e93050dd71edbb55c25842` (clean tree) |
| Verification source revision | `a6a24bf270d839ad80de9378d43d921295f30437` (final conformance and cargo runs; mutation campaign) |
| Mutation report commit | `f9b935e` (report measured at `a6a24bf`) |
| Selfhost clean evidence | canonical `f9b935e` / `RESULTS` at `0ae29f0`; corpus `b4e198f` / `RESULTS` at `87dc24e`; workspace `0ae29f0` / `RESULTS` at `b4e198f` |
| Release-set date / addendum date | 2 January 2027 / 2 January 2027 |

`git diff --name-status a6a24bf..1b28e63` contains documentation, specification
and packaging/registry test-check metadata and result files only; no compiler,
runtime or selfhost production source changed after the verification source.
The post-verification THEMIS-PKG-001 PATCH `0.1.1` (`19df418`) changed the
package specification, its JSON Schema metadata, `spec/packaging/check-package.py`
and `tests/packages` metadata/runner wording; the auditor reran the affected
package and registry checks described below. The final verification source for
the product code and the full-suite totals remains `a6a24bf`.

### 11.2 Blocking findings and closure

The initial 0.5.0 audit at `5da600a` found one blocking normative inconsistency:
THEMIS-PKG-001 `0.1.0` (the version published in the `v0.4.0` tag) still stated
that `themis-build` did not consume the module table and recorded 56/56 package
cases, contradicting the 0.5.0 driver implementation and its own section 9.4.
It was fixed and re-audited:

- **Package PATCH `0.1.1` (`19df418`, swept in `1b28e63`).** The specification
  now records that `themis-build --workspace` consumes the verified module table
  for canonical package manifests after lock/MVS, checks module header IDs,
  emits `themis.build_plan.v2` and leaves `themis.build_plan.v1` unchanged for
  prototype/scan workspaces. Section 10.5 describes the driver integration;
  sections 11.3/11.4 retain the real limits (plan is not provenance, no object
  digests in the plan, no package fields in TIR/object metadata, data-only
  packages omitted, no interface pins in schema 1.1 entries, no runtime loader);
  counts are 66/66 packages (10 driver cases), 50/50 imports and 55 crate tests.
  The JSON Schema title/description and artifact version fields are `0.1.1`;
  manifest record schemas remain 1.0/1.1 and the module table record is
  unchanged. `check-package.py` now checks the publication metadata in lockstep
  and passes with 11 seed records and 47 negative probes; the packages suite
  passes 66/66 and the registry suite 55/55.
- **Non-blocking release-document corrections (`5da600a`, `8da60d1`, `1b28e63`).**
  The imports breakdown is 11 positive + 37 negative + 2 legacy = 50; the
  module-imports design note now records TIR 0.0.10 and the same breakdown; the
  package-module-table note reflects the PATCH publication; R9 wording now
  distinguishes 13 target cases (12 TIR + 1 fail-closed unsupported) from 13
  audited artifacts (12 TIR-mode 66,560-byte images + 1 template 16,640-byte
  image); the archive-determinism claim is scoped to repeat builds in the
  recorded environment; the registry's THEMIS-PKG-001 pin is 0.1.1; and the
  old package-reproducibility report is labelled historical.

No blocking finding remains in the scoped 0.5.0 release review.

### 11.3 Evidence

**Post-0.4.0 work reviewed.** The package-aware build driver and
`themis.build_plan.v2` (`c258d9a`) resolve canonical schema 1.0/1.1 manifests
through `themis_pkg::module_table`, verify lock/MVS and package content, map
module IDs to verified sources with `<package>:<path>` display, check header IDs
(`MOD-ERR-ID-MISMATCH`) and record root/lock/table hashes, package records,
package/module bindings and extracted interface/import hashes; the v1 plan is
unchanged for prototype/scan workspaces. The R9 work (`ca00452`, `2d27957`)
emits syscall-only target runtime images (12 supported TIR targets at 66,560
bytes plus one fail-closed case), and the Themis-owned bootstrap driver passes
13 cases with 12 outputs byte-identical to the C-harness path. The R3 memory
slice (`ff04900`) adds conservative VM module/frame/environment/value,
post environment/frame/value and dist request/result payload accounting, plus
host-runtime memory-pressure/swap checks and `try_reserve` copies, with the
declared partial-accounting gaps. The archive work (`a6963c1`, `f4892e0`,
`4b824ff`, `a6a24bf`) builds the host-runtime staticlib with `-C opt-level=2
-C codegen-units=1`, exports the same 69 ABI 0.6.0 symbols and refreshes the 65
native executable hash pins. Selfhost R6.6 (`b84a745`) publishes
THEMIS-SELFHOST-001 0.6.0 with bounded traits/impls/coherence and generic
inference, 59/59 typecheck cases, clean canonical 447/447, corpus 340/340 and
workspace 16/16 records, a 7-fragment 369,295-byte Option A aggregate and fixed
point TIR `af024902...` / object `dcbc015e...`. TCB manifests are refreshed for
the LLVM driver source digest `0eac7bc4...`; E14 mutation is clean at `a6a24bf`.

Targeted checks run by this auditor:

| Check | Result |
|---|---|
| `python3 tests/imports/run_imports_suite.py` | 50/50 cases passed |
| `python3 tests/packages/run_packages_suite.py` | 66/66 cases passed |
| `python3 spec/packaging/check-package.py` | PASS: 11 seed records, 47 negative probes, metadata at 0.1.1 |
| `python3 tests/registry/run_registry_suite.py` | 55/55 cases passed |
| `python3 tests/preservation/run_preservation_suite.py` | 22/22 cases passed |
| `python3 spec/preservation/check-preservation.py` | PASS: 3 seed manifests hash-checked, 2 seed records, 7 negative probes rejected |
| `python3 scripts/refresh-tcb-manifests.py --check` | all six TCB manifests unchanged; LLVM digest `0eac7bc4...` |
| `python3 tests/selfcontained/run_backend_subset.py` | 13/13 cases passed; 13 audited artifacts (12 TIR + 1 template), 0 source findings |
| `python3 tests/selfcontained/run_driver_test.py` | 13/13 driver cases passed; 12 artifacts audited; outputs match C-harness |
| `python3 scripts/run_selfcontained_chain.py self-test` | 24/24 mock self-tests passed (`MOCK SELF-TEST ONLY`) |
| `python3 tests/selfcontained-audit/run_selfcontained_audit.py` | 45/45 self-tests passed |
| `python3 tests/selfhost/typecheck-corpus/run_typecheck_corpus.py --no-build --no-write` | stage0 oracle 59/59 (9 positive, 50 negative; 5 build/run, 4 check-only) |
| `cargo test -p themis-modules --test package_plan` | 3/3 passed |
| `cargo test -p themis-host-runtime --tests` / VM/post/dist tests | exit 0; test inventory 152 / 35 / 23 / 49; themis-pkg 55 |
| `python3 tests/runtime-perf/run_runtime_perf_suite.py --no-build` | 24/24 deterministic checks passed |
| Mutation report | SHA-256 `f8dbebd3ae4394ba7a71b22280dc3e113b6c8bcb17a0a648907d28051e6d0fd6`, revision `a6a24bf`, 129/129/0/0, 125/125 rules, 275856 ms |
| `python3 scripts/run-conformance.py --list` | 37 suites discovered |
| `cargo fmt --all --check` | non-zero with diffs in multiple files; declared formatting residual |
| `python3 scripts/check-docs.py` | 12/12 rules passed |

**Final release totals.** The release-engine measurements recorded in the
release documentation at `1b28e63` and supplied to the auditor are: conformance
37 of 37 suites passed, 0 failed, 1028.8 s total; `cargo test --workspace
--no-fail-fast` 2217 passed, 0 failed, 0 ignored across 172 test binaries, both
at source revision `a6a24bf`; and the E14 mutation campaign at `a6a24bf` with
129 generated / 129 killed / 0 survived / 0 equivalent, 125/125 rules,
275856 ms and the report SHA-256 above. The auditor verified the 37-suite
inventory, the mutation report hash/counts and the consistency of these pins
across the release documents, but did **not** rerun the full conformance, cargo
or mutation campaigns and does not independently certify those totals.

### 11.4 Limits and conclusion

- The final conformance, cargo and mutation totals are the release engine's
  recorded measurements at `a6a24bf`; they are not independently remeasured in
  this addendum. The post-verification package PATCH changed only the package
  specification, schema metadata, check tool and test records; the affected
  package, registry and documentation checks were rerun by the auditor.
- `cargo fmt --all --check` is not clean on several new files. This is a declared
  formatting residual; no formatting-clean claim is made for release set 0.5.0.
- Host-runtime archive bytes are repeat-build deterministic in the recorded
  environment, not an absolute cross-environment constant: the recorded baseline
  at `a6963c1` is 19,663,496 bytes (sha `9f078a23...`), while the auditor's
  rerun at `5da600a` produced 19,663,504 bytes (sha `bdfa1334...`) with the same
  source and flags while still passing the suite's repeat-build check. The
  release notes now scope the determinism claim accordingly; the performance
  baseline remains non-normative and environment-dependent.
- R9 is a syscall target runtime and Themis-owned bootstrap driver prototype,
  not a self-contained compiler. The driver is built by stage0/clang and linked
  with `libSystem`; there is no `compile <source> -o <output>` CLI, no
  `C1`/`C2`/`C3` fixed point, no clean-environment compile path or clean VM.
  The chain verifier's 24/24 result is mock self-test plumbing only; its real
  run fails closed with `COMPILE-FAIL`. R9.0-R9.7 remain unimplemented and no
  self-contained compiler or full self-hosting claim is made.
- Selfhost R6.6 remains bounded. `COH-ORPHAN` (multi-module), `COH-GEN-OVERLAP`
  (generation reload), trait/impl method bodies, generic record/enum types,
  monomorphization and const-evaluation limits, diagnostic-text/exact-span
  parity, TIR spans/source maps and full checker acceptance on the compiler
  source remain open. Stage0 remains the trusted seed.
- R3 memory accounting is conservative and partial: exact per-allocation
  tracking, `try_reserve` for VM/post values and maps, post replay/task/report
  JSON, dist parsed/HTTP buffers and temporary expressions, per-invocation
  overrides and record fields, real pressure tests and low-cap soak remain open.
- Package-aware builds are static and no runtime loader exists; the plan is not
  build provenance and retains the recorded limits (no object digests, data-only
  packages omitted, schema 1.1 entries without interface pins, and
  `themis-interface workspace` not consuming the table). The performance
  baseline is non-normative; `lto=fat` was measured but not adopted; PGO, SIMD,
  async I/O and exec-bridge tuning are investigation only.
- The release documents at `1b28e63` correctly state that this addendum was not
  yet recorded at that commit and identify the build-plan lead-update item. The
  maintainer owns replacing that item and any release-document wording intended
  to describe the tagged revision after this addendum is committed.

On the evidence reviewed, the auditor finds no blocking finding in the 0.5.0
release increments and release set 0.5.0 may proceed within the declared
limitations, including the formatting residual, the archive cross-environment
variance, the R9 prototype bounds and the R6.6 checker limits. This addendum is
bounded: it does not certify the final totals independently, does not claim a
clean-format release, and does not claim a full self-hosted or self-contained
compiler or a C1/C2/C3 chain.

## 12. Independent 0.6.0 audit addendum (2 January 2027)

### 12.1 Scope, revision and method

Status: non-normative independent audit addendum. Auditor: independent audit
agent (reviewer-dev), not an author of the post-V1 implementation; write scope
for this addendum: this file only.

This addendum records the independent 0.6.0 audit of the post-0.5.0 release
increments, including the package build-record sidecar, THEMIS-PKG-001 0.2.0,
THEMIS-DIST-001 0.1.4, the automatic-parallelization Stage A analysis, the
selfhost R6.6 continuation and THEMIS-SELFHOST-001 0.7.0, compiler build
performance, the R9 C0 source-subset CLI and compile-only chain, the TCB/mutation
refresh and the release documentation. It is not a new whole-repo audit: sections
0 to 9 remain the independent 0.3.0 whole-repo audit, section 10 the 0.4.0
addendum and section 11 the 0.5.0 addendum. This review relies on those results,
the tracked suite records and the targeted checks below. The audit was read-only
except for this addendum.

| Identity | Value |
|---|---|
| Release commit audited | `43649f01c257b31051b2f0ce628337a7cb4a1fe0` (clean tree) |
| Verification source revision | `a46ea4c0f6ad4a18e07e9bb798ae4c73982f1461` (final conformance and cargo runs; mutation campaign) |
| Mutation report commit | `ab1bddb` (report measured at `a46ea4c`) |
| Selfhost clean evidence | canonical `ab1bddb` / `RESULTS` at `8c9c584`; corpus `97067b4` / `RESULTS` at `c9c4770`; workspace `8c9c584` / `RESULTS` at `97067b4` |
| Release-set date / addendum date | 2 January 2027 / 2 January 2027 |

`git diff --name-status a46ea4c..43649f0` contains documentation,
specification, selfhost result-record and assurance-pin updates only; no
compiler, runtime or selfhost production source changed after the verification
source. The post-verification docs fixes `7fe60e9` and `43649f0` corrected the
selfhost clean-record wording and the TCB manifest scope; the assurance suite
pins were updated at `ab1bddb` to the mutation report measured at `a46ea4c`; and
the selfhost clean results were committed at `8c9c584`, `97067b4` and `c9c4770`.
The auditor reran the affected checks below; the full-suite totals remain the
release-engine measurements at `a46ea4c`.

### 12.2 Blocking findings and closure

The initial 0.6.0 audit at `ba798b5` found one blocking normative inconsistency,
plus a TCB evidence overclaim. Both were fixed and re-audited:

- **Selfhost clean-record contradiction (`7fe60e9`).** THEMIS-SELFHOST-001
  `0.7.0` §8.5 still said the tracked `tests/selfhost/RESULTS.*` and
  `tests/selfhost/corpus/RESULTS.*` records were not rewritten, retained earlier
  clean records and required clean-tree re-anchoring at the next freeze. That
  contradicted the same spec's suite-status table and §8.5 evidence, the actual
  clean records and the 0.6.0 release docs. The spec now records the completed
  clean records: canonical **447/447** at `ab1bddb` (`RESULTS` committed
  `8c9c584`), full-language corpus **340/340** at `97067b4` (`RESULTS` committed
  `c9c4770`) and workspace **16/16** at `8c9c584` (`RESULTS` committed `97067b4`);
  the coverage design record's §11B/§11C are aligned and §11B is marked
  historical.
- **TCB manifest scope (`43649f0`).** The three design manifests
  (`docs/design/tcb-manifest.{development,staging,production}.json`) carry both
  refreshed digests: `TCB-LLVM-LOWER`/`TCB-LLVM-PASSES` `3a0b7118...` and
  `TCB-TIR-OPT` `e3dd3eaa...` (8 non-recursive source files). The spec seed
  development manifest carries the refreshed LLVM digest but keeps
  `TCB-TIR-OPT` pending/uncovered with no digest; the seed staging and production
  manifests omit the bound entries. The release notes, CHANGELOG, README,
  build-plan and assurance/index wording now state this scope precisely instead
  of claiming that all six manifests carry both digests.

No blocking finding remains in the scoped 0.6.0 release review.

### 12.3 Evidence

**Post-0.5.0 work reviewed.** The package build-record sidecar (`33edf87`,
`a46ea4c`) adds the derived `themis.package_build_record.v1` record emitted by
`themis-build --workspace ... --emit-build-record <file>` for merged or separate
canonical package builds, binding root/lock/module-table/plan hashes, compiler
and ABI/TIR identity, module package/table/interface/TIR/object hashes and
artifact outputs; the manifest and module-table record schemas are unchanged and
the release notes retain the sidecar's non-provenance, unsigned and
post-build-verification limits. THEMIS-DIST-001 0.1.4 (`39c70df`, `a2a231b`)
changes executable-bridge polling to 1 ms for the first four checks and at most
5 ms thereafter, with the record schema and resource contract unchanged. The
automatic-parallelization Stage A analyzer (`9b8c3cb`, `f9812ff`) is opt-in and
report-only: its reports set `auto_spawn: false` and `codegen_enabled: false`, and
it is not wired into `themis-build`; there is no Stage B. Selfhost 0.7.0
(`79a8e95`, `8da0494`) publishes the R6.6 continuation — multi-module
`COH-ORPHAN`, cross-module overlap and impl-signature checks, trait/impl method
bodies and generic nominal record/enum types — with 81/81 typecheck cases and
the clean records above. Compiler build performance (`801bc5a`, `a8ef6da`,
`79dcb95`) removes duplicate validation/lowering and the redundant clang probe
pass with byte-identical outputs; the same-source measurement is 36.485 s to
19.759 s (1.85x), with the current capture at 20.387 s. The R9 C0 source-subset
CLI (`c8cfb59`, `ebee15a`) compiles the documented source subset to 66,560-byte
signed targets; C0 -> C1 compile/audit passes, while C1 is the hello application
and C1 -> C2 fails `COMPILE-FAIL`. TCB manifests and the E14 mutation report are
refreshed as scoped above.

Targeted checks run by this auditor:

| Check | Result |
|---|---|
| `python3 tests/packages/run_packages_suite.py` | 73/73 cases passed |
| `python3 spec/packaging/check-package.py` | PASS: 12 seed records, 67 negative probes, build-record hash checked |
| `python3 tests/imports/run_imports_suite.py` | 50/50 cases passed |
| `python3 tests/distributed/run_distributed_suite.py` | 49/49 cases passed |
| `python3 tests/auto-parallel/run_auto_parallel_suite.py` | 11/11 fixtures, 7/7 CLI checks passed |
| `cargo test -p themis-tir-opt --test auto_parallel` | 9/9 integration tests passed |
| `python3 tests/selfcontained/run_source_test.py` | 15/15 source cases passed (14 targets + fail-closed); C0 -> C1 compile/audit pass, C1 -> C2 `COMPILE-FAIL` |
| `python3 tests/assurance/run_assurance_suite.py` | 35/35 cases passed with the re-anchored mutation pins |
| `python3 tests/selfhost/typecheck-corpus/run_typecheck_corpus.py --no-build --no-write` | stage0 oracle 81/81 (16 positive, 65 negative; 5 built/run, 11 check-only) |
| `python3 tests/preservation/run_preservation_suite.py` | 22/22 cases passed |
| `python3 spec/preservation/check-preservation.py` | PASS: 3 seed manifests hash-checked, 2 seed records, 7 negative probes rejected |
| `python3 scripts/refresh-tcb-manifests.py --check` | all six TCB manifests unchanged; LLVM digest `3a0b7118...` |
| TIR-OPT 8-file source digest / `cargo test -p themis-tir-opt --test manifests` | recomputed `e3dd3eaa...` over 8 files; 7/7 tests passed |
| `python3 tests/runtime-perf/run_runtime_perf_suite.py --no-build` | 25/25 deterministic checks passed |
| Crate test inventory (`cargo test -- --list`) | dist 54, tir-opt 46, pkg 55, modules 31 |
| Mutation report | SHA-256 `a75449db13db5ef8418ecc114fc7a06ff3157e538d10089b12bd73d67fd5e71a`, revision `a46ea4c`, 129/129/0/0, 125/125 rules, 311207 ms |
| `python3 scripts/run-conformance.py --list` | 39 suites discovered |
| `cargo fmt --all --check` | non-zero with diffs in multiple files; declared formatting residual |
| `python3 scripts/check-docs.py` | 12/12 rules passed |

**Final release totals.** The release-engine measurements recorded in the
release documentation at `43649f0` and supplied to the auditor are: conformance
39 of 39 suites passed, 0 failed, 949.2 s total; `cargo test --workspace
--no-fail-fast` 2235 passed, 0 failed, 0 ignored across 175 test binaries, both
at source revision `a46ea4c`; and the E14 mutation campaign at `a46ea4c` with
129 generated / 129 killed / 0 survived / 0 equivalent, 125/125 rules,
311207 ms and the report SHA-256 above. The auditor verified the 39-suite
inventory, the mutation report hash/counts and the consistency of these pins
across the release documents, but did **not** rerun the full conformance, cargo
or mutation campaigns and does not independently certify those totals.

### 12.4 Limits and conclusion

- The final conformance, cargo and mutation totals are the release engine's
  recorded measurements at `a46ea4c`; they are not independently remeasured in
  this addendum. The post-verification changes are documentation, specification,
  selfhost result records and assurance pins; the affected suites were rerun by
  the auditor.
- `cargo fmt --all --check` is not clean on several new files. This is a declared
  formatting residual; no formatting-clean claim is made for release set 0.6.0.
- Host-runtime archive bytes remain repeat-build deterministic in the recorded
  environment, not an absolute cross-environment constant: the recorded 0.5.0
  observation of 19,663,496 bytes versus a 19,663,504-byte rebuild remains the
  documented cross-environment variance. The performance measurements and
  baselines are non-normative; thin LTO was evaluated and not adopted and PGO was
  not run. The stage0 build profile remains clang-dominated.
- R9 has no C1/C2/C3 chain. C0 is a stage0/clang-built bootstrap tool linked with
  `libSystem`, not a Tier A0 target; its source front end covers only the
  documented subset. C0 -> C1 compile/audit passes, but C1 is an application and
  C1 -> C2 fails `COMPILE-FAIL`; the compile-only chain record has
  `complete=false` and `release_evidence=false`. No clean-environment compiler
  self-compile, clean VM, self-contained compiler or C1/C2/C3 claim is made;
  R9.0-R9.7 remain unimplemented.
- Selfhost 0.7.0 remains bounded. `COH-GEN-OVERLAP`, monomorphization caps and
  const-evaluation budgets, forward nominal declarations, cross-module duplicate
  names/imports/interface tables, match-arm context-dependent diagnostic codes,
  diagnostic-text/exact-span parity, full registered-diagnostics parity, TIR
  spans/source maps and full checker acceptance on the compiler source remain
  open. No full V1 self-hosting claim is made; stage0 remains the trusted seed.
- Automatic parallelization is Stage A only and report-only; there is no
  automatic spawn, code generation, scheduler change or performance claim.
  Package build records are unsigned sidecars, not embedded in the existing
  provenance or ABI build-provenance records, and retain the recorded limits
  (object artifact kind unit-tested only, data-only packages omitted, no
  post-build re-verification, no runtime loader). Distributed 0.1.4 remains a
  loopback runtime with the recorded resource and networking limits; the 1.50x
  poll measurement is environment-dependent.
- The release documents at `43649f0` correctly state that this addendum was not
  yet recorded at that commit and identify the build-plan lead-update item. The
  maintainer owns replacing that item and any release-document wording intended
  to describe the tagged revision after this addendum is committed.

On the evidence reviewed, the auditor finds no blocking finding in the 0.6.0
release increments and release set 0.6.0 may proceed within the declared
limitations, including the formatting residual, the archive cross-environment
variance, the R9 prototype bounds, the R6.6 checker limits, the Stage A-only
automatic-parallelization scope and the package build-record sidecar limits. This
addendum is bounded: it does not certify the final totals independently, does
not claim a clean-format release, and does not claim a full self-hosted or
self-contained compiler or a C1/C2/C3 chain.

## 13. Independent 0.7.0 audit addendum (2 January 2027)

### 13.1 Scope, revision and method

Status: non-normative independent audit addendum. Auditor: independent audit
agent (reviewer-dev), not an author of the post-V1 implementation; write scope
for this addendum: this file only.

This addendum records the independent 0.7.0 audit of the post-0.6.0 release
increments, including selfhost R6.7 diagnostic parity and the function-span
sidecar (THEMIS-SELFHOST-001 0.8.0), the extended R9 C0 source subset,
THEMIS-PKG-001 0.2.1 consumer build-record verification, external enum
references and layout witnesses in separate compilation, task-66 build memory
admission, task-67 network/TLS readiness, and the TCB/mutation and release-doc
refresh. It is not a new whole-repo audit: sections 0 to 9 remain the independent
0.3.0 whole-repo audit and sections 10 to 12 remain the 0.4.0, 0.5.0 and 0.6.0
addenda. This review relies on those results, the tracked suite records and the
targeted checks below. The audit was read-only except for this addendum.

| Identity | Value |
|---|---|
| Release commit audited | `d4730eacb293ee7cc5123e85db283445077a12c` (clean tree) |
| Code/source revision | `b15b8fd` (latest compiler/selfhost production source; no such source changed after it through `d4730ea`) |
| Conformance revision | `20decc6` (39/39 suites, 0 failed, 1054.1 s) |
| Cargo test revision | `9830f5c` (2253 passed / 0 failed / 0 ignored across 176 test binaries) |
| Mutation campaign revision | `20decc6` (report commit `1c86268`; 129/129/0/0; 125/125 rules; 278008 ms; report SHA-256 `9c3769698672474f5a7e0d36e9e1b36087550af0e3f1e48da37ff078f0102256`) |
| Selfhost clean evidence | canonical `9830f5c` / `RESULTS` at `6c64aa8`; workspace `6c64aa8` / `RESULTS` at `1daf7a2`; corpus `1daf7a2` / `RESULTS` at `20decc6` |
| Release-set date / addendum date | 2 January 2027 / 2 January 2027 |

`git diff --name-status b15b8fd..d4730ea` contains documentation, specification,
test-runner/metadata and result-record changes only; no compiler, runtime,
selfhost or build-script production source changed after `b15b8fd`. The
post-conformance changes are release documentation, assurance mutation pins,
selfhost clean records and the two audit fixes `d4730ea`/`0c389f5`. The auditor
reran the affected checks below; the full-suite totals remain the release-engine
measurements at `20decc6` (conformance/mutation) and `9830f5c` (cargo).

### 13.2 Blocking findings and closure

The initial 0.7.0 audit at `6aeadb1` found one blocking normative inconsistency
and one stale non-normative pin. Both were fixed and re-audited:

- **Selfhost clean-record contradiction (`d4730ea`).** THEMIS-SELFHOST-001
  `0.8.0`'s suite-status table and §8.6 still carried the 0.6.0 clean records
  (`ab1bddb`/`8c9c584`, `97067b4`/`c9c4770`, `8c9c584`/`97067b4`) and said the
  tracked RESULTS were not rewritten and required clean-tree re-anchoring at the
  next freeze. That contradicted the 0.7.0 clean records, coverage §11D and the
  release docs. The spec now records canonical **447/447** at `9830f5c`
  (`RESULTS` committed `6c64aa8`), workspace **16/16** at `6c64aa8` (`RESULTS`
  committed `1daf7a2`) and full-language corpus **340/340** at `1daf7a2`
  (`RESULTS` committed `20decc6`); the 0.6.0/0.7.0 historical sections are kept.
- **PKG companion pin (`0c389f5`).** The build-plan companion table still named
  THEMIS-PKG-001 `0.2.0`; it now records `0.2.1` (PATCH consumer
  `verify-build-record` and TIR hash-record correction) with the 0.2.0/0.2.1
  history. No other current THEMIS-PKG-001 `0.2.0` pin remains.

No blocking finding remains in the scoped 0.7.0 release review.

### 13.3 Evidence

**Post-0.6.0 work reviewed.** Selfhost `0.8.0` (`cb43d78`, `b08b89e`) adds
stage0-shaped diagnostic fields and rendered text with exact parity for 19
marked fixtures across 10 codes, per-file multi-module spans and the
`--span-table` function-span sidecar (`themis.selfhost_span_table.v1`, 860 rows,
149,416 bytes, SHA-256 `e356442d...`), with 81/81 typecheck cases, clean
canonical/corpus/workspace records and fixed point TIR `aea6d736...` / object
`581d83e0...`. The R9 C0 extension (`b15b8fd`) adds records, `div`/`rem`, boolean
and bitwise operations, `Text` byte/slice operations and an extended ABI; 22
source cases pass (21 audited targets plus fail-closed `unsupported_while`), C0
-> C1 compile/audit passes, C1 is the hello application and C1 -> C2 fails
`COMPILE-FAIL`; no C1/C2/C3 chain exists. THEMIS-PKG-001 `0.2.1` (`ded2715`)
adds consumer-side `verify-build-record` over the existing artifact/TIR/plan/
record evidence, with 81/81 package cases, 59 `themis-pkg` tests, 12 seed
records/68 negative probes and a corrected TIR hash record; the sidecar remains
unsigned and outside the ABI build-provenance record. External enum references
and layout witnesses (`948885d`) extend `--separate` with a local witness
checked by the link verifier; 54/54 imports cases, 32 `themis-modules` tests and
132 `themis-llvm` library tests pass, while third-module provider types remain
rejected. Task-66 admission (`b03468f`, `3cddde1`) adds conservative memory
admission to parallel `--separate` object builds with deterministic
pressure-warning/refusal behavior; task-67 (`8faff0c`, `f83bf78`) adds poll-based
accept readiness and `TCP_NODELAY`, and deliberately rejects TLS session reuse.

Targeted checks run by this auditor:

| Check | Result |
|---|---|
| `python3 tests/packages/run_packages_suite.py` | 81/81 cases passed |
| `python3 spec/packaging/check-package.py` | PASS: 12 seed records, 68 negative probes, build-record hash checked |
| `python3 tests/imports/run_imports_suite.py` | 54/54 cases passed |
| `python3 tests/selfcontained/run_source_test.py` | 22/22 source cases passed (21 audited targets + fail-closed); C0 -> C1 compile/audit pass, C1 -> C2 `COMPILE-FAIL` |
| `python3 tests/assurance/run_assurance_suite.py` | 35/35 cases passed with the re-anchored mutation pins |
| `python3 tests/selfhost/typecheck-corpus/run_typecheck_corpus.py --no-build --no-write` | stage0 oracle 81/81 (16 positive, 65 negative; 5 built/run, 11 check-only) |
| `python3 tests/runtime-perf/run_runtime_perf_suite.py --no-build` | 28/28 deterministic checks passed |
| `python3 tests/stdlib/network-perf/run_network_perf_suite.py --no-build --no-write` | 13/13 network/TLS workloads passed |
| `python3 tests/preservation/run_preservation_suite.py` | 22/22 cases passed |
| `python3 spec/preservation/check-preservation.py` | PASS: 3 seed manifests hash-checked, 2 seed records, 7 negative probes rejected |
| `python3 scripts/refresh-tcb-manifests.py --check` | all six TCB manifests unchanged; LLVM digest `43d86024...` |
| TIR-OPT 8-file digest / manifest tests | `e3dd3eaa...` unchanged; TIR-OPT manifest tests 7/7 (`e3dd3eaa...` in the three design manifests) |
| Crate test inventory (`cargo test -- --list`) | pkg 59, modules 32, llvm lib 132 (169 total), host-runtime 152, dist 54, tir-opt 46 |
| Mutation report | SHA-256 `9c3769698672474f5a7e0d36e9e1b36087550af0e3f1e48da37ff078f0102256`, revision `20decc6`, 129/129/0/0, 125/125 rules, 278008 ms |
| `python3 scripts/run-conformance.py --list` | 39 suites discovered |
| `cargo fmt --all --check` | non-zero with diffs in multiple files; declared formatting residual |
| `python3 scripts/check-docs.py` | 12/12 rules passed |

**Final release totals.** The release-engine measurements recorded in the
release documentation at `d4730ea` and supplied to the auditor are: conformance
39 of 39 suites passed, 0 failed, 1054.1 s total at `20decc6`; `cargo test
--workspace --no-fail-fast` 2253 passed, 0 failed, 0 ignored across 176 test
binaries at `9830f5c`; and the E14 mutation campaign at `20decc6` with
129 generated / 129 killed / 0 survived / 0 equivalent, 125/125 rules,
278008 ms and the report SHA-256 above. The auditor verified the 39-suite
inventory, the mutation report hash/counts and the consistency of these pins
across the release documents, but did **not** rerun the full conformance, cargo
or mutation campaigns and does not independently certify those totals.

### 13.4 Limits and conclusion

- The final conformance, cargo and mutation totals are the release engine's
  recorded measurements at `20decc6`/`9830f5c`; they are not independently
  remeasured in this addendum. The post-source changes are documentation,
  specification, test-runner/metadata and result records; the affected suites
  were rerun by the auditor.
- `cargo fmt --all --check` is not clean on several new files. This is a declared
  formatting residual; no formatting-clean claim is made for release set 0.7.0.
- Host-runtime archive bytes remain repeat-build deterministic in the recorded
  environment, not an absolute cross-environment constant; the earlier
  19,663,496-versus-19,663,504-byte observation remains the documented
  cross-environment variance. Timings and RSS are non-normative; the stage0
  build remains clang-dominated, thin LTO was evaluated and not adopted, and PGO
  was not run.
- Selfhost `0.8.0` remains bounded. Exact diagnostic parity covers the 19 marked
  fixtures/10 codes and exact span parity the 5 multi-module negatives; the
  remaining 62 cases carry default structured fields and code/category/
  registry/span-presence checks, and diagnostic ordering is not yet
  stage0-sorted. The sidecar covers functions only (`fn`..`end`), is not the ABI
  `themis.span_table.v1`, and has no ECMA-426/DWARF projection or stage0/LLVM
  tooling integration. `COH-GEN-OVERLAP`, monomorphization caps and
  const-evaluation budgets, forward nominal declarations, multi-module
  interface/import resolution and full checker acceptance on the compiler source
  remain open. No full V1 self-hosting claim is made; stage0 remains the trusted
  seed.
- R9 has no C1/C2/C3 fixed point. C0 is a stage0/clang-built bootstrap tool
  linked with `libSystem`, not a Tier A0 target; its source front end covers only
  the documented subset. C0 -> C1 compile/audit passes, but C1 is the hello
  application and C1 -> C2 fails `COMPILE-FAIL`; the compile-only chain record is
  partial (`complete=false`, not release evidence for a self-compiled compiler).
  The current combined driver source (167,498 bytes) is rejected by the C0 front
  end and measures 377 functions, 2,559 blocks, a maximum of 46 blocks in one
  function, 3,012,388 bytes of stage0 TIR, 14 record declarations and at most 14
  parameters, exceeding the current backend caps (6 functions / 16 blocks per
  function). No clean-environment compiler self-compile, clean VM, self-contained
  compiler or C1/C2/C3 claim is made; R9.0-R9.7 remain unimplemented.
- Package verification is consumer-side and explicit: `verify-build-record`
  hashes existing evidence and never rebuilds, does not verify LLVM/clang
  identity, sign or attest records, and is not a proof the compiler was not
  compromised. The build record remains an unsigned sidecar not embedded in
  `themis.provenance.json` or ABI build provenance; object-kind coverage is
  unit-tested only, data-only packages are omitted from the plan, and there is
  no runtime loader. Separate compilation remains a bounded export subset;
  external enum references require a unique provider enum name and a local
  layout witness, while third-module provider types, external record aliases,
  cross-module function values, generic exports, traits/impls, `--lib
  --separate` and runtime loading remain unimplemented.
- Task-66 memory admission is conservative and partial: the stage0 watchdog
  still covers only the driver process, clang/linker children are not sampled,
  RLIMIT/feedback enforcement remains open, and admission may reduce concurrency
  or refuse a unit even when the OS could fit it. Task-67 network optimization
  leaves blocking receive/send/handshake paths in place; TLS session reuse is
  deliberately disabled and no non-blocking event loop or readiness ABI exists;
  loopback measurements are single-host and non-normative.
- The release documents at `d4730ea` correctly state that this addendum was not
  yet recorded at that commit and identify the build-plan lead-update item. The
  maintainer owns replacing that item and any release-document wording intended
  to describe the tagged revision after this addendum is committed.

On the evidence reviewed, the auditor finds no blocking finding in the 0.7.0
release increments and release set 0.7.0 may proceed within the declared
limitations, including the formatting residual, archive cross-environment
variance, R9 prototype bounds, selfhost 0.8.0 diagnostic/span limits, partial
memory admission and bounded network/TLS optimization. This addendum is bounded:
it does not certify the final totals independently, does not claim a
clean-format release, and does not claim a full self-hosted or self-contained
compiler or a C1/C2/C3 chain.

## 14. Independent 0.8.0 experimental-candidate audit addendum (2 January 2027)

### 14.1 Scope, revision and method

Status: non-normative independent audit addendum. Auditor: independent audit
agent (reviewer-dev), not an author of the post-V1 implementation; write scope
for this addendum: this file only.

This addendum records the independent 0.8.0 documentation audit of the release
set that packages the S28 Option A C1 subset compiler as an **experimental
candidate**. It is not a new whole-repo audit: sections 0 to 9 remain the
independent 0.3.0 whole-repo audit, and sections 10 to 13 remain the 0.4.0,
0.5.0, 0.6.0 and 0.7.0 addenda. This review relies on those results and the
recorded S28 chain/audit evidence, including the second independent review in
section 9 of [option-a-c1-audit.md](option-a-c1-audit.md). The audit was read-only
except for this addendum.

| Identity | Value |
|---|---|
| Release commit audited | `8b323e84e5c49939b1856e1c37ce61c661d71f23` (clean tree) |
| Code/source revision | `01209e9a84f7b7bbc9a5ff0c0330423ec5246a64` (S28 Option A C1 subset compiler) |
| Independent audits | first `7433c64f` (`selfcontained-dev`); second independent review `60f0727a` (`reviewer-dev`) |
| Candidate artifacts | C0' 1,180,544 B SHA-256 `53a9a77d...`; S 122,507 B / 2,203 lines / 272 functions SHA-256 `aae5cc83...`; C1 = C2 = C3 4,767,744 B SHA-256 `c695bc46...` |
| Evidence status | `release_evidence=false`; experimental candidate; not full V1 or full self-hosted |
| Release-set / addendum date | 2 January 2027 / 2 January 2027 |

This was a light documentation and consistency audit. No heavy C1 compile of S
was rerun for this addendum because of the declared memory caution; the audit
relies on the recorded S28 chain (`complete=True`, `fixed_point=True`,
`release_evidence=false`) and first/second independent audit records. No full
conformance, cargo or E14 mutation run was performed for 0.8.0 after S28; the
v0.7.0 records remain historical.

### 14.2 Verified release framing, pins and boundaries

- **Experimental/candidate framing and evidence status.** [v0.8.0 release
  notes](../releases/v0.8.0.md) are titled experimental candidate and state
  `release_evidence=false`, "not a full V1 compiler", "not production-ready",
  and "not a clean-VM/third-party-certified artifact" in the status block and
  honest limits. [README](../../README.md), [CHANGELOG](../../CHANGELOG.md),
  [docs hub](../README.md), [feature](../feature-roadmap.md) and
  [technical](../technical-roadmap.md) roadmaps, [manual](../manual.md),
  [getting started](../getting-started.md),
  [build plan](../plan/build-plan.md) (0.0.41), [documentation
  index](../../spec/documentation-index.md), and the six release-set documents
  (all version 0.8.0, with 0.8.0 experimental-candidate revision rows) are
  aligned. No current 0.8.0 release claim says `release_evidence=true` or
  claims a full V1 self-hosted compiler.
- **Artifact pins.** The release pages consistently record C0' **1,180,544 B,
  SHA-256 `53a9a77d228991c4cea07f91ee2b757f429b368e116061137a0f92ff91f2ad77`**;
  source S **122,507 B / 2,203 lines / 272 functions, SHA-256
  `aae5cc83649fcad5f36f0d7f9dcaa48d5e00ef3d4ce78bd55146a6255d707eac`**; and
  C1 = C2 = C3 **4,767,744 B, SHA-256
  `c695bc466ab57b6fd6eb513a447bc05ba18b2b492c7483952a846211e5f01613`**. The
  checked tree at `8b323e8` has S at the S28 hash (`aae5cc83...`), confirming
  S29 is not present in the release tree.
- **Audits, clean-env and R7/R8.** The release notes and [option-a-c1
  audit](option-a-c1-audit.md) §10 record the first independent audit
  (`7433c64f`) and second independent review (`60f0727a`), Tier A0 pass,
  codesign strict/tamper `-9`, 0 source findings over 7 files, 35 clean-env
  checks with `all_path_isolated: true` and `forbidden_tools_resolvable: false`,
  and four fixtures at all four stages. They explicitly leave **R7 external /
  third-party sign-off pending** and **R8 clean-VM / hidden-dependency closure
  pending**; no clean-VM or external-certification claim is made. The release
  does not claim a new TCB refresh or E14 run; TCB manifests are unchanged.
- **Subset and unsupported matrix.** The release notes and audit record list
  the supported subset (Int/Bool/Text, functions/recursion, let/assignment,
  expression if/match, records and record-literal call arguments, field
  access/assignment, Text operations/equality/ABI, bitwise builtins, argv/fs
  runtime calls, region/allocator heap and the compiler's own source S) and the
  unsupported constructs (loops, imports, traits, generics, enums, arrays,
  bytes, closures, full match forms, string escapes, bump heap, full
  standard-library/package/module system, TIR 0.0.10/diagnostic parity). It is
  not the full V1 language/toolchain, and no full self-hosted V1 claim is made.
- **Memory and S29.** The docs consistently state that C1 compile-S is O(n²)
  and peaks at about **2.62 GB RSS** (recorded audit; reviewer run 2.21 GB), that
  S29 memory/scalability work was **not landed and was reverted**, and that the
  `themis-run` footprint guard (~2–3x RSS; hard ceiling about 3.67 GB on the
  recorded host, clamping a 4096 MB request) currently blocks the C0'->C1
  regression run. This is a candidate limitation, not a release-evidence claim.
- **Verification boundary.** The release notes, README, CHANGELOG, build plan
  and closure record repeatedly state that **no full conformance, cargo or E14
  mutation run was performed for 0.8.0 after S28**, and that the v0.7.0 records
  (39/39 conformance at 1054.1 s, `20decc6`; cargo 2253/176 at `9830f5c`;
  mutation 129/129/0/0 at `20decc6`, report `1c86268`, SHA-256 `9c376969...`)
  are historical and not 0.8.0 measurements. No new 0.8.0 full-suite totals are
  claimed.
- **Policy release-set pin.** THEMIS-POLICY-001 0.0.6 remains unchanged and
  retains its recorded 0.7.0 release-set pin; the 0.8.0 release notes and
  documentation index explicitly state that no policy release-set pin is
  recorded for 0.8.0. This is an intentional unchanged-artifact statement, not a
  missing 0.8.0 pin.
- **Release context and known separate cleanup.** [option-a-c1-audit.md](option-a-c1-audit.md)
  §10 (release-set 0.8.0 experimental-candidate status) and
  [post-v1-closure.md](post-v1-closure.md) §15 align with the release notes and
  the audit sections. The stale top-of-file status in
  `selfhost/selfcontained/OPTION-A.md` and `selfhost/selfcontained/option_a/README.md`
  is a known separate selfcontained-dev cleanup and is not used as a 0.8.0
  release claim; the release pages and audit records carry the accurate S28
  candidate status.

`python3 scripts/check-docs.py` reports **12/12** rules passed at `8b323e8`.
No blocking finding was found in the release documentation or claim boundary.

### 14.3 Limits and recommendation

- This addendum is a light documentation/claim audit; it does not independently
  rerun the S28 C1 compile, full conformance, cargo, E14 mutation, TCB refresh
  or network/perf suites. The recorded S28 chain/audit results and the prior
  reviewer reproduction (task-115) are relied on, including the memory caution.
- The candidate remains bounded: Option A C1 subset only, S29 not landed,
  O(n²)/~2.62 GB compile-S footprint and footprint-guard regression block, R7
  external sign-off pending, R8 clean-VM/hidden-dependency closure pending,
  no full V1 or full self-hosted claim, no clean-machine or third-party
  certification claim, and `release_evidence=false`.
- The release documents at `8b323e8` correctly state that the independent
  0.8.0 audit addendum was not yet recorded at that commit and identify the
  build-plan lead-update item. The maintainer owns replacing that item and any
  release-document wording intended to describe the tagged revision after this
  addendum is committed.

On the evidence reviewed, the auditor finds no blocking finding in the 0.8.0
experimental-candidate release documentation/claim boundary. Release set 0.8.0
may proceed as an **experimental/candidate** release only, within the declared
limits above. This addendum is bounded: it does not certify full V1
self-hosting, a production/stable release, independent full-suite measurements,
clean-VM closure or external sign-off, and `release_evidence` remains false.

## 15. Independent 0.9.0 experimental-candidate audit addendum (2 January 2027)

### 15.1 Scope, revision and method

Status: non-normative independent audit addendum. Auditor: independent audit
agent (reviewer-dev), not an author of the post-V1 implementation; write scope
for this addendum: this file only.

This addendum records the independent 0.9.0 audit of the release set that
packages the S31 Option A C1 subset compiler as an **experimental candidate**.
It is not a new whole-repo audit: sections 0 to 9 remain the independent 0.3.0
whole-repo audit, and sections 10 to 14 remain the 0.4.0 to 0.8.0 addenda. The
review relies on those results and on the recorded S31 evidence, together with
the reviewer's independent Phase-1 S31 conformance check. The audit was
read-only except for this addendum.

| Identity | Value |
|---|---|
| Release commit audited | `20600254679106fc655816b3bd96ef4435945799` (clean tree) |
| Source code | `417d56651f4d6f712059b449ee0ec842eacf9b65` (S31 Option A C1 subset compiler) |
| Release baseline / docs fix | `20041874d57a571cc46ae9eb70b26023e5f5e854` (S31 top-status alignment and `u{75}{` typo fix; docs only) |
| Previous release | 0.8.0 at `8b323e8`; independent audit addendum `f98d4fa` (section 14) |
| Candidate artifacts | C0' 1,329,872 B SHA-256 `3ae1d5f5...`; S 133,096 B / 2,304 lines / 280 functions SHA-256 `52965603...`; C1 = C2 = C3 4,767,744 B SHA-256 `ceb7860c...` |
| Evidence status | `release_evidence=false`; chain `complete=True fixed_point=True`; experimental candidate; not full V1 or full self-hosted |
| Release-set / addendum date | 2 January 2027 / 2 January 2027 |

The reviewer rebuilt C0' and ran the targeted S31 conformance runner (34 cases,
0 failures); no heavy C1 compile of S was rerun for this addendum because of
the declared memory caution. The C1/C2/C3 pin is therefore recorded evidence
only for this review. No full conformance, cargo or E14 mutation run was
performed for 0.8.0 or 0.9.0 after S28; the v0.7.0 records remain historical.

### 15.2 Verified S31 conformance and candidate evidence

- **Specification.** DR-LDS-O03 / THEMIS-GRAMMAR-001 permit only `u{HEX}`
  escapes: uppercase hexadecimal, 1 to 6 digits, no leading zeros (except
  `u{0}`), Unicode scalar 0..10FFFF excluding surrogates, encoded as UTF-8.
  Printable ASCII 0x20-0x7E is literal except `"` and the trigger `u{`;
  backslash is an ordinary literal byte and there are no backslash escapes;
  malformed escapes, raw `u{` and raw control/DEL/non-ASCII input fail closed.
- **Static implementation review.** In `selfhost/selfcontained/option_a/
  compiler.themis` (source `417d5665`), `g_decode` enforces the `u{HEX}`
  grammar and scalar range and emits 1-4 UTF-8 bytes; `g_find_char` skips
  `u{...}` blocks when scanning quotes; decode failure sets `count=-1`, the
  string scan stops and the build fails closed with exit 1 and no artifact.
  No implementation defect was found.
- **Targeted independent run.** The reviewer rebuilt C0' (1,329,872 B, SHA-256
  `3ae1d5f5...`, matching the pin) and ran
  `tests/selfcontained/run_option_a_s31_test.py --c0 ...` without writing
  tracked results: **PASS, 34 cases, 0 failures** (3 escape positives, 26
  fail-closed negatives, 5 narrow byte-identity cases).
- **Committed evidence.** `OPTION-A-S31-RESULTS.json` records 34/34 with the
  three positive targets deterministic/audited/clean-env and exact stdout hex
  (including NUL), and the five narrow target hashes unchanged.
  `OPTION-A-S31-GUARDED-RESULTS.json` records pins C1 = C2 = C3 4,767,744 B
  SHA-256 `ceb7860c...`; chain `complete=True fixed_point=True`,
  `release_evidence=false`; 7 fixtures x 4 stages = 28 stage runs with 0
  failures; 59 clean-env checks with `all_path_isolated: true` and
  `forbidden_tools_resolvable: false`; Tier A0 `overall_ok: true`,
  `source_scan_ok: true`, 0 findings, three artifacts ok, no dylibs, no
  undefined symbols, codesign pass and tamper execution killed `-9`. Guarded
  serial RSS: C0'->C1 at 2560MiB exit 0, peak 2,126,938,112 B / 7.95 s;
  C1->C2 1,210,499,072 B / 3.37 s; C2->C3 1,237,286,912 B / 3.16 s; swap
  unchanged and watchdog not triggered. The S30 natural peak
  2,755,330,048 B (sampled above the cap between watchdog samples) keeps the
  C0'->C1 margin tight; guarded success is not a memory fix.
- **S30 history and gap non-claim.** The non-conformant S30 backslash escapes
  are explicitly corrected in the S30 section banner, the S31 record and the
  Option A top status (`20041874`); the S30 runner/results were regenerated as
  history (13/13) with no current backslash-escape claim. The gap analysis at
  `29f4f0af` is a static planning record: no heavy build, no compile claim,
  and the rich `selfhost/compiler.themis` (404,716 B / 6,242 lines / 860
  function declarations = 858 `fn` + 2 exports) is explicitly not compiled by
  C1.

### 15.3 Verified 0.9.0 release framing, pins and boundaries

- **Experimental/candidate framing and evidence status.** [v0.9.0 release
  notes](../releases/v0.9.0.md) are titled experimental candidate and state
  `release_evidence=false`, "not a full V1 compiler", "not production-ready"
  and "not a clean-VM/third-party-certified artifact" in the status block,
  highlights and honest limits. [README](../../README.md),
  [CHANGELOG](../../CHANGELOG.md), [docs hub](../README.md),
  [landing page](../landing.md), [feature](../feature-roadmap.md) and
  [technical](../technical-roadmap.md) roadmaps, [manual](../manual.md),
  [getting started](../getting-started.md),
  [build plan](../plan/build-plan.md) (0.0.42),
  [documentation index](../../spec/documentation-index.md), and the six
  release-set documents (all version 0.9.0, with 0.9.0 experimental-candidate
  revision rows) are aligned. No current 0.9.0 release claim says
  `release_evidence=true` or claims a full V1 self-hosted compiler.
- **Artifact pins.** The release pages consistently record C0' **1,329,872 B,
  SHA-256 `3ae1d5f514b09a2a50747680eae8431d5fbc5494207f454f0975e9c9a1c7754e`**;
  source S **133,096 B / 2,304 lines / 280 functions, SHA-256
  `52965603906723d5600ede41fa8d6420e6d9b75e79bce12406f12b1ebfa965ed`**; and
  C1 = C2 = C3 **4,767,744 B, SHA-256
  `ceb7860c3d9aa5445c6dd855b3977100e5d84919470a472053a69d4245dd47db`**. The
  checked tree at `20600254` has S at the S31 hash (`52965603...`) and 280
  function declarations, confirming the S31 source is present and unchanged by
  the docs-only baseline `20041874`.
- **S31 correction, memory and runner metrics.** Release pages describe the
  S31 `u{HEX}` correction of S30 backslash escapes, S29-RSS history
  (1,683,308,544 B / 3.44 s; `ecc2aa57...`), S30 history (`d93eb97f...`;
  natural peak 2,755,330,048 B), the S31 guarded RSS figures and tight 2560MiB
  margin, fallback-mmap and inline-mmap reclamation limits, the O(n²) emitter
  and page-granular allocator, and runner commit `39b9c2a9`
  (`--memory-metric rss|footprint`, precedence, invalid-value exits and 53
  library + 20 integration tests). The runner metric changes what the watchdog
  compares, not the budget; no memory-fix claim is made.
- **Subset and gap-doc non-claim.** The supported subset and unsupported
  features (loops, imports, traits, generics, enums, arrays, bytes, closures,
  full match forms, full V1 language/stdlib/packages/toolchain, full
  diagnostics/TIR parity) are declared; emitted targets are mode `0644` and
  require `chmod 0755`. The gap analysis at `29f4f0af` is explicitly static and
  non-claim: the rich 860-function compiler is not compiled by C1, and
  S32-S36 are not implemented by 0.9.0.
- **Audits, clean-env and R7/R8.** Release pages record the first S28 audit
  (`7433c64f`) and second review (`60f0727a`) as history, Tier A0 pass for
  C1/C2/C3, codesign strict/tamper `-9`, 0 source findings, 28 fixture stage
  runs, 59 clean-env checks with `all_path_isolated: true`, and R7
  external/third-party sign-off plus R8 clean-VM/hidden-dependency closure as
  pending. The audits were on the same macOS host/kernel/dyld; dyld shared
  cache, stage0/clang seed trust and project-authored audit heuristics remain
  limits. The release pages do not claim a 0.9.0 audit sign-off at this commit.
- **Verification boundary and history.** All release pages state that no full
  conformance, cargo or E14 mutation run was performed for 0.8.0 or 0.9.0
  after S28; the v0.7.0 records (39/39 conformance at 1054.1 s at `20decc6`;
  cargo 2253 passed/0 failed/176 binaries at `9830f5c`; E14 mutation
  129/129/0/0 at `20decc6`, report `1c86268`, SHA-256 `9c376969...`) are
  historical, not 0.9.0 measurements. TCB manifests are unchanged and the
  formatting residual is declared. Release set 0.8.0, its S28 candidate, its
  section 14 addendum, and 0.7.0 and earlier records remain history and were
  not rewritten.
- **Checks.** `python3 scripts/check-docs.py` passes 12/12 rules at `20600254`;
  the audit snapshot had a clean worktree.

### 15.4 Observations, limits and conclusion

- **No blocking finding** was identified in the 0.9.0 experimental-candidate
  release documentation, S31 conformance evidence or claim boundary.
- **Non-blocking process observation.** The release docs correctly say at
  `20600254` that the independent 0.9.0 audit addendum is pending; the
  maintainer should update the build-plan lead-update line and any "pending
  addendum" wording intended to describe the tagged revision after this
  section is committed. This is the same release-finalization step used for
  prior addenda, not a defect in the audited release set.
- **Bounded audit.** This addendum is a light documentation/claim audit plus
  the targeted S31 static and 34-case conformance check. It does not
  independently certify C1/C2/C3 by recompiling S, does not rerun the full
  conformance, cargo or E14 mutation suites, does not refresh the TCB, does
  not perform clean-VM, network-isolation or syscall-level tracing, and does
  not provide external third-party sign-off. The S31 guarded RSS and chain
  results are recorded evidence relied on here.

On the evidence reviewed, the auditor finds no blocking finding in the 0.9.0
experimental-candidate release documentation, S31 conformance record or claim
boundary. Release set 0.9.0 may proceed as an **experimental/candidate**
release only, within the declared limits above. This addendum is bounded: it
does not certify full V1 self-hosting, a production/stable release,
independent full-suite measurements, clean-VM closure or external sign-off,
and `release_evidence` remains false.

## 16. Independent 0.10.0 experimental-candidate audit addendum (2 January 2027)

### 16.1 Scope, revision and method

Status: non-normative independent audit addendum. Auditor: independent audit
agent (reviewer-dev), not an author of the post-V1 implementation; write scope
for this addendum: this file only.

This addendum records the independent 0.10.0 audit of the release set that
packages the **Option A S38 rich compiler candidate** and the refreshed S38
selfhost records as an **experimental candidate**. It is not a new whole-repo
audit: sections 0 to 9 remain the independent 0.3.0 whole-repo audit, and
sections 10 to 15 remain the 0.4.0 to 0.9.0 addenda. The review relies on those
results and on the committed S38/S32-S37 evidence and refreshed selfhost
records. The audit was read-only except for this addendum.

| Identity | Value |
|---|---|
| Release commit audited | `36cd247dc575960bdd9e0ebe3b7b48cd784e345d` (clean tree) |
| S38 implementation | `8536f7a4a8938e895f3e9001cb9989f61b985b7b` |
| Release baseline / selfhost refresh | `d5637c4674b2e5780730624a70c2c6daf7dc0599` (S38 records refreshed) |
| Previous release | 0.9.0, tag `v0.9.0` = `8dcd7aa9912a9965e950b5e87ca1f6c44d6ec924`; audit addendum section 15 |
| Candidate artifacts | C0' 1,478,560 B SHA-256 `fd56ac70...`; S 149,358 B / 2,502 lines / 280 functions SHA-256 `ff7b8701...`; C1 = C2 = C3 4,767,744 B SHA-256 `be2d7e7a...`; rich source 406,185 B / 6,257 lines / 860 declarations SHA-256 `c2f1f595...`; assembled 410,700 B / 6,330 lines / 865 declarations SHA-256 `af444311...`; rich target 15,007,744 B SHA-256 `33084585...`; output_sink 1,064,960 B SHA-256 `cf8f1512...` |
| Evidence status | `release_evidence=false`; chain `complete=True fixed_point=True`; experimental candidate; TIR backend stage0/LLVM; not full V1 or full self-hosted |
| Release-set / addendum date | 2 January 2027 / 2 January 2027 |

This was a light documentation, claim and recorded-evidence audit. No heavy
C0'/C1 compile or rich-target compile was rerun for this addendum because of
the declared memory caution; the C0'/C1/C2/C3 and rich-target pins are recorded
evidence, while the source hashes on disk at `36cd247d` were independently
computed. No full conformance, cargo or E14 mutation run was performed for
0.8.0, 0.9.0 or 0.10.0 after S28; the v0.7.0 records remain historical.

### 16.2 Verified S38 rich compiler and refreshed selfhost evidence

- **Patch A and rich source.** The source file `selfhost/src/50_checker.themis`
  at `36cd247d` is 113,621 B, SHA-256 `80c96fab...`, and the regenerated rich
  aggregate `selfhost/compiler.themis` is 406,185 B / 6,257 lines / 860
  declarations (858 `fn` + 2 `export version 1 fn`), SHA-256 `c2f1f595...`.
  `OPTION-A-S38-GUARDED-RESULTS.json` records the five-function wrapper
  assembled output at 410,700 B / 6,330 lines / 865 declarations SHA-256
  `af444311...`. Patch A makes rich `check_program` terminate on malformed
  input (`SYN-EXPECTED-TOKEN`, `SYN-UNTERMINATED-STRING`,
  `SYN-DISALLOWED-TOKEN`, `SYN-EXPECTED-EXPR`; JSON, exit 0, no SIGSEGV, no
  temp files); the six `syn_check` cases all pass, while `compile` still exits
  1 with `ERROR: SYN` and no output.
- **Rich target and audit.** C1 compiles the assembled rich source to a
  **15,007,744 B** native target, SHA-256 `33084585...`, twice deterministically
  at 3072MiB RSS cap, with 1,355,366,400 B peak RSS (25.954 s and 26.161 s),
  host free 64% -> 64% and swap unchanged (1478.06 MB). The rich audit is clean:
  `audit_overall_ok: true`, `tier_a0_ok: true`, `geometry_ok: true`, 0 source
  findings, codesign strict pass, tamper execution killed `-9`, no dylibs, no
  undefined symbols and no artifact-string findings; 900-tier geometry exact
  with `LC_MAIN.stacksize` 128 MiB. The focused `output_sink` target remains
  1,064,960 B, SHA-256 `cf8f1512...`, with stacksize 0, confirming the 128 MiB
  stack applies only to out+wide targets.
- **Full-source TIR match.** The S38 rich target compiles the recorded R6.7
  source (404,716 B, SHA-256 `145363b0...`) to **26,397,790 B**, SHA-256
  `aea6d736...`, matching the recorded stage1==stage2 fixed-point TIR digest
  (22.567 s / 2,198,732,800 B; `tir-check` digest `df354ce4...`), and the
  patched S38 source (406,185 B, `c2f1f595...`) to **26,433,726 B**, SHA-256
  `52484409...` (22.535 s / 2,203,107,328 B; digest `227ced8d...`). Both pass
  `tir-check --document` with exit 0 and no temp leftovers. C1 compiles the
  rich compiler to a target, but that target only emits TIR; lowering TIR to
  native code remains the **stage0/LLVM** backend.
- **TIR parity and compile/check contract.** `OPTION-A-S38-GUARDED-RESULTS.json`
  records 9 parity cases all ok: 6 strict, 2 normalized (`text_concat`,
  `hello_write`) and 1 shape-only `json_only` (`records_simple`, rejected by
  stage0). Rich `coverage.obligations` remains `absent` where stage0 reports
  `proven` (Patch B not landed). `compile` mirrors rich `compile_program`
  (syntax to TIR, no typecheck); stage0 `themis-lower`/`themis-build` run the
  V1 checker and reject `TYP-RETURN-MISMATCH`, which `compile` accepts while
  `check_program` reports it.
- **Guarded fixed point, chain and audits.** C0'->C1 261,505,024 B / 3.608 s;
  C1->C2 371,376,128 B / 2.812 s; C2->C3 350,109,696 B / 2.794 s; all exit 0
  under 3072MiB with the watchdog not triggered and swap stable. The real
  `option-a` chain is PASS in 26.61 s (`option-a-candidate-chain`, mock=False,
  `release_evidence=False`), with 40 fixture stage runs and 40 app audits (all
  ok) and 83 clean-env checks with `all_path_isolated: true` and
  `forbidden_tools_resolvable: false`. Tier A0 audits for C1/C2/C3 are ok.
- **S32-S37 substrate.** S34 reduced SHA page-hashing garbage 11.47x and added
  the lazy 4 GiB bump seed allocator: C0'->C1 **254,328,832 B / 4.01 s**
  (C1->C2 359,038,976 B; C2->C3 359,186,432 B; 640-tier probe 761,004,032 B /
  8.6 s). S35 added the 641..900 tier (15,007,744 B target) and `g_find_text`
  batching: 860/900 probes stayed at or below **1,176,354,816 B** RSS under
  2048MiB (the 900-probe second compile is the recorded maximum). Runner
  commit `17f29734` adds the launch-time host-memory preflight
  (`--memory-preflight off|warn|refuse`, default `off`; ambient
  `THEMIS_RESOURCE_HOST_PREFLIGHT`; config `host_memory_preflight`; default 15%
  free / 256 MiB free swap; `RES-W-HOST-MEMORY`; exit 73 `RES-E-HOST-MEMORY`
  in refuse mode), with 77 library + 27 integration runner tests; the
  `tests/runtime-resources` Python suite was not rerun for that slice and its
  26 recorded checks remain historical. S38 revalidation passes S31 34/34,
  S32 16/16, S33a 8/8, S33b 9/9, S34 6/6 and S35 8/8 with existing target pins
  byte-identical; 901 remains fail-closed (exit 1, no artifact).
- **Source pins on disk.** At `36cd247d`, S `selfhost/selfcontained/option_a/
  compiler.themis` is 149,358 B / 2,502 lines / 280 function declarations
  (279 `fn` + 1 `export version 1 fn`), SHA-256 `ff7b8701...`; the rich source
  is `c2f1f595...` as above; `selfhost/src/50_checker.themis` is `80c96fab...`.
  These match the release pages. The C0'/C1/C2/C3 pins are recorded evidence
  from the S38 guarded JSON, not independently rebuilt here.
- **Refreshed S38 selfhost records at `d5637c46`.** The tracked record files
  state canonical **447/447** at `8536f7a4` (`RESULTS` `27b7f361`; 358.54 s,
  stage1 self-compile 1,913,847,808 B / 29.627 s, runner max RSS 2,477,031,424
  B), full-language corpus **340/340** at `3fe125aa` (`RESULTS` `0afbae6f`;
  197.66 s, stage1 2,477,080,576 B / 28.728 s, runner max RSS 2,477,096,960 B),
  workspace bridge **16/16** at `400394e4` (`RESULTS` `c06713de`; 77.25 s, max
  RSS 2,475,425,792 B), and typecheck **81/81** on stage0 and on selfhost
  stage1/stage2. Recorded current artifacts: span sidecar 860 rows / 149,416 B
  SHA-256 `d0d68caf...`; stage1 lowered TIR 25,692,732 B `7989b798...`; stage1
  object `dda1c8a7...`; stage1==stage2 TIR **26,433,726 B** `52484409...`;
  stage2==stage3 object **15,058,168 B** `437bbb17...`; launcher 5/5.
  THEMIS-SELFHOST-001 stays 0.8.0. Pre-Patch-A values (`145363b0...` / 404,716
  B, `aea6d736...` / 26,397,790 B, `581d83e0...` / 15,025,832 B, `e356442d...`,
  old 0.7.0 clean revisions) are explicitly history, not current S38 records.
- **Gap analysis as history.** `docs/design/option-a-full-compiler-gap.md`
  (commit `29f4f0af`) remains the earlier static S32-S36 planning record and is
  labeled historical by the 0.10.0 release notes. The 0.10.0 pages do not make
  a current claim that the rich compiler is uncompiled; older 0.9.0 and OPTION-A
  sections retain the earlier state as history only.
- **Evidence hygiene observation (non-blocking).** The committed
  `OPTION-A-S38-GUARDED-RESULTS.json` `known_limitations` array still carries
  its pre-refresh line that the selfhost fixed-point records are stale after
  Patch A. The current selfhost README/result records were refreshed at
  `d5637c46` and are the current source of truth; the release pages and this
  addendum rely on the refreshed records. Updating that limitation array on a
  future evidence regeneration would avoid confusion, but it does not affect
  the S38 artifact pins or the release claim boundary.

### 16.3 Verified 0.10.0 release framing, pins and boundaries

- **Experimental/candidate framing and evidence status.** [v0.10.0 release
  notes](../releases/v0.10.0.md) are titled experimental candidate and state
  `release_evidence=false`, "not a full V1 self-hosted compiler", "not
  production-ready", TIR backend stage0/LLVM, rich compiler SB-0.1 + R1-R6.6,
  no full V1 checker, and R7/R8 pending in the status block, highlights and
  honest limits. [README](../../README.md), [CHANGELOG](../../CHANGELOG.md),
  [docs hub](../README.md), [landing page](../landing.md),
  [feature](../feature-roadmap.md) and [technical](../technical-roadmap.md)
  roadmaps, [manual](../manual.md), [getting started](../getting-started.md),
  [build plan](../plan/build-plan.md) (0.0.43),
  [documentation index](../../spec/documentation-index.md), the six
  release-set documents (all version 0.10.0, with 0.10.0 experimental-candidate
  revision rows), [option-a-c1 audit](option-a-c1-audit.md) §12,
  [post-v1 closure](post-v1-closure.md) §17, and the Option A plan top status
  and §42 are aligned. No current 0.10.0 release claim says
  `release_evidence=true`, claims a full V1 self-hosted compiler or claims a
  stage0-free TIR backend.
- **Artifact pins.** Release pages consistently record C0' **1,478,560 B,
  SHA-256 `fd56ac70bda1d226f959c858758e9e7d795e3edc1baa3d317ee435e311cfad53`**;
  S **149,358 B / 2,502 lines / 280 functions, SHA-256
  `ff7b8701a0a263abb8b248a502cfa514656b918c17e6f16ac2ca67e13f47b276`**;
  C1 = C2 = C3 **4,767,744 B, SHA-256
  `be2d7e7aff0b0c35a9f377eeeaa1ffd73a62dff72eced6a3923edda13fadcc87`**;
  rich source **406,185 B, SHA-256 `c2f1f595...`**; assembled **410,700 B,
  SHA-256 `af444311...`**; rich target **15,007,744 B, SHA-256 `33084585...`**;
  and output_sink **1,064,960 B, SHA-256 `cf8f1512...`**. The checked tree at
  `36cd247d` has S at `ff7b8701...` and the rich source at `c2f1f595...`,
  matching the release pins.
- **S38 claims and limits.** Release pages state the recorded R6.7 source and
  patched S38 TIR matches, 6 strict + 2 normalized + 1 shape-only parity, the
  `coverage.obligations` rich `absent` versus stage0 `proven` gap (Patch B not
  landed), the compile-as-`compile_program` no-typecheck contract, and the
  limits: TIR backend stage0/LLVM; rich compiler SB-0.1 + R1-R6.6 with no
  imports, standard library or full V1 checker; exports stay internal;
  `out_span=0`; no atomic output rename; wrapper source <= 1 MiB and stream
  buffers <= 32 MiB; 128 MiB stack only for out+wide targets; safe
  `check_program` only on the tested malformed inputs, not full V1 checker
  conformance; S36/S37 runner pins historical while S37 fixture checks still
  pass.
- **Memory and preflight limits.** Release pages state the S38 guarded fixed
  point/RSS and full-source TIR memory figures, and that the host-memory
  preflight is a launch-time guard, defaults to `off`, is confined to
  `themis-run`, does not change child budgets or the contract and does not
  replace serial heavy-run discipline. The `tests/runtime-resources` 26
  recorded checks are declared historical, not rerun for the preflight slice.
- **Selfhost records and history.** Refreshed S38 records at `d5637c46` are
  presented as current, with pre-Patch-A values and old clean revisions
  explicitly history. The typecheck 81/81 record is bounded acceptance, not
  full V1 checker conformance. Stage1/corpus self-compiles recorded 1.914 GB /
  2.477 GB peak RSS, and clean reruns used memory preflight and serial
  execution.
- **Audits, clean-env and R7/R8.** Release pages record R7 external/third-party
  sign-off and R8 clean-VM/hidden-dependency closure as pending; evidence was
  on the same macOS host/kernel/dyld; C0' remains a stage0/clang-built
  non-gating seed; the audit toolkit/source scan are project-authored
  heuristics, not external certification. No clean VM, network isolation or
  syscall-level tracing is claimed. The independent 0.10.0 audit addendum is
  not claimed recorded at `36cd247d`.
- **Verification boundary and history.** All release pages state that no full
  conformance, cargo or E14 mutation run was performed for 0.8.0, 0.9.0 or
  0.10.0 after S28; the v0.7.0 records (39/39 conformance at 1054.1 s at
  `20decc6`; cargo 2253 passed/0 failed/176 binaries at `9830f5c`; E14
  mutation 129/129/0/0 at `20decc6`, report `1c86268`, SHA-256 `9c376969...`)
  are historical, not 0.10.0 measurements. TCB manifests are unchanged and the
  formatting residual is declared. Release set 0.9.0 (tag `v0.9.0`,
  `8dcd7aa9`), its S31 candidate, its section 15 addendum, 0.8.0/S28, 0.7.0
  and earlier records remain history; the v0.9.0, v0.8.0 and v0.7.0 release
  notes are unchanged since the 0.9.0 tag.
- **Checks.** `python3 scripts/check-docs.py` passes 12/12 rules at `36cd247d`;
  the audit snapshot had a clean worktree.

### 16.4 Observations, limits and conclusion

- **No blocking finding** was identified in the 0.10.0 experimental-candidate
  release documentation, S38 recorded evidence, refreshed selfhost records or
  claim boundary.
- **Non-blocking process observation.** The release docs correctly say at
  `36cd247d` that the independent 0.10.0 audit addendum is pending; the
  maintainer should update the build-plan lead-update line and any "pending
  addendum" wording intended to describe the tagged revision after this
  section is committed, including the build-plan 0.10.0 row status if it is
  meant to be final at the tag. This is the same release-finalization step
  used for prior addenda, not a defect in the audited release set.
- **Non-blocking evidence-hygiene observation.** As noted in section 16.2, the
  S38 guarded JSON retains a pre-refresh "selfhost records stale" limitation
  even though the current selfhost records were refreshed at `d5637c46`; the
  release pages and this addendum use the refreshed records.
- **Bounded audit.** This addendum is a light documentation/claim audit plus
  static and recorded-evidence verification. It does not independently rebuild
  C0' or compile C1/C2/C3, does not recompile the rich target, does not rerun
  the S31-S35 revalidations or S38 focused/guarded runners, does not rerun the
  full conformance, cargo or E14 mutation suites, does not refresh the TCB,
  does not perform clean-VM, network-isolation or syscall-level tracing, and
  does not provide external third-party sign-off. The S38 guarded results,
  revalidation, chain and refreshed selfhost records are recorded evidence
  relied on here.

On the evidence reviewed, the auditor finds no blocking finding in the 0.10.0
experimental-candidate release documentation, S38 conformance record or claim
boundary. Release set 0.10.0 may proceed as an **experimental/candidate**
release only, within the declared limits above. This addendum is bounded: it
does not certify full V1 self-hosting, a production/stable release,
independent full-suite measurements, clean-VM closure or external sign-off,
and `release_evidence` remains false.
