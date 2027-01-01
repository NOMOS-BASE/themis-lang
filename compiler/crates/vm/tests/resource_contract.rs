//! Runtime resource contract (`THEMIS_RESOURCE_*`) evidence for the VM.
//!
//! Fail-fast CPU-budget exits (71) and configuration exits (2) terminate the
//! interpreter process, so each scenario re-executes this test binary as a
//! child with its own environment.

use std::process::{Command, Output};

use themis_vm::{Block, Function, Instr, Module, Terminator, Value, ValueType};

fn module() -> Module {
    Module {
        module_id: "vm.resource.test".to_string(),
        functions: vec![Function {
            id: "main".to_string(),
            name: "main".to_string(),
            params: Vec::new(),
            result: ValueType::I64,
            entry_block: "b0".to_string(),
            blocks: vec![Block {
                id: "b0".to_string(),
                instructions: vec![Instr::Const {
                    id: "c".to_string(),
                    value: Value::I64(7),
                }],
                terminator: Terminator::Return("c".to_string()),
            }],
        }],
    }
}

fn is_child() -> bool {
    std::env::var("THEMIS_VM_RESOURCE_CHILD").ok().as_deref() == Some("1")
}

fn run_child(test_name: &str, envs: &[(&str, &str)]) -> Output {
    let exe = std::env::current_exe().expect("current test executable");
    let mut command = Command::new(exe);
    command
        .arg("--exact")
        .arg(test_name)
        .arg("--nocapture")
        .arg("--test-threads=1");
    command.env_clear();
    command.env("THEMIS_VM_RESOURCE_CHILD", "1");
    for (key, value) in envs {
        command.env(key, value);
    }
    command.output().expect("spawn child test process")
}

#[test]
fn child_runs_module() {
    if !is_child() {
        return;
    }
    let result = themis_vm::eval(&module(), "main", &[]).expect("evaluate");
    println!("VM_RESULT={:?}", result);
}

#[test]
fn cpu_budget_fail_fast_exits_71() {
    let output = run_child(
        "child_runs_module",
        &[("THEMIS_RESOURCE_CPU_BUDGET_US", "1")],
    );
    assert_eq!(
        output.status.code(),
        Some(71),
        "expected exit 71\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    assert!(stderr.contains("themis-runtime: RES-E-CPU-BUDGET:"));
    assert!(stderr.contains("detected at vm instruction"));
}

#[test]
fn explicit_zero_cpu_budget_is_a_configuration_error() {
    let output = run_child(
        "child_runs_module",
        &[("THEMIS_RESOURCE_CPU_BUDGET_US", "0")],
    );
    assert_eq!(
        output.status.code(),
        Some(2),
        "expected exit 2\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stderr).contains("RES-E-CPU-BUDGET-FORMAT"));
}

#[test]
fn malformed_contract_is_a_configuration_error() {
    let output = run_child(
        "child_runs_module",
        &[("THEMIS_RESOURCE_MEMORY_LIMIT_BYTES", "nope")],
    );
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("RES-E-MEMORY-FORMAT"));
}

#[test]
fn generous_budget_and_rate_allow_normal_evaluation() {
    let output = run_child(
        "child_runs_module",
        &[
            ("THEMIS_RESOURCE_CPU_BUDGET_US", "60000000"),
            ("THEMIS_RESOURCE_CPU_RATE_PERCENT", "85"),
            ("THEMIS_RESOURCE_TOTAL_CORES", "10"),
            ("THEMIS_RESOURCE_USABLE_CORES", "10"),
        ],
    );
    assert!(
        output.status.success(),
        "child failed: status {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("VM_RESULT=I64(7)"));
    assert!(String::from_utf8_lossy(&output.stderr).is_empty());
}
