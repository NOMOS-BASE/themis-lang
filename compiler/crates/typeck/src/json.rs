// SPDX-License-Identifier: Apache-2.0

use themis_parser::json::{stringify as stringify_json, Json};

use crate::budget::{CompileTimeBudgets, Limit, MonomorphizationCaps};
use crate::CheckResult;

fn quote(value: &str) -> String {
    stringify_json(&Json::Str(value.to_string()))
}

fn push_limit(out: &mut String, name: &str, limit: &Limit) {
    out.push('"');
    out.push_str(name);
    out.push_str("\":{\"limit\":");
    out.push_str(&limit.value.to_string());
    out.push_str(",\"source\":");
    out.push_str(&quote(limit.source.as_str()));
    out.push('}');
}

fn push_caps(out: &mut String, caps: &MonomorphizationCaps) {
    out.push_str("\"monomorphization_caps\":{");
    push_limit(out, "build_time_seconds", &caps.build_time_seconds);
    out.push(',');
    push_limit(out, "code_size_bytes", &caps.code_size_bytes);
    out.push(',');
    push_limit(out, "instantiation_depth", &caps.instantiation_depth);
    out.push(',');
    push_limit(
        out,
        "specializations_per_item",
        &caps.specializations_per_item,
    );
    out.push('}');
}

fn push_budgets(out: &mut String, budgets: &CompileTimeBudgets) {
    out.push_str("{\"compile_time_budgets\":{");
    push_limit(out, "const_eval_fuel", &budgets.const_eval_fuel);
    out.push(',');
    push_limit(out, "recursion_depth", &budgets.recursion_depth);
    out.push(',');
    push_limit(out, "type_length", &budgets.type_length);
    out.push('}');
}

pub fn document_json(result: &CheckResult) -> String {
    let mut out = String::new();
    push_budgets(&mut out, &result.compile_time_budgets);
    out.push_str(",\"diagnostic_codes\":[");
    for (index, code) in result.diagnostic_codes.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str(&quote(code));
    }
    out.push_str("],\"diagnostics\":[");
    for (index, diagnostic) in result.diagnostics.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str(&diagnostic.to_json());
    }
    out.push_str("],\"impl_selection\":[");
    for (index, entry) in result.impl_selection.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str("{\"for_type\":");
        out.push_str(&quote(&entry.for_type));
        out.push_str(",\"generation_id\":");
        out.push_str(&quote(&entry.generation_id));
        out.push_str(",\"impl\":");
        out.push_str(&quote(&entry.impl_id));
        out.push_str(",\"module_id\":");
        out.push_str(&quote(&entry.module_id));
        out.push_str(",\"trait\":");
        out.push_str(&quote(&entry.trait_name));
        out.push('}');
    }
    out.push_str("],\"modules\":[");
    for (index, module) in result.modules.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str("{\"generation_id\":");
        out.push_str(&quote(&module.generation_id));
        out.push_str(",\"module_id\":");
        out.push_str(&quote(&module.module_id));
        out.push_str(",\"module_name\":");
        out.push_str(&quote(&module.module_name));
        out.push('}');
    }
    out.push_str("],");
    push_caps(&mut out, &result.monomorphization_caps);
    out.push_str(",\"ok\":");
    out.push_str(if result.ok { "true" } else { "false" });
    out.push_str(",\"schema_version\":\"");
    out.push_str(themis_parser::DIAGNOSTIC_SCHEMA_VERSION);
    out.push_str("\",\"specializations\":[");
    for (index, entry) in result.specializations.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str("{\"identity\":");
        out.push_str(&quote(&entry.identity));
        out.push_str(",\"symbol\":");
        out.push_str(&quote(&entry.symbol));
        out.push_str(",\"type_args\":[");
        for (arg_index, arg) in entry.type_args.iter().enumerate() {
            if arg_index > 0 {
                out.push(',');
            }
            out.push_str(&quote(arg));
        }
        out.push_str("]}");
    }
    out.push_str("]}");
    out
}
