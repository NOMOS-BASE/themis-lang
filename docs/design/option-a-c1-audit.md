# Option A C1 subset compiler: independent release-grade audit (S28)

Status: **candidate / experimental evidence only**. `release_evidence` remains
`false`. This audit covers the Option A C1 subset compiler at commit
`01209e9a84f7b7bbc9a5ff0c0330423ec5246a64` (S28) on macOS 27.3.1 arm64, and does
not claim a clean-VM run, a full V1 self-hosted compiler, or a production
release.

Current status note: this document is the S28 independent audit record (sections 1-9) with the 0.8.0, 0.9.0 and 0.10.0 release-context status in sections 10, 11 and 12. Section 12 records the current 0.10.0 experimental-candidate status at S38 (release baseline HEAD `d5637c46`; S38 implementation `8536f7a4`); the independent 0.10.0 audit addendum is recorded in section 16 of [post-v1-audit.md](post-v1-audit.md) (commit `e10c0373`; audited release commit `36cd247d`; S38 implementation `8536f7a4`; selfhost refresh `d5637c46`; experimental candidate; `release_evidence=false`; no blocking finding; limits declared), and the independent 0.9.0 audit addendum remains recorded in section 15 of [post-v1-audit.md](post-v1-audit.md); release set 0.10.0 is finalized as an experimental candidate at this commit and the annotated tag `v0.10.0` and GitHub release are created by the maintainer from this release commit.

## 1. Scope and claim boundary

- Subject: the Option A compiler S (`selfhost/selfcontained/option_a/compiler.themis`)
  compiled by the stage0-built seed C0' into C1, which then compiles S into C2
  and C2 into C3.
- Subset: the Option A source subset exercised by the S2-S11 suites and the
  audit fixtures (Int/Bool/Text values, functions, let/assignment, if/match,
  records and record-literal call arguments, `text_concat`/`text_len`/
  `text_byte_at`/`text_slice`, `rt_argc`/`rt_argv_into`/`rt_read_file`/
  `rt_write_file`/`rt_write`, `region`/`allocator heap`, and the compiler's
  own source S). It is **not** the full Themis V1 language, standard library,
  package/module system or full toolchain. String escapes are not supported;
  the runtime uses a page-mmap allocator (no bump heap yet); C1's compile of S
  still has O(n^2) code accumulation and peaks at about 2.5-2.7 GB RSS.
- Seed boundary: C0' is built with stage0 `themis-lower`/`themis-build` plus
  `clang`/`ld64` and the seed runtime; it is allowed only to produce the first
  artifact C1. C0' is non-gating and its audit keeps 5 expected seed findings
  (libSystem link, tool strings, undefined seed symbols). C1/C2/C3 must not
  use stage0, LLVM, clang, ld, codesign or Python.

## 2. Artifacts and provenance

Fresh reproduction in `/tmp/sc-rel-s28` from a clean working tree at
`01209e9a84f7b7bbc9a5ff0c0330423ec5246a64` (`working_tree_dirty: false` in the
chain report):

| Artifact | Size (B) | SHA-256 |
| --- | ---: | --- |
| S source (`compiler.themis`) | 122,507 | `aae5cc83649fcad5f36f0d7f9dcaa48d5e00ef3d4ce78bd55146a6255d707eac` |
| C0' seed (`option-a-compiler`) | 1,180,544 | `53a9a77d228991c4cea07f91ee2b757f429b368e116061137a0f92ff91f2ad77` |
| C1 | 4,767,744 | `c695bc466ab57b6fd6eb513a447bc05ba18b2b492c7483952a846211e5f01613` |
| C2 | 4,767,744 | `c695bc466ab57b6fd6eb513a447bc05ba18b2b492c7483952a846211e5f01613` |
| C3 | 4,767,744 | `c695bc466ab57b6fd6eb513a447bc05ba18b2b492c7483952a846211e5f01613` |

C0' build provenance: `scripts/build_option_a_compiler.py` with the pinned
stage0 seed; build report records `source_bytes 122507`,
`source_sha256 aae5cc83...`, entry asm `2a2e663c...`, seed runtime asm
`2a79e0ee...`, seed runtime C `c51d1442...`. C1/C2/C3 are byte-identical.

Wide geometry of C1/C2/C3: stride 16384 / maxf 280, hbase 4,587,536,
`__TEXT` 4,718,592 B, `__LINKEDIT` vmaddr 4,299,685,888 fileoff 4,718,592
vmsize/filesize 49,152, CodeDirectory 36,963, SuperBlob 36,983, signature
49,152, 1,152 SHA pages, target 4,767,744 B.

## 3. Independent audit evidence

Commands (run outside the chain's own audit invocation):

```sh
python3 scripts/audit-selfcontained.py audit --scan-source \
  selfhost/selfcontained/option_a --tamper-exec --json \
  --artifact <chain>/C1.macho --artifact <chain>/C2.macho \
  --artifact <chain>/C3.macho
codesign --verify --strict --verbose=2 <chain>/C1.macho
otool -L <chain>/C1.macho
strings -a <chain>/C1.macho | grep -E 'clang|python|/bin/sh|/usr/bin|themis-build|themis-lower|ld64|codesign|tir-check'
```

Result: audit exit 0, overall `ok: true`, 7 source files scanned, **0 source
findings**. Each of C1/C2/C3 is `ok: true` with 0 errors:

- Tier A0 Mach-O; load commands are only `LC_SEGMENT_64` x3,
  `LC_BUILD_VERSION`, `LC_LOAD_DYLINKER`, `LC_MAIN`, `LC_CODE_SIGNATURE`;
  **0 `LC_LOAD_DYLIB`**, **0 undefined symbols**, 0 artifact-string findings.
- Code signature: identifier `themis_out`, adhoc, page size 4096,
  `n_code_slots 1152`, `code_limit 4718592`, `dataoff 4718592`,
  `datasize 49152`, `own_hashes_valid: true`. External `codesign --verify
  --strict` reports valid on disk and satisfies its Designated Requirement.
- Tamper test: corrupted page is rejected by codesign and execution is killed
  (`execution_returncode: -9`, status `pass`).
- C0' audit remains non-gating with 5 expected seed findings (1 libSystem
  load, 3 tool strings, 8 undefined seed symbols).

## 4. Fixed point and fixture behavior

Real `option-a` full chain reproduction:

```sh
python3 scripts/run_selfcontained_chain.py option-a \
  --c0 /tmp/sc-rel-s28/c0-build/option-a-compiler \
  --source selfhost/selfcontained/option_a/compiler.themis \
  --fixture-manifest /tmp/sc-s28-h2-fixtures.json \
  --output-dir /tmp/sc-rel-s28/chain --report /tmp/sc-rel-s28/chain-report.json
```

Output: `RESULT: PASS`, `MODE: chain`, `BOOTSTRAP: option-a`,
`EVIDENCE: option-a-candidate-chain (mock=False, release_evidence=False)`,
`CHAIN: complete=True fixed_point=True stop_reason=None`, C0
`53a9a77d228991c4`, C1/C2/C3 `c695bc466ab57b6f`; 0 errors, 0 warnings.

All four fixtures pass at all four stages (C0', C1, C2, C3): compile exit 0,
run exit and stdout match expectations, target audited Tier A0, clean env on
both compile and run, and target hashes are identical across stages:

| Fixture | Expected | Target SHA-256 (all stages) |
| --- | --- | --- |
| hello_write | exit 12, stdout `hello themis` | `0b9da89265ad0be9ceb3edc0ddf6a5491b9f7aca1db24fb1ce048d3243f7cb6e` |
| text_concat | exit 4, stdout `abcd` | `23c750662a44724f39a5c97ef606f27acfaf4c9d9a0115405d912fe31cee519e` |
| call_record_arg | exit 42 | `60fc232bc978452dcc16fc781f556aa35eb54c8d5264b2224d432a1bbbc91a83` |
| argv_fs (arg `hello`) | exit 42, stdout `hello` | `695a235c02efd713dfd1a0e759a61b4ba30b0ebdddf1e17e9f6f255485d875f1` |

## 5. Clean-environment qualification

### 5.1 Protocol

- Orchestrator: host Python 3 runs `scripts/run_selfcontained_chain.py`; the
  orchestrator is outside the compilers' process path. C0' build uses the
  allowed stage0/LLVM/clang seed.
- For every C1/C2/C3 compile and every emitted-app run, the chain and this
  audit used a fresh working directory containing only the source, with the
  environment replaced (no inheritance) by:
  - `PATH=<workdir>/empty-bin` (an existing empty directory),
  - `HOME=<workdir>/home`, `TMPDIR=<workdir>/tmp`,
  - `LANG=C`, `LC_ALL=C`, `TZ=UTC`.
- Forbidden tool names checked with `shutil.which` against that PATH: `clang`,
  `clang++`, `ld`, `ld64`, `as`, `codesign`, `python3`, `python`, `themis-build`,
  `themis-lower`, `themis-llc`, `tir-check`, `tir-verify`. None resolve.
- The chain report has 35 clean-env checks; `all_path_isolated: true`,
  `forbidden_tools_resolvable: false`; every compile/run step records
  `path_is_empty_directory: true`, `path_contains_forbidden_tools: false`.

### 5.2 Independent stripped-env reproduction (outside the chain)

A separate `/tmp/sc-rel-s28/clean` run copied only `source.themis` into a fresh
working directory and executed C0', C1 and C2 with `env -i` plus the stripped
environment above (plus a fake-tool sentinel that would log any invocation):

| Step | Compile exit | Output hash | Wall time | Max RSS |
| --- | ---: | --- | ---: | ---: |
| C0' -> C1 | 0 | `c695bc46...` | 7.08 s | 2,079,113,216 B |
| C1 -> C2 | 0 | `c695bc46...` | 21.59 s | 2,618,523,648 B |
| C2 -> C3 | 0 | `c695bc46...` | 21.43 s | 2,351,742,976 B |

The sentinel logged nothing; the empty bin remained empty; `otool -L` shows no
libraries for C1; `strings` found no `clang`/`python`/`/bin/sh`/`/usr/bin`/
`themis-build`/`themis-lower`/`ld64`/`codesign`/`tir-check` references. C1
compiled hello_write in the same stripped env (target `0b9da892...`, run exit
12, stdout `hello themis`) and argv_fs (`695a235c...`, run exit 42, stdout
`hello`, created `oafile` with 5 bytes `hello`).

### 5.3 Isolation achieved and residual

Achieved on this host: no external tool is resolvable by PATH or referenced by
name; no stage0/LLVM/clang/ld/codesign/Python process is needed for C1/C2/C3
compilation or emitted-app execution; the compilers run from copied source in
a fresh cwd; C1/C2/C3 are static Mach-O with zero linked dylibs and zero
undefined symbols; hashes are identical to the chain reproduction.

Residual (not achieved):

- No real clean VM or clean-machine run. This is the same macOS host, kernel
  and dyld as development; immutable image/VM isolation, network isolation and
  syscall-level tracing were not performed.
- dyld still maps shared-cache system libraries for any process (observed with
  `DYLD_PRINT_LIBRARIES`, including for a zero-`LC_LOAD_DYLIB` emitted app).
  C1 has no linked dylib, no undefined symbol and no bindings to them, but
  "zero system libraries mapped" is not claimed.
- C0' seed trust boundary: its build relies on pinned stage0 binaries and
  compiler/linker tools that are not independently reproduced in this audit;
  C0' is non-gating by design.
- The audit toolkit and source scan are project-authored heuristics, not an
  external third-party audit. Clean-VM and independent external sign-off remain
  open.
- Memory: C1 compile-S peaks at ~2.6 GB RSS (O(n^2) code accumulation; no
  bump-heap yet); this may be a practical limit on smaller hosts.

## 6. Release-evidence criteria for the C1 subset

A release-grade claim for this C1 subset requires all of the following:

| Criterion | Required evidence | Status at S28 |
| --- | --- | --- |
| R1 Seed boundary | C0' stage0-built from declared source and allowed only to produce C1; C0' non-gating and documented | PASS (documented; 5 expected seed findings) |
| R2 Reproducible build and fixed point | Fresh C0' build matches pin; C1/C2/C3 emitted from pinned S in clean env and byte-identical | PASS |
| R3 Tier A0 audit | Independent audit of C1/C2/C3: Mach-O structure, codesign strict, tamper killed, no dylibs/undefined symbols, source scan 0 findings | PASS |
| R4 Behavior | Declared fixtures compile, run and match exits/stdout across C0'/C1/C2/C3; emitted target hashes identical | PASS |
| R5 Clean-environment compile path | C1/C2/C3 compile and emitted apps run with empty PATH, isolated HOME/TMPDIR, no forbidden tools resolvable | PASS on host (limited; no VM or syscall trace) |
| R6 Declared subset and limits | Subset, unsupported constructs (string escapes), allocator/RSS limits, non-V1 scope stated; release_evidence false | PASS (declared here) |
| R7 Independent sign-off | Independent verifier separate from author, with recorded audit; external/third-party sign-off recommended for release_evidence true | PARTIAL: independent in-project audit by selfcontained-dev (not selfhost-dev); external sign-off pending |
| R8 Clean-VM / hidden-dependency closure | Fresh VM/host reproduction without development state; syscall/network isolation or equivalent | PENDING: same host only; dyld system mapping noted; C0' stage0 seed not re-derived |

Consequences: `release_evidence` remains **false**. The honest label is
`option-a-candidate-chain` with **candidate / experimental** status, not a
stable or production release and not full self-hosted V1.

## 7. Recommendation

Release the S28 Option A C1 **subset** compiler as a **candidate /
experimental** artifact for evaluation, with the subset and limits above
stated in user-facing notes. Do not mark it stable, production, full V1, or
`release_evidence: true`. Before promoting to release evidence, complete:
(1) a clean-VM or clean-machine reproduction starting from pinned inputs;
(2) external/third-party independent sign-off; (3) memory/scalability work
(bump heap, O(n^2) code accumulation; target well below ~2.6 GB RSS);
(4) an explicit supported/unsupported construct matrix including string
escapes; and (5) documented provenance/trust boundary for the stage0 seed
(C0' build toolchain and binaries).

## 8. Reproduction notes

- Audit run date: 2027-01-02 (Asia/Saigon); host macOS 27.3.1 arm64.
- Audit revision: `01209e9a84f7b7bbc9a5ff0c0330423ec5246a64` (S28); tree clean
  at chain time; S29 was not present when this audit ran.
- C0' build: `python3 scripts/build_option_a_compiler.py --out-dir <dir>`.
- Chain: see section 4. Independent audit: see section 3. Stripped-env
  protocol: see section 5.
- Auditor: `selfcontained-dev` (independent of `selfhost-dev`, who authored
  the S28 compiler changes); this is an in-project audit, not a third-party
  certification.

## 9. Second independent reviewer audit (task-115, 2 January 2027)

Reviewer: `reviewer-dev` (second independent reviewer, independent of both the
S28 compiler author `selfhost-dev` and the first auditor `selfcontained-dev`).
Scope: independent reproduction and review of the S28 Option A C1 candidate at
code revision `01209e9a84f7b7bbc9a5ff0c0330423ec5246a64` and audit revision
`7433c64fa88708b042e39270eb4fa4bd3fc35243` (clean tree), macOS 27.3.1 arm64.
This section is the reviewer's record; it makes no full self-hosted V1 claim and
does not change `release_evidence` (still `false`).

### 9.1 Independent reproduction

Fresh scratch directory `/tmp/task115` from the clean tree:

- **C0' build:** `python3 scripts/build_option_a_compiler.py --out-dir
  /tmp/task115/c0-build` produced `option-a-compiler` **1,180,544 bytes,
  SHA-256 `53a9a77d228991c4cea07f91ee2b757f429b368e116061137a0f92ff91f2ad77`**,
  matching the recorded pin. Build report records source S 122,507 bytes
  (`aae5cc83...`), entry asm `2a2e663c...`, seed runtime asm `2a79e0ee...` and
  seed runtime C `c51d1442...`. C0' is stage0/clang-built and remains the
  allowed non-gating seed.
- **Real Option A full chain:** `scripts/run_selfcontained_chain.py option-a
  --c0 /tmp/task115/c0-build/option-a-compiler --source
  selfhost/selfcontained/option_a/compiler.themis --fixture-manifest
  /tmp/task115/fixtures.json --output-dir /tmp/task115/chain --report
  /tmp/task115/chain-report.json` reported `RESULT: PASS`, `MODE: chain`,
  `BOOTSTRAP: option-a`, `EVIDENCE: option-a-candidate-chain (mock=False,
  release_evidence=False)`, `CHAIN: complete=True fixed_point=True
  stop_reason=None`. C0 `53a9a77d...`; C1/C2/C3 each **4,767,744 bytes,
  SHA-256 `c695bc466ab57b6fd6eb513a447bc05ba18b2b492c7483952a846211e5f01613`**.
  The chain report records git revision `7433c64` with `working_tree_dirty:
  false`.
- **Independent Tier A0 audit:** `scripts/audit-selfcontained.py audit
  --scan-source selfhost/selfcontained/option_a --tamper-exec --json
  --artifact .../C1.macho --artifact .../C2.macho --artifact .../C3.macho`
  returned exit 0, overall `ok: true`, 7 source files scanned and 0 source
  findings. Each artifact is `ok: true` with 0 errors, `dylibs: []`,
  `undefined_symbols: []`, `artifact_string_findings: []`; ad-hoc signature
  identifier `themis_out`, 1,152 code slots, page size 4096, `dataoff` 4,718,592,
  `datasize` 49,152; tamper rejected with execution return code `-9`.
  `codesign --verify --strict --verbose=2` passes for C1/C2/C3; `otool -L`
  shows no libraries and `nm -u` reports no symbols. A direct `strings -a`
  scan of C1 found no clang/python/shell/usr-bin/themis-build/themis-lower/
  ld64/codesign/tir-check strings.
- **C0' expected seed findings:** an independent audit of C0' returned `ok:
  false` with exactly 5 findings: 1 `LC_LOAD_DYLIB` (`/usr/lib/libSystem.B.dylib`),
  3 artifact tool-string findings (`tool.clang`, `tool.libsystem`,
  `tool.themis-build`) and 8 undefined seed symbols. This is the documented
  non-gating C0' seed boundary, not a C1/C2/C3 defect.
- **Fixture behavior:** all four fixtures (`hello_write` exit 12 stdout
  `hello themis`; `text_concat` exit 4 stdout `abcd`; `call_record_arg` exit 42;
  `argv_fs` arg `hello` exit 42 stdout `hello`) compiled and ran at all four
  stages C0'/C1/C2/C3 with expected exit and stdout, matching `audit_ok: true`
  and clean-env checks. Target SHA-256 was identical across all four stages:
  `hello_write` `0b9da892...`, `text_concat` `23c75066...`, `call_record_arg`
  `60fc232b...`, `argv_fs` `695a235c...`.
- **Clean-env isolation:** the chain report records 35 clean-env checks,
  `all_path_isolated: true` and `forbidden_tools_resolvable: false`. A separate
  manual run from a fresh directory with `env -i`, empty PATH, isolated
  HOME/TMPDIR and `LANG/LC_ALL/C/TZ` compiled S with C1 to `c2.macho`
  (`c695bc46...`, 23.64 s, `maximum resident set size` 2,206,646,272 bytes)
  with exit 0 and an unchanged empty bin. C1 compiled `hello_write.themis` in
  the same stripped environment (`0b9da892...`); after marking the emitted file
  executable (see §9.2), it ran with exit 12 and stdout `hello themis`. The
  C1->C2 output hash equals C3's pinned hash.
- **Memory:** the recorded audit peak for C1 compile-S was 2,618,523,648 bytes;
  the reviewer's independent run peaked at 2,206,646,272 bytes (23.64 s vs the
  recorded 21.59 s). Both are multi-GB O(n^2) footprints; the ~2.6 GB figure is
  a recorded peak/conservative limit, not a fixed cross-run bound. The
  memory/scalability limitation remains valid.

### 9.2 Non-blocking observations for S29

1. **Stale C0' build-report limits.** `scripts/build_option_a_compiler.py`
   still writes `limits` strings from early slices ("S2 skeleton emits a fixed
   minimal signed Mach-O (16,640 B)...", "no C1/C2/C3 fixed point or clean-env
   self-compile claim (S5)"). These do not affect the C0' artifact, hash or
   audit, but the build report is stale at S28 and should be updated for S29.
2. **Emitted-target mode.** C1/C2/C3 write emitted targets with mode `0644`;
   the chain runner applies `os.chmod(..., 0o755)` before executing apps. Direct
   execution of a compiler output therefore requires `chmod 0755`. The chain's
   clean-env fixture runs remain valid because the runner marks targets, but
   this convenience behavior should be documented in the Option A notes (or the
   compiler should set the mode if the subset permits it) so users do not
   mistake it for a failed compile.

### 9.3 Reviewer conclusion

No blocking finding in the S28 Option A C1 candidate within the declared
subset. The reviewer independently reproduced the C0' build, the complete
C1==C2==C3 fixed point (`c695bc46...`), the Tier A0/codesign/tamper/source-scan
results, fixture behavior across all four stages and stripped-environment
compilation/execution. The claims and limits are consistent with the evidence:
C0' is an allowed stage0/clang seed; C1/C2/C3 have no dylibs, undefined symbols
or tool-string findings; `release_evidence` is false; the clean-VM/clean-machine
residual and C0' seed trust boundary are real. Recommendation: **candidate /
experimental only**, with the two non-blocking housekeeping items above noted
for S29. This strengthens R7 to two independent in-project reviewers; external
third-party sign-off and R8 clean-VM closure remain pending, and no full
self-hosted V1 claim is made.

## 10. Release-set 0.8.0 experimental-candidate status (2 January 2027)

Release set 0.8.0 packages this S28 Option A C1 subset compiler as an **experimental
candidate** release set. The record remains candidate/experimental evidence only:
`release_evidence` stays **false**, C1/C2/C3 are byte-identical and Tier A0 clean, and
no full V1 self-hosting, full self-contained toolchain, clean-VM or external
third-party sign-off claim is made. The S28 audit in sections 1-9 was performed at
code revision `01209e9a` and recorded at commit `7433c64f`; the second independent
review is recorded at commit `60f0727a` (section 9). Release set 0.8.0 is noted as
an experimental candidate at this commit; the annotated tag `v0.8.0` and GitHub
release are created by the maintainer from this release commit.

The v0.7.0 full conformance, cargo and E14 mutation records remain the last full
records and were **not rerun for 0.8.0** after S28 due to the memory caution. The
S29 memory/scalability optimization was **not landed and was reverted**; C1's
compile of S remains O(n^2) and peaks at about 2.62 GB RSS (recorded audit peak
2,618,523,648 B; the reviewer's independent run peaked at 2,206,646,272 B). The
`themis-run` footprint guard (about 2-3x RSS; hard ceiling about 3.67 GB on the
recorded host, clamping a 4096 MB request) currently blocks the C0'->C1 regression
run. Memory/scalability work (bump heap, lower O(n^2) accumulation and a
lower-memory regression path) is required before promotion.

R7 external / third-party sign-off and R8 clean-VM / hidden-dependency closure remain
pending. The two non-blocking observations in section 9.2 were recorded at S28:
the stale C0' build-report limit strings were refreshed in `dc181b7d` (the build
report text and the OPTION-A/option_a README top status were updated; C0' hash is
unchanged), while emitted targets remain mode `0644` (direct execution requires
`chmod 0755`). The S28 observations in section 9.2 remain the historical record of
what the reviewer found at that time. The independent 0.8.0 audit addendum is
recorded in section 14 of [post-v1-audit.md](post-v1-audit.md) (commit `f98d4fa`;
audited release commit `8b323e8`; code/source `01209e9`; experimental candidate;
`release_evidence=false`; no blocking finding; limits declared); no pending audit
addendum remains; the release-set wording treats the S28 result as candidate
evidence only.

## 11. Release-set 0.9.0 experimental-candidate status (2 January 2027)

Release set 0.9.0 packages the S31 Option A C1 subset compiler as an **experimental
candidate** release set at source code `417d5665` (release baseline `20041874`;
docs-only S31 top-status and `u{75}{` typo alignment). The record remains
candidate/experimental evidence only: `release_evidence` stays **false**, C1/C2/C3
are byte-identical and Tier A0 clean, and no full V1 self-hosting, full
self-contained toolchain, clean-VM or external third-party sign-off claim is made.
The S28 audit in sections 1-9 was performed at code revision `01209e9a` and
recorded at commit `7433c64f`; the second independent review is recorded at commit
`60f0727a` (section 9), and section 10 records the 0.8.0 status. Those remain
history and are not rewritten. The independent 0.9.0 audit addendum is recorded in
section 15 of [post-v1-audit.md](post-v1-audit.md) (commit `1a071e8f`; audited release
commit `20600254`; source code `417d5665`; release baseline `20041874`;
experimental candidate; `release_evidence=false`; no blocking finding; limits
declared); no pending audit addendum remains.

- **Pins and chain.** C0' **1,329,872 B**, SHA-256
  `3ae1d5f514b09a2a50747680eae8431d5fbc5494207f454f0975e9c9a1c7754e`; S
  `selfhost/selfcontained/option_a/compiler.themis` **133,096 B / 2,304 lines /
  280 functions**, SHA-256 `52965603906723d5600ede41fa8d6420e6d9b75e79bce12406f12b1ebfa965ed`;
  C1 = C2 = C3 = **4,767,744 B**, SHA-256
  `ceb7860c3d9aa5445c6dd855b3977100e5d84919470a472053a69d4245dd47db`. The real
  `option-a` chain reports `RESULT: PASS`, `MODE: chain`,
  `EVIDENCE: option-a-candidate-chain (mock=False, release_evidence=False)` and
  `CHAIN: complete=True fixed_point=True`. C0' is a stage0/clang-built non-gating
  seed with 5 expected findings; C1/C2/C3 are Tier A0 targets (overall audit ok,
  0 errors, 0 source findings, codesign strict pass, tamper execution killed `-9`,
  no dylibs, no undefined symbols, no tool-string findings).
- **S31 escapes and fixtures.** S31 implements DR-LDS-O03 / THEMIS-GRAMMAR-001
  `u{HEX}` escapes only: uppercase hex, 1-6 digits, no leading zeros, Unicode
  scalar 0..10FFFF non-surrogate, UTF-8; printable ASCII and backslash literal;
  no backslash escapes. Malformed escapes and raw control/non-ASCII fail closed
  with exit 1 and no artifact; no `SYN-INVALID-ESCAPE` diagnostics registry entry
  exists. S31 corrects S30's non-conformant backslash escapes; S30 remains
  history with its correction banner. Fixtures `string_escapes` (SHA-256
  `948db529...`), `backslash_literal` (`4f4e1685...`) and `unicode_escapes`
  (`feca7e5f...`) plus the four narrow fixtures pass at all stages; 28 fixture
  stage runs (7 fixtures x 4 stages) and 59 clean-env checks with
  `all_path_isolated: true`. Suites: S31 34/34, S30 13/13, S2 5/5, S3 17/17,
  S4 23/23, S5 16/16, S6 18/18, S7 21/21, S8 20/20 and S11 14/14.
- **S29/S30 memory, S31 guarded RSS and runner metric.** S29-RSS (`886fc86f`)
  added the wide bump heap, 128-byte pending buffer and balanced emitter
  (historical C1 compile S 1,683,308,544 B / 3.44 s; C1=C2=C3 `ecc2aa57...`).
  S30 (`d8a78702`) added the wide bump-heap mmap exhaustion fallback with
  carry-safe exit(1) and initial backslash escapes (corrected by S31); its
  natural C0'->C1 peak was 2,755,330,048 B, sampled above the 2560MiB cap between
  watchdog samples. S31 guarded serial RSS (`themis-run --memory-metric rss
  --resource-report`): C0'->C1 at 2560MiB exit 0, peak RSS **2,126,938,112 B /
  7.95 s** (free 53% -> 48%); C1->C2 at 3072MiB exit 0 **1,210,499,072 B / 3.37 s**;
  C2->C3 at 3072MiB exit 0 **1,237,286,912 B / 3.16 s**; swap unchanged and
  watchdog not triggered. The C0'->C1 margin remains tight. Runner commit
  `39b9c2a9` adds `--memory-metric rss|footprint` (and `=METRIC`), ambient
  `THEMIS_RESOURCE_MEMORY_METRIC` (wrapper-only), config `memory_metric`,
  precedence flags > env > config > default footprint, invalid values exit 2,
  dual resident/footprint reporting, the unchanged threshold and default
  footprint, and 53 library + 20 integration tests.
- **Gap analysis and S32-S36 roadmap.** Commit `29f4f0af` adds
  [option-a-full-compiler-gap.md](option-a-full-compiler-gap.md): static analysis
  and planning only; no heavy build was run and it is not a failed-compile
  transcript. The rich `selfhost/compiler.themis` (404,716 B / 6,242 lines; 860
  function declarations = 858 `fn` + 2 exports) is not compiled by C1. Hard
  blockers: 860 functions vs maxf 280/478; 14 functions with more than 8 params
  and 67 call sites with 9-12 args; no `themis_main`/export dispatch; five
  `rt_output_append_raw` host-bound stubs; likely 16 KiB per-function slot
  overflow. Roadmap: S32 12-register ABI/large-target geometry/memory; S33
  standalone rich compiler/native TIR emitter; S34 self-contained TIR-to-native
  backend/runtime; S35 full V1 front end/imports/modules/stdlib; S36 clean-VM
  fixed point/release. None is implemented by 0.9.0.
- **Limits.** Option A remains a subset: loops, imports, traits, generics, enums,
  arrays, bytes, closures and full match forms are unsupported; the candidate is
  not full V1. Fallback mmaps are per-allocation and not reclaimed; narrow
  record/`byte_text` and `rt_alloc` inline mmap remain unchecked; the
  page-granular seed allocator and O(n²) emitter remain. Emitted targets are
  mode `0644` and require `chmod 0755`. R7 external/third-party sign-off and R8
  clean-VM/hidden-dependency closure remain pending; the S31 evidence uses the
  same macOS host/kernel/dyld and the audit toolkit is project-authored. No full
  conformance, cargo or E14 mutation run was performed for 0.8.0 or 0.9.0 after
  S28; the v0.7.0 full records (39/39 at 1054.1 s; cargo 2253/0/176; E14 129/129
  at `20decc6`/`9830f5c`) are historical. TCB manifests are unchanged; no new
  E14 campaign or TCB refresh; formatting residual declared.
- **Release status.** Release set 0.9.0 is finalized as an experimental candidate
  at this commit. The independent 0.9.0 audit addendum is recorded in section 15
  of [post-v1-audit.md](post-v1-audit.md) (commit `1a071e8f`; audited release
  commit `20600254`; source code `417d5665`; release baseline `20041874`;
  experimental candidate; `release_evidence=false`; no blocking finding; limits
  declared); no pending audit addendum remains. The annotated tag `v0.9.0` and
  GitHub release are created by the maintainer from this release commit. Release
  set 0.8.0, its S28 candidate and its section 14 audit addendum remain history.

## 12. Release-set 0.10.0 experimental-candidate status (2 January 2027)

Release set 0.10.0 packages the S38 Option A rich compiler candidate and refreshed
S38 selfhost records as an **experimental candidate** release set at release
baseline HEAD `d5637c46` (S38 implementation `8536f7a4`; selfhost records
refreshed at `d5637c46`). The record remains candidate/experimental evidence
only: `release_evidence` stays **false**, C1/C2/C3 are byte-identical and Tier A0
clean, and no full V1 self-hosting, full self-contained toolchain, clean-VM or
external third-party sign-off claim is made. The S28 audit in sections 1-9 was
performed at code revision `01209e9a` and recorded at commit `7433c64f`; the
second independent review is recorded at commit `60f0727a` (section 9); section
10 records the 0.8.0 status and section 11 the 0.9.0 status. Those remain history
and are not rewritten. The independent 0.10.0 audit addendum is recorded in
section 16 of [post-v1-audit.md](post-v1-audit.md) (commit `e10c0373`; audited release
commit `36cd247d`; S38 implementation `8536f7a4`; selfhost refresh `d5637c46`;
experimental candidate; `release_evidence=false`; no blocking finding; limits
declared); no pending audit addendum remains.

- **Pins and guarded fixed point.** C0' **1,478,560 B**, SHA-256
  `fd56ac70bda1d226f959c858758e9e7d795e3edc1baa3d317ee435e311cfad53`; S
  `selfhost/selfcontained/option_a/compiler.themis` **149,358 B / 2,502 lines /
  280 functions**, SHA-256
  `ff7b8701a0a263abb8b248a502cfa514656b918c17e6f16ac2ca67e13f47b276`; C1 = C2 =
  C3 = **4,767,744 B**, SHA-256
  `be2d7e7aff0b0c35a9f377eeeaa1ffd73a62dff72eced6a3923edda13fadcc87`. Guarded
  C0'->C1 **261,505,024 B / 3.608 s**, C1->C2 **371,376,128 B / 2.812 s**,
  C2->C3 **350,109,696 B / 2.794 s**; rich target compiled twice at
  **15,007,744 B** with 1,355,366,400 B peak RSS (about 25.95 s and 26.16 s);
  host free 64-65%, swap stable; chain PASS in **26.61 s**, 40 fixture stage
  runs, 40 app audits and 83 clean-env checks `all_path_isolated: true`. S38
  revalidation: S31 34/34, S32 16/16, S33a 8/8, S33b 9/9, S34 6/6 and S35 8/8,
  with every existing target pin byte-identical and 901 fail-closed. The S38
  focused test passes.
- **S38 rich compiler and Patch A.** Rich-source Patch A in
  `selfhost/src/50_checker.themis` (113,621 B, SHA-256 `80c96fab...`) makes rich
  `check_program` terminate on malformed input (`SYN-EXPECTED-TOKEN`,
  `SYN-UNTERMINATED-STRING`, `SYN-DISALLOWED-TOKEN`, `SYN-EXPECTED-EXPR`; JSON,
  exit 0, no SIGSEGV, no temp files) while `compile_program` (`ERROR: SYN`, exit
  1) and valid-module TIR are unchanged. Rich aggregate is **406,185 B / 6,257
  lines / 860 declarations**, SHA-256 `c2f1f595...`; assembled rich source is
  **410,700 B / 6,330 lines / 865 declarations**, SHA-256 `af444311...`; rich
  target is **15,007,744 B**, SHA-256 `33084585...`, 900-tier geometry, 128 MiB
  `LC_MAIN.stacksize` for out+wide targets, Tier A0 audit clean; output_sink
  target is 1,064,960 B, SHA-256 `cf8f1512...`, stacksize 0. Full-source TIR:
  recorded R6.7 source (`404,716 B`, `145363b0...`) -> **26,397,790 B**, SHA-256
  `aea6d736...` (recorded stage1==stage2 fixed-point TIR; 22.567 s /
  2,198,732,800 B; `tir-check` digest `df354ce4...`); patched S38 source
  (`406,185 B`, `c2f1f595...`) -> **26,433,726 B**, SHA-256 `52484409...`
  (22.535 s / 2,203,107,328 B; digest `227ced8d...`). TIR parity is strict-equal
  for six pure modules, normalized for `text_concat`/`hello_write`, and
  shape-only for stage0-rejected `records_simple`; rich `coverage.obligations`
  remains `absent` where stage0 reports `proven` (Patch B not landed). `compile`
  mirrors rich `compile_program` (syntax -> TIR, no typecheck); stage0
  `themis-lower`/`themis-build` run the V1 checker and reject TYP-RETURN-MISMATCH.
  Exports stay internal; `out_span=0`; no atomic rename; wrapper source <= 1 MiB
  and streams <= 32 MiB; 128 MiB stack out+wide only; TIR backend remains
  stage0/LLVM; rich compiler remains SB-0.1 + R1-R6.6 (no imports/stdlib/full V1
  checker). S36/S37 runner pins are historical; S37 fixture checks still pass
  while the nine changed S/rich/assembled pins are superseded by S38.
- **S32-S37 substrate and runner host-memory preflight.** S32 12-register user
  ABI (x0-x11; >12 fail-closed); S33a derived 280/512 tiers; S33b 513..640 tier
  (10,715,136 B) and 4 GiB 280-tier reserve; S34 SHA page-hashing garbage cut
  11.47x and C0' lazy 4 GiB bump seed allocator (C0'->C1 254,328,832 B /
  4.010 s; C1->C2 359,038,976 B; C2->C3 359,186,432 B; 640 probe 761,004,032 B /
  8.6 s); runner `17f29734` host-memory preflight (`--memory-preflight
  off|warn|refuse`, default off; ambient `THEMIS_RESOURCE_HOST_PREFLIGHT`;
  config `host_memory_preflight`; default 15% free / 256 MiB free swap;
  `RES-W-HOST-MEMORY`; exit 73 `RES-E-HOST-MEMORY` in refuse mode; 77 library +
  27 integration tests; `tests/runtime-resources` 26 recorded checks not rerun);
  S35 641..900 tier (15,007,744 B) and `g_find_text` batching (860/900 probes
  <=1,176,354,816 B RSS under 2048MiB); S36 first rich compile (25.907 s /
  1,351,106,560 B; historical target `067db319...`); S37 `rt_output_*` runtime
  sinks, rich `compile_program` TIR path and TIR parity (26.066 s / 1.354 GB;
  historical target `b434d697...`).
- **Refreshed S38 selfhost records at `d5637c46`.** Canonical 447/447 at
  `8536f7a4` (`RESULTS` `27b7f361`), 358.54 s, stage1 self-compile 1,913,847,808
  B / 29.627 s, runner max RSS 2,477,031,424 B; corpus 340/340 at `3fe125aa`
  (`RESULTS` `0afbae6f`), 197.66 s, stage1 self-compile 2,477,080,576 B /
  28.728 s, runner max RSS 2,477,096,960 B; workspace 16/16 at `400394e4`
  (`RESULTS` `c06713de`), 77.25 s, max RSS 2,475,425,792 B; typecheck 81/81 on
  stage0 and selfhost stage1/stage2 (16 positive, 65 negative; 37 codes; 7
  multi-module; 5 built+run, 11 check-only; 19 exact + 5 span parity; stage1
  2.36 s / 60,342,272 B; stage2 2.40 s / 60,522,496 B; stage1 binary `7c512a9c...`;
  stage2 binary `a58cb30b...`); span sidecar 860 rows / 149,416 B sha256
  `d0d68caf...`; stage1 lowered TIR 25,692,732 B `7989b798...`; stage1 object
  `dda1c8a7...`; stage1==stage2 TIR 26,433,726 B sha256 `52484409...`;
  stage2==stage3 object 15,058,168 B sha256 `437bbb17...`; launcher 5/5.
  THEMIS-SELFHOST-001 stays 0.8.0; pre-Patch-A values (`145363b0...` / 404,716 B,
  `aea6d736...` / 26,397,790 B, `581d83e0...` / 15,025,832 B, `e356442d...`, old
  0.7.0 clean revisions) remain history.
- **Limits.** Option A remains a subset compiler candidate; the rich compiler is
  SB-0.1 + R1-R6.6 with no imports/stdlib/full V1 checker; TIR backend remains
  stage0/LLVM; `coverage.obligations` Patch B not landed; compile mirrors
  compile_program (no typecheck); exports internal; `out_span=0`; no atomic
  rename; wrapper source <= 1 MiB and streams <= 32 MiB; 128 MiB stack out+wide
  only. S36/S37 runner pins are historical. R7 external/third-party sign-off and
  R8 clean-VM/hidden-dependency closure remain pending; evidence used the same
  macOS host/kernel/dyld and project-authored audit toolkit. No full conformance,
  cargo or E14 mutation run was performed for 0.8.0, 0.9.0 or 0.10.0 after S28;
  the v0.7.0 full records (39/39 at 1054.1 s; cargo 2253/0/176; E14 129/129 at
  `20decc6`/`9830f5c`) are historical. TCB manifests are unchanged; no new E14
  campaign or TCB refresh; formatting residual declared.
- **Release status.** Release set 0.10.0 is finalized as an experimental candidate
  at this commit. The independent 0.10.0 audit addendum is recorded in section 16
  of [post-v1-audit.md](post-v1-audit.md) (commit `e10c0373`; audited release
  commit `36cd247d`; S38 implementation `8536f7a4`; selfhost refresh `d5637c46`;
  experimental candidate; `release_evidence=false`; no blocking finding; limits
  declared); no pending audit addendum remains. The annotated tag `v0.10.0` and
  GitHub release are created by the maintainer from this release commit. Release
  set 0.9.0 (tag
  `v0.9.0`, `8dcd7aa9`), its S31 candidate, its section 15 audit addendum and
  the 0.8.0/0.7.0 records remain history.
