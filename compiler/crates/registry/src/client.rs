// SPDX-License-Identifier: Apache-2.0
//! Registry HTTP client used by the `themis-registry` CLI and tests.
//!
//! The client dials loopback only, verifies SHA-256 blob integrity and the
//! THEMIS-PKG-001 content hash of every fetched package, and maps non-2xx
//! registry error records back to deterministic `REG-ERR-*` errors.

use std::time::Duration;

use themis_pkg::digest::Digest;
use themis_pkg::manifest::validate_package_name;
use themis_pkg::semver::Version;
use themis_tir::Value;

use crate::blob::PackageBlob;
use crate::digest::{require_sha256, sha256_digest};
use crate::error::{
    RegistryError, Result, REG_ERR_HASH_MISMATCH, REG_ERR_PROTOCOL, REG_ERR_SCHEMA, REG_ERR_USAGE,
};
use crate::http::{self, ClientTarget};
use crate::json::{
    canonical, check_closed, is_ascii_non_empty, is_lower_hex_64, need_str, need_value, obj,
    parse_json,
};
use crate::records::{
    PACKAGE_RECORD_KIND, PUBLISH_RESULT_RECORD_KIND, SCHEMA_VERSION, YANK_RESULT_RECORD_KIND,
};

#[derive(Debug, Clone)]
pub struct RegistryClient {
    target: ClientTarget,
    timeout: Duration,
}

fn protocol_error(message: impl Into<String>) -> RegistryError {
    RegistryError::new(REG_ERR_PROTOCOL, message)
}

fn usage_error(message: impl Into<String>) -> RegistryError {
    RegistryError::new(REG_ERR_USAGE, message)
}

/// Validate a package name before it is interpolated into a request target.
/// The server validates too; validating here keeps a malformed CLI argument or
/// a malicious package-list response from injecting CRLF, `/` or `?` into the
/// request line of a follow-up request.
fn validate_target_name(name: &str) -> Result<()> {
    validate_package_name(name).map_err(|e| {
        RegistryError::new(
            REG_ERR_SCHEMA,
            format!("invalid package name '{}': {}", name, e.message),
        )
    })
}

/// Validate a numeric SemVer before it is interpolated into a request target.
fn validate_target_version(version: &str) -> Result<()> {
    Version::parse(version).map(|_| ()).map_err(|e| {
        RegistryError::new(
            REG_ERR_SCHEMA,
            format!("invalid package version '{}': {}", version, e.message),
        )
    })
}

fn parse_error_body(status: u16, body: &[u8]) -> RegistryError {
    if let Ok(value) = parse_json(body) {
        let record_kind = value.get("record_kind").and_then(Value::as_str);
        let code = value.get("code").and_then(Value::as_str);
        let message = value.get("message").and_then(Value::as_str);
        if record_kind == Some(crate::records::ERROR_RECORD_KIND) {
            if let (Some(code), Some(message)) = (code, message) {
                if is_ascii_non_empty(code) {
                    return RegistryError {
                        code: code.to_string(),
                        message: message.to_string(),
                        status,
                    };
                }
            }
        }
    }
    protocol_error(format!(
        "registry returned HTTP status {} with an unrecognized error body",
        status
    ))
}

impl RegistryClient {
    /// Build a client from a loopback base URL (`http://127.0.0.1:PORT`).
    pub fn new(url: &str, timeout_ms: u64) -> Result<RegistryClient> {
        let target = http::parse_base_url(url)?;
        if timeout_ms == 0 {
            return Err(usage_error("timeout-ms must be at least 1"));
        }
        Ok(RegistryClient {
            target,
            timeout: Duration::from_millis(timeout_ms),
        })
    }

    pub fn target(&self) -> &ClientTarget {
        &self.target
    }

    pub fn timeout(&self) -> Duration {
        self.timeout
    }

    fn request_raw(
        &self,
        method: &str,
        path: &str,
        body: &[u8],
        bearer: Option<&str>,
    ) -> Result<(u16, Vec<u8>)> {
        http::request(&self.target, method, path, body, bearer, self.timeout)
    }

    fn request_json(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
        bearer: Option<&str>,
    ) -> Result<Value> {
        let encoded = match body {
            Some(value) => canonical(value)?,
            None => Vec::new(),
        };
        let (status, response) = self.request_raw(method, path, &encoded, bearer)?;
        if status >= 400 {
            return Err(parse_error_body(status, &response));
        }
        if !(200..300).contains(&status) {
            return Err(protocol_error(format!(
                "registry returned unexpected HTTP status {} for {} {}",
                status, method, path
            )));
        }
        parse_json(&response).map_err(|e| {
            protocol_error(format!(
                "registry response for {} {} is not valid JSON: {}",
                method, path, e.message
            ))
        })
    }

    pub fn health(&self) -> Result<Value> {
        self.request_json("GET", "/v1/health", None, None)
    }

    pub fn list(&self) -> Result<Value> {
        self.request_json("GET", "/v1/packages", None, None)
    }

    pub fn package_list(&self, name: &str) -> Result<Value> {
        validate_target_name(name)?;
        self.request_json("GET", &format!("/v1/packages/{}", name), None, None)
    }

    pub fn package(&self, name: &str, version: &str) -> Result<Value> {
        validate_target_name(name)?;
        validate_target_version(version)?;
        self.request_json(
            "GET",
            &format!("/v1/packages/{}/{}", name, version),
            None,
            None,
        )
    }

    /// Fetch a raw blob by its SHA-256 blob digest and verify its bytes.
    pub fn blob(&self, digest: &Digest) -> Result<Vec<u8>> {
        require_sha256(digest, "blob_hash")?;
        if !is_lower_hex_64(&digest.digest) {
            return Err(RegistryError::new(
                REG_ERR_SCHEMA,
                "blob digest must be 64 lowercase hex characters",
            ));
        }
        let path = format!("/v1/blobs/sha-256/{}", digest.digest);
        let (status, body) = self.request_raw("GET", &path, &[], None)?;
        if status >= 400 {
            return Err(parse_error_body(status, &body));
        }
        if !(200..300).contains(&status) {
            return Err(protocol_error(format!(
                "registry returned unexpected HTTP status {} for blob {}",
                status,
                digest.locator()
            )));
        }
        let computed = sha256_digest(&body);
        if computed != *digest {
            return Err(RegistryError::new(
                REG_ERR_HASH_MISMATCH,
                format!(
                    "fetched blob {} hashes to {}, not to its requested digest",
                    digest.locator(),
                    computed.locator()
                ),
            ));
        }
        Ok(body)
    }

    /// Fetch and verify one package version: the package record, the blob
    /// bytes and the parsed blob. The SHA-256 blob digest, the manifest
    /// content hash, the file content hash and the provenance binding are all
    /// verified locally.
    pub fn fetch_verified(
        &self,
        name: &str,
        version: &str,
    ) -> Result<(Value, PackageBlob, Vec<u8>)> {
        validate_target_name(name)?;
        validate_target_version(version)?;
        let record = self.package(name, version)?;
        let parsed = parse_package_record(&record, Some((name, version)))?;
        let blob_bytes = self.blob(&parsed.blob_hash)?;
        let value = parse_json(&blob_bytes).map_err(|e| {
            protocol_error(format!("fetched blob is not valid JSON: {}", e.message))
        })?;
        let blob = PackageBlob::parse_value(value)?;
        if blob.name != name || blob.version != version {
            return Err(RegistryError::new(
                REG_ERR_HASH_MISMATCH,
                format!(
                    "fetched blob names {}@{} but {}@{} was requested",
                    blob.name, blob.version, name, version
                ),
            ));
        }
        if blob.content_hash != parsed.content_hash {
            return Err(RegistryError::new(
                REG_ERR_HASH_MISMATCH,
                format!(
                    "fetched blob content_hash {} != package record content_hash {}",
                    blob.content_hash.locator(),
                    parsed.content_hash.locator()
                ),
            ));
        }
        if blob.manifest_bytes()? != canonical(&parsed.manifest)? {
            return Err(RegistryError::new(
                REG_ERR_HASH_MISMATCH,
                "package record manifest differs from the manifest embedded in the blob",
            ));
        }
        let canonical_blob = blob.canonical_bytes()?;
        if canonical_blob != blob_bytes {
            return Err(RegistryError::new(
                REG_ERR_HASH_MISMATCH,
                "fetched blob bytes are not the canonical JCS form of the blob record",
            ));
        }
        Ok((record, blob, blob_bytes))
    }

    /// Publish a canonical blob. The response package record must echo the
    /// content hash and blob hash computed locally.
    pub fn publish(
        &self,
        blob: &PackageBlob,
        blob_bytes: &[u8],
        bearer: Option<&str>,
    ) -> Result<Value> {
        self.publish_blob(blob, blob_bytes, bearer)
    }

    /// Publish a canonical blob (single request implementation).
    pub fn publish_blob(
        &self,
        blob: &PackageBlob,
        blob_bytes: &[u8],
        bearer: Option<&str>,
    ) -> Result<Value> {
        validate_target_name(&blob.name)?;
        validate_target_version(&blob.version)?;
        let blob_hash = sha256_digest(blob_bytes);
        let name = blob.name.clone();
        let version = blob.version.clone();
        let (status, body) = self.request_raw(
            "PUT",
            &format!("/v1/packages/{}/{}", name, version),
            blob_bytes,
            bearer,
        )?;
        if status >= 400 {
            return Err(parse_error_body(status, &body));
        }
        if !(200..300).contains(&status) {
            return Err(protocol_error(format!(
                "registry returned unexpected HTTP status {} for publish",
                status
            )));
        }
        let response = parse_json(&body).map_err(|e| {
            protocol_error(format!("publish response is not valid JSON: {}", e.message))
        })?;
        validate_publish_response(&response, blob, &blob_hash)
    }

    /// Yank a package version.
    pub fn yank(
        &self,
        name: &str,
        version: &str,
        reason: &str,
        source_revision: Option<&str>,
        bearer: Option<&str>,
    ) -> Result<Value> {
        validate_target_name(name)?;
        validate_target_version(version)?;
        let request = obj(vec![
            ("schema_version", Value::String(SCHEMA_VERSION.to_string())),
            (
                "record_kind",
                Value::String(crate::records::YANK_REQUEST_RECORD_KIND.to_string()),
            ),
            ("reason", Value::String(reason.to_string())),
            (
                "source_revision",
                match source_revision {
                    Some(text) => Value::String(text.to_string()),
                    None => Value::Null,
                },
            ),
        ]);
        let response = self.request_json(
            "POST",
            &format!("/v1/packages/{}/{}/yank", name, version),
            Some(&request),
            bearer,
        )?;
        validate_yank_response(&response, name, version)
    }

    /// Request a graceful server shutdown with the admin bearer token.
    pub fn shutdown(&self, admin_token: &str) -> Result<Value> {
        self.request_json("POST", "/v1/shutdown", None, Some(admin_token))
    }
}

/// Verified subset of a `themis.registry_package.v1` record.
#[derive(Debug, Clone)]
pub struct ParsedPackageRecord {
    pub name: String,
    pub version: String,
    pub content_hash: Digest,
    pub blob_hash: Digest,
    pub yanked: bool,
    pub yank_reason: Option<String>,
    pub manifest: Value,
}

pub fn parse_package_record(
    record: &Value,
    expected: Option<(&str, &str)>,
) -> Result<ParsedPackageRecord> {
    let ctx = "registry_package";
    check_closed(
        record,
        &[
            "schema_version",
            "record_kind",
            "name",
            "version",
            "content_hash",
            "blob_hash",
            "yanked",
            "yank_reason",
            "manifest",
        ],
        ctx,
    )
    .map_err(|e| protocol_error(e.message))?;
    let schema_version =
        need_str(record, "schema_version", ctx).map_err(|e| protocol_error(e.message))?;
    if schema_version != SCHEMA_VERSION {
        return Err(protocol_error(format!(
            "{}: unsupported schema_version '{}'",
            ctx, schema_version
        )));
    }
    let record_kind =
        need_str(record, "record_kind", ctx).map_err(|e| protocol_error(e.message))?;
    if record_kind != PACKAGE_RECORD_KIND {
        return Err(protocol_error(format!(
            "{}: record_kind must be '{}'",
            ctx, PACKAGE_RECORD_KIND
        )));
    }
    let name = need_str(record, "name", ctx)
        .map_err(|e| protocol_error(e.message))?
        .to_string();
    let version = need_str(record, "version", ctx)
        .map_err(|e| protocol_error(e.message))?
        .to_string();
    Version::parse(&version).map_err(RegistryError::server_from_pkg)?;
    if let Some((expected_name, expected_version)) = expected {
        if name != expected_name || version != expected_version {
            return Err(protocol_error(format!(
                "registry package record names {}@{} but {}@{} was requested",
                name, version, expected_name, expected_version
            )));
        }
    }
    let content_hash = Digest::parse(
        need_value(record, "content_hash", ctx).map_err(|e| protocol_error(e.message))?,
        "registry_package.content_hash",
    )
    .map_err(RegistryError::server_from_pkg)?;
    let blob_hash = Digest::parse(
        need_value(record, "blob_hash", ctx).map_err(|e| protocol_error(e.message))?,
        "registry_package.blob_hash",
    )
    .map_err(RegistryError::server_from_pkg)?;
    require_sha256(&content_hash, "registry_package.content_hash")?;
    require_sha256(&blob_hash, "registry_package.blob_hash")?;
    let yanked = need_value(record, "yanked", ctx)
        .map_err(|e| protocol_error(e.message))?
        .as_bool()
        .ok_or_else(|| protocol_error("registry_package: yanked must be a boolean"))?;
    let yank_reason =
        match need_value(record, "yank_reason", ctx).map_err(|e| protocol_error(e.message))? {
            Value::Null => None,
            Value::String(text) => Some(text.clone()),
            _ => {
                return Err(protocol_error(
                    "registry_package: yank_reason must be a string or null",
                ))
            }
        };
    let manifest = need_value(record, "manifest", ctx)
        .map_err(|e| protocol_error(e.message))?
        .clone();
    themis_pkg::manifest::Manifest::parse_value(manifest.clone())
        .map_err(RegistryError::server_from_pkg)?;
    Ok(ParsedPackageRecord {
        name,
        version,
        content_hash,
        blob_hash,
        yanked,
        yank_reason,
        manifest,
    })
}

fn validate_publish_response(
    response: &Value,
    blob: &PackageBlob,
    blob_hash: &Digest,
) -> Result<Value> {
    let ctx = "registry_publish_result";
    check_closed(
        response,
        &["schema_version", "record_kind", "created", "package"],
        ctx,
    )
    .map_err(|e| protocol_error(e.message))?;
    let schema_version =
        need_str(response, "schema_version", ctx).map_err(|e| protocol_error(e.message))?;
    if schema_version != SCHEMA_VERSION {
        return Err(protocol_error(format!(
            "{}: unsupported schema_version '{}'",
            ctx, schema_version
        )));
    }
    let record_kind =
        need_str(response, "record_kind", ctx).map_err(|e| protocol_error(e.message))?;
    if record_kind != PUBLISH_RESULT_RECORD_KIND {
        return Err(protocol_error(format!(
            "{}: record_kind must be '{}'",
            ctx, PUBLISH_RESULT_RECORD_KIND
        )));
    }
    need_value(response, "created", ctx)
        .map_err(|e| protocol_error(e.message))?
        .as_bool()
        .ok_or_else(|| protocol_error("registry_publish_result: created must be a boolean"))?;
    let package = need_value(response, "package", ctx).map_err(|e| protocol_error(e.message))?;
    let parsed = parse_package_record(package, Some((&blob.name, &blob.version)))?;
    if parsed.content_hash != blob.content_hash {
        return Err(RegistryError::new(
            REG_ERR_HASH_MISMATCH,
            format!(
                "publish response content_hash {} != local content_hash {}",
                parsed.content_hash.locator(),
                blob.content_hash.locator()
            ),
        ));
    }
    if parsed.blob_hash != *blob_hash {
        return Err(RegistryError::new(
            REG_ERR_HASH_MISMATCH,
            format!(
                "publish response blob_hash {} != local blob_hash {}",
                parsed.blob_hash.locator(),
                blob_hash.locator()
            ),
        ));
    }
    Ok(response.clone())
}

fn validate_yank_response(response: &Value, name: &str, version: &str) -> Result<Value> {
    let ctx = "registry_yank_result";
    check_closed(
        response,
        &["schema_version", "record_kind", "already_yanked", "package"],
        ctx,
    )
    .map_err(|e| protocol_error(e.message))?;
    let schema_version =
        need_str(response, "schema_version", ctx).map_err(|e| protocol_error(e.message))?;
    if schema_version != SCHEMA_VERSION {
        return Err(protocol_error(format!(
            "{}: unsupported schema_version '{}'",
            ctx, schema_version
        )));
    }
    let record_kind =
        need_str(response, "record_kind", ctx).map_err(|e| protocol_error(e.message))?;
    if record_kind != YANK_RESULT_RECORD_KIND {
        return Err(protocol_error(format!(
            "{}: record_kind must be '{}'",
            ctx, YANK_RESULT_RECORD_KIND
        )));
    }
    need_value(response, "already_yanked", ctx)
        .map_err(|e| protocol_error(e.message))?
        .as_bool()
        .ok_or_else(|| protocol_error("registry_yank_result: already_yanked must be a boolean"))?;
    let package = need_value(response, "package", ctx).map_err(|e| protocol_error(e.message))?;
    let parsed = parse_package_record(package, Some((name, version)))?;
    if !parsed.yanked {
        return Err(protocol_error(
            "registry_yank_result: package record is not marked yanked",
        ));
    }
    Ok(response.clone())
}

/// Build the yank request record for tests and callers that need it.
pub fn yank_request_value(reason: &str, source_revision: Option<&str>) -> Value {
    obj(vec![
        ("schema_version", Value::String(SCHEMA_VERSION.to_string())),
        (
            "record_kind",
            Value::String(crate::records::YANK_REQUEST_RECORD_KIND.to_string()),
        ),
        ("reason", Value::String(reason.to_string())),
        (
            "source_revision",
            match source_revision {
                Some(text) => Value::String(text.to_string()),
                None => Value::Null,
            },
        ),
    ])
}
