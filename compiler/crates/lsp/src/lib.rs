// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

pub mod diagnostics;
pub mod document;
pub mod lifecycle;
pub mod transport;

pub use diagnostics::{diagnostic_to_lsp, diagnostics_for_source, publish_diagnostics};
pub use document::{path_to_uri, uri_to_path, Document, DocumentStore};
pub use lifecycle::{
    error_response, handle_message, handle_message_log, parse_error_response, serve, Action,
    ServerState,
};
pub use transport::{read_message, write_message, FrameError};
