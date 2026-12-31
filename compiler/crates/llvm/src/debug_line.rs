//! DWARF 5 `.debug_line` projection generated directly from the span table.
//!
//! clang's `.loc` line table cannot carry the ABI profile header (minimum
//! instruction length 4, one directory entry, full relative file paths) nor
//! one row per span-table row. The build assembles a first probe object with
//! `.loc` replaced by labels to learn instruction addresses, then assembles a
//! final object with this module's `.debug_line` bytes spliced into the
//! listing.

use std::collections::BTreeMap;

use themis_tir::Value;

use crate::debug::{file_table, span_rows, SpanRow};
use crate::LowerError;

fn fail(code: &str, message: impl Into<String>) -> LowerError {
    LowerError::new(code, message)
}

#[derive(Debug, Clone)]
pub struct LocEvent {
    pub label: String,
    pub file: String,
    pub line: u64,
    pub col: u64,
}

#[derive(Debug, Clone)]
pub struct PreparedAssembly {
    pub text: String,
    pub events: Vec<LocEvent>,
    pub rows: Vec<SpanRow>,
    pub files: Vec<String>,
    pub file_offsets: Vec<u32>,
}

#[derive(Debug, Clone)]
pub struct ProbeImage {
    pub text_end: u64,
    pub symbols: BTreeMap<String, u64>,
}

fn is_directive(line: &str, directive: &str) -> bool {
    let Some(rest) = line.strip_prefix(directive) else {
        return false;
    };
    rest.chars()
        .next()
        .map(|c| c.is_whitespace())
        .unwrap_or(false)
}

fn section_arg(line: &str) -> Option<String> {
    let rest = line.strip_prefix(".section")?;
    if !rest
        .chars()
        .next()
        .map(|c| c.is_whitespace())
        .unwrap_or(false)
    {
        return None;
    }
    Some(
        rest.trim_start()
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string(),
    )
}

fn parse_quoted(text: &str) -> Option<String> {
    let mut chars = text.chars();
    if chars.next()? != '"' {
        return None;
    }
    let mut out = String::new();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => return Some(out),
            '\\' => {
                let next = chars.next()?;
                out.push(next);
            }
            other => out.push(other),
        }
    }
    None
}

fn parse_file_directive(line: &str) -> Option<(u32, String)> {
    let rest = line.strip_prefix(".file")?.trim_start();
    let index_token = rest.split_whitespace().next()?;
    let index = index_token.parse::<u32>().ok()?;
    let after_index = rest[index_token.len()..].trim_start();
    let name = parse_quoted(after_index)?;
    Some((index, name))
}

fn parse_loc_directive(line: &str) -> Option<(u32, u64, u64)> {
    let rest = line.strip_prefix(".loc")?.trim_start();
    let mut fields = rest.split_whitespace();
    let file = fields.next()?.parse::<u32>().ok()?;
    let line_no = fields.next()?.parse::<u64>().ok()?;
    let col = fields.next()?.parse::<u64>().ok()?;
    Some((file, line_no, col))
}

fn byte_lines(bytes: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    for chunk in bytes.chunks(16) {
        let text = chunk
            .iter()
            .map(|b| format!("0x{:02x}", b))
            .collect::<Vec<_>>()
            .join(",");
        out.push(format!("\t.byte\t{}", text));
    }
    out
}

/// Rewrite a clang assembly listing for the two-pass debug-line build.
pub fn prepare_assembly(
    assembly: &str,
    span_table: &Value,
    _document: &Value,
) -> Result<PreparedAssembly, LowerError> {
    let mut rows = span_rows(span_table)?;
    rows.sort_by_key(|row| row.ordinal);
    let table = file_table(&rows);

    let mut line_str: Vec<u8> = vec![0];
    let mut file_offsets: Vec<u32> = Vec::with_capacity(table.files.len());
    for file in &table.files {
        file_offsets.push(line_str.len() as u32);
        line_str.extend_from_slice(file.as_bytes());
        line_str.push(0);
    }

    let lines: Vec<&str> = assembly.lines().collect();
    let mut out: Vec<String> = Vec::new();
    let mut file_map: BTreeMap<u32, String> = BTreeMap::new();
    let mut events: Vec<LocEvent> = Vec::new();
    let mut current_section = String::new();
    let mut skip_debug_names = false;
    let mut abbrev_done = false;
    let mut pending_addr_base = false;
    let mut placed_tail = false;
    let mut saw_abbrev = false;
    let mut saw_info = false;

    let mut index = 0usize;
    while index < lines.len() {
        let raw = lines[index];
        let trimmed = raw.trim_start();

        if skip_debug_names {
            if trimmed.starts_with(".subsections_via_symbols") {
                skip_debug_names = false;
            } else if trimmed.starts_with(".section")
                && section_arg(trimmed)
                    .map(|arg| !arg.starts_with("__DWARF,__debug_names"))
                    .unwrap_or(false)
            {
                skip_debug_names = false;
            } else {
                index += 1;
                continue;
            }
        }

        if is_directive(trimmed, ".file") {
            if let Some((file_index, name)) = parse_file_directive(trimmed) {
                file_map.insert(file_index, name);
            }
            index += 1;
            continue;
        }
        if is_directive(trimmed, ".loc") {
            if let Some((file, line_no, col)) = parse_loc_directive(trimmed) {
                let label = format!("th_dbg_loc_{}", events.len());
                let file_name = file_map.get(&file).cloned().unwrap_or_default();
                out.push(format!("{}:", label));
                events.push(LocEvent {
                    label,
                    file: file_name,
                    line: line_no,
                    col,
                });
            }
            index += 1;
            continue;
        }

        if trimmed.starts_with(".section") {
            if let Some(arg) = section_arg(trimmed) {
                if arg.starts_with("__DWARF,__debug_names") {
                    skip_debug_names = true;
                    index += 1;
                    continue;
                }
                if arg.starts_with("__DWARF,__debug_line")
                    && !arg.starts_with("__DWARF,__debug_line_str")
                {
                    out.push("\t.section\t__DWARF,__debug_line_str,regular,debug".to_string());
                    out.extend(byte_lines(&line_str));
                    out.push("\t.section\t__DWARF,__debug_line,regular,debug".to_string());
                    out.push("Lsection_line:".to_string());
                    out.push("Lline_table_start0:".to_string());
                    out.push("; __THEMIS_DEBUG_LINE_BYTES__".to_string());
                    placed_tail = true;
                    break;
                }
                if arg.starts_with("__DWARF,__debug_abbrev") {
                    saw_abbrev = true;
                }
                if arg.starts_with("__DWARF,__debug_info") {
                    saw_info = true;
                }
                current_section = arg;
            }
        }

        if current_section.starts_with("__DWARF,__debug_abbrev")
            && !abbrev_done
            && raw.contains("; EOM(1)")
        {
            out.push("\t.byte\t27                              ; DW_AT_comp_dir".to_string());
            out.push("\t.byte\t8                               ; DW_FORM_string".to_string());
            abbrev_done = true;
        }

        if current_section.starts_with("__DWARF,__debug_info") {
            if pending_addr_base && trimmed.starts_with(".long") {
                out.push(raw.to_string());
                out.push("\t.byte\t0                               ; DW_AT_comp_dir".to_string());
                pending_addr_base = false;
                index += 1;
                continue;
            }
            if raw.contains("; DW_AT_addr_base") {
                pending_addr_base = true;
            }
        }

        out.push(raw.to_string());
        index += 1;
    }

    if !placed_tail && (saw_abbrev || saw_info) {
        out.push("\t.section\t__DWARF,__debug_line_str,regular,debug".to_string());
        out.extend(byte_lines(&line_str));
        out.push("\t.section\t__DWARF,__debug_line,regular,debug".to_string());
        out.push("Lsection_line:".to_string());
        out.push("Lline_table_start0:".to_string());
        out.push("; __THEMIS_DEBUG_LINE_BYTES__".to_string());
        placed_tail = true;
    }
    if placed_tail {
        if !abbrev_done {
            return Err(fail(
                "LLVM-E-ASSEMBLY",
                "assembly listing has no compile-unit abbreviation entry",
            ));
        }
        if pending_addr_base {
            return Err(fail(
                "LLVM-E-ASSEMBLY",
                "assembly listing has no DW_AT_addr_base value",
            ));
        }
    }

    let mut text = out.join("\n");
    text.push('\n');
    Ok(PreparedAssembly {
        text,
        events,
        rows,
        files: table.files,
        file_offsets,
    })
}

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64(bytes: &[u8], offset: usize) -> Option<u64> {
    let slice = bytes.get(offset..offset.checked_add(8)?)?;
    Some(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

/// Parse the little-endian Mach-O 64 probe object for `__text` end and symbols.
pub fn parse_macho_object(bytes: &[u8]) -> Result<ProbeImage, LowerError> {
    let bad = |what: &str| fail("LLVM-E-MACHO", format!("probe object: {}", what));
    let magic = read_u32(bytes, 0).ok_or_else(|| bad("truncated header"))?;
    if magic != 0xfeedfacf {
        return Err(bad("not a 64-bit little-endian Mach-O object"));
    }
    let ncmds = read_u32(bytes, 16).ok_or_else(|| bad("missing ncmds"))?;
    let mut offset = 32usize;
    let mut symtab: Option<(usize, usize, usize, usize)> = None;
    let mut text_end: Option<u64> = None;

    for _ in 0..ncmds {
        let cmd = read_u32(bytes, offset).ok_or_else(|| bad("truncated load command"))?;
        let cmdsize =
            read_u32(bytes, offset + 4).ok_or_else(|| bad("truncated load command"))? as usize;
        if cmdsize < 8 {
            return Err(bad("invalid load command size"));
        }
        match cmd {
            0x2 => {
                let symoff =
                    read_u32(bytes, offset + 8).ok_or_else(|| bad("truncated LC_SYMTAB"))? as usize;
                let nsyms = read_u32(bytes, offset + 12)
                    .ok_or_else(|| bad("truncated LC_SYMTAB"))?
                    as usize;
                let stroff = read_u32(bytes, offset + 16)
                    .ok_or_else(|| bad("truncated LC_SYMTAB"))?
                    as usize;
                let strsize = read_u32(bytes, offset + 20)
                    .ok_or_else(|| bad("truncated LC_SYMTAB"))?
                    as usize;
                symtab = Some((symoff, nsyms, stroff, strsize));
            }
            0x19 => {
                let nsects =
                    read_u32(bytes, offset + 64).ok_or_else(|| bad("truncated LC_SEGMENT_64"))?;
                let mut section_offset = offset + 72;
                for _ in 0..nsects {
                    let name_bytes = bytes
                        .get(section_offset..section_offset + 16)
                        .ok_or_else(|| bad("truncated section header"))?;
                    let name_end = name_bytes.iter().position(|b| *b == 0).unwrap_or(16);
                    if &name_bytes[..name_end] == b"__text" {
                        let addr = read_u64(bytes, section_offset + 32)
                            .ok_or_else(|| bad("truncated __text section"))?;
                        let size = read_u64(bytes, section_offset + 40)
                            .ok_or_else(|| bad("truncated __text section"))?;
                        text_end = Some(addr.saturating_add(size));
                    }
                    section_offset = section_offset
                        .checked_add(80)
                        .ok_or_else(|| bad("section table overflow"))?;
                }
            }
            _ => {}
        }
        offset = offset
            .checked_add(cmdsize)
            .ok_or_else(|| bad("load command offset overflow"))?;
    }

    let (symoff, nsyms, stroff, strsize) = symtab.ok_or_else(|| bad("missing LC_SYMTAB"))?;
    let mut symbols: BTreeMap<String, u64> = BTreeMap::new();
    let str_end = stroff
        .checked_add(strsize)
        .ok_or_else(|| bad("string table overflow"))?
        .min(bytes.len());
    for i in 0..nsyms {
        let entry = symoff
            .checked_add(
                i.checked_mul(16)
                    .ok_or_else(|| bad("symbol index overflow"))?,
            )
            .ok_or_else(|| bad("symbol table overflow"))?;
        let strx = read_u32(bytes, entry).ok_or_else(|| bad("truncated nlist"))? as usize;
        let n_type = *bytes.get(entry + 4).ok_or_else(|| bad("truncated nlist"))?;
        let n_value = read_u64(bytes, entry + 8).ok_or_else(|| bad("truncated nlist"))?;
        if n_type & 0xE0 == 0xE0 {
            continue;
        }
        let Some(name_offset) = stroff.checked_add(strx) else {
            continue;
        };
        if name_offset >= str_end {
            continue;
        }
        let name_end = bytes[name_offset..str_end]
            .iter()
            .position(|b| *b == 0)
            .map(|p| name_offset + p)
            .unwrap_or(str_end);
        let name = String::from_utf8_lossy(&bytes[name_offset..name_end]).to_string();
        if !name.is_empty() {
            symbols.insert(name, n_value);
        }
    }
    let text_end = text_end.ok_or_else(|| bad("missing __text section"))?;
    Ok(ProbeImage { text_end, symbols })
}

fn lookup_symbol(probe: &ProbeImage, name: &str, underscored: bool) -> Option<u64> {
    if underscored {
        probe
            .symbols
            .get(&format!("_{}", name))
            .or_else(|| probe.symbols.get(name))
            .copied()
    } else {
        probe
            .symbols
            .get(name)
            .or_else(|| probe.symbols.get(&format!("_{}", name)))
            .copied()
    }
}

fn write_uleb(mut value: u64, out: &mut Vec<u8>) {
    loop {
        let mut byte = (value & 0x7f) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if value == 0 {
            break;
        }
    }
}

fn write_sleb(mut value: i64, out: &mut Vec<u8>) {
    loop {
        let mut byte = (value & 0x7f) as u8;
        value >>= 7;
        let sign_set = byte & 0x40 != 0;
        if (value == 0 && !sign_set) || (value == -1 && sign_set) {
            out.push(byte);
            break;
        }
        byte |= 0x80;
        out.push(byte);
    }
}

fn function_address(
    probe: &ProbeImage,
    fn_symbols: &BTreeMap<String, String>,
    fn_id: &str,
) -> Option<u64> {
    let symbol = fn_symbols.get(fn_id)?;
    lookup_symbol(probe, symbol, true)
}

/// Compute one aligned, nondecreasing address per non-generated row.
fn compute_addresses(
    prepared: &PreparedAssembly,
    probe: &ProbeImage,
    fn_symbols: &BTreeMap<String, String>,
) -> Vec<(u64, usize)> {
    let located: Vec<&SpanRow> = prepared.rows.iter().filter(|row| !row.generated).collect();
    let mut event_addresses: BTreeMap<(String, u64, u64), Vec<u64>> = BTreeMap::new();
    for event in &prepared.events {
        if let Some(address) = lookup_symbol(probe, &event.label, false) {
            event_addresses
                .entry((event.file.clone(), event.line, event.col))
                .or_default()
                .push(address);
        }
    }

    let mut fn_ids: Vec<String> = Vec::with_capacity(located.len());
    let mut fn_addrs: BTreeMap<String, Option<u64>> = BTreeMap::new();
    for row in &located {
        let fn_id = row.node_id.split('.').next().unwrap_or("").to_string();
        fn_addrs
            .entry(fn_id.clone())
            .or_insert_with(|| function_address(probe, fn_symbols, &fn_id));
        fn_ids.push(fn_id);
    }

    let mut consumed: BTreeMap<(String, u64, u64), usize> = BTreeMap::new();
    let mut addresses: Vec<Option<u64>> = Vec::with_capacity(located.len());
    for (index, row) in located.iter().enumerate() {
        if row.node_kind == "function" {
            addresses.push(*fn_addrs.get(&fn_ids[index]).unwrap_or(&None));
            continue;
        }
        let key = (
            row.source_file.clone(),
            row.line_start as u64,
            row.col_start as u64,
        );
        let occurrence = consumed.entry(key.clone()).or_insert(0);
        let found = event_addresses
            .get(&key)
            .and_then(|list| list.get(*occurrence).copied());
        if found.is_some() {
            *occurrence += 1;
        }
        addresses.push(found);
    }

    // Unmatched rows take the next exact row in the same function when one
    // exists.
    for i in 0..located.len() {
        if addresses[i].is_some() {
            continue;
        }
        for j in (i + 1)..located.len() {
            if fn_ids[j] != fn_ids[i] {
                break;
            }
            if let Some(address) = addresses[j] {
                addresses[i] = Some(address);
                break;
            }
        }
    }

    let mut resolved: Vec<(u64, usize)> = Vec::with_capacity(located.len());
    let mut last_by_fn: BTreeMap<String, u64> = BTreeMap::new();
    let mut previous: Option<u64> = None;
    for (i, row) in located.iter().enumerate() {
        let fn_id = &fn_ids[i];
        let mut candidate = addresses[i]
            .or_else(|| last_by_fn.get(fn_id).copied())
            .or(*fn_addrs.get(fn_id).unwrap_or(&None))
            .unwrap_or(0);
        if candidate % 4 != 0 {
            candidate = match previous {
                Some(prev) => prev,
                None => fn_addrs
                    .get(fn_id)
                    .copied()
                    .flatten()
                    .filter(|addr| addr % 4 == 0)
                    .unwrap_or(0),
            };
        }
        if let Some(prev) = previous {
            if candidate < prev {
                candidate = prev;
            }
        }
        let file_index = prepared
            .files
            .iter()
            .position(|file| *file == row.source_file)
            .unwrap_or(0);
        resolved.push((candidate, file_index));
        previous = Some(candidate);
        last_by_fn.insert(fn_id.clone(), candidate);
    }
    resolved
}

/// Emit the DWARF 5 `.debug_line` section bytes for the prepared rows.
pub fn generate_debug_line(
    prepared: &PreparedAssembly,
    probe: &ProbeImage,
    fn_symbols: &BTreeMap<String, String>,
) -> Result<Vec<u8>, LowerError> {
    if prepared.file_offsets.len() != prepared.files.len() {
        return Err(fail(
            "LLVM-E-INPUT",
            "debug line file table offsets do not match file names",
        ));
    }
    let located: Vec<&SpanRow> = prepared.rows.iter().filter(|row| !row.generated).collect();
    let addresses = compute_addresses(prepared, probe, fn_symbols);

    let mut header: Vec<u8> = Vec::new();
    header.push(4); // minimum_instruction_length
    header.push(1); // maximum_operations_per_instruction
    header.push(1); // default_is_stmt
    header.push((-5i8) as u8); // line_base
    header.push(14); // line_range
    header.push(13); // opcode_base
    header.extend_from_slice(&[0, 1, 1, 1, 1, 0, 0, 0, 1, 0, 0, 1]);
    header.push(1); // directory_entry_format_count
    write_uleb(1, &mut header); // DW_LNCT_path
    write_uleb(0x1f, &mut header); // DW_FORM_line_strp
    write_uleb(1, &mut header); // directories_count
    header.extend_from_slice(&0u32.to_le_bytes()); // directory 0 = ""
    header.push(1); // file_name_entry_format_count
    write_uleb(1, &mut header);
    write_uleb(0x1f, &mut header);
    write_uleb(prepared.files.len() as u64, &mut header);
    for offset in &prepared.file_offsets {
        header.extend_from_slice(&offset.to_le_bytes());
    }

    let mut opcodes: Vec<u8> = Vec::new();
    let mut current_address = 0u64;
    let mut current_file = 1u64;
    let mut current_line = 1i64;
    let mut current_column = 0u64;
    let mut current_is_stmt = true;

    for (index, row) in located.iter().enumerate() {
        let (address, file_index) = addresses
            .get(index)
            .copied()
            .ok_or_else(|| fail("LLVM-E-INPUT", "missing resolved line address"))?;
        let file_index = file_index as u64;
        let line = row.line_start;
        let column = row.col_start as u64;
        let is_stmt = row.node_kind == "instruction" || row.node_kind == "terminator";

        if file_index != current_file {
            opcodes.push(0x04); // DW_LNS_set_file
            write_uleb(file_index, &mut opcodes);
            current_file = file_index;
        }
        if address != current_address {
            if address < current_address {
                return Err(fail(
                    "LLVM-E-INPUT",
                    "debug line addresses are not nondecreasing",
                ));
            }
            opcodes.push(0x02); // DW_LNS_advance_pc
            write_uleb((address - current_address) / 4, &mut opcodes);
            current_address = address;
        }
        if line != current_line {
            opcodes.push(0x03); // DW_LNS_advance_line
            write_sleb(line - current_line, &mut opcodes);
            current_line = line;
        }
        if column != current_column {
            opcodes.push(0x05); // DW_LNS_set_column
            write_uleb(column, &mut opcodes);
            current_column = column;
        }
        if is_stmt != current_is_stmt {
            opcodes.push(0x06); // DW_LNS_negate_stmt
            current_is_stmt = is_stmt;
        }
        opcodes.push(0x01); // DW_LNS_copy
    }

    if probe.text_end > current_address {
        opcodes.push(0x02);
        write_uleb((probe.text_end - current_address) / 4, &mut opcodes);
    }
    opcodes.push(0x00); // extended opcode
    write_uleb(1, &mut opcodes);
    opcodes.push(0x01); // DW_LNE_end_sequence

    let mut unit: Vec<u8> = Vec::new();
    unit.extend_from_slice(&0u32.to_le_bytes()); // unit_length placeholder
    unit.extend_from_slice(&5u16.to_le_bytes()); // version
    unit.push(8); // address_size
    unit.push(0); // segment_selector_size
    unit.extend_from_slice(&(header.len() as u32).to_le_bytes());
    unit.extend_from_slice(&header);
    unit.extend_from_slice(&opcodes);
    let unit_length = (unit.len() - 4) as u32;
    unit[0..4].copy_from_slice(&unit_length.to_le_bytes());
    Ok(unit)
}

fn is_probe_loc_label(trimmed: &str) -> bool {
    trimmed
        .trim()
        .strip_prefix("th_dbg_loc_")
        .and_then(|rest| rest.strip_suffix(':'))
        .map(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
        .unwrap_or(false)
}

/// Splice generated `.debug_line` bytes into the prepared assembly listing.
pub fn finalize_assembly(
    prepared: &PreparedAssembly,
    line_bytes: &[u8],
) -> Result<String, LowerError> {
    let mut out = String::new();
    let mut replaced = false;
    for line in prepared.text.lines() {
        let trimmed = line.trim();
        if trimmed == "; __THEMIS_DEBUG_LINE_BYTES__" {
            for bytes_line in byte_lines(line_bytes) {
                out.push_str(&bytes_line);
                out.push('\n');
            }
            replaced = true;
        } else if is_probe_loc_label(trimmed) {
            continue;
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    if !replaced {
        return Ok(prepared.text.clone());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_probe_loc_label_suppression() {
        assert!(is_probe_loc_label("th_dbg_loc_0:"));
        assert!(is_probe_loc_label("  th_dbg_loc_42:"));
        assert!(!is_probe_loc_label("th_dbg_loc_:"));
        assert!(!is_probe_loc_label("th_dbg_loc_x:"));
        assert!(!is_probe_loc_label("th_dbg_loc_0"));
    }

    #[test]
    fn test_uleb_and_sleb_encodings() {
        let mut bytes = Vec::new();
        write_uleb(0, &mut bytes);
        write_uleb(300, &mut bytes);
        assert_eq!(bytes, vec![0x00, 0xac, 0x02]);

        let mut signed = Vec::new();
        write_sleb(-5, &mut signed);
        assert_eq!(signed, vec![0x7b]);
        signed.clear();
        write_sleb(63, &mut signed);
        assert_eq!(signed, vec![0x3f]);
        signed.clear();
        write_sleb(64, &mut signed);
        assert_eq!(signed, vec![0xc0, 0x00]);
    }
}
