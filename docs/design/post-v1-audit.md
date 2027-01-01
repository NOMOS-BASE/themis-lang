# Independent post-V1 audit for release 0.3.0

Status: non-normative independent audit record.

Auditor: independent audit agent (not an author of the post-V1 implementation);
task-14. Write scope: this file only.

Measured audit revision: `af62366d46f7ed1c8d1acb3de4c7f948033bd84a` (R4, clean
working tree), 1 January 2027.

Code revision of record: `a90e368d345a9c755f71f9451a709a7983ae4895` (R1). Pin
revision: `cf29734b683d7de0989e35f903b06ab6cb3d43a5` (R2). Evidence revision:
`b363053e8f367dd9fef5c0c03f2a838203be0663` (R3). R2, R3 and R4 change
documentation, pins and result records only; no compiler, runtime, test or
specification-production code differs between R1 and R4. Commits after R4 are
documentation and governance rows only and do not change the measured code,
test or evidence content.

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
| O-06 | nit (documentation hygiene) | Tracked design records cite process task identifiers (task-5, task-7, task-8, task-10, task-12) and the syntax design record's verification section mentions a transient failure during concurrent authoring. These are working-record details, not user-facing claims. | Optionally remove process task identifiers and transient-run narrative from public design records. |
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
