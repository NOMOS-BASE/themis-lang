// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! LSP 3.17 JSON shapes for completion, definition, references, document
//! symbols, hover and workspace symbols.
//!
//! Every range produced here is a UTF-16 range: byte offsets recorded by the
//! analysis are mapped through `position::range_value`. Diagnostics keep
//! their separate section 6.2 projection in `diagnostics.rs`.

use themis_tir::Value;

use crate::analysis::{DocumentAnalysis, Origin};
use crate::json::{arr, b, i, obj, opt_str, s};
use crate::position::{range_value, ByteRange};
use crate::tokens::{self, name_like};

const MAX_COMPLETION_ITEMS: usize = 512;

/// `SymbolKind` number of the LSP 3.17 specification for a compiler symbol
/// kind string.
pub fn lsp_symbol_kind(kind: &str) -> i64 {
    match kind {
        "module" => 2,         // Module
        "fn" => 12,            // Function
        "record" => 23,        // Struct
        "enum" => 10,          // Enum
        "trait" => 11,         // Interface
        "impl" => 5,           // Class
        "capability" => 19,    // Object
        "grant" => 7,          // Property
        "const" => 14,         // Constant
        "generic_param" => 26, // TypeParameter
        "param" => 13,         // Variable
        "field" => 8,          // Field
        "variant" => 22,       // EnumMember
        "local" => 13,         // Variable
        _ => 13,
    }
}

/// `CompletionItemKind` number for a compiler symbol kind string.
pub fn completion_kind(kind: &str) -> i64 {
    match kind {
        "module" => 9,         // Module
        "fn" => 3,             // Function
        "record" => 22,        // Struct
        "enum" => 13,          // Enum
        "trait" => 8,          // Interface
        "impl" => 7,           // Class
        "capability" => 7,     // Class
        "grant" => 12,         // Value
        "const" => 21,         // Constant
        "generic_param" => 25, // TypeParameter
        "param" => 6,          // Variable
        "field" => 5,          // Field
        "variant" => 20,       // EnumMember
        "local" => 6,          // Variable
        _ => 1,                // Text
    }
}

pub fn location_value(
    uri: &str,
    text: &str,
    lines: &crate::position::LineIndex,
    range: ByteRange,
) -> Value {
    obj(vec![
        ("uri", s(uri)),
        ("range", range_value(text, lines, range)),
    ])
}

pub fn document_symbols(analysis: &DocumentAnalysis) -> Value {
    arr(analysis
        .roots
        .iter()
        .map(|&index| document_symbol(analysis, index))
        .collect())
}

fn document_symbol(analysis: &DocumentAnalysis, index: usize) -> Value {
    let symbol = &analysis.symbols[index];
    let origin = if analysis.origin == Origin::Compiler && symbol.symbol_id.is_some() {
        "compiler"
    } else {
        "tolerant"
    };
    let children: Vec<Value> = symbol
        .children
        .iter()
        .map(|&child| document_symbol(analysis, child))
        .collect();
    obj(vec![
        ("name", s(&symbol.name)),
        ("detail", s(&symbol.detail)),
        ("kind", i(lsp_symbol_kind(&symbol.kind))),
        (
            "range",
            range_value(&analysis.text, &analysis.lines, symbol.full_range),
        ),
        (
            "selectionRange",
            range_value(&analysis.text, &analysis.lines, symbol.name_range),
        ),
        (
            "data",
            obj(vec![
                ("symbolId", opt_str(symbol.symbol_id.as_deref())),
                ("compilerKind", s(&symbol.kind)),
                ("origin", s(origin)),
            ]),
        ),
        ("children", arr(children)),
    ])
}

fn position_offset(analysis: &DocumentAnalysis, line: u64, character: u64) -> usize {
    analysis
        .lines
        .position_to_offset(&analysis.text, line, character)
}

fn identifier_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn starts_with_case_insensitive(label: &str, prefix: &str) -> bool {
    if prefix.is_empty() {
        return true;
    }
    label
        .to_ascii_lowercase()
        .starts_with(&prefix.to_ascii_lowercase())
}

fn completion_item(label: &str, kind: i64, detail: &str, sort_prefix: u8) -> Value {
    obj(vec![
        ("label", s(label)),
        ("kind", i(kind)),
        ("detail", s(detail)),
        ("sortText", s(&format!("{}{}", sort_prefix, label))),
        ("filterText", s(label)),
        ("insertText", s(label)),
    ])
}

/// `textDocument/completion`: a `CompletionList` with `isIncomplete: false`.
///
/// After a `.` (member context) only the fields/variants of the resolved base
/// type are returned; when the base cannot be resolved the list is empty.
/// Otherwise candidates are locals/parameters/generic parameters/pattern
/// bindings, module-level declarations and enum variants, builtins, and
/// keywords, filtered by the identifier prefix immediately before the cursor.
pub fn completion(analysis: &DocumentAnalysis, line: u64, character: u64) -> Value {
    let offset = position_offset(analysis, line, character);
    let text = &analysis.text;
    let bytes = text.as_bytes();
    let capped_offset = offset.min(text.len());
    let mut prefix_start = capped_offset;
    while prefix_start > 0 && identifier_byte(bytes[prefix_start - 1]) {
        prefix_start -= 1;
    }
    let prefix = &text[prefix_start..capped_offset];
    let mut before = prefix_start;
    while before > 0 && bytes[before - 1].is_ascii_whitespace() {
        before -= 1;
    }
    if before > 0 && bytes[before - 1] == b'.' {
        let base_end = before - 1;
        let members = match analysis.member_base_target(base_end) {
            Some(target) => analysis.declared_members(target),
            None => Vec::new(),
        };
        let mut items: Vec<Value> = members
            .into_iter()
            .filter(|(name, _)| starts_with_case_insensitive(name, prefix))
            .take(MAX_COMPLETION_ITEMS)
            .map(|(name, detail)| completion_item(&name, 5, &detail, 0))
            .collect();
        items.sort_by(|left, right| {
            let label = |item: &Value| {
                item.get("label")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string()
            };
            label(left).cmp(&label(right))
        });
        return obj(vec![("isIncomplete", b(false)), ("items", arr(items))]);
    }
    let mut candidates = analysis.completion_candidates(offset);
    candidates.sort_by(|left, right| (left.0, &left.1).cmp(&(right.0, &right.1)));
    let items: Vec<Value> = candidates
        .into_iter()
        .filter(|(_, label, _, _)| starts_with_case_insensitive(label, prefix))
        .take(MAX_COMPLETION_ITEMS)
        .map(|(priority, label, kind, detail)| completion_item(&label, kind, &detail, priority))
        .collect();
    obj(vec![("isIncomplete", b(false)), ("items", arr(items))])
}

fn hover_result(detail: &str, meta: &str, range: Value) -> Value {
    let markdown = format!("```themis\n{detail}\n```\n\n{meta}");
    obj(vec![
        (
            "contents",
            obj(vec![("kind", s("markdown")), ("value", s(&markdown))]),
        ),
        ("range", range),
    ])
}

/// `textDocument/hover`: markdown code fence with the declaration detail or
/// builtin signature, followed by a `kind: <kind>` line (plus
/// `symbol: <compiler symbol id>` when the document parsed cleanly), and the
/// identifier's UTF-16 range. Returns `null` when the cursor is not on an
/// identifier with a declaration or builtin.
pub fn hover(analysis: &DocumentAnalysis, line: u64, character: u64) -> Value {
    let offset = position_offset(analysis, line, character);
    let Some(token_index) = analysis.token_index_at(offset) else {
        return Value::Null;
    };
    let token = &analysis.tokens[token_index];
    let range = range_value(&analysis.text, &analysis.lines, (token.start, token.end));
    if let Some(target) = analysis.resolve_token(token_index) {
        let detail = analysis
            .target_detail(target)
            .unwrap_or_else(|| token.text.clone());
        let kind = analysis.target_kind(target);
        let meta = match analysis.target_symbol_id(target) {
            Some(id) => format!("kind: {kind}; symbol: {id}"),
            None => format!("kind: {kind}"),
        };
        return hover_result(&detail, &meta, range);
    }
    if let Some(signature) = tokens::is_builtin(&token.text) {
        return hover_result(signature, "kind: builtin", range);
    }
    Value::Null
}

/// `textDocument/definition`: a single `Location` for the declaration of the
/// identifier under the cursor (UTF-16 range), or `null`.
pub fn definition(analysis: &DocumentAnalysis, line: u64, character: u64) -> Value {
    let offset = position_offset(analysis, line, character);
    let Some(token_index) = analysis.token_index_at(offset) else {
        return Value::Null;
    };
    let Some(target) = analysis.resolve_token(token_index) else {
        return Value::Null;
    };
    let Some(range) = analysis.target_name_range(target) else {
        return Value::Null;
    };
    location_value(&analysis.uri, &analysis.text, &analysis.lines, range)
}

/// `textDocument/references`: `Location[]` of every name token resolved to the
/// target under the cursor, sorted by byte offset. `null` when the cursor is
/// not on an identifier; `[]` when the identifier has no declaration (for a
/// builtin, every name token with the builtin's name is returned).
pub fn references(
    analysis: &DocumentAnalysis,
    line: u64,
    character: u64,
    include_declaration: bool,
) -> Value {
    let offset = position_offset(analysis, line, character);
    let Some(token_index) = analysis.token_index_at(offset) else {
        return Value::Null;
    };
    let token = &analysis.tokens[token_index];
    let ranges: Vec<ByteRange> = match analysis.resolve_token(token_index) {
        Some(target) => analysis.occurrences(target, include_declaration),
        None => {
            if tokens::is_builtin(&token.text).is_some() {
                let mut found: Vec<ByteRange> = analysis
                    .tokens
                    .iter()
                    .filter(|candidate| name_like(candidate) && candidate.text == token.text)
                    .map(|candidate| (candidate.start, candidate.end))
                    .collect();
                found.sort_unstable();
                found.dedup();
                found
            } else {
                Vec::new()
            }
        }
    };
    arr(ranges
        .into_iter()
        .map(|range| location_value(&analysis.uri, &analysis.text, &analysis.lines, range))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbol_kind_numbers() {
        assert_eq!(lsp_symbol_kind("module"), 2);
        assert_eq!(lsp_symbol_kind("fn"), 12);
        assert_eq!(lsp_symbol_kind("record"), 23);
        assert_eq!(lsp_symbol_kind("variant"), 22);
        assert_eq!(completion_kind("fn"), 3);
        assert_eq!(completion_kind("field"), 5);
        assert_eq!(completion_kind("unknown"), 1);
    }
}
