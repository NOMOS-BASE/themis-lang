# Draft decision records for module imports and interfaces (D1-D4)

Status: **draft input for the lead and release process, not decision records.** Date: 1 January 2027. These four records are working drafts for the decisions that the module-import stage 2a implementation depends on. They are not in the decision register, they do not carry a `DECIDED` or `OPEN` status, and they do not change any specification, approval gate, release set or `spec/documentation-index.md` row. Promotion requires owner/lead review, allocation of record identifiers in `docs/decisions/`, the owning-specification updates and the approval process of [DR-IDX-D18](../../docs/decisions/DR-IDX-D18.md) and [THEMIS-VERSION-001](../../spec/compatibility/versioning-policy.md). Until then, cite the design note and this draft as design input only.

Each draft follows the section shape that a final record must carry: Decision, Alternatives, Test corpus, Agent task benchmark, Implementation cost, Correctness and safety analysis, Evidence link, Blocked acceptance criteria and Owner approval. The current implementation evidence is the accepted import slice (`e79bf9e` plus diagnostics follow-ups) and the stage 2a interface work described in [module imports prototype](../module-imports.md).

---

## D1 - Import declaration grammar and keyword compatibility

```text
Proposed record id: to be allocated (language register)
Decision id: D1 (working id; not a register row)
Owning specification: THEMIS-LANG-LDS-001 sections 3 and 13; grammar artifact THEMIS-GRAMMAR-001
Status: DRAFT (not a decision)
Date: 1 January 2027
Revisit condition: reopen if a V1 source cannot use import or as as an identifier under the adopted grammar, if the canonical printer cannot round-trip imports, or if a later import form (version clause, selective list) requires a different production.
```

### Decision (proposed)

1. Publish the import production as `import STRING as IDENT` at the top of a module body, after `do` and before any other module item.
2. Keep `import` and `as` **contextual** in the lexer and parser: they remain ordinary identifiers everywhere except at the start of an import declaration. The lexer keyword count does not change.
3. Publish qualified references in type and pattern positions as `alias.Type`, `alias.Enum.Variant` and `alias.Type { ... }`. Expression positions already parse as field chains. `import` and `as` as identifiers keep parsing; the V1 identifier compatibility test in `parser/tests/imports.rs` pins this.
4. Require an explicit alias; reject a missing `as`, a non-string module ID, a legacy-keyword alias, duplicate imports of one module ID, a duplicate alias and an import after an item. The parser emits the existing `SYN-*` codes; the workspace driver emits `MOD-ERR-*`.
5. Canonical text prints imports in declared order, one per line, after `do` and before all items. Resolution and interface hashing treat imports as a sorted set.
6. A grammar v1.4 artifact and its fixtures are a **release action**, not part of the stage 2a prototype. When published, the grammar prose must state the contextual status of `import` and `as` explicitly rather than silently reserving two V1 identifiers.

### Alternatives

- **A1 - Contextual identifiers (recommended, currently implemented).** No V1 source breaks; the parser needs a lookahead at module top only. Trade-off: a grammar reader must understand contextual recognition, and linters may prefer a reserved word. The top-of-body position makes the grammar unambiguous without a new token.
- **A2 - Reserve `import` and `as` in the lexer (grammar v1.4 keywords).** Simpler grammar and highlighters. Trade-off: it is a source-compatibility change for V1 code that uses either word as an identifier; it needs the v1.4 compatibility record and a lexer/allowlist/fixture re-baseline. Not chosen for the first increment; remains possible only under a decision record that states the V1 impact.
- **A3 - `import "ID" -> alias` using existing punctuation.** Avoids `as` entirely and adds only one contextual word. Trade-off: less familiar, but cheaper compatibility story if `as` proves contentious. Acceptable fallback; not implemented.
- **A4 - Path imports (`import "src/core/types.themis" as core`) or package-facade imports.** Rejected as the language-level key: identity would depend on layout or package shape and violate the stable-module-ID requirement of THEMIS-LANG-LDS-001 section 9.

### Test corpus

- `compiler/crates/parser/tests/imports.rs`: imports and canonical idempotence, V1 identifiers `import`/`as`, import-after-item rejection, missing `as` and missing string, qualified type/pattern parsing, legacy-keyword alias rejection, exportable record/enum grammar.
- `tests/imports/cases/negative/{import_after_item,missing_as}` and the positive workspace cases.
- Future grammar v1.4 fixtures: round-trip of the positive import cases and the V1 identifier compatibility case; canonical printer goldens.

### Agent task benchmark

not_applicable - the decision changes source spelling and parser acceptance, not the agent API or benchmark arms. The existing diagnostics/agent suites use registered codes and are unaffected unless a new diagnostic code is added.

### Implementation cost

Already paid in the prototype: parser lookahead and qualified-name parsing, canonical printer rules and tests. Publishing grammar v1.4 and fixtures adds a grammar artifact revision, canonical goldens and conformance count updates; no compiler rewrite is expected if the contextual decision is kept.

### Correctness and safety analysis

The parser recognises `import` only at module top before any item and `as` only after the import string. A V1 source cannot begin a module body with an identifier item, so the lookahead cannot steal a valid V1 item. The three compatibility tests observe that `fn import (as: Int)` and `let import = as add 1` still parse. Qualified names are represented as dotted `Ident`s until the linker rewrites them, so the type checker never sees a dotted name from a valid workspace. Scope: import/export syntax only; import resolution and visibility are covered by D3 and the module design.

### Evidence link

`docs/design/module-import-resolution.md` sections 3.2 and 3.6; `compiler/crates/parser/tests/imports.rs`; `docs/module-imports.md`.

### Blocked acceptance criteria and owner approval

Blocked until grammar v1.4 is approved and the owning specification records the contextual-keyword rule. Owner approval: pending. If the release chooses A2 instead, the V1 compatibility impact must be recorded and the parser tests updated.

---

## D2 - Exportable types and traits, and the public-type rule

```text
Proposed record id: to be allocated (language register)
Decision id: D2 (working id; not a register row)
Owning specification: THEMIS-LANG-LDS-001 sections 9 and 13; grammar artifact THEMIS-GRAMMAR-001; TIR schema owner for export kinds
Status: DRAFT (not a decision)
Date: 1 January 2027
Revisit condition: reopen if exported traits are needed by a real cross-module use case, if an exported record/enum needs a non-public field or opaque representation, or if the public-type rule blocks a legitimate standard-library or package API.
```

### Decision (proposed)

1. Extend the exportable declaration set to `export version N (fn | capability | const | record | enum | trait)`. Stage 2a implements and tests `record` and `enum`; `trait` is specified here and deferred until imported traits/impl coherence are in scope.
2. An exported record exposes its full field list (names and types) and an exported enum exposes its variants and payload types. Exporting a type is the only way another module may name it; field names are part of the interface record.
3. **Public-type rule:** every named type appearing in an exported signature, in an exported type definition's fields or variants, or in a generic bound must be built-in, locally exported by the same module, or imported and exported by the imported module. A local private type, private capability or private trait bound leaks and is rejected (`MOD-ERR-PRIVATE` in the stage 2a extractor; the import-tool diagnostic codes are registered in registry 0.0.8).
4. Exported type declarations are not runtime exports: the TIR export table stays limited to `fn`, `capability` and `const`, so `export version N record|enum` is normalized to a plain type declaration before checking and lowering. A future TIR interface record carries the public type definitions.
5. Trait exports, imported traits in `impl` heads and cross-module orphan/coherence rules are part of the trait increment, not of the first exported-type increment. Until then a private local trait bound in an exported signature is rejected by the public-type rule.
6. Export version integers are per-export change markers and enter the interface hash; they are not package versions.

### Alternatives

- **A1 - `export version N record|enum|trait` (recommended).** Reuses the existing export table and version marker; keeps one visibility mechanism. Trade-off: it changes the exportable grammar and requires a TIR/interface representation for public type definitions. The parser and interface record for record/enum are implemented; trait export follows.
- **A2 - Add a `pub` modifier on declarations.** More familiar in some languages, but duplicates the existing `export version N ...` mechanism and changes the declaration grammar for every item. Rejected.
- **A3 - Export a whole module by default (`export module`) or make all package types visible.** Convenient for small programs but reintroduces implicit visibility and breaks explicit-import/no-implicit-global rules. Rejected.
- **A4 - No exported types (only functions/constants/capabilities).** Rejected: a public function cannot name its record/enum result, so it blocks real imports; the first prototype's `import_types` case would be impossible.
- **A5 - Structural/duck-typed records only, no exported nominal types.** Rejected: nominal identity and layout are needed for TIR and ABI; structural aliases might be added later without removing nominal exports.

### Test corpus

- `tests/imports/cases/positive/{import_types,interface_pins}`: exported record/enum in signatures, qualified types and patterns, public type in an exported entry signature.
- `tests/imports/cases/negative/{private_type,private_public_type,private_public_record}` and the extractor unit tests for private return type, private field type, private enum payload, private capability and private trait bound.
- Future trait increment: exported trait and impl fixtures, cross-module orphan tests, imported trait in an impl head.
- Interface records include exported type definitions; a field/variant change changes the hash (tested in `tests/interface.rs`).

### Agent task benchmark

not_applicable - no agent benchmark arm is affected by exportability of types. The agent API operates on ANS/TIR and diagnostics; it will inherit any new diagnostic code through the registry.

### Implementation cost

Record/enum parsing, canonical printing and interface extraction are implemented. Remaining cost: a TIR/interface home for exported type definitions beyond the interface record, the trait increment (grammar, checker, coherence, interface, TIR/ABI), and public-type checks for imported types in the checker rather than only the local extractor.

### Correctness and safety analysis

The extractor rejects private local types in exported signatures before hashing, so a published interface cannot name an unexported nominal type. Imported types are canonicalized to `{module_id, name}` in the interface record and the linker checks that the target exports them before merged lowering; a consumer-side check against the provider interface must replace that in stage 2b/2c. The public-type rule is implemented for local records/enums/private capabilities/private trait bounds; imported-type and trait-bound import cases are covered by the design's stage 2b acceptance. Scope: exported surface of a module; private bodies may use any private type.

### Evidence link

`docs/design/module-import-resolution.md` sections 3.3 and 4.3; `compiler/crates/modules/tests/interface.rs`; `tests/imports/cases/positive/import_types` and negative `private_*`; `docs/module-imports.md` section 2.

### Blocked acceptance criteria and owner approval

Blocked until the owning language specification and TIR/ABI owners accept the exportable production and the public-type rule; the trait increment needs its own implementation and coherence tests. Owner approval: pending.

---

## D3 - Module interface record and interface hash

```text
Proposed record id: to be allocated (architecture register)
Decision id: D3 (working id; not a register row)
Owning specification: THEMIS-ARCH-LANG-001 sections 7.1 and 11; THEMIS-ARCH-LANG-001 section 13 (build plan/provenance); TIR schema for module imports
Status: DRAFT (not a decision)
Date: 1 January 2027
Revisit condition: reopen if a consumer needs a different hashing profile (for example CBOR or a shared TIR digest), if package or compiler identity must enter the hash, if target/ABI pins move, or when traits/impl heads or generic instantiation identities need interface coverage.
```

### Decision (proposed)

1. Define `themis.module_interface.v1` with the closed top-level fields implemented in `themis-modules`: `schema_version`, `module_id`, `abi_profile_version`, `target_triple`, `tir_schema_version`, `exports`, `types`, `imports`, `package`, `interface_hash` and `compiler`.
2. `interface_hash` is a digest record `{canonicalization_version: "jcs-rfc8785-1", hash_algorithm: "sha-256", digest}`. The hash input is the JCS (RFC 8785) canonical JSON of `{schema_version, module_id, abi_profile_version, target_triple, tir_schema_version, exports, types, imports}` in that sorted-key form. `package` and `compiler` are metadata outside the hash.
3. Exports and types are sorted by name. Exported function signatures carry alpha-normalized generic parameters (positional index plus bound), a lifetime-parameter count, parameter types/modifiers/grant `requires` rights (parameter names excluded), the result type, sorted effect names and the dependent marker. Exported constants carry type and literal value (budget excluded). Exported capabilities carry class. Exported records/enums carry fields/variants and public type definitions. Parameter names, generic/region names, display names, file paths, generation IDs, comments and bodies do not enter the hash.
4. `imports` is sorted by module ID and records each direct import with the provider `interface_hash` the module was checked against. A provider interface change therefore changes consumer hashes. Extension fields may not appear in the interface record without a new record version; `exports`/`types` entries are closed for this increment.
5. Compatibility is exact interface-hash equality; no semver-compatible interface subset is invented. A manifest-level pin is verified by exact equality in the prototype (fail closed with `MOD-ERR-INTERFACE-MISMATCH`); an unsupported record/hash version fails with `MOD-ERR-INTERFACE-VERSION`. The canonical plan/provenance/TIR import record will carry the same digest.
6. The record is extracted from the parsed exported surface only, never from private bodies, so interface extraction can run before a provider body is compiled. The prototype tool `themis-interface` and the workspace driver share one implementation.

### Alternatives

- **A1 - Hash canonical source text or the full module TIR.** Simple, but a body-only change alters the hash and forces unnecessary dependent rebuilds; it also binds formatting/private code. Rejected.
- **A2 - Use the existing TIR hash pipeline (CBOR domain-tagged) rather than JCS.** Reuses infrastructure, but the design chooses a portable canonical JSON record for interfaces and the build plan; a shared digest utility can still back both. Recommend JCS for the interface record; revisit only if the TIR owner requires one hash profile.
- **A3 - Include `package`, `compiler`, display names or file paths in the hash.** Rejected: package identity belongs to the build plan/lock, compiler identity is provenance, and display/path changes are not contract changes. Keeping them outside the hash keeps identical interfaces reproducible across renames and tool versions.
- **A4 - Per-export SemVer or a human interface version number.** Rejected for the first increment: per-export versions already mark changes and exact hash equality is fail-closed. A version clause or authored SemVer can be added later over the same record.
- **A5 - Interface record with open extension fields.** Forward-compatible but makes exact hashing and closed validation ambiguous. Closed fields per record version; additions bump the record schema.

### Test corpus

- `compiler/crates/modules/tests/interface.rs`: body/comment/private-item/param-name independence; signature/version/effect/const/capability/field/variant/export-set changes; import alias and import-order independence; provider-hash binding; canonical round-trip; tampered record and unsupported record/algorithm; CLI determinism; manifest pin acceptance and mismatch.
- `tests/imports/cases/positive/interface_pins` and negative `interface_mismatch`, `interface_export_version`, `interface_pin_version`; diagnostics snapshots `MOD-ERR-INTERFACE-MISMATCH` and `MOD-ERR-INTERFACE-VERSION`.
- Future: interface records for traits/impls, generic instantiation identity and package fields once the owning stages exist.

### Agent task benchmark

not_applicable - the interface hash is a build/contract artifact, not a source-facing benchmark arm. The agent query surface will expose the digest through build provenance when that record exists.

### Implementation cost

Paid in the prototype for extraction, hashing, verification, pins and tests. Remaining: `themis.module_interface.v1` schema/record artifact in the architecture or TIR specification, shared ABI/target constant with `themis-llvm`, interface hash in build plan/provenance and TIR `module.imports`, package field, and interface records for traits/impls and traits-coherence data.

### Correctness and safety analysis

The body-independence property is tested by changing private bodies, private names, comments and formatting while requiring an equal digest. Surface changes are tested to change the digest. The digest is recomputed on `verify` and by the driver; a tampered record or a stale manifest pin fails closed. The extractor canonicalizes imported named types to `{module_id, name}`; imported-type exportability is checked by the linker until a consumer-side interface check lands. Prototype limits: refinement predicates and non-literal exported constants fail closed (`MOD-ERR-UNSUPPORTED`); package is null; ABI/target constants are mirrored from `themis-llvm`; the record is not yet a published JSON schema fixture. Scope: single-package, non-cyclic module interfaces; import cycles are rejected.

### Evidence link

`docs/design/module-import-resolution.md` sections 3.4 and 4.3; `compiler/crates/modules/src/interface.rs`; `compiler/crates/modules/tests/interface.rs`; `tests/imports/cases/positive/interface_pins`; `tests/diagnostics/snapshots/module/MOD-ERR-INTERFACE-*.json`; `docs/module-imports.md` section 2.

### Blocked acceptance criteria and owner approval

Blocked until the architecture/TIR owners accept the record shape, hash input and hash profile and a published schema/fixture exists. Owner approval: pending.

---

## D4 - TIR imports and external references

```text
Proposed record id: to be allocated (TIR/architecture register)
Decision id: D4 (working id; not a register row)
Owning specification: THEMIS-TIR-SCHEMA-001 (schema, canonical form, validator); THEMIS-ARCH-LANG-001 sections 7.1 and 11; THEMIS-ABI-001 for external slots
Status: DRAFT (not a decision; no code implemented)
Date: 1 January 2027
Revisit condition: reopen if the ABI cannot expose a stable external dispatch slot for a linked library module, if interface hashes change form, or if the first implementation shows that external type identity and dispatch cannot be validated per module without a new instruction kind beyond the additive set below.
```

### Decision (proposed)

1. Add an additive TIR increment under a new TIR schema/canonical form version (exact version numbers to be fixed with the TIR owner; V1 documents without imports remain valid during the compatibility window):
   - optional `module.imports` array, sorted by `module_id`, each entry with provider `interface_hash`, ABI/TIR version fields and referenced export entries (kind, name, version, signature); declared-but-unused imports keep an entry with an empty `exports` array;
   - optional `module_id` on external named record/enum type objects; local named types omit it, so V1 local meaning is preserved; nested named types carry their identity;
   - a new instruction kind `dispatch_external` for a call to an imported exported function with `module_id`, `export_name`, `export_version`, arguments and result type; local `call`, `dispatch`, `fn_ref` and `call_indirect` keep their local meaning.
2. Validator/verifier rules: every external target must be in `module.imports`; export kind/version/signature/arity/types must agree; a private or undeclared target is rejected; copied import signatures must match the provider interface hash; canonical form and `tir_hash` include the new fields; V1 documents without imports validate unchanged.
3. Imported exported constants: recommend an additive `const_ref_external` (or an equivalent external const reference) in the same increment if the TIR owner accepts the size; otherwise reject imported constants in external positions with a documented unsupported-feature diagnostic and keep the merged prototype's support out of the separate-compilation contract.
4. Imported capabilities and grant identity: defer until the ABI combined-grant-table decision. Until then reject imported capabilities in external positions with a clear unsupported-feature diagnostic rather than lowering to local references. Cross-module function values follow `dispatch_external` plus an external function reference or are rejected first.
5. Only after the TIR increment is validated and fixture-tested does the driver emit per-module TIR; merged lowering stays behind a prototype flag until the link path is green and is then removed from the default driver. The `themis.module_interface.v1` hash from D3 is the provider hash recorded in `module.imports`.

### Alternatives

- **A1 - Keep merged lowering as the permanent model.** Simplest and already working, but it prevents separate compilation, per-module objects, interface caching, ABI external slots and reload; the owner requirement is explicit multi-module support. Rejected as the end state; kept as a prototype/regression path.
- **A2 - Direct external symbol calls without `dispatch_external`.** Faster codegen and fewer TIR kinds, but callers hard-code target function symbols and lose stable dispatch-slot replacement for reloadable generation changes. Rejected as the default; a sealed-build optimization is possible later.
- **A3 - Add external references as an out-of-band linker table without changing TIR.** Keeps TIR unchanged but hides import contracts from the validator and makes per-module verification impossible. Rejected.
- **A4 - Resolve imports by AST inlining or source composition.** Avoids TIR changes but is exactly the merged/text-composition model; it cannot carry interface hashes or ABI boundaries. Rejected for the contract.
- **A5 - Implement imported constants/capabilities immediately in the same increment.** Bigger TIR/ABI surface and capability grant tables; risks blocking the first per-module build. Recommend constants if small and capabilities after the grant-table decision.

### Test corpus (to be added with the implementation)

- Positive: external call `dispatch_external`, external named type, multiple imports, declared-but-unused import, deterministic canonical order; two-module and three-module programs built from per-module objects.
- Negative: unknown import module, missing export, wrong export version, signature/arity/type mismatch, private export reference, module ID/type mismatch, import contract hash mismatch, external reference without `module.imports`, local `dispatch` to an external name, V1 document with no imports still valid.
- Interface/link negatives: provider hash mismatch via manifest pin or link verifier; duplicate module ID; duplicate export slot; library module defining `themis_main`; ABI/target mismatch.
- Determinism: TIR, object and executable bytes identical across two builds and across file/import order.

### Agent task benchmark

not_applicable - TIR import representation is not a source-facing benchmark arm. The verifier/agent TIR fixtures will be extended with the new positive/negative documents; benchmark arms are unaffected unless the TIR schema version enters their pinned oracle, in which case the owning benchmark/baseline record is re-pinned.

### Implementation cost

Not yet measured. Expected work: TIR schema/canonical form bump and validator/verifier rules; `tir-lower` external resolution and interface-hash emission; LLVM external slot lowering and combined entry grants; driver per-module build plan and link verifier; interface fixtures and per-module build tests; ABI profile increment. The stage 2a extractor and hash remove the interface-extraction unknown from this estimate.

### Correctness and safety analysis

The additive design keeps V1 single-module documents and artifacts valid (omitted imports/local types keep local meaning). Fail-closed validation ties every external reference to a declared import and a verified provider interface hash. The main risks are ABI slot correctness, combined entry grants/capability boundaries and cross-module termination/effect/coherence checks; these belong to the ABI and link-verifier stages and must be covered before the default flips. Scope: static single-package multi-module builds first; cross-package interfaces and runtime reload follow in their own stages.

### Evidence link

`docs/design/module-import-resolution.md` sections 4.4 and 4.5; stage 2a interface record in `compiler/crates/modules/src/interface.rs`; `docs/module-imports.md` section 3 (merged-lowering limits).

### Blocked acceptance criteria and owner approval

Blocked until the TIR owner accepts the additive schema/canonical form version and the ABI owner accepts external dispatch slots and combined entry grants. Owner approval: pending. No TIR, ABI or grammar artifact is changed by this draft or by stage 2a.
