// SPDX-License-Identifier: Apache-2.0

use themis_parser::json::{stringify as stringify_json, Json};

use crate::CheckResult;

fn quote(value: &str) -> String {
    stringify_json(&Json::Str(value.to_string()))
}

pub fn document_json(result: &CheckResult) -> String {
    let mut out = String::new();
    out.push_str("{\"diagnostic_codes\":[");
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
    out.push_str("],\"ok\":");
    out.push_str(if result.ok { "true" } else { "false" });
    out.push_str(",\"schema_version\":\"1.0\"}");
    out
}
