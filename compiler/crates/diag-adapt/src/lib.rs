// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

pub mod diagnostic;
pub mod lsp;
pub mod registry;
pub mod runtime_check;
pub mod sarif;
pub mod validate;

pub use diagnostic::{Diagnostic, Related, Remediation, RemediationSpan};
pub use lsp::{to_lsp, unproject_lsp};
pub use registry::{Entry, Registry};
pub use runtime_check::{
    runtime_check_record_json, validate_runtime_check_record, CheckInput, EvidenceRef,
    ProgramPoint, RuntimeCheckRecord,
};
pub use sarif::{sarif_result, to_sarif, unproject_sarif};
pub use validate::validate_diagnostic;
