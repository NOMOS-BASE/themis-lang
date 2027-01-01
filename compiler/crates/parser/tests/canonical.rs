// SPDX-License-Identifier: Apache-2.0

//! Canonical formatter conformance for the C2 `kw-record-delimited` parse
//! tree (canonical-format.md v0.0.23): exact match against
//! `golden_canonical_text.C2` of the 96 full tasks (120 module files, T4
//! contributes main + lib) and the 12 pilot tasks (15 module files; 9 tasks /
//! 9 modules exact, 3 waived pilot T4 tasks / 6 modules allowed to differ
//! only by stale '. ' field-access spacing per techlead decision (b)),
//! idempotence, token identity, symbol-ID identity, determinism and canonical
//! text shape (ASCII, LF, no trailing whitespace, one LF at end).
//!
//! The canonical printer follows `golden_canonical_text` where the published
//! goldens and two prose lines of canonical-format.md disagree (no blank line
//! between top-level items; one space before `<` and `[` in generic arguments
//! and parameters). See the module comment in
//! `compiler/crates/parser/src/canonical.rs` for the rationale and the
//! deliberate ponytail omissions.

mod common;

use common::{c2_modules, canonical_c2_modules, task_files, ModuleSource};
use themis_lexer::{lex, TokenKind};
use themis_parser::{canonical_text, parse_module, ParseResult, Symbol};

fn non_trivia_tokens(source: &str, file: &str) -> Vec<(TokenKind, String)> {
    let out = lex(source.as_bytes(), file);
    assert!(
        out.diagnostics.is_empty(),
        "lexer diagnostics for {}: {:?}",
        file,
        out.diagnostics
    );
    out.tokens
        .into_iter()
        .filter(|token| token.kind != TokenKind::Comment && token.kind != TokenKind::Newline)
        .map(|token| (token.kind, token.text))
        .collect()
}

fn symbol_signature(symbols: &[Symbol]) -> Vec<(String, String, String, Option<String>)> {
    symbols
        .iter()
        .map(|symbol| {
            (
                symbol.id.clone(),
                symbol.kind.as_str().to_string(),
                symbol.name.clone(),
                symbol.parent.clone(),
            )
        })
        .collect()
}

fn assert_canonical_shape(text: &str) {
    assert!(text.is_ascii(), "canonical text must be ASCII");
    assert!(!text.contains('\r'), "canonical text must use LF only");
    assert!(
        text.ends_with('\n') && !text.ends_with("\n\n"),
        "canonical text must end with exactly one LF"
    );
    assert!(
        text.split('\n').all(|line| line == line.trim_end()),
        "canonical text must not have trailing whitespace"
    );
}

fn first_difference(actual: &str, expected: &str) -> String {
    let actual_lines: Vec<&str> = actual.lines().collect();
    let expected_lines: Vec<&str> = expected.lines().collect();
    let limit = actual_lines.len().max(expected_lines.len());
    for index in 0..limit {
        let a = actual_lines.get(index).copied().unwrap_or("<missing>");
        let e = expected_lines.get(index).copied().unwrap_or("<missing>");
        if a != e {
            return format!(
                "first difference at line {}: golden {:?} vs printed {:?}",
                index + 1,
                e,
                a
            );
        }
    }
    format!(
        "texts differ only in trailing bytes: golden {} bytes vs printed {} bytes",
        expected.len(),
        actual.len()
    )
}

/// Check round-trip properties of one module and return `Some(diff)` when the
/// canonical text is not byte-identical to the golden canonical text.
fn check_roundtrip(module: &ModuleSource, expected: &str) -> Option<String> {
    let first: ParseResult = parse_module(module.source.as_bytes(), &module.name);
    assert!(
        first.ok,
        "{} {} must parse, diagnostics: {:?}",
        module.task, module.name, first.diagnostics
    );
    let ast = first.module.as_ref().expect("ok parse has module");
    let printed = canonical_text(ast);
    // determinism: printing the same AST twice gives the same bytes.
    assert_eq!(printed, canonical_text(ast));
    assert_canonical_shape(&printed);
    // idempotence: parse(canonical) ok and print(parse(canonical)) == canonical.
    let second = parse_module(printed.as_bytes(), &module.name);
    assert!(
        second.ok,
        "{} {} canonical text must reparse, diagnostics: {:?}",
        module.task, module.name, second.diagnostics
    );
    assert!(second.diagnostics.is_empty());
    let ast2 = second.module.as_ref().expect("ok parse has module");
    assert_eq!(canonical_text(ast2), printed);
    // token identity: lexer tokens of original and canonical are the same list.
    assert_eq!(
        non_trivia_tokens(&module.source, &module.name),
        non_trivia_tokens(&printed, &module.name),
        "{} {} token stream changed in round trip",
        module.task,
        module.name
    );
    // symbol ID identity: same structural path IDs and names in both parses.
    assert_eq!(
        symbol_signature(&first.symbols),
        symbol_signature(&second.symbols),
        "{} {} symbol IDs changed in round trip",
        module.task,
        module.name
    );
    if printed != expected {
        return Some(first_difference(&printed, expected));
    }
    None
}

fn assert_roundtrip(module: &ModuleSource, expected: &str) {
    if let Some(diff) = check_roundtrip(module, expected) {
        panic!(
            "{} {} canonical text must equal golden_canonical_text.C2 ({})",
            module.task, module.name, diff
        );
    }
}

fn corpus_canonical(group: &str) -> (usize, usize, usize, usize, Vec<String>) {
    let tasks = task_files(group);
    let mut modules = 0usize;
    let mut exact = 0usize;
    let mut mismatches = Vec::new();
    for task in &tasks {
        let sources = c2_modules(task);
        let golden = canonical_c2_modules(task);
        assert_eq!(
            sources.len(),
            golden.len(),
            "{} module count mismatch",
            task.display()
        );
        for (module, expected) in sources.iter().zip(golden.iter()) {
            assert_eq!(module.name, expected.name);
            modules += 1;
            match check_roundtrip(module, &expected.source) {
                None => exact += 1,
                Some(diff) => mismatches.push(format!("{} {}: {}", module.task, module.name, diff)),
            }
        }
    }
    (tasks.len(), modules, exact, modules - exact, mismatches)
}

#[test]
fn canonical_full_96_tasks_exact_match() {
    let (tasks, modules, exact, mismatched, mismatches) = corpus_canonical("full");
    assert_eq!(tasks, 96, "full corpus task count");
    assert_eq!(
        modules, 120,
        "full corpus C2 module file count (96 tasks + T4 extra lib files)"
    );
    println!(
        "canonical full: {}/96 tasks, {}/{} C2 modules exact golden canonical match; idempotent, \
         token-identical, symbol-identical, deterministic {}/{}",
        tasks, exact, modules, exact, modules
    );
    assert!(mismatches.is_empty(), "full mismatches: {:?}", mismatches);
    assert_eq!(exact, 120);
    assert_eq!(mismatched, 0);
}

/// Techlead-waived pilot T4 module files (decision (b), 2026-12-30): the three
/// pilot T4 task JSONs were frozen before F4 and carry a stale
/// `golden_canonical_text.C2` that puts a space after every field-access dot
/// (`p. weight`) while canonical-format.md section 2 says `a.b` and the 120
/// full modules + the 9 other pilot modules all use `p.weight`. The pilot
/// corpus is excluded from final results (plan section 6.3), so the fixtures
/// stay untouched and these 6 module files are exempt from exact match,
/// subject to the diff-only-dot-spacing check in
/// `pilot_t4_exempt_difference_is_only_dot_spacing`.
const PILOT_T4_EXEMPT: [(&str, &str); 6] = [
    ("T4-D1.json", "lib"),
    ("T4-D1.json", "main"),
    ("T4-P1.json", "lib"),
    ("T4-P1.json", "main"),
    ("T4-W1.json", "lib"),
    ("T4-W1.json", "main"),
];

fn is_pilot_t4_exempt(task: &str, name: &str) -> bool {
    PILOT_T4_EXEMPT.contains(&(task, name))
}

#[test]
fn canonical_pilot_12_tasks_exact_match() {
    let tasks = task_files("pilot");
    assert_eq!(tasks.len(), 12, "pilot task count");
    let mut modules = 0usize;
    let mut exact_tasks = 0usize;
    let mut exact = 0usize;
    let mut exempt = 0usize;
    let mut mismatches = Vec::new();
    for task in &tasks {
        let sources = c2_modules(task);
        let golden = canonical_c2_modules(task);
        assert_eq!(
            sources.len(),
            golden.len(),
            "pilot module count mismatch for {}",
            task.display()
        );
        let mut task_exact = true;
        for (module, expected) in sources.iter().zip(golden.iter()) {
            assert_eq!(module.name, expected.name);
            modules += 1;
            let diff = check_roundtrip(module, &expected.source);
            match (diff, is_pilot_t4_exempt(&module.task, &module.name)) {
                (None, _) => exact += 1,
                (Some(_), true) => {
                    exempt += 1;
                    task_exact = false;
                }
                (Some(diff), false) => {
                    task_exact = false;
                    mismatches.push(format!("{} {}: {}", module.task, module.name, diff));
                }
            }
        }
        if task_exact {
            exact_tasks += 1;
        }
    }
    assert_eq!(
        modules, 15,
        "pilot C2 module file count (12 tasks + T4 extra lib files)"
    );
    println!(
        "canonical pilot: 12/12 tasks parse ok; {}/12 tasks ({}/15 modules) exact golden \
         canonical match; 3 tasks ({exempt} modules, waived) exempt; idempotent, \
         token-identical, symbol-identical, deterministic for all 15 modules",
        exact_tasks, exact
    );
    assert_eq!(exact_tasks, 9, "pilot tasks with exact canonical match");
    assert_eq!(exact, 9, "pilot modules with exact canonical match");
    assert_eq!(exempt, 6, "waived pilot T4 modules");
    assert!(
        mismatches.is_empty(),
        "pilot mismatches outside the waived T4 exemptions:\n  {}",
        mismatches.join("\n  ")
    );
}

#[test]
fn canonical_samples_roundtrip_and_normalize_whitespace() {
    let path = common::repo_root().join("tests/grammar/golden/tools/samples.json");
    let json = themis_parser::json::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let samples = json.get("C2").and_then(|value| value.as_array()).unwrap();
    assert_eq!(samples.len(), 4);
    for (index, sample) in samples.iter().enumerate() {
        let source = sample.as_str().expect("sample is a string");
        let name = format!("sample-{}", index);
        let first = parse_module(source.as_bytes(), &name);
        assert!(
            first.ok,
            "C2 sample {} must parse, diagnostics: {:?}",
            index, first.diagnostics
        );
        let ast = first.module.as_ref().unwrap();
        let printed = canonical_text(ast);
        assert_eq!(printed, canonical_text(ast), "print is deterministic");
        assert_canonical_shape(&printed);
        let second = parse_module(printed.as_bytes(), &name);
        assert!(
            second.ok,
            "C2 sample {} canonical text must reparse, diagnostics: {:?}",
            index, second.diagnostics
        );
        let ast2 = second.module.as_ref().unwrap();
        assert_eq!(
            canonical_text(ast2),
            printed,
            "canonical must be idempotent"
        );
        assert_eq!(
            non_trivia_tokens(source, &name),
            non_trivia_tokens(&printed, &name),
            "C2 sample {} token stream changed in canonical round trip",
            index
        );
        assert_eq!(
            symbol_signature(&first.symbols),
            symbol_signature(&second.symbols),
            "C2 sample {} symbol IDs changed in canonical round trip",
            index
        );
    }
    // Sample 1 carries non-canonical spacing, generic bounds, mut let, array
    // literal, atomic expression, dispatch and export; its canonical text is
    // the token glue rule applied to the same token stream.
    let printed = {
        let source = samples[1].as_str().unwrap();
        let ast = parse_module(source.as_bytes(), "sample-1")
            .module
            .expect("sample 1 parses");
        canonical_text(&ast)
    };
    for expected in [
        "  trait Show [T] do\n    fn show (self: T) -> Text effects none\n  end\n",
        "  impl Show for Point do\n",
        "  const LIMIT: Int = 1024 budget 100\n",
        "  fn use [T: Show] (grant g: T, move owned: Point, allocator al: Allocator) -> Int effects filesystem, memory_mutate do\n",
        "      let mut x: linear Point = { x: 1, y: 2 }\n",
        "    let m: Map <Text, Int> = dispatch make()\n",
        "    let xs = array (1, 2, 3)\n",
        "    let o = match z { None -> 0, Some(v) -> v }\n",
    ] {
        assert!(
            printed.contains(expected),
            "sample 1 canonical text is missing {:?}:\n{}",
            expected,
            printed
        );
    }
    // Sample 2 covers atomic expression, tuple expression and record type.
    let printed2 = {
        let source = samples[2].as_str().unwrap();
        let ast = parse_module(source.as_bytes(), "sample-2")
            .module
            .expect("sample 2 parses");
        canonical_text(&ast)
    };
    for expected in [
        "    let a = atomic (0)\n",
        "    let t = (1, 2)\n",
        "    let b = not true and false or true\n",
    ] {
        assert!(
            printed2.contains(expected),
            "sample 2 canonical text is missing {:?}:\n{}",
            expected,
            printed2
        );
    }
    println!("samples C2: 4/4 canonical roundtrip, token-identical, symbol-identical, idempotent");
}

#[test]
fn pilot_t4_exempt_difference_is_only_dot_spacing() {
    // The waived pilot T4 files may differ from `golden_canonical_text.C2`
    // ONLY by the stale '. ' field-access dot spacing: after replacing '. '
    // with '.' in the golden the text must be byte-identical to our print, so
    // any other difference (or a waived file that suddenly matches) fails.
    let mut seen: Vec<(String, String)> = Vec::new();
    let mut differing_lines = 0usize;
    for task in task_files("pilot") {
        let sources = c2_modules(&task);
        let golden = canonical_c2_modules(&task);
        for (module, expected) in sources.iter().zip(golden.iter()) {
            let first = parse_module(module.source.as_bytes(), &module.name);
            assert!(first.ok);
            let printed = canonical_text(first.module.as_ref().unwrap());
            if !is_pilot_t4_exempt(&module.task, &module.name) {
                assert_eq!(
                    printed, expected.source,
                    "non-waived {} {} must match golden canonical exactly",
                    module.task, module.name
                );
                continue;
            }
            seen.push((module.task.clone(), module.name.clone()));
            let repaired = expected.source.replace(". ", ".");
            assert_ne!(
                printed, expected.source,
                "waived {} {} unexpectedly matches the stale golden; drop it from PILOT_T4_EXEMPT",
                module.task, module.name
            );
            assert_eq!(
                printed, repaired,
                "{} {} differs from the stale golden by more than field-access dot spacing",
                module.task, module.name
            );
            assert_eq!(
                printed.lines().count(),
                expected.source.lines().count(),
                "{} {} line count changed",
                module.task,
                module.name
            );
            differing_lines += printed
                .lines()
                .zip(expected.source.lines())
                .filter(|(a, b)| a != b)
                .count();
        }
    }
    seen.sort();
    let mut expected_list: Vec<(String, String)> = PILOT_T4_EXEMPT
        .iter()
        .map(|(task, name)| (task.to_string(), name.to_string()))
        .collect();
    expected_list.sort();
    assert_eq!(seen, expected_list, "waived pilot T4 module file list");
    println!(
        "pilot T4 exempt: {}/{} waived files / {} lines differ only by stale '. ' \
         field-access dot spacing (waiver decision (b))",
        seen.len(),
        expected_list.len(),
        differing_lines
    );
}

#[test]
fn canonical_spec_sample_and_comment_stripping() {
    // canonical-format.md section 4 sample, with ragged whitespace and a
    // comment added in the input; the canonical text is the published sample.
    let source = "module M id \"pkg.demo\" generation 2 aliasing tree_borrows do\n   fn sum ( a : Int , b : Int ) -> Int   effects none do // sum\n      ret   a   add  b // add\n   end\nend\n";
    let expected = "module M id \"pkg.demo\" generation 2 aliasing tree_borrows do\n  fn sum (a: Int, b: Int) -> Int effects none do\n    ret a add b\n  end\nend\n";
    let module = ModuleSource {
        task: "<spec-sample>".to_string(),
        name: "main".to_string(),
        source: source.to_string(),
    };
    assert_roundtrip(&module, expected);
    assert!(!expected.contains("//"));
    println!("canonical spec sample: whitespace normalized, comment not printed");
}

#[test]
fn canonical_empty_record_and_block_shapes() {
    // Empty record literal and record type print as `{ }`; an empty block body
    // prints header line then `end`. These forms are absent from the corpus.
    let source = "module Empty id \"pkg.empty\" generation 1 aliasing tree_borrows do\n  record nothing { }\n  fn blank () -> Int effects none do\n  end\n  fn make (n: Int) -> record { } effects none do\n    let z = { }\n    ret z\n  end\nend\n";
    let expected = "module Empty id \"pkg.empty\" generation 1 aliasing tree_borrows do\n  record nothing { }\n  fn blank () -> Int effects none do\n  end\n  fn make (n: Int) -> record { } effects none do\n    let z = { }\n    ret z\n  end\nend\n";
    let module = ModuleSource {
        task: "<empty-shapes>".to_string(),
        name: "main".to_string(),
        source: source.to_string(),
    };
    assert_roundtrip(&module, expected);
    println!("canonical empty shapes: record {{ }}, record type, empty block all exact");
}

#[test]
fn canonical_grant_requires_annotation() {
    // Grammar v1.2 (WP-27): the requires annotation prints after the parameter
    // type in the fixed canonical right order read, write, call, attenuate.
    let source = "module m id \"themis.grammar.requires\" generation 1 aliasing tree_borrows do\n  capability net_cap network\n  grant net_cap at boundary main\n  export version 1 fn send (grant c: capability net_cap requires read, write, call) -> Int effects network do\n    ret 0\n  end\n  fn receive (grant c: capability net_cap requires read) -> Int effects network do\n    ret 1\n  end\nend\n";
    let module = ModuleSource {
        task: "<requires-annotation>".to_string(),
        name: "main".to_string(),
        source: source.to_string(),
    };
    assert_roundtrip(&module, source);
    // Out-of-order rights are canonicalized to the fixed right order.
    let unsorted = source.replace("requires read, write, call", "requires call, write, read");
    let parsed = parse_module(unsorted.as_bytes(), "main");
    assert!(parsed.ok && parsed.diagnostics.is_empty());
    assert_eq!(
        canonical_text(parsed.module.as_ref().expect("module")),
        source
    );
}

#[test]
fn canonical_grant_requires_followed_by_more_parameters() {
    // Grammar v1.2: the requires list ends at the comma that separates the
    // next parameter; the grant parameter may be followed by more parameters.
    let source = "module m id \"themis.grammar.requires.more\" generation 1 aliasing tree_borrows do\n  capability net_cap network\n  grant net_cap at boundary main\n  export version 1 fn send (grant c: capability net_cap requires read, write, host: Text, port: Int) -> Int effects network do\n    ret port\n  end\nend\n";
    let module = ModuleSource {
        task: "<requires-more-params>".to_string(),
        name: "main".to_string(),
        source: source.to_string(),
    };
    assert_roundtrip(&module, source);
}
