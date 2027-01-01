# tests/stdlib -- tracked standard-library fixture suite (GATE-13, WP-22 to WP-25)

Tracked standard-library conformance suite for `spec/stdlib/themis-stdlib.md`
(THEMIS-STDLIB-001). It holds the fixture runner, the closed `expected.json`
descriptor schema, the feature and conformance-ID map, the recorded baseline
results and the QA harness crate that executes each fixture.

Exit criteria covered by this suite (build plan GATE-13, WP-22 to WP-25):

- every standard-library module has at least one passing positive fixture, at
  least one passing negative fixture and the five passing reloadable cases
  `load_01` to `load_05`;
- every network or Agent SDK MUST row has a fixture;
- every conformance ID of the artifact has a fixture row in `FEATURE-MAP.md`.

The suite lives only under `tests/stdlib/**`. It never edits `spec/**`,
`docs/**`, `compiler/**`, `std/**` or another suite.

## Run

From the repository root (or any working directory; the runner resolves the
repository root from its own path):

```
python3 tests/stdlib/run_stdlib_suite.py
python3 tests/stdlib/run_stdlib_suite.py --self-test
python3 tests/stdlib/run_stdlib_suite.py --json
```

- Default mode parses the artifacts, builds `tests/stdlib/harness` once with
  `cargo build --manifest-path tests/stdlib/harness/Cargo.toml`, validates and
  executes every discovered fixture through the harness, rewrites
  `RESULTS.json` and `RESULTS.md`, prints the summary and exits according to
  the gate rule below.
- `--self-test` checks the parsing invariants, the consistency between the
  parsed artifact sets and `FEATURE-MAP.md`, and the descriptor validator
  accept/reject cases; it never writes files and exits `0` only when every
  check passes.
- `--json` prints the `RESULTS.json` document to stdout and does not write
  report files; the gate verdict line goes to stderr.

Options (binary overrides; defaults follow the artifact-independent paths):

```
--harness <path>      harness binary; when given, the cargo build is skipped
--cargo <path>        cargo binary used for the harness build
--themis-build <path> themis-build binary (default compiler/target/release/themis-build)
--themis-check <path> themis-check binary (default compiler/target/release/themis-check)
--tir-verify <path>   tir-verify binary (default compiler/target/release/tir-verify)
--themis-lower <path> themis-lower binary (default compiler/target/release/themis-lower)
```

The runner uses the Python 3 standard library only and is offline.

## Gate rule

The default run exits `0` and records `"status": "complete"` only when all of
the following hold:

- every module of the parsed spec has at least one `pass` positive fixture,
  at least one `pass` negative fixture and the five reloadable cases
  `load_01` to `load_05` in `pass` outcome;
- every conformance ID has a fixture row in `FEATURE-MAP.md` (`Status` is not
  `not yet implemented` and `Fixtures` is not `none`);
- `FEATURE-MAP.md` matches the parsed artifact sets without errors;
- the harness built (`harness_built: true`) and no fixture row has outcome
  `fail`, `error` or `not_implemented`.

Otherwise the runner exits `1` and records `"status": "incomplete"`. The
tracked baseline is an honest incomplete record, not a passing claim. A
missing harness binary, a failed harness build, a case directory without
`expected.json`, an invalid descriptor or a harness mismatch is never reported
as a pass.

## Runtime artifact parsing

No version, count, module ID, error code, conformance ID or ABI symbol is
hardcoded in `run_stdlib_suite.py`. On every run it parses:

- `spec/stdlib/themis-stdlib.md`:
  - the `**Version:**` line;
  - module IDs from the module inventory tables: table rows whose first cell
    is a backticked `std.<area>.<name>` token;
  - error codes from the code tables: table rows whose first cell is a
    backticked `STD-E-<AREA>-NN` token;
  - conformance IDs from the conformance tables: table rows whose first cell
    is a backticked `STD-<AREA>-NN` token with `STD-E-` excluded.
- `spec/abi/themis-abi-arm64.md` section 3.4: the closed host runtime symbol
  set `_themis_rt_*` from the table rows of that section only.
- `spec/diagnostics/registry.json`: the closed set of diagnostic codes.

All parsers are anchored to table rows, so prose mentions of an ID (for
example in section 1.5) and error-code rows cannot leak into the conformance
ID set. `--self-test` exercises these regexes on sample rows, prose and error
rows and prints the real parsed counts.

The runner compares the parsed conformance-ID set and module-ID set with the
rows of `FEATURE-MAP.md`. If the artifact changes, the runner follows the
artifact; it does not fail because a count differs from the informational
baseline (`27` modules, `80` error codes, `53` conformance IDs, `16` ABI
symbols at this commit). The baseline is printed for reference only.

The runner also writes a small spec-index JSON document into a temporary
directory and passes it to the harness with `--spec-index <path>`. It holds
`schema_version` (`"1.0"`), `spec_version`, `modules`, `error_codes`,
`error_code_number` (code to `area_index * 100 + NN`, where `area_index` is
the 1-based position of the area in order of first appearance in the parsed
error-code list), `conformance_ids` and `abi_symbols`. The harness never
re-parses the markdown and never hardcodes a code or module list. The
temporary directory is removed when the run ends.

## Fixture layout

```
tests/stdlib/modules/<module_id>/<kind>/<case>/
```

- `<module_id>` is a module ID parsed from the artifact, for example
  `std.core.types`; the directory name is the full dotted module ID.
- `<kind>` is one of `positive`, `negative`, `capability`, `refusal`,
  `reloadable`.
- `<case>` is a case directory under the kind directory. For `reloadable` the
  case name is one of `load_01`, `load_02`, `load_03`, `load_04`, `load_05`
  and a module satisfies the gate only when all five cases are present and
  passing.
- Every case directory carries one `expected.json` descriptor. A case
  directory without `expected.json` is recorded with outcome `error` (detail
  `missing expected.json`) and never passes.

## expected.json descriptor

`tests/stdlib/expected.schema.json` is the tracked closed JSON Schema
(draft 2020-12) for `expected.json`. The runner validates every descriptor in
pure standard-library Python against the same closed field sets; it does not
embed a third-party schema library. The harness validates the descriptor again
for the phase it executes.

Closed top-level fields: required `schema_version` (`"1.0"`), `fixture_id`,
`module_id`, `kind`, `conformance_id`, `phase`, `expected`; optional
`description`, `source`, `case`. Unknown fields are rejected. The runner also
checks the closed-set membership rules:

- `module_id` is in the parsed module set and equals the module directory
  name; `conformance_id` is in the parsed conformance-ID set;
- `kind` is one of the five kinds and equals the kind directory name;
- `fixture_id` equals `<module_id>/<kind>/<case>`;
- `phase` is one of `build`, `run`, `verify`, `check`;
- `case` is required and equals the case directory name for `reloadable`,
  and absent for every other kind;
- `source` is required for `positive`, `negative`, `capability` and
  `refusal`; when present it is exactly `{module_source, driver}` or
  `{standalone_source}` with non-empty strings;
- `positive`/`negative` require `phase: build`; `expected` is closed
  `{entries, error_code, trap?, allowed_stderr?, expected_stderr?,
  entry_allocator?, expected_signal?}` (`entry_allocator` is an optional
  boolean, default false; `expected_signal` is an optional enum with the one
  value `SIGTERM` and is mutually exclusive with `trap`) with one or more
  entries closed
  `{export_name, native_symbol?, exercises, arguments, expected_result,
  expected_exit_status}`; `arguments` must be `[]`; `exercises` must be
  non-empty unless `trap` is present; without `trap`/`expected_signal` the
  exit status is `0`, with `SIGTRAP` it is `133` and with `SIGABRT` it is
  `134`; with `expected_signal: "SIGTERM"` every entry `expected_exit_status`
  is `143`;
- `positive` requires `error_code: null` and `expected_result: 0`;
  `negative` requires a parsed `STD-E-*` code whose `area_index * 100 + NN`
  value equals every entry `expected_result`;
- `capability`/`refusal` require `phase` `check` or `verify`; `expected` is
  closed `{tool, diagnostic_code, exit_status_nonzero, forbidden_codes?}`;
  `tool` is one of `themis-check`, `tir-verify`, `themis-build`;
  `diagnostic_code` and every `forbidden_codes` entry are in the parsed
  diagnostics registry; `exit_status_nonzero` is `true`;
- `reloadable` requires `phase` `run` or `verify` and `case` matching the
  case directory; the `expected` closed field set depends on the case as
  listed by `expected.schema.json`:
  - `load_01`: `module_meta` (`module_id` equal to the descriptor module ID,
    `generation_id`, non-empty `exports` of
    `{export_name, native_symbol, visibility: global|none}`);
  - `load_02`: `generations {g1, g2}`, `export_name`, `live_frame_result`,
    `dispatch_result`;
  - `load_03`: `error_code: "RT-03"`, `state {current_generation,
    old_generation, live_frame_result, call_result}`,
    `reachable_handle_kinds` (non-empty subset of the six handle kinds);
  - `load_04`: `error_code_while_reachable: "RT-04"`, `handle_kinds` (all
    six handle kinds), `unload_after_release: true`,
    `old_generation_after_unload: null`;
  - `load_05`: `tool: "tir-verify"`, `documents` (two non-empty strings),
    `change_class` (`layout`, `export` or `signature`), `diagnostic_code`
    (parsed diagnostics registry code) and `control {documents: two strings,
    verdict: "allowed"}`. The schema lists `control` as optional, but the
    harness descriptor validator requires the body-only control pair and the
    runner validator matches it.

`expected.expected_signal: "SIGTERM"` is the process-signal expectation for a
fixture that proves real signal delivery without a runtime-check record: the
harness `call` mode requires the launched fixture process to be terminated by
signal 15 (`observation.signal == Some(15)`), the shell status to equal `143`
and every entry `expected_exit_status`, and stdout to be empty (the launcher
prints no result line); no `returned_values` assertion applies. It is used by
`std.os.process/positive/self_signal_delivery` (`process_terminate` target 0
signal 15 delivers `SIGTERM` to the calling process). `expected.trap` and
`expected.expected_signal` are mutually exclusive; the runner `--self-test`
checks both the accept and reject descriptor cases. LOAD-05 TIR document
versions are accepted over the TIR 0.0.9 compatibility window `0.0.7`, `0.0.8`
and `0.0.9` (the tracked documents remain 0.0.8 and are accepted by the
0.0.9 `tir-verify`).

A descriptor that fails validation is recorded with outcome `fail` and never
reaches the harness.

## Harness crate (`tests/stdlib/harness`)

`tests/stdlib/harness/` is a standalone crate (not a member of the compiler
workspace) with path dependencies on the internal repository crates
`themis-runtime`, `themis-tir`, `themis-bytecode`, `themis-vm` and
`themis-host-runtime`. `harness/.gitignore` ignores `/target/`; no build
product is tracked and no build artifact is written inside the repository by
the harness (its work directories live in the system temp directory).

Build and self-check:

```
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --manifest-path tests/stdlib/harness/Cargo.toml
cargo fmt --manifest-path tests/stdlib/harness/Cargo.toml -- --check
cargo test --manifest-path tests/stdlib/harness/Cargo.toml
tests/stdlib/harness/target/debug/stdlib-qa-harness --self-check
```

Every mode prints one JSON object on stdout and exits `0` when all asserted
checks passed, `1` on a mismatch or invalid descriptor, `2` on usage, `3`
when a mode is explicitly not implemented. Concrete mode commands:

```
# scaffold compatibility check (prints the fixed self-check line)
stdlib-qa-harness --self-check
# JSON self-check with crate version
stdlib-qa-harness self-check

# read themis.module_meta.v1 from an object, verify meta_sha256 and symbol
stdlib-qa-harness meta --object <file.o> [--json]

# LOAD-01: metadata plus descriptor comparison and themis_rt_module_meta round trip
stdlib-qa-harness load01 --expected <case>/expected.json \
  --module-object <module.o> --spec-index <spec-index.json>

# positive/negative: compose source with the driver, build --lib, check the
# entry symbol and asm call trace, link the C launcher with the host runtime
# archive, execute and compare result/code/exit/stderr/trap
stdlib-qa-harness call --expected <case>/expected.json \
  --repo-root <repo> --spec-index <spec-index.json> \
  [--themis-build <bin>] [--work-dir <dir>] [--host-bindings <path>]

# capability/refusal: compose or take standalone_source, run the named tool,
# parse its JSON report, compare diagnostic code and forbidden codes
stdlib-qa-harness check --expected <case>/expected.json \
  --repo-root <repo> --spec-index <spec-index.json> \
  [--themis-check <bin>] [--tir-verify <bin>] \
  [--themis-build <bin>] [--themis-lower <bin>] [--work-dir <dir>] \
  [--host-bindings <path>]

# reloadable load_01..load_04: metadata comparison and the runtime projection
# scenario (load_01 is also available through the load01 mode)
stdlib-qa-harness load --expected <case>/expected.json \
  --module-object <module.o> --spec-index <spec-index.json> [--work-dir <dir>]

# reloadable load_05: tir-verify --pair change-class check plus mandatory
# body-only control pair
stdlib-qa-harness load05 --expected <case>/expected.json \
  --repo-root <repo> [--tir-verify <bin>] [--spec-index <spec-index.json>]
```

Tool binary defaults are `<repo-root>/compiler/target/release/themis-build`,
`themis-check`, `tir-verify` and `themis-lower`; every flag above overrides
its default. No network access is used.

Harness `call` and `check` (themis-build tool) accept optional
`--host-bindings <path>`; when the flag is absent the harness uses
`<repo-root>/std/host-bindings.json` if that file exists, otherwise builds
with no bindings; the path is forwarded to
`themis-build --lib ... --host-bindings <path>`. A binding only takes effect
when a manifest entry matches both `module_id` and `function` (the
source-level function name) of the called module function; manifest
`host_symbol` uses the C identifier without the Darwin leading underscore
(asm symbol `_themis_rt_*`).

## Fixture run environment (call mode)

In `call` mode the generated C launcher child is spawned with
`current_dir` set to the harness temp work directory (never the repository),
fixed argv `["stdlib-fixture", "themis-fixture-arg"]` (arg count 2, `arg[1]`
length 18), and one variable `THEMIS_STDLIB_FIXTURE=fixture-value` (value
length 13) added to the inherited environment. The descriptor schema and
runner flags are unchanged.

The generated launcher C uses `int main(int argc, char **argv)` and calls
`themis_rt_init`, then `themis_rt_process_init` (a nonzero return prints
`themis-runtime-check: init failed` to stderr and exits 125), then the entry.

## Allocator provisioning for call-mode entries (ruling Q4)

`expected.entry_allocator: true` means the descriptor entry export carries an
explicit `allocator heap: Allocator` parameter. The harness accepts metadata
signature `(allocator)->i64` (params_len 1, param kind `allocator`, result
`i64`), the launcher C emits `extern long <sym>(long);` and calls `<sym>(0)`
(host default heap handle 0). Default false keeps `extern long <sym>(void);`
and `<sym>()`.

Grant params (`grant c: capability ...`) are still excluded from the
caller-visible signature by the compiler; an entry with grant + allocator
shows only the allocator param in metadata, so `sym(0)` still applies. The
harness does not invent a heap value on the Themis side; the explicit handle
is supplied by the launcher exactly like the grant provisioning rule. No LDS
change; no implicit allocator.

Limit note (W1 style): only an entry whose export signature is exactly
`(allocator)->i64` can be provisioned this way; entries with other parameters
still fail `entry_signature_<name>`. The fixture suite does not add tracked
module fixtures for this rule (module cards M4/M5/M6 add them with
`entry_allocator: true` in their descriptors).

## Projection limit of LOAD-02 to LOAD-04 (ruling W1)

The LOAD-02, LOAD-03 and LOAD-04 fixtures exercise the module load, dispatch,
live-frame, fail-closed third-load and unload rules as a **projection
scenario** over the module metadata record: the harness projects the object
metadata into the runtime model and replays the two-generation, live-frame,
third-load and unload rules in-process against `themis-runtime`. These cases
do **not** execute rich-typed standard-library values on the VM or through a
native loader, because no VM or native path for rich-typed module values
exists today. As ruled (W1), the projection scenario is accepted as GATE-13
evidence for LOAD-02 to LOAD-04, and this limit is recorded here instead of
claiming execution of rich values. If GATE-13 is later read strictly, these
three cases per module must be redone on a VM or native path.

## How the runner calls the harness

1. On a default run the runner builds the harness once with
   `cargo build --manifest-path tests/stdlib/harness/Cargo.toml` (cargo is
   resolved from `--cargo`, then `CARGO`, then `PATH`, then
   `$HOME/.cargo/bin/cargo`). `--harness <path>` skips the build and uses the
   given binary. The runner records `harness_built` and the `harness` block
   with the binary path, presence, build status, exit code and detail.
2. The runner writes the spec-index JSON to a temporary directory and passes
   `--spec-index <path>` to every harness mode.
3. For each discovered case with a valid descriptor the mode is selected by
   kind and case:
   - `positive` and `negative` use `call`;
   - `capability` and `refusal` use `check`;
   - `reloadable` `load_01` uses `load01`, `load_02` to `load_04` use `load`
     and `load_05` uses `load05`.
   Binary overrides given on the runner command line are forwarded to the
   matching harness flag. For `call` and `check`, the runner passes
   `--host-bindings <repo-root>/std/host-bindings.json` when that file
   exists.
4. For `load01` and `load`, the runner first builds the module object with
   `themis-build --lib <source> -o <module.o> --source-root <repo-root>`
   (plus `--host-bindings <repo-root>/std/host-bindings.json` when that file
   exists) in a temporary directory, from `source.standalone_source`,
   `source.module_source` or the derived path `std/<area>/<name>.themis` for
   the descriptor `module_id`. One object per source is reused across the
   reloadable cases. An empty manifest (`bindings: []`) is harmless.
5. Harness exit `0` is outcome `pass`; exit `1` is outcome `fail` with the
   failing checks from the harness JSON report; exit `3` is outcome
   `not_implemented` (never a pass); any other exit, a missing harness binary
   or a build failure is outcome `error`. `harness_built: false` leaves every
   valid fixture in outcome `error` and the status incomplete.

## FEATURE-MAP.md

`FEATURE-MAP.md` maps every conformance ID (artifact order, sections 2.5 to
14.5) to its cluster modules, the required fixture kinds, the fixture rows and
a status, and every module ID to its cluster, capability requirement and
required fixture kinds. Module cards maintain the file: they add fixture paths
to the `Fixtures` column and replace `not yet implemented` with `implemented`.

A conformance ID counts as missing while its `Status` cell is
`not yet implemented` or its `Fixtures` cell is `none`.

## Results schema (RESULTS.json)

The document is self-describing and records:

- `schema_version`, `gate`, `status` (`incomplete` or `complete`),
  `spec_version`, `commit` (repository HEAD at the recorded run), `date`;
- `abi_symbols` and `abi_profile_symbol_count`;
- `error_codes`, `modules`, `conformance_ids` (parsed artifact lists) and
  `diagnostic_codes_count`;
- `fixtures_found`, `fixtures_total`, `fixtures_run`, `fixtures_passed`,
  `fixtures_failed`, `fixtures_not_implemented`, `expected_files`;
- `harness_built` and `harness` (`binary`, `present`, `status`, `exit`,
  `detail`);
- `fixture_results`: one row per discovered case with `fixture_id`,
  `conformance_id`, `module_id`, `kind`, `case`, `outcome` (`pass`, `fail`,
  `not_implemented` or `error`), `detail`, `mode` and harness `exit`;
- `per_module` (counts per kind and the present reloadable case names),
  `missing_modules` (modules without one passing positive, one passing
  negative and all five passing reloadable cases), `missing_conformance_ids`,
  `fixture_errors` (unexpected module or kind directories);
- `feature_map` (parsed row counts, set-match flags and validation errors).

`RESULTS.md` records the source state, the replay commands, the summary, the
harness state, the per-module counts, the fixture result table and the
missing lists. Both files are rewritten by every default run and use only the
repository date (no timestamps beyond the day).

## WP-23 QA gate record (GATE-13 scope WP-23)

WP-23 covers the three system-layer clusters (Filesystem, Process and OS,
Crypto) and the seven modules `std.fs.path`, `std.fs.file`, `std.fs.dir`,
`std.os.process`, `std.os.system`, `std.crypto.digest` and
`std.crypto.random`. QA measured the gate for this scope on the recorded run:

- 7/7 modules meet the gate criteria (one passing positive, one passing
  negative, all five passing reloadable cases each); 73 fixture rows, all in
  outcome `pass`: 38 behavioral rows (7 positive, 23 negative, 8 capability,
  0 refusal) and 35 reloadable rows (7 x 5);
- the 11 conformance IDs of sections 8.5 to 10.5 (`STD-FS-01` to `STD-FS-04`,
  `STD-OS-01` to `STD-OS-04`, `STD-CRY-01` to `STD-CRY-03`) all have a
  `FEATURE-MAP.md` row in status `implemented` with fixture paths and at least
  one passing fixture row in `RESULTS.json`;
- the suite total is 150/150 pass with `fixtures_failed: 0` and
  `not_implemented: 0`; the runner still exits `1` (`status: incomplete`)
  only because the 11 modules and 21 conformance IDs of WP-24 and WP-25
  (network, protocol, HTTP, agent clusters) have no module yet.

The plan-level gate GATE-13 stays `Not passed` because WP-24 and WP-25 are
not done. Accepted QA notes and design choices for WP-23 (known gaps, not
silently claimed as covered):

- (a) Q6 `STD-FS-03`: the attenuated read-only refusal clause cannot be
  triggered by a fixture because the compiler does not lower
  `capability_derive` yet; the no-capability and scope-escape clauses are
  covered by passing capability fixtures.
- (b) `STD-CRY-02` effect rejection: the random capability fixture uses
  `themis-check` diagnostic `EFX-OUTSIDE-SET` (kind `capability`, design note
  section 5.7) instead of a `refusal` kind, because the artifact does not
  prefix that clause as a capability refusal.
- (c) `fs.path.join`: the allocator parameter cannot be called from the
  call-mode driver (the driver is zero-arg); the module `path_join` still
  type-checks and builds and its load and validation fixtures pass.
- (d) `std.crypto.digest` input and `std.crypto.random` output representation
  is hex `Text`; reopening to `Bytes` is recorded for when a `Bytes`
  constructor exists.
- (e) `process_terminate` V1 is self-request only (ruling Q10).
- (f) `os.system` API scope follows section 9.2 of the artifact.
- (g) The ABI 0.3.0 transition sync is closed: LLVM metadata signature,
  harness `entry_grants` and schema `native_symbol` "".
- (h) Grant provisioning and audit: a `process_control` grant with
  `audit: false` is not provisioned.
- (i) `load_02` to `load_04` run as the W1 projection scenario recorded
  above, not as VM or native execution of rich-typed values.

## WP-24 QA gate record (GATE-13 scope WP-24)

WP-24 covers the three network-layer clusters (Network transport, Network
protocols, HTTP framework) and the nine modules `std.net.socket`,
`std.net.tls`, `std.net.dns`, `std.proto.http`, `std.proto.websocket`,
`std.proto.codec`, `std.http.router`, `std.http.middleware` and
`std.http.server`. QA measured the gate for this scope on the recorded run:

- 9/9 modules meet the gate criteria (one passing positive, one passing
  negative, all five passing reloadable cases each); 138 fixture rows, all in
  outcome `pass`: 93 behavioral rows (20 positive, 58 negative, 15 capability,
  0 refusal) and 45 reloadable rows (9 x 5);
- the 15 conformance IDs of sections 11.5 to 13.5 (`STD-NET-01` to
  `STD-NET-05`, `STD-PRO-01` to `STD-PRO-05`, `STD-HTT-01` to `STD-HTT-05`) all
  have a `FEATURE-MAP.md` row (14 rows `partial` with a recorded gap, the
  reloadable row `STD-HTT-05` `implemented`), every listed fixture path exists
  and every row has at least one passing fixture row in `RESULTS.json`;
- the seven network API MUST rows of section 11.6 each map to fixture rows
  with passing fixtures: `streaming` (`STD-PRO-01`, `STD-PRO-04`),
  `cancellation` (`STD-NET-04`, `STD-PRO-04`, `STD-HTT-04`), `timeouts`
  (`STD-NET-04`, `STD-PRO-04`, `STD-HTT-04`), `pooling` (`STD-PRO-01`,
  `STD-PRO-04`), `body limits` (`STD-PRO-04`), `certificate verification by
  default` (`STD-NET-01`, `STD-NET-04`) and `graceful shutdown` (`STD-HTT-01`,
  `STD-HTT-04`);
- the suite total is 288/288 pass with `fixtures_failed: 0` and
  `not_implemented: 0`; the runner still exits `1` (`status: incomplete`)
  only because the 2 modules `std.agent.tool` and `std.agent.policy` and the
  6 conformance IDs `STD-AGT-01` to `STD-AGT-06` of WP-25 have no module yet.

QA verdict for WP-24 is partial: the gate stays `incomplete` on the recorded
gap clauses below (design note sections 2.5 and 6.11, ruling Q11); the MUSTs
are not lowered or reworded and no clause is claimed as covered. The
plan-level gate GATE-13 stays `Not passed` because WP-25 is not done.
Accepted QA notes and design choices for WP-24 (known gaps, not silently
claimed as covered):

- (a) TLS is policy-only in V1 (Q3): the `STD-NET-01` positive handshake
  clause, the `STD-NET-02` `STD-E-NET-07` untrusted-chain clause and the
  `STD-NET-04` certificate-verification-by-default rejection clause are
  recorded gaps (no TLS provider in the host runtime, no in-process peer, no
  certificate generator); no fixture fakes a handshake. The policy clauses
  (`STD-E-NET-09`, `-10`, `-05`, `-08`, `-03`, `-04`, verify-default and
  opt-in parameter shape, effect `random` rejection) carry passing fixtures.
- (b) Q6 `STD-NET-01` DNS elements: name resolution returns a scalar bounded
  address count (cap 8); the address list contents and the address
  formatting clause of section 11.1 are a recorded gap.
- (c) `STD-PRO-01`/`STD-PRO-04` WebSocket gaps (design 5.8 items 2 and 4):
  payload masking and frame encode, `Sec-WebSocket-Accept` SHA-1/base64
  derivation and server-to-client frame byte observability are recorded gaps;
  upgrade head parsing, frame header parsing, close codes and bounds pass.
- (d) `STD-PRO-01`/`STD-PRO-04` codec encode gap: the encode side is blocked
  by the missing byte-to-Text constructor / `Bytes` literal; decode, selector
  and size surface and bounded varint decode carry passing fixtures.
- (e) `STD-HTT-01`/`STD-HTT-04` server concurrent in-flight drain: the host
  task runtime creates no thread, executes no child body and `task_checkpoint`
  never returns 2 (no deadline setter), so graceful shutdown is asserted
  structurally (state transitions, drain 0 -> `STD-E-HTT-08`, request during
  or after shutdown -> `STD-E-HTT-09`, handler timeout -> `STD-E-HTT-10`,
  cancelled scope at a checkpoint -> `STD-E-NET-04`).
- (f) Received stream bytes are not observable in module code (Q7): the
  loopback round trip asserts byte counts only; byte-exact echo is host-runtime
  Rust unit test evidence, not a module-level fixture.
- (g) Q6 `STD-NET-03`/`STD-PRO-03`/`STD-HTT-03` read-only attenuated right
  refusal: no static per-operation right rule and no `capability_derive`
  lowering exist, so that clause is a recorded gap; no-capability,
  scope-escape and rights-widening clauses pass.
- (h) Language additions of design 5.8 are deferred, not done: a byte-to-Text
  constructor or `Bytes` literal (item 2) and first-class function values
  with TIR indirect-call lowering (item 3); the router returns a closed
  handler tag and the middleware chain takes a caller-supplied handler
  `Result` value (Q5 ruling). (Both language additions are superseded by the
  WP-28 closure update below: `byte_text`/`Bytes` and TIR 0.0.9
  `fn_ref`/`call_indirect` are landed.)
- (i) Harness allocator provisioning is closed by W4 (ruling Q4): a call-mode
  entry of signature `(allocator)->i64` runs with host heap handle 0
  (`expected.entry_allocator: true`); the remaining blocked items are the
  language gaps above, and the `std.http.server` serve export carries no
  allocator parameter so response bodies are a closed static table
  (`0`/`2`/`5` bytes; other values `STD-E-HTT-06`).

## WP-25 QA gate record (GATE-13 closure, all 13 clusters)

WP-25 closes the standard-library suite: after `std.agent.tool` (22 fixtures)
and `std.agent.policy` (8 fixtures) the QA run measured the full GATE-13
scope (`RESULTS.json` / `RESULTS.md`, repository revision
`92f44456e1d81b1c0d2a63fe3353a72daa85c2f4`, `spec_version` 0.0.5, date
2027-01-01). Every number below was re-measured from the recorded run output,
not copied from the design note:

- Runner: `python3 tests/stdlib/run_stdlib_suite.py` exit `0`, `status:
  complete`, `harness_built: true`; `fixtures_total` 318, `fixtures_passed`
  318, `fixtures_failed` 0, `fixtures_not_implemented` 0, `missing_modules:
  []`, `missing_conformance_ids: []`, `fixture_errors: []`.
- 27/27 modules meet the gate criteria (one passing positive, one passing
  negative and all five reloadable cases `load_01` to `load_05` in `pass`
  outcome each); the `per_module` table shows positive >= 1, negative >= 1 and
  reloadable 5 with `load_01`..`load_05` for every module.
- 318 fixture rows, all in outcome `pass`: 39 positive, 117 negative, 26
  capability, 1 refusal = **183 behavioral** rows and 135 reloadable rows
  (27 x 5 = **135 LOAD**); totals 183 + 135 = **318**.
- 53/53 conformance IDs: `FEATURE-MAP.md` has 53 rows in artifact order with
  the module and conformance sets matching the parsed artifact
  (`feature_map.conformance_ids_match_spec: true`,
  `modules_match_spec: true`, `errors: []`); every listed fixture path exists
  and every row has at least one passing fixture row in `RESULTS.json`. Row
  statuses: 32 `implemented` and 21 `partial` with the recorded gap clause
  note (`STD-NET-01`..`STD-HTT-05` as recorded in the WP-24 section below,
  and `STD-AGT-01`..`STD-AGT-06` whose implemented clauses and recorded gaps
  are listed in their status cells and module notes); no row is `not yet
  implemented` and no `Fixtures` cell is `none`.
- 13/13 clusters of THEMIS-ARCH-LANG-001 section 14 have at least one module:
  Core and collections, Memory and allocators, Sync and task, Time, Logging
  and tracing, Test and introspection, Filesystem, Process and OS, Crypto,
  Network transport, Network protocols, HTTP framework, Agent SDK.
- 7/7 network API MUST rows of section 11.6 still map to the WP-24
  conformance rows with passing fixtures: `streaming` (`STD-PRO-01`,
  `STD-PRO-04`), `cancellation` (`STD-NET-04`, `STD-PRO-04`, `STD-HTT-04`),
  `timeouts` (`STD-NET-04`, `STD-PRO-04`, `STD-HTT-04`), `pooling`
  (`STD-PRO-01`, `STD-PRO-04`), `body limits` (`STD-PRO-04`), `certificate
  verification by default` (`STD-NET-01`, `STD-NET-04`) and `graceful
  shutdown` (`STD-HTT-01`, `STD-HTT-04`).
- Refusal evidence: the one `refusal` fixture
  `std.agent.tool/refusal/tool_call_capability_absent` passes (`kind`
  refusal, conformance `STD-AGT-04`, static `CAP-ABSENT` via `themis-check`)
  and both runtime `STD-E-AGT-08` (1308) negatives pass as kind `negative`:
  `std.agent.tool/negative/policy_denied` (handler not invoked) and
  `std.agent.policy/negative/policy_check_denied`; the `STD-AGT-04` row and
  the `std.agent.tool` / `std.agent.policy` module rows list all three fixture
  paths.
- `FEATURE-MAP.md`: `STD-AGT-01`..`STD-AGT-06` rows present with fixtures and
  clause notes; both duplicated "## Module map" blocks are identical (27
  module rows each) and carry the `std.agent.tool` and `std.agent.policy` rows.
- Parsed artifact sets: 80 error codes (AGT `STD-E-AGT-01`..`STD-E-AGT-11` =
  1301..1311), 47 ABI symbols, 121 diagnostics codes.
- Regression suites at the same revision, all green: `tests/native` 98/98;
  `tests/grammar` `ALL 5 SUITES PASS`; `tests/type` `ALL 100 FIXTURES PASS`;
  `tests/tir` `ALL 46 FIXTURES PASS`; `tests/diagnostics` `ALL 131 CASES
  PASS`; `tests/preservation` 22/22 (`ALL 22 PRESERVATION CASES PASS`);
  `spec/preservation/check-preservation.py` PASS (3 seed manifests valid and
  hash-checked, 2 seed records valid, 7 negative probes rejected);
  `spec/packaging/check-package.py` PASS (8 seed records schema-valid, 21
  negative probes rejected); TCB manifest tests `cargo test -p themis-tir-opt
  --test manifests` 7/7; harness crate tests `cargo test --manifest-path
  tests/stdlib/harness/Cargo.toml` 24 + 24 passed; runner `--self-test` 59/59;
  `scripts/check-docs.py` 12/12 rules and `--self-test` 38/38;
  `cd compiler && cargo test --quiet` exit 0, 1700 tests passed, 0 failed, 0
  ignored across 123 binaries.

QA verdict: partial-on-gaps style, as for WP-23 and WP-24. The measured
artifacts satisfy every closure item of the WP-25 design note section 4.4, so
GATE-13 is eligible at plan level to move to `Passed`; the PO card
`STD-GATE13-RECORD` records `Passed` at this measured revision. The recorded
gaps below are known limits carried honestly, not lowered MUSTs and not
claimed as covered; no clause is reworded or dropped.

Recorded gaps carried from WP-22 to WP-25:

- WP-22 (core, memory, sync, time, log, test clusters): (a) `load_02` to
  `load_04` run as the W1 projection scenario recorded above, not as VM or
  native execution of rich-typed values (accepted as GATE-13 evidence; redo
  on a VM or native path if GATE-13 is read strictly); (b) `STD-COR-04`
  closest-match design choice in `std.core.types`; (c) `Bytes` comparison gap
  in V1: `eq`/`ne` on `Bytes` type-check but TIR-22 rejects them, so no
  `Bytes` equality fixture exists; (d) host-runtime `task_spawn` is bookkeeping
  only, so `STD-SYN-03` `child_failed` exercises the reachable rejected-join
  status path; (e) `std.log.trace` computes its record encoding itself rather
  than calling `themis_rt_log_write`; (f) `std.test.introspect` reads metadata
  through the ABI 0.2.0 self/value symbols, uses FNV-1a-64 digests and keeps
  the keyed `themis_rt_module_meta` symbol for `introspect_meta`; grammar v1
  has no buffer byte read.
- WP-23 (filesystem, process and OS, crypto clusters): (a) Q6 `STD-FS-03`
  read-only attenuated right refusal cannot be triggered by a fixture (no
  `capability_derive` lowering and no static operation-right diagnostic); the
  no-capability and scope-escape clauses pass; (b) `STD-CRY-02` effect
  rejection uses `themis-check` diagnostic `EFX-OUTSIDE-SET` (kind
  `capability`, not `refusal`); (c) `fs.path.join` takes an allocator
  parameter and cannot be called from the zero-argument call-mode driver
  (`path_join` still type-checks and builds; load and validation fixtures
  pass); (d) `std.crypto.digest` input and `std.crypto.random` output are hex
  `Text`; reopening to `Bytes` when a `Bytes` constructor exists; (e)
  `process_terminate` V1 is self-request only; (f) `os.system` API scope
  follows section 9.2 of the artifact; (g) the ABI 0.3.0 transition sync is
  closed (LLVM metadata signature, harness `entry_grants`, schema
  `native_symbol` ""); (h) a `process_control` grant with `audit: false` is
  not provisioned; (i) Q7 byte observability: directory entry name bytes and
  process argument/environment value bytes are not observable in module code,
  so `dir_entry_name_length` and the ABI 0.3.0 length-query forms are exposed
  and no buffer is allocated; (j) `STD-E-OS-06` system-error unmappable clause
  and the host `process_terminate` status 4 path are unreachable in the V1
  host runtime.
- WP-24 (network transport, network protocols, HTTP framework clusters): the
  recorded gaps of this WP-24 QA record are superseded by the WP-28 closure
  update below (real TLS provider, DNS address formatting, receive bytes,
  WebSocket accept/frame codec, codec encode, HTTP loopback exchange with
  streaming bodies, genuine concurrent server drain, static read-only right
  refusal and `requires` annotations). The only WP-24-era clause that remains
  open is the direct first-class handler call in `std.http.router` and
  `std.http.middleware` (see the closure update).
- WP-25 (agent SDK cluster): (a) capability value carrier (design note Q2):
  both modules declare `export version 1 capability policy_cap filesystem`
  with `grant policy_cap at boundary main` (metadata `entry_grants` record
  class `filesystem`, boundary `main`, audit false) as the V1 encoding of a
  capability value supplied at the declared call boundary; the modules bind no
  filesystem host symbol and perform no host access (they bind only
  `themis_rt_capability_check`, plus `themis_rt_task_checkpoint` and
  `themis_rt_task_cancel` in `std.agent.tool`); (b) class identity gap (Q3):
  `themis_rt_capability_check` checks liveness and the rights mask only, so
  class absence is not observable; the missing-right clause of `STD-E-AGT-08`
  is asserted by masks 4/8/12/15 denied on granted rights 3; reopening when a
  capability class query exists; (c) attenuated-rights clause not exercisable
  (no `capability_derive` lowering); (d) elapsed invocation timeout gap (Q6):
  section 14.4 fixes `std.agent.tool` effects to `task_control` and `cancel`
  (no `clock`) and the host task runtime has no deadline setter, so elapsed
  time is not measurable; `timeout_ms <= 0` and checkpoint return 2 map to
  `STD-E-AGT-10`; (e) handler representation gap (Q4): closed built-in
  handler tags 1..3 (echo/zero/fail) with `handler_tag` and `handler_effects`
  in `tool_decl`, because grammar v1 / TIR 0.0.8 has no indirect-call
  lowering; (f) typed input gap (Q5): one scalar parameter per tool (Int,
  Bool, Text) with caller-supplied `encoded_size` compared to explicit
  `max_input_bytes` and `max_text_len`; no serialization format and no
  multi-field record or list parameter; (g) `std.agent.policy` has no
  capability or refusal fixture of its own (design section 4.2: no
  class-mapped effect); its boundary grant `policy_cap` carries the runtime
  policy evaluation and the non-attenuable policy-without-audit-marker clause
  is a result code (`STD-E-AGT-09`) asserted by negative
  `invalid_policy_declaration`, not a capability fixture; (h) `STD-E-AGT-08`
  is a result code, not a diagnostics-registry code, so it cannot be a
  `refusal`-kind expectation; the static refusal fixture is standalone-source
  (`CAP-ABSENT` at the tool-call path) and the two runtime refusals are
  `negative` fixtures; call-mode drivers declare `grant c: capability
  policy_cap` because a `module_source + driver` refusal fixture cannot
  produce `CAP-ABSENT` for these modules; (i) the duplicated "## Module map"
  block in `FEATURE-MAP.md` is updated identically in both copies and not
  deduplicated in WP-25 cards (recorded for a later docs card).

## WP-28 network closure update (V1.1, task-2)

WP-28 closed the recorded network gaps of the WP-24 QA record. The artifacts
that carry the closure are THEMIS-ABI-001 0.5.0 (host-buffer convention, ten
network/host-buffer symbols plus the three WP-29 capability-closure symbols,
real TLS provider contract, `_themis_rt_process_terminate` real
self-signal delivery), `std/host-bindings.json` (ABI artifact version 0.5.0;
137 bindings after the WP-29 capability class-query bindings), `compiler/crates/host-runtime` (host-buffer handle table,
socket/UDP receive bytes, file read bytes, directory-entry name bytes, DNS
address formatting, macOS Security.framework SecureTransport/SecTrust TLS 1.2
provider with local CA-signed EC P-256 test certificates under
`compiler/crates/host-runtime/tests/certs/`, real `task_set_deadline`, real
self-`SIGTERM`), `std/net/*`, `std/proto/*` and `std/http/*`.

Closed clauses and their fixtures:

- Real TLS handshake: `STD-NET-01` positive handshake with certificate
  verification by default against the supplied CA trust anchor
  (`std.net.tls/positive/verify_by_default_handshake`), the explicit opt-in
  disable pair (`std.net.tls/positive/opt_in_disable`), untrusted chain
  `STD-E-NET-07` and server-name mismatch `STD-E-NET-07`
  (`std.net.tls/negative/{untrusted_chain,hostname_mismatch}`), handshake
  failure against a non-TLS peer `STD-E-NET-08`
  (`std.net.tls/negative/handshake_failed`), malformed anchors
  `STD-E-NET-09` (`std.net.tls/negative/anchors_missing`). The single-threaded
  fixtures use the documented local loopback TLS peer
  `_themis_rt_tls_loopback` (ABI 0.5.0): it runs a real client handshake
  against a real server handshake over a fresh loopback TCP pair and never
  fabricates a handshake; `_themis_rt_tls_accept` is the blocking
  listener-based server peer. TLS connection handles work with
  `tls_send`/`tls_recv`/`tls_recv_bytes`/`tls_close` as well as the raw
  `net_send`/`net_recv`/`net_recv_bytes`/`net_close` symbols.
- Receive bytes observable (`Q7`): ABI 0.5.0 host-buffer convention (handle +
  `buf_len`/`buf_copy`/`buf_release`) and `net_recv_bytes` /
  `net_udp_recv_bytes` / `tls_recv_bytes` / `http_stream_write` /
  `rt_net_recv_bytes`. Fixtures:
  `std.net.socket/positive/recv_bytes_loopback`,
  `std.net.tls/positive/verify_by_default_handshake`,
  `std.proto.http/positive/loopback_exchange`,
  `std.proto.websocket/positive/upgrade_frame_loopback`,
  `std.http.server/positive/drain_dynamic_body`.
- DNS address list formatting: `dns_resolve_addr` writes the formatted address
  text of a 0-based element into a caller Text buffer; count API unchanged.
  Fixture: `std.net.dns/positive/address_formatting`.
- WebSocket `Sec-WebSocket-Accept` (SHA-1 + base64 in pure source), payload
  masking and frame encoding, frame decoding and server-to-client byte
  observability. Fixtures:
  `std.proto.websocket/positive/accept_and_frame_codec` and
  `std.proto.websocket/positive/upgrade_frame_loopback`.
- Codec encode side over the `byte_text`/`bytes_from_text`/`bytes_concat`
  Bytes primitives with explicit allocator and `out_limit`, and an
  encode/decode round trip. Fixture:
  `std.proto.codec/positive/encode_roundtrip`.
- HTTP loopback client exchange through a bound listener, explicit-allocator
  serializer, streaming body write/read and observable response bytes.
  Fixture: `std.proto.http/positive/loopback_exchange`.
- HTTP server wire head received and parsed through the host-buffer API,
  dynamic response bodies with the explicit allocator, and a genuine
  concurrent in-flight handler drained through the structured task scope (real
  host thread child body + scope deadline setter): drain budget expiry
  `STD-E-HTT-08`, handler timeout `STD-E-HTT-10`, cancellation
  `STD-E-NET-04`. Fixture:
  `std.http.server/positive/drain_dynamic_body`.
- Static read-only attenuated right refusal (`Q6`): `requires` annotations on
  the grant parameters of the network operations (`call`, `read`, `write`
  rights as applicable); fixtures
  `std.net.{socket,tls}/capability/read_only_right_refusal`,
  `std.proto.{http,websocket}/capability/read_only_right_refusal`,
  `std.http.server/capability/read_only_right_refusal` (diagnostic
  `CAP-RIGHT-ABSENT`).
- Reloadable `load_01` export expectation lists were regenerated for the
  modules whose export tables changed (`std.net.{socket,tls,dns}`,
  `std.proto.{http,websocket,codec}`, `std.http.server`); `load_01..05` pass
  for all nine network modules.

Router and middleware handler function values (TIR 0.0.9 closure): the
`STD-HTTP-01` handler-call clause is now closed as well. `std.http.router`
stores a first-class handler `fn (route_request) -> Result <route_response,
Text>` in each route slot (`route_register (table, method, pattern, h)`) and
`route_dispatch` calls the matched handler directly with the request value
`{ method, path }` through `fn_ref`/`call_indirect`, returning the handler's
`Result` unchanged; no handler is called on `STD-E-HTT-01`/`STD-E-HTT-02`.
`std.http.middleware` takes the application handler `fn (mw_request) ->
Result <mw_response, Text>` in `middleware_run`, calls it directly only after
every slot passes, returns `ok(response)` unchanged and maps a handler `err`
to `STD-E-HTT-06`; a short-circuiting slot or malformed chain returns
`STD-E-HTT-05` without calling the handler. Fixtures updated:
`std.http.router/{positive/route_match,positive/must_disposal,negative/route_not_found,negative/method_not_allowed,negative/invalid_pattern,negative/duplicate_route,negative/must_disposal}`
and
`std.http.middleware/{positive/chain_order,positive/must_disposal,negative/short_circuit,negative/handler_failed,negative/must_disposal}`
now register and pass real handler functions (handler status identity,
request path/method echo, custom status/body, handler error propagation and
"handler not called on rejection" are asserted); the LOAD-05 TIR document
pairs for both modules were regenerated at TIR 0.0.9 for the new signatures.
`STD-HTT-01`..`STD-HTT-05` and the router/middleware module rows are
`implemented`.

## WP-29 system and Agent SDK closure update (V1.1, task-7)

WP-29 closed the recorded WP-23 system and WP-25 Agent SDK gaps. The artifacts
that carry the closure are THEMIS-ABI-001 0.5.0 (sixty-one host runtime
symbols: the three capability-closure symbols `_themis_rt_capability_class`,
`_themis_rt_capability_derive` and `_themis_rt_capability_revoke`),
`std/host-bindings.json` (ABI artifact version 0.5.0; 137 bindings),
`compiler/crates/host-runtime` (closed class-tag query, attribute-narrowing
derivation with widening and non-attenuable refusal, handle revocation),
`compiler/crates/llvm` (`capability_derive` and `capability_revoke` lowering)
and `compiler/crates/tir-lower` (a capability-typed `let`/assignment records
the live capability value so grant-parameter host calls receive a derived
handle), `std/fs/*`, `std/os/process`, `std/crypto/*`, `std/core/types`,
`std/log/trace`, `std/test/introspect`, `std/agent/*` and the fixtures below.
The full suite measured 358 fixtures, all `pass`.

Closed clauses and their fixtures:

- Static and runtime capability rights (`STD-FS-03`): public `std.fs.file` and
  `std.fs.dir` operations declare `requires read` / `requires write` grant
  parameters and the capability fixtures
  `std.fs.{file,dir}/capability/attenuated_read_only_write` assert the static
  `CAP-RIGHT-ABSENT` refusal. Runtime attenuation executes: `attenuate c
  { read }` lowers to TIR `capability_derive` and `_themis_rt_capability_derive`
  and the host refuses the write right on the derived handle (status `-3`,
  mapped to `STD-E-FS-03`), asserted by
  `std.fs.file/negative/attenuated_write_denied` and
  `std.fs.dir/negative/attenuated_write_denied` through the exported
  host-bound intrinsics `rt_fs_write_raw` / `rt_fs_dir_remove_raw` (the
  intrinsics carry no `requires` annotation; the public wrappers carry it).
- `fs.path.join` allocator fixture: `std.fs.path/positive/path_join_allocator`
  and `negative/path_join_invalid` use a `(allocator)->i64` entry
  (`entry_allocator: true`) and join real paths after the allocator-argument
  lifetime fix.
- Byte observability (`Q7`): `std.fs.file/file_read_into`,
  `std.fs.dir/dir_entry_name_into`, `std.os.process/process_arg_into` and
  `process_env_into`, `std.crypto.random/rand_into`, module-side log payload
  encoding with stderr assertions (`std.log.trace/positive/log_and_span`) and
  metadata record text buffers with `metadata_contains` and the real keyed
  `introspect_meta` (`std.test.introspect/positive/introspect_and_assert`).
- Process signals: `_themis_rt_process_terminate` delivers real `SIGTERM`;
  `std.os.process/positive/self_signal_delivery` expects signal death through
  `expected.expected_signal: "SIGTERM"` and the previous positive fixture no
  longer terminates itself. `std.os.process/negative/byte_buffer_too_small`
  covers the empty/too-small destination buffer (`STD-E-OS-04`).
- Crypto `Bytes` entry points: `sha256_bytes_digest`, `hmac_sha256_bytes_digest`,
  `verify_tag_bytes` (64-byte lowercase hex tag Bytes), `sha256_hex_bytes`,
  `hmac_sha256_hex_bytes`, `rand_into` and `rand_bytes_value`; the pre-existing
  `hex_digit_text` mapping bug (`sha256_hex` returned `0000...`) was fixed; see
  `std.crypto.digest/positive/digest_vectors`,
  `std.crypto.digest/negative/{bytes_invalid_key,bytes_invalid_tag_length}` and
  `std.crypto.random/positive/entropy_fill`.
- Core `Bytes` equality: `std.core.types` exports `bytes_eq`/`bytes_ne` (TIR
  0.0.9 `bytes_eq`) and `positive/compare_and_convert` constructs `Bytes` with
  `bytes_from_text`.
- Agent capability class identity (`STD-AGT-03`/`STD-AGT-04`):
  `std.agent.policy` and `std.agent.tool` bind `themis_rt_capability_class`
  (`rt_capability_class_raw`) and compare the observed class tag with the policy
  `class_tag`; `std.agent.policy/negative/class_mismatch_denied` and
  `std.agent.tool/negative/class_mismatch_denied` assert that network,
  process_control, generic, ffi and device policies are refused closed with
  `STD-E-AGT-08` on the filesystem boundary capability (masks that the granted
  rights would otherwise satisfy), while class `1` policies remain admitted.
- Agent runtime attenuation (`STD-AGT-03`/`STD-AGT-04`): the value-taking APIs
  `policy_check_value`, `tool_invoke_value` and `tool_invoke_handler_value`
  evaluate a caller-supplied (possibly `attenuate`-derived) capability value
  and return a receipt carrying the decision and the capability value;
  `std.agent.policy/{positive/attenuated_rights_allowed,negative/attenuated_rights_denied}`
  and
  `std.agent.tool/{positive/attenuated_rights_allowed,negative/attenuated_rights_denied}`
  assert that a read-only attenuation admits a read-only policy and refuses a
  policy requiring write/call/attenuate with `STD-E-AGT-08` without invoking
  the handler. The static attenuated-rights refusal remains covered by
  `std.agent.{tool,policy}/capability/attenuated_without_read_refused`.
- Agent handler function values and typed multi-field/list inputs: already
  realised by `tool_invoke_handler` (`fn_ref`/`call_indirect`), the
  `tool_args` record kinds 4/5 and `negative/{handler_input_validation,handler_elapsed_timeout}`.
- Agent elapsed invocation timeout: `std.agent.tool` dispatch declares the
  `clock` effect, arms the structured-scope deadline with
  `_themis_rt_task_set_deadline`, reads `_themis_rt_clock_monotonic` and
  enforces elapsed overrun (`STD-E-AGT-10`); `negative/handler_elapsed_timeout`
  asserts the slow function-value handler overruns `timeout_ms = 1` and admits
  `timeout_ms = 1000`.
- Agent refusal fixtures: `std.agent.policy/refusal/tool_call_capability_absent`
  is the policy module's own `CAP-ABSENT` refusal fixture alongside
  `std.agent.tool/refusal/tool_call_capability_absent`.
- `capability_revoke` lowering: TIR `capability_revoke` lowers to
  `_themis_rt_capability_revoke` and marks the handle dead.
  `compiler/crates/host-runtime/tests/host_runtime.rs` covers attribute
  narrowing, widening refusal, non-attenuable refusal, class tags, revocation
  and idempotence; `compiler/crates/llvm/src/build_tests.rs`
  `test_capability_derive_and_revoke_lowering_and_runtime` builds a native
  executable whose derived handle passes a capability check, is revoked by an
  injected TIR `capability_revoke`, and fails the next check. No Themis source
  construct emits `capability_revoke` yet (lexical revocation at scope exit is
  a compiler-card reopening, not a GATE-13 clause).
- `FEATURE-MAP.md`: the duplicated "## Module map" block was deduplicated to one
  copy; `STD-AGT-01`..`STD-AGT-06` and the system rows list the new fixtures
  and are `implemented` except where noted below.

Remaining recorded gaps after WP-29 (honest, not claimed as covered):

- WP-22: (a) LOAD-02..04 W1 projection and (d) host `task_spawn` bookkeeping
  remain outside this closure (runtime/lead cards); `load_02`..`load_04`
  fixtures still run as the recorded projection scenario.
- WP-23: (b) `STD-CRY-02` effect rejection stays a `capability` fixture with
  `EFX-OUTSIDE-SET` (the artifact does not prefix that clause as a refusal);
  (f) `os.system` API scope follows section 9.2; (j) the host
  `process_terminate` status 4 path and the unmappable `STD-E-OS-06` clause are
  unreachable in the V1 host runtime (the `system_error_map` fixture covers
  the mapping API). No behavior is fabricated for these.
- WP-25: (a) the capability value carrier remains the boundary grant
  `policy_cap filesystem` (`grant policy_cap at boundary main`), plus the
  value-taking receipt APIs for explicitly supplied/attenuated values; a
  distinct runtime capability value representation is still a reopening
  condition of §14.2/§14.4. Source-level `capability_revoke` emission at
  lexical scope exit is not wired (TIR lowering and native execution are
  verified). No other WP-25 gap remains open.

## Files

- `run_stdlib_suite.py` -- runner (SPDX Apache-2.0).
- `README.md` -- this file.
- `FEATURE-MAP.md` -- conformance-ID and module map.
- `expected.schema.json` -- closed JSON Schema of `expected.json`.
- `RESULTS.md`, `RESULTS.json` -- baseline results of the default run.
- `harness/` -- QA harness crate (`Cargo.toml`, `Cargo.lock`, `src/**`,
  `tests/**`, `.gitignore`).

All tracked files are ASCII and English only.
