// SPDX-License-Identifier: Apache-2.0
//! Closed error and warning code table of THEMIS-REG-001.

use themis_pkg::error::PkgError;

pub type Result<T> = std::result::Result<T, RegistryError>;

pub const REG_ERR_USAGE: &str = "REG-ERR-USAGE";
pub const REG_ERR_SCHEMA: &str = "REG-ERR-SCHEMA";
pub const REG_ERR_PATH_MISMATCH: &str = "REG-ERR-PATH-MISMATCH";
pub const REG_ERR_ALGORITHM: &str = "REG-ERR-ALGORITHM";
pub const REG_ERR_HASH_MISMATCH: &str = "REG-ERR-HASH-MISMATCH";
pub const REG_ERR_VERSION_EXISTS: &str = "REG-ERR-VERSION-EXISTS";
pub const REG_ERR_BLOB_IMMUTABLE: &str = "REG-ERR-BLOB-IMMUTABLE";
pub const REG_ERR_NOT_FOUND: &str = "REG-ERR-NOT-FOUND";
pub const REG_ERR_METHOD: &str = "REG-ERR-METHOD";
pub const REG_ERR_BODY_LIMIT: &str = "REG-ERR-BODY-LIMIT";
pub const REG_ERR_TIMEOUT: &str = "REG-ERR-TIMEOUT";
pub const REG_ERR_UNAUTHORIZED: &str = "REG-ERR-UNAUTHORIZED";
pub const REG_ERR_FORBIDDEN: &str = "REG-ERR-FORBIDDEN";
pub const REG_ERR_YANK_CONFLICT: &str = "REG-ERR-YANK-CONFLICT";
pub const REG_ERR_CONNECTION: &str = "REG-ERR-CONNECTION";
pub const REG_ERR_PROTOCOL: &str = "REG-ERR-PROTOCOL";
pub const REG_ERR_STORE: &str = "REG-ERR-STORE";
pub const REG_ERR_OVERLOADED: &str = "REG-ERR-OVERLOADED";
pub const REG_ERR_BIND: &str = "REG-ERR-BIND";
pub const REG_ERR_IO: &str = "REG-ERR-IO";
pub const REG_WARN_YANKED: &str = "REG-WARN-YANKED";

/// One deterministic registry error: a stable code, a deterministic message
/// and the HTTP status used when a server reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryError {
    pub code: String,
    pub message: String,
    pub status: u16,
}

impl RegistryError {
    pub fn new(code: &str, message: impl Into<String>) -> RegistryError {
        RegistryError {
            code: code.to_string(),
            message: message.into(),
            status: status_for(code),
        }
    }

    /// Wrap a local `themis-pkg` validation error unchanged. Local package
    /// validation surfaces the owning `PKG-ERR-*` codes of THEMIS-PKG-001.
    pub fn from_pkg(error: PkgError) -> RegistryError {
        let status = if error.code == themis_pkg::error::PKG_ERR_HASH_MISMATCH {
            422
        } else {
            400
        };
        RegistryError {
            code: error.code.to_string(),
            message: error.message,
            status,
        }
    }

    /// Translate a `themis-pkg` error raised while the server validates a
    /// request or stored record into the closed `REG-ERR-*` table.
    pub fn server_from_pkg(error: PkgError) -> RegistryError {
        if error.code == themis_pkg::error::PKG_ERR_HASH_MISMATCH {
            RegistryError::new(REG_ERR_HASH_MISMATCH, error.message)
        } else {
            RegistryError::new(REG_ERR_SCHEMA, error.message)
        }
    }

    pub fn is_usage(&self) -> bool {
        self.code == REG_ERR_USAGE
    }
}

impl std::fmt::Display for RegistryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "error[{}]: {}", self.code, self.message)
    }
}

impl std::error::Error for RegistryError {}

pub fn status_for(code: &str) -> u16 {
    match code {
        REG_ERR_SCHEMA | REG_ERR_PATH_MISMATCH | REG_ERR_ALGORITHM => 400,
        REG_ERR_UNAUTHORIZED => 401,
        REG_ERR_FORBIDDEN => 403,
        REG_ERR_NOT_FOUND => 404,
        REG_ERR_METHOD => 405,
        REG_ERR_TIMEOUT => 408,
        REG_ERR_VERSION_EXISTS | REG_ERR_BLOB_IMMUTABLE | REG_ERR_YANK_CONFLICT => 409,
        REG_ERR_BODY_LIMIT => 413,
        REG_ERR_HASH_MISMATCH => 422,
        REG_ERR_STORE => 500,
        REG_ERR_OVERLOADED => 503,
        _ => 0,
    }
}

pub fn code_text(code: &str, message: impl Into<String>) -> RegistryError {
    RegistryError::new(code, message)
}
