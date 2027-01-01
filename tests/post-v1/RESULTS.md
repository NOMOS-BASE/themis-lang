# Post-V1 closure evidence audit results

Deterministic record of the last run of `tests/post-v1/run_post_v1_suite.py`; no timestamps, absolute paths or process ids.

## Source state

- Repository HEAD at the recorded run: `8c81018c9574da3b8ba976bfda0a3c79fb13de8c`.
- Tracked working-tree modifications at the recorded run: none.
- Evidence files hashed at the recorded run: 56 (sha-256 `9e3655ad9a44f93954f8d367a78b67f3dc979db016c84141f6b984e77b63a6dd`; each check names its evidence files).
- Options: cargo tests `enabled`; conformance suites re-run `not re-run`.

## Replay

```
python3 tests/post-v1/run_post_v1_suite.py
python3 tests/post-v1/run_post_v1_suite.py --with-suites
python3 tests/post-v1/run_post_v1_suite.py --self-test
```

## Summary

- Status: `complete`
- Items: 7 total, 7 pass, 0 pass with skips, 0 fail.
- Checks: 99 total, 99 passed, 0 failed, 0 skipped.
- Cargo runs: 15 (0 failed).
- Conformance suites re-run: 0 (0 failed).
- Gaps: 0.

| Item | Claim | Status | Checks passed | Checks failed | Checks skipped |
|---|---|---|---:|---:|---:|
| PV-1 | Real TLS provider | PASS | 11 | 0 | 0 |
| PV-2 | Byte constructor, SHA-1/base64 and codec encode | PASS | 17 | 0 | 0 |
| PV-3 | Host read-back bytes (host-buffer convention) | PASS | 13 | 0 | 0 |
| PV-4 | Bounded worker-pool task runtime, helping joiner and deadlines | PASS | 10 | 0 | 0 |
| PV-5 | Capability class query | PASS | 9 | 0 | 0 |
| PV-6 | capability_derive lowering | PASS | 21 | 0 | 0 |
| PV-7 | Process-isolated native executable bridge | PASS | 14 | 0 | 0 |

## Baseline artifact checks

| Check | Kind | Result | Detail |
|---|---|---|---|
| ABI 0.6.0 closed host runtime symbol set | artifact | PASS | 69 unique 3.4 symbol rows (expected 69); version 0.6.0: yes; target symbols 28/28 |
| host bindings table at ABI 0.6.0 | artifact | PASS | abi_artifact_version=0.6.0; 149 bindings (expected 149) |
| tracked stdlib conformance results | artifact | PASS | status=complete spec=0.0.9 fixtures=367/367 failed=0 not_implemented=0 abi_symbols=69 |
| tracked runtime-evolution conformance results | artifact | PASS | total=58 passed=58 failed=0 |

## PV-1 - Real TLS provider

Claim: tls_handshake/tls_accept/tls_loopback perform a real TLS 1.2 handshake through macOS Security.framework SecureTransport and SecTrust with verification by default against explicit anchors only.

| Check | Kind | Result | Detail |
|---|---|---|---|
| SecureTransport/SecTrust TLS provider implementation | source | PASS | 10/10 required tokens in compiler/crates/host-runtime/src/tls.rs |
| verification by default against explicit anchors only | source | PASS | 5/5 required tokens in compiler/crates/host-runtime/src/tls.rs |
| host TLS entry points call the provider | source | PASS | 8/8 required tokens in compiler/crates/host-runtime/src/macos.rs |
| C ABI wrappers for the three TLS symbols | source | PASS | 6/6 required tokens in compiler/crates/host-runtime/src/lib.rs |
| stdlib TLS module binds the host symbols | source | PASS | 7/7 required tokens in std/net/tls.themis |
| host bindings map the TLS symbols | artifact | PASS | host bindings verified for 3 symbols |
| ABI 0.5.0 real TLS provider contract and recorded limits | source | PASS | 4/4 required tokens in spec/abi/themis-abi-arm64.md |
| local certificate fixtures for the loopback provider | source | PASS | 5/5 files contain the expected evidence |
| cargo: host-runtime network_closure TLS tests | test | PASS | 14 passed, 0 failed, 0 ignored; required tests 8/8 present |
| cargo: host-runtime network TLS policy and timeout test | test | PASS | 16 passed, 0 failed, 0 ignored; required tests 1/1 present |
| stdlib fixtures: real TLS handshake, untrusted chain, opt-in disable | artifact | PASS | 4/4 fixtures pass in tracked tests/stdlib/RESULTS.json |

Residual limits:

- TLS 1.2 is fixed for both sides; no TLS 1.3, ALPN or session-resumption parameter is exposed.
- Verification uses the supplied anchors only; a chain that needs a system root is rejected with STD-E-NET-07.
- The provider is compiled for macOS Apple Silicon arm64 only; other targets return -8.
- The server identity accepts RSA (PKCS#1/PKCS#8) and P-256 EC (SEC1/PKCS#8) PEM keys.

## PV-2 - Byte constructor, SHA-1/base64 and codec encode

Claim: The TIR 0.0.9 byte_text constructor (carried unchanged in the additive TIR 0.0.10 schema), SHA-1 and base64 in pure Themis source, and the codec encode side exist and are exercised.

| Check | Kind | Result | Detail |
|---|---|---|---|
| TIR 0.0.10 additive byte constructor byte_text in the schema | source | PASS | 7/7 required tokens in spec/tir/themis-tir-schema.md |
| type checker predeclares byte_text returning option<text> | source | PASS | 5/5 required tokens in compiler/crates/typeck/src/builtins.rs |
| tir-lower lowers byte_text and the Bytes conversions | source | PASS | 4/4 required tokens in compiler/crates/tir-lower/src/lower.rs |
| TIR validator accepts byte_text | source | PASS | 2/2 required tokens in compiler/crates/tir/src/validate.rs |
| LLVM backend lowers byte_text and the Bytes primitives | source | PASS | 6/6 required tokens in compiler/crates/llvm/src/emit.rs |
| cargo: typeck byte_text region tests | test | PASS | 2 passed, 0 failed, 0 ignored; required tests 2/2 present |
| cargo: TIR byte_text validation test | test | PASS | 1 passed, 0 failed, 0 ignored; required tests 1/1 present |
| cargo: TIR WP-27 instruction test | test | PASS | 1 passed, 0 failed, 0 ignored; required tests 1/1 present |
| cargo: LLVM byte_text runtime primitive test | test | PASS | 1 passed, 0 failed, 0 ignored; required tests 1/1 present |
| cargo: LLVM Bytes primitive tests | test | PASS | 5 passed, 0 failed, 0 ignored; required tests 2/2 present |
| type fixture uses byte_text and the Bytes conversions | source | PASS | 4/4 files contain the expected evidence |
| SHA-1 and base64 implemented in pure Themis source | source | PASS | 8/8 required tokens in std/proto/websocket.themis |
| WebSocket SHA-1/base64 fixture holds the RFC 6455 and RFC 3174 vectors | source | PASS | 8/8 files contain the expected evidence |
| codec encode side over byte_text/bytes_from_text/bytes_concat | source | PASS | 8/8 required tokens in std/proto/codec.themis |
| codec encode fixture exercises the encode functions and bounds | source | PASS | 8/8 files contain the expected evidence |
| stdlib fixtures: SHA-1/base64, WebSocket frames and codec encode | artifact | PASS | 5/5 fixtures pass in tracked tests/stdlib/RESULTS.json |
| recorded DB-1.0 boundary for byte_text | source | PASS | 1/1 required tokens in tests/native/RESULTS.md |

Residual limits:

- byte_text is outside the declared DB-1.0 three-path (reference/VM/native) agreement subset; it has LLVM primitive tests, TIR/typeck tests, and executes in the natively built stdlib fixtures.
- SHA-1 is bounded to 119-byte inputs (at most two 64-byte blocks) and the WebSocket decoder accepts payloads up to 256 bytes; the 64-bit length form is STD-E-PRO-03.

## PV-3 - Host read-back bytes (host-buffer convention)

Claim: Receive, file-read, directory-name and DNS address bytes are observable in module code through the ABI 0.5.0 host-buffer handles and the three portable accessors.

| Check | Kind | Result | Detail |
|---|---|---|---|
| ABI 0.5.0 host-buffer convention and producers | source | PASS | 10/10 required tokens in spec/abi/themis-abi-arm64.md |
| host runtime host-buffer table and accessors | source | PASS | 10/10 required tokens in compiler/crates/host-runtime/src/lib.rs |
| host buffer producers are count-bounded and return handles | source | PASS | 10/10 required tokens in compiler/crates/host-runtime/src/lib.rs |
| host buffer producers allocate a host buffer from the explicit heap | source | PASS | 3/3 required tokens in compiler/crates/host-runtime/src/macos.rs |
| host bindings map the host-buffer symbols | artifact | PASS | host bindings verified for 8 symbols |
| stdlib socket and TLS modules read host buffers | source | PASS | 5/5 required tokens in std/net/socket.themis |
| stdlib TLS module reads host buffers | source | PASS | 5/5 required tokens in std/net/tls.themis |
| stdlib file module reads host buffers | source | PASS | 5/5 required tokens in std/fs/file.themis |
| stdlib directory module reads host buffers | source | PASS | 4/4 required tokens in std/fs/dir.themis |
| stdlib DNS module reads host buffers | source | PASS | 2/2 required tokens in std/net/dns.themis |
| cargo: host-runtime host-buffer lifecycle tests | test | PASS | 14 passed, 0 failed, 0 ignored; required tests 6/6 present |
| stdlib fixtures: receive, file, directory, DNS and protocol read-back bytes | artifact | PASS | 7/7 fixtures pass in tracked tests/stdlib/RESULTS.json |
| recorded host-buffer limits | source | PASS | 2/2 required tokens in spec/abi/themis-abi-arm64.md |

Residual limits:

- The convention copies the whole value only; a target buffer smaller than the host buffer returns the full length and copies nothing (no partial copy).
- Host-buffer handles are table handles below 2^32 and are released explicitly or at _themis_rt_fini.
- UDP datagram bytes are observable but the sender address is not.

## PV-4 - Bounded worker-pool task runtime, helping joiner and deadlines

Claim: themis_rt_task_spawn submits the child body to the bounded worker-pool scheduler; the body executes on a pool worker or a helping joiner that executes queued work while waiting (work stealing, target-first join helping), not inline; task_join waits and propagates failure; the task_set_deadline setter and checkpoint expose deadline expiry to std.sync.task.

| Check | Kind | Result | Detail |
|---|---|---|---|
| task_spawn submits the child to the bounded worker pool or a helping joiner | source | PASS | 12/12 required tokens in compiler/crates/host-runtime/src/lib.rs |
| scheduler implements the bounded worker pool, work stealing and target-first join helping | source | PASS | 9/9 required tokens in compiler/crates/host-runtime/src/scheduler.rs |
| task runtime docs state pool worker or helping joiner | source | PASS | 4/4 files contain the expected evidence |
| task C ABI wrappers | source | PASS | 5/5 required tokens in compiler/crates/host-runtime/src/lib.rs |
| ABI task thread, join and deadline contract | source | PASS | 7/7 required tokens in spec/abi/themis-abi-arm64.md |
| host bindings map the task runtime symbols | artifact | PASS | host bindings verified for 5 symbols |
| stdlib task module registers the deadline with the host setter | source | PASS | 10/10 required tokens in std/sync/task.themis |
| cargo: host-runtime task pool, thread and deadline tests | test | PASS | 53 passed, 0 failed, 0 ignored; required tests 10/10 present |
| stdlib fixtures: task scope lifecycle, deadline expiry and child failure | artifact | PASS | 4/4 fixtures pass in tracked tests/stdlib/RESULTS.json |
| recorded cooperative-cancellation limit | source | PASS | 2/2 required tokens in std/sync/task.themis |

Residual limits:

- The structured task runtime uses a bounded worker pool with work stealing and join helping; automatic parallelization is not implemented, and the post-V1 detached-task runtime remains real-OS-thread-per-task.
- Cancellation and deadline expiry are cooperative: the host checks them at task_checkpoint and host-operation checkpoints and does not preempt a running child.
- The deadline is an absolute monotonic nanosecond instant set on a positive task scope; it replaces any earlier deadline.
- Child panic is reported at join as status -2; a failing child does not cancel siblings.

## PV-5 - Capability class query

Claim: themis_rt_capability_class returns the closed class tag of a live capability handle (-1 for unknown, released or non-capability handles) and std.agent.policy/std.agent.tool observe it to refuse a policy class mismatch.

| Check | Kind | Result | Detail |
|---|---|---|---|
| host runtime capability_class closed class tags | source | PASS | 9/9 required tokens in compiler/crates/host-runtime/src/lib.rs |
| capability_class C ABI wrapper | source | PASS | 1/1 required tokens in compiler/crates/host-runtime/src/lib.rs |
| ABI capability-class query contract | source | PASS | 5/5 required tokens in spec/abi/themis-abi-arm64.md |
| host bindings map capability_class in the Agent SDK modules | artifact | PASS | host bindings verified for 1 symbols |
| std.agent.policy compares the observed class tag with the policy class | source | PASS | 5/5 required tokens in std/agent/policy.themis |
| std.agent.tool compares the observed class tag with the tool policy class | source | PASS | 4/4 required tokens in std/agent/tool.themis |
| cargo: host-runtime capability class, check and revoke tests | test | PASS | 53 passed, 0 failed, 0 ignored; required tests 3/3 present |
| stdlib fixtures: class mismatch refused and policy class checks | artifact | PASS | 5/5 fixtures pass in tracked tests/stdlib/RESULTS.json |
| recorded class-tag closed set and dead-handle result | source | PASS | 3/3 required tokens in std/agent/policy.themis |

Residual limits:

- The class tag is observed only for a live handle at runtime; the query returns -1 after capability_revoke.
- The source-level binding exists in std.agent.policy and std.agent.tool; other modules do not bind the query.
- Closed class tags: 0 generic default, 1 filesystem, 2 network, 3 process_control, 4 ffi, 5 device.

## PV-6 - capability_derive lowering

Claim: A source attenuate expression lowers to TIR capability_derive (parent, capability, rights) and then to the ABI call themis_rt_capability_derive(parent, rights_mask); widening and non-attenuable classes are refused statically and at runtime.

| Check | Kind | Result | Detail |
|---|---|---|---|
| type checker handles attenuate and static right refusal | source | PASS | 4/4 required tokens in compiler/crates/typeck/src/capability.rs |
| type checker rejects attenuate on a non-capability parent | source | PASS | 2/2 required tokens in compiler/crates/typeck/src/expr.rs |
| stdlib attenuation tests cover widening and non-attenuable classes | source | PASS | 4/4 required tokens in compiler/crates/typeck/src/tests_b7.rs |
| cargo: typeck attenuation tests | test | PASS | 6 passed, 0 failed, 0 ignored; required tests 6/6 present |
| cargo: typeck static requires-right refusal tests | test | PASS | 2 passed, 0 failed, 0 ignored; required tests 2/2 present |
| tir-lower emits capability_derive from attenuate | source | PASS | 6/6 required tokens in compiler/crates/tir-lower/src/lower.rs |
| tir-lower round-trip test asserts capability_derive | source | PASS | 2/2 required tokens in compiler/crates/tir-lower/src/tests.rs |
| cargo: tir-lower attenuate to capability_derive test | test | PASS | 1 passed, 0 failed, 0 ignored; required tests 1/1 present |
| TIR schema capability_derive/capability_revoke rows | source | PASS | 4/4 required tokens in spec/tir/themis-tir-schema.md |
| TIR validator checks capability_derive and capability_revoke | source | PASS | 4/4 required tokens in compiler/crates/tir/src/validate.rs |
| TIR-42 fixture exercises grant, derive and revoke on the V1 0.0.9 emission tuple | artifact | PASS | V1 emission tuple canonical=0.0.9 kinds=capability_derive,capability_grant,capability_revoke derive_rights=call,read |
| TIR suite records 61 of 61 fixtures on the 0.0.10 additive schema | source | PASS | 5/5 required tokens in tests/tir/RESULTS.md |
| LLVM backend emits themis_rt_capability_derive | source | PASS | 8/8 required tokens in compiler/crates/llvm/src/emit.rs |
| LLVM backend emits themis_rt_capability_revoke | source | PASS | 4/4 required tokens in compiler/crates/llvm/src/emit.rs |
| LLVM build test asserts derive and automatic plus injected revoke behavior | source | PASS | 7/7 required tokens in compiler/crates/llvm/src/build_tests.rs |
| cargo: LLVM capability_derive lowering and runtime test | test | PASS | 1 passed, 0 failed, 0 ignored; required tests 1/1 present |
| host runtime capability_derive narrows rights and refuses widening | source | PASS | 4/4 required tokens in compiler/crates/host-runtime/src/lib.rs |
| cargo: host-runtime capability_derive runtime test | test | PASS | 53 passed, 0 failed, 0 ignored; required tests 1/1 present |
| stdlib fixtures: attenuated rights allowed and denied | artifact | PASS | 6/6 fixtures pass in tracked tests/stdlib/RESULTS.json |
| cargo: tir-lower automatic capability_revoke and composite ownership tests | test | PASS | 8 passed, 0 failed, 0 ignored; required tests 8/8 present |
| tir-lower emits conservative lexical capability_revoke and composite ownership tracking | source | PASS | 7/7 required tokens in compiler/crates/tir-lower/src/lower.rs |

Residual limits:

- Automatic lexical capability_revoke is emitted only for straight-line non-composite attenuate-derived handles at function, region, task or scope exit after pending joins. Handles returned or forwarded through calls, capability-typed call results, handles derived in if/match branches, handles embedded in or extracted through composites, and provisioned root grants are left live and are not auto-revoked.
- The parent handle stays live at the host after derivation; the source linear rule consumes the parent binding.
- There is no source revoke operator. Capability-typed call results and composite-carried handles have no caller-side automatic revocation; their lifetime is program scope unless a new handle is derived from them.

## PV-7 - Process-isolated native executable bridge

Claim: themis-runtime executes native machine code only by spawning a themis-build executable as a child process and mapping its exit status; the crate is #![forbid(unsafe_code)], std-only and contains no dlopen/dlsym/FFI in-process loader.

| Check | Kind | Result | Detail |
|---|---|---|---|
| themis-runtime has no in-process unsafe, dlopen or FFI | absence | PASS | 5 Rust source files scanned after comment removal; forbidden hits: none |
| themis-runtime forbids unsafe code at the crate root | source | PASS | 1/1 required tokens in compiler/crates/runtime/src/lib.rs |
| themis-runtime dependencies are std-only and local | source | PASS | dependencies: themis-bytecode, themis-vm; external registry dependencies: none |
| themis-runtime has no build script | absence | PASS | compiler/crates/runtime/build.rs absent |
| evolution runs Executable-backed symbols as child processes and maps exit status | source | PASS | 8/8 required tokens in compiler/crates/runtime/src/evolution.rs |
| runtime specification records the DECIDED process-isolated boundary | source | PASS | 5/5 required tokens in spec/runtime/themis-runtime-evolution.md |
| runtime-evolution README states the isolation boundary | source | PASS | 3/3 required tokens in tests/runtime-evolution/README.md |
| README declares the process-isolated native executable bridge | source | PASS | 2/2 required tokens in README.md |
| themis-build binary available for the native bridge tests | test | PASS | themis-build present at compiler/target/debug/themis-build, compiler/target/release/themis-build |
| cargo: runtime native executable bridge integration test | test | PASS | 2 passed, 0 failed, 0 ignored; required tests 2/2 present |
| cargo: runtime stage_f native path tests | test | PASS | 51 passed, 0 failed, 0 ignored; required tests 4/4 present |
| runtime-evolution C58 native bridge case | artifact | PASS | C58 passed=True; 17 checks; required checks 5/5 present |
| runtime-evolution C58 case exercises LLVM-built executables | source | PASS | 4/4 required tokens in tests/runtime-evolution/run_runtime_evolution_suite.py |
| recorded bridge limits (nullary i64 entry points, no in-process loading) | source | PASS | 3/3 required tokens in spec/runtime/themis-runtime-evolution.md |

Residual limits:

- The executable entry point is nullary themis_main () -> i64 only; multi-export units, argument-passing entry points and in-process symbol binding are not supported.
- The OS truncates the exit status to 0..=255 on Unix and the bridge exposes it verbatim; a spawn failure or signal termination is REVO-ERR-VM.
- L4 bytecode continues to execute on the verified VM; lifting the machine-code boundary needs a safe host-owned loader API or a launcher protocol.
- themis-runtime has no unsafe code and no dlopen/dlsym/libloading; this is a DECIDED limitation of THEMIS-REVEVO-001 section 9.3 item 8.

## Cargo test runs

| Command (working directory `compiler`) | Exit | Passed | Failed | Ignored | Tests recorded |
|---|---:|---:|---:|---:|---:|
| `cargo test -p themis-host-runtime --test host_runtime -- --test-threads=1` | 0 | 53 | 0 | 0 | 53 |
| `cargo test -p themis-host-runtime --test network -- --test-threads=1` | 0 | 16 | 0 | 0 | 16 |
| `cargo test -p themis-host-runtime --test network_closure -- --test-threads=1` | 0 | 14 | 0 | 0 | 14 |
| `cargo test -p themis-llvm prim_tir_byte_text_some_and_none` | 0 | 1 | 0 | 0 | 1 |
| `cargo test -p themis-llvm prim_tir_bytes` | 0 | 5 | 0 | 0 | 5 |
| `cargo test -p themis-llvm test_capability_derive_and_revoke_lowering_and_runtime` | 0 | 1 | 0 | 0 | 1 |
| `cargo test -p themis-runtime --test native_exec -- --nocapture` | 0 | 2 | 0 | 0 | 2 |
| `cargo test -p themis-runtime --test stage_f -- --test-threads=1` | 0 | 51 | 0 | 0 | 51 |
| `cargo test -p themis-tir byte_text` | 0 | 1 | 0 | 0 | 1 |
| `cargo test -p themis-tir positive_wp27_instructions_validate_and_roundtrip` | 0 | 1 | 0 | 0 | 1 |
| `cargo test -p themis-tir-lower --lib -- revoked` | 0 | 8 | 0 | 0 | 8 |
| `cargo test -p themis-tir-lower capability_class_grant_audit_and_attenuate_round_trip` | 0 | 1 | 0 | 0 | 1 |
| `cargo test -p themis-typeck attenuat` | 0 | 6 | 0 | 0 | 6 |
| `cargo test -p themis-typeck byte_text` | 0 | 2 | 0 | 0 | 2 |
| `cargo test -p themis-typeck requires_static_right_check` | 0 | 2 | 0 | 0 | 2 |

## Conformance suite re-runs

Not re-run in this invocation. Use `--with-suites` to re-run `tests/stdlib/run_stdlib_suite.py --json` and `tests/runtime-evolution/run_runtime_evolution_suite.py`.

## Gaps

No failed check was recorded in this run.

## Recorded residual limits

- TLS 1.2 is fixed for both sides; no TLS 1.3, ALPN or session-resumption parameter is exposed. (PV-1)
- Verification uses the supplied anchors only; a chain that needs a system root is rejected with STD-E-NET-07. (PV-1)
- The provider is compiled for macOS Apple Silicon arm64 only; other targets return -8. (PV-1)
- The server identity accepts RSA (PKCS#1/PKCS#8) and P-256 EC (SEC1/PKCS#8) PEM keys. (PV-1)
- byte_text is outside the declared DB-1.0 three-path (reference/VM/native) agreement subset; it has LLVM primitive tests, TIR/typeck tests, and executes in the natively built stdlib fixtures. (PV-2)
- SHA-1 is bounded to 119-byte inputs (at most two 64-byte blocks) and the WebSocket decoder accepts payloads up to 256 bytes; the 64-bit length form is STD-E-PRO-03. (PV-2)
- The convention copies the whole value only; a target buffer smaller than the host buffer returns the full length and copies nothing (no partial copy). (PV-3)
- Host-buffer handles are table handles below 2^32 and are released explicitly or at _themis_rt_fini. (PV-3)
- UDP datagram bytes are observable but the sender address is not. (PV-3)
- The structured task runtime uses a bounded worker pool with work stealing and join helping; automatic parallelization is not implemented, and the post-V1 detached-task runtime remains real-OS-thread-per-task. (PV-4)
- Cancellation and deadline expiry are cooperative: the host checks them at task_checkpoint and host-operation checkpoints and does not preempt a running child. (PV-4)
- The deadline is an absolute monotonic nanosecond instant set on a positive task scope; it replaces any earlier deadline. (PV-4)
- Child panic is reported at join as status -2; a failing child does not cancel siblings. (PV-4)
- The class tag is observed only for a live handle at runtime; the query returns -1 after capability_revoke. (PV-5)
- The source-level binding exists in std.agent.policy and std.agent.tool; other modules do not bind the query. (PV-5)
- Closed class tags: 0 generic default, 1 filesystem, 2 network, 3 process_control, 4 ffi, 5 device. (PV-5)
- Automatic lexical capability_revoke is emitted only for straight-line non-composite attenuate-derived handles at function, region, task or scope exit after pending joins. Handles returned or forwarded through calls, capability-typed call results, handles derived in if/match branches, handles embedded in or extracted through composites, and provisioned root grants are left live and are not auto-revoked. (PV-6)
- The parent handle stays live at the host after derivation; the source linear rule consumes the parent binding. (PV-6)
- There is no source revoke operator. Capability-typed call results and composite-carried handles have no caller-side automatic revocation; their lifetime is program scope unless a new handle is derived from them. (PV-6)
- The executable entry point is nullary themis_main () -> i64 only; multi-export units, argument-passing entry points and in-process symbol binding are not supported. (PV-7)
- The OS truncates the exit status to 0..=255 on Unix and the bridge exposes it verbatim; a spawn failure or signal termination is REVO-ERR-VM. (PV-7)
- L4 bytecode continues to execute on the verified VM; lifting the machine-code boundary needs a safe host-owned loader API or a launcher protocol. (PV-7)
- themis-runtime has no unsafe code and no dlopen/dlsym/libloading; this is a DECIDED limitation of THEMIS-REVEVO-001 section 9.3 item 8. (PV-7)

This record is test evidence at the measured revision, not proof of universal correctness. The declared limits above, including the conservative automatic capability revocation boundary, are not closed by this audit.
