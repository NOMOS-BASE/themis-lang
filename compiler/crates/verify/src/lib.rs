#![forbid(unsafe_code)]

pub mod differential;
pub mod schema;
pub mod verify;
pub mod vocab;

pub use differential::{compare_bytes, DifferentialRecord};
pub use verify::{verify_bytes, Obligation, Verdict, VerificationReport, OBLIGATION_IDS};
pub use vocab::Cell;
