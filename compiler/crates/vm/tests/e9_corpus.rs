use std::collections::BTreeSet;

use themis_vm::e9::{corpus, static_metrics, ArgKind, Program};
use themis_vm::{execute_container, Value, ValueType};

#[test]
fn e9_corpus_is_fixed_and_deterministic() {
    let first = corpus();
    let second = corpus();
    assert!(first.len() >= 8, "corpus needs at least 8 programs");

    let mut names = BTreeSet::new();
    for (left, right) in first.iter().zip(second.iter()) {
        assert!(
            names.insert(left.name),
            "duplicate program name {}",
            left.name
        );
        let a = static_metrics(left);
        let b = static_metrics(right);
        assert_eq!(a.instruction_count, b.instruction_count);
        assert_eq!(a.byte_size, b.byte_size);
        assert!(a.instruction_count > 0);
        assert!(a.byte_size > 0);
    }
}

#[test]
fn e9_corpus_covers_required_subset() {
    let programs = corpus();
    let code_text: Vec<String> = programs
        .iter()
        .map(|program| {
            String::from_utf8(
                program
                    .container
                    .section(themis_bytecode::CODE_TAG)
                    .expect("code section")
                    .payload
                    .clone(),
            )
            .expect("utf8")
        })
        .collect();
    let joined = code_text.join("\n");
    for needle in [
        "\"op\":\"const\"",
        "\"op\":\"let\"",
        "\"op\":\"binop\"",
        "\"op\":\"cond_br\"",
        "\"op\":\"call\"",
        "\"op\":\"block\"",
        "\"op\":\"if\"",
        "\"op\":\"return\"",
    ] {
        assert!(joined.contains(needle), "corpus misses {}", needle);
    }
    for op in ["add", "sub", "mul", "eq", "lt"] {
        assert!(
            joined.contains(&format!("\"binop\":\"{}\"", op)),
            "corpus misses binop {}",
            op
        );
    }
    for kind in [ArgKind::None, ArgKind::Bool, ArgKind::I64] {
        assert!(programs.iter().any(|program| program.arg == kind));
    }
}

#[test]
fn e9_corpus_programs_execute_and_keep_types() {
    for program in corpus() {
        let args = match program.arg {
            ArgKind::None => Vec::new(),
            ArgKind::Bool => vec![Value::Bool(true)],
            ArgKind::I64 => vec![Value::I64(41)],
        };
        let result = execute_container(&program.container, program.entry, &args)
            .unwrap_or_else(|error| panic!("{} failed: {}", program.name, error));
        assert_eq!(
            result.value_type(),
            expected_result_type(&program),
            "{} result type",
            program.name
        );
    }
}

fn expected_result_type(program: &Program) -> ValueType {
    match program.name {
        "binop_mix" | "call_with_branch" => ValueType::Bool,
        _ => ValueType::I64,
    }
}
