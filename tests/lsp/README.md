# themis-lsp conformance suite

Independent black-box test suite for the `themis-lsp` binary. The runner
spawns the server as a real editor would, speaks JSON-RPC 2.0 over its stdio
pipes with a hand-written `Content-Length` framer, and compares published
diagnostics with `themis-check --json` on the same file (mapping per
`spec/diagnostics/themis-diagnostics-registry.md` section 6.2).

## Run

```sh
python3 tests/lsp/run_lsp_suite.py
```

No third-party packages, no network. Python 3 standard library only. The
runner builds `compiler/target/debug/themis-lsp` and
`compiler/target/debug/themis-check` with `cargo build` when either binary is
missing; cargo is looked up on `PATH` and then in `~/.cargo/bin`. Temporary
fixture files are created in a fresh temporary directory outside the
repository and removed when the run ends.

Each case has a bounded frame timeout of 3 seconds and negative "no frame"
checks wait 2 seconds (one cross-uri leak check waits 1 second). A passing run
prints one line per case and `ALL N CASES PASS`; any failure prints
`N/M CASES PASS, K FAILED` and exits 1.

## Files

```text
tests/lsp/run_lsp_suite.py   runner and stdlib JSON-RPC client
tests/lsp/RESULTS.json       per-case checks, notes, spec deviations
tests/lsp/RESULTS.md         recorded run summary and case table
tests/lsp/FEATURE-MAP.md     V0 contract lines mapped to case ids
tests/lsp/README.md          this file
```

`RESULTS.json` and `RESULTS.md` are deterministic: no timestamps, durations,
random paths, or process ids. Two consecutive runs produce byte-identical
files.

## Cases

24 cases, C01-C24, covering initialize/initialized, shutdown/exit, request and
notification errors, Content-Length framing and pipelining, document
sync didOpen/didChange/didClose, diagnostic projection and parity, two
independent documents, empty and non-ASCII text, a percent-encoded space uri,
a multi-error document with stable ordering, and known parser limits. See
`tests/lsp/FEATURE-MAP.md` for the contract-to-case mapping.

## Known limitations

Observed and locked by this suite:

- Strict JSON parsing: a JSON body with a float number (for example
  `{"jsonrpc":"2.0","id":1.5,"method":"shutdown"}`) or with duplicate keys is
  rejected by `themis_tir::parse_json_strict`, so the server returns error
  `-32700` with `id: null` and stays alive. Source:
  `compiler/crates/lsp/src/transport.rs:118`. Case C23 locks this behavior.
  An editor that sends non-integer ids or float fields hits this limit; fixing
  it requires a parser change, not a test change.
- A frame without a `Content-Length` header terminates the server with exit
  code 1 and stderr `themis-lsp: frame error: missing Content-Length header`
  (it does not hang and does not emit a `-32700` response). Case C16 locks
  this behavior.
- V0 does not remap UTF-16 code unit offsets for non-ASCII text. The suite
  only checks that non-ASCII text produces a valid publish envelope and that
  the server stays alive (C11).

Observed manually, not asserted as contract cases:

- A header line that is not valid UTF-8 terminates the server with exit code
  1 and stderr `themis-lsp: frame error: headers exceed size limit`. The
  source variant is named `HeaderTooLong`; the label is only a name, the
  trigger here is the failed UTF-8 header decode in
  `compiler/crates/lsp/src/transport.rs:88`.
- A `shutdown` notification without an `id` sent before `initialize` still
  sets the shutdown flag, so a following `exit` exits with code 0.
- `didClose` publishes the last opened document version (or null when the uri
  was not open); the contract only requires the empty diagnostics array, so
  C08 records the observed version without failing on it.
