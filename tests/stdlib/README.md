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
  entry_allocator?}` (`entry_allocator` is an optional boolean, default
  false) with one or more entries closed
  `{export_name, native_symbol?, exercises, arguments, expected_result,
  expected_exit_status}`; `arguments` must be `[]`; `exercises` must be
  non-empty unless `trap` is present; without `trap` the exit status is `0`,
  with `SIGTRAP` it is `133` and with `SIGABRT` it is `134`;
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
  `Result` value (Q5 ruling).
- (i) Harness allocator provisioning is closed by W4 (ruling Q4): a call-mode
  entry of signature `(allocator)->i64` runs with host heap handle 0
  (`expected.entry_allocator: true`); the remaining blocked items are the
  language gaps above, and the `std.http.server` serve export carries no
  allocator parameter so response bodies are a closed static table
  (`0`/`2`/`5` bytes; other values `STD-E-HTT-06`).

## Files

- `run_stdlib_suite.py` -- runner (SPDX Apache-2.0).
- `README.md` -- this file.
- `FEATURE-MAP.md` -- conformance-ID and module map.
- `expected.schema.json` -- closed JSON Schema of `expected.json`.
- `RESULTS.md`, `RESULTS.json` -- baseline results of the default run.
- `harness/` -- QA harness crate (`Cargo.toml`, `Cargo.lock`, `src/**`,
  `tests/**`, `.gitignore`).

All tracked files are ASCII and English only.
