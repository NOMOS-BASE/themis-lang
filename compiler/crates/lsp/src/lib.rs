// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

pub mod lifecycle;
pub mod transport;

pub use lifecycle::{
    error_response, handle_message, parse_error_response, serve, Action, ServerState,
};
pub use transport::{read_message, write_message, FrameError};
