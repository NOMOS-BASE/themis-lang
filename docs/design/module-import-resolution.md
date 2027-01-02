# Module imports, source layout and package resolution: design proposal

Status: design proposal (non-normative). Date: 1 January 2027; implementation status updated 2 January 2027. This note proposes post-V1 language, driver, package, TIR, ABI, runtime and selfhost changes. It was written before implementation; stages 2 (single-package static modules) and 3 (packages, MVS and versioned interfaces) have since landed in part, while the remaining stages and limits are tracked below and in [module imports](../module-imports.md). The baseline/current-tree observations in section 1.2 describe the tree when the proposal was written; section 4.2 and the stage table record the current status.

## 1. Purpose, scope and terms

The owner asked two questions: why `selfhost/compiler.themis` is one large file, and how multiple files, folders, modules and packages should refer to each other. This note answers both, records the gap between the current tree and the language specification, and proposes a concrete design with alternatives, staging, tests and explicit non-claims.

Terms used in this note:

| Term | Meaning in this note |
|---|---|
| Module | One Themis source unit with one `module NAME id "STABLE.ID"` declaration. A module is the compile and import unit. |
| Stable module ID | The string in the `id "..."` field of a module declaration. It is independent of the display name (`module NAME`) and of the file path. |
| Package | A versioned distribution unit described by `themis.manifest.json` and pinned by `themis.lock.json`. A package contains zero or more modules. |
| Import | An explicit module-to-module dependency declared in source: `import "STABLE.ID" as alias`. |
| Module interface | The compiled public surface of a module (exports, signatures, exported types, effects, capability requirements, import contracts) with a content hash. |
| Build plan | The driver's deterministic table of packages, modules, source paths, entry module and interface hashes derived from the manifest, lock, MVS resolver and module imports. |
| Reloadable unit | One module plus one generation of that module, as fixed by [THEMIS-ARCH-LANG-001](../../spec/architecture/themis-architecture-spec.md) and [THEMIS-REVEVO-001](../../spec/runtime/themis-runtime-evolution.md). |

This is a design note, not a specification. Lowercase `must` and `should` below express design requirements of the proposal, not normative language rules. Proposed keywords, record names, record fields, JSON shapes, error-code names, schema versions and CLI flags are drafts; every one of them requires its owning artifact and decision record before implementation.

## 2. Current state and the gap against the specification

### 2.1 What the owning specifications require

[THEMIS-LANG-LDS-001 section 9](../../spec/language/themis-language-design-spec.md) requires:

- modules with stable identities independent of display names;
- public interfaces with versioned semantic and ABI contracts;
- deterministic dependency resolution and explicit imports;
- no implicit global dependency injection.

[THEMIS-ARCH-LANG-001 section 13](../../spec/architecture/themis-architecture-spec.md) adds local package manifests and lock records, deterministic minimal version selection (MVS), a content-addressed immutable package store, yank handling without deletion, and build provenance. [THEMIS-ARCH-LANG-001 section 7.1 and section 11](../../spec/architecture/themis-architecture-spec.md) add stable module IDs, generation IDs, versioned export tables and dispatch indirection for reloadable units. [THEMIS-TIR-SCHEMA-001](../../spec/tir/themis-tir-schema.md) owns the per-module TIR document, export table and `dispatch` instruction. [THEMIS-ABI-001](../../spec/abi/themis-abi-arm64.md) owns module symbol naming, dispatch slots and the module metadata record. [THEMIS-REVEVO-001](../../spec/runtime/themis-runtime-evolution.md) owns the reloadable-unit manifest, loader checks and generation rules. [THEMIS-PKG-001](../../spec/packaging/themis-package-manifest.md) owns the concrete manifest, lock, resolver, store and provenance records.

The specification therefore already requires explicit imports and deterministic dependency resolution. Source-level imports are not a new extension of the V1 feature list; they are an unsatisfied part of the existing requirement. The concrete syntax and resolution rules are a post-V1 design because grammar v1.3 does not express them and the V1 compiler does not implement them.

### 2.2 What the tree contains

The following statements are measured from the current tree.

**Grammar and parser.**

- Grammar v1.3 in [themis-grammar-v1.ebnf](../../spec/grammar/themis-grammar-v1.ebnf) and [themis-grammar-v1.md](../../spec/grammar/themis-grammar-v1.md) has no `import` or `use` production. A file contains one `module NAME id "STABLE.ID" generation N aliasing tree_borrows ... do ... end` declaration.
- The parser's top-level parse consumes one `module_decl` and then requires end of input. Two module blocks in one file are rejected. There is no syntax for another module reference, an alias, a qualified name in type or pattern position, or a list of imported names.
- `load "path"` and `unload NAME` are statement forms in [parser.rs](../../compiler/crates/parser/src/parser.rs), not imports. [lower.rs](../../compiler/crates/tir-lower/src/lower.rs) lowers both to the `unsupported_construct` placeholder instruction, and [validate.rs](../../compiler/crates/tir/src/validate.rs) permits `unsupported_construct` only for `load` and `unload`. They are runtime-lifecycle spellings with no compile-time dependency semantics.

**Type checking of multiple files.**

- `themis-check FILE...` and `check_sources_with_profile` accept several module sources in one invocation. The test suite exercises multi-file builds: [RESULTS.md](../../tests/type/RESULTS.md) records that C2 allows one module per file, so orphan-rule fixtures use two files, and [tests_budget.rs](../../compiler/crates/typeck/src/tests_budget.rs) has a cross-module const reference test.
- Cross-module lookup in [check.rs](../../compiler/crates/typeck/src/check.rs) is an implicit build-global name lookup. `lookup_type` and `lookup_value` first check the current module, then search every other module in the invocation by unqualified name. If exactly one module declares the name, that declaration is used. If two or more modules declare it, the checker emits `TYP-DUPLICATE-DECL` with the constraint text `name is declared in more than one module of the build; V1 has no import/use to disambiguate`.
- That lookup does not consult the export table or declaration visibility. A private function or a non-exported record in one module is visible to another module in the same invocation if the name is unique. Modules have no explicit dependency list and no alias scope.

**Lowering, TIR, ABI and build driver.**

- [themis-lower](../../compiler/crates/tir-lower/src/bin/themis_lower.rs) lowers one source file or standard input to one TIR module. TIR contains one `module` object with `module_id`, `generation_id`, `export_table`, `declarations` and `functions` ([THEMIS-TIR-SCHEMA-001](../../spec/tir/themis-tir-schema.md)).
- `call` targets a local function id `f<n>` or a local specialization identity. `dispatch` targets an `export_name` in the same document's export table. `export_table` entries describe exports of this module only. No TIR field names another module, an imported interface, or an external function, type, constant or capability.
- [themis-build](../../compiler/crates/llvm/src/bin/themis_build.rs) accepts exactly one source path (or one `--tir` document). It lowers one module to LLVM IR, compiles one object and, for an executable, links that object with the startup object and the host-runtime archive in [build.rs](../../compiler/crates/llvm/src/build.rs). `--lib` produces one library object for one module. No command accepts a module graph or several Themis module objects.
- [THEMIS-ABI-001 section 3.2](../../spec/abi/themis-abi-arm64.md) states that a native program is an executable built from exactly one Themis module that declares a program entry. [THEMIS-ABI-001 section 3.3](../../spec/abi/themis-abi-arm64.md) does define external symbol names `_themis_<esc(module_id)>__<esc(export_name)>` and external dispatch slot symbols `_themis_slot_<esc(module_id)>__<esc(export_name)>`, and [THEMIS-ABI-001 section 7.1](../../spec/abi/themis-abi-arm64.md) defines `themis.module_meta.v1`. The ABI can name cross-module symbols, but no TIR instruction or driver path references them, and the one-module executable rule blocks a multi-module link.

**Packages, manifests and the resolver.**

- [THEMIS-PKG-001](../../spec/packaging/themis-package-manifest.md) and [manifest.rs](../../compiler/crates/pkg/src/manifest.rs) define a closed manifest record `themis.package_manifest.v1` with `name`, `version`, `source_revision`, `content_hash`, `dependencies`, `targets`, `capability_requirements`, `license`, `policy_metadata` and `provenance`. The record has no module list, source map, entry field, export map or interface map.
- [resolver.rs](../../compiler/crates/pkg/src/resolver.rs) implements package-level MVS: it takes the maximum lower bound of all requirements, rejects conflicting exact requirements, chooses the smallest available version that satisfies every requirement and is not yanked, and iterates to a fixed point over the package requirement graph. [lock.rs](../../compiler/crates/pkg/src/lock.rs) pins package `name`, `version`, `content_hash`, `source` and `yank_status`, plus resolver identity, version, policy, tie-break and `source_revision`. [store.rs](../../compiler/crates/pkg/src/store.rs) stores immutable package entries under `<store>/<algorithm>/<shard>/<digest>/content/...`.
- [cli.rs](../../compiler/crates/pkg/src/cli.rs) exposes `resolve`, `verify-lock`, `add`/`put`, `build-provenance` and `repro`. It has no build command and does not invoke the parser, checker, lowerer or linker. A package's module IDs, files and exported interfaces are not part of the package record or the dependency graph.
- The standard library in `std/` contains 27 `.themis` modules with module IDs such as `std.core.types` and `std.http.router`. The tree has no `themis.manifest.json` or `themis.lock.json` for `std/`; the modules are standalone sources built and tested one at a time.

**Tests and fixtures.**

- Stdlib fixtures with a `driver` source are composed by [compose.rs](../../tests/stdlib/harness/src/compose.rs): the driver snippet is inserted before the last top-level `end` line of the module source, producing one module file with two sets of declarations. [modes.rs](../../tests/stdlib/harness/src/modes.rs) then runs the checker, lowerer and build driver on that composed file. The composition is a harness workaround for the absence of imports, not a language feature.
- The stdlib LOAD fixtures build one module object, lower one TIR document and load one unit in the runtime harness. The selfhost corpus links one module object with a generated C driver in [run_full_corpus.py](../../tests/selfhost/corpus/run_full_corpus.py).
- The selfhost compiler is a single module `selfhost_compiler id "selfhost.compiler"` in [compiler.themis](../../selfhost/compiler.themis). At the working tree when this note was written (commit `36d8c8a` plus the in-flight R6 selfhost changes), the file is 4,679 lines and 299,055 bytes with 660 function declarations (658 non-exported functions and 2 exported functions, `check_program` and `compile_program`). The committed baseline at `36d8c8a` is 3,271 lines, 215,437 bytes and 463 function declarations. [selfhost-bootstrap.md](./selfhost-bootstrap.md) records that the declared subset has one module per file and no imports; [THEMIS-SELFHOST-001](../../spec/selfhost/themis-selfhost-bootstrap.md) lists multiple modules and imports among the features outside the bootstrap subset.
- [run_selfhost_suite.py](../../tests/selfhost/run_selfhost_suite.py) compiles the single file `selfhost/compiler.themis` through stage0, stage1 and stage2, and compares stage1/stage2 TIR bytes and stage2/stage3 object bytes. The selfhost compiler's exported entry points (`check_program`, `compile_program`) take one source `Text` and return one TIR document `Text`.

**Why `selfhost/compiler.themis` is one file.**

The single-file shape is forced by four absences, not by a preference for one file:

1. Grammar v1.3 has no import or module-reference production.
2. The parser enforces one module per file.
3. The compiler driver, linker and ABI executable rule accept one module.
4. The selfhost compiler consumes one source text and emits one TIR module, and its own declared subset excludes multiple modules and imports.

A split source tree would therefore have no way to make one part refer to another part except by textual concatenation into one module. One file is the only layout that compiles under the current toolchain and remains self-compilable.

### 2.3 Gap table

| Requirement | Present in the tree | Missing or inconsistent | Consequence |
|---|---|---|---|
| Stable module identity independent of display names | `module ... id "..."`, TIR `module_id`, `module_name`, ABI symbol escaping, reloadable-unit `module_id` | Source cannot refer to another module by that identity; manifest does not map module IDs to files; no ownership rule for module IDs | Identity exists but is only a label inside one file; imports and packages cannot connect to it |
| Explicit imports and deterministic dependency resolution | Package-level manifest dependencies, MVS resolver, lock and store; multi-file type checking | No import production; type checker sees all supplied files as one global namespace; no module dependency graph; driver takes one source | Multi-module programs are either unsupported (driver) or rely on file-set ordering and global names (type checker) |
| No implicit global dependency injection | Single-module programs | Cross-module unqualified lookup in `themis-check FILE...`; private declarations are visible; no alias scope | Violates [THEMIS-LANG-LDS-001 section 9](../../spec/language/themis-language-design-spec.md); name collisions produce `TYP-DUPLICATE-DECL`, and a unique private name leaks |
| Visibility and public interfaces | `export version N fn`, `export version N capability`, `export version N const`; export table; `visibility` on TIR functions | Records, enums and traits are not exportable; lookup ignores visibility; only fresh per-export version integers exist, not a module interface contract | A module cannot publish a type used in its public signatures; private items leak; no versioned module interface |
| Versioned semantic and ABI contracts | ABI profile version, TIR schema version, per-export `version`, package SemVer, package content hash, build provenance | No compiled module-interface record or interface hash; no check that provider and consumer agree on signatures, layout or effects; reloadable-unit manifest has no imports or interface hash | Signature and ABI drift across separately compiled modules is undetected until link or run; reload change classification cannot cover interfaces |
| Separate compilation and multi-module linking | `themis-lower` single module to TIR; `themis-build --lib` single module object; ABI external symbol and slot names; runtime loader for one unit | No external-reference TIR instruction, no import table in TIR, no module-graph driver, no multi-object link, no import-aware loader | One executable per module; driver cannot build a multi-module program |
| Deterministic package/module build | MVS package resolver, lock record, content-addressed store, package provenance | Manifest has no modules; resolver does not emit a module table; build plan absent; interface hashes absent | Package resolution is deterministic, but the resolved packages do not become source files or modules for the compiler |

## 3. Proposed source syntax and name resolution

### 3.1 Identity: stable module IDs, not paths

The proposal keeps the existing module header identity `id "STABLE.MODULE.ID"` as the only source-level module reference key.

- An import names a stable module ID string. It never names a file path, a folder, a display name or a package directly.
- A module's file path is resolved by the driver from the build plan. Moving a file inside a package changes only the manifest path or build plan, not the import, as long as the module ID is unchanged.
- A module ID is globally unique in one build plan. Duplicate IDs are an error even when the two files are in different packages, because a consumer cannot distinguish them by ID.
- Proposed module ID constraint: the ID matches the existing reloadable-unit manifest pattern `^[A-Za-z0-9][A-Za-z0-9._-]*$` and is ASCII. Existing IDs such as `selfhost.compiler`, `std.core.types` and `themis.demo.core` satisfy it. The `module NAME` display name remains a separate, non-identifying name.
- Package ownership: the manifest's `modules` map (section 4.2) binds each module ID to one package and one package-relative source path. A package may own several module IDs. The proposal recommends a package-name prefix (`demo_app` owns `demo_app.*`) but does not make the prefix mandatory, so existing IDs such as `std.core.types` can be packaged under a package named `std` without renaming.
- The runtime generation (`generation N` in source, `generation_id` in TIR) is not part of a source import. Source imports bind the stable module ID and the compiled interface hash. The loader chooses the current generation at load time. Two generations of one module ID are two implementations of the same interface only when their interface hashes agree; an interface change produces a different interface hash and requires a new build or a declared compatibility decision.

### 3.2 Proposed import and qualified-reference syntax

This is a proposed grammar extension (grammar v1.4 draft, not published). It adds two keywords, `import` and `as`, and one qualified-name form. Both keywords are ordinary identifiers in grammar v1.3, so the extension is a source-compatibility change for any V1 source that uses `import` or `as` as identifiers; the decision record for the grammar bump must resolve that. The alternative in section 3.6 avoids `as` by using an existing punctuation token.

Illustrative EBNF:

```ebnf
module_decl: "module" IDENT "id" STRING "generation" INT
             "aliasing" "tree_borrows" termination_clause? "do" _sep
             import_decl* module_item* "end"
import_decl: "import" STRING "as" IDENT _sep
qualified_name: IDENT ("." IDENT)+
```

Rules:

- `import` declarations appear at the top of the module body, after `do` and before any other module item. An import after a record, function, trait or `low_level` block is a syntax error. Imports are not allowed inside a `low_level` block in the first increment.
- `STRING` is the target's stable module ID. `IDENT` is the local alias. The alias is required; there is no default alias derived from the last ID segment and no wildcard or glob import.
- The same module ID may be imported once per module. Two imports of the same ID with different aliases are rejected; a module may not import itself; two imports cannot use the same alias.
- The alias is a reserved module-level name. It cannot collide with a top-level type, function, constant or capability declaration in the same module, nor with a local binding in any function body of that module. This keeps `alias.name` unambiguous and avoids shadowing rules that depend on scope.
- Imports are unconditional. There are no conditional, build-profile, target-specific or optional imports in source. Target and profile differences are resolved by the build plan, never by source-level conditionals.
- Canonical printing preserves the declared order of import declarations, one per line, before all other items. Resolution and interface hashing treat imports as a set sorted by module ID; duplicate detection is order-independent.

Qualified references:

| Position | Proposed form | Example |
|---|---|---|
| Type | `alias.TypeName` with optional generic arguments | `core.widget`, `core.box <Int>` |
| Function, const or capability value | `alias.name` | `core.make_widget(n)`, `audit.limit` |
| Trait in an impl head | `alias.TraitName` | `impl audit.auditable for core.widget do ... end` |
| Enum variant in expression or pattern | `alias.EnumName.VariantName` | `core.kind.ready`, `core.kind.ready(n)` |
| Record pattern | `alias.RecordName { field: pattern }` | `core.widget { id: i }` |

Expression grammar already parses `alias.name(args)` as field access plus call and `alias.Enum.Variant(args)` as a longer field chain. Type and pattern positions need the new qualified-name production. Resolution treats the first segment as an import alias; because aliases cannot be shadowed by local bindings, the rule is deterministic. The two-segment form `alias.Variant` is not proposed for enum variants in the first increment; the explicit `alias.EnumName.VariantName` path avoids collisions between two exported enums that use the same variant name.

Example module:

```themis
module demo_app id "demo.app" generation 1 aliasing tree_borrows do
  import "demo.core.types" as core
  import "demo.audit.log" as audit

  export version 1 fn run (n: Int) -> core.widget effects none do
    let w: core.widget = core.make_widget(n)
    audit.write_log(w.id)
    ret w
  end
end
```

The example is illustrative. It assumes `record widget { id: Int }` is exported from `demo.core.types` and that the `audit.write_log` call has the effects required by the caller's declared effect set; an implementation fixture must make the effects and capability rules agree. All identifiers in the example follow the lower_snake_case policy of DR-LDS-O02.

### 3.3 Visibility, aliases and the public-type rule

- Only declarations explicitly exported with `export version N ...` are visible to importers. A private `fn`, `record`, `enum`, `trait`, `const` or `capability` is local to its module and cannot be named through an alias.
- V1 exportable declarations are `fn`, `capability` and `const`. The proposal extends the exportable production to `record`, `enum` and `trait` so a public function signature can name a public type. A draft production is `export version INT (fn_decl | capability_decl | const_decl | record_decl | enum_decl | trait_decl)`. All exported declarations are versioned in the module interface; export version integers remain per-export change markers.
- Public-type rule: every named type appearing in an exported signature, an exported type definition's fields, or an exported trait signature must be built in, locally exported by the same module, or exported by another module and imported by this module. A public signature must not leak a private nominal type. Structural record types may appear only when all referenced named types obey the same rule.
- Trait implementations are not import-bound in source. An impl may target a trait from an imported module and a type from an imported module, subject to the existing orphan rule (an impl is valid only if the trait or at least one type in the impl head is local). The build/link coherence check needs the interface records of the modules involved; the impl head's module ownership is the module that declares the impl.
- Import aliases are local to the importing module. Aliases are not re-exported. There is no transitive alias, no implicit re-export through a module that merely imports another module, and no facade import of a package. A facade can be built only as an ordinary module that imports and wraps items; exporting an alias itself is outside this proposal.
- Private items may still appear inside the bodies of exported functions; they stay invisible outside the module. The interface record describes only the public surface.

### 3.4 Versioned interfaces

Package versions and module interfaces are separate but linked contracts:

- Package SemVer and manifest requirements are the dependency-selection input. MVS selects one package version per package name; the lock pins that version, content hash, source and yank status. [THEMIS-PKG-001](../../spec/packaging/themis-package-manifest.md) already defines this.
- Module interface is the compiled contract of one module. A proposed record `themis.module_interface.v1` contains at least:

  | Field | Content |
  |---|---|
  | `module_id` | Stable module ID. |
  | `interface_hash` | Digest record over the canonical interface body (section 4.3). |
  | `package` | `{name, version, content_hash, source_revision}` of the owning package. |
  | `abi_profile` | ABI profile version and target triple. |
  | `tir_schema_version` | TIR schema version of the compiled module. |
  | `exports` | Sorted array of exported declarations: export name, export version, kind, signature, and public type definitions. |
  | `types` | Sorted exported record, enum and trait definitions, including enum variants and trait signatures. |
  | `effects` and `capabilities` | Declared effect requirements, capability requirements and any grant `requires` annotations on exported signatures. |
  | `imports` | Sorted direct imports with `module_id` and the `interface_hash` the module was checked against. |
  | `impls` | Exported or globally relevant impl heads for cross-module coherence, when trait and type exports are enabled. |
  | `compiler` | Compiler identity and version used to produce the record (metadata, not part of the interface hash input). |

- The interface hash is computed over the canonical JSON of the semantic and ABI surface: module ID, export entries and their versions, signatures, exported type definitions, effect and capability requirements, imported module IDs and provider interface hashes, ABI profile version, target triple and TIR schema compatibility window. Private function bodies, comments, display names, file paths and source formatting do not enter the hash. A body-only change therefore leaves the interface hash unchanged; a signature, export, exported type, effect or capability requirement change produces a different hash.
- Default compatibility check is exact `interface_hash` equality. A consumer records the provider's interface hash in its build plan and TIR imports. A provider whose interface hash differs from the recorded hash fails closed, even if the human package version text looks compatible. This follows the fail-closed pattern of the existing verifier and TIR change classification; it does not invent a semver-compatible ABI subset.
- Package requirement selection stays at package level. Source imports do not embed a package version or an interface version clause. An optional `import "ID" version MAJOR as alias` clause is a possible later addition (section 3.6); the first increment keeps one version authority in the manifest, lock and interface record, avoiding a second independent version constraint in source.
- Cross-module reload uses the interface hash in the reloadable-unit manifest: a replacement generation with a different interface hash is not interface-compatible with existing callers and must be rejected or handled as a declared interface-changing replacement; a body-only generation with the same interface hash may replace the target behind the existing dispatch slot. This extends the `LOAD-05` change-class rule of [THEMIS-REVEVO-001](../../spec/runtime/themis-runtime-evolution.md) rather than replacing it.

### 3.5 No implicit globals and the ambient prelude

- An unqualified name in a module resolves to the current module's own declarations, local bindings, and the closed language prelude. Unqualified names in a module never resolve to another module's declarations. This applies equally to functions, types, constants, capabilities and trait names.
- The language prelude is the existing closed set of builtin types, predeclared constructors and builtin primitives (`Result`, `Option`, `ok`, `err`, `some`, `none`, `text_*`, `byte_text`, integer operations and the rest of the closed builtin set). The prelude is part of the language, not a module dependency. Standard-library modules are not implicitly imported; a module that uses `std.core.types` writes `import "std.core.types" as ...`.
- No source file imports another module merely because it is in the same package, the same directory or the same `themis-check` invocation. The module graph is the transitive closure of declared imports from the build's entry modules or requested build targets.
- The current multi-file `themis-check FILE...` behavior is a legacy V1 compatibility surface. The proposal retains it only behind an explicit compatibility mode during migration and removes implicit cross-module lookup from the module-graph driver from its first increment. Stage 6 of section 6 removes the legacy fallback. Existing tests and fixtures that rely on unqualified cross-file names must add imports when strict mode is enabled (section 7.4).

### 3.6 Alternatives and tradeoffs

| Topic | Alternative | Tradeoff | Recommendation |
|---|---|---|---|
| Import key | File path (`import "src/core/types.themis" as core`) | Easy for a small tree and a simple driver; couples identity to layout; package store paths and repository paths differ; moving a file breaks consumers; violates the stable-identity rule | Reject as the language-level import key. Paths remain build-plan data only. |
| Import key | Package-level facade (`import "demo_core" as core`) | Short; one dependency can expose many modules; needs a package-level facade/export table and package-to-module mapping; a package may need multiple interfaces | Keep packages as dependency/version units and imports as module references. A later facade module can re-export wrappers without changing the import model. |
| Alias form | `import "id" as alias` | Clear and familiar; adds `as` as a keyword, which collides with existing identifiers named `as` | Primary proposal; resolve the compatibility decision before grammar bump. |
| Alias form | `import "id" -> alias` | Uses the existing `->` punctuation token and adds only the `import` keyword | Acceptable fallback if keyword collision for `as` is undesirable; canonical printing and parsing are equally simple. |
| Alias requirement | Optional default alias from the ID suffix (`import "std.core.types"`) | Less typing; creates implicit short names, two modules ending in `types` collide, and references depend on suffix conventions | Require an explicit alias. |
| Selective imports | `import "id" { foo, Bar as B }` | Shorter references and a narrow dependency surface; large lists are noisy; re-export and collision rules are more complex; incremental interface extraction must track per-name use | Defer. Module aliases plus qualified references cover the first increment. Selective import lists can be added over the same interface model. |
| Glob imports | `import "id" as *` or `use "id"` with ambient names | Convenient; reintroduces implicit name injection, collisions and hidden dependency resolution | Reject. The specification explicitly prohibits implicit global dependency injection. |
| Same-package visibility | Automatic visibility across a package (current multi-file checker behavior) | Convenient for small packages; violates explicit-import and no-implicit-global rules; makes private declarations leak; makes module-by-module checking non-local | Reject in strict mode. Same-package modules import each other explicitly. |
| Version in source | `import "id" version 1.2.0 as alias` | Pins a contract at the use site; adds version literals to grammar and a second constraint source beside the manifest; semver compatibility policy does not exist yet | Defer. Use manifest requirements, lock pins and interface hashes for the first increment. |
| Version contract | Per-module authored SemVer in the module header | Finer-grained than package SemVer and usable without a package; requires a second versioning scheme and MVS does not resolve modules | Prefer derived interface hash plus package SemVer. A module header interface version can be added if standalone modules need it. |
| Visibility export | Add `export version N record/enum/trait` | Reuses existing export table and versioning; changes exportable grammar and TIR export kinds | Adopt. Alternative of an `exports` block or `public` keyword duplicates the existing export mechanism. |
| Import cycles | Allow cycles by compiling interfaces first | Flexible; interface extraction must not need bodies, and cross-module generic/const/impl checks can become cyclic; harder to schedule separate compilation and reload | Reject cycles in the first increment. Revisit only if a real dependency needs them, with an interface-first compilation proof and cyclic interface-hash rules. |

## 4. Driver, package resolution, TIR, ABI and loader design

### 4.1 End-to-end pipeline

The proposed pipeline separates package resolution, module graph construction, interface extraction, per-module compilation, linking/loading and verification:

1. `themis-pkg resolve` or the driver's resolution step reads `themis.manifest.json`, applies the existing MVS resolver and writes or verifies `themis.lock.json`. Package selection does not change.
2. The driver reads the root manifest and the committed lock, verifies lock freshness and package hashes, and locates each pinned package in the content-addressed store (release) or its `local_path` (development only).
3. For each package, the driver reads the manifest's `modules` map and builds the module table: `module_id -> {package, version, content_hash, source root, source path}`. It rejects duplicate module IDs and paths that escape the package root.
4. The driver scans module headers and imports for the selected modules, resolves each import through the module table, checks alias and visibility rules, and orders the reachable graph. Unimported modules are not compiled unless explicitly requested as build targets.
5. The driver performs interface extraction and checking for each module in dependency order. A module compiles against the interface records of its direct imports, not against their private bodies.
6. Each module is checked, lowered to TIR and compiled to an object. Each object, TIR and interface record is keyed by module ID, package content hash and interface hash.
7. A static executable links the entry module object, all reachable imported module objects, the startup object and the host-runtime archive. A library target links or archives the requested module objects.
8. The link verifier checks the graph: unique module IDs, resolved imports, exact interface hash agreement, ABI profile and target agreement, export signatures, effects/capability requirements, termination compatibility, entry module uniqueness and provenance/build-plan consistency.
9. A runtime loader loads units in dependency order, checks interface and generation compatibility, binds external dispatch references and records the load in runtime evidence. Reload follows the existing two-generation and reachability rules extended across module dependencies.

### 4.2 Manifest, lock, MVS and the build plan

**Manifest change.** The proposal adds a `modules` array to the package manifest, sorted ascending by module ID, with closed entries:

```json
"modules": [
  { "id": "demo.app", "path": "src/main.themis" },
  { "id": "demo.core.types", "path": "src/core/types.themis" }
]
```

- `id` is the stable module ID. `path` is repository-relative (package-relative) ASCII with `/` separators, no leading `/`, no `..` segment, matching the existing path rules of [THEMIS-PKG-001](../../spec/packaging/themis-package-manifest.md).
- Module IDs are unique within the manifest and globally unique in a build plan. A package that carries only data or evidence may omit `modules` or use an empty array; a build that compiles Themis source requires every built module to be listed.
- The manifest schema moves from 1.0 to 1.1 for this optional field. Version 1.0 readers reject 1.1 as closed-world; the schema version bump and compatibility rule follow the existing D-09/OD-06 versioning process. `dependencies`, `targets`, `content_hash`, MVS semantics and the release-build `local_path` ban are unchanged.
- `content_hash` covers the content tree including source files and the manifest modules map is part of the manifest body hash. Changing a module path or module ID changes the content hash through the content tree or manifest body.

**Lock and MVS.** The lock record stays package-level. MVS selects package versions exactly as today; the lock pins the package build list by content hash. Module IDs and interface hashes are derived from pinned package content, the manifest modules map and the compiler's interface extraction. The driver records the derived module table and interface hashes in the build plan and build provenance, not in the committed lock. This keeps the lock a package-level authority and avoids a second MVS algorithm over modules. If a future requirement needs module-level lock pins for independent module distribution, that is a separate record and resolver design.

**Build plan.** The proposal's `themis.build_plan.v1` shape (generated by the driver, not necessarily committed) records:

- `schema_version`, `source_revision` or per-package source revisions, target triple and ABI profile version;
- root manifest hash and lock hash;
- packages sorted by name: name, version, content hash, source kind and locator;
- modules sorted by module ID: ID, owning package, package version, package content hash, package-relative path, interface hash, direct import IDs and interface hashes;
- entry module ID for an executable target, and requested target module IDs for a library target.

The build plan is deterministic canonical JSON. Two builds from identical manifest, lock, package content and compiler identity produce identical build plans, interface hashes, TIR and object bytes. The build provenance record includes the build plan hash and the per-module interface hashes and TIR/object digests so a release artifact names exactly which contract each module was compiled against.

**Implementation status (2 January 2027).** `themis.build_plan.v1` is emitted for directory-scan and prototype-manifest workspaces and contains the realized v1 subset (`schema_version`, `entry_module`, `abi_profile_version`, `target_triple`, `tir_schema_version`, `link_order`, `modules` with `source`, `interface_hash`, `imports` and `direct_imports`). Package-aware canonical builds emit the additive `themis.build_plan.v2` record with `build_profile`, `root` (`name`, `version`, `manifest_hash`, `content_hash`), `lock_hash`, `module_table_hash`, `packages` (`name`, `version`, `content_hash`, `source_kind`, `source_locator`; root `local_path` `.`, data-only packages omitted), and per-module `source` (`<package>:<path>`), `package`, `package_version`, `content_hash`, `source_kind`, `source_locator`, `package_path`, `interface_hash` and direct-import interface hashes. Absolute `resolved_path` values are excluded so equal package content at different checkout/store roots yields identical plan bytes. Release/store and development `local_path` resolution, module header ID checks, missing-lock and package-error failures, and deterministic `--separate` and merged package builds are covered in [tests/imports](../../tests/imports/README.md) and [tests/packages](../../tests/packages/README.md). Still not realized from this section: build provenance binding of plan/table/interface/object digests, package data-only records in the plan, canonical-manifest interface pins (prototype manifest pins remain), and per-module package metadata in TIR/object/link verification.

**Path resolution rules.** For a local package, module paths are resolved against the root package directory. For a store package, they are resolved under the verified store entry content directory `<store>/<algorithm>/<shard>/<digest>/content/`. A path that is absolute, contains `..`, escapes the package root, is not ASCII, or is not listed in the manifest is rejected. A module file whose header `id` differs from the manifest entry is rejected. Files not listed in `modules` are not auto-discovered and not compiled as modules.

**Entry and target selection.** For an executable, the driver requires an explicit entry module ID (a proposed `--entry MODULE_ID` flag or manifest build target field). The entry module must export `themis_main` with the ABI entry signature, and no other linked module may define `themis_main`; exactly one program entry exists in one executable. The existing one-module `themis-build <source>` command remains available for single-module development and V1 fixtures, but a manifest/module-graph build uses explicit targets. For a library target, requested module IDs are explicit; all are checked against the module table.

### 4.3 Separate compilation and interface records

**Two-phase module compile.**

1. **Interface extraction.** Parse the module header and imports, resolve imports through the build plan, and resolve exported declarations, public type definitions, trait signatures and public const values. Produce `themis.module_interface.v1` and its `interface_hash`. Interface extraction must not depend on private function bodies, so it can run as soon as direct dependencies' interfaces are available.
2. **Full check and lowering.** Check all bodies against the module's own declarations and direct imports' interfaces, lower the module to TIR with `module.imports`, and emit the object.

Because cycles are rejected, the interface of every dependency exists before a dependent is checked. Every module receives one interface record even if it exports nothing (an empty export surface with a defined hash). The interface record is a build artifact; it can be cached by `(module_id, package content_hash, compiler identity, ABI profile, TIR schema)` and is an input to dependents, link verification and reload change classification.

**Interface hash input.** The proposed hash input is canonical JSON (JCS) of:

- `module_id`, `abi_profile_version`, `target_triple`, `tir_schema_version`;
- exports sorted by `export_name`: `export_name`, `version`, `kind`, `signature`, `visibility` if present, and public type definitions reachable from the signature;
- exported records, enums and traits sorted by name, with fields, variants and trait signatures in declaration order;
- public const values and their types;
- effect requirements and capability requirements on exported declarations and exported grant parameters, including `requires` rights;
- imports sorted by `module_id`: `module_id` and provider `interface_hash`.

The hash input excludes private function bodies, display names, source paths, generation IDs (except if the interface itself is defined per generation; it is not), comments, diagnostics, and the compiler build identity. The compiler identity is recorded in the interface record for provenance and troubleshooting, but two conforming compilers producing the same canonical interface surface produce the same hash. Hash algorithm and canonicalization follow the existing D-01/D-19 digest record rules in [THEMIS-PKG-001](../../spec/packaging/themis-package-manifest.md).

**Caching and rebuild rules.** A body-only change keeps the interface hash and invalidates only the module's TIR/object and downstream link artifacts. An interface change invalidates the interface hash, the module's TIR/object, and every dependent's check, TIR and object. Under exact interface equality, a dependent whose provider hash changed must be rebuilt; an implementation may not reuse a dependent object compiled against a different hash.

### 4.4 TIR representation of imports and external references

The current TIR document is closed-world per module. The proposal adds an import table and external-reference forms while preserving all V1 single-module documents.

**Module imports.** Add an optional `module.imports` array (required when external references exist). Each entry:

```json
{
  "module_id": "demo.core.types",
  "interface_hash": {
    "canonicalization_version": "jcs-rfc8785-1",
    "hash_algorithm": "sha-256",
    "digest": "..."
  },
  "abi_profile_version": "0.0.1",
  "exports": [
    {
      "version": 1,
      "kind": "fn",
      "export_name": "make_widget",
      "signature": { "params": [ { "kind": "i64" } ], "result": { "kind": "enum", "module_id": "demo.core.types", "name": "widget", "args": [] } }
    }
  ]
}
```

- Entries are sorted by `module_id`; `exports` entries are sorted by `export_name` and cover every imported export referenced by the module. An import that is declared but unused has an empty `exports` array; its `interface_hash` still records the provider contract it was checked against. The interface hash binds the copied signature data to the provider's actual interface; the link verifier recomputes the provider hash and compares it.
- `module.imports` records every declared source import, including an import that is syntactically unused, so the module graph matches the source declarations. It is not inferred only from referenced names.
- V1 documents without imports omit `module.imports` and remain valid in the schema compatibility window. A document with external references must have the table; a TIR document with `module.imports` but no external references is valid for explicit dependency tracking.

**External types.** Named enum and record-alias type objects gain an optional `module_id` field when the type is imported. The validator requires the module ID to appear in `module.imports`, the export or exported type to be present in that import's contract, and the type arguments to match. A local type omits `module_id` (the V1-compatible local meaning); an imported named type carries its defining module's ID. Structural types whose fields contain imported named types recursively carry the qualified identity. Primitive and structural tuple/array/slice/linear/atomic/borrow/fn types remain unchanged, except that any named type nested in them carries its module ID.

**Implementation status (2 January 2027).** Per-module TIR now emits the real external `module_id` enum type form when the imported enum name is unique across the module's direct providers and does not collide with a local top-level name; colliding names fall back to prefixed local materialization. `module.imports` still carries no enum/record layout (the published 0.0.10 contract has only kind/name/version), so the per-module TIR keeps a local layout witness enum declaration under the provider's export name and the link verifier checks that witness against the provider interface and provider TIR. `themis-llvm::abi` resolves an external enum's layout from that witness (and fails closed with `LLVM-E-ABI` when a hand-written external enum has none); the emitter already lowers enum construction/matching/payloads through the local declaration. External record-alias `module_id` refs in per-module TIR, layout in `module.imports`, provider signatures referencing third-module types and cross-module function values remain unimplemented; TIR 0.0.10 and ABI 0.0.1 are unchanged.

**Cross-module operations.** Add an additive instruction kind, proposed `dispatch_external`, for a call to an imported exported function:

```json
{
  "kind": "dispatch_external",
  "id": "v7",
  "module_id": "demo.core.types",
  "export_name": "make_widget",
  "export_version": 1,
  "arguments": [ "v6" ],
  "type": { "kind": "enum", "module_id": "demo.core.types", "name": "widget", "args": [] }
}
```

- The validator checks that `module_id` is in `module.imports`, the export entry exists with kind `fn`, `export_version` matches, the argument count and types match the imported signature, and the result type matches.
- `dispatch_external` is a dispatch through the target's export slot. A direct external symbol call is a backend optimization, not a separate TIR semantic; the TIR records the stable module ID and export name, and the ABI lowering uses the target's dispatch slot so generation replacement does not patch caller code.
- Imported constants and capabilities, exported traits and cross-module impl heads need analogous external reference forms in a later schema increment. The first increment should either implement them with matching interface records or reject their use in imported positions with a clear unsupported-feature diagnostic; it must not silently lower them to local references. A proposed `const_ref_external` instruction, an external capability grant reference and external trait/type identity forms follow the same pattern as `dispatch_external`.
- Existing `dispatch` remains local to the module's own export table. `call`, `fn_ref` and `call_indirect` remain local or first-class fn values; a cross-module function value must be represented by an external function reference instruction or by `dispatch_external` with a compatible fn type. The first increment can restrict cross-module function values and implement cross-module direct calls first.

**`source_revision`.** Each TIR module keeps the shared `source_revision` of its owning package, as required by [THEMIS-PKG-001](../../spec/packaging/themis-package-manifest.md) and [THEMIS-TIR-SCHEMA-001](../../spec/tir/themis-tir-schema.md). A multi-package build has several package source revisions; the build plan and provenance bind every module to its owning package revision and content hash. A module does not merge source revisions from its imports into its own TIR `source_revision`; imports carry provider interface hashes instead. If a future requirement calls for one build-wide revision, it needs a D-09 clarification; the proposal avoids changing the existing shared-identifier rule.

**Canonical form and schema bumps.** Adding `module.imports`, qualified type identity and external instruction kinds is an additive TIR schema change. It requires a TIR schema version and canonical form version increment, new TIR fixtures (positive external call, external type, multiple imports, deterministic order; negative unknown import, missing export, signature mismatch, interface hash mismatch, module ID mismatch, private export, wrong export version), and verifier rule updates. The canonical printer must print the new TIR fields deterministically and round-trip them. The TIR compatibility window and `tir_hash` inputs include the new fields.

### 4.5 ABI, linking and runtime loading

**Static linking (AOT native).**

- The proposal changes [THEMIS-ABI-001 section 3.2](../../spec/abi/themis-abi-arm64.md) from "a program is built from exactly one Themis module" to: a program executable contains exactly one entry module that exports `themis_main`, plus zero or more library modules linked from Themis objects. Library modules may export functions, constants and capabilities like the entry module. A library object must not define `themis_main` when it is linked into a program; the existing `--lib` rejection of a program entry remains.
- A module object already defines external global symbols `_themis_<esc(module_id)>__<esc(export_name)>` and dispatch slots `_themis_slot_<esc(module_id)>__<esc(export_name)>` for its export table ([THEMIS-ABI-001 section 3.3](../../spec/abi/themis-abi-arm64.md)). A caller object references the target's slot symbol for `dispatch_external`; the linker resolves the relocation across Themis objects. The caller does not reference the target's function symbol directly for reloadable units.
- Link order is deterministic: dependency topological order with module ID ascending on ties. The link includes all module objects, the startup object and the host-runtime archive. Duplicate definitions of a module ID or export slot, missing slot definitions, ABI profile or target mismatch, and unresolved external symbols are link errors. The build provenance records per-module TIR hashes, interface hashes, object digests and the link order; identical inputs produce identical executable bytes under the pinned deterministic link rules in [build.rs](../../compiler/crates/llvm/src/build.rs).
- A direct-symbol linking mode (call `_themis_<...>` directly instead of through a slot) is a possible optimization for a declared sealed, non-reloadable build. It loses the ability to replace a module generation without re-linking callers and therefore is not the default. The ABI must state which mode an artifact uses in module metadata.
- Cross-module capabilities and entry grants: each module object carries its own `entry_grants` record for exported capability declarations. The ABI startup and host runtime currently provision the root grants of the single linked module; a multi-module executable needs a combined, deterministic grant table and duplicate/conflict rules for the same capability symbol/boundary pair. This is an ABI/runtime change with its own schema record and tests.

**Runtime loading and reload.**

- A proposed extension to `themis.reloadable_unit_manifest.v1` adds `interface_hash`, `imports` (sorted `{module_id, interface_hash, required_export?}`) and the target/ABI fields already present. The loader resolves and loads imported units before a dependent unit, checks exact interface hashes and ABI profile agreement, and refuses to mark a unit current if an import is missing, mismatched or in an unsupported generation.
- Callers use external dispatch slots. A compatible interface replacement updates the target slot; callers do not need re-linking. An interface-changing replacement has a different interface hash and fails closed for callers compiled against the old hash, or is handled only by the explicit interface-change procedure of [THEMIS-REVEVO-001](../../spec/runtime/themis-runtime-evolution.md) change classification. The existing two-generation `current`/`old` bound remains per module; a third generation is rejected as before. Cross-module call frames and callbacks hold reachability handles on the target generation, so the reachability registry must extend the existing handle classes to external call edges before an old target generation can be unloaded.
- Unload order is the reverse of dependency order. A dependency cannot be unloaded while any dependent generation or live frame, callback, task or function reference can reach it. The existing fail-closed registry rule is extended from within-module handles to cross-module references.
- Native tier loading retains the existing boundary: [THEMIS-REVEVO-001 section 1.1 and section 9.3](../../spec/runtime/themis-runtime-evolution.md) state that the runtime does not load native code in-process (`dlopen`/FFI is outside the `#![forbid(unsafe_code)]` boundary); native-unit replacement goes through the executable bridge and process-generation replacement. Multi-module static linking and interface checks apply to native artifacts; dependency-aware hot replacement of native modules does not create an in-process native loader. Bytecode-tier (L4) units are the in-process dynamic carrier and need the bytecode container/module/VM to represent imports and external slot calls as well. This is a schema and VM extension ([THEMIS-BYTECODE-001](../../spec/bytecode/themis-bytecode.md)), not a new execution tier.

### 4.6 Verifier and loader obligations

Per-module verification (the existing `tir-check`/verifier path, extended):

- Validate `module.imports`: sorted unique module IDs, digest format, ABI/schema fields, export entries, and exact agreement between the copied import contract and any referenced export.
- Validate external type identities: every `module_id` is declared, every named type is exported by that module and matches its definition, and public types in exported signatures obey the public-type rule.
- Validate `dispatch_external`: declared import, export kind and version, signature, argument/result types, and effect/capability compatibility.
- Reject any external reference that names a local-only or private symbol, an undisclosed module, or a module not in `module.imports`.
- Preserve the existing TIR-01 (identity and export table), TIR-03 (CFG), TIR-07 (effects/capabilities), TIR-09 (failure paths), TIR-13 (provenance) and TIR-16 (coverage) obligations, extended with the import contract.

Build/link verification (new link-verifier pass, independent of compiler internals):

- Recompute each imported module's interface hash from its provider TIR/interface record and compare it with every consumer's recorded hash. A mismatch is fail-closed.
- Check the module graph for duplicate module IDs, missing modules, cycles if cycles remain rejected, ABI profile and target agreement, and entry module uniqueness.
- Re-run cross-module obligations that cannot be checked in isolation: termination boundary mixing over the build graph (the existing `check_build_termination` idiom extended from a file set to a verified module graph), trait coherence/orphan rules across modules, capability and effect boundary rules, and grant/entry-grant consistency.
- Check build provenance and build plan consistency: package manifest hash, lock hash, package content hashes, module source paths, interface hashes, TIR hashes and object digests.

Runtime loader checks:

- Resolve and topologically load imports before dependents; verify module ID, interface hash, ABI profile and generation identity of each unit.
- Bind external dispatch references through the target's current dispatch slot and register cross-module reachability handles.
- Reject load or reload on interface mismatch, missing dependency, incompatible generation or third-generation exceedance; record the dependency graph and interface hashes in runtime evidence so the independent verifier can re-derive them.

### 4.7 Schema, ABI and implementation impact summary

| Area | Proposed change | Versioning implication |
|---|---|---|
| Grammar and canonical format | Add `import`/`as` keywords, `import_decl`, qualified names in types and patterns, exportable record/enum/trait; canonical rules for imports and qualified names | Grammar v1.4 and lexer/parser/canonical artifact bump; V1 source without `import`/`as` identifiers remains accepted |
| Manifest | Add sorted `modules` array; schema 1.0 to 1.1; same dependency/MVS semantics | Package manifest schema and normative artifact version bump |
| Lock and build plan | Lock stays package-level; add generated `themis.build_plan.v1` evidence record with module table and interface hashes; provenance binds it | New evidence/record kind; provenance fields additive; lock compatibility unchanged |
| Module interface | Add `themis.module_interface.v1` with interface hash and public surface | New record kind and normative artifact section/schema |
| TIR | Add optional `module.imports`, qualified named-type `module_id`, `dispatch_external`, later external const/capability/trait forms | TIR schema and canonical form increment; new fixtures and negative validation rules; verifier update |
| ABI | Multi-module executable rule, cross-module slot relocation, combined entry grants, import/interface metadata in module metadata | ABI profile version bump and conformance fixtures; existing single-module executable remains valid |
| Runtime and loader | Reloadable-unit manifest imports/interface hash, dependency-ordered load, cross-module reachability and unload order; bytecode/VM external refs for L4 | Runtime-evolution record version bump, loader rules and LOAD fixtures; bytecode schema increment if L4 imports are implemented |
| Diagnostics | Proposed new categories/codes for module resolution, linking and loading (for example `MOD-ERR-*`, `LINK-ERR-*`, `LOAD-ERR-*`); exact ids require registry entries | Diagnostics registry and templates grow additively |

### 4.8 Stage0 Rust and selfhost changes required

Stage0 Rust work, when the proposal is implemented:

- `compiler/crates/lexer`, `parser` and `parser/src/ast.rs`, `canonical.rs`, `symbols.rs`: new keywords, import declarations, qualified names, exportable types, canonical printing, symbols/LSP navigation support for imports.
- `compiler/crates/typeck`: module-interface environment, alias scope, strict import-only cross-module lookup, visibility and public-type checks, imported type/trait resolution, cross-module coherence, effects/capability/requires propagation through import contracts, cross-module termination mixing, interface hash extraction helper or crate. The existing build-global lookup becomes legacy compatibility mode.
- `compiler/crates/tir`: schema fields and validator rules for imports, external types, external instructions and interface hash checks.
- `compiler/crates/tir-lower`: resolve qualified references to `(module_id, export_name, export_version)` and types; emit `module.imports`, external references and external call instructions; emit interface records in a new interface-extraction path (or a companion crate) that shares the type checker's surface analysis.
- `compiler/crates/tir-check`, `verify`: per-module external-reference validation and the new link-verifier pass.
- `compiler/crates/llvm` (`build.rs`, `themis_build.rs`, backend): multi-input/module-graph driver entry, per-module object emission, external slot relocations in codegen, combined entry grants, deterministic multi-object link, build-plan/interface/provenance outputs, and `--lib` per-module behavior.
- `compiler/crates/pkg`: manifest schema 1.1 modules map, module table/build-plan generation, package store path resolution for modules, build command integration with the driver, interface/provenance binding; MVS algorithm itself remains package-level.
- `compiler/crates/runtime` and `tir-opt`/`vm`/bytecode: dependency-aware loader, interface checks, external slot binding, cross-module reachability/unload, and L4 bytecode import/external-call representation.
- `compiler/crates/lsp`, `agent`, `diag-adapt` and CLI tools: module/interface-aware diagnostics and navigation, new error codes and registry entries.
- `tests/**`: grammar, module/package/driver/link/loader fixtures and suite runners described in section 7.

Selfhost changes:

- **Build-time composition** (section 5.2) needs no change to the selfhost compiler language subset or emitted TIR. It adds a deterministic source generator and changes the build/test input from one checked-in file to the generated file; bootstrap fixed-point records must be re-recorded because the generated source bytes and their TIR/object hashes change.
- **Real imports** (section 5.3) require the selfhost compiler to parse and check imports, qualified names and exported types, to emit TIR with imports/external references and interface records, and to compile a module graph or one module per invocation with interface inputs. The selfhost launcher and suite driver must pass more than one source or a workspace description; the stage0 backend, type checker, TIR, ABI and linker must support the feature before stage1 can compile a split selfhost tree. The selfhost bootstrap gate, corpus and fixed-point equations change from one TIR/object comparison to per-module plus linked-artifact comparisons.

## 5. Selfhost compiler source modularization options

### 5.1 Why the single file is a problem

The single module in [compiler.themis](../../selfhost/compiler.themis) has thousands of lines and hundreds of function declarations in one global namespace (measured counts in section 2.2). Editing, review, code ownership, focused tests and merge conflict resolution all operate on one file. Records and helper functions are visible everywhere, naming collisions are resolved by hand, and a change to one phase re-reads the whole file and re-emits one large TIR document. The file cannot be split into modules under grammar v1.3.

### 5.2 Option A: build-time multi-file composition

**Layout.** Check in source fragments under `selfhost/src/`, for example:

```text
selfhost/src/00_text.themis       // text, byte and small helpers
selfhost/src/10_scanner.themis    // scanner state and token helpers
selfhost/src/20_parser.themis     // parser
selfhost/src/30_tir.themis        // TIR emitter and JSON assembly
selfhost/src/40_checker.themis    // R6 checker paths
selfhost/src/50_driver.themis     // check_program and compile_program exports
selfhost/src/ORDER.txt             // ordered fragment list
selfhost/compiler.themis           // generated aggregate, one module
```

**Generator.** A deterministic generator (for example `scripts/build_selfhost.py` or a small stage0 Rust tool) reads `ORDER.txt`, emits the fixed module header and record/function preamble from a checked-in template, concatenates the fragments in order, and writes `selfhost/compiler.themis`. The fragments contain no `module` header or footer; they share one record and function namespace. The generator rejects an empty fragment list, a missing fragment, an absolute path, a non-ASCII fragment, a duplicate fragment ID or a malformed fragment name. The generated file is checked in and is the only compiler input consumed by stage0, the selfhost suite and the C launcher.

**CI and review.** `tests/selfhost` or the docs check runs the generator with `--check` and fails if the checked-in aggregate differs byte-for-byte from the generated output. Review reads the fragments and the generated diff. A fragment map (`ORDER.txt` plus a generated line map) lets a diagnostic offset in the aggregate map back to a fragment and line for review; the selfhost compiler itself still reports offsets in the aggregate and does not need to know about fragments.

**Fixed-point implications.**

- Stage0 still lowers one source path (`selfhost/compiler.themis`) to one TIR module; stage1/stage2/stage3 remain one module and one object. The fixed-point equations are unchanged in shape: stage1 and stage2 TIR byte equality, stage2 and stage3 object byte equality, and corpus behavior.
- Source bytes, TIR bytes and object hashes change when the fragments are reorganized. The recorded hashes, sizes, recursion-budget values and selfhost results in [selfhost-bootstrap.md](./selfhost-bootstrap.md), [THEMIS-SELFHOST-001](../../spec/selfhost/themis-selfhost-bootstrap.md), `tests/selfhost/corpus/RESULTS.md` and the release gate records must be re-recorded at the new revision.
- The generator is a build-time trusted input for provenance and `source_revision`: the build record must hash the fragments, `ORDER.txt`, the template and the generator version, not only the aggregate. The aggregate remains an ordinary generated source file; it is not a new language feature.
- The fixed point validates the aggregate program, not fragment boundaries. A fragment split with a missing or reordered definition fails at generated-file compile time; it is not caught by a module system because none exists yet.

### 5.3 Option B: real imports and separate modules

Split the compiler into real modules with stable IDs, interfaces and imports, for example:

```text
selfhost/src/text.themis      -> module selfhost_text id "selfhost.text" ...
selfhost/src/parser.themis    -> module selfhost_parser id "selfhost.parser" ...
selfhost/src/tir.themis       -> module selfhost_tir id "selfhost.tir" ...
selfhost/src/checker.themis   -> module selfhost_checker id "selfhost.checker" ...
selfhost/src/driver.themis    -> module selfhost_driver id "selfhost.driver" ... exports check_program, compile_program
```

Each module exports only the types and functions needed by later phases and imports its dependencies explicitly (`import "selfhost.text" as text`, and so on). The driver compiles each module separately to TIR/object, extracts interfaces, and links the compiler executable.

**Work required before a split selfhost tree can bootstrap.**

1. Stage0 Rust must implement grammar v1.4 imports and qualified names, strict visibility, module interfaces, TIR imports/external references, multi-module driver and link, and the multi-module launcher path.
2. The selfhost compiler must implement the same-language import surface and emit TIR imports/external calls/interfaces, or compile one module at a time under the driver's interface inputs. Its own bootstrap subset must then include multiple modules and imports.
3. The selfhost compiler currently has one exported entry point taking a single source `Text` and returning one TIR `Text`; multi-module support changes that contract to a workspace/module input or one invocation per module driven by stage0/external driver. The launcher, suite and C bridge must supply the module graph and collect per-module TIR/interface outputs.
4. The selfhost's own compiler must be able to compile the split source before stage2: stage0 builds split stage1 modules, stage1 must compile the same split modules to produce stage2, and stage2 must reproduce stage3. Stage1 cannot compile split sources until stage1's import support is built and tested.

**Fixed-point implications.**

- The bootstrap artifact is no longer one TIR/object pair. Fixed-point checks become per-module and per-artifact: stage1 vs stage2 TIR bytes for every module, stage1 vs stage2 interface hashes, stage2 vs stage3 object hashes for every module, and a final linked-compiler binary comparison with deterministic link order. The suite must record per-module hashes and the linked executable hash.
- Module IDs, generation IDs, source revisions, interface hashes and link order must be deterministic; otherwise two bootstrap stages can produce different valid outputs. Interface hash inputs must exclude private bodies so a stage1 vs stage2 body difference that is outside the interface does not destabilize dependents, while TIR/object comparisons still require overall semantic fixed point.
- Cross-module calls introduce call-depth and startup differences. The existing raised recursion budget is a per-module build setting; split modules reduce per-module source size, but the full compiler call graph and the stage1 -> stage2 build may use different limits. The bootstrap gate must re-measure and re-record limits rather than assume the current one.
- The stage0 -> stage1 transition is the hard compatibility point: stage0 must understand every construct used by the split selfhost source. If stage0 Rust does not support an import construct, stage1 cannot be built, regardless of selfhost compiler readiness. The bootstrap order is therefore stage0 feature delivery, stage0-built stage1, stage1 self-build, stage2/stage3 fixed point.
- The selfhost corpus and gate must add multi-module fixtures and negative fixtures for unresolved import, private access, interface mismatch and import cycle. The existing single-module corpus remains as a regression suite.

### 5.4 Option comparison and recommendation

| Dimension | Option A: generated aggregate | Option B: real imports | Status quo: one file |
|---|---|---|---|
| Language/compiler changes | None beyond a build script | Grammar, type checker, TIR, ABI, driver, linker, loader and selfhost compiler changes | None |
| Namespace isolation | None; one shared namespace | Per-module exported surface and alias scope | None |
| Independent tests and ownership | Fragments can be tested only through the aggregate | Each module can be checked and tested against its interface | None |
| Failure isolation and review | Better than one file; generator and aggregate check catch drift | Real module interfaces and visibility | Worst |
| Bootstrap risk | Low: fixed-point shape unchanged; only hashes and counts change | High: stage0 feature dependency, bootstrap graph and fixed-point redesign | Lowest |
| Interface/versioning benefit | None at language level | Full benefit, enables separate compilation and package integration | None |
| Tooling cost | Small deterministic generator and CI check | Significant across all compiler stages, tests, ABI and runtime | None |
| Recommended timing | Can start immediately as a source-maintainability change | After stage0 imports, interfaces and multi-module linking land | Only if generator cost is unacceptable |

Option A is now implemented: `selfhost/src/` holds `_template.themis`, six ordered fragments and `ORDER.txt`; `scripts/build_selfhost.py --check` is run by both selfhost runners and the generated `selfhost/compiler.themis` is byte-identical (aggregate sha256 `12f277d972f44af80395d856439bf5ce70d823484d90569d995b878f9c9a6db7`, 321,855 bytes). `tests/selfhost/run_workspace_suite.py` is the first stage-5 bridge (stage0 resolves imports and emits merged source; stage1/stage2 compile it); real selfhost imports remain future work.

Recommendation: implement Option A first, under a checked-in generator and a `--check` gate, because it reduces the single-file maintenance cost without inventing a second module mechanism or changing the bootstrap fixed-point shape. Then implement Option B as the long-term structure once the stage0 import surface and multi-module driver exist; the fragments from Option A become the natural module bodies for Option B. Do not split into real modules before stage0 can compile and link a multi-module compiler, and do not present Option A as language-level modules or as solving package/import resolution.

## 6. Staged migration plan

| Stage | Scope | Exit evidence | Risks and dependencies |
|---|---|---|---|
| 0. Decision and specification | Decision record for import syntax and keyword compatibility, manifest schema 1.1 modules map, TIR import/external-reference schema, ABI multi-module rule, runtime manifest imports/interface hash, selfhost modularization policy; publish draft grammar v1.4 and interface record artifact | Approved decision record(s), published artifact versions and compatibility statements; no compiler behavior change | Owner/architecture decisions; `import`/`as` identifier compatibility; schema/ABI version policy |
| 1. Selfhost build-time composition | Option A generator, fragments, `ORDER.txt`, CI `--check`, re-record selfhost results and fixed-point hashes | Generated aggregate byte-identical to checked-in file on two runs; selfhost suite fixed point re-recorded; no language change | Fragments must preserve exact semantics; recursion budget and recorded hashes change; coordinate with in-flight selfhost R6 work |
| 2. Single-package static modules | Grammar v1.4 imports/qualified names/exported types; strict import-only name resolution; manifest modules map; driver module table and build plan; interface extraction; TIR imports/external dispatch; per-module object build; multi-object static link; link verifier; multi-module loader checks where supported; `themis-check` strict mode | Two-module and three-module positive programs; negative missing import, private access, alias collision, duplicate ID, cycle, interface mismatch, signature/ABI mismatch; two builds byte-identical; V1 single-module suites unchanged | Requires stage 0 decisions; driver/verifier/ABI changes; legacy multi-file unqualified lookup remains compatibility-only |
| 3. Packages, MVS and versioned interfaces | Manifest 1.1 `modules`, resolver builds module table from lock/MVS, cross-package imports, interface records/hashes in build plan/provenance, release pinned builds, store extraction, package build command, reproducibility and provenance across multiple modules | Cross-package import fixture with MVS selection and lock; release build with store sources; yank/stale-lock/interface-mismatch negatives; two builds identical build plan, TIR and package/executable artifacts | Depends on stage 2; needs package artifact and workflow update; stdlib packaging decision |
| 4. Runtime loading and reload | Dependency-aware reloadable-unit manifest and loader for L4/bytecode and supported native bridge paths; external dispatch binding; cross-module reachability/unload order; interface/change-class checks; combined entry grants for linked executables; bytecode/VM import representation | LOAD-style fixtures for two-module load, dependency reload, interface mismatch refusal, third-generation refusal across a graph, unload order, cross-module reachability; ABI/link tests for external slots and multiple modules | Depends on stage 2/3; native in-process loading remains outside the `#![forbid(unsafe_code)]` boundary; bytecode schema/VM work |
| 5. Selfhost real imports and split source | Stage0 imports/multi-module complete; extend selfhost compiler for imports/interfaces/multi-module input; split `selfhost/src/*` into real modules; update launcher and suite; per-module and linked fixed point; convert selfhost gate records | Split compiler builds through stage0 -> stage1 -> stage2 -> stage3; per-module TIR/interface/object fixed point and linked binary reproducibility; multi-module selfhost corpus; gate record update | Hard dependency on stage 2/3/4 plus selfhost compiler feature work; highest bootstrap risk |
| 6. Enforcement and cleanup | Remove legacy implicit cross-module lookup; migrate remaining tests/fixtures and stdlib modules to explicit imports; update grammar-reference, LSP workspace navigation and docs; retire text composition only after replacements pass | Strict module-graph build is the only cross-module mode; all suites pass with explicit imports; old fixtures either migrated or documented as historical; docs and diagnostics registry updated | Requires all prior stages; broad test/fixture churn; no silent compatibility fallback remains |

Ordering notes:

- Stage 1 can run independently and should not block stages 2 to 4, but it must coordinate with any concurrent selfhost source edits because generated aggregate hashes change.
- Stage 2 is the first language-visible change. It must keep V1 single-module programs byte-compatible in canonical output and keep existing grammar v1.3 fixtures passing. The legacy multi-file `themis-check FILE...` path stays behind a compatibility mode until stage 6 so existing type tests can migrate without losing coverage.
- Stage 3 does not change source import syntax; it attaches the stage 2 module graph to package resolution and interfaces.
- Stage 4 can use the same module/interface/link records; it does not need a second resolution model. If a stage 4 feature is delayed, stage 2 and 3 still deliver deterministic static multi-module builds and package imports.
- Stage 5 cannot start real module splitting until stage 2's import/link path is green and tested; Option A may persist until then.

**Implementation status (2 January 2027).**

- **Stage 2 is implemented as a prototype subset (stages 2a, 2b, 2c, 3a in `docs/module-imports.md`).** Explicit imports, qualified references and exported types; deterministic module graph and prototype manifest modules map; interface extraction (`themis.module_interface.v1`) with prototype manifest pins; TIR 0.0.10 `module.imports` / `dispatch_external`; per-module checking against provider interface records; per-module TIR/objects, deterministic multi-object link, link verifier and `themis.build_plan.v1`; opt-in `--separate` with merged lowering still the default. The external enum slice adds real external `module_id` enum type refs in per-module TIR (collision-free names, local layout witness declaration verified by the link verifier) and LLVM/ABI external enum layout resolution from that witness; hand-written external enums without a witness fail `LLVM-E-ABI`. Generic exported functions, traits/impls, conversion relations, cross-module function values, third-module provider types, external record aliases, layout in `module.imports` and `--lib --separate` remain outside the subset.
- **Stage 3 is implemented for the static package slice.** Manifest schema 1.1 `modules` (with 1.0 still accepted and not module-aware), `themis-pkg module-table`, MVS package selection feeding the module table, verified content-addressed store and `local_path` development resolution, driver consumption of `themis_pkg::module_table` for canonical package manifests, module header ID checks, and `themis.build_plan.v2` with root/lock/table hashes, package records, module bindings and extracted interface hashes. Tests cover store and local_path multi-package builds/runs via `--separate` and merged, deterministic/portable plan and artifact bytes, and missing-lock/duplicate/module-mismatch/missing-module/stale-lock/tampered-store/local-drift failures. Not realized: package fields inside per-module TIR/object metadata and link verification, build provenance binding, data-only package records in the plan, canonical-manifest interface pins, a `themis-pkg build` command wrapper, reproducibility/provenance across multiple modules, stdlib packaging, and the runtime loader.
- **Stages 4-6 remain future work** (runtime loading/reload, selfhost real imports and split source, legacy lookup removal and enforcement). Stage 0 decisions and the `tests/imports`/`tests/packages` fixtures cover the implemented subset; general release documentation pins remain with the lead (see [package module table](./package-module-table.md) section 7.2).

## 7. Test and fixture strategy

### 7.1 Test layers and representative cases

| Layer | Positive cases | Negative cases and invariants |
|---|---|---|
| Lexer/parser/canonical | `import "id" as alias`; multiple imports; qualified type, function, constant, capability and variant references; exported record/enum/trait; canonical round-trip and idempotence | Missing alias, missing string, invalid ID characters, import after item, import inside `low_level`, duplicate import ID, duplicate alias, alias name collision, malformed qualified name, import as identifier compatibility case |
| Type checker / interfaces | Module A imports module B, calls exported fn, uses exported type, const and capability; body-only change leaves interface hash; signature change changes it; generic exported fn/type; impl of imported trait for local type; imported trait for imported type with local impl | Unqualified use of another module's name rejected; private fn/record/enum/trait/const/capability rejected; private type in public signature rejected; missing import; wrong alias; alias shadowing; ambiguous exports; interface hash mismatch; ABI profile/target mismatch; effect/capability/requires mismatch; cross-module termination mixing; orphan/coherence violation |
| Driver / build plan | Explicit entry and library targets; single-package two-module build; transitive imports; unreferenced module not built unless targeted; two identical builds byte-identical | Missing module mapping; module header ID differs from manifest; path escape; duplicate module ID across packages; import cycle; missing import; stale lock; release `local_path` dependency; missing entry or multiple `themis_main`; partial failure produces no artifact |
| Package / MVS | Manifest 1.1 modules map; MVS picks one package version; cross-package import; store content resolution; release pinned build; yank existing pin; build plan/provenance records interface hashes | Ambiguous package source; hash mismatch; lock stale; yanked version in new resolution; release mutable dependency; module not owned by resolved package; two packages offering same module ID |
| TIR / verifier | External `dispatch_external`, external type identity, multiple imports, imported const/capability/trait forms when enabled; canonical fixture round-trip | Unknown import module; missing export; wrong export version; signature/arity/type mismatch; private export reference; module ID/type mismatch; import contract hash mismatch; local `dispatch` to external name rejected; validator closed-world checks extended |
| ABI / static link | Two-module executable; three-module chain; external slot relocation; multiple exports; library object linked with entry; deterministic link; combined entry grants | Duplicate module ID/symbol; missing target object; unresolved slot; multiple `themis_main`; library object defining entry; ABI/target mismatch; nondeterministic link order; symbol collision escaping |
| Runtime / loader | Dependency-ordered load; compatible target reload behind slot; cross-module callable after reload; unload reverse order; cross-module reachability blocks unload | Missing dependency; interface hash mismatch on load or reload; third generation while old reachable; unload with live external call frame; stale imported interface; bytecode/native carrier mismatch |
| Selfhost | Option A generator reproducibility and fixed point re-record; Option B multi-module bootstrap per-module and linked fixed point; multi-module selfhost corpus | Aggregate drift; fragment missing/reordered; unresolved import in selfhost source; interface mismatch between selfhost stages; launcher/driver multi-module input failure |
| Existing suites | V1 grammar/conformance cases, single-module stdlib/selfhost tests, single-module driver tests remain passing | Compatibility cases for V1 source without imports; legacy `themis-check FILE...` mode until stage 6; no silent fallback in module-graph mode |

### 7.2 Proposed fixture layout

- `tests/modules/positive/<case>/` and `tests/modules/negative/<case>/` with a small `themis.manifest.json` (and `themis.lock.json` where package resolution is exercised), `src/*.themis` module files and an `expected.json` descriptor. Cases cover same-package, cross-package, transitive, interface-change, visibility, cycle and reload scenarios.
- Reuse the existing `tests/type`, `tests/ownership` and `tests/diagnostics` descriptor conventions where the descriptor schema allows source lists; extend only through the owning suite design.
- Driver tests can be Rust integration tests in the driver crate plus a tracked Python suite that builds with the release binary and checks exact outputs, following the pattern of the existing suites.
- The selfhost modularization tests belong to `tests/selfhost`: a generator `--check` case for Option A, and multi-module fixed-point cases for Option B. Re-record [selfhost-bootstrap.md](./selfhost-bootstrap.md), [THEMIS-SELFHOST-001](../../spec/selfhost/themis-selfhost-bootstrap.md) and `tests/selfhost/corpus/RESULTS.md` only when the corresponding stage lands.

### 7.3 Determinism checks

- Two runs from identical manifest, lock, package content, imports and compiler identity must produce byte-identical build plans, interface records, TIR documents, objects and linked executable bytes, and the same diagnostics ordering.
- Reversing CLI file order, store entry order or import declaration order must not change resolution results, topological order (dependencies first, module ID tie-break), interface hashes or link bytes; canonical source output preserves import declaration order but interface hashing sorts.
- Every new error path must be tested for deterministic error text, code and no partial artifact, consistent with the existing suite conventions.

### 7.4 Existing tests and fixtures that need migration

- `tests/type`: the orphan-rule fixtures use two files with unqualified cross-module names; they need explicit imports in strict mode. The `tests/type/RESULTS.md` note about C2 one-module-per-file remains true; only the mechanism for cross-file references changes.
- `tests/type` and `compiler/crates/typeck/src/tests_budget.rs`: the cross-module const reference currently passes unqualified; it becomes an import fixture.
- `tests/type` (including `tests/type/coherence`) and `compiler/crates/typeck/src/tests_coherence.rs`: multi-module determinism and orphan fixtures need imports and interface inputs.
- `tests/stdlib`: driver composition in [compose.rs](../../tests/stdlib/harness/src/compose.rs) remains a test harness mechanism until the stdlib modules and fixtures migrate to explicit imports; the stdlib packaging decision (no manifest in `std/` at present) must be resolved before stage 3/6.
- `tests/grammar`: grammar v1.3 fixtures remain; new grammar v1.4 fixtures are additive. The keyword count, lexer allowlist, canonical format and conformance runner counts must be updated in the owning artifact.
- `tests/selfhost`: the Option A aggregate changes hashes and recorded counts; Option B changes the fixed-point script, launcher and corpus.
- `tests/ownership`, `tests/diagnostics`, `tests/lsp`: add multi-module ownership/capability/termination diagnostics, new error-code fixtures, and cross-file definition/navigation cases when imports are implemented.

## 8. Open decisions, risks and honest non-claims

### 8.1 Decisions required before implementation

1. Decision record for grammar v1.4: `import`/`as` keywords versus `import "id" -> alias`; qualified-name forms; exportable records/enums/traits; compatibility rule for existing identifiers named `import` or `as`.
2. Decision record for package manifest schema 1.1 `modules` map, module ID ownership rules and module ID character set; whether stdlib becomes a package with a manifest.
3. Decision record for module interface record, interface hash input and exact-interface compatibility policy; whether a source-level version clause or per-module authored SemVer is added later.
4. TIR schema and canonical form increment for `module.imports`, qualified type identity, `dispatch_external` and later external const/capability/trait forms; verifier fixture plan.
5. ABI profile increment for multi-module executables, external slot relocations, combined entry grants and module metadata fields; runtime-evolution manifest and loader rules.
6. Policy for cross-module trait/impl coherence, generic instantiation and specialization identities across modules, and whether `const` evaluation may depend on imported consts.
7. Cycle policy: reject cycles in the first increment or design interface-first cyclic compilation.
8. Selfhost modularization decision: approve Option A now, and approve Option B only after stage 2 to 4; re-record bootstrap gates and release evidence when either changes.

### 8.2 Risks

- A multi-module ABI/link change touches the TCB boundary, LLVM lowering, clang link, verifier and replayable build evidence. It must be staged behind the existing gate records and must not silently change V1 single-module artifacts.
- Native in-process reload is outside the existing `#![forbid(unsafe_code)]` runtime boundary; the design must not promise in-process native hot reload through a new loader. Bytecode L4 and process-generation replacement are the supported dynamic paths, and multi-module dependency checks still apply to them.
- Interface misclassification can create stale-object or stale-reload errors. The interface hash must be derived from a precise public surface and checked at link and load, not inferred from package version text alone.
- Legacy implicit-global tests can hide leaks. Stage 2 must make the module-graph path strict from the start and keep the legacy CLI mode visibly separate until stage 6 removes it.
- Selfhost real-import splitting has a bootstrap dependency on stage0 and the multi-module linker. Attempting it too early creates a stage1 compiler that cannot compile its own split sources.
- Package/module graph metadata duplicates information (manifest paths, build plan, interfaces, TIR imports). The design must define one authority per fact and make the rest derived and hash-bound: manifest `modules` and source paths are the file authority; package lock pins packages; interface records are derived; TIR imports carry provider interface hashes; build plan and provenance bind them.

### 8.3 Honest non-claims

- This note implements no import, module-reference, package-build, multi-object-link, interface, loader or selfhost change. Grammar v1.3 remains the current grammar; it has no `import` or `use` production. `selfhost/compiler.themis` remains one module in the tree.
- Every proposed keyword, record name, JSON field, schema version, error code and CLI flag is a design draft. None is a published language, TIR, ABI, package or runtime contract.
- The current multi-file type checker behavior is not claimed to satisfy [THEMIS-LANG-LDS-001 section 9](../../spec/language/themis-language-design-spec.md). It is recorded as a gap, not as a supported import feature.
- The text composition in the stdlib harness is not claimed to be module composition, imports, package resolution or a stable source layout.
- The package resolver and lock record are not claimed to resolve modules or interfaces. Their determinism and provenance properties apply to package artifacts; module resolution and interface checks are proposed additions.
- No performance, size, compile-time or security claim is made for separate compilation, interface extraction, dispatch-slot linking or selfhost splitting. Measurements begin when an implementation lands.
- No decision record, specification version, gate record or release-set pin is changed by this note. The owner or architecture authority must approve the decisions in section 8.1 before implementation.

## 9. Related documents

- [Language Design Specification](../../spec/language/themis-language-design-spec.md) section 9 (functions, modules and interfaces) and section 11 (standard library).
- [Architecture Specification](../../spec/architecture/themis-architecture-spec.md) sections 7, 11, 13, 18 and 19.
- [TIR schema](../../spec/tir/themis-tir-schema.md), [ARM64 ABI profile](../../spec/abi/themis-abi-arm64.md), [runtime evolution](../../spec/runtime/themis-runtime-evolution.md) and [bytecode format](../../spec/bytecode/themis-bytecode.md).
- [Package manifest and lock record](../../spec/packaging/themis-package-manifest.md) and [remote registry design](./registry-remote-registry.md).
- [Grammar v1.3](../../spec/grammar/themis-grammar-v1.md), [grammar reference](../../spec/grammar/grammar-reference.md) and [canonical format](../../spec/grammar/canonical-format.md); post-V1 syntax surface in [post-v1-language-syntax.md](./post-v1-language-syntax.md).
- [Selfhost bootstrap design](./selfhost-bootstrap.md), [selfhost full-language coverage](./selfhost-full-language-coverage.md) and [THEMIS-SELFHOST-001](../../spec/selfhost/themis-selfhost-bootstrap.md).
- [Documentation style standard](../documentation-style.md).
