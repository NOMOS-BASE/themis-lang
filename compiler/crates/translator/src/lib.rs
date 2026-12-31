#![forbid(unsafe_code)]

pub mod cli;
pub mod evidence;
pub mod generate;
pub mod review;
pub mod tctl;
pub mod util;
pub mod validate;

use themis_tir::json::Value;

pub const TRANSLATOR_VERSION: &str = "0.1.0";
pub const VALIDATOR_VERSION: &str = "0.1.0";
pub const SEMANTIC_QUERY_VERSION: &str = "0.1.0";
pub const TEMPLATE_ID: &str = "tpl.themis_report_v1";
pub const TEMPLATE_VERSION: &str = "1.0.0";
pub const PROFILES: [&str; 6] = [
    "human_review",
    "security",
    "performance",
    "architecture",
    "compliance",
    "debug",
];
pub const STATUSES: [&str; 8] = [
    "proven_static",
    "checked_static",
    "checked_runtime",
    "tested",
    "assumed",
    "unknown",
    "rejected",
    "not_applicable",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    HumanReview,
    Security,
    Performance,
    Architecture,
    Compliance,
    Debug,
}

impl Profile {
    pub fn parse(s: &str) -> Result<Profile, String> {
        match s {
            "human_review" => Ok(Profile::HumanReview),
            "security" => Ok(Profile::Security),
            "performance" => Ok(Profile::Performance),
            "architecture" => Ok(Profile::Architecture),
            "compliance" => Ok(Profile::Compliance),
            "debug" => Ok(Profile::Debug),
            _ => Err(format!("unknown profile: {}", s)),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Profile::HumanReview => "human_review",
            Profile::Security => "security",
            Profile::Performance => "performance",
            Profile::Architecture => "architecture",
            Profile::Compliance => "compliance",
            Profile::Debug => "debug",
        }
    }

    pub fn required_sections(&self) -> &'static [&'static str] {
        match self {
            Profile::HumanReview => &[
                "program_purpose",
                "inputs_outputs",
                "control_data_flow",
                "state_changes",
                "external_interactions",
                "failure_paths",
                "dependencies",
                "assumptions_unknowns",
                "changes_since_prior_review",
            ],
            Profile::Security => &[
                "required_granted_capabilities",
                "trust_boundaries",
                "external_inputs_outputs",
                "auth_paths",
                "data_sensitivity_labels",
                "secrets_access",
                "network_filesystem_access",
                "trusted_components",
                "attack_surface_isolation",
                "unverified_dependencies_assumptions",
            ],
            Profile::Performance => &[
                "allocation_classes_lifetimes",
                "peak_bounded_memory",
                "execution_placement",
                "synchronization_data_movement",
                "algorithmic_complexity",
                "hot_paths_profiling",
                "resource_limits_contention",
                "estimated_vs_measured",
            ],
            Profile::Architecture => &[
                "module_service_boundaries",
                "dependency_graph",
                "public_interfaces_abi",
                "data_ownership_flow",
                "execution_topology",
                "dynamic_loading_replacement",
                "coupling_change_impact",
                "external_system_dependencies",
            ],
            Profile::Compliance => &[
                "applicable_policies",
                "data_categories_operations",
                "retention_deletion",
                "access_authority_paths",
                "audit_events",
                "policy_controls_evidence",
                "gaps_assumptions_not_applicable",
            ],
            Profile::Debug => &[
                "runtime_trace_event_sequence",
                "error_termination_paths",
                "failed_invariants_checks",
                "state_transitions",
                "resource_acquisition_release",
                "causal_links_trace_evidence",
                "missing_trace_coverage",
            ],
        }
    }

    pub fn section_title(&self, section_id: &str) -> &'static str {
        match section_id {
            "program_purpose" => "Program purpose",
            "inputs_outputs" => "Inputs and outputs",
            "control_data_flow" => "Control and data flow",
            "state_changes" => "State changes",
            "external_interactions" => "External interactions",
            "failure_paths" => "Failure paths",
            "dependencies" => "Dependencies",
            "assumptions_unknowns" => "Assumptions and unknowns",
            "changes_since_prior_review" => "Changes since prior review",
            "required_granted_capabilities" => "Required and granted capabilities",
            "trust_boundaries" => "Trust boundaries",
            "external_inputs_outputs" => "External inputs and outputs",
            "auth_paths" => "Authentication and authorization paths",
            "data_sensitivity_labels" => "Data sensitivity labels",
            "secrets_access" => "Secrets access",
            "network_filesystem_access" => "Network and filesystem access",
            "trusted_components" => "Trusted components",
            "attack_surface_isolation" => "Attack surface and isolation",
            "unverified_dependencies_assumptions" => "Unverified dependencies and assumptions",
            "allocation_classes_lifetimes" => "Allocation classes and lifetimes",
            "peak_bounded_memory" => "Peak and bounded memory",
            "execution_placement" => "Execution placement",
            "synchronization_data_movement" => "Synchronization and data movement",
            "algorithmic_complexity" => "Algorithmic complexity",
            "hot_paths_profiling" => "Hot paths and profiling",
            "resource_limits_contention" => "Resource limits and contention",
            "estimated_vs_measured" => "Estimated versus measured",
            "module_service_boundaries" => "Module and service boundaries",
            "dependency_graph" => "Dependency graph",
            "public_interfaces_abi" => "Public interfaces and ABI",
            "data_ownership_flow" => "Data ownership and flow",
            "execution_topology" => "Execution topology",
            "dynamic_loading_replacement" => "Dynamic loading and replacement",
            "coupling_change_impact" => "Coupling and change impact",
            "external_system_dependencies" => "External system dependencies",
            "applicable_policies" => "Applicable policies",
            "data_categories_operations" => "Data categories and operations",
            "retention_deletion" => "Retention and deletion",
            "access_authority_paths" => "Access and authority paths",
            "audit_events" => "Audit events",
            "policy_controls_evidence" => "Policy controls and evidence",
            "gaps_assumptions_not_applicable" => "Gaps, assumptions and non-applicable rules",
            "runtime_trace_event_sequence" => "Runtime trace and event sequence",
            "error_termination_paths" => "Error and termination paths",
            "failed_invariants_checks" => "Failed invariants and checks",
            "state_transitions" => "State transitions",
            "resource_acquisition_release" => "Resource acquisition and release",
            "causal_links_trace_evidence" => "Causal links and trace evidence",
            "missing_trace_coverage" => "Missing trace coverage",
            _ => "Section",
        }
    }
}

pub struct GenerateOptions {
    pub profile: Profile,
    pub evidence: Option<Value>,
    pub registry: Value,
    pub baseline_tir: Option<Value>,
}

pub use evidence::evidence_package_hash;
pub use generate::{generate_report, report_content_hash};
pub use review::{
    review_delta, validate_review_aggregate, validate_review_comment, validate_review_decision,
    validate_review_transition,
};
pub use tctl::{tctl_validate_report, validate_tctl_registry};
pub use validate::validate_report;

pub fn write_guard(out_path: &str) -> Result<(), String> {
    let normalized = out_path.to_ascii_lowercase().replace('\\', "/");
    let file_name = normalized.rsplit('/').next().unwrap_or(&normalized);
    let token_match = |token: &str| {
        file_name == token
            || file_name.starts_with(&format!("{}-", token))
            || file_name.starts_with(&format!("{}_", token))
            || file_name.starts_with(&format!("{}.", token))
            || file_name.contains(&format!("-{}", token))
            || file_name.contains(&format!("_{}", token))
    };
    let rejected = file_name.ends_with("evidence-package.json")
        || normalized.contains("/evidence/")
        || normalized.starts_with("evidence/")
        || normalized.contains("/policy/")
        || normalized.starts_with("policy/")
        || token_match("policy")
        || token_match("ans")
        || file_name.ends_with(".decision.json")
        || file_name.contains("review-decision");
    if rejected {
        return Err(format!(
            "write restriction: output path {} is rejected; the translator cannot write evidence, policy, ANS or review decision records",
            out_path
        ));
    }
    Ok(())
}
