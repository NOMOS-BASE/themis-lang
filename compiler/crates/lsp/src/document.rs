// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::analysis::DocumentAnalysis;

#[derive(Debug, Clone)]
pub struct Document {
    pub version: i64,
    pub text: String,
    pub fs_path: String,
}

#[derive(Debug, Default, Clone)]
pub struct DocumentStore {
    docs: BTreeMap<String, Document>,
    analyses: RefCell<BTreeMap<String, Rc<DocumentAnalysis>>>,
}

impl DocumentStore {
    pub fn insert(&mut self, uri: &str, version: i64, text: String, fs_path: String) {
        self.analyses.borrow_mut().remove(uri);
        self.docs.insert(
            uri.to_string(),
            Document {
                version,
                text,
                fs_path,
            },
        );
    }

    pub fn get(&self, uri: &str) -> Option<&Document> {
        self.docs.get(uri)
    }

    pub fn remove(&mut self, uri: &str) -> Option<Document> {
        self.analyses.borrow_mut().remove(uri);
        self.docs.remove(uri)
    }

    /// Open documents in uri order (for workspace overlays).
    pub fn iter(&self) -> impl Iterator<Item = (&String, &Document)> {
        self.docs.iter()
    }

    /// Cached analysis of an open document, built on first use from the
    /// in-memory text with compiler symbols and type-checker enrichment.
    /// `insert` and `remove` invalidate the entry, so a synced change is
    /// always re-indexed.
    pub fn analysis(&self, uri: &str) -> Option<Rc<DocumentAnalysis>> {
        let document = self.docs.get(uri)?.clone();
        if let Some(analysis) = self.analyses.borrow().get(uri) {
            return Some(analysis.clone());
        }
        let analysis = Rc::new(DocumentAnalysis::build(
            uri,
            &document.fs_path,
            &document.text,
            true,
        ));
        self.analyses
            .borrow_mut()
            .insert(uri.to_string(), analysis.clone());
        Some(analysis)
    }
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub fn uri_to_path(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    if !rest.starts_with('/') {
        return None;
    }
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).ok()
}

pub fn path_to_uri(path: &str) -> String {
    if path.starts_with("file://") {
        return path.to_string();
    }
    let mut out = String::from("file://");
    for &b in path.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~' | b'/') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uri_round_trip_space_and_utf8() {
        let path = "/tmp/themis lsp/héllo.themis";
        let uri = path_to_uri(path);
        assert_eq!(uri, "file:///tmp/themis%20lsp/h%C3%A9llo.themis");
        assert_eq!(uri_to_path(&uri).as_deref(), Some(path));
    }

    #[test]
    fn non_file_uri_rejected() {
        assert_eq!(uri_to_path("untitled:foo"), None);
        assert_eq!(uri_to_path("http://example.com/a"), None);
        assert_eq!(uri_to_path("file://relative/x"), None);
    }

    #[test]
    fn localhost_and_existing_uri() {
        assert_eq!(
            uri_to_path("file://localhost/tmp/a.themis").as_deref(),
            Some("/tmp/a.themis")
        );
        assert_eq!(
            path_to_uri("file:///tmp/a%20b.themis"),
            "file:///tmp/a%20b.themis"
        );
    }
}
