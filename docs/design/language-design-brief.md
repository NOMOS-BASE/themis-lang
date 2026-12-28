# Themis Lang Language Design Brief

**Status:** Draft — 0.0.1; design input, does not change decisions
**Version:** 0.0.1
**Date:** 29 December 2026
**Document ID:** THEMIS-LANG-LDB-001 (non-normative design input)
**Companion specifications:** [THEMIS-LANG-LDS-001](../../spec/language/themis-language-design-spec.md), [THEMIS-INDEX-001](../../spec/documentation-index.md)

This brief synthesizes published evidence for the open design decisions of Themis Lang. It is design input only. The authoritative decision register remains [THEMIS-INDEX-001 §3] and, for language-domain rows, [THEMIS-LANG-LDS-001 §18]. Where this brief and a specification disagree, the specification wins.

## 1. Purpose and scope

This brief answers one question for each open or measured item in the language design specification: what does the published evidence support, how strong is that support, and which experiment or measurement is still required before a decision record can be written.

In scope:

- Agent-native source, syntax and tokenization (source grammar, punctuation allowlist, identifiers, text escapes).
- Type system, inference, traits and generics limits.
- Memory ownership, borrowing, lifetimes, regions and the verified concurrency subset.
- Error model, propagation, conversion and panic semantics.
- Effects and capability-based authority.
- Compiler, verifier and diagnostics interfaces at the decision-register level.

Out of scope:

- Changing any DECIDED row of [THEMIS-LANG-LDS-001 §18] or any row of [THEMIS-INDEX-001 §3].
- Setting numeric thresholds. Thresholds are experiment outputs; this brief states which metrics and arms the experiments must include.
- Runtime, package, assurance-profile and translation decisions that are owned by other documents.

Traceability codes in this brief use the prefix `LDB` (`LDB-01` onward for recommendations, `LDB-Q-01` onward for open items). The codes are stable references for future decision records; they are not decision IDs. Decision IDs use the register forms `L-xx`, `O-xx` and `D-xx`.

## 2. What the evidence says

- **Agent-native source and syntax.** A constrained, keyword-oriented DSL with one canonical form per operation reported 99.9% parse success and 95.8% accuracy with zero prior exposure, against 60% for Python on multi-step pipeline tasks; explicit language keywords were also the most effective mitigation for unintended language output. Surface syntax changes token cost by a measured 10.4% to 13.5% while keeping the abstract syntax tree identical. Evidence: https://arxiv.org/abs/2512.23214, https://arxiv.org/abs/2404.16333, https://arxiv.org/abs/2503.13620.
- **Grammar-constrained generation is not enough on its own.** CFG-constrained decoding removed 96.07% of syntax errors in Python and Go, yet across 18 DSLs and 7 models the mean syntax pass rate was 31.37% against a mean semantic pass rate of 11.64%. The grammar must be a machine-readable artifact, and the generation stack stays layered: grammar, then types, then verification. Evidence: https://arxiv.org/abs/2403.01632, https://arxiv.org/abs/2611.05168, https://arxiv.org/abs/2504.09246.
- **Repair quality depends on feedback quality, not iteration count.** Compiler-feedback-only repair averaged a 49.2% Repair@1 rate against 63.6% for mixed feedback; replacing model self-feedback with expert programmer feedback raised the pass rate from 33.3% to 52.6%. Structured diagnostics with stable codes, expected/actual values and machine-readable remediation are the largest measured lever for agent repair. Evidence: https://arxiv.org/abs/2504.06939, https://arxiv.org/abs/2306.09896, https://arxiv.org/abs/2405.15793.
- **Memory model.** Ownership plus borrowing is the only no-GC design with a machine-checked soundness proof, and that proof is only as strong as the contracts of the `unsafe` libraries underneath it. Rust's own reference states that the exact aliasing rules for low-level code are not determined, while Stacked Borrows and Tree Borrows each provide a mechanized model; a 2025 study found undefined behavior in 37 of 957 Rust libraries that call foreign functions. Linear types reject resource leaks, double free and use-after-close statically; region systems (Tofte-Talpin inference, Cyclone annotated regions) show that escape checks and lexical arena blocks are implementable without a garbage collector. Evidence: https://plv.mpi-sws.org/rustbelt/popl18/paper.pdf, https://plv.mpi-sws.org/rustbelt/stacked-borrows/paper.pdf, https://research.ralfj.de/papers/2025-pldi-tree-borrows.pdf, https://doc.rust-lang.org/reference/behavior-considered-undefined.html, https://arxiv.org/abs/2404.11671, https://www.usenix.org/conference/2002-usenix-annual-technical-conference/cyclone-safe-dialect-c.
- **Error model.** Cross-language consensus is a two-tier model: expected failures are typed values (`Result`, `Option`, error unions) and unrecoverable faults abort. Swift added typed throws because type-erased throws lost error information; Java checked exceptions show that a visible failure path does not guarantee correct handling, and open-source tests cover exception paths weakly. Rust's `?` ergonomics cost an implicit `From` conversion at the use site, which is the point of tension with the specification requirement for an explicit or declared deterministic conversion rule. Evidence: https://github.com/swiftlang/swift-evolution/blob/main/proposals/0413-typed-throws.md, https://doc.rust-lang.org/reference/expressions/operator-expr.html, https://arxiv.org/abs/1704.00778.
- **Effects and capabilities.** Effect sets belong in the function type with an inclusion check at application sites; row-polymorphic effects (Koka) and Boolean-constraint effects (Flix) are the two proven inference schemes. Capability authority follows the object-capability model: no ambient authority, deny by default, explicit attenuation. seL4's machine-checked derivation tree is a proven model for attenuation and recursive revocation, and sandbox implementations show that process spawning bypasses a parent sandbox unless treated as its own non-attenuable grant. Evidence: https://arxiv.org/abs/1406.2061, https://cs.au.dk/~magnusm/papers/oopsla20/paper_b.pdf, https://sel4.systems/Info/Docs/seL4-manual-17.0.0.pdf, https://docs.deno.com/runtime/fundamentals/security/.
- **Generics and coherence.** Rust's orphan rule plus overlap check gives unique impl selection and modular reasoning; specialization has been unstable for years. Monomorphization is the reference strategy for zero-cost dispatch, but Go chose a hybrid stencil/dictionary path because of code size and build time, and Java generics type checking is Turing-complete, so any language with type-level computation needs finite, declared caps. Carbon's checked generics show that checking bodies against signatures independently yields earlier, more local errors. Evidence: https://doc.rust-lang.org/reference/items/implementations.html, https://arxiv.org/abs/2208.06810, https://arxiv.org/abs/1605.05274, https://docs.carbon-lang.dev/docs/design/generics/overview.html.
- **Concurrency.** Correctly synchronized (data-race-free) programs are guaranteed sequential consistency in the C++11 and Java memory models; data races are undefined behavior, not benign. Structured concurrency binds task lifetimes to a lexical scope, cooperative cancellation requires declared checkpoints, and dynamic tools (ThreadSanitizer, Miri, loom, GenMC) provide sampled or bounded evidence only, never a universal proof. Evidence: https://rsim.cs.illinois.edu/Pubs/08PLDI.pdf, https://vorpus.org/blog/notes-on-structured-concurrency-or-go-statement-considered-harmful/, https://plv.mpi-sws.org/genmc/cav21-paper.pdf.
- **Diagnostics.** rustc's JSON output, the Language Server Protocol `Diagnostic` type and SARIF 2.1.0 agree on a stable field set: stable code, closed severity enum, source range, related information and machine-applicable remediation. rustc's stable error-code registry with per-code explanations is the working precedent; a 2024 study found LLM-generated error messages ineffective in practice, so generated hints do not belong in the deterministic diagnostic record. Evidence: https://doc.rust-lang.org/rustc/json.html, https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/, https://docs.oasis-open.org/sarif/sarif/v2.1.0/sarif-v2.1.0.html, https://arxiv.org/abs/2409.18661.
- **Prompt language bias.** Presenting the same programming tasks in different natural languages changes generation accuracy; the benchmark task-statement language must be fixed and recorded so that language design effects are not confounded with prompt-language effects. Evidence: https://arxiv.org/abs/2609.18311.
- **Prior-art synthesis.** Of 13 surveyed modern languages, each of the four no-GC memory paths (Rust ownership, Austral linear types, Hylo mutable value semantics, Mojo unique ownership) is real but none is specified for agent authors. Every systems language keeps an unchecked low-level door except Austral's capability discipline, which is the closest prior art for a narrow trusted boundary. Evidence: https://austral-lang.org/spec/spec.html, https://hylo-lang.org/docs/reference/specification/, https://doc.rust-lang.org/book/ch04-00-understanding-ownership.html.

## 3. Decision support by area

The table maps each area to what [THEMIS-LANG-LDS-001] has already fixed, the open decision IDs from [THEMIS-INDEX-001 §3], and the recommendation supported by the evidence above. Confidence is judged on evidence coverage for Themis-specific conditions: `High` means peer-reviewed or mechanized evidence plus a working precedent in a production language; `Medium` means consistent directional evidence with no Themis measurement yet; `Low` means the evidence is thin, vendor-sourced or unverified.

| Area | Decided in v0.0.1 (spec §) | Open (ID) | Evidence-based recommendation | Confidence |
| --- | --- | --- | --- | --- |
| Source character and punctuation | ASCII-only source and Unicode-glyph prohibition, [THEMIS-LANG-LDS-001 §3.2, §18 L-03, L-04] | L-05 | Choose the keyword-and-record candidate with minimal punctuation; settle the exact allowlist only after the grammar experiment measures parser and agent performance | Medium |
| Complete source grammar | Candidate syntax families and grammar requirements, [THEMIS-LANG-LDS-001 §3.4] | O-01 | Publish the grammar as a parser-generator-readable EBNF artifact so CFG and type-constrained decoders can consume it | High |
| Identifier naming | Lexical rules, [THEMIS-LANG-LDS-001 §3.3] | O-02 | Use one canonical ASCII casing scheme per name class with no case-insensitive matching, and emit any deviation as a diagnostic | Medium |
| Text literal escapes | Source character policy, [THEMIS-LANG-LDS-001 §3.2] | O-03 | Use named ASCII escape sequences only, with no raw non-ASCII bytes in canonical source | Medium |
| Type inference and compile-time limits | Strong static types, compile-time inference, [THEMIS-LANG-LDS-001 §4.1, §4.2, §18 L-14, L-15] | O-11 | Use bidirectional checking with local Hindley-Milner inference inside function bodies and finite, declared, configurable compile-time evaluation limits reported in diagnostics and TIR metadata | High |
| Traits and coherence | Explicit interface constraints, [THEMIS-LANG-LDS-001 §5.2] | O-04 | Rust-style orphan rule plus overlap check; no specialization and no negative impls in V1 | High |
| Generic specialization caps | Monomorphization, [THEMIS-LANG-LDS-001 §5.1, §5.2, §18 L-11] | O-12 | Fix explicit finite caps for instantiation depth, specialization count and type length, recorded in diagnostic and TIR metadata; no silent dictionary passing or erasure | Medium |
| Lifetimes, regions and allocators | Ownership, borrowing, regions and explicit allocators, [THEMIS-LANG-LDS-001 §6.1 to §6.5, §18 L-09, L-10] | O-05, O-06 | Keep ownership as the core; decide lifetime syntax by a measured three-family experiment; specify explicit lexical region and arena blocks with region names visible in signatures and region escape rejected; reject leaks of linear resources while allowing plain memory leaks | Medium |
| Error propagation, conversion and panic | Explicit Result and Option only, [THEMIS-LANG-LDS-001 §7.1, §7.2, §18 L-12] | O-07, O-08, O-09 | Postfix `?` restricted to Result and Option and desugared to match plus declared conversion in TIR; conversion through a declared deterministic relation rather than implicit blanket conversion; closed panic classification with explicit termination behavior | High for the model, Medium for syntax |
| Async and task syntax | Explicit concurrency and cancellation requirements, [THEMIS-LANG-LDS-001 §10] | O-10 | Structured lexical scope as the only task-creation form in the verified subset; cooperative cancellation through an explicit token threaded through the effect and capability system; detached tasks excluded | High |
| Capability authority | Explicit capability values, no ambient authority, explicit attenuation, [THEMIS-LANG-LDS-001 §8.2, §18 L-17] | O-13 | Grant only at declared boundaries; attenuation by a derivation tree traceable to an origin grant; recursive revocation as an experiment; process control, FFI and external devices as separate non-attenuable root grants | Medium |
| V1 supported subset | V1 acceptance criteria, [THEMIS-LANG-LDS-001 §20, §19.1] | O-14 | Small V1 core: static effect sets with inclusion, capability values with boundary grants, explicit attenuation; no algebraic effect handlers and no information-flow labels in V1 | Medium |
| Agent benchmark thresholds | Objective of end-to-end verified task cost, [THEMIS-LANG-LDS-001 §1, §20 AC-12] | O-15 | Stratified corpus (unit, repository, contest, terminal/agentic), report end-to-end verified task cost, and split compiler-feedback from test-feedback repair, with a token-bounded syntax-reference arm | Medium |
| TIR canonical schema | Canonical TIR as semantic authority, [THEMIS-LANG-LDS-001 §15, §19.2] | D-01 | Canonical serialization with deterministic ordering, explicit schema version, and analysis coverage markers that distinguish absent from partially analyzed effects and capabilities | Medium |
| Compiler and verifier obligation split | Independent verifier over canonical TIR, static-first verification | D-03 | The compiler checks effects, capabilities, types and caps; the independent verifier re-derives every decidable obligation from canonical TIR and reports `unknown` or `unsupported` outside its declared fragment | High |
| Memory model and verified concurrency subset | Concurrency and ordering requirements, [THEMIS-LANG-LDS-001 §10, §19.1] | D-04 | DRF-SC contract; data races rejected rather than given semantics; named, versioned aliasing model for low-level code; finite atomic ordering set with litmus-model-check evidence | Medium |
| Diagnostics schema and registry | Structured diagnostics and stable codes, [THEMIS-LANG-LDS-001 §13, §19.2] | D-12 | Versioned JSON schema with stable code, closed severity and category enums, semantic subject, expected/actual, constraints and structured remediation edits; LSP and SARIF as lossless adapters | High |

## 4. Prior art: adopt and avoid

Each row summarizes what a surveyed language demonstrates and what Themis should take or refuse. The full comparison is published in the research record; the URL column points to the primary official or academic source.

| Language | Mechanism | Adopt | Avoid | Evidence |
| --- | --- | --- | --- | --- |
| Rust | Ownership, borrowing, lifetimes; Result/Option; traits with coherence; monomorphization | Ownership core, Result/Option model, coherence via orphan rule, structured diagnostics, error-code registry | Per-expression `unsafe` escape, implicit `From` conversion in `?`, punctuation-heavy syntax, lifetime syntax tied to one borrow checker algorithm | https://doc.rust-lang.org/book/ch04-00-understanding-ownership.html |
| Zig | Explicit allocator parameters; error unions with `try`, `catch`, `errdefer`; comptime | Explicit allocator values at allocation sites, typed error values with cleanup-on-error, canonical formatter | No ownership or lifetime checking, raw-pointer and C escape as a general tool, unbounded comptime | https://ziglang.org/documentation/master/ |
| Go | Tracing GC; error values; stenciled generics; goroutines and channels | Simple unambiguous grammar, one canonical formatter, explicit error returns, vet tooling | Tracing GC, stenciled or dictionary generics, panic and recover as control flow, weak sum-type ergonomics | https://go.dev/ref/spec |
| Swift | ARC; typed throws; protocols; structured concurrency | Typed error channel as evidence, structured task ownership and cancellation, protocol constraints, value semantics | ARC cycles and weak capture, actor hops hiding scheduling, large type-checking cost | https://github.com/swiftlang/swift-evolution/blob/main/proposals/0413-typed-throws.md |
| TypeScript | Structural generics erased at runtime; exceptions; `any` | Structural interfaces at declared adapter boundaries, LSP-grade tooling, strict-mode discipline | Type erasure, `any` escape, exception control flow, type-level cleverness, host GC runtime | https://www.typescriptlang.org/docs/handbook/2/generics.html |
| Austral | Linear types, regions, linear capabilities, no exceptions, no destructors, `Unsafe_Module` marker | Linear types for resources and capabilities, explicit authority, enumerable low-level module marker, anti-feature discipline | Mandatory annotations without elision ergonomics, small ecosystem, no first-class async | https://austral-lang.org/spec/spec.html |
| Hylo | Mutable value semantics; exclusive access; structured concurrency goals | Exclusive mutable access and value semantics as a bounded experiment for reducing lifetime annotation burden | Immature concurrency specification, missing error model, young ecosystem | https://hylo-lang.org/docs/reference/specification/ |
| Carbon | Checked generics with interfaces and facets; C++ interop | Checking generic bodies independently against signatures for local errors and fast builds, explicit interfaces | C++-style template metaprogramming, inheritance, dependence on an unfinished language | https://docs.carbon-lang.dev/docs/design/generics/overview.html |
| Roc | Pure functional values; `Try` Result/Err; `!` effect marker; platform boundary | Source-visible effect marker as an experiment, exhaustive tags, explicit platform boundary | Symbol-heavy sugar, functional-only paradigm, platform model complexity | https://www.roc-lang.org/tutorial |
| Mojo | Ownership with unique owner and lifetimes; compile-time parameters `[]`; agent-readable docs | Compile-time versus runtime parameter syntax split as an experiment, ownership model reference, Markdown and agent-index documentation | Python-family punctuation baggage, fast-moving semantics, MLIR coupling | https://docs.modular.com/mojo/manual/generics |
| Odin | Manual memory through an implicit per-call context; multiple results | Explicit allocator data structures and compile-time `when` | Implicit allocator and logger context, no memory-safety checking, C and assembly escape | https://odin-lang.org/docs/overview/ |
| Grain | Immutable bindings by default with `mut` opt-in; exhaustive matching; Wasm runtime memory | Exhaustive pattern matching, immutable-by-default bindings, ADTs | Exceptions, WebAssembly-only backend, runtime-managed memory | https://grain-lang.org/docs/guide/mutation |
| Crystal | Global type inference with union types; exceptions; tracing GC; fibers | Canonical formatter and small-language documentation quality | Exceptions, GC, optional Ruby-style syntax, whole-program inference and union widening | https://crystal-lang.org/reference/latest/syntax_and_semantics/type_inference.html |

## 5. Recommendations

Each row is a recommendation the project owner can accept, reject or defer to an experiment. `yes` means adopt as a design requirement now; `experiment` means the evidence is directional but a Themis measurement or decision record is still required; `no` means the evidence does not support it.

| # | Recommendation | Adopt? (yes/no/experiment) | Why | Evidence |
| --- | --- | --- | --- | --- |
| LDB-01 | Publish the complete source grammar as a parser-generator-readable EBNF artifact under the repository grammar location, owned by the language design specification | yes | Grammar-constrained and type-constrained decoders consume a machine-readable grammar; a prose-only grammar blocks that tooling | https://arxiv.org/abs/2307.09702, https://arxiv.org/abs/2403.01632 |
| LDB-02 | Select the exact punctuation allowlist for `L-05` by the grammar experiment, with keyword-and-record minimal punctuation as the leading candidate | experiment | Measured token savings and a constrained DSL favour keyword-oriented syntax, but savings were measured with existing tokenizers and do not transfer automatically | https://arxiv.org/abs/2404.16333, https://arxiv.org/abs/2512.23214 |
| LDB-03 | Restrict propagation syntax to Result and Option in functions with declared return types and desugar it to match plus declared conversion in TIR | experiment | The postfix operator is ergonomic and visible, but must not create an exception channel and must not collide with punctuation choices | https://doc.rust-lang.org/reference/expressions/operator-expr.html, https://ziglang.org/documentation/master/ |
| LDB-04 | Require error conversion to be an explicit conversion site or a declared deterministic relation; disallow implicit blanket conversion chains | yes | Implicit conversion hides the conversion site and breaks the specification requirement for an explicit or declared deterministic rule | https://doc.rust-lang.org/reference/expressions/operator-expr.html, https://github.com/swiftlang/swift-evolution/blob/main/proposals/0413-typed-throws.md |
| LDB-05 | Replace the implicit single-constructor `From`-style conversion pattern with a declared relation that is checked statically, recorded in TIR, and diagnosed for ambiguity | experiment | A declared relation satisfies the specification but reintroduces coherence and ambiguity questions that need a decision record | https://doc.rust-lang.org/reference/expressions/operator-expr.html |
| LDB-06 | Adopt a closed panic classification with explicit termination behavior, distinguishing violated invariants from unrecoverable runtime faults and explicit abort | yes | Panic bugs are real in memory-safe systems; the classification is required for runtime-check evidence and must not be reachable from ordinary Result handling | https://arxiv.org/abs/2408.03262, https://doc.rust-lang.org/book/ch09-00-error-handling.html |
| LDB-07 | Adopt an enumerable low-level module marker in place of a per-expression unsafe block, listed transmissively in the trusted-computing-base manifest | yes | Foreign-function boundaries are where undefined behavior survives empirically; an enumerable marker makes the manifest mechanical | https://arxiv.org/abs/2404.11671, https://austral-lang.org/spec/spec.html |
| LDB-08 | Adopt a named, versioned aliasing model for low-level memory operations instead of an informal no-bad-aliasing rule | yes | The reference documentation states the exact aliasing rules are not determined and no formal model exists; both candidate models have mechanized proofs | https://plv.mpi-sws.org/rustbelt/stacked-borrows/paper.pdf, https://research.ralfj.de/papers/2025-pldi-tree-borrows.pdf, https://doc.rust-lang.org/reference/behavior-considered-undefined.html |
| LDB-09 | Use linear types for resources and capability values so leaks of resources are static errors, while plain memory leaks remain permitted | yes | Linear types reject leaks, double free and use-after-close with two rules and no runtime cost; Rust's ownership model explicitly permits safe leaks, and the specification prohibition list omits leaks | https://homepages.inf.ed.ac.uk/wadler/papers/linear/linear.dvi, https://doc.rust-lang.org/nomicon/leaking.html, https://austral-lang.org/spec/spec.html |
| LDB-10 | Decide lifetime syntax `O-05` by comparing three families on the agent benchmark: Rust-style explicit lifetimes, Austral-style named region parameters, and Hylo-style mutable value semantics with second-class references | experiment | The borrow checker is still changing after years of work; annotation verbosity differs sharply across families and no agent measurement exists yet | https://blog.rust-lang.org/2026/08/04/enabling-polonius-alpha-on-nightly/, https://austral-lang.org/spec/spec.html, https://hylo-lang.org/docs/reference/specification/ |
| LDB-11 | Specify explicit lexical region and arena blocks with the region name visible in signatures and region escape rejected | yes | Region systems show escape checks and lexical arena deallocation without a GC; the specification requires checked region lifetimes | https://www.usenix.org/conference/2002-usenix-annual-technical-conference/cyclone-safe-dialect-c, https://doi.org/10.1006/inco.1996.2613 |
| LDB-12 | Adopt structured lexical scopes as the only task-creation form in the verified subset, with cooperative cancellation and explicit cleanup paths | yes | Detached tasks break scope lifetime, cancellation closure and reclamation reasoning; structured concurrency is the established alternative | https://vorpus.org/blog/notes-on-structured-concurrency-or-go-statement-considered-harmful/, https://plv.mpi-sws.org/genmc/cav21-paper.pdf |
| LDB-13 | Adopt a data-race-free sequential-consistency contract with data races rejected rather than assigned semantics, and test the atomic set with litmus and model-checking conformance tests | yes | The contract is standard and verifier-enforceable; dynamic race detectors provide sampled evidence only and cannot establish race freedom | https://rsim.cs.illinois.edu/Pubs/08PLDI.pdf, https://plv.mpi-sws.org/genmc/cav21-paper.pdf |
| LDB-14 | Decide `O-13` attenuation as a derivation tree traceable to an origin grant, with revocation semantics as an experiment, and treat process control, foreign functions and external devices as separate non-attenuable root grants | experiment | Derivation trees have a machine-checked precedent; sandbox bypass through process spawning shows external authority must be a distinct grant | https://sel4.systems/Info/Docs/seL4-manual-17.0.0.pdf, https://docs.deno.com/runtime/fundamentals/security/ |
| LDB-15 | Use bidirectional type checking with local inference and finite declared compile-time limits; reject type-level computation with unbounded recursion | yes | Bidirectional checking is deterministic with local diagnostics; type checking with unrestricted generic computation is undecidable | https://arxiv.org/abs/1908.05839, https://arxiv.org/abs/1605.05274, https://doc.rust-lang.org/reference/attributes/limits.html |
| LDB-16 | Adopt Rust-style coherence (orphan rule plus overlap check) for traits and keep specialization and negative impls out of V1 | yes | Unique impl selection and modular reasoning are testable; specialization remains unstable | https://doc.rust-lang.org/reference/items/implementations.html, https://github.com/rust-lang/rfcs/blob/master/text/1210-impl-specialization.md |
| LDB-17 | Emit diagnostics from a versioned JSON schema with stable registry codes, closed severity and category enums, semantic subject, expected/actual and structured remediation edits; expose LSP and SARIF as lossless adapters | yes | Feedback quality is the binding constraint on repair; rustc JSON, LSP and SARIF agree on the field set | https://doc.rust-lang.org/rustc/json.html, https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/, https://docs.oasis-open.org/sarif/sarif/v2.1.0/sarif-v2.1.0.html |
| LDB-18 | Keep compiler self-feedback and test feedback as separate benchmark arms and keep LLM-generated hints out of the deterministic diagnostic record | yes | Feedback type and difficulty shift repair gains; generated hints were ineffective in practice and are not verifiable | https://arxiv.org/abs/2504.06939, https://arxiv.org/abs/2409.18661 |
| LDB-19 | Split static obligations explicitly between compiler and independent verifier: the verifier re-derives every decidable obligation from canonical TIR and returns `unknown` outside its declared fragment | yes | An independent verifier cannot accept compiler assertions; out-of-fragment obligations must remain explicitly unknown rather than be downgraded to runtime checks | https://plv.mpi-sws.org/rustbelt/popl18/paper.pdf, https://arxiv.org/abs/2504.09246 |
| LDB-20 | Do not adopt algebra, effect handlers, information-flow labels, refinement or dependent types in the V1 core; keep them as later opt-in layers with declared fragments | no | Each widens the trusted computing base and the decidability boundary; none is required by the V1 acceptance criteria | https://arxiv.org/abs/2010.07763, https://arxiv.org/abs/1605.05274 |

## 6. Risks and unknowns

- **Cold start and tokenizer dependence.** No source measures a new general-purpose typed language with no prior model exposure. Syntax token savings measured on Python were produced by existing tokenizers; a new keyword set fragments differently across vocabularies. Any decision on `L-05` must record tokenizer identity, context budget and prompt language.
- **Syntactic validity is not semantic correctness.** Grammar-constrained decoding removes syntax errors but semantic pass rates remain far below syntax pass rates. Grammar masking must never be treated as a substitute for type checking and verification.
- **Lifetime syntax and agent error rates.** No surveyed work measures how well agents generate lifetime-annotated code. The three candidate families for `O-05` differ in annotation verbosity, and mandatory region parameters add tokens to every reference-taking signature.
- **Aliasing model and trusted base coupling.** Choosing a Stacked or Tree Borrows family imports a multi-year proof and versioning obligation into the trusted base, and the model must be designed together with the optimizer. A permissive model may accept code that an optimizer written for a stricter model rejects.
- **Panic, cancellation and linear resources.** Linear types require a consumed resource on every control-flow path, while panic and cancellation semantics are open. If panic leaks a linear capability or a cancelled task drops buffered data, cleanup guarantees fail. These three open items must be settled together.
- **Caps without measurements.** Generic specialization caps, compile-time evaluation limits and monomorphization code size are real costs with no Themis measurement. Unbounded type-level computation is a known decidability hazard; loose caps are a known build-budget hazard.
- **Benchmark staleness and contamination.** Static benchmarks become contaminated and thresholds drift. Thresholds under `O-15` must name corpus versions, a refresh rule, a fixed prompt language and separate feedback arms.
- **Effect and capability ergonomics.** Requiring explicit effect sets can push authors to over-declare effects or hide authority behind contracts. A partially analyzed capability path must never be reported as authority-free.
- **Unverified prior-art cells.** Several detail cells in the prior-art comparison (error and concurrency models of Mojo, Carbon, Hylo, Odin and Grain depth of generics) were not confirmed from a primary page and must be re-checked before being quoted in a decision record.
- **Tooling gap.** Existing concurrency model checkers, sanitizers and interpreters do not understand Themis intermediate representation; reusing them requires a lowering to another language or building native tooling.

## 7. Traceability index

The index maps each recommendation code to the decision IDs it informs. The decision register stays authoritative; these rows only show where evidence is recorded.

| Code | Informs decision | Section |
| --- | --- | --- |
| LDB-01 | O-01, L-05 | Source grammar and punctuation |
| LDB-02 | L-05, O-01 | Source grammar and punctuation |
| LDB-03 | O-07 | Error propagation |
| LDB-04 | O-08 | Error conversion |
| LDB-05 | O-08 | Error conversion |
| LDB-06 | O-09 | Panic semantics |
| LDB-07 | D-03, D-06 | Trusted boundary |
| LDB-08 | D-04 | Memory model |
| LDB-09 | O-05, O-14 | Resources and leaks |
| LDB-10 | O-05 | Lifetime syntax |
| LDB-11 | O-06 | Region and allocator syntax |
| LDB-12 | O-10, D-04 | Concurrency |
| LDB-13 | D-04 | Memory model |
| LDB-14 | O-13, O-14 | Capabilities |
| LDB-15 | O-11, O-12 | Types and limits |
| LDB-16 | O-04 | Traits and coherence |
| LDB-17 | D-12 | Diagnostics |
| LDB-18 | O-15, D-12 | Benchmark and diagnostics |
| LDB-19 | D-03 | Compiler and verifier split |
| LDB-20 | O-14 | V1 subset |

## 8. Open items for the project owner

The items below need an owner decision or a decision-record experiment before the linked decision can be closed. They are recommendations for the decision-record process, not changes to the decision register.

- **LDB-Q-01 (O-05 lifetime syntax family).** Should the decision record compare all three families (explicit lifetimes with elision, named region parameters, mutable value semantics) on the same agent benchmark corpus, or should one family be eliminated before benchmarking? Recommendation: compare all three with annotation token cost and first-pass verification rate as reported metrics.
- **LDB-Q-02 (D-04 atomic ordering set).** Should the verified concurrency subset expose only sequential-consistency, acquire and release orderings to safe code with relaxed orderings inside a declared low-level subset, or expose the full ordering set directly? Recommendation: restrict safe code and require litmus-model-check evidence for the relaxed subset.
- **LDB-Q-03 (O-13 revocation semantics).** Is revocation lexically scoped to the capability lifetime, or an explicit runtime operation with effects on in-flight operations? Recommendation: start with lexical scoping and derivation-tree attenuation, and make runtime revocation an experiment.
- **LDB-Q-04 (O-15 corpus composition).** Should the agent benchmark corpus be frozen per corpus version with a refresh rule and a fixed prompt language, and include both a zero-exposure arm and a syntax-reference arm? Recommendation: yes, and record tokenizer identity and context budget in the decision record.
- **LDB-Q-05 (D-03 verifier fragment boundary).** Which static obligations are declared decidable for the independent verifier in V1, and what is the exact reporting contract for obligations outside that fragment (`unknown` versus `unsupported`)? Recommendation: fix the obligation matrix before the verifier implementation starts and record the coverage markers in TIR.

## 9. Sources

The sources below are public and were used for the findings in this brief. Numeric claims in this brief come from the abstract or introduction of the cited source.

| Ref | Source | Use in this brief | URL |
| --- | --- | --- | --- |
| S1 | Ugare et al., SynCode, 2024 | Grammar-constrained decoding evidence | https://arxiv.org/abs/2403.01632 |
| S2 | Sun et al., SimPy, 2024 | Token reduction with identical abstract syntax trees | https://arxiv.org/abs/2404.16333 |
| S3 | Al Mazrouei, Anka DSL, 2025 | Constrained DSL parse and accuracy result | https://arxiv.org/abs/2512.23214 |
| S4 | Zhou et al., DSL-Bench, 2026 | Syntax versus semantic pass rates | https://arxiv.org/abs/2611.05168 |
| S5 | Yang et al., SWE-agent, 2024 | Agent-computer interface evidence | https://arxiv.org/abs/2405.15793 |
| S6 | Dai et al., FeedbackEval, 2025 | Repair rate by feedback type | https://arxiv.org/abs/2504.06939 |
| S7 | Olausson et al., Is Self-Repair a Silver Bullet, 2023 | Feedback quality effect on repair | https://arxiv.org/abs/2306.09896 |
| S8 | Jung et al., RustBelt, 2018 | Machine-checked ownership soundness | https://plv.mpi-sws.org/rustbelt/popl18/paper.pdf |
| S9 | Jung et al., Stacked Borrows, 2020 | Aliasing model for low-level code | https://plv.mpi-sws.org/rustbelt/stacked-borrows/paper.pdf |
| S10 | Villani et al., Tree Borrows, 2025 | Alternative aliasing model | https://research.ralfj.de/papers/2025-pldi-tree-borrows.pdf |
| S11 | Rust Reference, behavior considered undefined | Low-level undefined behavior list | https://doc.rust-lang.org/reference/behavior-considered-undefined.html |
| S12 | McCormack et al., FFI undefined behavior study, 2025 | Undefined behavior across foreign function boundaries | https://arxiv.org/abs/2404.11671 |
| S13 | Jim et al., Cyclone, 2002 | Region-based memory management | https://www.usenix.org/conference/2002-usenix-annual-technical-conference/cyclone-safe-dialect-c |
| S14 | Leijen, Koka effect types, 2014 | Row-polymorphic effects | https://arxiv.org/abs/1406.2061 |
| S15 | Madsen and van de Pol, Flix effects, 2020 | Boolean-constraint effects | https://cs.au.dk/~magnusm/papers/oopsla20/paper_b.pdf |
| S16 | seL4 Reference Manual 17.0.0 | Capability derivation and revocation | https://sel4.systems/Info/Docs/seL4-manual-17.0.0.pdf |
| S17 | Deno security and permissions documentation | Deny-by-default capability sandbox | https://docs.deno.com/runtime/fundamentals/security/ |
| S18 | Rust Reference, implementations and coherence | Orphan rule and overlap check | https://doc.rust-lang.org/reference/items/implementations.html |
| S19 | Ellis et al., Generic Go to Go, 2022 | Monomorphization versus hybrid generics | https://arxiv.org/abs/2208.06810 |
| S20 | Grigore, Java Generics are Turing Complete, 2017 | Decidability limit of type-level computation | https://arxiv.org/abs/1605.05274 |
| S21 | Carbon generics design | Checked generics and independent body checking | https://docs.carbon-lang.dev/docs/design/generics/overview.html |
| S22 | Boehm and Adve, C++ concurrency memory model, 2008 | Data-race-free sequential consistency | https://rsim.cs.illinois.edu/Pubs/08PLDI.pdf |
| S23 | Smith, structured concurrency notes, 2018 | Structured task lifetimes | https://vorpus.org/blog/notes-on-structured-concurrency-or-go-statement-considered-harmful/ |
| S24 | Kokologiannakis and Vafeiadis, GenMC, 2021 | Model checking for weak memory | https://plv.mpi-sws.org/genmc/cav21-paper.pdf |
| S25 | rustc JSON output documentation | Machine-readable diagnostics | https://doc.rust-lang.org/rustc/json.html |
| S26 | Language Server Protocol 3.17 specification | Diagnostic field set | https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/ |
| S27 | SARIF 2.1.0 OASIS Standard | Static-analysis interchange | https://docs.oasis-open.org/sarif/sarif/v2.1.0/sarif-v2.1.0.html |
| S28 | Santos and Becker, LLM-generated error messages, 2024 | LLM hints in diagnostics | https://arxiv.org/abs/2409.18661 |
| S29 | Swift Evolution SE-0413 Typed throws | Typed error channel evidence | https://github.com/swiftlang/swift-evolution/blob/main/proposals/0413-typed-throws.md |
| S30 | Austral language specification | Linear types, capabilities, low-level module marker | https://austral-lang.org/spec/spec.html |
| S31 | Hylo language specification | Mutable value semantics | https://hylo-lang.org/docs/reference/specification/ |
| S32 | Rust Reference, limits attributes | Declared compile-time limits | https://doc.rust-lang.org/reference/attributes/limits.html |
