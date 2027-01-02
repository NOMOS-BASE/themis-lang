# Option A C1 subset compiler: independent release-grade audit (S28)

Status: **candidate / experimental evidence only**. `release_evidence` remains
`false`. This audit covers the Option A C1 subset compiler at commit
`01209e9a84f7b7bbc9a5ff0c0330423ec5246a64` (S28) on macOS 27.3.1 arm64, and does
not claim a clean-VM run, a full V1 self-hosted compiler, or a production
release.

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
