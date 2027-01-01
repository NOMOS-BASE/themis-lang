// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

pub mod analysis;
pub mod diagnostics;
pub mod document;
pub mod features;
pub mod json;
pub mod lifecycle;
pub mod position;
pub mod tokens;
pub mod tolerant;
pub mod transport;
pub mod workspace;

pub use analysis::{DocumentAnalysis, Origin, SymbolEntry, Target};
pub use diagnostics::{diagnostic_to_lsp, diagnostics_for_source, publish_diagnostics};
pub use document::{path_to_uri, uri_to_path, Document, DocumentStore};
pub use features::{completion, definition, document_symbols, hover, references};
pub use lifecycle::{
    error_response, handle_message, handle_message_log, parse_error_response, serve, Action,
    ServerState,
};
pub use position::{offset_to_position, position_to_offset, LineIndex, Position};
pub use transport::{read_message, write_message, FrameError};
pub use workspace::WorkspaceState;
