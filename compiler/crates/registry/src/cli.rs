// SPDX-License-Identifier: Apache-2.0
//! Command line interface of `themis-registry`.
//!
//! Exit codes: `0` success, `2` usage error (`REG-ERR-USAGE`), `1` every other
//! error. Error codes and messages are deterministic for a given input.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use themis_pkg::digest::package_content_hash;
use themis_pkg::semver::Version;
use themis_tir::Value;

use crate::blob::{PackageBlob, MANIFEST_FILE, PROVENANCE_FILE};
use crate::client::{parse_package_record, RegistryClient};
use crate::error::{
    RegistryError, Result, REG_ERR_HASH_MISMATCH, REG_ERR_IO, REG_ERR_USAGE, REG_WARN_YANKED,
};
use crate::json::{canonical, canonical_string, is_token_form};
use crate::records::SCHEMA_VERSION;
use crate::server::{
    self, ServeConfig, DEFAULT_BIND, DEFAULT_DRAIN_TIMEOUT_MS, DEFAULT_MAX_BODY_BYTES,
    DEFAULT_MAX_CONNECTIONS, DEFAULT_REQUEST_TIMEOUT_MS, DEFAULT_RESPONSE_TIMEOUT_MS, DEFAULT_ROOT,
    MAX_CONNECTIONS, MAX_DRAIN_TIMEOUT_MS, MAX_TIMEOUT_MS,
};

const DEFAULT_CLIENT_TIMEOUT_MS: u64 = 10_000;

const USAGE: &str = "\
themis-registry <command> [options]

Commands:
  serve --root DIR [--bind 127.0.0.1:0] [--token TOKEN] [--admin-token TOKEN]
        [--read-only] [--max-body-bytes N] [--max-connections N]
        [--request-timeout-ms N] [--response-timeout-ms N] [--drain-timeout-ms N]
  publish --registry URL --package DIR [--token TOKEN] [--timeout-ms N]
  fetch --registry URL --name NAME --version VERSION --out DIR [--timeout-ms N]
  verify --registry URL --name NAME [--version VERSION] [--timeout-ms N]
  yank --registry URL --name NAME --version VERSION --reason TEXT
       [--source-revision REV] [--token TOKEN] [--timeout-ms N]
  list --registry URL [--timeout-ms N]
  info --registry URL --name NAME [--version VERSION] [--timeout-ms N]
  health --registry URL [--timeout-ms N]
  shutdown --registry URL --admin-token TOKEN [--timeout-ms N]
";

fn usage_error(message: impl Into<String>) -> RegistryError {
    RegistryError::new(REG_ERR_USAGE, message)
}

#[derive(Debug)]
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

    fn has(&self, name: &str) -> bool {
        self.bools.contains(name)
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
            return Err(usage_error(format!(
                "unexpected argument '{}' (usage: {})",
                arg, usage
            )));
        }
        let body = &arg[2..];
        let (name, inline_value) = match body.find('=') {
            Some(position) => (&body[..position], Some(body[position + 1..].to_string())),
            None => (body, None),
        };
        if bool_flags.contains(&name) {
            if inline_value.is_some() {
                return Err(usage_error(format!(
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
                        usage_error(format!(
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
        return Err(usage_error(format!(
            "unknown flag --{} (usage: {})",
            name, usage
        )));
    }
    Ok(flags)
}

fn required(flags: &Flags, name: &str, usage: &str) -> Result<String> {
    flags
        .one(name)
        .map(str::to_string)
        .ok_or_else(|| usage_error(format!("--{} is required (usage: {})", name, usage)))
}

fn parse_u64(flags: &Flags, name: &str, default: u64) -> Result<u64> {
    match flags.one(name) {
        Some(text) => text.parse::<u64>().map_err(|_| {
            usage_error(format!(
                "invalid --{} value '{}': expected an integer",
                name, text
            ))
        }),
        None => Ok(default),
    }
}

fn parse_usize(flags: &Flags, name: &str, default: usize) -> Result<usize> {
    match flags.one(name) {
        Some(text) => text.parse::<usize>().map_err(|_| {
            usage_error(format!(
                "invalid --{} value '{}': expected an integer",
                name, text
            ))
        }),
        None => Ok(default),
    }
}

fn optional_token(flags: &Flags, name: &str) -> Result<Option<String>> {
    match flags.one(name) {
        Some(text) => {
            if !is_token_form(text) {
                return Err(usage_error(format!(
                    "--{} must be 1 to 128 printable ASCII characters without whitespace",
                    name
                )));
            }
            Ok(Some(text.to_string()))
        }
        None => Ok(None),
    }
}

fn registry(flags: &Flags) -> Result<(RegistryClient, Option<String>)> {
    let url = required(flags, "registry", "registry command")?;
    let timeout_ms = parse_u64(flags, "timeout-ms", DEFAULT_CLIENT_TIMEOUT_MS)?;
    if timeout_ms == 0 {
        return Err(usage_error("--timeout-ms must be at least 1"));
    }
    if timeout_ms > MAX_TIMEOUT_MS {
        return Err(usage_error(format!(
            "--timeout-ms {} exceeds the {} ms limit",
            timeout_ms, MAX_TIMEOUT_MS
        )));
    }
    let token = optional_token(flags, "token")?;
    let client = RegistryClient::new(&url, timeout_ms)?;
    Ok((client, token))
}

fn print_json(value: &Value) -> Result<()> {
    println!("{}", canonical_string(value)?);
    Ok(())
}

fn cmd_serve(args: &[String]) -> Result<()> {
    let usage = "themis-registry serve";
    let flags = parse_flags(
        args,
        &[
            "root",
            "bind",
            "token",
            "admin-token",
            "max-body-bytes",
            "max-connections",
            "request-timeout-ms",
            "response-timeout-ms",
            "drain-timeout-ms",
        ],
        &["read-only"],
        usage,
    )?;
    let bind = server::parse_bind(flags.one("bind").unwrap_or(DEFAULT_BIND))?;
    let root = PathBuf::from(flags.one("root").unwrap_or(DEFAULT_ROOT));
    let token = optional_token(&flags, "token")?;
    let admin_token = optional_token(&flags, "admin-token")?;
    let max_body_bytes = parse_usize(&flags, "max-body-bytes", DEFAULT_MAX_BODY_BYTES)?;
    if max_body_bytes == 0 {
        return Err(usage_error("--max-body-bytes must be at least 1"));
    }
    let max_connections = parse_usize(&flags, "max-connections", DEFAULT_MAX_CONNECTIONS)?;
    if max_connections == 0 {
        return Err(usage_error("--max-connections must be at least 1"));
    }
    if max_connections > MAX_CONNECTIONS {
        return Err(usage_error(format!(
            "--max-connections {} exceeds the {} connection limit",
            max_connections, MAX_CONNECTIONS
        )));
    }
    let request_timeout_ms = parse_u64(&flags, "request-timeout-ms", DEFAULT_REQUEST_TIMEOUT_MS)?;
    if request_timeout_ms == 0 {
        return Err(usage_error("--request-timeout-ms must be at least 1"));
    }
    if request_timeout_ms > MAX_TIMEOUT_MS {
        return Err(usage_error(format!(
            "--request-timeout-ms {} exceeds the {} ms limit",
            request_timeout_ms, MAX_TIMEOUT_MS
        )));
    }
    let response_timeout_ms =
        parse_u64(&flags, "response-timeout-ms", DEFAULT_RESPONSE_TIMEOUT_MS)?;
    if response_timeout_ms == 0 {
        return Err(usage_error("--response-timeout-ms must be at least 1"));
    }
    if response_timeout_ms > MAX_TIMEOUT_MS {
        return Err(usage_error(format!(
            "--response-timeout-ms {} exceeds the {} ms limit",
            response_timeout_ms, MAX_TIMEOUT_MS
        )));
    }
    let drain_timeout_ms = parse_u64(&flags, "drain-timeout-ms", DEFAULT_DRAIN_TIMEOUT_MS)?;
    if drain_timeout_ms > MAX_DRAIN_TIMEOUT_MS {
        return Err(usage_error(format!(
            "--drain-timeout-ms {} exceeds the {} ms limit",
            drain_timeout_ms, MAX_DRAIN_TIMEOUT_MS
        )));
    }
    let mut config = ServeConfig::new(bind, root);
    config.token = token;
    config.admin_token = admin_token;
    config.read_only = flags.has("read-only");
    config.max_body_bytes = max_body_bytes;
    config.max_connections = max_connections;
    config.request_timeout_ms = request_timeout_ms;
    config.response_timeout_ms = response_timeout_ms;
    config.drain_timeout_ms = drain_timeout_ms;
    server::serve(config)
}

fn cmd_publish(args: &[String]) -> Result<()> {
    let usage = "themis-registry publish";
    let flags = parse_flags(
        args,
        &["registry", "package", "token", "timeout-ms"],
        &[],
        usage,
    )?;
    let package_dir = PathBuf::from(required(&flags, "package", usage)?);
    let (client, token) = registry(&flags)?;
    let (blob, bytes, _blob_hash) = PackageBlob::from_package_dir(&package_dir)?;
    let response = client.publish(&blob, &bytes, token.as_deref())?;
    print_json(&response)
}

fn write_package_dir(out: &Path, blob: &PackageBlob) -> Result<()> {
    if out.exists() {
        if !out.is_dir() {
            return Err(RegistryError::new(
                REG_ERR_IO,
                format!(
                    "output path {} exists and is not a directory",
                    out.display()
                ),
            ));
        }
        let mut entries = fs::read_dir(out).map_err(|e| {
            RegistryError::new(
                REG_ERR_IO,
                format!("cannot read output directory {}: {}", out.display(), e),
            )
        })?;
        if entries.next().is_some() {
            return Err(RegistryError::new(
                REG_ERR_IO,
                format!("output directory {} is not empty", out.display()),
            ));
        }
    }
    fs::create_dir_all(out).map_err(|e| {
        RegistryError::new(
            REG_ERR_IO,
            format!("cannot create output directory {}: {}", out.display(), e),
        )
    })?;
    let manifest_bytes = blob.manifest_bytes()?;
    fs::write(out.join(MANIFEST_FILE), &manifest_bytes).map_err(|e| {
        RegistryError::new(
            REG_ERR_IO,
            format!("cannot write manifest {}: {}", out.display(), e),
        )
    })?;
    for (path, bytes) in &blob.files {
        let target = out.join(path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                RegistryError::new(
                    REG_ERR_IO,
                    format!("cannot create directory {}: {}", parent.display(), e),
                )
            })?;
        }
        fs::write(&target, bytes).map_err(|e| {
            RegistryError::new(
                REG_ERR_IO,
                format!("cannot write {}: {}", target.display(), e),
            )
        })?;
    }
    if let Some(provenance) = blob.provenance_bytes()? {
        fs::write(out.join(PROVENANCE_FILE), &provenance).map_err(|e| {
            RegistryError::new(
                REG_ERR_IO,
                format!("cannot write provenance into {}: {}", out.display(), e),
            )
        })?;
    }
    let recomputed = package_content_hash(out).map_err(RegistryError::from_pkg)?;
    if recomputed != blob.content_hash {
        return Err(RegistryError::new(
            REG_ERR_HASH_MISMATCH,
            format!(
                "written content hash {} != package content_hash {}",
                recomputed.locator(),
                blob.content_hash.locator()
            ),
        ));
    }
    Ok(())
}

fn warn_yanked(name: &str, version: &str, reason: Option<&str>) {
    match reason {
        Some(reason) => eprintln!(
            "warning[{}]: package {}@{} is yanked: {}",
            REG_WARN_YANKED, name, version, reason
        ),
        None => eprintln!(
            "warning[{}]: package {}@{} is yanked",
            REG_WARN_YANKED, name, version
        ),
    }
}

fn cmd_fetch(args: &[String]) -> Result<()> {
    let usage = "themis-registry fetch";
    let flags = parse_flags(
        args,
        &["registry", "name", "version", "out", "timeout-ms"],
        &[],
        usage,
    )?;
    let name = required(&flags, "name", usage)?;
    let version = required(&flags, "version", usage)?;
    let out = PathBuf::from(required(&flags, "out", usage)?);
    let (client, _token) = registry(&flags)?;
    let (record, blob, _bytes) = client.fetch_verified(&name, &version)?;
    let parsed = parse_package_record(&record, Some((&name, &version)))?;
    write_package_dir(&out, &blob)?;
    if parsed.yanked {
        warn_yanked(&name, &version, parsed.yank_reason.as_deref());
    }
    print_json(&record)
}

fn cmd_verify(args: &[String]) -> Result<()> {
    let usage = "themis-registry verify";
    let flags = parse_flags(
        args,
        &["registry", "name", "version", "timeout-ms"],
        &[],
        usage,
    )?;
    let name = required(&flags, "name", usage)?;
    let (client, _token) = registry(&flags)?;
    match flags.one("version") {
        Some(version) => {
            let (record, _blob, _bytes) = client.fetch_verified(&name, version)?;
            let parsed = parse_package_record(&record, Some((&name, version)))?;
            if parsed.yanked {
                warn_yanked(&name, version, parsed.yank_reason.as_deref());
            }
            print_json(&record)
        }
        None => {
            let list = client.package_list(&name)?;
            let versions = list
                .get("versions")
                .and_then(Value::as_array)
                .ok_or_else(|| {
                    RegistryError::new(
                        crate::error::REG_ERR_PROTOCOL,
                        "registry package list has no versions array",
                    )
                })?;
            let mut version_texts = Vec::new();
            for item in versions {
                let text = item.get("version").and_then(Value::as_str).ok_or_else(|| {
                    RegistryError::new(
                        crate::error::REG_ERR_PROTOCOL,
                        "registry package list version entry has no version string",
                    )
                })?;
                let parsed_version = Version::parse(text).map_err(|_| {
                    RegistryError::new(
                        crate::error::REG_ERR_PROTOCOL,
                        format!(
                            "registry package list version '{}' is not numeric SemVer",
                            text
                        ),
                    )
                })?;
                version_texts.push(parsed_version.to_text());
            }
            if version_texts.is_empty() {
                return Err(RegistryError::new(
                    crate::error::REG_ERR_PROTOCOL,
                    "registry package list is empty",
                ));
            }
            for version in version_texts {
                let (record, _blob, _bytes) = client.fetch_verified(&name, &version)?;
                let parsed = parse_package_record(&record, Some((&name, &version)))?;
                if parsed.yanked {
                    warn_yanked(&name, &version, parsed.yank_reason.as_deref());
                }
                print_json(&record)?;
            }
            Ok(())
        }
    }
}

fn cmd_yank(args: &[String]) -> Result<()> {
    let usage = "themis-registry yank";
    let flags = parse_flags(
        args,
        &[
            "registry",
            "name",
            "version",
            "reason",
            "source-revision",
            "token",
            "timeout-ms",
        ],
        &[],
        usage,
    )?;
    let name = required(&flags, "name", usage)?;
    let version = required(&flags, "version", usage)?;
    let reason = required(&flags, "reason", usage)?;
    let source_revision = flags.one("source-revision").map(str::to_string);
    let (client, token) = registry(&flags)?;
    let response = client.yank(
        &name,
        &version,
        &reason,
        source_revision.as_deref(),
        token.as_deref(),
    )?;
    print_json(&response)
}

fn cmd_list(args: &[String]) -> Result<()> {
    let usage = "themis-registry list";
    let flags = parse_flags(args, &["registry", "timeout-ms"], &[], usage)?;
    let (client, _token) = registry(&flags)?;
    let value = client.list()?;
    print_json(&value)
}

fn cmd_info(args: &[String]) -> Result<()> {
    let usage = "themis-registry info";
    let flags = parse_flags(
        args,
        &["registry", "name", "version", "timeout-ms"],
        &[],
        usage,
    )?;
    let name = required(&flags, "name", usage)?;
    let (client, _token) = registry(&flags)?;
    let value = match flags.one("version") {
        Some(version) => {
            let record = client.package(&name, version)?;
            parse_package_record(&record, Some((&name, version)))?;
            record
        }
        None => client.package_list(&name)?,
    };
    print_json(&value)
}

fn cmd_health(args: &[String]) -> Result<()> {
    let usage = "themis-registry health";
    let flags = parse_flags(args, &["registry", "timeout-ms"], &[], usage)?;
    let (client, _token) = registry(&flags)?;
    let value = client.health()?;
    print_json(&value)
}

fn cmd_shutdown(args: &[String]) -> Result<()> {
    let usage = "themis-registry shutdown";
    let flags = parse_flags(args, &["registry", "admin-token", "timeout-ms"], &[], usage)?;
    let admin_token = optional_token(&flags, "admin-token")?
        .ok_or_else(|| usage_error(format!("--admin-token is required (usage: {})", usage)))?;
    let (client, _token) = registry(&flags)?;
    let value = client.shutdown(&admin_token)?;
    print_json(&value)
}

fn run_inner(args: &[String]) -> Result<()> {
    if args.is_empty() || args[0] == "--help" || args[0] == "-h" {
        print!("{}", USAGE);
        return Ok(());
    }
    match args[0].as_str() {
        "serve" => cmd_serve(&args[1..]),
        "publish" => cmd_publish(&args[1..]),
        "fetch" => cmd_fetch(&args[1..]),
        "verify" => cmd_verify(&args[1..]),
        "yank" => cmd_yank(&args[1..]),
        "list" => cmd_list(&args[1..]),
        "info" => cmd_info(&args[1..]),
        "health" => cmd_health(&args[1..]),
        "shutdown" => cmd_shutdown(&args[1..]),
        other => Err(usage_error(format!(
            "unknown command '{}' (usage: themis-registry serve|publish|fetch|verify|yank|list|info|health|shutdown)",
            other
        ))),
    }
}

/// Run the CLI and return the process exit code.
pub fn run(args: &[String]) -> i32 {
    match run_inner(args) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("{}", error);
            if error.is_usage() {
                2
            } else {
                1
            }
        }
    }
}

/// Canonical bytes of a run record, exposed for tests.
pub fn record_bytes(value: &Value) -> Result<Vec<u8>> {
    canonical(value)
}

/// Record kind constant re-exported for tests.
pub const RECORD_SCHEMA_VERSION: &str = SCHEMA_VERSION;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_reject_unknown_and_missing_values() {
        let error = parse_flags(&["--bogus".to_string()], &[], &[], "test").unwrap_err();
        assert!(error.is_usage());
        let error = parse_flags(&["--root".to_string()], &["root"], &[], "test").unwrap_err();
        assert!(error.is_usage());
        let flags = parse_flags(
            &["--root=/tmp/x".to_string(), "--read-only".to_string()],
            &["root"],
            &["read-only"],
            "test",
        )
        .unwrap();
        assert_eq!(flags.one("root"), Some("/tmp/x"));
        assert!(flags.has("read-only"));
        let error = parse_flags(
            &["--read-only=yes".to_string()],
            &[],
            &["read-only"],
            "test",
        )
        .unwrap_err();
        assert!(error.is_usage());
    }

    #[test]
    fn unknown_command_is_usage() {
        assert_eq!(run(&["bogus".to_string()]), 2);
        assert_eq!(run(&["--help".to_string()]), 0);
    }

    #[test]
    fn max_connections_flag_is_bounded() {
        let base = [
            "serve".to_string(),
            "--root".to_string(),
            "/tmp/themis-registry-flag-test".to_string(),
            "--bind".to_string(),
            "127.0.0.1:0".to_string(),
            "--max-connections".to_string(),
        ];
        let mut zero = base.to_vec();
        zero.push("0".to_string());
        assert_eq!(run(&zero), 2);
        let mut too_large = base.to_vec();
        too_large.push("4097".to_string());
        assert_eq!(run(&too_large), 2);
        let mut not_a_number = base.to_vec();
        not_a_number.push("many".to_string());
        assert_eq!(run(&not_a_number), 2);
    }

    #[test]
    fn response_timeout_flag_is_bounded() {
        let base = [
            "serve".to_string(),
            "--root".to_string(),
            "/tmp/themis-registry-flag-test".to_string(),
            "--bind".to_string(),
            "127.0.0.1:0".to_string(),
            "--response-timeout-ms".to_string(),
        ];
        let mut zero = base.to_vec();
        zero.push("0".to_string());
        assert_eq!(run(&zero), 2);
        let mut too_large = base.to_vec();
        too_large.push("3600001".to_string());
        assert_eq!(run(&too_large), 2);
    }
}
