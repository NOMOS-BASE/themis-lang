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
fn child_large_module_memory() {
    if !is_child() {
        return;
    }
    // A 15 MiB module text payload exceeds the 14 MiB usable capacity of a
    // 16 MiB contract (reserve = 2 MiB).
    let big = vec![b'x'; 15 * 1024 * 1024];
    let module = Module {
        module_id: "vm.resource.big".to_string(),
        functions: vec![Function {
            id: "main".to_string(),
            name: "main".to_string(),
            params: Vec::new(),
            result: ValueType::Text,
            entry_block: "b0".to_string(),
            blocks: vec![Block {
                id: "b0".to_string(),
                instructions: vec![Instr::Const {
                    id: "c".to_string(),
                    value: Value::Text(big),
                }],
                terminator: Terminator::Return("c".to_string()),
            }],
        }],
    };
    println!("before-vm-memory-fail");
    use std::io::Write;
    let _ = std::io::stdout().flush();
    let _ = themis_vm::eval(&module, "main", &[]);
    println!("unexpectedly succeeded");
}

#[test]
fn child_small_module_under_memory_limit() {
    if !is_child() {
        return;
    }
    // Repeated evaluation charges and releases the module/frame estimates; the
    // ledger must return to zero and never exceed the 16 MiB contract.
    for _ in 0..200 {
        let result = themis_vm::eval(&module(), "main", &[]).expect("evaluate");
        assert_eq!(result, Value::I64(7));
    }
    let (used, peak, capacity, limit) = themis_vm::resource::memory_snapshot();
    assert_eq!(used, 0, "VM memory ledger leaked");
    assert!(capacity > 0 && capacity < limit);
    assert!(peak <= capacity, "peak {peak} > capacity {capacity}");
    println!("VM_SMALL_OK peak={peak} capacity={capacity}");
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
fn low_cap_memory_fail_fast_exits_70_and_preserves_stdout() {
    let output = run_child(
        "child_large_module_memory",
        &[
            ("THEMIS_RESOURCE_MEMORY_LIMIT_BYTES", "16777216"),
            ("THEMIS_RESOURCE_TOTAL_CORES", "10"),
            ("THEMIS_RESOURCE_USABLE_CORES", "10"),
        ],
    );
    assert_eq!(
        output.status.code(),
        Some(70),
        "expected clean exit 70 (not a signal/abort)\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    assert!(
        stderr.contains("themis-runtime: RES-E-MEMORY-QUOTA:"),
        "stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("implicit allocation of"),
        "stderr:\n{stderr}"
    );
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("before-vm-memory-fail"),
        "stdout before fail-fast not preserved:\n{}",
        String::from_utf8_lossy(&output.stdout)
    );
}

#[test]
fn small_module_fits_16mib_contract_and_releases_charges() {
    let output = run_child(
        "child_small_module_under_memory_limit",
        &[
            ("THEMIS_RESOURCE_MEMORY_LIMIT_BYTES", "16777216"),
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
    assert!(String::from_utf8_lossy(&output.stdout).contains("VM_SMALL_OK"));
    assert!(String::from_utf8_lossy(&output.stderr).is_empty());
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
