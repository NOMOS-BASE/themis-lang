# Themis compiler workspace (Slice 1 prototype)

This workspace is the walking skeleton for Slice 1 of the compiler diagnostic
and TIR work. It is written in Rust with the standard library only. The
toolchain is pinned by `rust-toolchain.toml`.

## Scope

This prototype implements:

- the canonical JSON review projection (RFC 8785 JCS) of the TIR schema
  version 0.0.1;
- closed-world structural validation of TIR schema version 0.0.1;
- deterministic CBOR encoding and strict decoding under RFC 8949 section 4.2.1;
- the `tir_hash` input formula of DR-ARCH-D01 and the SHA-256 digest record;
- the versioned D-12 diagnostic JSON shape and code registry in `themis-diag`;
- the `tir-check` command-line verifier over the golden fixtures in
  `spec/tir/fixtures`;
- the independent verifier (`themis-verify`, binary `tir-verify`): it re-derives
  structural and canonical obligations (`VR-STRUCT`) from canonical TIR using only
  the decoder/TCB functions (`parse_json_strict`, `canonical_json`, `Value`) and
  its own traversal, without calling the compiler validator; out-of-fragment
  obligations (`VR-OWN`, `VR-LIFE`, `VR-EFF`, `VR-CAP`, `VR-EXH`, `VR-ABI`) are
  reported `unsupported` or `unknown` (partial coverage), never `absent`, and
  block promotion;
- the differential comparison record between the compiler pipeline and the
  verifier (`compare_bytes`); the verifier result is authoritative and a
  compiler assertion is never accepted, so a disagreement is recorded as a
  failure rather than resolved in the compiler's favour;
- the TCB boundary: the decoder is reused, the compiler validator is not called
  by the verifier path;
- the VM evaluator (`themis-vm`) for the minimal TIR v0.0.1 execution subset:
  `i64`, `bool`, `unit`; `const`, `let`, `binop` (`add`/`sub`/`mul`/`eq`/`lt`),
  `cond_br` if/else, `call`/`return`; with stable `VM-xx` diagnostics;
- the bytecode container encoder, strict decoder and bounded fuzz (`themis-bytecode`);
- the runtime (`themis-runtime`) Stage A1 prototype: stable `ModuleId`,
  monotonic `GenerationId`, versioned export table, dispatch indirection,
  `current`/`old` two generations, reachability registry with fail-closed third
  load, rollback as a current-generation switch, and stable `RT-xx` diagnostics.

It is not a parser, compiler or type checker. It does not cover the full V1
supported subset of decision O-14, and it makes no conformance claim beyond the
published fixtures. The runtime is a Stage A1 prototype: it has no type checker,
ownership, effects or capabilities, and it deliberately omits state migration,
an external supervisor, process-generation replacement and change
classification / hot-swap (those belong to Slice 4 / Stage F).

## Build and test

Run these commands from the `compiler/` directory:

```text
cargo fmt --check
cargo test --quiet
```

## Run the fixture checker

From the `compiler/` directory:

```text
cargo run --quiet --bin tir-check -- ../spec/tir/fixtures
```

The checker prints one line per fixture and a summary, and exits 0 only when
every positive fixture verifies and every negative fixture is rejected.

## Run the independent verifier and differential check

From the `compiler/` directory:

```text
cargo run --quiet --bin tir-verify -- ../spec/tir/fixtures
```

`tir-verify` prints one canonical JSON differential record per fixture and exits
0 only when the positive fixtures pass, the negative fixtures are rejected with
their stable codes on both sides, the compiler and verifier agree, and no
obligation is reported `absent`.

## Run the VM and runtime tests

From the `compiler/` directory:

```text
cargo test --quiet -p themis-vm
cargo test --quiet -p themis-runtime --test stage_a1
```
