// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

use std::fmt;
use std::io::{self, BufRead, Read, Write};

use themis_tir::{parse_json_strict, Value};

const MAX_HEADER_BYTES: usize = 16 * 1024;
const MAX_HEADER_LINES: usize = 64;
const MAX_BODY_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug)]
pub enum FrameError {
    Io(io::Error),
    MissingContentLength,
    InvalidContentLength,
    HeaderTooLong,
    IncompleteHeaders,
    IncompleteBody,
    PayloadTooLarge,
    InvalidJson(themis_tir::CanonicalizationError),
}

impl fmt::Display for FrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FrameError::Io(e) => write!(f, "i/o error: {e}"),
            FrameError::MissingContentLength => f.write_str("missing Content-Length header"),
            FrameError::InvalidContentLength => f.write_str("invalid Content-Length header"),
            FrameError::HeaderTooLong => f.write_str("headers exceed size limit"),
            FrameError::IncompleteHeaders => f.write_str("incomplete headers"),
            FrameError::IncompleteBody => f.write_str("incomplete body"),
            FrameError::PayloadTooLarge => f.write_str("payload exceeds size limit"),
            FrameError::InvalidJson(e) => write!(f, "invalid JSON: {e}"),
        }
    }
}

impl std::error::Error for FrameError {}

impl From<io::Error> for FrameError {
    fn from(e: io::Error) -> Self {
        FrameError::Io(e)
    }
}

pub fn read_message(reader: &mut impl BufRead) -> Result<Option<Value>, FrameError> {
    let mut total = 0usize;
    let mut lines = 0usize;
    let mut content_length: Option<usize> = None;
    let mut first = true;
    loop {
        if lines >= MAX_HEADER_LINES {
            return Err(FrameError::HeaderTooLong);
        }
        let remaining = MAX_HEADER_BYTES - total;
        if remaining == 0 {
            return Err(FrameError::HeaderTooLong);
        }
        let mut line = Vec::new();
        let n = (&mut *reader)
            .take(remaining as u64)
            .read_until(b'\n', &mut line)?;
        if n == 0 {
            if first {
                return Ok(None);
            }
            return Err(FrameError::IncompleteHeaders);
        }
        if !line.ends_with(b"\n") {
            if n < remaining {
                return Err(FrameError::IncompleteHeaders);
            }
            return Err(FrameError::HeaderTooLong);
        }
        first = false;
        total += n;
        if line.ends_with(b"\r\n") {
            line.truncate(line.len() - 2);
        } else {
            line.truncate(line.len() - 1);
        }
        if line.is_empty() {
            break;
        }
        lines += 1;
        let text = std::str::from_utf8(&line).map_err(|_| FrameError::HeaderTooLong)?;
        if let Some((name, value)) = text.split_once(':') {
            if name.trim().eq_ignore_ascii_case("content-length") {
                if content_length.is_some() {
                    return Err(FrameError::InvalidContentLength);
                }
                let value = value.trim();
                if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(FrameError::InvalidContentLength);
                }
                let len = value
                    .parse::<usize>()
                    .map_err(|_| FrameError::InvalidContentLength)?;
                content_length = Some(len);
            }
        }
    }

    let len = content_length.ok_or(FrameError::MissingContentLength)?;
    if len > MAX_BODY_BYTES {
        return Err(FrameError::PayloadTooLarge);
    }
    let mut body = vec![0u8; len];
    match reader.read_exact(&mut body) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => {
            return Err(FrameError::IncompleteBody)
        }
        Err(e) => return Err(FrameError::Io(e)),
    }
    parse_json_strict(&body)
        .map(Some)
        .map_err(FrameError::InvalidJson)
}

pub fn write_message(writer: &mut impl Write, value: &Value) -> io::Result<()> {
    let body = themis_tir::canonical_json(value)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
    write!(writer, "Content-Length: {}\r\n\r\n", body.len())?;
    writer.write_all(&body)
}
