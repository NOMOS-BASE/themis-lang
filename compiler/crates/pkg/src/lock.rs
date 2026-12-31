use std::path::Path;

use themis_tir::{parse_json_strict, Value};

use crate::digest::Digest;
use crate::error::{schema, Result};
use crate::json_util::{canonical, check_closed, is_ascii_non_empty, need_str, need_value, obj};
use crate::manifest::{validate_package_name, Manifest, Source};
use crate::semver::Version;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YankStatus {
    Current,
    Yanked,
}

impl YankStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            YankStatus::Current => "current",
            YankStatus::Yanked => "yanked",
        }
    }

    pub fn parse(text: &str) -> Result<YankStatus> {
        match text {
            "current" => Ok(YankStatus::Current),
            "yanked" => Ok(YankStatus::Yanked),
            _ => Err(schema(format!("unknown yank_status '{}'", text))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildProfile {
    Release,
    Development,
}

impl BuildProfile {
    pub fn as_str(self) -> &'static str {
        match self {
            BuildProfile::Release => "release",
            BuildProfile::Development => "development",
        }
    }

    pub fn parse(text: &str) -> Result<BuildProfile> {
        match text {
            "release" => Ok(BuildProfile::Release),
            "development" => Ok(BuildProfile::Development),
            _ => Err(schema(format!("unknown build_profile '{}'", text))),
        }
    }
}

pub const RESOLVER_IDENTITY: &str = "themis-pkg-resolver";
pub const RESOLVER_VERSION: &str = "0.1.0";
pub const RESOLVER_POLICY: &str = "mvs";
pub const RESOLVER_TIE_BREAK: &str = "max-lower-bound-smallest-available-ascending-name";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    pub name: String,
    pub version: Version,
    pub content_hash: Digest,
    pub source: Source,
    pub yank_status: YankStatus,
}

impl Pin {
    pub fn to_value(&self) -> Value {
        obj(vec![
            ("name", Value::String(self.name.clone())),
            ("version", Value::String(self.version.to_text())),
            ("content_hash", self.content_hash.to_value()),
            ("source", self.source.to_value()),
            (
                "yank_status",
                Value::String(self.yank_status.as_str().to_string()),
            ),
        ])
    }

    pub fn parse(v: &Value, ctx: &str) -> Result<Pin> {
        check_closed(
            v,
            &["name", "version", "content_hash", "source", "yank_status"],
            ctx,
        )?;
        let name = need_str(v, "name", ctx)?.to_string();
        validate_package_name(&name)?;
        let version = Version::parse(need_str(v, "version", ctx)?)?;
        let content_hash = Digest::parse(
            need_value(v, "content_hash", ctx)?,
            &format!("{}.content_hash", ctx),
        )?;
        let source = Source::parse(need_value(v, "source", ctx)?, &format!("{}.source", ctx))?;
        let yank_status = YankStatus::parse(need_str(v, "yank_status", ctx)?)?;
        Ok(Pin {
            name,
            version,
            content_hash,
            source,
            yank_status,
        })
    }
}

pub fn make_pin_value(
    name: &str,
    version: Version,
    content_hash: Digest,
    source: Source,
    yank_status: YankStatus,
) -> Value {
    Pin {
        name: name.to_string(),
        version,
        content_hash,
        source,
        yank_status,
    }
    .to_value()
}

#[derive(Debug, Clone)]
pub struct LockRecord {
    pub value: Value,
    pub pins: Vec<Pin>,
    pub profile: BuildProfile,
}

impl LockRecord {
    pub fn parse_bytes(bytes: &[u8]) -> Result<LockRecord> {
        let value =
            parse_json_strict(bytes).map_err(|e| schema(format!("lock JSON error: {}", e)))?;
        let canonical_bytes = canonical(&value)?;
        if canonical_bytes.as_slice() != bytes {
            return Err(schema(
                "lock file bytes are not the canonical form of the record",
            ));
        }
        LockRecord::parse_value(value)
    }

    pub fn from_file(path: &Path) -> Result<LockRecord> {
        let basename = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if basename != "themis.lock.json" {
            return Err(schema(format!(
                "lock file must be named themis.lock.json, got '{}'",
                basename
            )));
        }
        let bytes = std::fs::read(path)
            .map_err(|e| schema(format!("cannot read lock {}: {}", path.display(), e)))?;
        LockRecord::parse_bytes(&bytes)
    }

    pub fn parse_value(value: Value) -> Result<LockRecord> {
        let ctx = "lock";
        check_closed(
            &value,
            &[
                "schema_version",
                "record_kind",
                "root",
                "resolver",
                "source_revision",
                "build_profile",
                "pins",
                "attestation",
            ],
            ctx,
        )?;
        let schema_version = need_str(&value, "schema_version", ctx)?;
        if schema_version != "1.0" {
            return Err(schema(format!(
                "lock: unsupported schema_version '{}'",
                schema_version
            )));
        }
        let record_kind = need_str(&value, "record_kind", ctx)?;
        if record_kind != "package_lock" {
            return Err(schema("lock: record_kind must be 'package_lock'"));
        }
        let root = need_value(&value, "root", ctx)?;
        check_closed(root, &["name", "version", "manifest_hash"], "lock.root")?;
        let root_name = need_str(root, "name", "lock.root")?;
        validate_package_name(root_name)?;
        Version::parse(need_str(root, "version", "lock.root")?)?;
        Digest::parse(
            need_value(root, "manifest_hash", "lock.root")?,
            "lock.root.manifest_hash",
        )?;
        let resolver = need_value(&value, "resolver", ctx)?;
        check_closed(
            resolver,
            &["identity", "version", "policy", "tie_break"],
            "lock.resolver",
        )?;
        let identity = need_str(resolver, "identity", "lock.resolver")?;
        if !is_ascii_non_empty(identity) {
            return Err(schema("lock.resolver.identity must be non-empty ASCII"));
        }
        let resolver_version = need_str(resolver, "version", "lock.resolver")?;
        if !is_ascii_non_empty(resolver_version) {
            return Err(schema("lock.resolver.version must be non-empty ASCII"));
        }
        let policy = need_str(resolver, "policy", "lock.resolver")?;
        if policy != RESOLVER_POLICY {
            return Err(schema(format!(
                "lock.resolver.policy must be '{}'",
                RESOLVER_POLICY
            )));
        }
        let tie_break = need_str(resolver, "tie_break", "lock.resolver")?;
        if tie_break != RESOLVER_TIE_BREAK {
            return Err(schema(format!(
                "lock.resolver.tie_break must be '{}'",
                RESOLVER_TIE_BREAK
            )));
        }
        let source_revision = need_str(&value, "source_revision", ctx)?;
        if !is_ascii_non_empty(source_revision) {
            return Err(schema("lock.source_revision must be non-empty ASCII"));
        }
        let profile = BuildProfile::parse(need_str(&value, "build_profile", ctx)?)?;
        let items = need_value(&value, "pins", ctx)?
            .as_array()
            .ok_or_else(|| schema("lock: pins must be an array"))?;
        let mut pins = Vec::with_capacity(items.len());
        let mut previous: Option<String> = None;
        for (index, item) in items.iter().enumerate() {
            let pin = Pin::parse(item, &format!("lock.pins[{}]", index))?;
            if let Some(prev) = &previous {
                if prev.as_bytes() >= pin.name.as_bytes() {
                    return Err(schema(
                        "lock: pins must be sorted strictly ascending by name with no duplicates",
                    ));
                }
            }
            previous = Some(pin.name.clone());
            pins.push(pin);
        }
        let attestation = need_value(&value, "attestation", ctx)?;
        if !matches!(attestation, Value::Null) {
            return Err(schema("lock: attestation must be null in schema 1.0"));
        }
        Ok(LockRecord {
            value,
            pins,
            profile,
        })
    }

    pub fn to_canonical_bytes(&self) -> Result<Vec<u8>> {
        canonical(&self.value)
    }

    pub fn hash(&self) -> Result<Digest> {
        Ok(Digest::sha256(&self.to_canonical_bytes()?))
    }

    pub fn root_name(&self) -> &str {
        self.value
            .get("root")
            .and_then(|r| r.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("")
    }

    pub fn root_version(&self) -> Result<Version> {
        let root = need_value(&self.value, "root", "lock")?;
        Version::parse(need_str(root, "version", "lock.root")?)
    }

    pub fn root_manifest_hash(&self) -> Result<Digest> {
        let root = need_value(&self.value, "root", "lock")?;
        Digest::parse(
            need_value(root, "manifest_hash", "lock.root")?,
            "lock.root.manifest_hash",
        )
    }

    pub fn source_revision(&self) -> &str {
        self.value
            .get("source_revision")
            .and_then(Value::as_str)
            .unwrap_or("")
    }

    pub fn build_profile(&self) -> BuildProfile {
        self.profile
    }

    pub fn pins(&self) -> &[Pin] {
        &self.pins
    }

    pub fn resolver(&self) -> Result<(String, String)> {
        let resolver = need_value(&self.value, "resolver", "lock")?;
        let identity = need_str(resolver, "identity", "lock.resolver")?.to_string();
        let version = need_str(resolver, "version", "lock.resolver")?.to_string();
        Ok((identity, version))
    }
}

pub fn build_lock_value(root: &Manifest, profile: BuildProfile, pins: &[Pin]) -> Result<Value> {
    let mut sorted: Vec<&Pin> = pins.iter().collect();
    sorted.sort_by(|a, b| a.name.as_bytes().cmp(b.name.as_bytes()));
    for pair in sorted.windows(2) {
        if pair[0].name == pair[1].name {
            return Err(schema("lock: duplicate pin name"));
        }
    }
    let pin_values: Vec<Value> = sorted.iter().map(|pin| pin.to_value()).collect();
    let value = obj(vec![
        ("schema_version", Value::String("1.0".to_string())),
        ("record_kind", Value::String("package_lock".to_string())),
        (
            "root",
            obj(vec![
                ("name", Value::String(root.name().to_string())),
                ("version", Value::String(root.version()?.to_text())),
                ("manifest_hash", root.body_hash()?.to_value()),
            ]),
        ),
        (
            "resolver",
            obj(vec![
                ("identity", Value::String(RESOLVER_IDENTITY.to_string())),
                ("version", Value::String(RESOLVER_VERSION.to_string())),
                ("policy", Value::String(RESOLVER_POLICY.to_string())),
                ("tie_break", Value::String(RESOLVER_TIE_BREAK.to_string())),
            ]),
        ),
        (
            "source_revision",
            Value::String(root.source_revision().to_string()),
        ),
        ("build_profile", Value::String(profile.as_str().to_string())),
        ("pins", Value::Array(pin_values)),
        ("attestation", Value::Null),
    ]);
    LockRecord::parse_value(value.clone())?;
    Ok(value)
}
