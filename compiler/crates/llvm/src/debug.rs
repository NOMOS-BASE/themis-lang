#![allow(dead_code)]

//! DWARF 5 projection of one `themis.span_table.v1` record.
//!
//! The projection reads spans ONLY from the span-table rows (never from ANS
//! source or TIR directly). It emits LLVM debug metadata (`DICompileUnit`,
//! `DIFile`, `DISubprogram`, `DILocation`, `DIBasicType`) that clang turns
//! into DWARF 5 when compiled with `-g -gdwarf-5`.
//!
//! Deliberate omissions (see THEMIS-ABI-001 section 9.3 limitation 4 and the
//! C2 card): record and sum-type DIEs (DW_TAG_structure_type /
//! DW_TAG_variant_part) and local-variable location lists are not emitted;
//! only functions, base types, files and line locations are projected.
//! Block rows carry no machine instruction of their own: in a source-derived
//! span table blocks are marked `generated: true` so they never ask for a
//! line row.

use std::collections::{BTreeMap, BTreeSet};

use themis_tir::Value;

use crate::{req, req_array, req_str, LowerError, ABI_PROFILE_VERSION, TIR_SCHEMA_VERSION};

pub const DW_LANG_THEMIS: u32 = 0x8000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpanRow {
    pub ordinal: i64,
    pub node_id: String,
    pub node_kind: String,
    pub source_file: String,
    pub byte_start: i64,
    pub byte_end: i64,
    pub line_start: i64,
    pub col_start: i64,
    pub line_end: i64,
    pub col_end: i64,
    pub generated: bool,
}

fn input(message: impl Into<String>) -> LowerError {
    LowerError::new("LLVM-E-INPUT", message)
}

pub fn span_rows(table: &Value) -> Result<Vec<SpanRow>, LowerError> {
    let rows = req_array(table, "rows")?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let generated = req(row, "generated")?
            .as_bool()
            .ok_or_else(|| input("span_table row generated must be boolean"))?;
        out.push(SpanRow {
            ordinal: req(row, "ordinal")?
                .as_i64()
                .ok_or_else(|| input("span_table ordinal not integer"))?,
            node_id: req_str(row, "tir_node_id")?.to_string(),
            node_kind: req_str(row, "node_kind")?.to_string(),
            source_file: req_str(row, "source_file")?.to_string(),
            byte_start: req(row, "byte_start")?
                .as_i64()
                .ok_or_else(|| input("span_table byte_start not integer"))?,
            byte_end: req(row, "byte_end")?
                .as_i64()
                .ok_or_else(|| input("span_table byte_end not integer"))?,
            line_start: req(row, "line_start")?
                .as_i64()
                .ok_or_else(|| input("span_table line_start not integer"))?,
            col_start: req(row, "col_start")?
                .as_i64()
                .ok_or_else(|| input("span_table col_start not integer"))?,
            line_end: req(row, "line_end")?
                .as_i64()
                .ok_or_else(|| input("span_table line_end not integer"))?,
            col_end: req(row, "col_end")?
                .as_i64()
                .ok_or_else(|| input("span_table col_end not integer"))?,
            generated,
        });
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FileTable {
    pub primary: Option<String>,
    pub files: Vec<String>,
}

/// DWARF file-table order (ABI section 5.2): index 0 is the source_file of the
/// first `function` row; the remaining distinct non-empty source_file values
/// follow in strict lexicographic byte order.
pub fn file_table(rows: &[SpanRow]) -> FileTable {
    let primary = rows
        .iter()
        .find(|row| row.node_kind == "function" && !row.generated && !row.source_file.is_empty())
        .map(|row| row.source_file.clone());
    let Some(primary_file) = primary.clone() else {
        return FileTable::default();
    };
    let mut others: BTreeSet<String> = BTreeSet::new();
    for row in rows {
        if row.generated || row.source_file.is_empty() || row.source_file == primary_file {
            continue;
        }
        others.insert(row.source_file.clone());
    }
    let mut files = vec![primary_file];
    files.extend(others);
    FileTable { primary, files }
}

pub fn file_index(table: &FileTable, source_file: &str) -> Option<usize> {
    table.files.iter().position(|file| file == source_file)
}

pub struct DebugInfo {
    pub locations: BTreeMap<String, u32>,
    pub subprograms: BTreeMap<String, u32>,
    metadata: Vec<(u32, String)>,
    root_lines: Vec<String>,
}

fn fn_id_of(node_id: &str) -> &str {
    node_id.split('.').next().unwrap_or(node_id)
}

impl DebugInfo {
    /// Build the debug projection. Returns `None` when no row carries a source
    /// location (nothing to project; no debug metadata is emitted).
    pub fn build(
        document: &Value,
        table: &Value,
        span_table_sha256: &str,
        driver_version: &str,
        clang_version: &str,
    ) -> Result<Option<DebugInfo>, LowerError> {
        let rows = span_rows(table)?;
        let files = file_table(&rows);
        let Some(primary) = files.primary.clone() else {
            return Ok(None);
        };
        let module = req(document, "module")?;
        let functions = req_array(module, "functions")?;
        let symbols = crate::metadata::function_symbols(module)?;

        let mut next = 3u32;
        let mut alloc = |text: String| {
            let id = next;
            next += 1;
            (id, text)
        };
        let mut metadata: Vec<(u32, String)> = Vec::new();

        // Files: index 0 primary, then sorted remaining.
        let mut file_ids: BTreeMap<String, u32> = BTreeMap::new();
        for file in &files.files {
            let (id, line) = alloc(format!(
                "!DIFile(filename: \"{}\", directory: \"\")",
                escape_metadata(file)
            ));
            metadata.push((id, line));
            file_ids.insert(file.clone(), id);
        }
        let primary_id = *file_ids
            .get(&primary)
            .ok_or_else(|| input("primary source file missing from file table"))?;

        // Base types required by ABI section 5.2; retained through the
        // compile unit's retainedTypes list so LLVM always emits them.
        let mut base_ids: Vec<u32> = Vec::new();
        for (name, size_bits, encoding) in [
            ("i64", 64i64, "DW_ATE_signed"),
            ("bool", 8, "DW_ATE_boolean"),
            ("f64", 64, "DW_ATE_float"),
        ] {
            let (id, text) = alloc(format!(
                "!DIBasicType(name: \"{}\", size: {}, encoding: {})",
                name, size_bits, encoding
            ));
            metadata.push((id, text));
            base_ids.push(id);
        }
        let retained_list: String = base_ids
            .iter()
            .map(|id| format!("!{}", id))
            .collect::<Vec<_>>()
            .join(", ");
        let (retained_id, retained_line) = alloc(format!("!{{{}}}", retained_list));
        metadata.push((retained_id, retained_line));

        let producer = format!(
            "themis-llvm {}; Themis TIR {}; Themis ABI {}; clang {}; span_table_sha256={}",
            driver_version,
            TIR_SCHEMA_VERSION,
            ABI_PROFILE_VERSION,
            clang_version,
            span_table_sha256
        );
        let (cu_id, cu_line) = alloc(format!(
            "distinct !DICompileUnit(language: {}, file: !{}, producer: \"{}\", isOptimized: false, runtimeVersion: 0, emissionKind: FullDebug, retainedTypes: !{})",
            DW_LANG_THEMIS,
            primary_id,
            escape_metadata(&producer),
            retained_id
        ));
        metadata.push((cu_id, cu_line));

        let (list_id, list_line) = alloc("!{null}".to_string());
        metadata.push((list_id, list_line));
        let (types_id, types_line) = alloc(format!("!DISubroutineType(types: !{})", list_id));
        metadata.push((types_id, types_line));

        // Function rows indexed by tir function node id.
        let mut function_rows: BTreeMap<String, &SpanRow> = BTreeMap::new();
        for row in &rows {
            if row.node_kind == "function" {
                function_rows.insert(row.node_id.clone(), row);
            }
        }

        let mut subprograms: BTreeMap<String, u32> = BTreeMap::new();
        for function in functions {
            let fn_id = req_str(function, "id")?.to_string();
            let symbol_id = req_str(function, "symbol_id")?;
            let linkage = symbols.get(&fn_id).cloned().unwrap_or_default();
            let row = function_rows.get(&fn_id).copied();
            let (file_id, line_no) = match row {
                Some(row) if !row.generated => {
                    let file_id = *file_ids
                        .get(&row.source_file)
                        .ok_or_else(|| input("function row source file missing from file table"))?;
                    (file_id, row.line_start)
                }
                _ => (primary_id, 1),
            };
            let (id, text) = alloc(format!(
                "distinct !DISubprogram(name: \"{}\", linkageName: \"{}\", scope: !{}, file: !{}, line: {}, type: !{}, scopeLine: {}, spFlags: DISPFlagDefinition, unit: !{})",
                escape_metadata(symbol_id),
                escape_metadata(&linkage),
                file_id,
                file_id,
                line_no,
                types_id,
                line_no,
                cu_id
            ));
            metadata.push((id, text));
            subprograms.insert(fn_id, id);
        }

        // Per-row file/line/column metadata: every non-generated row gets its
        // own lexical block file and location so the assembly listing carries
        // the row's source file, line and column.
        let mut locations: BTreeMap<String, u32> = BTreeMap::new();
        for row in &rows {
            if row.generated {
                continue;
            }
            let fn_id = fn_id_of(&row.node_id);
            let Some(scope) = subprograms.get(fn_id).copied() else {
                continue;
            };
            let file_id = *file_ids
                .get(&row.source_file)
                .ok_or_else(|| input("row source file missing from file table"))?;
            let (lex_id, lex_text) = alloc(format!(
                "distinct !DILexicalBlockFile(scope: !{}, file: !{}, discriminator: 0)",
                scope, file_id
            ));
            metadata.push((lex_id, lex_text));
            let (id, text) = alloc(format!(
                "!DILocation(line: {}, column: {}, scope: !{})",
                row.line_start, row.col_start, lex_id
            ));
            metadata.push((id, text));
            locations.insert(row.node_id.clone(), id);
        }

        let mut root_lines = Vec::new();
        let mut flags_next = next;
        let flags_ids: Vec<u32> = (0..2)
            .map(|_| {
                let id = flags_next;
                flags_next += 1;
                id
            })
            .collect();
        root_lines.push(format!("!llvm.dbg.cu = !{{!{}}}", cu_id));
        root_lines.push(format!(
            "!llvm.module.flags = !{{!{}, !{}}}",
            flags_ids[0], flags_ids[1]
        ));
        metadata.push((
            flags_ids[0],
            "!{i32 7, !\"Dwarf Version\", i32 5}".to_string(),
        ));
        metadata.push((
            flags_ids[1],
            "!{i32 2, !\"Debug Info Version\", i32 3}".to_string(),
        ));

        Ok(Some(DebugInfo {
            locations,
            subprograms,
            metadata,
            root_lines,
        }))
    }

    pub fn location(&self, node_id: &str) -> Option<u32> {
        self.locations.get(node_id).copied()
    }

    pub fn subprogram(&self, fn_id: &str) -> Option<u32> {
        self.subprograms.get(fn_id).copied()
    }

    /// Metadata text lines (root flags plus all node definitions).
    pub fn metadata_text(&self) -> String {
        let mut out = String::new();
        for line in &self.root_lines {
            out.push_str(line);
            out.push('\n');
        }
        for (id, text) in &self.metadata {
            out.push_str(&format!("!{} = {}\n", id, text));
        }
        out
    }
}

fn next_placeholder() -> &'static str {
    "__NEXT__"
}

pub fn escape_metadata(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte == b'\\' || byte == b'"' {
            out.push('\\');
            out.push(byte as char);
        } else if byte >= 0x20 && byte <= 0x7E {
            out.push(byte as char);
        } else {
            out.push_str(&format!("\\{:02X}", byte));
        }
    }
    out
}
