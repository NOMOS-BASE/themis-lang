// QA harness for tests/native: exposes the repository reference TIR
// evaluator and the load-time validated bytecode VM as JSON CLI calls.
// It never edits compiler crates; it only links the existing release crates.

use std::env;
use std::fs;
use std::process;

use themis_vm::{run_bytes, ExecError, Value as VmValue};

fn json_string(text: &str) -> String {
    let mut out = String::from("\"");
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}




fn parse_container_args(args: &[String]) -> (String, Vec<VmValue>) {
    let entry = args.first().cloned().unwrap_or_default();
    let mut values = Vec::new();
    for raw in args.iter().skip(1) {
        if let Some(n) = raw.strip_prefix("i64:") {
            values.push(VmValue::I64(n.parse::<i64>().unwrap_or(0)));
        } else if raw == "bool:true" {
            values.push(VmValue::Bool(true));
        } else if raw == "bool:false" {
            values.push(VmValue::Bool(false));
        } else if raw == "unit" {
            values.push(VmValue::Unit);
        }
    }
    (entry, values)
}

fn cmd_ref(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        eprintln!("usage: native-qa-harness ref <tir.json>");
        return 2;
    };
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            println!("{{\"ok\":false,\"reason\":{}}}", json_string(&format!("io:{}", error)));
            return 1;
        }
    };
    let document = match themis_tir::parse_json_strict(&bytes) {
        Ok(value) => value,
        Err(error) => {
            println!("{{\"ok\":false,\"reason\":{}}}", json_string(&format!("parse:{}", error)));
            return 1;
        }
    };
    let exec = match themis_tir_opt::eval::document_to_vm_db10(&document) {
        Ok(exec) => exec,
        Err(reason) => {
            println!("{{\"ok\":false,\"reason\":{}}}", json_string(&reason));
            return 0;
        }
    };
    match themis_tir_opt::eval::evaluate(&exec) {
        Ok(outcomes) => {
            let encoded = outcomes
                .iter()
                .map(|o| json_string(o))
                .collect::<Vec<_>>()
                .join(",");
            println!(
                "{{\"ok\":true,\"entry\":{},\"outcomes\":[{}]}}",
                json_string(&exec.entry_function),
                encoded
            );
            0
        }
        Err(reason) => {
            println!("{{\"ok\":false,\"reason\":{}}}", json_string(&reason));
            0
        }
    }
}

fn cmd_vm(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        eprintln!("usage: native-qa-harness vm <container.json> [entry] [args...]");
        return 2;
    };
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            println!("{{\"status\":\"io\",\"code\":{}}}", json_string(&format!("{}", error)));
            return 1;
        }
    };
    let (entry, values) = parse_container_args(&args[1..]);
    match run_bytes(&bytes, &entry, &values) {
        Ok(value) => {
            let hex = |bytes: &[u8]| -> String {
                bytes.iter().map(|byte| format!("{:02x}", byte)).collect::<String>()
            };
            let text = match value {
                VmValue::I64(n) => format!("value:i64:{}", n),
                VmValue::Bool(flag) => format!("value:bool:{}", flag),
                VmValue::Unit => "value:unit".to_string(),
                VmValue::Text(bytes) => format!("value:text:{}", hex(&bytes)),
                VmValue::Bytes(bytes) => format!("value:bytes:{}", hex(&bytes)),
                VmValue::Fn(id) => format!("value:fn:{}", id),
            };
            println!("{{\"status\":\"ok\",\"outcome\":{}}}", json_string(&text));
            0
        }
        Err(error) => {
            let kind = match &error {
                ExecError::Decode(_) => "decode",
                ExecError::Validation(_) => "validation",
                ExecError::Vm(_) => "vm",
            };
            println!(
                "{{\"status\":\"error\",\"kind\":{},\"code\":{}}}",
                json_string(kind),
                json_string(error.code())
            );
            0
        }
    }
}

fn cmd_validate(args: &[String]) -> i32 {
    let Some(path) = args.first() else {
        eprintln!("usage: native-qa-harness validate <container.json>");
        return 2;
    };
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            println!("{{\"status\":\"io\",\"code\":{}}}", json_string(&format!("{}", error)));
            return 1;
        }
    };
    match themis_bytecode::decode(&bytes) {
        Err(error) => {
            println!(
                "{{\"status\":\"error\",\"kind\":\"decode\",\"code\":{}}}",
                json_string(error.code.as_str())
            );
            0
        }
        Ok(container) => match themis_bytecode::validate(&container) {
            Ok(_) => {
                println!("{{\"status\":\"ok\"}}");
                0
            }
            Err(error) => {
                println!(
                    "{{\"status\":\"error\",\"kind\":\"validation\",\"code\":{}}}",
                    json_string(error.code.as_str())
                );
                0
            }
        },
    }
}

fn return_process(code: i32) -> ! {
    process::exit(code);
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(command) = args.first() else {
        eprintln!("usage: native-qa-harness <ref|vm|validate> ...");
        process::exit(2);
    };
    let rest = &args[1..];
    let code = match command.as_str() {
        "ref" => cmd_ref(rest),
        "vm" => cmd_vm(rest),
        "validate" => cmd_validate(rest),
        "tir-hash" => {
            let Some(path) = rest.first() else {
                eprintln!("usage: native-qa-harness tir-hash <tir.json>");
                return_process(2);
            };
            let bytes = match fs::read(path) {
                Ok(bytes) => bytes,
                Err(error) => {
                    eprintln!("cannot read {}: {}", path, error);
                    return_process(1);
                }
            };
            let document = match themis_tir::parse_json_strict(&bytes) {
                Ok(document) => document,
                Err(error) => {
                    eprintln!("parse error: {}", error);
                    return_process(1);
                }
            };
            match themis_tir::tir_hash_record(&document) {
                Ok(record) => {
                    match themis_tir::canonical_json(&record.to_value()) {
                        Ok(bytes) => println!("{}", String::from_utf8_lossy(&bytes)),
                        Err(error) => {
                            eprintln!("canonical error: {:?}", error);
                            return_process(1);
                        }
                    }
                    0
                }
                Err(error) => {
                    eprintln!("hash error: {:?}", error);
                    return_process(1);
                }
            }
        }
        other => {
            eprintln!("native-qa-harness: unknown command {}", other);
            2
        }
    };
    process::exit(code);
}
