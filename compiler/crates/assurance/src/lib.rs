#![forbid(unsafe_code)]

pub mod graph;
pub mod jcs;
pub mod json;
pub mod mutation;
pub mod package;
pub mod record;
pub mod sha256;

pub use graph::{
    effective_statuses, find_cycle, find_cycle_in_edges, graph_edges, status_rank,
    topological_order, EffectiveStatus, ESTABLISHED,
};
pub use jcs::{canonical_json, utf16_cmp};
pub use json::{parse_json_strict, ParseError, Value};
pub use mutation::{
    aggregate_mutation_reports, rational_decimal, score_json, validate_mutation_payload,
};
pub use package::{
    package_hash_digest, validate_package, verify_package, verify_package_bytes, ClaimStatusEntry,
    VerificationReport, OUTPUT_DIGEST_PREFIX,
};
pub use record::{
    validate_assumption_record, validate_claim_record, validate_evidence_record,
    validate_mutation_shape, validate_package_schema, RuleError, ACCEPTANCE_STATES,
    ACTIVE_REGISTRY_VERSION, ACTIVE_RULES, BASIS_KINDS, DOMAINS, EVIDENCE_KINDS, FRESHNESS_STATES,
    HEALTH_STATUSES, PROFILES, STATUSES, TRIGGERS,
};
pub use sha256::{sha256, sha256_hex};
