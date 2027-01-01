// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! Workspace symbol index for `workspace/symbol`.
//!
//! Roots come from `initialize` (`rootUri`, `rootPath`, `workspaceFolders`).
//! Each request walks the configured roots in sorted order, skipping hidden
//! directories and `target`, `node_modules`, `.git`, `.hg`.
//!
//! **Symlink policy.** A symlink encountered inside a configured root is never
//! followed, whether it points at a directory or at a file; only real
//! directories and regular files are considered. The configured root itself
//! may be a symlink (an explicitly chosen workspace location): every root is
//! canonicalized, every candidate file is canonicalized and required to stay
//! under a canonical root before it is indexed or read, and a canonical path
//! is indexed at most once. Open documents overlay disk content and are
//! included even outside the roots because the client explicitly opened them.
//!
//! **Budgets.** One request indexes at most 2000 files, visits at most 4096
//! directories, accepts files of at most 1 MiB each and at most 16 MiB of text
//! bytes in total (counting both disk files and open-document overlays), and
//! returns at most 512 results. Discovery stops adding files when the total
//! byte or file budget would be exceeded; reads re-check the remaining budget,
//! check the metadata length before allocating, and read through a capped
//! reader. Parsed analyses are cached by path and a stable text fingerprint
//! (algorithm version, exact byte length, and the in-tree SHA-256 digest); a
//! changed or new file is re-indexed, and removed or budget-excluded files
//! drop out of the cache.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use themis_tir::{sha256, Value};

use crate::analysis::DocumentAnalysis;
use crate::document::{path_to_uri, DocumentStore};
use crate::features::lsp_symbol_kind;
use crate::json::{arr, i, obj, s};
use crate::position::range_value;

const MAX_WORKSPACE_FILES: usize = 2000;
const MAX_WORKSPACE_DIRS: usize = 4096;
const MAX_WORKSPACE_FILE_BYTES: u64 = 1024 * 1024;
const MAX_WORKSPACE_TOTAL_BYTES: u64 = 16 * 1024 * 1024;
const MAX_WORKSPACE_RESULTS: usize = 512;
const SKIP_DIRS: [&str; 4] = ["target", "node_modules", ".git", ".hg"];

/// Algorithm version folded into every workspace cache fingerprint. Bump it
/// whenever the fingerprint construction changes so an old cached entry can
/// never be mistaken for a new one (the cache is process-local, so the tag is
/// an identity and migration guard rather than on-disk state).
const WORKSPACE_FINGERPRINT_VERSION: u8 = 1;

/// Stable, deterministic workspace cache key.
///
/// The key is the algorithm version, the exact UTF-8 byte length of the text,
/// and the in-tree SHA-256 digest of the text bytes. It never uses `std`'s
/// randomly seeded hashers and does not depend on the process, platform,
/// allocator or compiler version, so the same text yields the same key across
/// runs and machines, while any content or length change yields a new key
/// (the length is stored and compared explicitly in addition to SHA-256's
/// implicit length padding, so texts of different lengths can never compare
/// equal even if a digest were somehow reused).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Fingerprint {
    version: u8,
    length: u64,
    digest: [u8; 32],
}

fn fingerprint_of(text: &str) -> Fingerprint {
    let bytes = text.as_bytes();
    Fingerprint {
        version: WORKSPACE_FINGERPRINT_VERSION,
        length: bytes.len() as u64,
        digest: sha256(bytes),
    }
}

#[derive(Debug, Clone)]
struct WorkspaceFile {
    uri: String,
    fingerprint: Fingerprint,
    symbols: Vec<WorkspaceSymbol>,
}

#[derive(Debug, Clone)]
struct WorkspaceSymbol {
    name: String,
    kind: i64,
    range: Value,
    start: usize,
    container: Option<String>,
}

#[derive(Debug, Default, Clone)]
pub struct WorkspaceState {
    roots: Vec<String>,
    files: BTreeMap<String, WorkspaceFile>,
}

/// Per-request limits. The public server uses [`DEFAULT_LIMITS`]; unit tests
/// inject small limits to exercise the budget arithmetic without writing
/// multi-megabyte fixtures.
#[derive(Debug, Clone, Copy)]
struct Limits {
    max_files: usize,
    max_dirs: usize,
    max_file_bytes: u64,
    max_total_bytes: u64,
    max_results: usize,
}

const DEFAULT_LIMITS: Limits = Limits {
    max_files: MAX_WORKSPACE_FILES,
    max_dirs: MAX_WORKSPACE_DIRS,
    max_file_bytes: MAX_WORKSPACE_FILE_BYTES,
    max_total_bytes: MAX_WORKSPACE_TOTAL_BYTES,
    max_results: MAX_WORKSPACE_RESULTS,
};

#[derive(Debug, Clone, Copy)]
struct Budget {
    files: usize,
    dirs: usize,
    bytes: u64,
}

impl Budget {
    fn new(limits: &Limits) -> Self {
        Budget {
            files: limits.max_files,
            dirs: limits.max_dirs,
            bytes: limits.max_total_bytes,
        }
    }
}

fn canonical_roots(roots: &[String]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for root in roots {
        if let Ok(canonical) = fs::canonicalize(root) {
            if !out.contains(&canonical) {
                out.push(canonical);
            }
        }
    }
    out
}

fn is_within_roots(canonical: &Path, roots: &[PathBuf]) -> bool {
    roots.iter().any(|root| canonical.starts_with(root))
}

fn add_candidate(
    path: &Path,
    canonical_roots: &[PathBuf],
    seen: &mut BTreeSet<PathBuf>,
    out: &mut BTreeMap<String, String>,
    budget: &mut Budget,
    limits: &Limits,
) {
    if budget.files == 0 || budget.bytes == 0 {
        return;
    }
    // `symlink_metadata` never follows a link; entries reaching this point are
    // already known to be non-symlinks, so this is the real file's metadata.
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(_) => return,
    };
    if !metadata.is_file() || metadata.len() > limits.max_file_bytes {
        return;
    }
    if budget.bytes < metadata.len() {
        return;
    }
    let canonical = match fs::canonicalize(path) {
        Ok(canonical) => canonical,
        Err(_) => return,
    };
    if !is_within_roots(&canonical, canonical_roots) {
        return;
    }
    if !seen.insert(canonical) {
        return;
    }
    let key = path.to_string_lossy().into_owned();
    out.insert(key.clone(), path_to_uri(&key));
    budget.files -= 1;
    budget.bytes -= metadata.len();
}

fn walk_root(
    root: &str,
    canonical_roots: &[PathBuf],
    seen: &mut BTreeSet<PathBuf>,
    out: &mut BTreeMap<String, String>,
    budget: &mut Budget,
    limits: &Limits,
) {
    let root_path = Path::new(root);
    // The configured root itself may be a symlink; it is the user's chosen
    // workspace location and is canonicalized for containment.
    let metadata = match fs::metadata(root_path) {
        Ok(metadata) => metadata,
        Err(_) => return,
    };
    if metadata.is_file() {
        if root_path.extension().and_then(|ext| ext.to_str()) == Some("themis")
            && metadata.len() <= limits.max_file_bytes
            && budget.files > 0
            && budget.bytes >= metadata.len()
        {
            let canonical = match fs::canonicalize(root_path) {
                Ok(canonical) => canonical,
                Err(_) => return,
            };
            if !is_within_roots(&canonical, canonical_roots) || !seen.insert(canonical) {
                return;
            }
            let key = root_path.to_string_lossy().into_owned();
            out.insert(key.clone(), path_to_uri(&key));
            budget.files -= 1;
            budget.bytes -= metadata.len();
        }
        return;
    }
    if !metadata.is_dir() {
        return;
    }
    let mut stack: Vec<PathBuf> = vec![root_path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if budget.files == 0 || budget.dirs == 0 || budget.bytes == 0 {
            break;
        }
        budget.dirs -= 1;
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(_) => continue,
        };
        // `DirEntry::file_type` does not follow symlinks.
        let mut children: Vec<(PathBuf, fs::FileType)> = entries
            .filter_map(|entry| {
                let entry = entry.ok()?;
                let file_type = entry.file_type().ok()?;
                Some((entry.path(), file_type))
            })
            .collect();
        children.sort_by(|left, right| left.0.cmp(&right.0));
        let mut subdirs = Vec::new();
        for (path, file_type) in children {
            if file_type.is_symlink() {
                // Never follow a symlink inside a root, whether it points at
                // a directory or at a file.
                continue;
            }
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("");
            if file_type.is_dir() {
                if name.starts_with('.') || SKIP_DIRS.contains(&name) {
                    continue;
                }
                subdirs.push(path);
            } else if file_type.is_file()
                && path.extension().and_then(|ext| ext.to_str()) == Some("themis")
            {
                add_candidate(&path, canonical_roots, seen, out, budget, limits);
            }
        }
        for subdir in subdirs.into_iter().rev() {
            stack.push(subdir);
        }
    }
}

/// Read a regular UTF-8 file of at most `limit` bytes without trusting the
/// path's metadata: the opened handle's metadata is checked before any
/// allocation, and the read is capped at `limit + 1` bytes so a file that
/// grows after the check is still rejected.
fn read_bounded_utf8(path: &Path, limit: u64) -> Option<String> {
    let file = fs::File::open(path).ok()?;
    let metadata = file.metadata().ok()?;
    if !metadata.is_file() || metadata.len() > limit {
        return None;
    }
    let mut bytes: Vec<u8> = Vec::with_capacity(metadata.len() as usize);
    file.take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > limit {
        return None;
    }
    String::from_utf8(bytes).ok()
}

fn collect_workspace_symbols(analysis: &DocumentAnalysis) -> Vec<WorkspaceSymbol> {
    analysis
        .symbols
        .iter()
        .filter(|symbol| !matches!(symbol.kind.as_str(), "local" | "param" | "generic_param"))
        .map(|symbol| WorkspaceSymbol {
            name: symbol.name.clone(),
            kind: lsp_symbol_kind(&symbol.kind),
            range: range_value(&analysis.text, &analysis.lines, symbol.name_range),
            start: symbol.name_range.0,
            container: symbol
                .parent
                .and_then(|parent| analysis.symbols.get(parent))
                .map(|parent| parent.name.clone()),
        })
        .collect()
}

impl WorkspaceState {
    pub fn set_roots(&mut self, roots: Vec<String>) {
        self.roots = roots;
        self.files.clear();
    }

    pub fn roots(&self) -> &[String] {
        &self.roots
    }

    fn discover(&self, documents: &DocumentStore, limits: &Limits) -> BTreeMap<String, String> {
        let canonical_roots = canonical_roots(&self.roots);
        let mut paths: BTreeMap<String, String> = BTreeMap::new();
        let mut seen: BTreeSet<PathBuf> = BTreeSet::new();
        let mut budget = Budget::new(limits);
        for root in &self.roots {
            walk_root(
                root,
                &canonical_roots,
                &mut seen,
                &mut paths,
                &mut budget,
                limits,
            );
        }
        // Open documents are an explicit client overlay: they are included even
        // outside the roots, and replace the disk entry at the same path.
        for (uri, document) in documents.iter() {
            paths
                .entry(document.fs_path.clone())
                .or_insert_with(|| uri.clone());
        }
        paths
    }

    /// `workspace/symbol`: `SymbolInformation[]` sorted by
    /// `(uri, start byte, name)`, filtered by a case-insensitive substring
    /// query (empty query returns everything, capped at 512 entries).
    pub fn workspace_symbols(&mut self, documents: &DocumentStore, query: &str) -> Value {
        self.workspace_symbols_with_limits(documents, query, DEFAULT_LIMITS)
    }

    fn workspace_symbols_with_limits(
        &mut self,
        documents: &DocumentStore,
        query: &str,
        limits: Limits,
    ) -> Value {
        let discovered = self.discover(documents, &limits);
        let canonical_roots = canonical_roots(&self.roots);
        let open_by_path: BTreeMap<String, (String, String)> = documents
            .iter()
            .map(|(uri, document)| {
                (
                    document.fs_path.clone(),
                    (uri.clone(), document.text.clone()),
                )
            })
            .collect();
        let mut files: BTreeMap<String, WorkspaceFile> = BTreeMap::new();
        let mut used_bytes: u64 = 0;
        for (fs_path, root_uri) in discovered {
            let (uri, text, analysis): (String, String, Rc<DocumentAnalysis>) =
                if let Some((uri, text)) = open_by_path.get(&fs_path) {
                    let bytes = text.len() as u64;
                    if used_bytes.saturating_add(bytes) > limits.max_total_bytes {
                        continue;
                    }
                    used_bytes += bytes;
                    let analysis = documents.analysis(uri).unwrap_or_else(|| {
                        Rc::new(DocumentAnalysis::build(uri, &fs_path, text, true))
                    });
                    (uri.clone(), text.clone(), analysis)
                } else {
                    // Re-verify containment immediately before reading: the
                    // path must still canonicalize under a canonical root.
                    let canonical = match fs::canonicalize(&fs_path) {
                        Ok(canonical) => canonical,
                        Err(_) => continue,
                    };
                    if !is_within_roots(&canonical, &canonical_roots) {
                        continue;
                    }
                    let remaining = limits.max_total_bytes.saturating_sub(used_bytes);
                    let limit = remaining.min(limits.max_file_bytes);
                    if limit == 0 {
                        continue;
                    }
                    let text = match read_bounded_utf8(Path::new(&fs_path), limit) {
                        Some(text) => text,
                        None => continue,
                    };
                    used_bytes += text.len() as u64;
                    let analysis =
                        Rc::new(DocumentAnalysis::build(&root_uri, &fs_path, &text, false));
                    (root_uri, text, analysis)
                };
            let fingerprint = fingerprint_of(&text);
            let symbols = match self
                .files
                .get(&fs_path)
                .filter(|file| file.fingerprint == fingerprint)
            {
                Some(file) => file.symbols.clone(),
                None => collect_workspace_symbols(&analysis),
            };
            files.insert(
                fs_path,
                WorkspaceFile {
                    uri,
                    fingerprint,
                    symbols,
                },
            );
        }
        self.files = files;
        let needle = query.to_ascii_lowercase();
        let mut entries: Vec<(String, usize, i64, String, Option<String>, Value)> = Vec::new();
        for file in self.files.values() {
            for symbol in &file.symbols {
                if !needle.is_empty() && !symbol.name.to_ascii_lowercase().contains(&needle) {
                    continue;
                }
                entries.push((
                    file.uri.clone(),
                    symbol.start,
                    symbol.kind,
                    symbol.name.clone(),
                    symbol.container.clone(),
                    symbol.range.clone(),
                ));
            }
        }
        entries
            .sort_by(|left, right| (&left.0, left.1, &left.3).cmp(&(&right.0, right.1, &right.3)));
        entries.truncate(limits.max_results);
        let items: Vec<Value> = entries
            .into_iter()
            .map(|(uri, _, kind, name, container, range)| {
                let mut pairs = vec![
                    ("name", s(&name)),
                    ("kind", i(kind)),
                    ("location", obj(vec![("uri", s(&uri)), ("range", range)])),
                ];
                if let Some(container) = container {
                    pairs.push(("containerName", s(&container)));
                }
                obj(pairs)
            })
            .collect();
        arr(items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_root(tag: &str) -> PathBuf {
        let id = COUNTER.fetch_add(1, Ordering::SeqCst);
        let root = std::env::temp_dir().join(format!(
            "themis-lsp-ws-{}-{}-{}",
            std::process::id(),
            tag,
            id
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn module_source(name: &str, function: &str) -> String {
        format!(
            "module {name} id \"test.{name}\" generation 1 aliasing tree_borrows do\n  fn {function} () -> Int effects none do\n    ret 0\n  end\nend\n"
        )
    }

    fn names(value: &Value) -> Vec<String> {
        value
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item.get("name").unwrap().as_str().unwrap().to_string())
            .collect()
    }

    fn query(root: &Path, query: &str, limits: Limits) -> Vec<String> {
        let mut state = WorkspaceState::default();
        state.set_roots(vec![root.to_string_lossy().into_owned()]);
        let documents = DocumentStore::default();
        names(&state.workspace_symbols_with_limits(&documents, query, limits))
    }

    #[test]
    fn normal_workspace_indexing_finds_nested_and_root_file_symbols() {
        let base = temp_root("normal");
        let root = base.join("workspace");
        fs::create_dir_all(root.join("lib")).unwrap();
        fs::write(root.join("main.themis"), module_source("Main", "alpha_fn")).unwrap();
        fs::write(
            root.join("lib").join("util.themis"),
            module_source("Util", "beta_fn"),
        )
        .unwrap();
        let all = query(&root, "", DEFAULT_LIMITS);
        assert!(all.contains(&"Main".to_string()), "all={all:?}");
        assert!(all.contains(&"alpha_fn".to_string()), "all={all:?}");
        assert!(all.contains(&"Util".to_string()), "all={all:?}");
        assert!(all.contains(&"beta_fn".to_string()), "all={all:?}");
        assert_eq!(query(&root, "beta", DEFAULT_LIMITS), vec!["beta_fn"]);
        // A configured root that is itself a `.themis` file is indexed.
        let file_root = root.join("main.themis");
        let names = query(&file_root, "alpha", DEFAULT_LIMITS);
        assert_eq!(names, vec!["alpha_fn"]);
        let _ = fs::remove_dir_all(&base);
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_directories_and_files_outside_the_root_are_never_followed() {
        use std::os::unix::fs::symlink;
        let base = temp_root("symlink-base");
        let root = base.join("workspace");
        let outside = base.join("outside");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::write(
            outside.join("outside.themis"),
            module_source("Outside", "secret_outside_fn"),
        )
        .unwrap();
        fs::write(
            root.join("inside.themis"),
            module_source("Inside", "inside_fn"),
        )
        .unwrap();
        symlink(&outside, root.join("linked")).unwrap();
        symlink(outside.join("outside.themis"), root.join("filelink.themis")).unwrap();
        let all = query(&root, "", DEFAULT_LIMITS);
        assert!(all.contains(&"inside_fn".to_string()), "all={all:?}");
        assert!(
            !all.contains(&"secret_outside_fn".to_string()),
            "all={all:?}"
        );
        assert!(!all.contains(&"Outside".to_string()), "all={all:?}");
        // The outside file is reachable only through two symlinks; neither is
        // followed, so it never appears even under a targeted query.
        assert!(query(&root, "secret", DEFAULT_LIMITS).is_empty());
        assert!(query(&root, "outside", DEFAULT_LIMITS).is_empty());
        assert_eq!(query(&root, "inside_fn", DEFAULT_LIMITS), vec!["inside_fn"]);

        // A configured root that is itself a symlink is followed and
        // canonicalized; symlinks nested inside it are still skipped.
        let root_link = base.join("root_link");
        symlink(&root, &root_link).unwrap();
        let linked_names = query(&root_link, "inside_fn", DEFAULT_LIMITS);
        assert_eq!(linked_names, vec!["inside_fn"]);
        let all_linked = query(&root_link, "", DEFAULT_LIMITS);
        assert!(
            !all_linked.contains(&"secret_outside_fn".to_string()),
            "all={all_linked:?}"
        );
        assert_eq!(all_linked, all);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn file_count_budget_caps_the_walk() {
        let base = temp_root("budget-files");
        for (file, function) in [
            ("a.themis", "a_fn"),
            ("b.themis", "b_fn"),
            ("c.themis", "c_fn"),
        ] {
            fs::write(
                base.join(file),
                module_source(&file[..1].to_uppercase(), function),
            )
            .unwrap();
        }
        let limits = Limits {
            max_files: 2,
            max_dirs: 16,
            max_file_bytes: 1024,
            max_total_bytes: 1024,
            max_results: 512,
        };
        assert_eq!(query(&base, "fn", limits), vec!["a_fn", "b_fn"]);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn total_bytes_budget_caps_the_walk_and_reads_deterministically() {
        let base = temp_root("budget-bytes");
        let mut sizes = Vec::new();
        for (file, function) in [
            ("a.themis", "a_fn"),
            ("b.themis", "b_fn"),
            ("c.themis", "c_fn"),
        ] {
            let source = module_source("Mod", function);
            sizes.push(source.len() as u64);
            fs::write(base.join(file), source).unwrap();
        }
        assert!(sizes.iter().all(|size| *size == sizes[0]));
        let per_file = sizes[0];
        let limits = Limits {
            max_files: 10,
            max_dirs: 16,
            max_file_bytes: 1024,
            max_total_bytes: per_file * 2,
            max_results: 512,
        };
        // Sorted order a, b, c: two files fit exactly, the third would exceed
        // the total-bytes budget and is excluded.
        assert_eq!(query(&base, "fn", limits), vec!["a_fn", "b_fn"]);
        // One byte less than two files: only the first file fits.
        let tighter = Limits {
            max_total_bytes: per_file * 2 - 1,
            ..limits
        };
        assert_eq!(query(&base, "fn", tighter), vec!["a_fn"]);
        // Result count cap is honoured after sorting.
        let one_result = Limits {
            max_results: 1,
            ..limits
        };
        assert_eq!(query(&base, "fn", one_result), vec!["a_fn"]);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn per_file_byte_cap_skips_oversized_files() {
        let base = temp_root("budget-file");
        fs::write(base.join("a.themis"), module_source("A", "a_fn")).unwrap();
        let mut big = module_source("Big", "big_fn");
        big.push_str(&format!("// {}\n", "x".repeat(64)));
        fs::write(base.join("big.themis"), big).unwrap();
        fs::write(base.join("z.themis"), module_source("Z", "z_fn")).unwrap();
        let small_limit = module_source("A", "a_fn").len() as u64 + 8;
        let limits = Limits {
            max_files: 10,
            max_dirs: 16,
            max_file_bytes: small_limit,
            max_total_bytes: 1024 * 1024,
            max_results: 512,
        };
        assert_eq!(query(&base, "fn", limits), vec!["a_fn", "z_fn"]);
        assert!(query(&base, "big", limits).is_empty());
        // The capped reader refuses an oversized file without allocating its
        // full content, and refuses invalid UTF-8.
        assert!(read_bounded_utf8(&base.join("big.themis"), small_limit).is_none());
        assert!(read_bounded_utf8(&base.join("a.themis"), small_limit).is_some());
        fs::write(base.join("binary.themis"), [0xffu8, 0xfe, 0x00]).unwrap();
        assert!(read_bounded_utf8(&base.join("binary.themis"), 1024).is_none());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn open_document_overlay_counts_against_the_total_bytes_budget() {
        let base = temp_root("budget-open");
        fs::write(base.join("a.themis"), module_source("A", "a_fn")).unwrap();
        let mut state = WorkspaceState::default();
        state.set_roots(vec![base.to_string_lossy().into_owned()]);
        let mut documents = DocumentStore::default();
        let uri = "file:///tmp/overlay-outside.themis";
        let overlay = module_source("Overlay", "overlay_fn");
        documents.insert(
            uri,
            1,
            overlay.clone(),
            "/tmp/overlay-outside.themis".to_string(),
        );
        let limits = Limits {
            max_files: 10,
            max_dirs: 16,
            max_file_bytes: 1024,
            max_total_bytes: overlay.len() as u64,
            max_results: 512,
        };
        // The explicit overlay is indexed even outside the root, and uses up
        // the whole byte budget so the disk file is not read.
        let names = names(&state.workspace_symbols_with_limits(&documents, "fn", limits));
        assert_eq!(names, vec!["overlay_fn"]);
        let _ = fs::remove_dir_all(&base);
    }

    fn hex(bytes: &[u8]) -> String {
        let mut out = String::with_capacity(bytes.len() * 2);
        for byte in bytes {
            out.push_str(&format!("{:02x}", byte));
        }
        out
    }

    #[test]
    fn fingerprint_is_stable_versioned_and_matches_sha256_vectors() {
        // Known SHA-256 vectors (empty string and "abc") pin the digest field
        // to the in-tree SHA-256 helper rather than an ad-hoc hash.
        assert_eq!(
            hex(&fingerprint_of("").digest),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex(&fingerprint_of("abc").digest),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(fingerprint_of("").length, 0);
        assert_eq!(fingerprint_of("abc").length, 3);
        let text = module_source("Main", "alpha_fn");
        let first = fingerprint_of(&text);
        assert_eq!(first.version, WORKSPACE_FINGERPRINT_VERSION);
        assert_eq!(first.version, 1);
        assert_eq!(first.length, 125);
        assert_eq!(
            hex(&first.digest),
            "de70607e68676d17a705fe365c2ed4c5aac2a43c03f91c6ffd526fa262fdb3c9"
        );
        // Recomputing the same text, including from a separate allocation,
        // yields an identical key: no random seed, process state, address or
        // compiler version enters the fingerprint.
        let copy = String::from(text.as_str());
        assert_eq!(first, fingerprint_of(&text));
        assert_eq!(first, fingerprint_of(&copy));
        assert_eq!(first, fingerprint_of(&text));
    }

    #[test]
    fn fingerprint_separates_length_content_and_version() {
        // Different content of equal length (a same-size edit).
        let a = module_source("A", "a_fn");
        let b = module_source("A", "b_fn");
        assert_eq!(a.len(), b.len());
        assert_ne!(fingerprint_of(&a), fingerprint_of(&b));
        assert_ne!(fingerprint_of(&a).digest, fingerprint_of(&b).digest);
        // Different lengths: prefix, extension, trailing whitespace and
        // reordering all change the key.
        assert_ne!(fingerprint_of("a"), fingerprint_of("aa"));
        assert_ne!(fingerprint_of("a"), fingerprint_of("a\n"));
        assert_ne!(fingerprint_of("ab"), fingerprint_of("ba"));
        // Length is stored and compared explicitly, not only implicit in the
        // SHA-256 padding.
        assert_eq!(fingerprint_of("a").length, 1);
        assert_eq!(fingerprint_of("aa").length, 2);
        // The algorithm version is part of the key: identical text and length
        // under a different version must not compare equal.
        let current = fingerprint_of("abc");
        let older = Fingerprint {
            version: current.version.wrapping_add(1),
            ..current
        };
        assert_eq!(older.length, current.length);
        assert_eq!(older.digest, current.digest);
        assert_ne!(older, current);
    }

    #[test]
    fn workspace_cache_reuses_identical_text_and_reindexes_same_length_change() {
        let base = temp_root("fingerprint-cache");
        let path = base.join("a.themis");
        let source_a = module_source("A", "a_fn");
        let source_b = module_source("A", "b_fn");
        assert_eq!(source_a.len(), source_b.len());
        fs::write(&path, &source_a).unwrap();
        let key = path.to_string_lossy().into_owned();
        let mut state = WorkspaceState::default();
        state.set_roots(vec![base.to_string_lossy().into_owned()]);
        let documents = DocumentStore::default();
        let first = state.workspace_symbols(&documents, "fn");
        assert_eq!(names(&first), vec!["a_fn"]);
        assert_eq!(
            state.files.get(&key).unwrap().fingerprint,
            fingerprint_of(&source_a)
        );
        assert_eq!(
            state.files.get(&key).unwrap().fingerprint.length,
            source_a.len() as u64
        );
        // Unchanged text: same fingerprint and same result on the next call.
        let second = state.workspace_symbols(&documents, "fn");
        assert_eq!(second, first);
        assert_eq!(
            state.files.get(&key).unwrap().fingerprint,
            fingerprint_of(&source_a)
        );
        // A same-length content edit changes the fingerprint and forces a
        // re-analysis. A length-only key or a stale cache entry would keep
        // `a_fn` here.
        fs::write(&path, &source_b).unwrap();
        assert_eq!(
            fingerprint_of(&source_a).length,
            fingerprint_of(&source_b).length
        );
        assert_ne!(fingerprint_of(&source_a), fingerprint_of(&source_b));
        let third = state.workspace_symbols(&documents, "fn");
        assert_eq!(names(&third), vec!["b_fn"]);
        assert_eq!(
            state.files.get(&key).unwrap().fingerprint,
            fingerprint_of(&source_b)
        );
        let _ = fs::remove_dir_all(&base);
    }
}
