// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! LSP position mapping: UTF-16 code units per line.
//!
//! LSP 3.17 positions are zero-based `{line, character}` pairs where
//! `character` counts UTF-16 code units from the start of the line (the
//! default `utf-16` position encoding). Compiler spans are one-based byte
//! columns, so navigation features convert through the byte offsets carried
//! by `themis_lexer::Span` rather than trusting the byte columns.
//!
//! The legacy `publishDiagnostics` projection is deliberately not routed
//! through this module: section 6.2 of the diagnostics registry defines it as
//! the zero-based projection of the one-based span columns and the V0 suite
//! locks parity with `themis-check --json` on that rule.

use crate::json::{i, obj};
use themis_tir::Value;

pub type ByteRange = (usize, usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position {
    pub line: u64,
    pub character: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineIndex {
    line_starts: Vec<usize>,
}

impl LineIndex {
    pub fn new(text: &str) -> Self {
        let mut line_starts = vec![0usize];
        for (index, byte) in text.bytes().enumerate() {
            if byte == b'\n' {
                line_starts.push(index + 1);
            }
        }
        LineIndex { line_starts }
    }

    pub fn line_count(&self) -> usize {
        self.line_starts.len()
    }

    /// Byte offset at which the given zero-based line starts. Out-of-range
    /// lines clamp to the last line.
    pub fn line_start(&self, line: usize) -> usize {
        let last = self.line_starts.len().saturating_sub(1);
        self.line_starts[line.min(last)]
    }

    /// Byte offset at which the line's content ends, excluding `\n` and a
    /// preceding `\r` of a CRLF terminator.
    fn line_content_end(&self, text: &str, line: usize) -> usize {
        let start = self.line_start(line);
        let end = if line + 1 < self.line_starts.len() {
            self.line_starts[line + 1].saturating_sub(1)
        } else {
            text.len()
        };
        if end > start && text.as_bytes().get(end - 1) == Some(&b'\r') {
            end - 1
        } else {
            end
        }
    }

    /// Convert a byte offset into an LSP position. Byte offsets inside a line
    /// terminator clamp to the end of that line's content; offsets past the
    /// end of the text clamp to the end of the last line.
    pub fn offset_to_position(&self, text: &str, offset: usize) -> Position {
        let offset = offset.min(text.len());
        let line = match self.line_starts.binary_search(&offset) {
            Ok(index) => index,
            Err(index) => index.saturating_sub(1),
        };
        let start = self.line_starts[line];
        let capped = offset.min(self.line_content_end(text, line));
        let character: usize = text[start..capped].chars().map(char::len_utf16).sum();
        Position {
            line: line as u64,
            character: character as u64,
        }
    }

    /// Convert an LSP position into a byte offset. A character offset that
    /// lands inside a surrogate pair (or past the end of the line) clamps to
    /// the start of the character it falls in; out-of-range lines clamp to the
    /// end of the last line.
    pub fn position_to_offset(&self, text: &str, line: u64, character: u64) -> usize {
        let line = (line as usize).min(self.line_starts.len().saturating_sub(1));
        let start = self.line_starts[line];
        let end = self.line_content_end(text, line);
        let mut units: u64 = 0;
        let mut offset = start;
        for ch in text[start..end].chars() {
            let width = ch.len_utf16() as u64;
            if units + width > character {
                break;
            }
            units += width;
            offset += ch.len_utf8();
        }
        offset
    }
}

pub fn offset_to_position(text: &str, offset: usize) -> Position {
    LineIndex::new(text).offset_to_position(text, offset)
}

pub fn position_to_offset(text: &str, line: u64, character: u64) -> usize {
    LineIndex::new(text).position_to_offset(text, line, character)
}

pub fn position_value(position: Position) -> Value {
    obj(vec![
        ("line", i(position.line as i64)),
        ("character", i(position.character as i64)),
    ])
}

/// Project a byte range of `text` to an LSP range using UTF-16 positions.
pub fn range_value(text: &str, lines: &LineIndex, range: ByteRange) -> Value {
    let start = range.0.min(text.len());
    let end = range.1.min(text.len()).max(start);
    obj(vec![
        (
            "start",
            position_value(lines.offset_to_position(text, start)),
        ),
        ("end", position_value(lines.offset_to_position(text, end))),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ascii_round_trip() {
        let text = "abc\ndef\n";
        let lines = LineIndex::new(text);
        assert_eq!(
            lines.offset_to_position(text, 0),
            Position {
                line: 0,
                character: 0
            }
        );
        assert_eq!(
            lines.offset_to_position(text, 3),
            Position {
                line: 0,
                character: 3
            }
        );
        assert_eq!(
            lines.offset_to_position(text, 4),
            Position {
                line: 1,
                character: 0
            }
        );
        assert_eq!(lines.position_to_offset(text, 1, 2), 6);
        assert_eq!(lines.position_to_offset(text, 9, 0), text.len());
    }

    #[test]
    fn utf16_surrogate_pair_columns() {
        // "a😀b": a=1 unit, emoji=2 units, b=1 unit.
        let text = "a😀b\n";
        let lines = LineIndex::new(text);
        assert_eq!(
            lines.offset_to_position(text, 1),
            Position {
                line: 0,
                character: 1
            }
        );
        assert_eq!(
            lines.offset_to_position(text, 5),
            Position {
                line: 0,
                character: 3
            }
        );
        assert_eq!(
            lines.offset_to_position(text, 6),
            Position {
                line: 0,
                character: 4
            }
        );
        assert_eq!(lines.position_to_offset(text, 0, 3), 5);
        // Mid-surrogate clamps before the emoji.
        assert_eq!(lines.position_to_offset(text, 0, 2), 1);
        assert_eq!(lines.position_to_offset(text, 0, 99), 6);
    }

    #[test]
    fn crlf_and_bare_cr_clamp() {
        let text = "ab\r\ncd\r\n";
        let lines = LineIndex::new(text);
        assert_eq!(
            lines.offset_to_position(text, 2),
            Position {
                line: 0,
                character: 2
            }
        );
        assert_eq!(
            lines.offset_to_position(text, 3),
            Position {
                line: 0,
                character: 2
            }
        );
        assert_eq!(
            lines.offset_to_position(text, 4),
            Position {
                line: 1,
                character: 0
            }
        );
        assert_eq!(lines.position_to_offset(text, 0, 2), 2);
        assert_eq!(lines.position_to_offset(text, 0, 5), 2);
        assert_eq!(lines.position_to_offset(text, 1, 2), 6);
    }

    #[test]
    fn combining_and_bmp_chars() {
        let text = "éx\n";
        let lines = LineIndex::new(text);
        assert_eq!(
            lines.offset_to_position(text, 2),
            Position {
                line: 0,
                character: 1
            }
        );
        assert_eq!(lines.position_to_offset(text, 0, 1), 2);
    }
}
