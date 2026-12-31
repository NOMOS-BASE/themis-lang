use std::collections::{BTreeMap, BTreeSet};

use themis_tir::Value;

use crate::{req, req_array, req_str, ABI_PROFILE_VERSION, TIR_SCHEMA_VERSION};

fn input_error(message: impl Into<String>) -> crate::LowerError {
    crate::LowerError::new("LLVM-E-INPUT", message)
}

fn document_nodes(document: &Value) -> Result<Vec<(String, &'static str)>, crate::LowerError> {
    let module = req(document, "module")?;
    let functions = req_array(module, "functions")?;
    let mut nodes: Vec<(String, &'static str)> = Vec::new();
    for function in functions {
        let fn_id = req_str(function, "id")?;
        nodes.push((fn_id.to_string(), "function"));
        let regions = req_array(function, "regions")?;
        for region in regions {
            let blocks = req_array(region, "blocks")?;
            for block in blocks {
                let block_id = req_str(block, "id")?;
                let block_node = format!("{}.{}", fn_id, block_id);
                nodes.push((block_node.clone(), "block"));
                let instructions = req_array(block, "instructions")?;
                for instruction in instructions {
                    let instr_id = req_str(instruction, "id")?;
                    nodes.push((format!("{}.{}", block_node, instr_id), "instruction"));
                }
                nodes.push((format!("{}.term", block_node), "terminator"));
            }
        }
    }
    Ok(nodes)
}

fn make_row(ordinal: usize, tir_node_id: &str, node_kind: &str) -> Value {
    let mut row = BTreeMap::new();
    row.insert("ordinal".to_string(), Value::Int(ordinal as i64));
    row.insert(
        "tir_node_id".to_string(),
        Value::String(tir_node_id.to_string()),
    );
    row.insert(
        "node_kind".to_string(),
        Value::String(node_kind.to_string()),
    );
    row.insert("source_file".to_string(), Value::String(String::new()));
    for field in [
        "byte_start",
        "byte_end",
        "line_start",
        "col_start",
        "line_end",
        "col_end",
    ] {
        row.insert(field.to_string(), Value::Int(0));
    }
    row.insert("generated".to_string(), Value::Bool(true));
    Value::Object(row)
}

fn make_table(document: &Value, rows: Vec<Value>) -> Result<Value, crate::LowerError> {
    let module = req(document, "module")?;
    let mut table = BTreeMap::new();
    table.insert(
        "schema_version".to_string(),
        Value::String("1.0".to_string()),
    );
    table.insert(
        "record_kind".to_string(),
        Value::String("span_table".to_string()),
    );
    table.insert(
        "abi_profile_version".to_string(),
        Value::String(ABI_PROFILE_VERSION.to_string()),
    );
    table.insert(
        "tir_schema_version".to_string(),
        Value::String(TIR_SCHEMA_VERSION.to_string()),
    );
    table.insert(
        "source_revision".to_string(),
        Value::String(req_str(document, "source_revision")?.to_string()),
    );
    table.insert(
        "module_id".to_string(),
        Value::String(req_str(module, "module_id")?.to_string()),
    );
    table.insert("rows".to_string(), Value::Array(rows));
    Ok(Value::Object(table))
}

fn default_table(document: &Value) -> Result<Value, crate::LowerError> {
    let nodes = document_nodes(document)?;
    let rows = nodes
        .iter()
        .enumerate()
        .map(|(ordinal, (node_id, node_kind))| make_row(ordinal, node_id, node_kind))
        .collect();
    make_table(document, rows)
}

fn validate_external_table(document: &Value, table: &Value) -> Result<(), crate::LowerError> {
    let module = req(document, "module")?;
    let doc_module_id = req_str(module, "module_id")?;
    let doc_source_revision = req_str(document, "source_revision")?;
    if table.as_object().is_none() {
        return Err(input_error("span_table must be an object"));
    }
    check_exact_keys(
        table,
        &[
            "schema_version",
            "record_kind",
            "abi_profile_version",
            "tir_schema_version",
            "source_revision",
            "module_id",
            "rows",
        ],
    )?;
    if req_str(table, "schema_version")? != "1.0" {
        return Err(input_error("span_table schema_version must be 1.0"));
    }
    if req_str(table, "record_kind")? != "span_table" {
        return Err(input_error("span_table record_kind must be span_table"));
    }
    if req_str(table, "abi_profile_version")? != ABI_PROFILE_VERSION {
        return Err(input_error("span_table abi_profile_version mismatch"));
    }
    if req_str(table, "tir_schema_version")? != TIR_SCHEMA_VERSION {
        return Err(input_error("span_table tir_schema_version mismatch"));
    }
    if req_str(table, "module_id")? != doc_module_id {
        return Err(input_error("span_table module_id does not match document"));
    }
    if req_str(table, "source_revision")? != doc_source_revision {
        return Err(input_error(
            "span_table source_revision does not match document",
        ));
    }
    let nodes = document_nodes(document)?;
    let mut expected_ids: BTreeSet<String> = BTreeSet::new();
    let mut expected_kinds: BTreeMap<String, &'static str> = BTreeMap::new();
    for (id, kind) in nodes {
        expected_ids.insert(id.clone());
        expected_kinds.insert(id, kind);
    }
    let rows = req_array(table, "rows")?;
    let mut seen_ids: BTreeSet<String> = BTreeSet::new();
    for (index, row) in rows.iter().enumerate() {
        if row.as_object().is_none() {
            return Err(input_error("span_table row must be an object"));
        }
        check_exact_keys(
            row,
            &[
                "ordinal",
                "tir_node_id",
                "node_kind",
                "source_file",
                "byte_start",
                "byte_end",
                "line_start",
                "col_start",
                "line_end",
                "col_end",
                "generated",
            ],
        )?;
        let ordinal = req_int(row, "ordinal")?;
        if ordinal != index as i64 {
            return Err(input_error(
                "span_table rows ordinals must be ascending contiguous from 0",
            ));
        }
        let node_id = req_str(row, "tir_node_id")?;
        if !seen_ids.insert(node_id.to_string()) {
            return Err(input_error(format!(
                "span_table duplicate tir_node_id {}",
                node_id
            )));
        }
        if !expected_ids.contains(node_id) {
            return Err(input_error(format!(
                "span_table tir_node_id {} is not a node of the document",
                node_id
            )));
        }
        let node_kind = req_str(row, "node_kind")?;
        if !matches!(
            node_kind,
            "function" | "block" | "instruction" | "terminator"
        ) {
            return Err(input_error(format!(
                "span_table node_kind {} is not in the closed set",
                node_kind
            )));
        }
        if expected_kinds.get(node_id).copied() != Some(node_kind) {
            return Err(input_error(format!(
                "span_table node_kind does not match node {}",
                node_id
            )));
        }
        let source_file = req_str(row, "source_file")?;
        let byte_start = req_int(row, "byte_start")?;
        let byte_end = req_int(row, "byte_end")?;
        let line_start = req_int(row, "line_start")?;
        let col_start = req_int(row, "col_start")?;
        let line_end = req_int(row, "line_end")?;
        let col_end = req_int(row, "col_end")?;
        let generated = req(row, "generated")?
            .as_bool()
            .ok_or_else(|| input_error("span_table row generated must be boolean"))?;
        if generated {
            if !source_file.is_empty()
                || byte_start != 0
                || byte_end != 0
                || line_start != 0
                || col_start != 0
                || line_end != 0
                || col_end != 0
            {
                return Err(input_error(format!(
                    "span_table generated row {} has non-zero source coordinates",
                    node_id
                )));
            }
        } else {
            validate_source_file(source_file)?;
            if byte_start < 0 || byte_end <= byte_start {
                return Err(input_error(format!(
                    "span_table row {} byte range is invalid",
                    node_id
                )));
            }
            if line_start <= 0 || col_start <= 0 || line_end <= 0 || col_end <= 0 {
                return Err(input_error(format!(
                    "span_table row {} line/col coordinates must be positive",
                    node_id
                )));
            }
        }
    }
    if seen_ids != expected_ids {
        return Err(input_error(
            "span_table rows do not match the document node set exactly",
        ));
    }
    Ok(())
}

fn validate_source_file(path: &str) -> Result<(), crate::LowerError> {
    if path.is_empty() {
        return Err(input_error("span_table source_file must be non-empty"));
    }
    if !path.bytes().all(|byte| byte >= 0x20 && byte <= 0x7E) {
        return Err(input_error(
            "span_table source_file must be printable ASCII",
        ));
    }
    if path.starts_with('/') {
        return Err(input_error("span_table source_file must not be absolute"));
    }
    for segment in path.split('/') {
        if segment.is_empty() || segment == ".." {
            return Err(input_error(
                "span_table source_file must be a relative path without .. segments",
            ));
        }
    }
    Ok(())
}

fn check_exact_keys(value: &Value, keys: &[&str]) -> Result<(), crate::LowerError> {
    let object = value
        .as_object()
        .ok_or_else(|| input_error("expected object"))?;
    if object.len() != keys.len() || keys.iter().any(|key| !object.contains_key(*key)) {
        return Err(input_error("span_table record has an invalid key set"));
    }
    Ok(())
}

fn req_int(value: &Value, key: &str) -> Result<i64, crate::LowerError> {
    req(value, key)?
        .as_i64()
        .ok_or_else(|| input_error(format!("span_table field {} must be an integer", key)))
}

pub(crate) fn build_span_table(
    document: &Value,
    options: &crate::Options,
) -> Result<(String, String), crate::LowerError> {
    let table = match &options.span_table {
        Some(external) => {
            validate_external_table(document, external)?;
            external.clone()
        }
        None => default_table(document)?,
    };
    let canonical = themis_tir::canonical_json(&table)
        .map_err(|error| input_error(format!("span table canonicalization failed: {}", error)))?;
    let text = String::from_utf8(canonical.clone())
        .map_err(|_| input_error("span table canonical JSON is not UTF-8"))?;
    let digest = themis_tir::sha256_hex(&canonical);
    Ok((text, digest))
}
