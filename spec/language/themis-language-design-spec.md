# Themis Language Design Specification

**Document ID:** THEMIS-LANG-LDS-001
**Version:** 0.10.0
**Status:** Normative design baseline for prototype implementation
**Date:** 29 December 2026
**Authority:** Source language and language semantics

## 0. Document authority

This specification defines Themis Agent-Native Source (ANS), its language-level semantics, and the guarantees that a conforming implementation must enforce.

Themis is a general-purpose programming language optimized for AI agents to author, read, transform, debug, verify, and maintain software. The primary source audience is an AI agent. Human comprehension of source code is not a requirement. Human review is provided through read-only translators defined in the Translation Specification.

This document does not define the full compiler architecture, the TIR schema, the assurance evidence model, or human-facing report formats. Those are separate specifications.

### 0.1 Normative terms

- **MUST / MUST NOT:** mandatory requirement.
- **SHOULD / SHOULD NOT:** recommended requirement; deviations require a recorded rationale.
- **MAY:** optional behavior.
- **DECIDED:** recorded with a fixed value in the decisions register (§18). A DECIDED value changes only through a new version of this specification and updated compatibility records (§0.2).
- **OPEN:** not yet decided; must be resolved by a documented experiment or design review before the affected feature is declared stable.
- **TCB:** trusted computing base.
- **ANS:** Agent-Native Source.
- **TIR:** canonical Themis Intermediate Representation. The TIR schema, serialization and versioning are owned by the Architecture Specification.
- **TCTL:** Themis Controlled Technical Language (§14).
- **Semantic fact:** a statement recorded in TIR about a program that verification, optimization and translation consume as data. A semantic fact records a property; it does not by itself establish that the property holds.
- **Proof:** a machine-checkable derivation object produced by a named proof checker, valid within stated assumptions and scope.
- **Static analysis:** a compile-time or verifier-time computation over source or TIR that produces a result within a stated scope. A static analysis result is conservative or exact within that scope; it is not a proof.
- **Test observation:** a recorded outcome of executing a named corpus, seed and configuration. A test observation is not a proof and does not establish a universal property.
- **Assumption:** a declared condition that is not discharged within verification scope and is accepted by a named policy. An assumption is not evidence.
- **Effect:** an operation category that changes state outside pure evaluation, as listed in §8.1.
- **Capability:** an explicit authority value that authorizes a declared effect, as defined in §8.2.
- **Borrowing (borrow):** a reference to a value that does not transfer ownership and is checked against lifetime and aliasing rules (§6).
- **Region:** a declared lifetime scope for allocation, with an interface owned by the implementation and syntax subject to §19.
- **V1 supported subset:** the enumerated set of language features covered by V1 acceptance testing. The enumeration is decided by O-14 (record [DR-LDS-O14](../../docs/decisions/DR-LDS-O14.md)) and listed in §19.1.

### 0.2 Authority and compatibility

The specification set has four distinct authorities:

| Specification | Document ID | Owns |
|---|---|---|
| Language Design (this document) | THEMIS-LANG-LDS-001 | Source grammar, type rules, ownership, effects, concurrency and language semantics |
| Architecture | THEMIS-ARCH-LANG-001 | Compiler, TIR schema and serialization, runtime, backends, module lifecycle and system component boundaries |
| Assurance | THEMIS-ASSURANCE-SPEC-001 | Verification obligations, evidence, trust boundaries and promotion rules |
| Translation | THEMIS-TRANSLATION-SPEC-001 | Translator behavior, claim schemas, controlled language and human review reports |

This table states the division of authority as it applies to this specification. It does not itself define the authority of the Architecture, Assurance or Translation specifications; the Documentation Index records the authoritative cross-document authority mapping.

A specification MUST NOT silently redefine another specification's authority. A cross-domain change MUST update all affected compatibility records and conformance tests.

## 1. Language identity and objectives

Themis is a general-purpose, statically typed, agent-native language.

The language MUST optimize for:
1. Correct agent generation on the first attempt.
2. Deterministic parsing and semantic interpretation.
3. Low repair cost after compiler or verifier feedback.
4. Stable local edits and semantic transformations.
5. Explicit behavior and predictable resource use.
6. Strong static guarantees.
7. Efficient native execution.
8. Machine-readable semantics and diagnostics.
9. Reproducible builds and versioned interfaces.
10. Autonomous development under mandatory assurance gates.

The language is not required to optimize for human familiarity, traditional syntax conventions, or visual resemblance to existing programming languages.

Agent productivity MUST be measured as end-to-end verified task cost, not token count alone. Measurements SHOULD include generation tokens, context required, first-pass parse success, first-pass verification success, repair iterations, regression rate, build time and verification cost. The metric set, corpus, seeds, baseline and pass thresholds used for V1 acceptance are fixed by the decision record [DR-LDS-O15](../../docs/decisions/DR-LDS-O15.md) (§19).

## 2. Design principles

### P1. Agent-native source

ANS is designed for agents as the primary author, reader and maintainer. Familiarity to human programmers is not a selection criterion unless it also improves agent correctness or operational quality.

### P2. Explicit semantics, optimized execution

The source must make behavior explicit. The compiler may optimize aggressively when observable semantics and guarantees remain unchanged.

### P3. Deterministic interpretation

A valid source representation MUST have one defined parse and one defined semantic interpretation under a specified language version.

### P4. No hidden behavior

The language MUST NOT introduce hidden type conversions, hidden mutation, hidden allocation, implicit network or filesystem access, implicit concurrency, implicit dependency injection, or implicit error propagation.

### P5. Static guarantees first

Properties that are statically decidable within the supported language model MUST be checked before execution. Runtime checks are supplemental and explicit.

### P6. No unverified escape hatch for checked code

Code within the V1 supported subset MUST NOT have an unverified escape hatch for arbitrary memory access, lifetime bypass, data-race bypass or bounds bypass. Any low-level operation outside the checked subset MUST carry an explicit contract and verification evidence (§6.3).

### P7. Minimal syntax surface

One semantic operation SHOULD have one canonical syntax. Aliases require measurable benefit and MUST canonicalize to one representation.

### P8. Semantic authority is separate from presentation

ANS is the authoring representation. TIR is the canonical semantic representation. Translator reports are read-only human-facing projections.

### P9. No arbitrary cleverness

A feature MUST have a concrete use case, a defined semantic model, a measurable benefit and conformance tests.

## 3. Source model

### 3.1 Representations

Themis has three representations:

1. **Agent-Native Source (ANS):** the primary textual authoring interface for agents.
2. **Canonical Themis IR (TIR):** a versioned, typed, backend-independent semantic representation. TIR is consumed by verification, optimization, code generation, semantic navigation and translation.
3. **Human review projections:** reports generated from TIR and assurance evidence. These are read-only and non-executable.

An agent MAY construct TIR through a schema-aware API. The API contract, validation entry point and provenance requirements are owned by the Architecture Specification. Any API that accepts agent-constructed TIR MUST validate that TIR against the TIR schema and record its provenance before the TIR is consumed by verification or code generation.

The implementation MUST provide deterministic mappings between ANS and TIR. If a source construct cannot be represented without semantic loss, compilation MUST fail.

Raw binary token generation is not required and is not the default agent interface.

### 3.2 Source character policy

The canonical textual ANS form MUST be ASCII-only in V1.

The language MUST NOT use:
- Unicode mathematical operators.
- Decorative glyphs.
- Typographic punctuation.
- Emoji or pictographic syntax.
- Symbol-heavy shorthand.
- Multiple glyph spellings for the same operation.

Ordinary ASCII delimiters MAY be used when required for unambiguous structure. Reserved words SHOULD be preferred when they improve agent generation reliability.

Text and byte literals MAY represent non-ASCII content only through defined escape sequences. The escape form is DECIDED by record [DR-LDS-O03](../../docs/decisions/DR-LDS-O03.md): a text literal writes printable ASCII 0x20 to 0x7E except the double quote and the trigger `u{` literally, and every other character as `u{HEX}` (uppercase hex, 1 to 6 digits, no leading zeros, Unicode scalar value); literal `u{` is `u{75}{`; no backslash escape exists.

The exact punctuation allowlist is DECIDED by record [DR-LDS-O01](../../docs/decisions/DR-LDS-O01.md): V1 allows one global set of 13 ASCII punctuation tokens `(`, `)`, `{`, `}`, `,`, `:`, `=`, `->`, `.`, `[`, `]`, `<`, `>`; `<` and `>` are accepted only in type position, and every operator is a reserved word. Any other punctuation character is rejected with a syntax diagnostic. The policy against exotic or decorative symbols is DECIDED. The complete V1 grammar is published as [THEMIS-GRAMMAR-001](../../spec/grammar/themis-grammar-v1.md) under `spec/grammar/` (§3.4).

### 3.3 Lexical rules

The lexical specification MUST define:
- Character set and encoding.
- Identifier grammar.
- Keyword reservation.
- Whitespace and line endings.
- Comment syntax.
- Numeric literal grammar and overflow behavior.
- Text and byte literal encoding.
- Escape sequences.
- Statement and declaration boundaries.
- Canonical formatting.

The lexer MUST reject unsupported characters and malformed encodings. It MUST NOT silently replace, normalize or discard source bytes.

Identifiers are case-sensitive. Stable symbol IDs, not names, are authoritative for semantic transformations. Names are labels and lookup keys. The canonical identifier naming policy is DECIDED by record [DR-LDS-O02](../../docs/decisions/DR-LDS-O02.md): canonical source writes every identifier in flat `lower_snake_case` (`[a-z][a-z0-9]*(_[a-z0-9]+)*`) for every identifier kind; the lexical `IDENT` terminal keeps the case-sensitive `[A-Za-z][A-Za-z0-9_]*` regex with the keyword and reserved excluded word exclusions.

### 3.4 Canonical grammar requirements

A V1 grammar covering every construct of this specification MUST be published as a separate normative artifact under `spec/grammar/` before parser conformance is claimed. Publication of that artifact is a precondition for the implementation sequence recorded by the Architecture Specification.

The grammar MUST:
- Be deterministic and unambiguous.
- Define all token precedence and associativity.
- Define statement and declaration termination.
- Define all block forms and control-flow constructs.
- Define malformed-input rejection behavior.
- Define canonical serialization and formatting.
- Define language-version compatibility.
- Include positive, negative, ambiguity and round-trip conformance suites.

The V1 grammar artifact required by this section is published under `spec/grammar/` as [THEMIS-GRAMMAR-001](../../spec/grammar/themis-grammar-v1.md) (version 0.0.40). It publishes the selected candidate C2 `kw-record-delimited` (Family 1) from the Stage 0 grammar experiment recorded in [DR-LDS-O01](../../docs/decisions/DR-LDS-O01.md) and closes O-01 and L-05; version 0.0.23 refines the `IDENT` and `STRING` terminals with the canonical identifier naming policy ([DR-LDS-O02](../../docs/decisions/DR-LDS-O02.md)) and the text literal escape form ([DR-LDS-O03](../../docs/decisions/DR-LDS-O03.md)) without changing the grammar family, the punctuation allowlist, the ranking or the selection; version 0.0.24 adds the SYN-NESTING-DEPTH diagnostic template for the parser nesting depth guard of 128 to the additive diagnostics registry; version 0.0.25 corrects the canonical format whitespace and layout prose (one space before `[` and `<` for generic parameters and arguments, no blank line between top-level items) to match the canonical printer and the golden corpus, without changing any canonical rule; version 0.0.39 published grammar v1.2 and added the keyword `requires` and the optional `grant_requires` annotation on a grant capability parameter (§8.2), with 112 keywords, the 13-token punctuation allowlist and the 18 reserved excluded words unchanged; version 0.0.40 publishes grammar v1.3 with the bounded post-V1 language syntax surface (125 keywords, 11 reserved excluded words), which is additive and keeps the V1 production set accepted. The TIR schema companion artifact is published under `spec/tir/` at schema version 0.0.10 and canonical form version 0.0.10 ([THEMIS-TIR-SCHEMA-001](../../spec/tir/themis-tir-schema.md), records [DR-ARCH-D01](../../docs/decisions/DR-ARCH-D01.md) and [DR-ARCH-D10](../../docs/decisions/DR-ARCH-D10.md)), covering the V1 closed subset of DR-LDS-O14 and adding the external-reference surface; validators accept 0.0.7-0.0.10, the external-reference constructs require 0.0.10, and V1 no-import modules keep emitting 0.0.9/0.0.9 with unchanged hashes while import-using per-module TIR emits 0.0.10. The selection is provisional on syntax-surface metrics and the semantic verification obligation carries to O-15 (Stage D).

The parser MUST NOT infer intent from incomplete syntax or probabilistic context.

Syntax candidates MUST be compared by measured agent task performance. Required metrics include first-pass parse rate, first-pass semantic verification rate, token cost, repair iterations, patch locality, regression rate and diagnostic recovery quality.

Candidate families to evaluate:
1. Keyword-and-record oriented syntax with minimal punctuation.
2. Compact ASCII expression and statement syntax.
3. Structured schema API generation followed by canonical textual serialization.

Human aesthetic preference is not a scoring objective.

## 4. Type system

### 4.1 Core model

Themis uses a strong, static type system. Type errors MUST be detected before native execution.

The type system MUST support:
- Primitive scalar types.
- Fixed-width integer and floating-point types.
- Boolean.
- Text and byte sequences as distinct types.
- Tuples and records.
- Enumerations and algebraic data types.
- Arrays and slices.
- References and mutable references.
- Functions and closures.
- Generic types and functions.
- Interfaces or trait-like constraints with Rust-style coherence: orphan rule
  and overlap check, empty fundamental-type list and unique impl selection per
  type/trait pair in V1 (record [DR-LDS-O04](../../docs/decisions/DR-LDS-O04.md)).
- Explicit resource and capability types.

### 4.2 Type inference

Type inference occurs at compile time. Inference MUST be deterministic and MUST NOT introduce dynamic typing.

The compiler MUST report unresolved or conflicting inference with structured diagnostics. It MUST NOT silently choose a lossy conversion to make a program type-check.

Every type-level and compile-time evaluation MUST be bounded by declared,
overridable budgets (recursion/expansion depth, type length and const-eval
step/fuel budget) whose values in force are recorded in TIR metadata; a cycle is
rejected with a diagnostic naming the cycle or the limit. V1 has no
Turing-complete type-level computation and no macro outside a declared bounded
form (record [DR-LDS-O11](../../docs/decisions/DR-LDS-O11.md)).

### 4.3 Mutability

Values are immutable by default. Mutation MUST be explicit in declarations and access paths.

A mutable reference MUST be exclusive under the ownership and borrowing rules. Shared access MUST not permit mutation unless a separately specified synchronization abstraction authorizes it.

### 4.4 Conversions

Implicit lossy conversions are prohibited. Conversions that can fail MUST return an explicit result or use a conversion proven valid by type rules.

The language MUST distinguish:
- Widening conversions proven valid by type rules.
- Checked conversions that may fail.
- Explicit reinterpretation operations with narrowly defined semantics.

Bit reinterpretation MUST NOT bypass the memory, alignment or validity rules of §6.2.

### 4.5 Predeclared core primitives for Text, Bytes and Int bitwise operations

This section fixes the minimal language surface required by the V1 language prerequisites
of the pure-source standard-library modules `std.fs.path` and `std.crypto.digest`
(build plan item BP-Q-11; WP-23 language-gap measurement, design note section 4; no other
primitive is added by this version).

The primitives below are **predeclared functions of the core prelude**. A predeclared
function is written with the existing call syntax of the grammar artifact
[THEMIS-GRAMMAR-001](../../spec/grammar/themis-grammar-v1.md): an `IDENT` atom followed by
the postfix application `"(" args? ")"`, as the predeclared `ok`, `err` and `some`
constructors of grammar v1.1 part 2 already are ([THEMIS-GRAMMAR-001](../../spec/grammar/themis-grammar-v1.md) §4.2). This section adds no production, terminal, keyword, punctuation token,
canonical rule or conformance suite change for these predeclared names, and the
13-token punctuation allowlist of §3.2 is unchanged; the grammar artifact is at version
0.0.39 (grammar v1.2) in this release because WP-27 adds the keyword `requires` and the
`grant_requires` annotation, which are separate from the predeclared names here. Each predeclared name is a reserved predeclared name: it is not a
keyword, it is in scope in every module, and a source declaration that redeclares one of
the names with a different signature is rejected with the duplicate-declaration
diagnostic.

Every predeclared function of this section is total on its declared argument types, has no
effect, reads no state and returns a deterministic function of its argument values. An
out-of-range index or an invalid slice range is reported as `Option` absence with the
value `none` under the error model of §7.1 ("`Option<T>` represents absence"); no primitive
returns a diagnostic code, traps, panics or wraps an index.

`Text` is an immutable finite sequence of bytes; a text literal writes its characters as
UTF-8 bytes under the literal escape form of §3.3 ([DR-LDS-O03](../../docs/decisions/DR-LDS-O03.md)).
The text primitives are byte-indexed and do not reinterpret or validate UTF-8: an index
and a slice boundary is a byte offset, and a slice may start or end inside a multi-byte
encoded character, in which case the bytes are copied unchanged. `Bytes` is an immutable
finite sequence of bytes (0 to 255).

| Primitive | Signature | Normative semantics |
|---|---|---|
| `text_len` | `text_len(t: Text) -> Int` | The number of bytes in `t`; `text_len` of the empty text is 0. The result is a non-negative `Int`; a text whose byte length would exceed the `Int` maximum cannot be allocated. |
| `text_byte_at` | `text_byte_at(t: Text, index: Int) -> Option <Int>` | For `0 <= index < text_len(t)` the result is `some(b)` where `b` is the unsigned byte value 0 to 255 at byte offset `index`; for every other `index` value, including a negative value, the result is `none`. |
| `text_slice` | `text_slice(t: Text, start: Int, end: Int, allocator: Allocator) -> Option <Text>` | Valid range: `0 <= start <= end <= text_len(t)`. For a valid range the result is `some(s)` where `s` is a fresh `Text` of the bytes `[start, end)` allocated through `allocator` in the enclosing region; an empty range (`start == end`) yields `some` of the empty text. For every other range, including a negative bound and `start > end`, the result is `none`. |
| `text_concat` | `text_concat(a: Text, b: Text, allocator: Allocator) -> Text` | A fresh `Text` of the bytes of `a` followed by the bytes of `b`, allocated through `allocator` in the enclosing region; the result of concatenating with the empty text equals the other argument. |
| `bytes_len` | `bytes_len(b: Bytes) -> Int` | The number of bytes in `b`; `bytes_len` of the empty bytes value is 0. |
| `bytes_get` | `bytes_get(b: Bytes, index: Int) -> Option <Int>` | For `0 <= index < bytes_len(b)` the result is `some(v)` where `v` is the unsigned byte value 0 to 255 at offset `index`; for every other `index` value, including a negative value, the result is `none`. |
| `bytes_slice` | `bytes_slice(b: Bytes, start: Int, end: Int, allocator: Allocator) -> Option <Bytes>` | The range rule and the emptiness rule of `text_slice` over `bytes_len(b)`; a valid range yields `some` of a fresh `Bytes` with the bytes `[start, end)` allocated through `allocator` in the enclosing region and every other range yields `none`. |
| `bytes_concat` | `bytes_concat(a: Bytes, b: Bytes, allocator: Allocator) -> Bytes` | A fresh `Bytes` of the bytes of `a` followed by the bytes of `b`, allocated through `allocator` in the enclosing region. |
| `bytes_from_text` | `bytes_from_text(t: Text, allocator: Allocator) -> Bytes` | A fresh `Bytes` holding the bytes of `t` unchanged, allocated through `allocator` in the enclosing region; the result has the byte length `text_len(t)` and no encoding validation is performed (V1.1 closure, WP-27). |
| `byte_text` | `byte_text(n: Int, allocator: Allocator) -> Option <Text>` | For `0 <= n <= 255` the result is `some(t)` where `t` is a fresh one-byte `Text` whose single byte is the unsigned value `n`, allocated through `allocator` in the enclosing region; for every other `n`, including a negative value, the result is `none`. With `text_from_bytes`/`bytes_from_text` this lets a pure-source program construct an arbitrary byte sequence, including the twelve byte values (`0xC0`, `0xC1`, `0xF5` to `0xFF`) that never occur in valid UTF-8 (V1.1 closure, WP-27/V1.2 network closure prerequisite). |
| `text_from_bytes` | `text_from_bytes(b: Bytes, allocator: Allocator) -> Text` | A fresh `Text` holding the bytes of `b` unchanged, allocated through `allocator` in the enclosing region; the result is total and byte-oriented, and no UTF-8 validation or replacement is performed: like `text_slice`, the bytes are copied as written (V1.1 closure, WP-27). |
| `bytes_eq` (operator form) | `a eq b` and `a ne b` for `a: Bytes`, `b: Bytes` | `Bool`: `eq` holds when the two byte sequences have equal length and equal bytes at every offset; `ne` is its negation. Bytes equality is total, allocates nothing and has no effect. Ordering comparisons (`lt`, `le`, `gt`, `ge`) remain Int/Float only. A lowerer emits the TIR `bytes_eq` instruction with `op` `eq` or `ne` (V1.1 closure, WP-27). |

The seven allocating primitives (`text_slice`, `text_concat`, `bytes_slice`, `bytes_concat`,
`bytes_from_text`, `text_from_bytes`, `byte_text`) take the allocator value as an explicit argument and
MUST be called inside a lexical `region` or `arena` block of §6.4; there is no implicit
default allocator, the enclosing region and the allocator identifier are recorded in
canonical TIR like the `alloc` instruction, and a call outside a region block or without
its allocator argument is rejected.

Allocator resolution for an allocating primitive (V1.1 closure, WP-27; design choice of
this artifact): when the allocator argument is an explicit allocator parameter or handle
of the enclosing function (`allocator heap: Allocator`), the allocation is performed
through that handle and is owned by that allocator, not by the lexical region block that
encloses the call; the region block does not free it at exit. The host heap handle `0` is
the process-lifetime default heap, so a `Text` or `Bytes` value allocated through an
explicit allocator parameter and returned from the function remains valid and readable by
the caller. The lexical region/arena handle is used only when the allocator identifier
names the region itself. Reason: pure-source standard-library functions such as
`std.fs.path.path_join` and the digest and HTTP serializers take an explicit allocator
parameter and return the allocated `Text`/`Bytes`; binding that allocation to an inner
lexical region would free it before the return. Reopening condition: a region-escape rule
that makes allocator-parameter allocations region-bounded.

`Int` is the 64-bit two's-complement wrapping integer recorded in TIR as `i64`. The six
bitwise primitives operate on the 64-bit pattern of their arguments and return the 64-bit
pattern interpreted again as `Int`; they are total, wrap and perform no overflow check.

| Primitive | Signature | Normative semantics |
|---|---|---|
| `int_xor` | `int_xor(a: Int, b: Int) -> Int` | Bitwise exclusive-or of the 64-bit patterns. |
| `int_and` | `int_and(a: Int, b: Int) -> Int` | Bitwise and of the 64-bit patterns. |
| `int_or` | `int_or(a: Int, b: Int) -> Int` | Bitwise or of the 64-bit patterns. |
| `int_not` | `int_not(a: Int) -> Int` | Bitwise complement of the 64-bit pattern. |
| `int_shl` | `int_shl(a: Int, shift: Int) -> Int` | Left shift of the 64-bit pattern with zero fill; bits shifted out are discarded (wrapping). The shift count is `shift` reduced modulo 64, the low 6 bits of its two's-complement 64-bit pattern. |
| `int_shr` | `int_shr(a: Int, shift: Int) -> Int` | Arithmetic (sign-propagating) right shift of the 64-bit pattern: the sign bit is replicated into the vacated high bits, so a non-negative `a` shifts with zero fill and a negative `a` keeps its sign. The shift count is `shift` reduced modulo 64 under the `int_shl` rule. |

Design choices of this section (all deterministic and total):

- **Byte-oriented text.** Text primitives index and slice bytes rather than characters;
  no character boundary or encoding validation is required of a slice. Reason: the two
  caller modules operate on ASCII paths and on byte slices; a character-indexed rule would
  add a validation dependency outside the scope of BP-Q-11. Reopening condition: a decision
  record that fixes a text encoding or a character-indexed text API.
- **`Option` for range failure.** An out-of-range index or an invalid slice range returns
  `Option` absence instead of a `Result` error value, because no diagnostic code of the
  language core exists for a range failure and `Option` is the §7.1 absence value. Reason:
  no new diagnostic code and no new error type is introduced. Reopening condition: a
  decision record that assigns a failure code to a range failure.
- **Shift count modulo 64.** A shift count of 64 or more, and any negative shift count, is
  reduced modulo 64 (the low 6 bits of the two's-complement pattern) rather than trapping
  or masking to zero. Reason: the operation is then total and deterministic for every
  `Int` argument, matching a fixed-width register shift. Reopening condition: a decision
  record that makes an out-of-range shift count an `invariant_violation` panic.
- **Arithmetic right shift.** `int_shr` sign-extends; a caller that needs a logical right
  shift uses a non-negative operand, whose sign bit is clear. Reason: sign extension is the
  two's-complement shift rule consistent with `Int` addition and multiplication.

### 4.6 Bounded iteration: recursion budget

The V1 supported subset of §19 ([DR-LDS-O14](../../docs/decisions/DR-LDS-O14.md)) has no
loop construct: iteration in V1 is function recursion through declared functions. This
section documents the recursion budget that satisfies the bounded-iteration requirement of
BP-Q-11 (design note section 4) and adds no grammar construct, no instruction kind and no
new keyword; the grammar artifact stays unchanged.

- **Recursion is the iteration form.** A function MAY call itself directly or through other
  declared functions by an ordinary `call` instruction; no tail-call guarantee, no loop
  keyword and no special iteration instruction is added by this version.
- **Recursion budget.** The compiler and the runtime MUST enforce a declared, overridable
  maximum number of simultaneously active function frames (the recursion depth budget) per
  execution. The budget in force MUST be a finite integer recorded in canonical TIR module
  metadata under `recursion_budget` as `{limit, source}`, where `source` is the closed value
  `default` or `build_profile` (the shape of the compile-time budget records of §4.2). The
  provisional default limit is 1024 active frames. The budget applies to every call,
  direct or indirect, including a call through `dispatch`.
- **Exhaustion fails closed.** A call that would exceed the limit MUST fail with a
  `resource_exhaustion` panic of [DR-LDS-O09](../../docs/decisions/DR-LDS-O09.md) (termination
  `abort`, unless the module boundary declares `unwind`), reported by a runtime check of
  kind `resource_quota` with failure behavior `panic_record` and a `runtime_check_id`
  resolvable in the module `runtime_checks` table. Exhaustion is never reported as a
  `Result` or `Option` value, and MUST NOT silently return a truncated, partial or wrapped
  value or continue execution.
- **Determinism.** The active-frame count is a deterministic function of the program and
  its inputs, and the budget check is deterministic: the same program, inputs and budget
  yield the same result on every implementation and every run, and the recorded `limit`
  is the one the execution used.

## 5. Generics and specialization

### 5.1 Selected strategy

Generic implementation strategy: **monomorphization**.

Each concrete generic instantiation receives a specialized implementation. The compiler MUST NOT silently switch to type erasure or dynamic dispatch as a code-size optimization.

### 5.2 Requirements

- Generic constraints MUST be explicit in the semantic model.
- Monomorphization MUST preserve source semantics.
- Specialization identity MUST be stable within a build.
- Self-expanding or non-terminating instantiation MUST be rejected with a diagnostic that identifies the instantiation cycle or the enforced limit.
- Three numeric caps are declared and enforced: instantiation depth per item, specializations per generic item, and a code-size/build-time cap. Each cap is overridable per build profile with a finite declared value; the caps in force are recorded in TIR metadata under `monomorphization_caps` and a cap hit is rejected with a diagnostic naming the cap and the limit (record [DR-LDS-O12](../../docs/decisions/DR-LDS-O12.md)). The provisional defaults are replaced by measured values from experiment E15 before the Stage A exit is frozen.
- Code-size growth MUST be measured and reported as a test observation on the generic-heavy corpus.
- Exceeding a cap MUST reject the build; it MUST NOT switch to type erasure or dictionary passing. Any shared-code optimization MUST be an explicit backend transformation that is declared, never silent, with semantic equivalence evidence stated under §14.

### 5.3 Open decisions

Trait/interface coherence is DECIDED by record
[DR-LDS-O04](../../docs/decisions/DR-LDS-O04.md): Rust-style orphan rule and
overlap check, empty fundamental-type list, unique impl selection per type/trait
pair, and specialization and negative impls excluded from V1 with
generation-scoped impl identity for hot reload. Compile-time evaluation limits
are DECIDED by record [DR-LDS-O11](../../docs/decisions/DR-LDS-O11.md); the
generic caps are DECIDED by record [DR-LDS-O12](../../docs/decisions/DR-LDS-O12.md).
Generic surface syntax and specialization priority remain OPEN (§19). They
require prototypes and conformance tests.

## 6. Ownership, borrowing and memory

### 6.1 Memory policy

Themis has no tracing garbage collector.

The language uses ownership and borrowing as the foundation, with explicit regions, arenas and allocators where needed.

### 6.2 Checked application code obligations

Checked application code is code accepted within the V1 supported subset. For that code (scope: the prohibitions listed in this section, exercised by §20 AC-03 and AC-10), the following MUST NOT be permitted:
- Use-after-free.
- Double free.
- Invalid aliasing of mutable memory.
- Out-of-bounds access.
- Invalid reference creation.
- Lifetime bypass.
- Data races.
- Uninitialized reads.
- Arbitrary pointer dereference without a verified contract.

Code outside the V1 supported subset inherits no guarantee from this section. The enumeration of the V1 supported subset is decided by O-14 (record [DR-LDS-O14](../../docs/decisions/DR-LDS-O14.md)) and listed in §19.1.

### 6.3 Low-level programming

Low-level programming is allowed. Checked APIs for low-level operations may expose allocation, memory layout, SIMD, atomics, system calls, FFI and hardware access.

Such APIs MUST have explicit contracts and verification evidence. A narrow TCB may contain privileged implementation code. It MUST be documented, versioned, tested and minimized.

There is no general application-level unverified `unsafe` escape hatch.

### 6.4 Regions and allocators

Allocation behavior MUST be explicit in the semantic model. Region and arena lifetimes MUST be checked. The compiler MUST reject region escape and invalid lifetime relationships.

Region and allocator syntax is DECIDED by record [DR-LDS-O06](../../docs/decisions/DR-LDS-O06.md):

- Allocation is scoped by an explicit lexical `region` or `arena` block that introduces a named region handle; the handle is local to the block and the region ends at block exit.
- A function, method or type that borrows from or allocates into a region names the region handle as a declared region parameter visible in its signature.
- Region escape is rejected statically with a stable diagnostic naming the escaping value and the region: a value, reference or handle whose region is a block's region MUST NOT be stored into a global or module static, returned past the region block, or passed to a call whose declared region parameter is an outer region.
- Every allocating operation takes an allocator value as an explicit parameter; there is no implicit default allocator and no hidden global heap allocator in V1. An allocating operation that omits its allocator argument is rejected.
- The bulk-free arena is the standard library's arena value over an explicit `arena`/`region` block that frees all allocations at block exit; it is a library type over the language region block, not a hidden global allocator.
- The region scope, handle identity and allocator argument are recorded in canonical TIR so the independent verifier can re-derive the region-escape result from TIR without trusting the compiler.

### 6.5 Checked-code boundary status

The checked-code boundary may evolve as verifier capability matures. New low-level operations MUST be admitted incrementally through explicit contracts, tests and assurance rules. Implementation difficulty alone is not sufficient reason to weaken the obligations of §6.2.

### 6.6 Lifetime parameters and elision

Lifetime syntax is DECIDED by record [DR-LDS-O05](../../docs/decisions/DR-LDS-O05.md):

- Explicit named region/lifetime parameters are the baseline for references. A reference type and any function, type or trait declaration that takes or returns a reference names the lifetime/region parameter explicitly; the named form is canonical and is what TIR records.
- Narrow mechanical elision is permitted only where inference is total and unambiguous: the restricted Rust elision cases (exactly one input reference lifetime and at most one output reference gives the output the input lifetime; a receiver-only input lifetime binds the output; the module or `static` region needs no parameter). Every other missing lifetime parameter is a compile error with a stable diagnostic.
- Elision is a surface abbreviation that expands deterministically to the named form before checking; TIR records the expanded named form.
- The lifetime syntax and its expansion rule are independent of the borrow-check algorithm. Changing or upgrading the borrow checker MUST NOT change the surface syntax or the expansion of an elided form.
- Hylo-style mutable value semantics with non-lexical binding lifetimes is a bounded experiment for value types only and MUST NOT be the core memory model or apply to reference-taking, self-referential or FFI-facing data in V1.
- The exact token spelling of the lifetime notation is fixed by the grammar artifact [THEMIS-GRAMMAR-001](../../spec/grammar/themis-grammar-v1.md) (`borrow` forms) under grammar decision O-01 (DECIDED, record [DR-LDS-O01](../../docs/decisions/DR-LDS-O01.md)) within the ASCII-only source policy (§3.2); this section fixes the syntax family and the semantic obligation only.

## 7. Error model

### 7.1 Selected strategy

Expected errors use explicit `Result<T,E>` and `Option<T>` values.

There is no implicit exception propagation. Error handling and propagation MUST be visible in source semantics and TIR.

### 7.2 Requirements

- Functions MUST declare their result type.
- Callers MUST handle or explicitly propagate result values.
- `Option<T>` represents absence, not arbitrary failure.
- `Result<T,E>` represents success or a declared failure.
- Error conversion MUST be explicit or governed by a deterministic declared conversion rule. A declared conversion rule is a statically checked relation between a source error type and a target error type, declared in the program and deterministic for a given language version. The mechanism that declares the relation is DECIDED by record [DR-LDS-O08](../../docs/decisions/DR-LDS-O08.md): a declared conversion relation expressed as a trait/interface constraint, following the coherence model of [DR-LDS-O04](../../docs/decisions/DR-LDS-O04.md) (orphan rule, overlap check, unique impl selection); checked at the conversion site; recorded in TIR as one explicit conversion node whose relation identifier enters the canonical TIR hash; no blanket implicit `From::from`; no implicit transitive chains (exactly one declared relation step between source and target); conversion applies only to failure values on the error/`None` path of `Result`/`Option`.
- Failure path handling coverage: for every `Result<T,E>` or `Option<T>` value that a function produces or receives, each branch MUST be handled explicitly or propagated explicitly; a branch that is neither handled nor propagated MUST be rejected at compile time. Failure paths MUST be represented in control-flow analysis.
- Result propagation syntax is DECIDED by record [DR-LDS-O07](../../docs/decisions/DR-LDS-O07.md): a postfix propagation operator is accepted only on `Result<T,E>` and `Option<T>` operands inside a function whose declared result type matches the propagated operand; the operator desugars in TIR to an explicit match whose failure branch returns via exactly one named conversion node (node kind `convert` with the relation identifier recorded) and records a failure path for every branch; the operator is not accepted on `ControlFlow`, `Poll` or any other type in V1. The exact ASCII token spelling follows the grammar decision O-01 (DECIDED, record [DR-LDS-O01](../../docs/decisions/DR-LDS-O01.md); [THEMIS-GRAMMAR-001](../../spec/grammar/themis-grammar-v1.md)) within the ASCII-only source policy (§3.2).

Panic or process termination is reserved for violated internal invariants or unrecoverable runtime faults. It MUST NOT be used as ordinary application error handling.

- Panic and termination semantics is DECIDED by record [DR-LDS-O09](../../docs/decisions/DR-LDS-O09.md): a closed panic classification of exactly three classes (invariant violation, resource exhaustion, explicit abort); abort is the default termination behavior, runs no destructors and releases no linear value or capability, and resource release falls to the host/OS; unwind is only an explicit opt-in boundary contract declared at a module, entry point, FFI boundary or panic-safety boundary; panic is never reachable from ordinary `Result`/`Option` handling and never shares that channel; on the panic path no destructor cleanup is promised for linear values or capabilities; a panic site reachable while a linear value or capability is live is a compile-time error (strict option b, the declared-leak variant is rejected); every panic site and runtime check carries a declared termination behavior and a traceable identifier; a program that mixes abort and unwind across a module or FFI boundary is rejected at load time.
- The ASSUR §5.1 "statically knowable resource cleanup paths" obligation depends on the O-09 declaration: cleanup paths are knowable only for normal return and declared unwind opt-in boundaries, and the abort path releases nothing. ASSUR is not changed by this document; the obligation is recorded in the O-09 decision record.

## 8. Effects and capabilities

### 8.1 Explicit effects

Functions and operations MUST declare or infer effects under deterministic rules. The semantic representation MUST record effects even when source syntax uses inference.

Effect inclusion rule: the declared effect set of a function MUST include every effect of every operation reachable through its call paths unless the effect is discharged by a declared capability contract. A call whose callee requires an effect that is not included in the caller's declared effect set MUST be rejected.

Effect categories include:
- Memory mutation.
- Filesystem access.
- Network access.
- Process control.
- Time and clock access.
- Randomness.
- Logging and tracing.
- External device access.
- Environment access.
- Synchronization and task control.

### 8.2 Capabilities

Effects and authority are related but distinct. A capability is an explicit authority value that authorizes a declared effect. Capability grants MUST originate at a declared boundary (a module boundary, a program entry point or an explicit grant operation) and MUST be passed explicitly; there is no ambient authority.

The capability grant, attenuation and revocation model is DECIDED by record [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md):

- **Capabilities are linear values passed explicitly.** A capability is consumed exactly once, cannot be duplicated and cannot be acquired from thin air; there is no ambient authority and no implicit privileged operation.
- **Every grant originates at a declared boundary.** The origin grant is traceable through a derivation record recorded in canonical TIR and re-derivable by the independent verifier.
- **Attenuation mints a new capability and records its parent link and a rights subset.** The rights of a derived capability are a subset of the parent's rights and never a superset; the derivation chain is traceable to the origin grant. Implicit narrowing, implicit re-acquisition and rights widening are rejected.
- **Revocation is lexically scoped.** A capability does not outlive the lexical region/scope that granted it; region escape is rejected (§6.4). Runtime revocation on the derivation tree is post-V1 and is not part of V1.
- **Process control, FFI and devices are granted only as non-attenuable root grants with an audit marker.** A derived capability of such a root grant is rejected, and a root grant of these three classes without an audit marker is rejected. Capability safety ends at the host boundary: once such a root grant is legitimately held, native code or a subprocess is outside the in-language sandbox.
- **Interaction with O-09.** A capability value is a linear value: on the panic path no destructor cleanup and no revocation is promised, and a panic site reachable while a capability value is live is a compile-time error ([DR-LDS-O09](../../docs/decisions/DR-LDS-O09.md)).
- **Effect sets remain explicit with call-site inclusion; no handler is added.** An operation that requires an effect outside the caller's declared effect set is rejected (§8.1), and an operation that requires a capability not present on the call path is rejected.

A function that requires a capability MUST declare the requirement in its canonical semantics. An access that requires a capability not present on the call path MUST be rejected. No hidden network, filesystem, process or privileged operation is permitted.

**Grant capability parameter requirements (grammar v1.2, V1.1 closure WP-27).** A `grant`
capability parameter of a function or trait signature MAY carry the annotation
`requires RIGHT (, RIGHT)*`, where each RIGHT is a unique member of the closed rights set
`read`, `write`, `call`, `attenuate` and the canonical form lists the rights in that fixed
order. An annotated grant parameter declares the rights a boundary must supply for the
function; an unannotated grant parameter keeps the full rights set. The annotation is
rejected with `SYN-UNEXPECTED-TOKEN` on any parameter that is not a grant capability
parameter, with `SYN-INVALID-CAPABILITY-RIGHT` for a right outside the closed set and
with `SYN-DUPLICATE-RIGHT` for a repeated right.

- **Static right check.** A call to a function whose grant capability parameter declares
  `requires RIGHT, ...` is statically accepted only when the caller holds a live
  capability value for that capability that carries every required right (a capability
  value holds only the rights it was granted or attenuated to). A call through a live
  attenuated read-only value to an operation that `requires write` or `requires call` is
  rejected with `CAP-RIGHT-ABSENT`; the rule is static and is never downgraded to a runtime
  check. A function with no capability on the call path is rejected with `CAP-ABSENT` as
  before. Reason: the closed rights set of DR-LDS-O13 already carries the attenuation
  subset rule; operation-level requirements make the read-only attenuated refusal of the
  standard library (for example a write operation reached with a `{ read }`-attenuated
  filesystem or network capability) statically decidable. Reopening condition: a decision
  record that assigns rights per class or per operation outside the annotation.
- Canonical TIR records the required right list of every annotated grant argument under
  the function argument's `requires` field (schema 0.0.9); the independent verifier can
  re-derive the static right obligation from TIR.

TIR MUST record an analysis coverage marker that distinguishes "capability absent" from "capability analysis partial" (§15), plus the derivation record, rights subset, parent link and root-grant audit marker of every capability.

## 9. Functions, modules and interfaces

Functions MUST have explicit parameter and result types in canonical semantics. Visibility, mutability, effects and capability requirements MUST be represented.

Modules MUST have stable identities independent of display names. Public interfaces MUST have versioned semantic and ABI contracts.

The language MUST support deterministic dependency resolution and explicit imports. Implicit global dependency injection is prohibited.

## 10. Concurrency and asynchronous execution

The language MUST support multicore concurrency.

Checked code (scope: the §6.2 obligations applied to the verified concurrency subset declared under §19) MUST prevent data races through ownership, borrowing, synchronization and capability rules. Test observations at finite sampling do not establish absence of data races; a race-freedom claim rests on static analysis or proof within the declared subset.

The concurrency model MUST define:
- Task creation and ownership.
- Shared-state access.
- Atomic operations and memory ordering.
- Cancellation semantics.
- Resource cleanup on cancellation.
- Failure propagation.
- Deadlock and starvation observability.

Implicit concurrency is prohibited. Creating a task or thread MUST be explicit in semantics.

### 10.1 Structured task scope and cancellation

Task syntax is DECIDED by record [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md):

- One structured scope/task-group construct is the only task-creation form in the verified subset. A child task is spawned explicitly inside the scope block; there is no other task-creation form in checked code.
- Scope exit joins every child task: a child handle is owned by the scope and MUST NOT escape the scope block.
- The failure policy and the timeout are declared in the scope's syntax, not as runtime configuration; omitting either is rejected with a stable diagnostic.
- Cancellation is cooperative, requested only through an explicit cancellation token threaded through the declared effect set and capability set, and delivered only at declared cancellation checkpoints; each checkpoint is an explicit control-flow edge with language-defined cleanup of locals and linear-value handling consistent with [DR-LDS-O09](../../docs/decisions/DR-LDS-O09.md). There is no implicit cancellation, no asynchronous preemption and no implicit detach.
- Detached tasks are excluded from the verified subset; a task that must outlive a lexical scope is admitted only through a declared unverified boundary recorded in the TCB or through a reified named scope object with a declared handle, failure policy, timeout and cancellation token. Long-lived agent tasks and hot-reload may use a reified named scope so that the reachability rule of [THEMIS-ARCH-LANG-001 §11.3](../../spec/architecture/themis-architecture-spec.md) can enumerate every task that can reach a generation.
- The scope tree, join points and cancellation-checkpoint edges are recorded in canonical TIR so the independent verifier and control-flow analysis can re-derive them without trusting the compiler.
- The exact ASCII token spelling of the scope, spawn, failure-policy, timeout and checkpoint forms follows the grammar decision O-01 (DECIDED, record [DR-LDS-O01](../../docs/decisions/DR-LDS-O01.md); [THEMIS-GRAMMAR-001](../../spec/grammar/themis-grammar-v1.md)) within the ASCII-only source policy (§3.2).

### 10.2 Memory model and two-tier atomic ordering

The V1 memory model, the atomic ordering set and the verified concurrency subset are DECIDED by record [DR-LDS-D04](../../docs/decisions/DR-LDS-D04.md):

- The memory model is a repaired axiomatic model of the RC11 family; the original C++11 axioms are excluded. The model identity and version are recorded in the TCB manifest.
- DRF-SC is the contract: race-free verified code is sequentially consistent, and any racy access to non-atomic data is rejected at compile and verification time rather than given semantics.
- Ordering is two-tier. The safe application subset admits exactly `SeqCst`, `Acquire`, `Release` and `AcqRel`. `Relaxed` is opt-in only, only inside a declared low-level subset whose operations declare the model, ordering and contract with litmus and model-check evidence. The full C++11 ordering set is not exposed directly in the verified subset, and standalone fence operations belong to the low-level subset only when admitted with evidence.
- TIR records the ordering of every atomic operation and the synchronization identity of every synchronization operation.

### 10.3 Aliasing model, references and task-boundary classification

Aliasing and cross-task classification are DECIDED by record [DR-LDS-D04](../../docs/decisions/DR-LDS-D04.md):

- The aliasing model for low-level operations is the **Tree Borrows** family; the exact model and version are named in the TCB manifest, and every low-level operation declares the model it is checked against. Optimizer aliasing assumptions are aligned with the declared model per pass, and each foreign function carries a contract for what the model assumes across the boundary.
- Shared references are immutable unless the pointee type carries a declared interior-mutability marker with its own synchronization contract; unique references are exclusive.
- A value crosses a task boundary only when a declared `Send`/`Sync`-like classification admits it; the classification is recorded and re-derivable by the independent verifier from TIR.
- Evidence is labelled by kind: static verification or proof for race-freedom and DRF-SC claims within the declared model and scope; bounded model checking (GenMC-style, loom-style) and dynamic checks (Miri, ThreadSanitizer) are test evidence only.

The exact async surface syntax beyond the scope family above and the concrete task runtime implementation remain OPEN (§19).

## 11. Standard library requirements

The standard library MUST provide core primitives for:
- Core types and collections.
- Memory and allocators.
- Synchronization and tasks.
- Time and clocks.
- Filesystem.
- Process and OS interfaces.
- Cryptography.
- Logging and tracing.
- Testing and introspection.
- Networking and HTTP.

HTTP is a standard-library capability, not exclusively a third-party framework.

The network library SHOULD be layered:
- Transport: TCP, UDP, TLS, DNS.
- Protocol: HTTP, WebSocket and codecs.
- Framework: routing, middleware, server lifecycle.
- Agent SDK: structured tools, typed inputs and capability policies.

Network APIs MUST expose streaming, cancellation, timeouts, pooling, body limits, certificate verification by default and graceful shutdown.

This section states language-level requirements for the standard library. The initial implementation profile, including which clusters are delivered in V1 and which are deferred to later releases, is recorded by the Architecture Specification; delivery phasing is not fixed by this section.

## 12. Runtime evolution

The language semantics MUST support versioned modules and explicit compatibility contracts.

The runtime architecture distinguishes:
- Hot-load: load a new module while the process runs.
- Hot-reload: redirect future calls to a replacement implementation.
- Hot-swap: replace the runtime generation.

Code MUST NOT be unloaded while any stack frame, callback, thread or function reference can still execute it. State migration MUST use explicit versioned contracts.

Process-generation replacement and rollback are runtime architecture concerns. Rollback cannot reverse arbitrary external side effects; applications must use transactions, idempotency, durable logs or compensation where required.

The delivery phasing of these runtime-evolution levels relative to the initial implementation profile is recorded by the Architecture Specification; this section defines semantics that apply when a level is implemented.

## 13. Agent-native tooling

The toolchain MUST expose typed operations for:
- Semantic symbol lookup.
- Definition and reference navigation.
- Call graph and dependency inspection.
- Effect and capability inspection.
- Contract inspection.
- Ownership and lifetime inspection.
- Typed source transformations.
- TIR queries and patches.
- Test and verifier invocation.
- ABI and semantic diff.
- Runtime introspection.
- Documentation and translator report generation.

Agents SHOULD use stable symbol IDs for transformations rather than relying only on textual search and replacement.

Diagnostics MUST be structured, emitted against a versioned machine-readable diagnostics schema, and include stable code, severity, category, source location, semantic subject, expected and actual values, relevant constraints and machine-readable remediation where available. A single versioned JSON diagnostics schema is the source of truth and every other view is a projection of it (record [DR-LDS-D12](../../docs/decisions/DR-LDS-D12.md)). The schema carries `schema_version` and a versioned, additive-only registry of stable diagnostic codes; every diagnostic MUST carry a `code` from the registry. `severity` is the closed enumeration `{error, warning, info, hint}` and `category` is a closed enumeration defined by the registry. Every diagnostic carries a source range (file, byte offsets, line and column), a semantic subject (symbol ID), `expected` and `actual` values, `constraints`, `related` diagnostics, a structured `remediation` `{span, replacement, applicability}` where a fix exists, and a `rendered` text view governed by TCTL (§14). The `applicability` enumeration is `{MachineApplicable, MaybeIncorrect, HasPlaceholders, Unspecified}`; only a `MachineApplicable` edit may be applied automatically by the agent repair loop. Golden snapshot tests MUST be keyed by the stable diagnostic code. LSP 3.17 and SARIF 2.1.0 projections are lossless adapters of the internal schema. A model-generated hint MUST NOT be the primary remediation surface; remediation comes from the structured fields and a registry entry per code.

## 14. TCTL boundary

Themis Controlled Technical Language (TCTL), inspired by ASD-STE100, governs specifications, diagnostics, API documentation, agent instructions, operational messages and human-facing translator reports.

TCTL does NOT constrain ANS source syntax.

One term has one meaning. This specification uses the terms fixed in §0.1: semantic fact, proof, static analysis, test observation, assumption, effect, capability, borrowing and region.

Evidence categories are distinct and MUST NOT be presented as substitutes for one another:
- A semantic fact records a property of the program in TIR; it is not evidence that the property holds.
- A proof is a machine-checkable derivation produced by a named proof checker, valid within stated assumptions and scope.
- A static analysis is a compile-time or verifier-time computation within a stated scope; its result can be conservative and is not a proof.
- A test observation is a recorded result of executing a named corpus, seed and configuration; it does not establish a universal property and is not a proof or a static analysis result.
- An assumption is a declared condition not discharged within verification scope; it is not evidence and MUST be reported as an assumption.

Adjectives that assert a quality without a scope MUST NOT be used in normative statements, diagnostics, API documentation or reports. A quality claim MUST name the property, the subset or scope to which it applies, and the kind of evidence (proof, static analysis, test observation or assumption) that supports it. Terms such as "safe", "secure", "fast" or "complete" require such a scope and evidence.

The terminology registry is maintained under the Translation Specification's authority; this section does not define registry content or translation report schema.

## 15. Canonical TIR requirements

The TIR schema, its canonical serialization and its versioning are owned by the Architecture Specification. This section defines only the semantic obligations that a conforming TIR MUST satisfy for programs accepted under this specification; it does not define the TIR schema.

TIR MUST be:
- Versioned.
- Backend-independent.
- Typed.
- Deterministic and canonicalizable.
- Machine-readable.
- Suitable for independent verification.
- Rich enough to preserve source semantics without loss.

TIR MUST preserve:
- Stable symbol IDs.
- Types and generic instantiations.
- Control and data flow.
- Ownership, borrowing and lifetimes.
- Effects and capabilities, including analysis coverage markers that distinguish "capability absent" from "capability analysis partial" and "effect absent" from "effect analysis partial".
- Contracts and invariants.
- Error and failure paths.
- Concurrency semantics.
- Resource acquisition and release.
- Source maps and provenance.
- Verification status and evidence references.

TIR is not merely serialized syntax or an AST dump. A source-to-TIR transformation that loses behavior MUST fail.

Any TIR hash used by other specifications or tooling MUST be computed over the canonical TIR serialization defined by the Architecture Specification, including the canonicalization version and the TIR schema version. Until the TIR serialization format and hash algorithm are fixed (§19), claims that depend on a TIR hash MUST record the hash algorithm reference and are provisional.

## 16. Compiler and backend conformance

LLVM is the initial native backend for bootstrap and ARM64 support. LLVM is an implementation backend, not the language specification.

The compiler pipeline MUST preserve language semantics. Critical transformations SHOULD use translation validation, differential testing or proof techniques. Any transformation not covered by a validation mechanism remains in the TCB. The V1 preservation mechanism for critical passes and the resulting TCB composition are decided by D-05 and D-06 (records [DR-ARCH-D05](../../docs/decisions/DR-ARCH-D05.md), [DR-ASR-D06](../../docs/decisions/DR-ASR-D06.md)).

The compiler host language, the bootstrap strategy and LLVM version pinning are decided by D-11 (record [DR-ARCH-D11](../../docs/decisions/DR-ARCH-D11.md)).

A future custom backend MAY replace LLVM if it conforms to the same language and TIR semantics.

Native execution is the primary path. A verified VM may be used for dynamic execution, isolation and rapidly changing modules. The VM MUST preserve the same language semantics.

Preservation claims MUST state their scope and their evidence kind under §14.

## 17. Illustrative semantic examples

The following examples are illustrative only. They do not freeze ANS punctuation or grammar.

```text
FUNCTION transfer
  INPUT account: MutableReference<Account>
  INPUT amount: Money
  OUTPUT Result<Unit, TransferError>
  EFFECT memory.mutate

  IF amount <= Money.zero
    RETURN Error(TransferError.InvalidAmount)
  END

  CALL account.withdraw(amount)
  RETURN Success(Unit)
END
```

Negative example — this program MUST be rejected by the type and ownership rules of §4.3 and §6.2:

```text
FUNCTION bad_mutate
  INPUT account: Reference<Account>
  INPUT amount: Money
  OUTPUT Unit

  CALL account.withdraw(amount)
END
```

The call in the negative example mutates through a shared reference. A conforming type checker MUST reject it before execution.

The final syntax MUST be selected by agent-generation and parser experiments (§19).

## 18. Decisions register

| ID | Decision | Status | Value |
|---|---|---|---|
| L-01 | Primary audience | DECIDED | AI agents |
| L-02 | Human readability of source | DECIDED | Not required |
| L-03 | Source character set | DECIDED | ASCII-only in V1 |
| L-04 | Exotic Unicode syntax | DECIDED | Prohibited |
| L-05 | Exact punctuation allowlist | DECIDED | 13-token ASCII set `( ) { } , : = -> . [ ] < >`; angle brackets only in type position; operators are reserved words (record DR-LDS-O01) |
| L-06 | Canonical representation | DECIDED | Versioned TIR |
| L-07 | Native backend | DECIDED | LLVM bootstrap |
| L-08 | Execution model | DECIDED | Native primary, verified VM for dynamic execution/isolation |
| L-09 | Memory model | DECIDED | Ownership, borrowing, regions and explicit allocators |
| L-10 | Garbage collection | DECIDED | No tracing GC |
| L-11 | Generics | DECIDED | Monomorphization |
| L-12 | Error model | DECIDED | Explicit Result and Option |
| L-13 | Syntax philosophy | DECIDED | Hybrid semantics; surface grammar optimized for agents |
| L-14 | Type system | DECIDED | Strong and static |
| L-15 | Type inference | DECIDED | Compile-time |
| L-16 | Mutability | DECIDED | Immutable by default |
| L-17 | Effects | DECIDED | Explicit effect system |
| L-18 | Low-level programming | DECIDED | Allowed |
| L-19 | General unsafe escape hatch | DECIDED | Prohibited for application code |
| L-20 | TCTL | DECIDED | Applies to technical language and review output, not ANS |

The status cell of each row is fixed to DECIDED or OPEN. The 20 rows above carry the values of the previous draft register without change: no row is silently added, removed or changed by this version. A DECIDED row changes only through a new version of this specification with updated compatibility records (§0.2). A proposal that would change a DECIDED value is recorded under §19 as an OPEN item, not in this register. The Documentation Index records cross-document decisions and the authoritative open-decision register; this register remains the language-domain decision register.

## 19. Open decisions and required experiments

The following decisions remain OPEN. Each item names the specification that owns it. Items owned by another specification are listed here because §20 acceptance criteria in this document depend on them. Resolving an OPEN item MUST NOT change a DECIDED row in §18; changing a DECIDED value requires a new version of this specification (§0.2).

### 19.1 Language semantics (owner: Language Design, THEMIS-LANG-LDS-001)

- Exact source grammar and punctuation allowlist — DECIDED by record [DR-LDS-O01](../../docs/decisions/DR-LDS-O01.md): the selected V1 grammar is candidate C2 `kw-record-delimited` (Family 1), published as [THEMIS-GRAMMAR-001](../../spec/grammar/themis-grammar-v1.md) under `spec/grammar/`, with the 13-token ASCII punctuation allowlist `( ) { } , : = -> . [ ] < >` and word operators; the selection is provisional on Stage 0 syntax metrics and final selection carries to O-15 semantic verification.
- Canonical identifier naming policy — DECIDED by record [DR-LDS-O02](../../docs/decisions/DR-LDS-O02.md): canonical V1 source writes every identifier in flat `lower_snake_case` (`[a-z][a-z0-9]*(_[a-z0-9]+)*`) for every identifier kind (module, function, field, parameter, local, variant, capability, record, enum, trait, generic parameter, const); the lexical `IDENT` terminal keeps the case-sensitive regex `[A-Za-z][A-Za-z0-9_]*` with the keyword and reserved excluded word exclusions; fallback `N2_kind_case`; recorded in the grammar artifact version 0.0.23.
- Text literal escape form for non-ASCII content under the ASCII-only source policy (§3.2) — DECIDED by record [DR-LDS-O03](../../docs/decisions/DR-LDS-O03.md): `STRING` literals use the `u{HEX}` escape form (uppercase hex, 1 to 6 digits, no leading zeros, Unicode scalar value); printable ASCII 0x20 to 0x7E except the double quote and the trigger `u{` is literal; literal `u{` is written `u{75}{`; no backslash escape exists; `SYN-INVALID-ESCAPE` reports a malformed `u{...}`; fallback `E3_u_angle`; recorded in the grammar artifact version 0.0.23.
- Trait/interface and coherence model — DECIDED by record [DR-LDS-O04](../../docs/decisions/DR-LDS-O04.md): Rust-style coherence for V1 with the orphan rule (an impl is valid only if the trait or at least one type in the impl is local) and an overlap check; the fundamental-type list is empty and closed; specialization (RFC 1210) and negative impls are excluded from V1; unique impl selection per type/trait pair is an invariant; impl identity carries the generation ID so a reload that would create overlap is rejected at load time ([DR-ARCH-D13](../../docs/decisions/DR-ARCH-D13.md)).
- Lifetime syntax — DECIDED by record [DR-LDS-O05](../../docs/decisions/DR-LDS-O05.md): explicit named region/lifetime parameters are the baseline for references; narrow mechanical elision only in the total, unambiguous restricted Rust cases; elision expands to the named form before checking and TIR records the named form; syntax and expansion are independent of the borrow-check algorithm; Hylo-style mutable value semantics is a bounded value-type experiment only.
- Region and allocator syntax — DECIDED by record [DR-LDS-O06](../../docs/decisions/DR-LDS-O06.md): explicit lexical `region`/`arena` blocks with a named region handle visible in signatures; static rejection of region escape (no global storage, no return past the region, no outer-region argument); an allocator value passed explicitly to every allocating operation with no implicit default allocator; bulk-free arena as the standard-library arena over an explicit region block; region and allocator obligations recorded in TIR for independent re-derivation.
- Result propagation syntax — DECIDED by record [DR-LDS-O07](../../docs/decisions/DR-LDS-O07.md): postfix propagation operator accepted only on `Result<T,E>` and `Option<T>` operands inside a function whose declared result type matches; TIR desugars to an explicit match with exactly one named conversion node on the failure path and a failure-path record per branch; no propagation operator on `ControlFlow`, `Poll` or other types in V1; exact ASCII token spelling stays with grammar decision O-01 (DECIDED, record [DR-LDS-O01](../../docs/decisions/DR-LDS-O01.md); [THEMIS-GRAMMAR-001](../../spec/grammar/themis-grammar-v1.md)) under L-03.
- Error conversion mechanism (interface/trait constraint or explicit conversion table, §7.2) — DECIDED by record [DR-LDS-O08](../../docs/decisions/DR-LDS-O08.md): a declared conversion relation expressed as a trait/interface constraint under the coherence model of DR-LDS-O04, checked at the conversion site and recorded in TIR as one explicit conversion node whose relation identifier enters the canonical TIR hash; no blanket implicit `From::from`; no implicit transitive chains; conversion applies only to the failure path.
- Panic and termination semantics — DECIDED by record [DR-LDS-O09](../../docs/decisions/DR-LDS-O09.md): a closed panic classification of exactly three classes (invariant violation, resource exhaustion, explicit abort); abort is the default termination behavior; unwind only as a declared opt-in boundary contract; panic never reachable from ordinary `Result`/`Option` handling; no destructor cleanup promised for linear values or capabilities on the panic path; a panic site reachable while a linear value or capability is live is a compile-time error (strict option b); every panic site and runtime check carries a declared termination behavior and a traceable identifier; mixing abort and unwind across a module or FFI boundary is rejected at load time; the ASSUR §5.1 cleanup-path obligation is referenced in the record without editing ASSUR.
- Async and task syntax — DECIDED by record [DR-LDS-O10](../../docs/decisions/DR-LDS-O10.md): one structured scope/task-group construct is the only task-creation form in the verified subset, with explicit child spawn inside the scope block, join at scope exit, failure policy and timeout declared in syntax, cooperative cancellation through an explicit token threaded in effects/capabilities and delivered only at declared cancellation checkpoints, detached tasks excluded (long-lived tasks require a declared unverified boundary or a reified named scope object; long-lived agent tasks and hot-reload may use a reified named scope per ARCH §11.3), and the scope tree recorded in TIR; exact token spelling stays with grammar decision O-01 (DECIDED, record [DR-LDS-O01](../../docs/decisions/DR-LDS-O01.md); [THEMIS-GRAMMAR-001](../../spec/grammar/themis-grammar-v1.md)) under L-03.
- Compile-time evaluation limits — DECIDED by record [DR-LDS-O11](../../docs/decisions/DR-LDS-O11.md): declared, overridable budgets for recursion/expansion depth, type length and const-eval step/fuel (provisional defaults 128, 1048576 and 1000000 steps until experiment E15); cycles rejected with a diagnostic naming the cycle or the limit; limits in force recorded in TIR metadata under `compile_time_budgets`; no Turing-complete type-level computation and no impl-generating macro.
- Generic specialization limits and the numeric specialization or code-size cap (§5.2) — DECIDED by record [DR-LDS-O12](../../docs/decisions/DR-LDS-O12.md): monomorphization stays the V1 strategy with three declared, overridable caps (instantiation depth per item, specializations per generic item, code-size/build-time cap; provisional defaults 128, 1024, 67108864 bytes and 300 seconds until experiment E15), recorded in TIR metadata under `monomorphization_caps`; a cap hit is a diagnostic and never switches to erasure or dictionary passing; shared-code reduction is an explicit backend transform with equivalence evidence under §14.
- Capability grant, attenuation and revocation model (§8.2) — DECIDED by record [DR-LDS-O13](../../docs/decisions/DR-LDS-O13.md): capabilities are linear values passed explicitly with no ambient authority; attenuation mints a new capability recording the parent link and a rights subset (seL4-style derivation record traceable to the origin grant); revocation is lexically scoped in V1 and runtime revocation on the derivation tree is post-V1; process control, FFI and devices are granted only as non-attenuable root grants with an audit marker; interaction with DR-LDS-O09: a capability value is a linear value and a panic site reachable while it is live is a compile-time error; effect sets stay explicit with call-site inclusion and no handler is added.
- V1 supported subset feature list, which defines the supported subset used by §20 AC-03, AC-10 and AC-14 — DECIDED by record [DR-LDS-O14](../../docs/decisions/DR-LDS-O14.md). The closed V1 subset has a closed keyword and operator set; ownership, move and named-region borrowing; lexical region and arena with an explicit allocator value; linear resources; one structured scope; two-tier atomics; one declared aliasing model of the Tree Borrows family; explicit effect sets, linear capabilities and boundary grants; bidirectional checking with local HM inference inside function bodies and boundary annotations; generics and traits with Rust-style coherence; bounded const evaluation; and module, lifecycle and generation constructs (stable module ID, generation ID, versioned export table, dispatch indirection, reachability fail-closed). Excluded from V1: implicit conversions, user-defined operators and overload precedence, macros, abbreviations, refinement and dependent types, type-level programming, specialization, negative impls, user-defined effect handlers, row-polymorphic or Boolean effect inference, IFC labels and detached tasks.
- Agent benchmark pass thresholds: metric set, corpus, seeds and baseline for §20 AC-12 — DECIDED by record [DR-LDS-O15](../../docs/decisions/DR-LDS-O15.md): the metric set is the eight metrics of [THEMIS-BENCH-001](../../spec/benchmark/themis-benchmark.md) §4 and §6.3; the corpus is the sealed harness corpus `v1` (24 tasks: `unit_level` 8, `repository_level` 6, `contamination_free_contest` 5, `terminal_agentic` 5) at hash `0be5c9931ca3ba9249f001c7d961ceb393f35533cb9a17fbd7d4b3d4850cee3d`; the fixed seeds are `1`, `2` and `3` in seed manifest `v1` at hash `5f7aba63bf1dd1cdcf0a39fa57cce5f196066aec7a4a958c3858ef9eb3a5be22`; the baseline is the seed-1 run `report-seed-1-arm-both` at `report_content_hash` `b1f599bd4e30fb8ce4347d7fd178726b737907d4cadec357603d6fad8e210aa4` under [DR-LDS-O15](../../docs/decisions/DR-LDS-O15.md) revision 2, whose oracle pins are TIR schema 0.0.9 and verifier ruleset `themis-verify.obligations.v3` 0.2.0 (seed-2 `report_content_hash` `db49608f38829559d4b7699cc175bfc5481c5edd73eed47bf8eb7a01ca88ffcc` and seed-3 `530b977e160eca76e373411a72792679e173d88712789d04da6601874461d1c8`); and the eight pass thresholds are `first_pass_parse_rate` `ge` 0.875, `first_pass_verification_success` `ge` 0.75, `generation_tokens` `le` 60.0, `context_size` `le` 800.0, `repair_iterations` `le` 0.25, `regression_rate` `le` 0.0, `build_time` `le` 5.0 and `verification_cost` `le` 5.0, evaluated on the candidate arm (`cold_start_arm` in the closed two-arm report schema version 1.0; `model_runner_arm` in report schema version 2.0, whose recorded baseline is the deterministic built-in stub and not a real-model baseline) with `syntax_reference_arm` as the reference baseline. The recorded seed-1 baseline meets 8 of 8 rows on the reference arm `syntax_reference_arm` and 8 of 8 rows on the candidate proxy arm `cold_start_arm` (the candidate arm also meets 8 of 8 rows at seeds 2 and 3), so the recorded AC-12 outcome is `pass`; the GATE-06 gate verdict is recorded by the gate process in the build plan.

### 19.2 Cross-specification items referenced by this document

- TIR serialization format (owner: Architecture, THEMIS-ARCH-LANG-001).
- TIR hash algorithm and canonical hash input, including canonicalization version and schema version (owner: Architecture).
- Themis VM bytecode format (owner: Architecture).
- V1 memory model, atomic ordering set and verified concurrency subset (owner: Architecture; verification obligations under Assurance, THEMIS-ASSURANCE-SPEC-001) — DECIDED by record [DR-LDS-D04](../../docs/decisions/DR-LDS-D04.md): a repaired RC11-style axiomatic model with the DRF-SC contract (race-free verified code is sequentially consistent; racy non-atomic access is rejected, not given semantics); two-tier ordering (safe subset `SeqCst`/`Acquire`/`Release`/`AcqRel`; `Relaxed` opt-in only in a declared low-level subset with litmus/model-check evidence); the Tree Borrows aliasing family named with model and version in the TCB; shared references immutable unless a declared interior-mutability marker and unique references exclusive; Send/Sync-like classification at task boundaries; evidence labelled by kind with Miri/loom/GenMC/TSan as test evidence only.
- V1 compiler preservation mechanism (translation validation or differential execution) and resulting TCB composition (owner: Architecture; TCB reporting under Assurance).
- Compiler host language, bootstrap strategy and LLVM version pinning (owner: Architecture).
- V1 delivery scope for standard-library clusters (networking, HTTP, WebSocket, cryptography) and runtime-evolution levels (hot-load, hot-reload, hot-swap) relative to the initial implementation profile (owner: Architecture).
- Diagnostics schema version, severity and category enumerations and registry of stable diagnostic codes (owner: Language Design; §13) — DECIDED by record [DR-LDS-D12](../../docs/decisions/DR-LDS-D12.md): one versioned JSON diagnostics schema is the source of truth with a closed `severity` enumeration, a closed `category` enumeration, an additive-only code registry, graded remediation applicability and lossless LSP 3.17 and SARIF 2.1.0 adapters.
- Machine-readable format and storage location of decision records (owner: Documentation Index).

### 19.3 Decision record requirements

Each open decision MUST have a decision record containing:
1. Stable decision record ID.
2. Competing alternatives.
3. Test corpus.
4. Agent task benchmark.
5. Parser/compiler/verifier implementation cost.
6. Correctness analysis, stated as a proof, a static analysis or a test observation with its scope.
7. Evidence link and conformance test IDs.
8. The owning specification and the §20 items the decision blocks.

## 20. V1 acceptance criteria

A V1 language prototype is acceptable only when every criterion in the table below passes with the stated check types and oracle output.

| ID | Criterion | Check types | Oracle and evidence |
|---|---|---|---|
| AC-01 | Grammar is deterministic and has conformance tests | conformance, positive, negative, fuzz | Published grammar artifact under `spec/grammar/` ([THEMIS-GRAMMAR-001](../../spec/grammar/themis-grammar-v1.md)) and suites under `tests/grammar/`: every valid input has exactly one parse, ambiguous inputs have one parse, and malformed inputs are rejected with a structured diagnostic. The grammar artifact is published; the `tests/grammar/` suites remain to be implemented in Stage A. |
| AC-02 | Type checking is static and deterministic | conformance, positive, negative | Two runs on the same input produce identical diagnostic code sets; the negative suite rejects each ill-typed fixture before execution. |
| AC-03 | Ownership and borrowing reject invalid programs in the V1 supported subset | negative, mutation | Compile-fail corpus with at least one fixture for each prohibition in §6.2; every mutation of an ownership or borrowing rule makes the matching fixture fail the suite; the supported subset list under §19 is closed. |
| AC-04 | Effects and capabilities are represented and checked | negative, differential | Effect and capability negative corpus: a callee effect outside the caller's declared effect set is rejected (§8.1), an access without the required capability on the call path is rejected (§8.2), and TIR records effect sets and capability analysis coverage markers. |
| AC-05 | Generic monomorphization is deterministic | conformance, negative | Two builds of the same input produce identical specialization identities and identical canonical TIR once the TIR serialization decision is fixed; non-terminating or self-expanding instantiation is rejected with a diagnostic identifying the cycle or enforced limit. |
| AC-06 | Result and Option handling is explicit | negative, conformance | No source syntax provides implicit exception propagation; every Result or Option branch is handled or explicitly propagated (§7.2); TIR contains failure-path records for each branch. |
| AC-07 | TIR preserves all supported semantics | conformance, differential | ANS-to-TIR-to-ANS round-trip corpus preserves behavior and symbol IDs; native execution agrees with the reference evaluator on the shared corpus. |
| AC-08 | Diagnostics are structured and stable | conformance, positive | Every diagnostic validates against the versioned diagnostics schema; severity and category values are members of the declared enumerations; codes exist in the registry; golden snapshots keyed by stable code match across repeated runs. |
| AC-09 | Native ARM64 execution works on macOS | positive, differential | End-to-end suite on macOS ARM64 passes; native results equal VM and reference-evaluator results on the shared corpus. |
| AC-10 | Verifier integration rejects invalid TIR independently | fuzz, negative | Bounded TIR decoder fuzz runs with no crash or hang; TIR that is malformed or non-canonical is rejected by the verifier without trusting compiler output; the supported subset list under §19 is closed. |
| AC-11 | Canonical TIR serialization and TIR hash are deterministic | conformance | Canonical serialization and hash computed twice over the same TIR are identical; the hash input includes the canonicalization version and the TIR schema version fixed by the Architecture Specification. |
| AC-12 | Agent benchmarks demonstrate measurable generation and repair performance | benchmark | Fixed corpus, seeds and baseline; reports first-pass parse rate, first-pass verification success, generation tokens, context size, repair iterations, regression rate, build time and verification cost. Pass thresholds are fixed by the decision record [DR-LDS-O15](../../docs/decisions/DR-LDS-O15.md) (§19): the criterion passes when a benchmark run on the fixed corpus and seeds meets all eight threshold rows on the candidate arm; on the recorded seed-1 baseline of [DR-LDS-O15](../../docs/decisions/DR-LDS-O15.md) revision 2 the candidate proxy arm `cold_start_arm` meets all eight threshold rows, so the recorded AC-12 outcome is `pass`; report schema 2.0 adds the `model_runner_arm`, whose recorded baseline is the deterministic stub and not a real-model baseline (the gate verdict is recorded by the gate process in the build plan). |
| AC-13 | Translator output is generated from semantic facts and evidence without parsing source as semantic authority | negative, mutation | Translator run with ANS source absent still renders a report from TIR and assurance evidence; changing evidence changes the corresponding claim; attempted writes to source, TIR, evidence or policy through translator interfaces are rejected. |
| AC-14 | V1 supported subset is defined and covered by conformance suites | documentary gate, conformance | The §19 supported subset list is closed and every feature in it maps to at least one suite under `tests/`. |
| AC-15 | Standard library is delivered and verified | conformance, negative, reloadable | Standard-library gate GATE-13 passes at a named revision: all 13 clusters of [THEMIS-ARCH-LANG-001 §14](../architecture/themis-architecture-spec.md) have at least one module; every module under `std/` has a passing positive fixture, a passing negative fixture and the five reloadable cases `LOAD-01` to `LOAD-05`; every conformance ID of [THEMIS-STDLIB-001](../stdlib/themis-stdlib.md) has a fixture row with at least one passing fixture and no `not yet implemented` or `partial` row; the seven network API MUST items of §11 each map to a passing fixture; the gate record names the measured revision, the check output and any declared limitation. |

A criterion passes only when its oracle output and check artifacts are attached to the V1 conformance record.

## 21. Repository layout proposal

```text
themis-lang/
  spec/
    language/
      themis-language-design-spec.md
    architecture/
      themis-architecture-spec.md
    assurance/
      themis-assurance-spec.md
    translation/
      themis-translation-spec.md
    documentation-index.md
    grammar/
    tir/
    tctl/
    compatibility/
  compiler/
  parser/
  semantic/
  verifier/
  backends/
    llvm/
  runtime/
  std/
  tools/
    agent-api/
    translator/
    diagnostics/
  tests/
    grammar/
    semantics/
    ownership/
    effects/
    concurrency/
    assurance/
    translation/
    agent-benchmarks/
  examples/
```

The paths of the five normative specification files above match the paths fixed in `README.md`. Material that is not published in this repository does not define requirements.

## 22. Final position

Themis source is optimized for agents. Humans are not required to read source code to review system behavior. Human trust is based on strict semantics, independent verification, evidence-linked translators and explicit promotion policy.

The governing principle is:

**Agent-native authoring. Deterministic semantics. Independently verifiable behavior.**

## Revision history

| Version | Date | Change | Authority |
|---|---|---|---|
| 0.0.1 | 29 December 2026 | Initial SemVer baseline: versions reset to 0.0.1 under Semantic Versioning 2.0.0; file names drop the version suffix; no decision changed. | THEMIS-LANG-LDS-001 |
| 0.0.2 | 29 December 2026 | PATCH: version header aligned to the 0.0.2 release set; no content change. | THEMIS-LANG-LDS-001 |
| 0.0.3 | 29 December 2026 | PATCH: version header aligned to the 0.0.3 release set; no content change. | THEMIS-LANG-LDS-001 |
| 0.0.4 | 29 December 2026 | PATCH: version header aligned to the 0.0.4 release set; no content change. | THEMIS-LANG-LDS-001 |
| 0.0.5 | 29 December 2026 | PATCH: closed O-14 (record DR-LDS-O14) and D-12 (record DR-LDS-D12); §13 fixes the versioned JSON diagnostics schema, additive-only registry, closed enums, remediation grading and lossless LSP 3.17 and SARIF 2.1.0 adapters; §19.1 and §19.2 record the two closures; added this revision-history table. | THEMIS-LANG-LDS-001 |
| 0.0.8 | 29 December 2026 | PATCH: closed O-04 (record DR-LDS-O04), O-11 (record DR-LDS-O11) and O-12 (record DR-LDS-O12); §4.1 and §5.1 to §5.3 fix Rust-style coherence with generation-scoped impl identity, declared overridable compile-time evaluation budgets with TIR metadata, and monomorphization with three declared caps and explicit evidenced shared-code reduction; §19.1 records the three closures. | THEMIS-LANG-LDS-001 |
| 0.0.9 | 29 December 2026 | PATCH: closed O-05 (record DR-LDS-O05) and O-06 (record DR-LDS-O06); §6.4 and new §6.6 fix explicit lexical region/arena blocks with a named handle in signatures, static rejection of region escape, explicit allocator values with no implicit default allocator, the stdlib arena over an explicit region block, and the named lifetime-parameter baseline with narrow mechanical elision and algorithm-independent syntax; §19.1 records the two closures. | THEMIS-LANG-LDS-001 |
| 0.0.10 | 29 December 2026 | PATCH: closed O-07 (record DR-LDS-O07), O-08 (record DR-LDS-O08) and O-09 (record DR-LDS-O09); §7.2 fixes the postfix propagation operator on `Result`/`Option` with the fixed match desugaring and one named conversion node, the declared conversion relation as a coherent trait/interface constraint with no blanket conversion and no implicit chains, and the closed panic classification with abort as default, opt-in unwind boundary contracts, no cleanup promise on the panic path and compile-time rejection of a panic site with a live linear value or capability (strict option b); §19.1 records the three closures. | THEMIS-LANG-LDS-001 |
| 0.0.11 | 29 December 2026 | PATCH: closed O-10 (record DR-LDS-O10) and D-04 (record DR-LDS-D04); §10 adds §10.1 to §10.3 fixing the single structured scope/task-group task-creation form with declared failure policy and timeout, cooperative cancellation through an explicit token at declared checkpoints, detached-task exclusion with reified named scope route, the repaired RC11-style axiomatic memory model with DRF-SC and race rejection, the two-tier atomic ordering set, the Tree Borrows aliasing family with model and version in the TCB, shared-reference immutability with declared interior-mutability markers, unique-reference exclusivity, Send/Sync-like task-boundary classification and evidence labelling by kind; §19.1 and §19.2 record the two closures. | THEMIS-LANG-LDS-001 |
| 0.0.12 | 29 December 2026 | PATCH: closed O-13 (record DR-LDS-O13); §8.2 fixes capabilities as linear values passed explicitly with no ambient authority, attenuation as a new capability recording the parent link and a rights subset (seL4-style derivation record traceable to the origin grant), lexical revocation in V1 with runtime revocation post-V1, process control, FFI and devices as non-attenuable root grants with an audit marker, the O-09 interaction (a panic site with a live capability is a compile-time error), and explicit effect sets with call-site inclusion and no handler; §19.1 records the closure. | THEMIS-LANG-LDS-001 |
| 0.0.22 | 30 December 2026 | PATCH: closed L-05 and O-01 (record DR-LDS-O01); §3.2 fixes the 13-token ASCII punctuation allowlist and §3.4 publishes the V1 grammar artifact THEMIS-GRAMMAR-001 (selected candidate C2 kw-record-delimited, provisional Stage 0 syntax-only selection pending semantic verification under O-15); §18, §19.1 and §20 AC-01 updated; §6.4, §7.2 and §10 token-spelling pointers updated to the grammar decision. | THEMIS-LANG-LDS-001 |
| 0.0.23 | 30 December 2026 | PATCH: closed O-02 and O-03 (records DR-LDS-O02 and DR-LDS-O03); §3.3 fixes the canonical identifier naming policy and the u{HEX} text literal escape form; §3.4 and §19.1 updated for the grammar artifact version 0.0.23; no DECIDED value reopened. | THEMIS-LANG-LDS-001 |
| 0.0.24 | 30 December 2026 | PATCH: recorded the additive SYN-NESTING-DEPTH diagnostic template (parser nesting depth guard of 128) and the grammar artifact version 0.0.24 in §3.4; no DECIDED value changed. | THEMIS-LANG-LDS-001 |
| 0.0.25 | 30 December 2026 | PATCH: recorded the canonical format prose errata (generic spacing and top-level item layout) and the grammar artifact version 0.0.25 in §3.4; no DECIDED value changed. | THEMIS-LANG-LDS-001 |
| 0.0.26 | 30 December 2026 | PATCH: version header aligned to the 0.0.26 release set; the grammar artifact version reference in §3.4 aligned to 0.0.26; no content change (diagnostics schema and code registry published as a versioned companion artifact under `spec/diagnostics/`, version 0.0.1, record DR-LDS-D12). | THEMIS-LANG-LDS-001 |
| 0.0.27 | 30 December 2026 | PATCH: version header aligned to the 0.0.27 release set; the grammar artifact version reference in §3.4 aligned to 0.0.27 and §3.4 records the TIR schema companion artifact at schema version 0.0.2 and canonical form version 0.0.2 (THEMIS-TIR-SCHEMA-001); no language rule changed. | THEMIS-LANG-LDS-001 |
| 0.0.28 | 30 December 2026 | PATCH: version header aligned to the 0.0.28 release set; the grammar artifact version reference in §3.4 aligned to 0.0.28 and §3.4 records the TIR schema companion artifact at schema version 0.0.3 and canonical form version 0.0.3 (THEMIS-TIR-SCHEMA-001); no language rule changed. | THEMIS-LANG-LDS-001 |
| 0.0.29 | 30 December 2026 | PATCH: version header aligned to the 0.0.29 release set; the grammar artifact version reference in §3.4 aligned to 0.0.29 and §3.4 records the TIR schema companion artifact at schema version 0.0.4 and canonical form version 0.0.4 (THEMIS-TIR-SCHEMA-001); no language rule changed. | THEMIS-LANG-LDS-001 |
| 0.0.30 | 30 December 2026 | PATCH: version header aligned to the 0.0.30 release set; the grammar artifact version reference in §3.4 aligned to 0.0.30 and §3.4 records the TIR schema companion artifact at schema version 0.0.5 and canonical form version 0.0.5 (THEMIS-TIR-SCHEMA-001); no language rule changed. | THEMIS-LANG-LDS-001 |
| 0.0.31 | 30 December 2026 | PATCH: version header aligned to the 0.0.31 release set; the grammar artifact version reference in §3.4 aligned to 0.0.31; no language rule changed (the Architecture Specification closes OD-03, OD-05, OD-09, OD-10 and OD-11 to match records DR-LDS-D04, DR-LDS-O14, DR-ARCH-D11, DR-LDS-O13 and DR-LDS-D12). | THEMIS-LANG-LDS-001 |
| 0.0.32 | 30 December 2026 | PATCH: version header aligned to the 0.0.32 release set; the grammar artifact version reference in §3.4 aligned to 0.0.32; no language rule changed (the Architecture Specification closes D-29 by record DR-ARCH-D29). | THEMIS-LANG-LDS-001 |
| 0.0.33 | 30 December 2026 | PATCH: version header aligned to the 0.0.33 release set; the grammar artifact version reference in §3.4 aligned to 0.0.33; no language rule changed (the Architecture Specification closes D-30 by record DR-ARCH-D30). | THEMIS-LANG-LDS-001 |
| 0.0.35 | 30 December 2026 | PATCH: version header aligned to the 0.0.35 release set; the grammar artifact version reference in §3.4 aligned to 0.0.35; no language rule changed (diagnostics schema 1.1 and diagnostics code registry version 0.0.2 are published under `spec/diagnostics/`). | THEMIS-LANG-LDS-001 |
| 0.0.36 | 30 December 2026 | PATCH: version header aligned to the 0.0.36 release set; the grammar artifact version reference in §3.4 aligned to 0.0.36; replaced the OPEN wording for the V1 supported subset (O-14, record DR-LDS-O14) in §0.1 and §6.2, for the compiler preservation mechanism and TCB composition (D-05 and D-06, records DR-ARCH-D05 and DR-ASR-D06) and for the compiler host, bootstrap and LLVM pinning (D-11, record DR-ARCH-D11) in §16; no language rule changed and O-15 remains the only OPEN decision. | THEMIS-LANG-LDS-001 |
| 0.0.54 | 31 December 2026 | PATCH, additive (release set 0.0.54): added the V1 language prerequisites of build plan item BP-Q-11. §4.5 fixes fourteen predeclared core functions written with the existing call syntax (Text `text_len`, `text_byte_at`, `text_slice`, `text_concat`; Bytes `bytes_len`, `bytes_get`, `bytes_slice`, `bytes_concat`; Int bitwise `int_xor`, `int_and`, `int_or`, `int_not`, `int_shl`, `int_shr`) with byte-oriented Text and Bytes, `Option` absence `none` for an out-of-range index or an invalid slice range, the explicit allocator argument and enclosing region for the four allocating functions, wrapping 64-bit two's-complement bitwise semantics with a shift count reduced modulo 64 and an arithmetic right shift, and recorded design choices with reopening conditions; §4.6 documents bounded iteration as function recursion with a declared, overridable recursion depth budget recorded in canonical TIR metadata under `recursion_budget` (provisional default 1024 active frames) whose exhaustion is a `resource_exhaustion` panic reported by a `resource_quota` runtime check. The grammar artifact (version 0.0.38) is unchanged: the surface is predeclared functions, not new productions, keywords or punctuation tokens. | THEMIS-LANG-LDS-001 |
| 0.0.62 | 31 December 2026 | PATCH: closed the last open decision O-15 (record [DR-LDS-O15](../../docs/decisions/DR-LDS-O15.md)); §1 records the metric set, corpus, seeds, baseline and pass thresholds as fixed; §19.1 records the closure with the eight threshold rows, the candidate-arm pass rule and the reference baseline; §20 AC-12 replaces the OPEN wording with the fixed thresholds and the recorded `fail` outcome. No DECIDED value changed and the version header is aligned to 0.0.62. | THEMIS-LANG-LDS-001 |
| 0.0.64 | 31 December 2026 | PATCH: aligned §1, §19.1 and §20 AC-12 to revision 1 of [DR-LDS-O15](../../docs/decisions/DR-LDS-O15.md): the seed-1 baseline is the `report-seed-1-arm-both` run of harness `0.0.3` (`harness_sha256` `37b6dc6f841030cb712671849462f70bff8a5143de7ba8f3d5fe28bc2a53d718`) at `report_content_hash` `1d65b66eab05f70d954a8e0cd3d765e45bd1b04389ae3a3dfd5451be97c793a9`, the candidate proxy arm `cold_start_arm` meets 8 of 8 rows on the seed-1 baseline (seeds 2 and 3 also 8 of 8) and the recorded AC-12 outcome is `pass`; every threshold row, operator, the corpus `v1`, the seeds and the metric set are unchanged; the version header is aligned to the 0.0.65 release set. | THEMIS-LANG-LDS-001 |
| 0.0.65 | 31 December 2026 | PATCH: version header aligned to the 0.0.65 release set (THEMIS-BENCH-001 0.0.3 RFC 8785 artifact-side fix); no language rule, §1, §19.1 or §20 AC-12 value changed | THEMIS-LANG-LDS-001 |
| 0.0.66 | 31 December 2026 | PATCH: version header aligned to the 0.0.66 release set (THEMIS-BENCH-001 0.0.4 single-arm run clarification); no language rule, §1, §19.1 or §20 AC-12 value changed | THEMIS-LANG-LDS-001 |
| 0.1.0 | 1 January 2027 | MINOR: version header aligned to the 0.1.0 V1 release set (release-set milestone recorded in the change record under THEMIS-VERSION-001 §5.1: all thirteen gates GATE-01 to GATE-13 `Passed`); no language rule, §1, §19.1 or §20 AC-12 value changed | THEMIS-LANG-LDS-001 |
| 0.1.1 (WP-27; release-set header unchanged at 0.1.0) | 1 January 2027 | Additive PATCH content for the V1.1/V1.2 closure (WP-27): grammar v1.2 adds the keyword `requires` and the grant capability parameter annotation `grant c: capability CAP requires RIGHT, ...` with the static capability-right obligation and the new `CAP-RIGHT-ABSENT` diagnostic (§8.2); §4.5 adds the predeclared conversion primitives `bytes_from_text(t, allocator) -> Bytes`, `text_from_bytes(b, allocator) -> Text`, `byte_text(n, allocator) -> Option<Text>` and `Bytes` equality `eq`/`ne` (lowered to the `bytes_eq` TIR instruction), and records that an allocating primitive passed an explicit allocator parameter allocates through that allocator handle and outlives the lexical region block; TIR schema 0.0.9 records `requires` on grant arguments, the two conversions, `bytes_eq`, `fn_ref` and `call_indirect`. No DECIDED value in §18 changed; the release-set version header is aligned by the release-closure work package. | THEMIS-LANG-LDS-001 |
| 0.2.0 | 1 January 2027 | MINOR: release-set milestone — the consolidated V1.1/V1.2 closure release set (all fifteen gates GATE-01 to GATE-15 `Passed` at revision `4632291`, GATE-15 with declared limitations); version header aligned to 0.2.0; §3.4 records the grammar artifact at version 0.0.39 (grammar v1.2, 112 keywords, keyword `requires`) and TIR schema 0.0.9; §1, §19.1 and §20 AC-12 align to [DR-LDS-O15](../../docs/decisions/DR-LDS-O15.md) revision 2 (oracle pins TIR 0.0.9 and verifier ruleset `themis-verify.obligations.v3` 0.2.0; seed-1 baseline `report_content_hash` `b1f599bd4e30fb8ce4347d7fd178726b737907d4cadec357603d6fad8e210aa4`; eight threshold rows unchanged; report schema 2.0 model arm baseline is the deterministic stub, not a real-model baseline); no DECIDED value, criterion or threshold changed. | THEMIS-LANG-LDS-001 |
| 0.2.1 | 1 January 2027 | PATCH (compatible): release-set alignment for the WP-32 pass-3 verifier closure release set; version header aligned to 0.2.1; no language rule, §1, §19.1 or §20 AC-12 value changed (DR-LDS-O15 revision 2 pins stand: oracle TIR 0.0.9, ruleset `themis-verify.obligations.v3` 0.2.0, seed-1 baseline `report_content_hash` `b1f599bd4e30fb8ce4347d7fd178726b737907d4cadec357603d6fad8e210aa4`, thresholds unchanged). | THEMIS-LANG-LDS-001 |
| 0.3.0 | 1 January 2027 | MINOR (release-set milestone): post-V1 expansion release set; version header aligned to 0.3.0; §3.4 records the grammar artifact at version 0.0.40 (grammar v1.3, 125 keywords, 11 reserved excluded words) and the bounded post-V1 extension syntax of decision [DR-IDX-D34](../../docs/decisions/DR-IDX-D34.md); no V1 language rule, decision value, criterion or threshold changed. | THEMIS-LANG-LDS-001 |
| 0.4.0 | 2 January 2027 | MINOR (release-set milestone): final release set 0.4.0; version header aligned to 0.4.0; §3.4 records the published grammar artifact 0.0.40 (grammar v1.3) and TIR schema 0.0.10 (54 instruction kinds; no-import V1 emission remains 0.0.9); no V1 language rule, decision value, criterion or threshold changed. | THEMIS-LANG-LDS-001 |
| 0.5.0 | 2 January 2027 | MINOR (release-set milestone): final release set 0.5.0; version header aligned to 0.5.0; §3.4 records the published grammar artifact 0.0.40 (grammar v1.3) and TIR schema 0.0.10 (54 instruction kinds; no-import V1 emission remains 0.0.9); no V1 language rule, decision value, criterion or threshold changed. | THEMIS-LANG-LDS-001 |
| 0.6.0 | 2 January 2027 | MINOR (release-set milestone): final release set 0.6.0; version header aligned to 0.6.0; no V1 language rule, decision value, criterion or threshold changed; records the bounded post-0.5.0 increments (selfhost 0.7.0 R6.6 continuation, R9 C0 source-subset compiler, Stage A auto-parallel analysis, package build record, dist 0.1.4 and task-56 build performance) without changing the V1 subset. | THEMIS-LANG-LDS-001 |
| 0.7.0 | 2 January 2027 | MINOR (release-set milestone): final release set 0.7.0; version header aligned to 0.7.0; no V1 language rule, decision value, criterion or threshold changed; records the bounded post-0.6.0 increments (selfhost 0.8.0 R6.7 diagnostic parity and function-span sidecar, R9 C0 extended source-subset compiler with records/bitwise/divrem/Text bytes, THEMIS-PKG-001 0.2.1 consumer build-record verification, external enum references/layout witnesses, task-66 memory admission, task-67 network/TLS readiness and the TCB design-manifest refresh) without changing the V1 subset; the independent 0.7.0 audit addendum is pending reviewer at this commit. | THEMIS-LANG-LDS-001 |
| 0.8.0 | 2 January 2027 | MINOR (release-set milestone, experimental candidate): final candidate/experimental release set 0.8.0; version header aligned to 0.8.0; no V1 language rule, decision value, criterion or threshold changed; records the Option A C1 subset compiler candidate (S28; code `01209e9a`; C1=C2=C3 fixed point; `release_evidence=false`; not full V1) and the release boundary that the v0.7.0 full verification records remain historical and were not rerun for 0.8.0; no new gate, work package or decision record; the independent 0.8.0 audit addendum is pending reviewer at this commit. | THEMIS-LANG-LDS-001 |
| 0.9.0 | 2 January 2027 | MINOR (release-set milestone, experimental candidate): final candidate/experimental release set 0.9.0; version header aligned to 0.9.0; no V1 language rule, decision value, criterion or threshold changed; records the Option A C1 subset compiler candidate at S31 (source code `417d5665`; release baseline `20041874`; C0' 1,329,872 B; S 133,096 B / 2,304 lines / 280 functions; C1=C2=C3 4,767,744 B; `release_evidence=false`; spec-conformant `u{HEX}` escapes; S29/S30 memory/scalability and wide mmap fallback; not full V1; rich compiler not compiled by C1), the runner `--memory-metric` option (`rss` or `footprint`), the gap analysis/S32-S36 roadmap as non-claim, and that no full conformance/cargo/E14 rerun occurred at 0.8.0 or 0.9.0 after S28 (v0.7.0 records historical); TCB manifests unchanged; formatting residual declared; the independent 0.9.0 audit addendum is recorded in section 15 of [post-v1-audit.md](../../docs/design/post-v1-audit.md) (commit `1a071e8f`; audited release commit `20600254`; source code `417d5665`; release baseline `20041874`; experimental candidate; `release_evidence=false`; no blocking finding; limits declared); no pending audit addendum remains. | THEMIS-LANG-LDS-001 |
| 0.10.0 | 2 January 2027 | MINOR (release-set milestone, experimental candidate): final candidate/experimental release set 0.10.0; version header aligned to 0.10.0; no V1 language rule, decision value, criterion or threshold changed; records the Option A S38 rich compiler candidate (implementation `8536f7a4`; release baseline `d5637c46`; C0' 1,478,560 B; S 149,358 B / 2,502 lines / 280 functions; C1=C2=C3 4,767,744 B; rich source 406,185 B / 6,257 lines / 860 declarations; rich target 15,007,744 B; `release_evidence=false`; Patch A checker safety; TIR backend still stage0/LLVM; not full V1), refreshed S38 selfhost records at `d5637c46` (447/447, 340/340, 16/16, typecheck 81/81 on stage0 and stage1/stage2, span 860 rows/149,416 B `d0d68caf...`, TIR 26,433,726 B `52484409...`, object 15,058,168 B `437bbb17...`; pre-Patch-A values remain history), S32-S37 substrate and runner host-memory preflight, and the independent 0.10.0 audit addendum is recorded in section 16 of [post-v1-audit.md](../../docs/design/post-v1-audit.md) (commit `e10c0373`; audited release commit `36cd247d`; S38 implementation `8536f7a4`; selfhost refresh `d5637c46`; experimental candidate; `release_evidence=false`; no blocking finding; limits declared); no pending audit addendum remains. | THEMIS-LANG-LDS-001 |
