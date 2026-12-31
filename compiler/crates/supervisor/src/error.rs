//! Stable error codes used by the supervisor.

use std::fmt;

pub mod codes {
    pub const REVO_ERR_HEALTH_ECHO: &str = "REVO-ERR-HEALTH-ECHO";
    pub const REVO_ERR_RESTART_POLICY: &str = "REVO-ERR-RESTART-POLICY";
    pub const REVO_ERR_ARCHIVE: &str = "REVO-ERR-ARCHIVE";
    pub const REVO_ERR_DEPLOYMENT: &str = "REVO-ERR-DEPLOYMENT";
    pub const REVO_ERR_STALE: &str = "REVO-ERR-STALE";
    pub const REVO_ERR_MIGRATION_VALIDATION: &str = "REVO-ERR-MIGRATION-VALIDATION";
    pub const REVO_ERR_MIGRATION: &str = "REVO-ERR-MIGRATION";
    pub const BC_GEN_THIRD_LOAD: &str = "BC-GEN-THIRD-LOAD";
    /// Crate-level extension for a durable state store that is missing or
    /// unreadable during recovery (THEMIS-REVEVO-001 section 4.5 requires the
    /// store to be readable before recovery is complete; it assigns no code).
    pub const REVO_ERR_DURABLE_STATE: &str = "REVO-ERR-DURABLE-STATE";
    /// Crate-level extension for a malformed protocol message.
    pub const REVO_ERR_PROTOCOL: &str = "REVO-ERR-PROTOCOL";
    /// Crate-level extension for a worker process that cannot be spawned.
    pub const REVO_ERR_WORKER_SPAWN: &str = "REVO-ERR-WORKER-SPAWN";
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupervisorError {
    pub code: &'static str,
    pub message: String,
}

impl SupervisorError {
    pub fn new(code: &'static str, message: impl Into<String>) -> SupervisorError {
        SupervisorError {
            code,
            message: message.into(),
        }
    }

    pub fn restart_policy(message: impl Into<String>) -> SupervisorError {
        SupervisorError::new(codes::REVO_ERR_RESTART_POLICY, message)
    }

    pub fn archive(message: impl Into<String>) -> SupervisorError {
        SupervisorError::new(codes::REVO_ERR_ARCHIVE, message)
    }

    pub fn deployment(message: impl Into<String>) -> SupervisorError {
        SupervisorError::new(codes::REVO_ERR_DEPLOYMENT, message)
    }

    pub fn health_echo(message: impl Into<String>) -> SupervisorError {
        SupervisorError::new(codes::REVO_ERR_HEALTH_ECHO, message)
    }

    pub fn stale(message: impl Into<String>) -> SupervisorError {
        SupervisorError::new(codes::REVO_ERR_STALE, message)
    }

    pub fn migration_validation(message: impl Into<String>) -> SupervisorError {
        SupervisorError::new(codes::REVO_ERR_MIGRATION_VALIDATION, message)
    }

    pub fn durable_state(message: impl Into<String>) -> SupervisorError {
        SupervisorError::new(codes::REVO_ERR_DURABLE_STATE, message)
    }

    pub fn protocol(message: impl Into<String>) -> SupervisorError {
        SupervisorError::new(codes::REVO_ERR_PROTOCOL, message)
    }
}

impl fmt::Display for SupervisorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for SupervisorError {}

pub type Result<T> = std::result::Result<T, SupervisorError>;
