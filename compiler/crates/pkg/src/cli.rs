use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use themis_tir::{parse_json_strict, Value};

use crate::build_record::{self, BuildRecordVerifyRequest};
use crate::digest::{validate_rel_path, Digest};
use crate::error::{hash_mismatch, lock_stale, schema, Result};
use crate::json_util::canonical;
use crate::lock::{BuildProfile, LockRecord};
use crate::manifest::Manifest;
use crate::module_table;
use crate::provenance::{self, GenerateRequest};
use crate::repro::reproducibility_check;
use crate::resolver::{DirProvider, ResolveOptions};
use crate::store;
use crate::verify;
use crate::yank::YankIndex;

const USAGE: &str = "\
themis-pkg <command> [options]

Commands:
  resolve [--manifest FILE] [--lock-out FILE] [--store DIR] [--offline]
          [--profile release|development] [--root-dir DIR] [--yanks FILE]
  verify-lock [--manifest FILE] [--lock FILE] [--store DIR] [--yanks FILE]
              [--profile release|development]
  add|put --package DIR [--store DIR] [--provenance FILE] [--manifest FILE]
  build-provenance --package DIR --out FILE [--build-id ID] [--manifest FILE]
                   [--lock FILE] [--artifact PATH]... [--profile release|development]
                   [--source-date-epoch N] [--recorded-at STRING]
  repro --package DIR [--out FILE] [--report-id ID] [--manifest FILE]
        [--lock FILE] [--profile release|development] [--source-date-epoch N]
  module-table [MANIFEST] [--manifest FILE] [--lock FILE] [--store DIR]
               [--root-dir DIR] [--profile release|development] [--json] [--out FILE]
  verify-build-record <RECORD> [--record FILE] [--manifest FILE] [--lock FILE]
                      [--store DIR] [--root-dir DIR] --artifact PATH
                      [--module-objects DIR] [--plan FILE] [--tir FILE]
                      [--module-tir DIR]
";

struct Flags {
    values: BTreeMap<String, Vec<String>>,
    bools: BTreeSet<String>,
}

impl Flags {
    fn one(&self, name: &str) -> Option<&str> {
        self.values
            .get(name)
            .and_then(|items| items.last())
            .map(String::as_str)
    }

    fn all(&self, name: &str) -> &[String] {
        self.values.get(name).map(Vec::as_slice).unwrap_or(&[])
    }
}

fn parse_flags(
    args: &[String],
    value_flags: &[&str],
    bool_flags: &[&str],
    usage: &str,
) -> Result<Flags> {
    let mut flags = Flags {
        values: BTreeMap::new(),
        bools: BTreeSet::new(),
    };
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        if !arg.starts_with("--") || arg.len() <= 2 {
            return Err(schema(format!(
                "unexpected argument '{}' (usage: {})",
                arg, usage
            )));
        }
        let body = &arg[2..];
        let (name, inline_value) = match body.find('=') {
            Some(pos) => (&body[..pos], Some(body[pos + 1..].to_string())),
            None => (body, None),
        };
        if bool_flags.contains(&name) {
            if inline_value.is_some() {
                return Err(schema(format!(
                    "flag --{} does not take a value (usage: {})",
                    name, usage
                )));
            }
            flags.bools.insert(name.to_string());
            index += 1;
            continue;
        }
        if value_flags.contains(&name) {
            let value = match inline_value {
                Some(value) => value,
                None => {
                    index += 1;
                    let next = args.get(index).ok_or_else(|| {
                        schema(format!(
                            "flag --{} requires a value (usage: {})",
                            name, usage
                        ))
                    })?;
                    next.clone()
                }
            };
            flags
                .values
                .entry(name.to_string())
                .or_default()
                .push(value);
            index += 1;
            continue;
        }
        return Err(schema(format!(
            "unknown flag --{} (usage: {})",
            name, usage
        )));
    }
    Ok(flags)
}

fn load_lock_any(path: &Path) -> Result<LockRecord> {
    let basename = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if basename == "themis.lock.json" {
        LockRecord::from_file(path)
    } else {
        let bytes = fs::read(path)
            .map_err(|e| schema(format!("cannot read lock {}: {}", path.display(), e)))?;
        LockRecord::parse_bytes(&bytes)
    }
}

fn load_yanks(flags: &Flags, store: &Path) -> Result<YankIndex> {
    let path = match flags.one("yanks") {
        Some(text) => PathBuf::from(text),
        None => store.join("yanks.json"),
    };
    if path.exists() {
        YankIndex::load_file(&path)
    } else {
        Ok(YankIndex::empty())
    }
}

fn print_warning(warning: &str) {
    if let Some(rest) = warning.strip_prefix("PKG-WARN-YANKED-PIN: ") {
        eprintln!("warning[PKG-WARN-YANKED-PIN]: {}", rest);
    } else {
        eprintln!("warning: {}", warning);
    }
}

fn write_output(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| schema(format!("cannot create {}: {}", parent.display(), e)))?;
        }
    }
    fs::write(path, bytes).map_err(|e| schema(format!("cannot write {}: {}", path.display(), e)))
}

fn parse_epoch(flags: &Flags, default: u64) -> Result<u64> {
    match flags.one("source-date-epoch") {
        Some(text) => text
            .parse::<u64>()
            .map_err(|_| schema(format!("invalid --source-date-epoch '{}'", text))),
        None => Ok(default),
    }
}

fn cmd_resolve(args: &[String]) -> Result<()> {
    let usage = "themis-pkg resolve";
    let flags = parse_flags(
        args,
        &[
            "manifest", "lock-out", "store", "profile", "root-dir", "yanks",
        ],
        &["offline"],
        usage,
    )?;
    let manifest_path = PathBuf::from(flags.one("manifest").unwrap_or("themis.manifest.json"));
    let lock_out = PathBuf::from(flags.one("lock-out").unwrap_or("themis.lock.json"));
    let store_dir = PathBuf::from(flags.one("store").unwrap_or(".themis/store"));
    let profile = BuildProfile::parse(flags.one("profile").unwrap_or("development"))?;
    let root_dir = PathBuf::from(flags.one("root-dir").unwrap_or("."));
    let yanks = load_yanks(&flags, &store_dir)?;
    let manifest = Manifest::from_file(&manifest_path)?;
    let existing = if lock_out.exists() {
        let bytes = fs::read(&lock_out)
            .map_err(|e| schema(format!("cannot read lock {}: {}", lock_out.display(), e)))?;
        Some(LockRecord::parse_bytes(&bytes)?)
    } else {
        None
    };
    let mut provider = DirProvider {
        root_dir: &root_dir,
        store_dir: Some(&store_dir),
    };
    let options = ResolveOptions { profile, existing };
    // --offline is accepted; V1 has no network resolution so it is a no-op.
    let _ = &flags.bools;
    let outcome = crate::resolver::resolve(&manifest, &mut provider, &yanks, &options)?;
    write_output(&lock_out, &outcome.lock)?;
    println!("resolved {} pin(s)", outcome.pins.len());
    for pin in &outcome.pins {
        println!(
            "{} {} {} {}",
            pin.name,
            pin.version.to_text(),
            pin.content_hash.locator(),
            pin.yank_status.as_str()
        );
    }
    for warning in &outcome.warnings {
        print_warning(warning);
    }
    Ok(())
}

fn cmd_verify_lock(args: &[String]) -> Result<()> {
    let usage = "themis-pkg verify-lock";
    let flags = parse_flags(
        args,
        &["manifest", "lock", "store", "yanks", "profile"],
        &[],
        usage,
    )?;
    let manifest_path = PathBuf::from(flags.one("manifest").unwrap_or("themis.manifest.json"));
    let lock_path = PathBuf::from(flags.one("lock").unwrap_or("themis.lock.json"));
    let store_dir = PathBuf::from(flags.one("store").unwrap_or(".themis/store"));
    let profile = BuildProfile::parse(flags.one("profile").unwrap_or("release"))?;
    let yanks = load_yanks(&flags, &store_dir)?;
    let manifest = Manifest::from_file(&manifest_path)?;
    let lock = load_lock_any(&lock_path)?;
    let warnings = verify::verify_lock_with_manifest(
        &manifest_path,
        &manifest,
        &lock,
        &store_dir,
        &yanks,
        profile,
    )?;
    for warning in &warnings {
        print_warning(warning);
    }
    println!(
        "verify-lock: OK ({} pin(s), profile {})",
        lock.pins().len(),
        profile.as_str()
    );
    Ok(())
}

fn cmd_add(args: &[String]) -> Result<()> {
    let usage = "themis-pkg add --package DIR";
    let flags = parse_flags(
        args,
        &["store", "package", "provenance", "manifest"],
        &[],
        usage,
    )?;
    let package_dir = PathBuf::from(
        flags
            .one("package")
            .ok_or_else(|| schema("add: --package DIR is required"))?,
    );
    let store_dir = PathBuf::from(flags.one("store").unwrap_or(".themis/store"));
    let manifest_path = match flags.one("manifest") {
        Some(text) => PathBuf::from(text),
        None => package_dir.join("themis.manifest.json"),
    };
    let manifest = Manifest::from_file(&manifest_path)?;
    let provenance_value = match flags.one("provenance") {
        Some(text) => {
            let bytes = fs::read(text)
                .map_err(|e| schema(format!("cannot read provenance {}: {}", text, e)))?;
            let value = parse_json_strict(&bytes)
                .map_err(|e| schema(format!("provenance JSON error: {}", e)))?;
            Some(value)
        }
        None => None,
    };
    let (_, created) = store::put(
        &store_dir,
        &manifest,
        &package_dir,
        provenance_value.as_ref(),
    )?;
    let digest = manifest.content_hash()?;
    let rel = store::entry_rel_path(&digest);
    if created {
        println!("stored {} at {}", digest.locator(), rel);
    } else {
        println!("unchanged {} at {}", digest.locator(), rel);
    }
    Ok(())
}

fn normalize_artifact(package_dir: &Path, arg: &str) -> String {
    let path = Path::new(arg);
    if !path.is_absolute() {
        return arg.to_string();
    }
    let pkg_abs = if package_dir.is_absolute() {
        package_dir.to_path_buf()
    } else {
        match std::env::current_dir() {
            Ok(cwd) => cwd.join(package_dir),
            Err(_) => package_dir.to_path_buf(),
        }
    };
    if let Ok(rel) = path.strip_prefix(&pkg_abs) {
        if let Some(text) = rel.to_str() {
            return text.replace('\\', "/");
        }
    }
    if let Ok(rel) = path.strip_prefix(package_dir) {
        if let Some(text) = rel.to_str() {
            return text.replace('\\', "/");
        }
    }
    arg.to_string()
}

fn cmd_build_provenance(args: &[String]) -> Result<()> {
    let usage = "themis-pkg build-provenance --package DIR --out FILE";
    let flags = parse_flags(
        args,
        &[
            "package",
            "out",
            "build-id",
            "manifest",
            "lock",
            "artifact",
            "profile",
            "source-date-epoch",
            "recorded-at",
        ],
        &[],
        usage,
    )?;
    let package_dir = PathBuf::from(
        flags
            .one("package")
            .ok_or_else(|| schema("build-provenance: --package DIR is required"))?,
    );
    let out = PathBuf::from(
        flags
            .one("out")
            .ok_or_else(|| schema("build-provenance: --out FILE is required"))?,
    );
    let manifest_path = match flags.one("manifest") {
        Some(text) => PathBuf::from(text),
        None => package_dir.join("themis.manifest.json"),
    };
    let lock_path = match flags.one("lock") {
        Some(text) => PathBuf::from(text),
        None => package_dir.join("themis.lock.json"),
    };
    let build_id = flags.one("build-id").unwrap_or("PKG-BUILD-0001");
    let profile = BuildProfile::parse(flags.one("profile").unwrap_or("release"))?;
    let epoch = parse_epoch(&flags, 0)?;
    let recorded_at = flags.one("recorded-at");
    let manifest = Manifest::from_file(&manifest_path)?;
    let lock = load_lock_any(&lock_path)?;
    if lock.root_manifest_hash()? != manifest.body_hash()? {
        return Err(lock_stale(
            "lock root.manifest_hash does not agree with the manifest body hash",
        ));
    }
    let raw_artifacts = flags.all("artifact");
    if raw_artifacts.is_empty() {
        return Err(schema("at least one --artifact is required"));
    }
    let mut artifacts = Vec::with_capacity(raw_artifacts.len());
    for raw in raw_artifacts {
        let normalized = normalize_artifact(&package_dir, raw);
        validate_rel_path(&normalized, "artifact")?;
        artifacts.push(normalized);
    }
    let lock_hash = lock.hash()?;
    let request = GenerateRequest {
        package_dir: &package_dir,
        manifest: &manifest,
        lock_hash,
        build_id,
        profile,
        source_date_epoch: epoch,
        artifacts: &artifacts,
        recorded_at,
    };
    let value = provenance::generate(&request)?;
    let bytes = canonical(&value)?;
    write_output(&out, &bytes)?;
    let provenance_hash = Digest::sha256(&bytes);
    println!(
        "wrote provenance {} (provenance_hash {})",
        out.display(),
        provenance_hash.locator()
    );
    Ok(())
}

fn cmd_repro(args: &[String]) -> Result<()> {
    let usage = "themis-pkg repro --package DIR";
    let flags = parse_flags(
        args,
        &[
            "package",
            "out",
            "report-id",
            "manifest",
            "lock",
            "profile",
            "source-date-epoch",
        ],
        &[],
        usage,
    )?;
    let package_dir = PathBuf::from(
        flags
            .one("package")
            .ok_or_else(|| schema("repro: --package DIR is required"))?,
    );
    let out = match flags.one("out") {
        Some(text) => PathBuf::from(text),
        None => package_dir.join("reproducibility-report.json"),
    };
    let report_id = flags.one("report-id").unwrap_or("PKG-REPRO-0001");
    let manifest_path = match flags.one("manifest") {
        Some(text) => PathBuf::from(text),
        None => package_dir.join("themis.manifest.json"),
    };
    let lock_path = match flags.one("lock") {
        Some(text) => PathBuf::from(text),
        None => package_dir.join("themis.lock.json"),
    };
    let profile = BuildProfile::parse(flags.one("profile").unwrap_or("release"))?;
    let epoch = parse_epoch(&flags, 0)?;
    let manifest = Manifest::from_file(&manifest_path)?;
    let lock = load_lock_any(&lock_path)?;
    let outcome = reproducibility_check(&package_dir, &manifest, &lock, profile, epoch, report_id)?;
    let report_bytes = canonical(&outcome.report)?;
    write_output(&out, &report_bytes)?;
    let second_digest = {
        let builds = outcome
            .report
            .get("builds")
            .and_then(Value::as_array)
            .ok_or_else(|| schema("reproducibility report missing builds"))?;
        let second = builds
            .get(1)
            .ok_or_else(|| schema("reproducibility report missing second build"))?;
        let content_hash = second
            .get("content_hash")
            .ok_or_else(|| schema("reproducibility report missing content_hash"))?;
        Digest::parse(
            content_hash,
            "reproducibility_report.builds[1].content_hash",
        )?
    };
    println!("content_hash {}", outcome.content_hash.locator());
    println!("second build {}", second_digest.locator());
    println!(
        "result {}",
        if outcome.identical {
            "identical"
        } else {
            "mismatch"
        }
    );
    if !outcome.identical {
        return Err(hash_mismatch(
            "reproducibility check produced differing content hashes",
        ));
    }
    Ok(())
}

fn cmd_module_table(args: &[String]) -> Result<()> {
    let usage = "themis-pkg module-table [MANIFEST] [--manifest FILE] [--lock FILE] [--store DIR] [--json]";
    let mut positional_manifest: Option<String> = None;
    let mut flag_args: Vec<String> = Vec::new();
    for (index, arg) in args.iter().enumerate() {
        if index == 0 && !arg.starts_with("--") {
            positional_manifest = Some(arg.clone());
        } else {
            flag_args.push(arg.clone());
        }
    }
    let flags = parse_flags(
        &flag_args,
        &["manifest", "lock", "store", "root-dir", "profile", "out"],
        &["json"],
        usage,
    )?;
    let manifest_path = match (positional_manifest, flags.one("manifest")) {
        (Some(_), Some(_)) => {
            return Err(schema(
                "module-table: give the manifest either positionally or with --manifest, not both",
            ))
        }
        (Some(text), None) => PathBuf::from(text),
        (None, Some(text)) => PathBuf::from(text),
        (None, None) => PathBuf::from("themis.manifest.json"),
    };
    let lock_path = PathBuf::from(flags.one("lock").unwrap_or("themis.lock.json"));
    let store_dir = PathBuf::from(flags.one("store").unwrap_or(".themis/store"));
    let root_dir = PathBuf::from(flags.one("root-dir").unwrap_or("."));
    let profile = match flags.one("profile") {
        Some(text) => Some(BuildProfile::parse(text)?),
        None => None,
    };
    let table = module_table::resolve_from_files(
        &manifest_path,
        &lock_path,
        &store_dir,
        &root_dir,
        profile,
    )?;
    let bytes = table.canonical_bytes()?;
    if let Some(out) = flags.one("out") {
        write_output(Path::new(out), &bytes)?;
    }
    if flags.bools.contains("json") {
        println!("{}", String::from_utf8_lossy(&bytes));
    } else {
        println!("schema {}", table.schema_version());
        println!(
            "root {} {} manifest_hash {} content_hash {}",
            table.root_name,
            table.root_version.to_text(),
            table.root_manifest_hash.locator(),
            table
                .value
                .get("root")
                .and_then(|root| root.get("content_hash"))
                .and_then(|hash| hash.get("digest"))
                .and_then(Value::as_str)
                .unwrap_or("")
        );
        println!("lock_hash {}", table.lock_hash.locator());
        println!("profile {}", table.build_profile.as_str());
        println!("modules {}", table.modules.len());
        for module in &table.modules {
            println!(
                "{} {} {} {} {} {}",
                module.module_id,
                module.package,
                module.version.to_text(),
                module.content_hash.locator(),
                module.package_path,
                module.resolved_path_text()
            );
        }
        println!("table_hash {}", table.table_hash.locator());
    }
    Ok(())
}

fn cmd_verify_build_record(args: &[String]) -> Result<()> {
    let usage = "themis-pkg verify-build-record <RECORD> --artifact PATH [--record FILE] [--manifest FILE] [--lock FILE] [--store DIR] [--root-dir DIR] [--module-objects DIR] [--plan FILE] [--tir FILE] [--module-tir DIR]";
    let mut positional_record: Option<String> = None;
    let mut flag_args: Vec<String> = Vec::new();
    for (index, arg) in args.iter().enumerate() {
        if index == 0 && !arg.starts_with("--") {
            positional_record = Some(arg.clone());
        } else {
            flag_args.push(arg.clone());
        }
    }
    let flags = parse_flags(
        &flag_args,
        &[
            "record",
            "manifest",
            "lock",
            "store",
            "root-dir",
            "artifact",
            "module-objects",
            "plan",
            "tir",
            "module-tir",
        ],
        &[],
        usage,
    )?;
    let record_path = match (positional_record, flags.one("record")) {
        (Some(_), Some(_)) => {
            return Err(schema(
                "verify-build-record: give the record either positionally or with --record, not both",
            ))
        }
        (Some(text), None) => PathBuf::from(text),
        (None, Some(text)) => PathBuf::from(text),
        (None, None) => return Err(schema("verify-build-record: <RECORD> is required")),
    };
    let manifest_path = PathBuf::from(flags.one("manifest").unwrap_or("themis.manifest.json"));
    let lock_path = PathBuf::from(flags.one("lock").unwrap_or("themis.lock.json"));
    let store_root = PathBuf::from(flags.one("store").unwrap_or(".themis/store"));
    let root_dir = PathBuf::from(flags.one("root-dir").unwrap_or("."));
    let artifact_path = PathBuf::from(
        flags
            .one("artifact")
            .ok_or_else(|| schema("verify-build-record: --artifact PATH is required"))?,
    );
    let request = BuildRecordVerifyRequest {
        record_path: &record_path,
        manifest_path: &manifest_path,
        lock_path: &lock_path,
        store_root: &store_root,
        root_dir: &root_dir,
        artifact_path: &artifact_path,
        module_objects_dir: flags.one("module-objects").map(Path::new),
        plan_path: flags.one("plan").map(Path::new),
        tir_path: flags.one("tir").map(Path::new),
        module_tir_dir: flags.one("module-tir").map(Path::new),
    };
    let outcome = build_record::verify_build_record(&request)?;
    println!("verify-build-record: OK");
    println!("build_record_hash {}", outcome.record_hash.locator());
    println!("plan_hash {}", outcome.plan_hash.locator());
    println!("build_mode {}", outcome.build_mode);
    println!("artifact_kind {}", outcome.artifact_kind);
    println!("artifact_hash {}", outcome.artifact_hash.locator());
    for module_id in &outcome.modules {
        println!("module {}", module_id);
    }
    Ok(())
}

fn run_inner(args: &[String]) -> Result<()> {
    if args.is_empty() || args[0] == "--help" || args[0] == "-h" {
        print!("{}", USAGE);
        return Ok(());
    }
    match args[0].as_str() {
        "resolve" => cmd_resolve(&args[1..]),
        "verify-lock" => cmd_verify_lock(&args[1..]),
        "add" | "put" => cmd_add(&args[1..]),
        "build-provenance" => cmd_build_provenance(&args[1..]),
        "repro" => cmd_repro(&args[1..]),
        "module-table" => cmd_module_table(&args[1..]),
        "verify-build-record" => cmd_verify_build_record(&args[1..]),
        other => Err(schema(format!(
            "unknown command '{}' (usage: themis-pkg resolve|verify-lock|add|build-provenance|repro|module-table|verify-build-record)",
            other
        ))),
    }
}

pub fn run(args: &[String]) -> i32 {
    match run_inner(args) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("{}", error);
            1
        }
    }
}
