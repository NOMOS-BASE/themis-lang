#![forbid(unsafe_code)]

//! Standard-library QA harness library: metadata checks, descriptor
//! validation, object launchers and runtime LOAD projections.

pub mod compose;
pub mod descriptor;
pub mod escape;
pub mod launcher;
pub mod metadata;
pub mod modes;
pub mod runtime_load;
pub mod runtime_real;
pub mod schema;
pub mod specindex;

use themis_tir::Value;

pub const USAGE: &str = "usage: stdlib-qa-harness <mode> [options]
modes:
  --self-check
  self-check
  meta --object <file.o> [--json]
  load01 --expected <expected.json> --module-object <module.o> --spec-index <json>
  call --expected <expected.json> --repo-root <dir> --spec-index <json> [--themis-build <bin>] [--work-dir <dir>] [--host-bindings <path>]
  check --expected <expected.json> --repo-root <dir> --spec-index <json> [--themis-check <bin>] [--tir-verify <bin>] [--themis-build <bin>] [--themis-lower <bin>] [--work-dir <dir>] [--host-bindings <path>]
  load --expected <expected.json> --module-object <module.o> --spec-index <json> [--tir <tir.json>] [--work-dir <dir>]
  load05 --expected <expected.json> --repo-root <dir> [--tir-verify <bin>] [--spec-index <json>]";

#[derive(Debug, Clone)]
pub struct Check {
    pub name: String,
    pub ok: bool,
    pub detail: String,
}

impl Check {
    pub fn new(name: impl Into<String>, ok: bool, detail: impl Into<String>) -> Check {
        Check {
            name: name.into(),
            ok,
            detail: detail.into(),
        }
    }

    pub fn to_value(&self) -> Value {
        let mut map = std::collections::BTreeMap::new();
        map.insert("name".to_string(), Value::String(self.name.clone()));
        map.insert("ok".to_string(), Value::Bool(self.ok));
        map.insert("detail".to_string(), Value::String(self.detail.clone()));
        Value::Object(map)
    }
}
