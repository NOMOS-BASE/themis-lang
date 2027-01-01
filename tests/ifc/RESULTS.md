# IFC suite results (post-V1 static semantics)

Suite: `tests/ifc` -- post-V1 information-flow control for `secret T` and
`declassify` (explicit and implicit flows, fail-closed). The fragment, rules
and limitations are specified in
[`docs/design/post-v1-static-semantics.md`](../../docs/design/post-v1-static-semantics.md)
section 2.

## Command

From the repository root:

```
export PATH="$HOME/.cargo/bin:$PATH"
python3 tests/ifc/run_ifc_suite.py
```

The runner builds `themis-check` in release
(`cargo build --release --manifest-path compiler/Cargo.toml -p themis-typeck`),
runs each fixture twice with `themis-check --json --check main.themis` in the
fixture directory, and requires: identical stdout/exit code across runs, JSON
schema version equal to `spec/diagnostics/registry.json`, expected `ok`, and
exact sorted `diagnostic_codes`.

## Machine-readable record

Every run also writes [`RESULTS.json`](RESULTS.json) next to this file. The
record is deterministic -- sorted keys, fixture-name order, no timestamps,
durations or absolute paths -- so a repeated run on the same tree is
byte-identical. It carries `schema` (`themis.ifc_suite_results.v1`), `suite`,
`status`, `total`, `passed`, `failed` and a `cases` list with each fixture's
name, expected and observed `ok` plus sorted `diagnostic_codes`, `result`
(`PASS`/`FAIL`) and `failures` (empty on a pass).

## Result (final worktree)

```
$ python3 tests/ifc/run_ifc_suite.py
PASS accept_declassified_condition
PASS accept_declassify_return
PASS accept_detached_task_public
PASS accept_public_to_secret
PASS accept_secret_arg_to_secret_param
PASS accept_secret_array_sink
PASS accept_secret_sink
PASS reject_detached_task_secret_read
PASS reject_explicit_return
PASS reject_implicit_branch_result
PASS reject_implicit_control_call
PASS reject_intra_function_mixed_flow
PASS reject_record_secret_field
PASS reject_secret_arg_public_param
PASS reject_secret_array_return
PASS reject_secret_assignment
PASS reject_secret_let_annotation
PASS reject_secret_source_return
PASS reject_unannotated_let_leak
IFC suite: 19 passed, 0 failed, 19 total
```

All 19 fixtures pass (7 accept + 12 reject). Every rejection uses the existing
`TYP-MISMATCH` code; no new diagnostic code was introduced.

## Coverage map

| Fixture | Checked rule |
|---|---|
| `accept_declassify_return` | `declassify` lowers `secret Int` to public at `ret`; public argument may enter a `secret` parameter |
| `accept_secret_sink` | public-to-secret flow into a `secret Int` `let` binding |
| `accept_declassified_condition` | `if declassify c then ...` has public PC, so a call in the branch is allowed |
| `accept_secret_arg_to_secret_param` | secret argument accepted by a `secret`-labelled parameter |
| `accept_public_to_secret` | public value returned from a `secret` return type; call result public |
| `accept_secret_array_sink` | `secret array Int 2` sink of an array value |
| `accept_detached_task_public` | detached task body touching only public locals |
| `reject_explicit_return` | secret source at public `ret` |
| `reject_secret_source_return` | call result labelled secret by declared `secret` return type |
| `reject_unannotated_let_leak` | unannotated `let s = get()` infers secret; public `ret s` rejected |
| `reject_implicit_branch_result` | `if` with secret condition yields secret result at public `ret` |
| `reject_implicit_control_call` | call under secret PC (implicit control flow) rejected |
| `reject_secret_arg_public_param` | secret argument to public parameter |
| `reject_secret_let_annotation` | annotated public `let` initialised from secret |
| `reject_secret_assignment` | assignment of secret value to public mutable local |
| `reject_secret_array_return` | array literal containing secret element returned as public array |
| `reject_record_secret_field` | field read from a record whose type has a secret field |
| `reject_intra_function_mixed_flow` | secret result through a call and public binding |
| `reject_detached_task_secret_read` | detached task body sees outer binding labels; secret read into a public local rejected |

## V1 regression evidence

* `python3 tests/type/run_type_suite.py` -> `ALL 104 FIXTURES PASS`
  (positive 41, negative 34, coherence 11, budget 9, mono 9).
* `cargo test --manifest-path compiler/Cargo.toml -p themis-typeck` ->
  326 lib tests + 16 binary tests pass (0 failed).
* `cargo test --manifest-path compiler/Cargo.toml -p themis-llvm` -> all
  test binaries pass (116/4/10/13/5/5 plus doc tests), confirming that IFC
  emits no diagnostics on ordinary Result/Option/propagate/convert programs.

## Notes / limits

* IFC is a source front-end pass over the build AST (`ifc.rs`); labels are
  erased from `Ty`/TIR and not re-derived by the verifier.
* Per-value labels: reading any field of a secret-labelled record is secret.
  The record fixture uses the secret field; a public field of a
  secret-labelled record is conservatively also treated as secret.
* Generic parameters are not secret-polymorphic; an explicit `secret T`
  signature is required.
* Handlers/perform/resume and detached tasks are traversed conservatively;
  handler runtime semantics and operation result typing are outside this
  static-semantics suite and are covered by the post-V1 runtime design note
  in [`docs/design/post-v1-runtime-semantics.md`](../../docs/design/post-v1-runtime-semantics.md).
* The fixture run also requires `themis-check` to report `ok: false` and exit
  code 1 for every reject fixture; a fixture whose parser rejects the syntax
  (for example a reserved keyword used as a name) fails the expected-code
  comparison and is not counted as a pass.
