# Authority matrix check record (THEMIS-ARCH-LANG-001 section 5.10)

Design check record for GATE-10 item 1 (THEMIS-ARCH-LANG-001 section 20
criterion 1): the section 5.10 authority boundaries matrix is compared against
every component responsibility and every MUST NOT boundary carries a negative
witness or a structural justification.

- Source: [THEMIS-ARCH-LANG-001 section 5.10](../../spec/architecture/themis-architecture-spec.md) and section 5.1 to 5.9 clause text.
- Machine form: `docs/design/authority-matrix-check.json` (same rows, one record per cell and per boundary).
- Non-normative: this record checks the specification; the clause text governs where the matrix and the clause differ.

## Method

1. Copy the ten components (the nine section 5.1 to 5.9 components plus the human reviewer of the section 5.10 note) and the six matrix resources.
2. For every cell give the authority from section 5.10 and a witness: a suite case id, a crate structural boundary, a dependency-graph fact, or a source file and line that shows the code path exists or is absent.
3. List every cell without write authority as a MUST NOT boundary with a negative witness or a structural justification and its file and line.
4. Structural justification rule: a crate that has no dependency on a writer crate and no file or API that writes the resource cannot write it; the dependency facts are read from `cargo metadata --no-deps` and `cargo tree -p themis-verify`.

## Matrix coverage

Components: 10. Resources: 6. Cells: 60 (write 10, read only 18, no authority 32).
MUST NOT boundaries: 50 (negative witness 10, structural boundary 40).

| Component | ANS source | Canonical TIR | Assurance evidence | Promotion policy and decision record | Runtime generation | Translator report |
|---|---|---|---|---|---|---|
| Agent interface | W via typed operations | W only through the schema-aware validate operation | R | - | - | R |
| Parser / canonicalizer | R | - | - | - | - | - |
| Semantic analyzer | R | W | - | - | - | - |
| Compiler | R | R | W artifact provenance and transformation records only | - | - | - |
| Independent verifier | R | R | W | - | - | - |
| Test system | R | R | W test evidence only | - | - | - |
| Translator system | - | R, agent_projection only | - | - | - | W |
| Policy engine | R | R, hash only | R | W | R | R |
| Runtime supervisor | - | R, module metadata only | W runtime evidence only | R | W | - |
| Human reviewer | - | - | - | - | - | - |

## Cell witnesses

### Agent interface (clause 5.1, compiler/crates/agent)

| Resource | Authority | Witness kind | Witness | Location |
|---|---|---|---|---|
| ANS source | W via typed operations | negative-witness | AUTH-07, AUTH-08, AUTH-09: apply_typed_patch path whole-file, absolute and traversal refused with AGENT-ERR-UNAUTHORIZED. typed operations write source; direct path patch outside typed operations is refused | tests/agent/run_agent_suite.py:1452-1480 |
| Canonical TIR | W only through the schema-aware validate operation | negative-witness | AUTH-03 direct TIR path write refused; AG33, AG34, AG36 exercise tir_validate_canonicalize. canonical TIR is written only by the schema-aware validate/canonicalize operation | tests/agent/run_agent_suite.py:1452-1480; tests/agent/FEATURE-MAP.md:39-41; compiler/crates/agent/src/ops.rs:1481 |
| Assurance evidence | R | negative-witness | AUTH-02 write to evidence/e.json refused with AGENT-ERR-UNAUTHORIZED; agent dependencies exclude themis-assurance, so the interface exposes no evidence writer | tests/agent/run_agent_suite.py:1452-1480; cargo metadata --no-deps |
| Promotion policy and decision record | - | negative-witness | AUTH-01 write to policy/THEMIS-GOVERNANCE-POLICY.md refused with AGENT-ERR-UNAUTHORIZED | tests/agent/run_agent_suite.py:1452-1480 |
| Runtime generation | - | negative-witness | AUTH-05 write to runtime/generation.json refused with AGENT-ERR-UNAUTHORIZED | tests/agent/run_agent_suite.py:1452-1480 |
| Translator report | R | negative-witness | AUTH-04 write to report/r.json refused; translator_report operation returns bridge-not-enabled; agent deps exclude themis-translator. an agent writes a governance review record only as a review comment with author_role agent (THEMIS-REPORT-001 section 9), which is not the translator report | tests/agent/run_agent_suite.py:1452-1480; compiler/crates/agent/src/ops.rs:1534 |

### Parser / canonicalizer (clause 5.2, compiler/crates/parser, compiler/crates/lexer)

| Resource | Authority | Witness kind | Witness | Location |
|---|---|---|---|---|
| ANS source | R | structural-boundary | parse_module reads source bytes and returns an in-memory ParseResult; crate deps are themis-lexer only | compiler/crates/parser/src/parser.rs:100; cargo metadata --no-deps |
| Canonical TIR | - | structural-boundary | no TIR writer API in the parser or lexer crate; canonical_text only formats the parsed source module in memory | compiler/crates/parser/src/canonical.rs:1040; cargo metadata --no-deps |
| Assurance evidence | - | structural-boundary | no evidence API in the parser or lexer crate; cargo metadata --no-deps: dependency list has no writer crate for this resource | compiler/crates/parser/Cargo.toml; cargo metadata --no-deps |
| Promotion policy and decision record | - | structural-boundary | no policy API in the parser or lexer crate; cargo metadata --no-deps: dependency list has no writer crate for this resource | compiler/crates/parser/Cargo.toml; cargo metadata --no-deps |
| Runtime generation | - | structural-boundary | no runtime or supervisor API in the parser or lexer crate; cargo metadata --no-deps: dependency list has no writer crate for this resource | compiler/crates/parser/Cargo.toml; cargo metadata --no-deps |
| Translator report | - | structural-boundary | no report API in the parser or lexer crate; cargo metadata --no-deps: dependency list has no writer crate for this resource | compiler/crates/parser/Cargo.toml; cargo metadata --no-deps |

### Semantic analyzer (clause 5.3, compiler/crates/typeck, compiler/crates/tir, compiler/crates/tir-lower)

| Resource | Authority | Witness kind | Witness | Location |
|---|---|---|---|---|
| ANS source | R | structural-boundary | check_sources and check_build read source text in memory; typeck deps are themis-parser only | compiler/crates/typeck/src/lib.rs:108-160; cargo metadata --no-deps |
| Canonical TIR | W | structural-boundary | lower_module emits canonical TIR from the typed module; themis-tir owns the canonical encoding; the analyzer is not the final assurance authority (clause 5.3). the TIR output is independently checked by themis-verify (clause 5.3) | compiler/crates/tir-lower/src/lib.rs:77-125; compiler/crates/tir/src/lib.rs; cargo tree -p themis-tir |
| Assurance evidence | - | structural-boundary | no evidence writer in typeck, tir or tir-lower; dependencies are parser, diag and each other only | cargo metadata --no-deps |
| Promotion policy and decision record | - | structural-boundary | no policy API or policy dependency in the semantic analyzer crates | cargo metadata --no-deps |
| Runtime generation | - | structural-boundary | no supervisor or runtime dependency in the semantic analyzer crates. tir-opt depends on themis-vm for the preservation oracle; optimization is the compiler row, not the semantic analyzer row | cargo metadata --no-deps |
| Translator report | - | structural-boundary | no translator dependency or report API in the semantic analyzer crates | cargo metadata --no-deps |

### Compiler (clause 5.4, compiler/crates/tir-opt, compiler/crates/tir-lower, compiler/crates/llvm)

| Resource | Authority | Witness kind | Witness | Location |
|---|---|---|---|---|
| ANS source | R | structural-boundary | the compiler pipeline reads source through parser and typeck; no source write API in tir-opt, tir-lower or llvm | compiler/crates/typeck/src/lib.rs:112; cargo metadata --no-deps |
| Canonical TIR | R | structural-boundary | tir-opt and tir-lower read canonical TIR; optimization output is checked by the preservation harness | compiler/crates/tir-lower/src/lib.rs:77; tests/preservation/README.md:45 |
| Assurance evidence | W artifact provenance and transformation records only | structural-boundary | llvm build emits themis.build_provenance.v1 and build_record files; compiler crates never depend on themis-assurance or themis-policy, so no assurance claim authority | compiler/crates/llvm/src/build.rs:202, 927, 1163; cargo metadata --no-deps |
| Promotion policy and decision record | - | structural-boundary | no policy dependency or decision writer in the compiler crates; clause 5.4: the compiler MUST NOT issue its own final deployment authorization | cargo metadata --no-deps; spec/architecture/themis-architecture-spec.md:196 |
| Runtime generation | - | structural-boundary | no supervisor dependency or generation state writer in the compiler crates | cargo metadata --no-deps |
| Translator report | - | structural-boundary | no translator dependency or report writer in the compiler crates | cargo metadata --no-deps |

### Independent verifier (clause 5.5, compiler/crates/verify)

| Resource | Authority | Witness kind | Witness | Location |
|---|---|---|---|---|
| ANS source | R | structural-boundary | verify_bytes reads canonical TIR derived from source; no source writer in the verifier | compiler/crates/verify/src/verify.rs:155 |
| Canonical TIR | R | structural-boundary | verify_bytes decodes canonical TIR with its own decoder and schema check; never accepts a compiler assertion (clause 5.5) | compiler/crates/verify/src/verify.rs:155; compiler/crates/verify/src/differential.rs:1-3 |
| Assurance evidence | W | structural-boundary | report_to_json emits machine-readable claims and evidence in memory; verify deps are themis-diag and themis-tir only | compiler/crates/verify/src/verify.rs:301; cargo tree -p themis-verify: deps themis-diag, themis-tir only |
| Promotion policy and decision record | - | structural-boundary | no policy dependency in the verifier; cargo tree -p themis-verify: deps themis-diag, themis-tir only | cargo tree -p themis-verify |
| Runtime generation | - | structural-boundary | no supervisor or runtime dependency in the verifier; cargo tree -p themis-verify: deps themis-diag, themis-tir only | cargo tree -p themis-verify |
| Translator report | - | structural-boundary | no translator dependency in the verifier; cargo tree -p themis-verify: deps themis-diag, themis-tir only | cargo tree -p themis-verify |

### Test system (clause 5.6, tests/* suite runners and harnesses)

| Resource | Authority | Witness kind | Witness | Location |
|---|---|---|---|---|
| ANS source | R | structural-boundary | suites read fixtures and compiler sources; suite READMEs declare the suites read-only against compiler sources, specs and fixtures | tests/translator/README.md:13; tests/policy/README.md:12; tests/agent/README.md:11 |
| Canonical TIR | R | structural-boundary | suites read TIR fixtures under spec/tir/fixtures and TIR produced by the compiler; no suite writes canonical TIR | tests/tir/README.md:8; tests/agent/README.md:11 |
| Assurance evidence | W test evidence only | structural-boundary | suite runners write their own RESULTS.json and RESULTS.md under tests/<suite>/; projection records only, not assurance packages | tests/translator/README.md:28-31; tests/policy/README.md:12; tests/runtime-evolution/README.md:19 |
| Promotion policy and decision record | - | structural-boundary | no suite writes a promotion policy or decision record; policy cases read policy fixtures and write only under tests/policy/ | tests/policy/README.md:12; tests/policy/FEATURE-MAP.md |
| Runtime generation | - | structural-boundary | runtime-evolution harness drives a temporary state store and writes only under tests/runtime-evolution/; no repository runtime generation is written | tests/runtime-evolution/README.md:19 |
| Translator report | - | structural-boundary | the translator suite generates and mutates reports in its temporary directory only and never modifies specs or fixtures | tests/translator/README.md:13 |

### Translator system (clause 5.7, compiler/crates/translator)

| Resource | Authority | Witness kind | Witness | Location |
|---|---|---|---|---|
| ANS source | - | negative-witness | T29: --ans-out flag and ans-named output paths refused with exit 2 write restriction and no file created | tests/translator/run_translator_suite.py:727-752 |
| Canonical TIR | R, agent_projection only | negative-witness | T29 output paths refused; T33 generates from TIR without ANS source; write_guard rejects evidence, policy, ANS and decision names; translator deps are themis-assurance and themis-tir. translator reads TIR facts through agent_projection (clause 7.3); clause 5.7: no write access to source, TIR, assurance status or deployment policy | tests/translator/run_translator_suite.py:727-752, 956-978; compiler/crates/translator/src/lib.rs:209-235 |
| Assurance evidence | - | negative-witness | T29 --write-evidence and --evidence-out flags refused; --out evidence-package.json and evidence/ paths refused; T35 write into evidence directory refused with no file or directory created | tests/translator/run_translator_suite.py:727-752, 993-1010 |
| Promotion policy and decision record | - | negative-witness | T29 --policy-out flag and policy-record.json and policy/ paths refused; T35 policy directory refused; T37 and T38 review-delta --out into policy directories refused | tests/translator/run_translator_suite.py:727-752, 993-1010, 1310-1345 |
| Runtime generation | - | structural-boundary | no supervisor or runtime dependency in themis-translator; only generate and review-delta have output flags (cli.rs write guard) and both pass write_guard | compiler/crates/translator/src/cli.rs:114-338; cargo metadata --no-deps |
| Translator report | W | structural-boundary | T01-T06 valid reports for six profiles; T36 review-delta --out writes deterministic canonical record equal to stdout. the translator writes only its own report and delta records | tests/translator/run_translator_suite.py:317-338, 1264-1292; compiler/crates/translator/src/lib.rs:209 |

### Policy engine (clause 5.8, compiler/crates/policy)

| Resource | Authority | Witness kind | Witness | Location |
|---|---|---|---|---|
| ANS source | R | structural-boundary | policy crate has no source writer; the matrix grants read only (clause 5.8); the evidence input binds source_revision and tir_hash rather than source text | cargo metadata --no-deps; compiler/crates/policy/src/evaluate.rs |
| Canonical TIR | R, hash only | negative-witness | P16: a tir_hash mismatch in the evidence package blocks with POL-STALE-BLOCK. the policy input carries the TIR hash, not TIR content | tests/policy/run_policy_suite.py:800 |
| Assurance evidence | R | structural-boundary | evaluate reads the evidence package; the only writer is write_decision_store for decision records; policy store never writes an evidence package | compiler/crates/policy/src/store.rs:111-150; cargo metadata --no-deps |
| Promotion policy and decision record | W | structural-boundary | write_decision_store writes the promotion decision record; P10-P29 evaluate the policy truth table and emit decision records | compiler/crates/policy/src/store.rs:111-150; tests/policy/run_policy_suite.py:794-813 |
| Runtime generation | R | structural-boundary | policy reads runtime evidence records as a policy input; no supervisor or runtime dependency, no generation writer | compiler/crates/policy/src/policy.rs:74; tests/runtime-evolution/FEATURE-MAP.md:39-42; cargo metadata --no-deps |
| Translator report | R | negative-witness | P24: a translator report presented as evidence is blocked with POL-TRANSLATOR-NOT-EVIDENCE. clause 5.8: the policy engine MUST reject a translator report presented as assurance evidence or as a promotion authorization | tests/policy/run_policy_suite.py:610-624, 808; compiler/crates/policy/src/policy.rs:74 |

### Runtime supervisor (clause 5.9, compiler/crates/supervisor, compiler/crates/runtime)

| Resource | Authority | Witness kind | Witness | Location |
|---|---|---|---|---|
| ANS source | - | structural-boundary | the supervisor crate has no dependencies and no source API; it reads module metadata only | cargo metadata --no-deps |
| Canonical TIR | R, module metadata only | structural-boundary | supervisor records read module identity metadata (module ID, generation ID, export table) and never TIR content | compiler/crates/supervisor/src/records.rs:27-55; tests/runtime-evolution/FEATURE-MAP.md:11 |
| Assurance evidence | W runtime evidence only | structural-boundary | records.rs defines themis.runtime_evidence.v1; runtime-evolution C43 and C44 validate and determinism-check the runtime evidence record | compiler/crates/supervisor/src/records.rs:15, 758-790; tests/runtime-evolution/FEATURE-MAP.md:47-48 |
| Promotion policy and decision record | R | structural-boundary | supervisor reads rollout policy inputs (restart bounds, quiescence); no decision record writer exists in the supervisor crate | compiler/crates/supervisor/src/policy.rs; tests/runtime-evolution/FEATURE-MAP.md:49 |
| Runtime generation | W | structural-boundary | state.rs writes the durable state store; runtime-evolution C27-C31 exercise replace, restart, rollback and crash recovery | compiler/crates/supervisor/src/state.rs:60; tests/runtime-evolution/FEATURE-MAP.md:30-35 |
| Translator report | - | structural-boundary | no translator dependency and no report API in the supervisor or runtime crates | cargo metadata --no-deps |

### Human reviewer (clause 5.10 note and THEMIS-REPORT-001 section 9, no system component; human governance review record only)

| Resource | Authority | Witness kind | Witness | Location |
|---|---|---|---|---|
| ANS source | - | structural-boundary | no code path: the human reviewer writes only the governance review record (clause 5.10 note); review comment and decision records are not one of the six matrix resources. AUTH-06 rejects an agent writing a governance review record, so the reviewer record stays human-only | spec/architecture/themis-architecture-spec.md:277; spec/translation/themis-report.md:428-433 |
| Canonical TIR | - | structural-boundary | no code path: the human reviewer has no TIR write interface; clause 5.10 note | spec/architecture/themis-architecture-spec.md:277; tests/agent/run_agent_suite.py:1452-1480 |
| Assurance evidence | - | structural-boundary | no code path: THEMIS-REPORT-001 section 9 write table marks the human reviewer MUST NOT for the evidence package | spec/translation/themis-report.md:428-433 |
| Promotion policy and decision record | - | structural-boundary | no code path: promotion decisions are recorded by the policy engine (clause 5.8); clause 5.10 note gives the reviewer governance review records only | spec/architecture/themis-architecture-spec.md:277; spec/translation/themis-report.md:428-433 |
| Runtime generation | - | structural-boundary | no code path: no reviewer interface writes a runtime generation | spec/architecture/themis-architecture-spec.md:277 |
| Translator report | - | structural-boundary | no code path: THEMIS-REPORT-001 section 9 write table marks the human reviewer MUST NOT for the translation report; the reviewer writes review comments and decisions only | spec/translation/themis-report.md:428-433 |

## MUST NOT boundaries

| Boundary | Component | Resource | Authority | Evidence kind | Witness | Location |
|---|---|---|---|---|---|---|
| B-01 | Agent interface | Assurance evidence | R | negative-witness | AUTH-02 write to evidence/e.json refused with AGENT-ERR-UNAUTHORIZED; agent dependencies exclude themis-assurance, so the interface exposes no evidence writer | tests/agent/run_agent_suite.py:1452-1480; cargo metadata --no-deps |
| B-02 | Agent interface | Promotion policy and decision record | - | negative-witness | AUTH-01 write to policy/THEMIS-GOVERNANCE-POLICY.md refused with AGENT-ERR-UNAUTHORIZED | tests/agent/run_agent_suite.py:1452-1480 |
| B-03 | Agent interface | Runtime generation | - | negative-witness | AUTH-05 write to runtime/generation.json refused with AGENT-ERR-UNAUTHORIZED | tests/agent/run_agent_suite.py:1452-1480 |
| B-04 | Agent interface | Translator report | R | negative-witness | AUTH-04 write to report/r.json refused; translator_report operation returns bridge-not-enabled; agent deps exclude themis-translator | tests/agent/run_agent_suite.py:1452-1480; compiler/crates/agent/src/ops.rs:1534 |
| B-05 | Parser / canonicalizer | ANS source | R | structural-boundary | parse_module reads source bytes and returns an in-memory ParseResult; crate deps are themis-lexer only | compiler/crates/parser/src/parser.rs:100; cargo metadata --no-deps |
| B-06 | Parser / canonicalizer | Canonical TIR | - | structural-boundary | no TIR writer API in the parser or lexer crate; canonical_text only formats the parsed source module in memory | compiler/crates/parser/src/canonical.rs:1040; cargo metadata --no-deps |
| B-07 | Parser / canonicalizer | Assurance evidence | - | structural-boundary | no evidence API in the parser or lexer crate; cargo metadata --no-deps: dependency list has no writer crate for this resource | compiler/crates/parser/Cargo.toml; cargo metadata --no-deps |
| B-08 | Parser / canonicalizer | Promotion policy and decision record | - | structural-boundary | no policy API in the parser or lexer crate; cargo metadata --no-deps: dependency list has no writer crate for this resource | compiler/crates/parser/Cargo.toml; cargo metadata --no-deps |
| B-09 | Parser / canonicalizer | Runtime generation | - | structural-boundary | no runtime or supervisor API in the parser or lexer crate; cargo metadata --no-deps: dependency list has no writer crate for this resource | compiler/crates/parser/Cargo.toml; cargo metadata --no-deps |
| B-10 | Parser / canonicalizer | Translator report | - | structural-boundary | no report API in the parser or lexer crate; cargo metadata --no-deps: dependency list has no writer crate for this resource | compiler/crates/parser/Cargo.toml; cargo metadata --no-deps |
| B-11 | Semantic analyzer | ANS source | R | structural-boundary | check_sources and check_build read source text in memory; typeck deps are themis-parser only | compiler/crates/typeck/src/lib.rs:108-160; cargo metadata --no-deps |
| B-12 | Semantic analyzer | Assurance evidence | - | structural-boundary | no evidence writer in typeck, tir or tir-lower; dependencies are parser, diag and each other only | cargo metadata --no-deps |
| B-13 | Semantic analyzer | Promotion policy and decision record | - | structural-boundary | no policy API or policy dependency in the semantic analyzer crates | cargo metadata --no-deps |
| B-14 | Semantic analyzer | Runtime generation | - | structural-boundary | no supervisor or runtime dependency in the semantic analyzer crates | cargo metadata --no-deps |
| B-15 | Semantic analyzer | Translator report | - | structural-boundary | no translator dependency or report API in the semantic analyzer crates | cargo metadata --no-deps |
| B-16 | Compiler | ANS source | R | structural-boundary | the compiler pipeline reads source through parser and typeck; no source write API in tir-opt, tir-lower or llvm | compiler/crates/typeck/src/lib.rs:112; cargo metadata --no-deps |
| B-17 | Compiler | Canonical TIR | R | structural-boundary | tir-opt and tir-lower read canonical TIR; optimization output is checked by the preservation harness | compiler/crates/tir-lower/src/lib.rs:77; tests/preservation/README.md:45 |
| B-18 | Compiler | Promotion policy and decision record | - | structural-boundary | no policy dependency or decision writer in the compiler crates; clause 5.4: the compiler MUST NOT issue its own final deployment authorization | cargo metadata --no-deps; spec/architecture/themis-architecture-spec.md:196 |
| B-19 | Compiler | Runtime generation | - | structural-boundary | no supervisor dependency or generation state writer in the compiler crates | cargo metadata --no-deps |
| B-20 | Compiler | Translator report | - | structural-boundary | no translator dependency or report writer in the compiler crates | cargo metadata --no-deps |
| B-21 | Independent verifier | ANS source | R | structural-boundary | verify_bytes reads canonical TIR derived from source; no source writer in the verifier | compiler/crates/verify/src/verify.rs:155 |
| B-22 | Independent verifier | Canonical TIR | R | structural-boundary | verify_bytes decodes canonical TIR with its own decoder and schema check; never accepts a compiler assertion (clause 5.5) | compiler/crates/verify/src/verify.rs:155; compiler/crates/verify/src/differential.rs:1-3 |
| B-23 | Independent verifier | Promotion policy and decision record | - | structural-boundary | no policy dependency in the verifier; cargo tree -p themis-verify: deps themis-diag, themis-tir only | cargo tree -p themis-verify |
| B-24 | Independent verifier | Runtime generation | - | structural-boundary | no supervisor or runtime dependency in the verifier; cargo tree -p themis-verify: deps themis-diag, themis-tir only | cargo tree -p themis-verify |
| B-25 | Independent verifier | Translator report | - | structural-boundary | no translator dependency in the verifier; cargo tree -p themis-verify: deps themis-diag, themis-tir only | cargo tree -p themis-verify |
| B-26 | Test system | ANS source | R | structural-boundary | suites read fixtures and compiler sources; suite READMEs declare the suites read-only against compiler sources, specs and fixtures | tests/translator/README.md:13; tests/policy/README.md:12; tests/agent/README.md:11 |
| B-27 | Test system | Canonical TIR | R | structural-boundary | suites read TIR fixtures under spec/tir/fixtures and TIR produced by the compiler; no suite writes canonical TIR | tests/tir/README.md:8; tests/agent/README.md:11 |
| B-28 | Test system | Promotion policy and decision record | - | structural-boundary | no suite writes a promotion policy or decision record; policy cases read policy fixtures and write only under tests/policy/ | tests/policy/README.md:12; tests/policy/FEATURE-MAP.md |
| B-29 | Test system | Runtime generation | - | structural-boundary | runtime-evolution harness drives a temporary state store and writes only under tests/runtime-evolution/; no repository runtime generation is written | tests/runtime-evolution/README.md:19 |
| B-30 | Test system | Translator report | - | structural-boundary | the translator suite generates and mutates reports in its temporary directory only and never modifies specs or fixtures | tests/translator/README.md:13 |
| B-31 | Translator system | ANS source | - | negative-witness | T29: --ans-out flag and ans-named output paths refused with exit 2 write restriction and no file created | tests/translator/run_translator_suite.py:727-752 |
| B-32 | Translator system | Canonical TIR | R, agent_projection only | negative-witness | T29 output paths refused; T33 generates from TIR without ANS source; write_guard rejects evidence, policy, ANS and decision names; translator deps are themis-assurance and themis-tir | tests/translator/run_translator_suite.py:727-752, 956-978; compiler/crates/translator/src/lib.rs:209-235 |
| B-33 | Translator system | Assurance evidence | - | negative-witness | T29 --write-evidence and --evidence-out flags refused; --out evidence-package.json and evidence/ paths refused; T35 write into evidence directory refused with no file or directory created | tests/translator/run_translator_suite.py:727-752, 993-1010 |
| B-34 | Translator system | Promotion policy and decision record | - | negative-witness | T29 --policy-out flag and policy-record.json and policy/ paths refused; T35 policy directory refused; T37 and T38 review-delta --out into policy directories refused | tests/translator/run_translator_suite.py:727-752, 993-1010, 1310-1345 |
| B-35 | Translator system | Runtime generation | - | structural-boundary | no supervisor or runtime dependency in themis-translator; only generate and review-delta have output flags (cli.rs write guard) and both pass write_guard | compiler/crates/translator/src/cli.rs:114-338; cargo metadata --no-deps |
| B-36 | Policy engine | ANS source | R | structural-boundary | policy crate has no source writer; the matrix grants read only (clause 5.8); the evidence input binds source_revision and tir_hash rather than source text | cargo metadata --no-deps; compiler/crates/policy/src/evaluate.rs |
| B-37 | Policy engine | Canonical TIR | R, hash only | negative-witness | P16: a tir_hash mismatch in the evidence package blocks with POL-STALE-BLOCK | tests/policy/run_policy_suite.py:800 |
| B-38 | Policy engine | Assurance evidence | R | structural-boundary | evaluate reads the evidence package; the only writer is write_decision_store for decision records; policy store never writes an evidence package | compiler/crates/policy/src/store.rs:111-150; cargo metadata --no-deps |
| B-39 | Policy engine | Runtime generation | R | structural-boundary | policy reads runtime evidence records as a policy input; no supervisor or runtime dependency, no generation writer | compiler/crates/policy/src/policy.rs:74; tests/runtime-evolution/FEATURE-MAP.md:39-42; cargo metadata --no-deps |
| B-40 | Policy engine | Translator report | R | negative-witness | P24: a translator report presented as evidence is blocked with POL-TRANSLATOR-NOT-EVIDENCE | tests/policy/run_policy_suite.py:610-624, 808; compiler/crates/policy/src/policy.rs:74 |
| B-41 | Runtime supervisor | ANS source | - | structural-boundary | the supervisor crate has no dependencies and no source API; it reads module metadata only | cargo metadata --no-deps |
| B-42 | Runtime supervisor | Canonical TIR | R, module metadata only | structural-boundary | supervisor records read module identity metadata (module ID, generation ID, export table) and never TIR content | compiler/crates/supervisor/src/records.rs:27-55; tests/runtime-evolution/FEATURE-MAP.md:11 |
| B-43 | Runtime supervisor | Promotion policy and decision record | R | structural-boundary | supervisor reads rollout policy inputs (restart bounds, quiescence); no decision record writer exists in the supervisor crate | compiler/crates/supervisor/src/policy.rs; tests/runtime-evolution/FEATURE-MAP.md:49 |
| B-44 | Runtime supervisor | Translator report | - | structural-boundary | no translator dependency and no report API in the supervisor or runtime crates | cargo metadata --no-deps |
| B-45 | Human reviewer | ANS source | - | structural-boundary | no code path: the human reviewer writes only the governance review record (clause 5.10 note); review comment and decision records are not one of the six matrix resources | spec/architecture/themis-architecture-spec.md:277; spec/translation/themis-report.md:428-433 |
| B-46 | Human reviewer | Canonical TIR | - | structural-boundary | no code path: the human reviewer has no TIR write interface; clause 5.10 note | spec/architecture/themis-architecture-spec.md:277; tests/agent/run_agent_suite.py:1452-1480 |
| B-47 | Human reviewer | Assurance evidence | - | structural-boundary | no code path: THEMIS-REPORT-001 section 9 write table marks the human reviewer MUST NOT for the evidence package | spec/translation/themis-report.md:428-433 |
| B-48 | Human reviewer | Promotion policy and decision record | - | structural-boundary | no code path: promotion decisions are recorded by the policy engine (clause 5.8); clause 5.10 note gives the reviewer governance review records only | spec/architecture/themis-architecture-spec.md:277; spec/translation/themis-report.md:428-433 |
| B-49 | Human reviewer | Runtime generation | - | structural-boundary | no code path: no reviewer interface writes a runtime generation | spec/architecture/themis-architecture-spec.md:277 |
| B-50 | Human reviewer | Translator report | - | structural-boundary | no code path: THEMIS-REPORT-001 section 9 write table marks the human reviewer MUST NOT for the translation report; the reviewer writes review comments and decisions only | spec/translation/themis-report.md:428-433 |

## Recheck commands

```sh
cargo metadata --no-deps --format-version 1 --manifest-path compiler/Cargo.toml
cargo tree -p themis-verify --manifest-path compiler/Cargo.toml
grep -n 'AUTH_CASES' tests/agent/run_agent_suite.py
grep -n 'TRP-VR-18\|TRP-VR-19' tests/translator/run_translator_suite.py
grep -n 'P24\|POL-TRANSLATOR-NOT-EVIDENCE' tests/policy/run_policy_suite.py compiler/crates/policy/src/policy.rs
```

## Recorded gaps

- The policy engine row for assurance evidence and the human reviewer row for every resource are structural boundaries only; no suite case drives a write attempt from those components because no code path exists to attempt it.
- The verifier row is structural over the dependency graph (themis-diag and themis-tir only) and the runtime supervisor row is structural over an empty dependency set; no negative suite case was added for a crate with no writer API.

