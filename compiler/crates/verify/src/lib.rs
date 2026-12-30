#![forbid(unsafe_code)]

pub mod decoder;
pub mod differential;
pub mod fuzz;
pub mod obligations;
pub mod proof;
pub mod schema;
pub mod verify;
pub mod vocab;

pub use decoder::{
    check_document_bounds, decode_bounded, DecodeError, MAX_BYTES, MAX_DEPTH, MAX_INSTRUCTIONS,
    MAX_NODES, MAX_TYPE_NESTING,
};
pub use differential::{compare_bytes, DifferentialRecord};
pub use fuzz::{run as fuzz_run, FuzzReport};
pub use obligations::{
    evaluate, obligation_status, Claim, Evidence, Location, ObligationReport, OBLIGATION_IDS,
};
pub use proof::{build_proof, check_proof};
pub use verify::{report_to_json, verify_bytes, Obligation, Verdict, VerificationReport};
pub use vocab::Cell;
