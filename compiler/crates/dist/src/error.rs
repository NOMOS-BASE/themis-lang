// SPDX-License-Identifier: Apache-2.0
//! Closed error code table of THEMIS-DIST-001.

pub type Result<T> = std::result::Result<T, DistError>;

pub const DIST_ERR_USAGE: &str = "DIST-ERR-USAGE";
pub const DIST_ERR_SCHEMA: &str = "DIST-ERR-SCHEMA";
pub const DIST_ERR_NOT_FOUND: &str = "DIST-ERR-NOT-FOUND";
pub const DIST_ERR_METHOD: &str = "DIST-ERR-METHOD";
pub const DIST_ERR_EXPORT_NOT_FOUND: &str = "DIST-ERR-EXPORT-NOT-FOUND";
pub const DIST_ERR_ARGS: &str = "DIST-ERR-ARGS";
pub const DIST_ERR_UNAUTHORIZED: &str = "DIST-ERR-UNAUTHORIZED";
pub const DIST_ERR_AUTHORITY: &str = "DIST-ERR-AUTHORITY";
pub const DIST_ERR_CAPABILITY_DENIED: &str = "DIST-ERR-CAPABILITY-DENIED";
pub const DIST_ERR_CAPABILITY_POLICY: &str = "DIST-ERR-CAPABILITY-POLICY";
pub const DIST_ERR_CONFIG: &str = "DIST-ERR-CONFIG";
pub const DIST_ERR_BIND: &str = "DIST-ERR-BIND";
pub const DIST_ERR_DUPLICATE_REQUEST: &str = "DIST-ERR-DUPLICATE-REQUEST";
pub const DIST_ERR_UNKNOWN_REQUEST: &str = "DIST-ERR-UNKNOWN-REQUEST";
pub const DIST_ERR_TIMEOUT: &str = "DIST-ERR-TIMEOUT";
pub const DIST_ERR_REQUEST_TIMEOUT: &str = "DIST-ERR-REQUEST-TIMEOUT";
pub const DIST_ERR_CLIENT_TIMEOUT: &str = "DIST-ERR-CLIENT-TIMEOUT";
pub const DIST_ERR_CANCELLED: &str = "DIST-ERR-CANCELLED";
pub const DIST_ERR_BODY_LIMIT: &str = "DIST-ERR-BODY-LIMIT";
pub const DIST_ERR_REMOTE: &str = "DIST-ERR-REMOTE";
pub const DIST_ERR_RESOURCE: &str = "DIST-ERR-RESOURCE";
pub const DIST_ERR_EXEC: &str = "DIST-ERR-EXEC";
pub const DIST_ERR_CONNECTION: &str = "DIST-ERR-CONNECTION";
pub const DIST_ERR_PROTOCOL: &str = "DIST-ERR-PROTOCOL";
pub const DIST_ERR_INTERNAL: &str = "DIST-ERR-INTERNAL";
pub const DIST_ERR_OVERLOADED: &str = "DIST-ERR-OVERLOADED";

/// One deterministic runtime error: stable code, deterministic message and the
/// HTTP status used when the node reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DistError {
    pub code: String,
    pub message: String,
    pub status: u16,
}

impl DistError {
    pub fn new(code: &str, message: impl Into<String>) -> DistError {
        DistError {
            code: code.to_string(),
            message: message.into(),
            status: status_for(code),
        }
    }

    /// Rebuild an error carried by a node error record.
    pub fn remote(code: &str, message: impl Into<String>, status: u16) -> DistError {
        DistError {
            code: code.to_string(),
            message: message.into(),
            status,
        }
    }

    pub fn is_usage(&self) -> bool {
        self.code == DIST_ERR_USAGE
    }
}

impl std::fmt::Display for DistError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "error[{}]: {}", self.code, self.message)
    }
}

impl std::error::Error for DistError {}

pub fn status_for(code: &str) -> u16 {
    match code {
        DIST_ERR_SCHEMA | DIST_ERR_ARGS => 400,
        DIST_ERR_UNAUTHORIZED => 401,
        DIST_ERR_AUTHORITY | DIST_ERR_CAPABILITY_DENIED => 403,
        DIST_ERR_NOT_FOUND | DIST_ERR_EXPORT_NOT_FOUND | DIST_ERR_UNKNOWN_REQUEST => 404,
        DIST_ERR_METHOD => 405,
        DIST_ERR_TIMEOUT | DIST_ERR_REQUEST_TIMEOUT => 408,
        DIST_ERR_DUPLICATE_REQUEST | DIST_ERR_CANCELLED => 409,
        DIST_ERR_BODY_LIMIT => 413,
        DIST_ERR_REMOTE | DIST_ERR_RESOURCE | DIST_ERR_EXEC => 422,
        DIST_ERR_INTERNAL => 500,
        DIST_ERR_OVERLOADED => 503,
        _ => 0,
    }
}
