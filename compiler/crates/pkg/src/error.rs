#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PkgError {
    pub code: &'static str,
    pub message: String,
}

pub type Result<T> = std::result::Result<T, PkgError>;

pub const PKG_ERR_SCHEMA: &str = "PKG-ERR-SCHEMA";
pub const PKG_ERR_BARE_DIGEST: &str = "PKG-ERR-BARE-DIGEST";
pub const PKG_ERR_HASH_MISMATCH: &str = "PKG-ERR-HASH-MISMATCH";
pub const PKG_ERR_MVS_CONFLICT: &str = "PKG-ERR-MVS-CONFLICT";
pub const PKG_ERR_AMBIGUOUS_SOURCE: &str = "PKG-ERR-AMBIGUOUS-SOURCE";
pub const PKG_ERR_UNPINNED_DEP: &str = "PKG-ERR-UNPINNED-DEP";
pub const PKG_ERR_MUTABLE_DEP: &str = "PKG-ERR-MUTABLE-DEP";
pub const PKG_ERR_LOCK_STALE: &str = "PKG-ERR-LOCK-STALE";
pub const PKG_ERR_YANKED_EXACT: &str = "PKG-ERR-YANKED-EXACT";
pub const PKG_ERR_STORE_IMMUTABLE: &str = "PKG-ERR-STORE-IMMUTABLE";
pub const PKG_ERR_UNPINNED_TOOLCHAIN: &str = "PKG-ERR-UNPINNED-TOOLCHAIN";
pub const PKG_ERR_PATH_ABSOLUTE: &str = "PKG-ERR-PATH-ABSOLUTE";
pub const PKG_ERR_MODULE_DUPLICATE: &str = "PKG-ERR-MODULE-DUPLICATE";
pub const PKG_ERR_MODULE_MISSING: &str = "PKG-ERR-MODULE-MISSING";
pub const PKG_ERR_PACKAGE_MISSING: &str = "PKG-ERR-PACKAGE-MISSING";
pub const PKG_ERR_BUILD_RECORD: &str = "PKG-ERR-BUILD-RECORD";
pub const PKG_WARN_YANKED_PIN: &str = "PKG-WARN-YANKED-PIN";

impl PkgError {
    pub fn new(code: &'static str, message: impl Into<String>) -> PkgError {
        PkgError {
            code,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for PkgError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "error[{}]: {}", self.code, self.message)
    }
}

impl std::error::Error for PkgError {}

pub fn schema(message: impl Into<String>) -> PkgError {
    PkgError::new(PKG_ERR_SCHEMA, message)
}

pub fn bare_digest(message: impl Into<String>) -> PkgError {
    PkgError::new(PKG_ERR_BARE_DIGEST, message)
}

pub fn hash_mismatch(message: impl Into<String>) -> PkgError {
    PkgError::new(PKG_ERR_HASH_MISMATCH, message)
}

pub fn mvs_conflict(message: impl Into<String>) -> PkgError {
    PkgError::new(PKG_ERR_MVS_CONFLICT, message)
}

pub fn ambiguous_source(message: impl Into<String>) -> PkgError {
    PkgError::new(PKG_ERR_AMBIGUOUS_SOURCE, message)
}

pub fn unpinned_dep(message: impl Into<String>) -> PkgError {
    PkgError::new(PKG_ERR_UNPINNED_DEP, message)
}

pub fn mutable_dep(message: impl Into<String>) -> PkgError {
    PkgError::new(PKG_ERR_MUTABLE_DEP, message)
}

pub fn lock_stale(message: impl Into<String>) -> PkgError {
    PkgError::new(PKG_ERR_LOCK_STALE, message)
}

pub fn yanked_exact(message: impl Into<String>) -> PkgError {
    PkgError::new(PKG_ERR_YANKED_EXACT, message)
}

pub fn store_immutable(message: impl Into<String>) -> PkgError {
    PkgError::new(PKG_ERR_STORE_IMMUTABLE, message)
}

pub fn unpinned_toolchain(message: impl Into<String>) -> PkgError {
    PkgError::new(PKG_ERR_UNPINNED_TOOLCHAIN, message)
}

pub fn path_absolute(message: impl Into<String>) -> PkgError {
    PkgError::new(PKG_ERR_PATH_ABSOLUTE, message)
}

pub fn module_duplicate(message: impl Into<String>) -> PkgError {
    PkgError::new(PKG_ERR_MODULE_DUPLICATE, message)
}

pub fn module_missing(message: impl Into<String>) -> PkgError {
    PkgError::new(PKG_ERR_MODULE_MISSING, message)
}

pub fn package_missing(message: impl Into<String>) -> PkgError {
    PkgError::new(PKG_ERR_PACKAGE_MISSING, message)
}

pub fn build_record(message: impl Into<String>) -> PkgError {
    PkgError::new(PKG_ERR_BUILD_RECORD, message)
}
