//! ECMA-426 source map projection of one `themis.span_table.v1` record and the
//! single-table trace checker (ABI section 5.3 and 5.4).
//!
//! The map is a pure projection of the span-table rows: no second span source.
//! Generated coordinates are read from the `.loc` directives clang writes into
//! the `<module>.s` assembly listing for the DILocation metadata emitted by
//! `debug.rs`. A row whose location was folded away by the assembler falls
//! back to the previous emitted line with a new synthetic column so the map
//! stays a total projection of every non-generated row.

use std::collections::BTreeMap;
use std::path::Path;

use themis_tir::{canonical_json, parse_json_strict, sha256_hex, Value};

use crate::debug::{file_index, file_table, span_rows, SpanRow};
use crate::{req, req_array, LowerError};

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn input(message: impl Into<String>) -> LowerError {
    LowerError::new("LLVM-E-INPUT", message)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    pub generated_line: u32,
    pub generated_column: u32,
    pub source: u32,
    pub original_line: u32,
    pub original_column: u32,
    pub name: Option<u32>,
}

fn vlq_encode(value: i64, out: &mut String) {
    let mut vlq: u64 = if value < 0 {
        ((-value) as u64) << 1 | 1
    } else {
        (value as u64) << 1
    };
    loop {
        let mut digit = (vlq & 0x1F) as usize;
        vlq >>= 5;
        if vlq != 0 {
            digit |= 0x20;
        }
        out.push(B64[digit] as char);
        if vlq == 0 {
            break;
        }
    }
}

fn vlq_decode_segment(text: &str, index: &mut usize) -> Result<i64, String> {
    let mut result: u64 = 0;
    let mut shift = 0u32;
    loop {
        if *index >= text.len() {
            return Err("truncated VLQ".to_string());
        }
        let byte = text.as_bytes()[*index];
        *index += 1;
        let digit = B64
            .iter()
            .position(|b| *b == byte)
            .ok_or_else(|| format!("invalid base64 digit at byte {}", *index - 1))?
            as u64;
        result |= (digit & 0x1F) << shift;
        if digit & 0x20 == 0 {
            break;
        }
        shift += 5;
        if shift > 60 {
            return Err("VLQ overflow".to_string());
        }
    }
    let negative = result & 1 == 1;
    let magnitude = (result >> 1) as i64;
    Ok(if negative { -magnitude } else { magnitude })
}

pub fn encode_mappings(segments: &[Segment]) -> String {
    let mut out = String::new();
    let mut prev_line = 1u32;
    let mut prev_col = 0i64;
    let mut prev_source = 0i64;
    let mut prev_orig_line = 0i64;
    let mut prev_orig_col = 0i64;
    let mut prev_name = 0i64;
    let mut first_in_line = true;
    for segment in segments {
        while prev_line < segment.generated_line {
            out.push(';');
            prev_line += 1;
            prev_col = 0;
            first_in_line = true;
        }
        if !first_in_line {
            out.push(',');
        }
        first_in_line = false;
        vlq_encode(segment.generated_column as i64 - prev_col, &mut out);
        prev_col = segment.generated_column as i64;
        vlq_encode(segment.source as i64 - prev_source, &mut out);
        prev_source = segment.source as i64;
        vlq_encode(segment.original_line as i64 - prev_orig_line, &mut out);
        prev_orig_line = segment.original_line as i64;
        vlq_encode(segment.original_column as i64 - prev_orig_col, &mut out);
        prev_orig_col = segment.original_column as i64;
        if let Some(name) = segment.name {
            vlq_encode(name as i64 - prev_name, &mut out);
            prev_name = name as i64;
        }
    }
    out
}

pub fn decode_mappings(mappings: &str) -> Result<Vec<Segment>, String> {
    let mut segments = Vec::new();
    let mut source = 0i64;
    let mut orig_line = 0i64;
    let mut orig_col = 0i64;
    let mut name_state = 0i64;
    for (line_index, line) in mappings.split(';').enumerate() {
        let mut col = 0i64;
        if line.is_empty() {
            continue;
        }
        for part in line.split(',') {
            let mut cursor = 0usize;
            let generated_col = vlq_decode_segment(part, &mut cursor)?;
            col += generated_col;
            if cursor >= part.len() {
                return Err("segment without source fields".to_string());
            }
            source += vlq_decode_segment(part, &mut cursor)?;
            if cursor >= part.len() {
                return Err("segment without original line".to_string());
            }
            orig_line += vlq_decode_segment(part, &mut cursor)?;
            if cursor >= part.len() {
                return Err("segment without original column".to_string());
            }
            orig_col += vlq_decode_segment(part, &mut cursor)?;
            let name = if cursor < part.len() {
                name_state += vlq_decode_segment(part, &mut cursor)?;
                if cursor != part.len() {
                    return Err("trailing bytes in VLQ segment".to_string());
                }
                Some(name_state as u32)
            } else {
                None
            };
            segments.push(Segment {
                generated_line: (line_index + 1) as u32,
                generated_column: col as u32,
                source: source as u32,
                original_line: orig_line as u32,
                original_column: orig_col as u32,
                name,
            });
        }
    }
    Ok(segments)
}

fn json_escape(text: &str) -> String {
    let mut out = String::new();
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
    out
}

/// Parse the `.loc <file> <line> <col>` directives of an assembly listing.
/// Returns (file index, line, column) -> assembly line numbers (1-based).
pub fn assembly_locations(assembly: &str) -> BTreeMap<(u32, u32, u32), Vec<u32>> {
    let mut out: BTreeMap<(u32, u32, u32), Vec<u32>> = BTreeMap::new();
    for (index, raw) in assembly.lines().enumerate() {
        let line = raw.trim_start();
        let Some(rest) = line.strip_prefix(".loc") else {
            continue;
        };
        let mut fields = rest.split_whitespace();
        let (Some(file), Some(line_no), Some(col)) = (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        let (Ok(file), Ok(line_no), Ok(col)) = (
            file.parse::<u32>(),
            line_no.parse::<u32>(),
            col.parse::<u32>(),
        ) else {
            continue;
        };
        out.entry((file, line_no, col))
            .or_default()
            .push((index + 1) as u32);
    }
    out
}

pub fn source_names(document: &Value, rows: &[SpanRow]) -> Result<Vec<String>, LowerError> {
    let module = req(document, "module")?;
    let mut names: Vec<String> = Vec::new();
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for function in req_array(module, "functions")? {
        if let Some(name) = function.get("display_name").and_then(Value::as_str) {
            if seen.insert(name.to_string()) {
                names.push(name.to_string());
            }
        }
    }
    for row in rows {
        if row.generated || row.node_kind != "instruction" {
            continue;
        }
        if let Some(name) = row_name(document, &row.node_id) {
            if seen.insert(name.clone()) {
                names.push(name);
            }
        }
    }
    Ok(names)
}

fn row_name(document: &Value, node_id: &str) -> Option<String> {
    // node id: f<fn>.b<b>.v<k>
    let module = document.get("module")?;
    let mut parts = node_id.split('.');
    let fn_id = parts.next()?;
    let block_id = parts.next()?;
    let instr_id = parts.next()?;
    let functions = module.get("functions")?.as_array()?;
    for function in functions {
        if function.get("id").and_then(Value::as_str) != Some(fn_id) {
            continue;
        }
        let regions = function.get("regions")?.as_array()?;
        for region in regions {
            for block in region.get("blocks")?.as_array()? {
                if block.get("id").and_then(Value::as_str) != Some(block_id) {
                    continue;
                }
                for instr in block.get("instructions")?.as_array()? {
                    if instr.get("id").and_then(Value::as_str) == Some(instr_id) {
                        return instr
                            .get("name")
                            .and_then(Value::as_str)
                            .map(|s| s.to_string());
                    }
                }
            }
        }
    }
    None
}

fn display_name_of(document: &Value, fn_id: &str) -> Option<String> {
    let module = document.get("module")?;
    for function in module.get("functions")?.as_array()? {
        if function.get("id").and_then(Value::as_str) == Some(fn_id) {
            return function
                .get("display_name")
                .and_then(Value::as_str)
                .map(|s| s.to_string());
        }
    }
    None
}

/// Build the ECMA-426 version 3 source map JSON (compact, keys in table order)
/// and the decoded segment list used by the trace checker.
pub fn build_source_map(
    document: &Value,
    table: &Value,
    assembly: &str,
    assembly_file: &str,
) -> Result<(String, Vec<Segment>), LowerError> {
    let rows = span_rows(table)?;
    let files = file_table(&rows);
    // An all-generated span table (no source spans) yields an empty map:
    // sources [] and mappings "" with zero segments; generated rows resolve in
    // neither projection.
    let names = source_names(document, &rows)?;
    let names_index: BTreeMap<String, u32> = names
        .iter()
        .enumerate()
        .map(|(i, name)| (name.clone(), i as u32))
        .collect();
    let locs = assembly_locations(assembly);

    let mut segments: Vec<Segment> = Vec::new();
    let mut consumed: BTreeMap<(u32, u32, u32), usize> = BTreeMap::new();
    let mut previous_line = 1u32;
    let mut per_line: BTreeMap<u32, u32> = BTreeMap::new();
    for row in &rows {
        if row.generated {
            continue;
        }
        let source = file_index(&files, &row.source_file)
            .ok_or_else(|| input("span row source file missing from file table"))?
            as u32;
        let key = (source, row.line_start as u32, row.col_start as u32);
        let occurrence = consumed.entry(key).or_insert(0);
        let found = locs
            .get(&key)
            .and_then(|list| list.get(*occurrence).copied());
        if found.is_some() {
            *occurrence += 1;
        }
        let generated_line = match found {
            Some(line) if line >= previous_line => line,
            _ => previous_line,
        };
        previous_line = generated_line;
        let column = per_line.entry(generated_line).or_insert(0);
        let generated_column = *column;
        *column += 1;

        let name = if row.node_kind == "instruction" {
            let fn_id = row.node_id.split('.').next().unwrap_or("");
            display_name_of(document, fn_id).and_then(|name| names_index.get(&name).copied())
        } else {
            None
        };
        segments.push(Segment {
            generated_line,
            generated_column,
            source,
            original_line: row.line_start as u32,
            original_column: (row.col_start - 1) as u32,
            name,
        });
    }

    let mappings = encode_mappings(&segments);
    let mut sources = Vec::new();
    for file in &files.files {
        sources.push(format!("\"{}\"", json_escape(file)));
    }
    let mut names_json = Vec::new();
    for name in &names {
        names_json.push(format!("\"{}\"", json_escape(name)));
    }
    let map = format!(
        "{{\"version\":3,\"file\":\"{}\",\"sources\":[{}],\"names\":[{}],\"mappings\":\"{}\"}}",
        json_escape(assembly_file),
        sources.join(","),
        names_json.join(","),
        mappings
    );
    Ok((map, segments))
}

#[derive(Debug)]
pub struct TraceEntry {
    pub ordinal: i64,
    pub tir_node_id: String,
    pub source_file: String,
    pub line_start: i64,
    pub col_start: i64,
    pub byte_start: i64,
    pub byte_end: i64,
}

fn parse_json(text: &str, what: &str) -> Result<Value, String> {
    parse_json_strict(text.as_bytes()).map_err(|error| format!("{}: {}", what, error))
}

fn line_col_of_byte(bytes: &[u8], offset: usize) -> (i64, i64) {
    let mut line = 1i64;
    let mut line_start = 0usize;
    for (index, byte) in bytes.iter().take(offset).enumerate() {
        if *byte == b'\n' {
            line += 1;
            line_start = index + 1;
        }
    }
    (line, (offset - line_start + 1) as i64)
}

/// Trace check of ABI section 5.4: source map -> span table -> TIR node ->
/// source file. When `provenance_text` is given, the provenance binding
/// `inputs.span_table_sha256` is also checked (a dropped or mutated hash fails).
pub fn verify_trace(
    span_table_text: &str,
    map_text: &str,
    provenance_text: Option<&str>,
    source_root: &Path,
) -> Result<Vec<TraceEntry>, String> {
    let table = parse_json(span_table_text, "span_table")?;
    let rows = span_rows(&table).map_err(|e| e.to_string())?;

    if let Some(provenance_text) = provenance_text {
        let provenance = parse_json(provenance_text, "provenance")?;
        if provenance.get("record_kind").and_then(Value::as_str) != Some("build_provenance") {
            return Err("provenance: record_kind is not build_provenance".to_string());
        }
        let inputs = provenance
            .get("inputs")
            .ok_or_else(|| "provenance: missing inputs".to_string())?;
        let recorded = inputs
            .get("span_table_sha256")
            .and_then(Value::as_str)
            .ok_or_else(|| "provenance: missing inputs.span_table_sha256".to_string())?;
        let canonical = canonical_json(&table).map_err(|e| format!("span_table: {}", e))?;
        let actual = sha256_hex(&canonical);
        if actual != recorded {
            return Err(format!(
                "provenance: span_table_sha256 mismatch (recorded {} actual {})",
                recorded, actual
            ));
        }
    }

    let map = parse_json(map_text, "source_map")?;
    let object = map
        .as_object()
        .ok_or_else(|| "source_map: not an object".to_string())?;
    for forbidden in ["sourceRoot", "sourcesContent"] {
        if object.contains_key(forbidden) {
            return Err(format!("source_map: forbidden field {}", forbidden));
        }
    }
    if map.get("version").and_then(Value::as_i64) != Some(3) {
        return Err("source_map: version must be 3".to_string());
    }
    if map
        .get("file")
        .and_then(Value::as_str)
        .unwrap_or("")
        .is_empty()
    {
        return Err("source_map: file is missing".to_string());
    }
    let files = file_table(&rows);
    let sources: Vec<String> = map
        .get("sources")
        .and_then(Value::as_array)
        .ok_or_else(|| "source_map: sources missing".to_string())?
        .iter()
        .map(|v| v.as_str().map(|s| s.to_string()))
        .collect::<Option<Vec<String>>>()
        .ok_or_else(|| "source_map: sources entries must be strings".to_string())?;
    if sources != files.files {
        return Err(format!(
            "source_map: sources order differs from DWARF file table ({:?} vs {:?})",
            sources, files.files
        ));
    }
    let mappings = map
        .get("mappings")
        .and_then(Value::as_str)
        .ok_or_else(|| "source_map: mappings missing".to_string())?;
    let segments = decode_mappings(mappings)?;

    let located: Vec<&SpanRow> = rows.iter().filter(|row| !row.generated).collect();
    if segments.len() != located.len() {
        return Err(format!(
            "source_map: {} segments for {} non-generated rows",
            segments.len(),
            located.len()
        ));
    }
    let mut entries = Vec::with_capacity(located.len());
    for (row, segment) in located.iter().zip(segments.iter()) {
        let expected_source = file_index(&files, &row.source_file)
            .ok_or_else(|| format!("span_table: row {} file missing in file table", row.ordinal))?
            as u32;
        if segment.source != expected_source
            || segment.original_line != row.line_start as u32
            || segment.original_column != (row.col_start - 1) as u32
        {
            return Err(format!(
                "trace mismatch at ordinal {} ({}): map resolves {}:{}:{} but span table has {}:{}:{}",
                row.ordinal,
                row.node_id,
                sources.get(segment.source as usize).map(|s| s.as_str()).unwrap_or("<out of range>"),
                segment.original_line,
                segment.original_column + 1,
                row.source_file,
                row.line_start,
                row.col_start
            ));
        }
        let path = source_root.join(&row.source_file);
        let bytes = std::fs::read(&path)
            .map_err(|e| format!("trace: cannot read source {}: {}", path.display(), e))?;
        if row.byte_start < 0
            || row.byte_end <= row.byte_start
            || row.byte_end as usize > bytes.len()
        {
            return Err(format!(
                "span_table: row {} byte range {}..{} outside {} (len {})",
                row.ordinal,
                row.byte_start,
                row.byte_end,
                row.source_file,
                bytes.len()
            ));
        }
        let (line, col) = line_col_of_byte(&bytes, row.byte_start as usize);
        if line != row.line_start || col != row.col_start {
            return Err(format!(
                "span_table: row {} coordinates {}:{} do not match source offset {} ({}:{})",
                row.ordinal, row.line_start, row.col_start, row.byte_start, line, col
            ));
        }
        entries.push(TraceEntry {
            ordinal: row.ordinal,
            tir_node_id: row.node_id.clone(),
            source_file: row.source_file.clone(),
            line_start: row.line_start,
            col_start: row.col_start,
            byte_start: row.byte_start,
            byte_end: row.byte_end,
        });
    }
    Ok(entries)
}
