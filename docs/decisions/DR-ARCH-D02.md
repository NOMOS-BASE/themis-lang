# DR-ARCH-D02 — Themis VM bytecode: typed stack-based bytecode validated at load time, versioned container with generation identity, shared VM as candidate sandbox and differential oracle

```text
Record ID: DR-ARCH-D02
Decision ID: D-02
Owning specification: THEMIS-ARCH-LANG-001 §8.2, §8.3, §23.1
Status: DECIDED
Gate: GATE-C
Date: 2026-12-29
Approver: maintainer
Revisit condition: Reopen if the bounded decoder fuzz budget cannot bound decoder crashes or hangs, if the load-time validator cannot encode the ownership and capability facts re-derived by the independent verifier, if the VM and the reference evaluator disagree on the corpus, if instruction count, dispatch cost or byte size make the stack prototype unfit for the Slice 2 candidate sandbox, or if the generation identity carried by bytecode is insufficient for the safe-reclamation rule of DR-ARCH-D13.
```

## Decision

Status change: OPEN -> DECIDED.

- Themis VM bytecode is a **typed bytecode with structured control flow**, validated at load time, with deterministic semantics, and specified in a normative companion artifact owned independently of the native backend. The bytecode format is not shaped by the native backend: the VM and the native ARM64 backend both consume canonical TIR ([THEMIS-ARCH-LANG-001 §7.1](../../spec/architecture/themis-architecture-spec.md)).
- **Typed stack-based instruction set in V1.** The V1 instruction set is typed and stack-based and follows the WebAssembly validation model: operands and results carry types, local and operand indices are typed, and validation runs over the structured control-flow stack with declaration-before-use typing. Register allocation stays internal to the VM and is not visible in the format. Unstructured jumps and jumps into the middle of a block are not part of the format.
- **Validated at load time.** Decoding and validation run before any instruction executes. A container that fails decoding or validation is rejected with a stable error code. The decoder and the validator belong to the trusted computing base ([THEMIS-ASSURANCE-SPEC-001 §11](../../spec/assurance/themis-assurance-spec.md)) and are listed in the TCB manifest.
- **Versioned container sections/chunks.** A container carries a format version and a schema version and is divided into length-delimited sections/chunks. Unknown required sections are rejected, duplicate required sections are rejected, and malformed lengths are rejected. Debug chunks (source spans, names and mapping to TIR) are optional and strippable; stripping a debug chunk does not change the validation outcome or the execution semantics.
- **Generation identity in the bytecode.** Every bytecode module carries the generation identity of the module generation it was produced from (record [DR-ARCH-D13](DR-ARCH-D13.md)). The reachability registry uses that identity to decide code reclamation; loading a third generation while an older generation is still reachable fails closed, and a generation check precedes entry into a loaded module.
- **Dual role: candidate sandbox and differential oracle.** The VM is reused to execute agent-generated and untrusted candidate code inside the sandbox and to cross-check the reference evaluator. The same corpus runs in the VM and in the reference evaluator; any disagreement is a release-blocking failure. Running in the VM never weakens a language safety guarantee.
- **Obligation facts are not silently dropped.** The closed V1 set of obligations the load-time validator re-derives from the bytecode is the fragment fixed by record [DR-ASR-D03](DR-ASR-D03.md) and [THEMIS-ASSURANCE-SPEC-001 §5.2](../../spec/assurance/themis-assurance-spec.md). Analysis that is partial or outside that fragment is recorded with a coverage marker and reported as `unknown` or `unsupported`, never as absent.

The owning specification §8.2, §8.3, §5.5 and §23.1, the Index §3 row D-02, the open decisions plan row D-02 and the registry table in [docs/decisions/README.md](README.md) are updated in the same change record.

## Alternatives

- **A1 — Trusted loader without load-time validation.** Trade-off: the smallest and fastest loader, but a malformed or ill-typed module can corrupt the VM state and the decoder becomes the only boundary; a hostile container exploits the loader itself. Rejected; the decoder and a load-time validator are TCB members and every module is validated before execution.
- **A2 — Unstructured jumps in the bytecode.** Trade-off: closer to machine code and simpler emission from native-oriented IR, but any jump into the middle of a block defeats structured typing, makes the validation algorithm undecidable in one pass, and requires a label-and-stack check that is harder to specify and fuzz. Rejected; control flow is structured only.
- **A3 — Register-based SSA-style bytecode in V1 (Cranelift-like).** Trade-off: fewer instructions and lower dispatch cost, but an SSA form with block parameters must be specified, validated and kept stable in a public format from day one, and register allocation leaks into the format. Rejected for V1; the stack-based set is the starting point and register assignment stays internal to the VM. The stack-versus-register measurement stays in the test corpus as a comparison arm.
- **A4 — Bytecode shaped by the native backend.** Trade-off: one lowering path instead of two, but the format would inherit LLVM IR details, could not be specified independently, and would change whenever the native backend changes. Rejected; the bytecode specification is owned independently of the native backend and both consume canonical TIR.
- **A5 — No VM in V1; the reference evaluator only.** Trade-off: one engine to build, but there is no sandbox for agent-generated candidates and no differential oracle independent of the evaluator, and hot-load/hot-reload need a loadable code unit. Rejected; the VM exists in V1 with both roles.
- **A6 — Flat opcode stream with no versioned sections/chunks.** Trade-off: a simpler writer and reader, but debug information cannot be stripped without rewriting offsets and the format cannot evolve by section. Rejected; the container is divided into versioned sections/chunks with optional strippable debug chunks.
- **A7 — Lazy validation on first execution.** Trade-off: a module that is never executed is never validated and load looks cheap, but an invalid path fails after side effects have started and the failure mode is a runtime crash instead of a load-time rejection. Rejected; validation is at load time.

## Test corpus

- Decoder fuzz fixtures with a bounded decoder fuzz budget: truncated containers, malformed section lengths, unknown section tags, unknown required sections, duplicate required sections, invalid type and instruction opcodes, bad local and operand indices, invalid control-flow nesting, invalid debug chunks.
- Negative validator fixtures: operand type mismatch, jump into the middle of a block, unstructured jump opcode, missing terminator, missing required section, and a bad generation identity.
- Positive corpus programs: arithmetic, branches, structured loops, calls, pattern matches, regions, effect sets and capability markers; each program runs in the VM and in the reference evaluator and the results are compared.
- Debug-chunk fixture: the same module with and without the debug chunk validates and executes identically.
- Measurement fixture for the stack-versus-register comparison: instruction count, dispatch cost and byte size on the corpus programs.
- Ownership and capability fact-encoding fixtures: the four coverage cells absent / partial / unsupported / unknown, with partial never reported as absent.
- Two-generation fixture: current and old generations with generation identity; a third load while the old generation is reachable fails closed.
- Conformance test IDs: `VM-DEC-01` (decode a valid container), `VM-DEC-02` (reject a malformed container with a stable code), `VM-VAL-01` (typed structural validation), `VM-VAL-02` (structured control-flow rejection), `VM-SEC-01` (versioned sections, unknown required section rejected), `VM-DBG-01` (debug chunk strip equivalence), `VM-GEN-01` (generation identity and third-generation fail-closed), `VM-DIFF-01` (VM versus reference evaluator cross-check), `VM-FUZZ-01` (bounded decoder fuzz budget), `VM-OBJ-01` (ownership and capability facts encoding and coverage markers).
- Commands: `python3 scripts/check-docs.py` and `python3 scripts/check-docs.py --self-test` for the documentation surface; the VM suites run from the repository root once the VM exists.

## Agent task benchmark

`not_applicable`.

Reason: D-02 fixes an internal compiler and VM format that is not observable in source syntax; its effect on agents is indirect, as recorded in the not_applicable group for internal compiler, IR and package formats in the decision recommendation matrix §3.2. No source-facing agent task benchmark exists. The evidence used instead is the E9 decoder fuzz plus VM-versus-reference-evaluator cross-check, E11 pass preservation with the differential oracle, the stack-versus-register prototype measurement, the ownership and capability fact-encoding fixtures, and the indirect effect tracked by the E18 obligation pilot through the verifier result (D-03).

## Implementation cost

- Parser: none directly; no source syntax changes.
- Compiler: a bytecode emitter from canonical TIR for the typed stack-based set (one lowering path independent of the native backend), container writer with sections/chunks and generation identity, and the strippable debug chunk writer.
- Verifier: shares the obligation facts and coverage markers with the VM validator; the decoder and the validator are TCB members; the reference evaluator is the oracle for VM results.
- Runtime: VM interpreter over the typed stack set, section/chunk reader, generation identity check before entry, debug chunk stripper, reachability interaction for reclamation and the sandbox harness.
- Estimated cost is measured by E9: instruction count, dispatch cost and byte size on the corpus programs and the bounded decoder fuzz budget; the measurement is recorded on the stack prototype before the format is frozen.

## Correctness and safety analysis

Test observation plus a static analysis of the format, stated with scope and assumptions. This is not a proof.

- Scope: the VM bytecode format, load-time validation, versioned container sections, debug chunk stripping, generation identity and the VM dual role as sandbox and differential oracle. Language semantics remain owned by [THEMIS-LANG-LDS-001 §16](../../spec/language/themis-language-design-spec.md).
- Observation: validation at load time rejects an ill-typed or structurally invalid module before any instruction executes; structured control flow keeps the typing algorithm one-pass and fuzzable; stripping a debug chunk leaves validation and semantics unchanged; a generation check precedes entry and a third generation fails closed while an older one is reachable; the VM and the reference evaluator agree on the corpus or the disagreement blocks the release.
- Static analysis: a stack-based instruction set with structured control flow admits a declaration-before-use validation algorithm of the WebAssembly kind; the container sections and the generation identity are checked before execution, so unvalidated bytes are never interpreted.
- Assumptions: the reference evaluator is an independent implementation of the same TIR semantics; the bounded decoder fuzz budget covers the decoder surface; the host and OS boundary is assumed as recorded in [THEMIS-ASSURANCE-SPEC-001 §12](../../spec/assurance/themis-assurance-spec.md); generation identity is the one fixed by DR-ARCH-D13.
- Failure modes controlled: an invalid module executes and corrupts state; an unstructured jump bypasses typing; debug information changes the execution or validation result; a stale generation is executed after reclamation; the VM and the native path diverge without being detected; a partial obligation is reported as absent.
- Evidence kinds: test observation and static analysis.

## Evidence link

- [WebAssembly 3.0 Core Specification — Validation](https://webassembly.github.io/spec/core/valid/index.html) and [Introduction](https://webassembly.github.io/spec/core/intro/introduction.html) — typed stack validation, structured control flow and load-time validation model.
- [Java Virtual Machine Specification, Java SE 21 §4](https://docs.oracle.com/javase/specs/jvms/se21/html/jvms-4.html) — class file container and verification on load.
- [Erlang/OTP stdlib — beam_lib](https://www.erlang.org/doc/apps/stdlib/beam_lib.html) and [Compilation and Code Loading](https://www.erlang.org/doc/system/code_loading.html) — chunked format with strippable debug chunks and the current/old generation model.
- [Cranelift IR Reference](https://raw.githubusercontent.com/bytecodealliance/wasmtime/main/cranelift/docs/ir.md) — the register-based SSA alternative kept as a comparison arm.
- Decision records [DR-ARCH-D13](DR-ARCH-D13.md) (generation identity and safe reclamation) and [DR-ASR-D03](DR-ASR-D03.md) (obligation split), the [open decisions plan](../plan/open-decisions.md) §3 and the [decision record registry](README.md).

## Blocked acceptance criteria

None of the acceptance criteria of [THEMIS-LANG-LDS-001 §20](../../spec/language/themis-language-design-spec.md) or [THEMIS-ARCH-LANG-001 §20](../../spec/architecture/themis-architecture-spec.md) is blocked by D-02. The decision unblocks the Stage C native-compiler work package, the Slice 2 candidate sandbox, and the acceptance criteria AC-07, AC-09 and AC-10 (VM and reference-evaluator comparison for AC-07 and AC-09, independent structural and obligation rejection for AC-10). The E9 measurement and the VM suites remain to be run before the corresponding suites are conformant.

## Owner approval

Approved by the approver role `maintainer`. The approver is not the author of this record. The project owner keeps the override and still decides any change to a DECIDED value.
