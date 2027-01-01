use std::collections::{BTreeMap, BTreeSet};

use themis_tir::hash::tir_hash_record;
use themis_tir::json::Value;

use crate::evidence::{empty_evidence_package, evidence_package_hash};
use crate::tctl::validate_tctl_registry;
use crate::util::{
    digest_record, get_str, get_strings, jcs_digest_record, obj, obj_mut, sanitize, string,
    strings, valid_id_with_prefix,
};
use crate::validate::validate_report_with_flags;
use crate::{
    GenerateOptions, Profile, SEMANTIC_QUERY_VERSION, STATUSES, TEMPLATE_VERSION,
    TRANSLATOR_VERSION, VALIDATOR_VERSION,
};

const FACT_CLASSES: [&str; 7] = [
    "kind",
    "signature",
    "types",
    "effects",
    "capabilities",
    "ownership",
    "lifetime",
];

const BASIS_KINDS: [&str; 8] = [
    "proof",
    "static_analysis",
    "runtime",
    "test",
    "mutation",
    "assumption",
    "manual_review",
    "tool",
];

const ARGUMENT_MODIFIERS: [&str; 5] = ["move", "allocator", "grant", "region", "cancel"];

pub(crate) const TIR_VERSIONS: [&str; 3] = ["0.0.7", "0.0.8", "0.0.9"];

const DEFAULT_TIMESTAMP: &str = "2026-12-31T00:00:00Z";

struct Projection {
    module_id: String,
    source_revision: String,
    tir_hash: Value,
    semantic_query_coverage: &'static str,
    declarations: Vec<(String, String)>,
    snapshots: BTreeMap<String, Value>,
    function_symbols: Vec<String>,
}

fn type_name(value: &Value) -> String {
    let kind = value.get("kind").and_then(Value::as_str).unwrap_or("unit");
    if kind == "capability" {
        let name = value.get("name").and_then(Value::as_str).unwrap_or("");
        format!("capability<{}>", name)
    } else {
        kind.to_string()
    }
}

fn project_tir(tir: &Value) -> Result<Projection, String> {
    let module = tir
        .get("module")
        .and_then(Value::as_object)
        .ok_or_else(|| "TIR module must be an object".to_string())?;
    let module_id = module
        .get("module_id")
        .and_then(Value::as_str)
        .ok_or_else(|| "TIR module.module_id is missing".to_string())?
        .to_string();
    let source_revision = get_str(tir, "source_revision")
        .ok_or_else(|| "TIR source_revision is missing".to_string())?
        .to_string();
    let tir_hash = tir_hash_record(tir)
        .map_err(|e| format!("TIR hash failed: {}", e))?
        .to_value();
    let declarations = module
        .get("declarations")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let functions = module
        .get("functions")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let mut capability_decls: Vec<String> = Vec::new();
    for declaration in &declarations {
        if declaration.get("kind").and_then(Value::as_str) == Some("capability") {
            if let Some(name) = declaration.get("name").and_then(Value::as_str) {
                if !capability_decls.contains(&name.to_string()) {
                    capability_decls.push(name.to_string());
                }
            }
        }
    }

    let mut functions_by_symbol: BTreeMap<String, Value> = BTreeMap::new();
    for function in &functions {
        if let Some(symbol) = function.get("symbol_id").and_then(Value::as_str) {
            functions_by_symbol.insert(symbol.to_string(), function.clone());
        }
    }

    let mut snapshots: BTreeMap<String, Value> = BTreeMap::new();
    let mut declaration_list: Vec<(String, String)> = Vec::new();
    let mut function_symbols: Vec<String> = Vec::new();
    for declaration in &declarations {
        let symbol_id = declaration
            .get("symbol_id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let kind = declaration
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        declaration_list.push((symbol_id.clone(), kind.clone()));
        if kind != "fn" {
            snapshots.insert(symbol_id, obj(vec![("kind", string(&kind))]));
            continue;
        }
        function_symbols.push(symbol_id.clone());
        let Some(function) = functions_by_symbol.get(&symbol_id) else {
            return Err(format!(
                "TIR declaration {} has no matching function",
                symbol_id
            ));
        };
        let signature = function.get("signature");
        let params: Vec<Value> = signature
            .and_then(|s| s.get("params"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let result = signature
            .and_then(|s| s.get("result"))
            .cloned()
            .unwrap_or(Value::Null);
        let param_names: Vec<String> = params.iter().map(type_name).collect();
        let result_name = type_name(&result);
        let mut types: Vec<String> = param_names.clone();
        types.push(result_name.clone());
        let signature_text = format!("fn({})->{}", param_names.join(","), result_name);
        let effects = get_strings(function, "effects");
        let mut capabilities: Vec<String> = capability_decls.clone();
        if let Some(arguments) = function.get("arguments").and_then(Value::as_array) {
            for argument in arguments {
                if let Some(arg_type) = argument.get("type") {
                    if arg_type.get("kind").and_then(Value::as_str) == Some("capability") {
                        if let Some(name) = arg_type.get("name").and_then(Value::as_str) {
                            if !capabilities.contains(&name.to_string()) {
                                capabilities.push(name.to_string());
                            }
                        }
                    }
                }
            }
        }
        let mut ownership: Vec<String> = Vec::new();
        if let Some(arguments) = function.get("arguments").and_then(Value::as_array) {
            for argument in arguments {
                let modifier = argument
                    .get("modifier")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if ARGUMENT_MODIFIERS.contains(&modifier) {
                    let name = argument.get("name").and_then(Value::as_str).unwrap_or("");
                    ownership.push(format!("{}:{}", name, modifier));
                }
            }
        }
        let mut snapshot = BTreeMap::new();
        snapshot.insert("kind".to_string(), string("fn"));
        snapshot.insert("signature".to_string(), string(&signature_text));
        snapshot.insert("types".to_string(), strings(&types));
        snapshot.insert("effects".to_string(), strings(&effects));
        snapshot.insert("capabilities".to_string(), strings(&capabilities));
        snapshot.insert("ownership".to_string(), strings(&ownership));
        if let Some(lifetime) = function.get("lifetime_params") {
            if let Some(items) = lifetime.as_array() {
                let values: Vec<String> = items
                    .iter()
                    .filter_map(|item| item.as_str().map(|s| s.to_string()))
                    .collect();
                snapshot.insert("lifetime".to_string(), strings(&values));
            }
        }
        snapshots.insert(symbol_id, Value::Object(snapshot));
    }
    function_symbols.sort();

    let semantic_query_coverage = if functions.is_empty() {
        "unknown"
    } else {
        let mut incomplete = false;
        for function in &functions {
            if coverage_incomplete(function.get("coverage")) {
                incomplete = true;
                break;
            }
            if let Some(regions) = function.get("regions").and_then(Value::as_array) {
                for region in regions {
                    if coverage_incomplete(region.get("coverage")) {
                        incomplete = true;
                        break;
                    }
                }
            }
            if incomplete {
                break;
            }
        }
        if incomplete {
            "partial"
        } else {
            "complete"
        }
    };

    Ok(Projection {
        module_id,
        source_revision,
        tir_hash,
        semantic_query_coverage,
        declarations: declaration_list,
        snapshots,
        function_symbols,
    })
}

fn coverage_incomplete(coverage: Option<&Value>) -> bool {
    let Some(coverage) = coverage.and_then(Value::as_object) else {
        return false;
    };
    for key in ["effects", "capabilities", "regions"] {
        if coverage.get(key).and_then(Value::as_str) == Some("incomplete") {
            return true;
        }
    }
    false
}

fn basis_kind_of(claim: &Value) -> String {
    let value = claim
        .get("status_basis")
        .and_then(|basis| basis.get("basis_kind"))
        .and_then(Value::as_str)
        .unwrap_or("tool");
    if BASIS_KINDS.contains(&value) {
        value.to_string()
    } else {
        "tool".to_string()
    }
}

fn projection_for(evidence_id: &str, records: &BTreeMap<String, Value>) -> Value {
    match records.get(evidence_id) {
        None => obj(vec![
            ("evidence_id", string(evidence_id)),
            ("output_digest", Value::Null),
            ("retrieval_status", string("absent")),
            ("retrieval_attempt", Value::Null),
        ]),
        Some(record) => {
            let retrievable = record
                .get("artifact_retrievable")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let status = record.get("status").and_then(Value::as_str).unwrap_or("");
            let unretrievable = !retrievable || status == "artifact_unretrievable";
            let output_digest = record.get("output_digest").cloned().unwrap_or(Value::Null);
            let created_at = record
                .get("created_at")
                .and_then(Value::as_str)
                .unwrap_or(DEFAULT_TIMESTAMP);
            let attempted_at = obj(vec![
                ("clock_source", string("evidence_record_created_at")),
                ("timestamp", string(created_at)),
            ]);
            let error_class = if unretrievable {
                "storage_unavailable"
            } else {
                "none"
            };
            let attempt = obj(vec![
                ("attempted_at", attempted_at),
                ("error_class", string(error_class)),
                ("retry_after", Value::Null),
                ("attempt_number", Value::Int(1)),
            ]);
            obj(vec![
                ("evidence_id", string(evidence_id)),
                ("output_digest", output_digest),
                (
                    "retrieval_status",
                    string(if unretrievable {
                        "unretrievable"
                    } else {
                        "present"
                    }),
                ),
                ("retrieval_attempt", attempt),
            ])
        }
    }
}

fn projections_for(evidence_ids: &[String], records: &BTreeMap<String, Value>) -> Vec<Value> {
    evidence_ids
        .iter()
        .map(|id| projection_for(id, records))
        .collect()
}

fn per_item_coverage(status: &str, scope_hash: &Option<Value>, subject_id: &str) -> Value {
    obj(vec![
        ("status", string(status)),
        ("scope_hash", scope_hash.clone().unwrap_or(Value::Null)),
        ("included", Value::Array(vec![string(subject_id)])),
        ("excluded", Value::Array(Vec::new())),
        ("unresolved_dependencies", Value::Array(Vec::new())),
        ("uncovered_paths", Value::Array(Vec::new())),
    ])
}

fn item_limitations(coverage_status: &str, assurance_status: &str, claim_id: &str) -> Value {
    if coverage_status == "complete" && assurance_status != "unknown" {
        return Value::Array(Vec::new());
    }
    let id = valid_id_with_prefix("lim_", claim_id, 56);
    let text = format!(
        "The analyzed scope for this item is {}; facts outside the analyzed scope are not represented.",
        coverage_status
    );
    Value::Array(vec![obj(vec![
        ("id", Value::String(id)),
        ("text", Value::String(text)),
    ])])
}

fn source_ref(kind: &str, id: &str, source_revision: &str, tir_hash: &Value) -> Value {
    obj(vec![
        ("ref_kind", string(kind)),
        ("ref_id", string(id)),
        ("source_revision", string(source_revision)),
        ("tir_hash", tir_hash.clone()),
    ])
}

fn rendered(template_id: &str, claim_id: &str) -> Value {
    obj(vec![
        ("template_id", string(template_id)),
        ("template_version", string(TEMPLATE_VERSION)),
        ("claim_ids", Value::Array(vec![string(claim_id)])),
    ])
}

fn snapshot_fact_ids(symbol_id: &str, snapshot: &Value) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    let sanitized = sanitize(symbol_id, 48);
    for class in FACT_CLASSES {
        if let Some(value) = snapshot.get(class) {
            if !matches!(value, Value::Null) {
                let id = format!("fac_{}_{}", sanitized, class);
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
    }
    ids
}

fn claim_evidence_ids(claim: &Value) -> Vec<String> {
    get_strings(claim, "evidence_ids")
}

fn claim_fact_id(subject_id: &str) -> String {
    let body = sanitize(subject_id, 60);
    format!("fac_{}", body)
}

struct ClaimSource<'a> {
    claim: &'a Value,
    claim_id: String,
    status: String,
    claim_kind: String,
    subject_id: String,
    basis_kind: String,
    evidence_ids: Vec<String>,
    assumption_ids: Vec<String>,
}

fn parse_claim<'a>(
    claim: &'a Value,
    assumption_ids: &BTreeSet<String>,
) -> Result<ClaimSource<'a>, String> {
    let claim_id = get_str(claim, "claim_id")
        .ok_or_else(|| "evidence claim is missing claim_id".to_string())?
        .to_string();
    let status = get_str(claim, "status")
        .ok_or_else(|| format!("evidence claim {} is missing status", claim_id))?
        .to_string();
    if !STATUSES.contains(&status.as_str()) {
        return Err(format!(
            "evidence claim {} has unknown status {}",
            claim_id, status
        ));
    }
    let claim_kind = get_str(claim, "claim_kind")
        .ok_or_else(|| format!("evidence claim {} is missing claim_kind", claim_id))?
        .to_string();
    if !STATUSES.contains(&claim_kind.as_str()) && claim_kind != "policy_decision" {
        return Err(format!(
            "evidence claim {} has unknown claim_kind {}",
            claim_id, claim_kind
        ));
    }
    let subject_id = get_str(claim, "subject_id")
        .ok_or_else(|| format!("evidence claim {} is missing subject_id", claim_id))?
        .to_string();
    let evidence_ids = claim_evidence_ids(claim);
    let mut assumption_list = get_strings(claim, "assumption_ids");
    if let Some(basis_assumptions) = claim
        .get("status_basis")
        .and_then(|b| b.get("assumption_ids"))
        .and_then(Value::as_array)
    {
        for item in basis_assumptions {
            if let Some(id) = item.as_str() {
                if !assumption_list.contains(&id.to_string()) {
                    assumption_list.push(id.to_string());
                }
            }
        }
    }
    for id in &assumption_list {
        if !assumption_ids.contains(id) {
            return Err(format!(
                "evidence claim {} references unknown assumption {}",
                claim_id, id
            ));
        }
    }
    Ok(ClaimSource {
        claim,
        claim_id,
        status,
        claim_kind,
        subject_id,
        basis_kind: basis_kind_of(claim),
        evidence_ids,
        assumption_ids: assumption_list,
    })
}

fn status_basis(basis_kind: &str, assurance_claim_id: Option<&str>, note: Option<&str>) -> Value {
    let mut map = BTreeMap::new();
    map.insert("basis_kind".to_string(), string(basis_kind));
    map.insert(
        "assurance_claim_id".to_string(),
        assurance_claim_id.map(string).unwrap_or(Value::Null),
    );
    map.insert("note".to_string(), note.map(string).unwrap_or(Value::Null));
    Value::Object(map)
}

fn report_content_hash_internal(report: &Value) -> Result<Value, String> {
    let Some(map) = report.as_object() else {
        return Err("report must be a JSON object".to_string());
    };
    let mut stripped: BTreeMap<String, Value> = map.clone();
    stripped.remove("generation_timestamp");
    stripped.remove("rendering_metadata");
    stripped.remove("report_content_hash");
    if let Some(provenance) = stripped.get_mut("provenance") {
        if let Some(prov_map) = obj_mut(provenance) {
            prov_map.remove("report_content_hash");
        }
    }
    jcs_digest_record(&Value::Object(stripped))
}

pub fn report_content_hash(report: &Value) -> Result<Value, String> {
    report_content_hash_internal(report)
}

pub fn generate_report(tir: &Value, options: &GenerateOptions) -> Result<Value, String> {
    let tir_version = get_str(tir, "tir_schema_version")
        .ok_or_else(|| "TIR tir_schema_version is missing".to_string())?;
    if !TIR_VERSIONS.contains(&tir_version) {
        return Err(format!("unsupported TIR schema version {}", tir_version));
    }
    if validate_tctl_registry(&options.registry)
        .iter()
        .any(|f| f.get("rule_id").and_then(Value::as_str).is_some())
    {
        return Err("invalid TCTL terminology registry".to_string());
    }
    let projection = project_tir(tir)?;
    let tir_hash = projection.tir_hash.clone();
    let source_revision = projection.source_revision.clone();
    let module_id = projection.module_id.clone();
    let tir_digest = tir_hash
        .get("digest")
        .and_then(Value::as_str)
        .unwrap_or("")
        .chars()
        .take(12)
        .collect::<String>();
    let report_id = format!("rpt_{}_{}", options.profile.as_str(), tir_digest);

    let (package, package_hash, package_id, freshness, evidence_input_present) = match &options
        .evidence
    {
        Some(pkg) => {
            if get_str(pkg, "record_kind") != Some("themis.evidence_package.v1") {
                return Err(
                    "evidence package record_kind must be themis.evidence_package.v1".to_string(),
                );
            }
            let computed = evidence_package_hash(pkg)?;
            if let Some(stored) = pkg.get("package_hash") {
                if stored != &computed {
                    return Err(
                        "evidence package package_hash does not match the recomputed hash"
                            .to_string(),
                    );
                }
            }
            let stored_hash = pkg
                .get("package_hash")
                .cloned()
                .unwrap_or_else(|| computed.clone());
            if get_str(pkg, "source_revision") != Some(source_revision.as_str()) {
                return Err(format!(
                    "evidence package source_revision does not match TIR source_revision {}",
                    source_revision
                ));
            }
            if pkg.get("tir_hash") != Some(&tir_hash) {
                return Err(
                    "evidence package tir_hash does not match the canonical TIR tir_hash"
                        .to_string(),
                );
            }
            let package_id = get_str(pkg, "package_id")
                .ok_or_else(|| "evidence package is missing package_id".to_string())?
                .to_string();
            let freshness = get_str(pkg, "freshness_state")
                .filter(|s| matches!(*s, "fresh" | "stale" | "invalidated" | "unverified"))
                .unwrap_or("unverified")
                .to_string();
            (pkg.clone(), stored_hash, package_id, freshness, true)
        }
        None => {
            let pkg = empty_evidence_package(&source_revision, &tir_hash);
            let hash = evidence_package_hash(&pkg)?;
            (
                pkg,
                hash,
                "pkg_empty_0001".to_string(),
                "unverified".to_string(),
                false,
            )
        }
    };

    let assurance_coverage = {
        let domains = package
            .get("coverage")
            .and_then(|c| c.get("domains"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if domains.is_empty() {
            "unknown"
        } else if domains
            .iter()
            .any(|domain| domain.get("supported").and_then(Value::as_bool) != Some(true))
        {
            "partial"
        } else {
            "complete"
        }
    };
    let scope_hash = if assurance_coverage == "complete" {
        let scope_object = obj(vec![
            (
                "coverage",
                package.get("coverage").cloned().unwrap_or(Value::Null),
            ),
            ("source_revision", string(&source_revision)),
            ("tir_hash", tir_hash.clone()),
        ]);
        Some(jcs_digest_record(&scope_object)?)
    } else {
        None
    };
    let coverage_status = if projection.semantic_query_coverage == "complete"
        && assurance_coverage == "complete"
    {
        "complete"
    } else if projection.semantic_query_coverage != "unknown" && assurance_coverage != "unknown" {
        "partial"
    } else {
        "unknown"
    };
    let report_scope_hash = if coverage_status == "complete" {
        scope_hash.clone()
    } else {
        None
    };

    let assumption_ids: BTreeSet<String> = package
        .get("assumptions")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.get("assumption_id").and_then(Value::as_str))
                .map(|id| id.to_string())
                .collect()
        })
        .unwrap_or_default();

    let evidence_records: BTreeMap<String, Value> = package
        .get("evidence")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let id = item.get("evidence_id").and_then(Value::as_str)?;
                    Some((id.to_string(), item.clone()))
                })
                .collect()
        })
        .unwrap_or_default();

    let mut claims: Vec<Value> = package
        .get("claims")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    claims.sort_by(|a, b| {
        a.get("claim_id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .cmp(b.get("claim_id").and_then(Value::as_str).unwrap_or(""))
    });
    let mut parsed_claims: Vec<ClaimSource> = Vec::new();
    for claim in &claims {
        parsed_claims.push(parse_claim(claim, &assumption_ids)?);
    }

    let mut queue_items: Vec<Value> = Vec::new();
    let mut claims_by_subject: BTreeMap<String, usize> = BTreeMap::new();
    for (index, source) in parsed_claims.iter().enumerate() {
        claims_by_subject
            .entry(source.subject_id.clone())
            .or_insert(index);
    }

    for source in &parsed_claims {
        let statement = format!(
            "{}: The assurance claim {} records for subject {}: {}",
            source.status,
            source.claim_id,
            source.subject_id,
            get_str(source.claim, "proposition").unwrap_or("")
        );
        let projections = projections_for(&source.evidence_ids, &evidence_records);
        let fact_ids = vec![claim_fact_id(&source.subject_id)];
        queue_items.push(build_item(
            &source.claim_id,
            &source.subject_id,
            &statement,
            &source.claim_kind,
            &source.status,
            vec![source.claim_id.clone()],
            fact_ids,
            &source.evidence_ids,
            projections,
            &source.assumption_ids,
            status_basis(&source.basis_kind, Some(&source.claim_id), None),
            source_ref("claim", &source.claim_id, &source_revision, &tir_hash),
            "claim_statement",
            "tpl.claim_status_statement.v1",
            coverage_status,
            &report_scope_hash,
            options.profile.as_str(),
            &report_id,
            &source_revision,
            &tir_hash,
        ));
    }

    for symbol_id in &projection.function_symbols {
        let Some(snapshot) = projection.snapshots.get(symbol_id) else {
            continue;
        };
        let claim_id = valid_id_with_prefix("clm_tir_", symbol_id, 56);
        let fact_ids = snapshot_fact_ids(symbol_id, snapshot);
        let signature = snapshot
            .get("signature")
            .and_then(Value::as_str)
            .unwrap_or("");
        let effects = snapshot
            .get("effects")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|v| v.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        let capabilities = snapshot
            .get("capabilities")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|v| v.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        let matched = claims_by_subject.get(symbol_id).copied();
        let (
            assurance_status,
            claim_kind,
            assurance_claim_ids,
            evidence_ids,
            projections,
            assumptions,
            basis,
        ) = match matched {
            Some(index) => {
                let source = &parsed_claims[index];
                let projections = projections_for(&source.evidence_ids, &evidence_records);
                (
                    source.status.clone(),
                    source.claim_kind.clone(),
                    vec![source.claim_id.clone()],
                    source.evidence_ids.clone(),
                    projections,
                    source.assumption_ids.clone(),
                    status_basis(&source.basis_kind, Some(&source.claim_id), None),
                )
            }
            None => (
                "unknown".to_string(),
                "unknown".to_string(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                status_basis(
                    "static_analysis",
                    None,
                    Some("no assurance claim in the evidence package"),
                ),
            ),
        };
        let mut statement = format!(
            "{}: The canonical TIR declares symbol {} as {} '{}' with effects [{}] and capabilities [{}].",
            assurance_status, symbol_id, "fn", signature, effects, capabilities
        );
        if matched.is_none() {
            statement
                .push_str(" There is no assurance claim for this symbol in the evidence package.");
        }
        queue_items.push(build_item(
            &claim_id,
            symbol_id,
            &statement,
            &claim_kind,
            &assurance_status,
            assurance_claim_ids,
            fact_ids,
            &evidence_ids,
            projections,
            &assumptions,
            basis,
            source_ref("symbol", symbol_id, &source_revision, &tir_hash),
            "claim_statement",
            "tpl.tir_symbol_fact.v1",
            coverage_status,
            &report_scope_hash,
            options.profile.as_str(),
            &report_id,
            &source_revision,
            &tir_hash,
        ));
    }

    let mut cited_by: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for source in &parsed_claims {
        let mut ids: Vec<String> = source.evidence_ids.clone();
        if let Some(refs) = source.claim.get("evidence_refs").and_then(Value::as_array) {
            for reference in refs {
                if let Some(id) = reference.get("evidence_id").and_then(Value::as_str) {
                    if !ids.contains(&id.to_string()) {
                        ids.push(id.to_string());
                    }
                }
            }
        }
        for id in ids {
            cited_by
                .entry(id)
                .or_default()
                .insert(source.claim_id.clone());
        }
    }
    let claims_by_id: BTreeMap<String, &ClaimSource> = parsed_claims
        .iter()
        .map(|source| (source.claim_id.clone(), source))
        .collect();
    for (evidence_id, record) in &evidence_records {
        let Some(citing) = cited_by.get(evidence_id) else {
            continue;
        };
        let Some(first_claim_id) = citing.iter().next() else {
            continue;
        };
        let Some(first_claim) = claims_by_id.get(first_claim_id) else {
            continue;
        };
        let projection_value = projection_for(evidence_id, &evidence_records);
        let retrieval_status = projection_value
            .get("retrieval_status")
            .and_then(Value::as_str)
            .unwrap_or("absent");
        let health = get_str(record, "status").unwrap_or("");
        let statement = format!(
            "{}: Evidence {} has retrieval status {} and evidence health {}.",
            first_claim.status, evidence_id, retrieval_status, health
        );
        let claim_id = valid_id_with_prefix("qev_", evidence_id, 60);
        let basis = status_basis(&first_claim.basis_kind, Some(first_claim_id), None);
        queue_items.push(build_item(
            &claim_id,
            evidence_id,
            &statement,
            &first_claim.claim_kind,
            &first_claim.status,
            citing.iter().cloned().collect(),
            Vec::new(),
            &[evidence_id.clone()],
            vec![projection_value],
            &first_claim.assumption_ids,
            basis,
            source_ref("evidence", evidence_id, &source_revision, &tir_hash),
            "evidence_digest",
            "tpl.evidence_digest.v1",
            coverage_status,
            &report_scope_hash,
            options.profile.as_str(),
            &report_id,
            &source_revision,
            &tir_hash,
        ));
    }

    queue_items.sort_by(|a, b| {
        a.get("claim_id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .cmp(b.get("claim_id").and_then(Value::as_str).unwrap_or(""))
    });

    let report_assumptions: Vec<String> = {
        let mut set: BTreeSet<String> = BTreeSet::new();
        for item in &queue_items {
            for id in get_strings(item, "assumption_ids") {
                if assumption_ids.contains(&id) {
                    set.insert(id);
                }
            }
        }
        set.into_iter().collect()
    };

    let mut omitted: Vec<Value> = Vec::new();
    for (symbol_id, kind) in &projection.declarations {
        if kind != "fn" {
            omitted.push(obj(vec![
                ("item_ref", string(symbol_id)),
                ("reason", string("profile_excluded")),
                (
                    "detail",
                    Value::String(format!(
                        "Declaration {} of kind {} is not projected as a claim statement.",
                        symbol_id, kind
                    )),
                ),
            ]));
        }
    }
    for evidence_id in evidence_records.keys() {
        if !cited_by.contains_key(evidence_id) {
            omitted.push(obj(vec![
                ("item_ref", string(evidence_id)),
                ("reason", string("not_material")),
                (
                    "detail",
                    Value::String(format!(
                        "Evidence record {} is not referenced by any assurance claim.",
                        evidence_id
                    )),
                ),
            ]));
        }
    }
    if !evidence_input_present {
        omitted.push(obj(vec![
            ("item_ref", string("evidence_package")),
            ("reason", string("evidence_not_available")),
            (
                "detail",
                string("No evidence package was supplied; every symbol claim status is unknown."),
            ),
        ]));
    }
    omitted.sort_by(|a, b| {
        let ia = a.get("item_ref").and_then(Value::as_str).unwrap_or("");
        let ib = b.get("item_ref").and_then(Value::as_str).unwrap_or("");
        let ra = a.get("reason").and_then(Value::as_str).unwrap_or("");
        let rb = b.get("reason").and_then(Value::as_str).unwrap_or("");
        (ia, ra).cmp(&(ib, rb))
    });
    let omitted_count = omitted.len();
    let missing_evidence: Vec<String> = if evidence_input_present {
        Vec::new()
    } else {
        vec!["evidence_package".to_string()]
    };

    let claim_statement_ids: Vec<String> = queue_items
        .iter()
        .filter(|item| {
            item.get("rendering_class").and_then(Value::as_str) == Some("claim_statement")
        })
        .filter_map(|item| item.get("claim_id").and_then(Value::as_str))
        .map(|s| s.to_string())
        .collect();
    let evidence_digest_ids: Vec<String> = queue_items
        .iter()
        .filter(|item| {
            item.get("rendering_class").and_then(Value::as_str) == Some("evidence_digest")
        })
        .filter_map(|item| item.get("claim_id").and_then(Value::as_str))
        .map(|s| s.to_string())
        .collect();

    let required_sections = options.profile.required_sections();
    let mut sections_data: Vec<(&str, Vec<String>)> = required_sections
        .iter()
        .enumerate()
        .map(|(index, section_id)| {
            let mut ids = Vec::new();
            if index == 0 {
                ids.extend(claim_statement_ids.clone());
            }
            (*section_id, ids)
        })
        .collect();
    if !sections_data.is_empty() && !evidence_digest_ids.is_empty() {
        let target_index = if options.profile == Profile::HumanReview {
            sections_data.len().saturating_sub(2)
        } else {
            sections_data.len() - 1
        };
        for id in &evidence_digest_ids {
            if !sections_data[target_index].1.contains(id) {
                sections_data[target_index].1.push(id.clone());
            }
        }
    }
    let sections: Vec<Value> = sections_data
        .into_iter()
        .map(|(section_id, ids)| {
            obj(vec![
                ("section_id", string(section_id)),
                ("title", string(options.profile.section_title(section_id))),
                ("claim_ids", strings(&ids)),
            ])
        })
        .collect();

    let coverage_summary = obj(vec![
        ("coverage_status", string(coverage_status)),
        (
            "scope_hash",
            report_scope_hash.clone().unwrap_or(Value::Null),
        ),
        (
            "coverage_basis",
            obj(vec![
                (
                    "semantic_query_coverage",
                    string(projection.semantic_query_coverage),
                ),
                ("assurance_package_coverage", string(assurance_coverage)),
                (
                    "assurance_package_scope_hash",
                    scope_hash.clone().unwrap_or(Value::Null),
                ),
            ]),
        ),
        ("covered_items", strings(&claim_statement_ids)),
        ("omitted_items", Value::Array(omitted.clone())),
        ("included_modules", Value::Array(vec![string(&module_id)])),
        ("excluded_modules", Value::Array(Vec::new())),
        ("unresolved_dependencies", Value::Array(Vec::new())),
        (
            "analysis_boundaries",
            Value::Array(vec![Value::String(format!(
                "call graph of module {}",
                module_id
            ))]),
        ),
        ("unavailable_metadata", Value::Array(Vec::new())),
        ("uncovered_paths", Value::Array(Vec::new())),
        ("missing_or_stale_evidence", strings(&missing_evidence)),
    ]);

    let total = queue_items.len();
    let mut counts_by_status_map: BTreeMap<String, i64> = STATUSES
        .iter()
        .map(|status| (status.to_string(), 0))
        .collect();
    let mut counts_by_coverage_map: BTreeMap<&str, i64> =
        ["complete", "partial", "unknown", "not_applicable"]
            .iter()
            .map(|state| (*state, 0))
            .collect();
    for item in &queue_items {
        if let Some(status) = item.get("assurance_status").and_then(Value::as_str) {
            if let Some(count) = counts_by_status_map.get_mut(status) {
                *count += 1;
            }
        }
        if let Some(status) = item
            .get("coverage")
            .and_then(|c| c.get("status"))
            .and_then(Value::as_str)
        {
            if let Some(count) = counts_by_coverage_map.get_mut(status) {
                *count += 1;
            }
        }
    }
    let mut counts_by_status_obj = BTreeMap::new();
    for (status, count) in counts_by_status_map {
        counts_by_status_obj.insert(status, Value::Int(count));
    }
    let mut counts_by_coverage_obj = BTreeMap::new();
    for (state, count) in counts_by_coverage_map {
        counts_by_coverage_obj.insert(state.to_string(), Value::Int(count));
    }
    let summary = obj(vec![
        ("counts_by_status", Value::Object(counts_by_status_obj)),
        ("counts_by_coverage", Value::Object(counts_by_coverage_obj)),
        (
            "counts_by_domain",
            Value::Array(vec![obj(vec![
                ("domain", string("dep")),
                ("count", Value::Int(total as i64)),
            ])]),
        ),
        (
            "counts_by_severity",
            Value::Array(vec![obj(vec![
                ("label", string("unspecified")),
                ("count", Value::Int(total as i64)),
            ])]),
        ),
        ("total_claim_count", Value::Int(total as i64)),
        ("omitted_claim_count", Value::Int(omitted_count as i64)),
    ]);

    let semantic_diff = build_semantic_diff(
        options.baseline_tir.as_ref(),
        &projection,
        &tir_hash,
        &source_revision,
        &module_id,
    )?;

    let generation_timestamp = {
        let latest = package
            .get("evidence")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.get("created_at").and_then(Value::as_str))
                    .max()
                    .unwrap_or(DEFAULT_TIMESTAMP)
                    .to_string()
            })
            .unwrap_or_else(|| DEFAULT_TIMESTAMP.to_string());
        obj(vec![
            ("clock_source", string("deterministic_input_clock")),
            ("timestamp", Value::String(latest)),
        ])
    };

    let mut symbol_ids: Vec<String> = projection
        .declarations
        .iter()
        .map(|(symbol, _)| symbol.clone())
        .collect();
    symbol_ids.sort();

    let registry_version = get_str(&options.registry, "schema_version").unwrap_or("0.0.0");
    let dummy_hash = digest_record("0".repeat(64));
    let provenance_template = "tpl.claim_status_statement.v1";

    let review = obj(vec![
        ("state", string("needs_review")),
        (
            "required_reviews",
            Value::Array(vec![obj(vec![
                ("requirement_id", string("req_human_report_review")),
                ("scope", string("whole_report")),
                ("claim_ids", Value::Array(Vec::new())),
                ("reviewer_kind", string("human")),
                ("satisfied_by", Value::Array(Vec::new())),
            ])]),
        ),
        ("comments", Value::Array(Vec::new())),
        ("decision_ids", Value::Array(Vec::new())),
    ]);

    let provenance = obj(vec![
        (
            "generated_from",
            Value::Array(vec![
                string("tir"),
                string("evidence_package"),
                string("semantic_query"),
                string("tctl_registry"),
            ]),
        ),
        ("tir_hash", tir_hash.clone()),
        ("tir_schema_version", string(tir_version)),
        ("evidence_package_hash", package_hash.clone()),
        ("source_revision", string(&source_revision)),
        ("translator_version", string(TRANSLATOR_VERSION)),
        ("semantic_query_version", string(SEMANTIC_QUERY_VERSION)),
        (
            "tctl_registry",
            obj(vec![
                ("registry_id", string(crate::tctl::REGISTRY_ID)),
                ("registry_path", string(crate::tctl::REGISTRY_PATH)),
                ("registry_version", string(registry_version)),
            ]),
        ),
        ("validator_version", string(VALIDATOR_VERSION)),
        ("template_id", string(provenance_template)),
        ("template_version", string(TEMPLATE_VERSION)),
        ("staleness_state", string(&freshness)),
        ("report_schema_version", string("1.0")),
        ("report_content_hash", dummy_hash.clone()),
        ("supersedes", Value::Null),
        ("assurance_package_signature", Value::Null),
    ]);

    let tctl_placeholder = obj(vec![
        ("registry_id", string(crate::tctl::REGISTRY_ID)),
        ("registry_path", string(crate::tctl::REGISTRY_PATH)),
        ("registry_version", string(registry_version)),
        ("validator_version", string(VALIDATOR_VERSION)),
        ("findings", Value::Array(Vec::new())),
        ("status", string("valid")),
    ]);
    let validation_placeholder = obj(vec![
        ("validator_version", string(VALIDATOR_VERSION)),
        ("status", string("valid")),
        ("invalid_reason", Value::Null),
        ("findings", Value::Array(Vec::new())),
    ]);

    let mut report = obj(vec![
        ("record_kind", string("themis.translation_report.v1")),
        ("schema_version", string("1.0")),
        ("canonicalization_version", string("jcs-rfc8785-1")),
        ("report_id", string(&report_id)),
        ("profile", string(options.profile.as_str())),
        (
            "scope",
            obj(vec![
                (
                    "requested_scope",
                    Value::String(format!("module:{}", module_id)),
                ),
                ("module_ids", Value::Array(vec![string(&module_id)])),
                ("symbol_ids", strings(&symbol_ids)),
                (
                    "analysis_boundary",
                    string("single module analysis from canonical TIR"),
                ),
            ]),
        ),
        ("source_revision", string(&source_revision)),
        ("tir_hash", tir_hash.clone()),
        ("assurance_package_id", string(&package_id)),
        ("assurance_package_hash", package_hash.clone()),
        ("assumptions", strings(&report_assumptions)),
        ("sections", Value::Array(sections)),
        ("queue_items", Value::Array(queue_items.clone())),
        ("coverage_summary", coverage_summary),
        ("summary", summary),
        ("total_claim_count", Value::Int(total as i64)),
        ("omitted_claim_count", Value::Int(omitted_count as i64)),
        ("page_size", Value::Int(50)),
        ("cursor", Value::Null),
        ("ordering", string("claim_id_ascending")),
        ("large_report_threshold", Value::Int(200)),
        ("semantic_diff", semantic_diff),
        ("review", review),
        ("tctl_validation", tctl_placeholder.clone()),
        ("validation", validation_placeholder.clone()),
        ("provenance", provenance.clone()),
        ("generation_status", string("generated")),
        ("generation_timestamp", generation_timestamp),
        ("report_content_hash", dummy_hash.clone()),
    ]);

    let evidence_ref = options.evidence.as_ref();
    let tctl = crate::tctl::tctl_validate_report(&report, &options.registry)?;
    if let Some(map) = obj_mut(&mut report) {
        map.insert("tctl_validation".to_string(), tctl.clone());
    }
    let provisional =
        validate_report_with_flags(&report, evidence_ref, &options.registry, false, true);
    if let Some(map) = obj_mut(&mut report) {
        map.insert("validation".to_string(), provisional.clone());
        let status = provisional
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or("invalid");
        map.insert(
            "generation_status".to_string(),
            string(if status == "valid" {
                "generated"
            } else {
                "invalid"
            }),
        );
    }
    let hash = report_content_hash_internal(&report)?;
    if let Some(map) = obj_mut(&mut report) {
        map.insert("report_content_hash".to_string(), hash.clone());
        if let Some(provenance) = map.get_mut("provenance") {
            if let Some(prov) = crate::util::obj_mut(provenance) {
                prov.insert("report_content_hash".to_string(), hash.clone());
            }
        }
    }

    for _ in 0..2 {
        let full_tctl = crate::tctl::tctl_validate_report(&report, &options.registry)?;
        let full_validation =
            validate_report_with_flags(&report, evidence_ref, &options.registry, true, false);
        let embedded_tctl = report
            .get("tctl_validation")
            .cloned()
            .unwrap_or(Value::Null);
        let embedded_validation = report.get("validation").cloned().unwrap_or(Value::Null);
        if full_tctl == embedded_tctl && full_validation == embedded_validation {
            break;
        }
        if let Some(map) = obj_mut(&mut report) {
            map.insert("tctl_validation".to_string(), full_tctl);
            map.insert("validation".to_string(), full_validation.clone());
            let status = full_validation
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("invalid");
            map.insert(
                "generation_status".to_string(),
                string(if status == "valid" {
                    "generated"
                } else {
                    "invalid"
                }),
            );
        }
        let hash = report_content_hash_internal(&report)?;
        if let Some(map) = obj_mut(&mut report) {
            map.insert("report_content_hash".to_string(), hash.clone());
            if let Some(provenance) = map.get_mut("provenance") {
                if let Some(prov) = obj_mut(provenance) {
                    prov.insert("report_content_hash".to_string(), hash.clone());
                }
            }
        }
    }
    Ok(report)
}

#[allow(clippy::too_many_arguments)]
fn build_item(
    claim_id: &str,
    subject_id: &str,
    statement: &str,
    claim_kind: &str,
    assurance_status: &str,
    assurance_claim_ids: Vec<String>,
    semantic_fact_ids: Vec<String>,
    evidence_ids: &[String],
    evidence_refs: Vec<Value>,
    assumption_ids: &[String],
    status_basis: Value,
    source_ref: Value,
    rendering_class: &str,
    template_id: &str,
    coverage_status: &str,
    scope_hash: &Option<Value>,
    profile: &str,
    report_id: &str,
    source_revision: &str,
    tir_hash: &Value,
) -> Value {
    obj(vec![
        ("claim_id", string(claim_id)),
        ("report_id", string(&report_id)),
        ("schema_version", string("1.0")),
        ("profile", string(profile)),
        ("subject_id", string(subject_id)),
        ("statement", string(statement)),
        ("claim_kind", string(claim_kind)),
        ("assurance_status", string(assurance_status)),
        ("assurance_claim_ids", strings(&assurance_claim_ids)),
        ("semantic_fact_ids", strings(&semantic_fact_ids)),
        ("evidence_ids", strings(evidence_ids)),
        ("evidence_refs", Value::Array(evidence_refs)),
        ("assumption_ids", strings(assumption_ids)),
        ("status_basis", status_basis),
        ("source_ref", source_ref),
        ("rendering_class", string(rendering_class)),
        ("rendered", rendered(template_id, claim_id)),
        (
            "coverage",
            per_item_coverage(coverage_status, scope_hash, subject_id),
        ),
        (
            "limitations",
            item_limitations(coverage_status, assurance_status, claim_id),
        ),
        ("source_revision", string(source_revision)),
        ("tir_hash", tir_hash.clone()),
    ])
}

fn snapshot_class_value(snapshot: &Value, class: &str) -> Value {
    snapshot.get(class).cloned().unwrap_or(Value::Null)
}

fn snapshot_fact_classes(snapshot: &Value) -> Vec<String> {
    FACT_CLASSES
        .iter()
        .filter(|class| !matches!(snapshot_class_value(snapshot, class), Value::Null))
        .map(|class| class.to_string())
        .collect()
}

fn filtered_snapshot(snapshot: &Value, classes: &[String]) -> Value {
    let mut map = BTreeMap::new();
    for class in classes {
        let value = snapshot_class_value(snapshot, class);
        if !matches!(value, Value::Null) {
            map.insert(class.clone(), value);
        }
    }
    Value::Object(map)
}

fn classify_change(fact_classes: &[String]) -> &'static str {
    let has = |names: &[&str]| fact_classes.iter().any(|c| names.contains(&c.as_str()));
    if has(&["effects", "capabilities"]) {
        "capability_effect_change"
    } else if has(&["signature", "kind", "types"]) {
        "contract_change"
    } else if has(&["ownership", "lifetime"]) {
        "resource_behavior_change"
    } else {
        "observable_semantic_change"
    }
}

fn tir_claim_id(symbol_id: &str) -> String {
    valid_id_with_prefix("clm_tir_", symbol_id, 56)
}

fn artifact_ref(source_revision: &str, tir_hash: &Value) -> Value {
    obj(vec![
        ("source_revision", string(source_revision)),
        ("tir_hash", tir_hash.clone()),
    ])
}

fn build_semantic_diff(
    baseline: Option<&Value>,
    projection: &Projection,
    after_hash: &Value,
    after_rev: &str,
    module_id: &str,
) -> Result<Value, String> {
    let after_ref = artifact_ref(after_rev, after_hash);
    let Some(baseline) = baseline else {
        return Ok(obj(vec![
            ("diff_schema_version", string("1.0")),
            ("baseline", string("none")),
            ("before", Value::Null),
            ("after", after_ref),
            ("semantic_changes", Value::Array(Vec::new())),
            ("textual_changes", Value::Array(Vec::new())),
            ("semantic_equivalent", Value::Bool(true)),
        ]));
    };
    let before_version = get_str(baseline, "tir_schema_version")
        .ok_or_else(|| "baseline TIR tir_schema_version is missing".to_string())?;
    if !TIR_VERSIONS.contains(&before_version) {
        return Err(format!(
            "unsupported baseline TIR schema version {}",
            before_version
        ));
    }
    let before_proj = project_tir(baseline)?;
    let before_ref = artifact_ref(&before_proj.source_revision, &before_proj.tir_hash);
    let mut symbols: BTreeSet<String> = BTreeSet::new();
    for symbol in before_proj.snapshots.keys() {
        symbols.insert(symbol.clone());
    }
    for symbol in projection.snapshots.keys() {
        symbols.insert(symbol.clone());
    }
    let mut semantic_changes: Vec<Value> = Vec::new();
    let mut textual_changes: Vec<Value> = Vec::new();
    let mut counter: usize = 0;
    let mut next_entry_id = || {
        counter += 1;
        format!("dif_{:04}", counter)
    };
    for symbol in symbols {
        let before_snapshot = before_proj.snapshots.get(&symbol);
        let after_snapshot = projection.snapshots.get(&symbol);
        match (before_snapshot, after_snapshot) {
            (None, None) => continue,
            (None, Some(after_snapshot)) => {
                let fact_classes = snapshot_fact_classes(after_snapshot);
                if fact_classes.is_empty() {
                    continue;
                }
                let after_filtered = filtered_snapshot(after_snapshot, &fact_classes);
                let is_fn = after_snapshot.get("kind").and_then(Value::as_str) == Some("fn");
                semantic_changes.push(obj(vec![
                    ("entry_id", Value::String(next_entry_id())),
                    ("change_kind", string(classify_change(&fact_classes))),
                    ("symbol_change", string("added")),
                    ("subject_id", string(&symbol)),
                    ("fact_classes", strings(&fact_classes)),
                    ("before", Value::Null),
                    ("after", after_filtered),
                    ("before_claim_id", Value::Null),
                    (
                        "after_claim_id",
                        if is_fn {
                            Value::String(tir_claim_id(&symbol))
                        } else {
                            Value::Null
                        },
                    ),
                    ("semantic_equivalent", Value::Bool(false)),
                    ("evidence_ids_added", Value::Array(Vec::new())),
                    ("evidence_ids_removed", Value::Array(Vec::new())),
                ]));
            }
            (Some(before_snapshot), None) => {
                let fact_classes = snapshot_fact_classes(before_snapshot);
                if fact_classes.is_empty() {
                    continue;
                }
                let before_filtered = filtered_snapshot(before_snapshot, &fact_classes);
                let is_fn = before_snapshot.get("kind").and_then(Value::as_str) == Some("fn");
                semantic_changes.push(obj(vec![
                    ("entry_id", Value::String(next_entry_id())),
                    ("change_kind", string(classify_change(&fact_classes))),
                    ("symbol_change", string("removed")),
                    ("subject_id", string(&symbol)),
                    ("fact_classes", strings(&fact_classes)),
                    ("before", before_filtered),
                    ("after", Value::Null),
                    (
                        "before_claim_id",
                        if is_fn {
                            Value::String(tir_claim_id(&symbol))
                        } else {
                            Value::Null
                        },
                    ),
                    ("after_claim_id", Value::Null),
                    ("semantic_equivalent", Value::Bool(false)),
                    ("evidence_ids_added", Value::Array(Vec::new())),
                    ("evidence_ids_removed", Value::Array(Vec::new())),
                ]));
            }
            (Some(before_snapshot), Some(after_snapshot)) => {
                let changed: Vec<String> = FACT_CLASSES
                    .iter()
                    .filter(|class| {
                        snapshot_class_value(before_snapshot, class)
                            != snapshot_class_value(after_snapshot, class)
                    })
                    .map(|class| class.to_string())
                    .collect();
                if changed.is_empty() {
                    continue;
                }
                let before_filtered = filtered_snapshot(before_snapshot, &changed);
                let after_filtered = filtered_snapshot(after_snapshot, &changed);
                let before_is_fn =
                    before_snapshot.get("kind").and_then(Value::as_str) == Some("fn");
                let after_is_fn = after_snapshot.get("kind").and_then(Value::as_str) == Some("fn");
                semantic_changes.push(obj(vec![
                    ("entry_id", Value::String(next_entry_id())),
                    ("change_kind", string(classify_change(&changed))),
                    ("symbol_change", string("changed")),
                    ("subject_id", string(&symbol)),
                    ("fact_classes", strings(&changed)),
                    ("before", before_filtered),
                    ("after", after_filtered),
                    (
                        "before_claim_id",
                        if before_is_fn {
                            Value::String(tir_claim_id(&symbol))
                        } else {
                            Value::Null
                        },
                    ),
                    (
                        "after_claim_id",
                        if after_is_fn {
                            Value::String(tir_claim_id(&symbol))
                        } else {
                            Value::Null
                        },
                    ),
                    ("semantic_equivalent", Value::Bool(false)),
                    ("evidence_ids_added", Value::Array(Vec::new())),
                    ("evidence_ids_removed", Value::Array(Vec::new())),
                ]));
            }
        }
    }
    if semantic_changes.is_empty()
        && (before_proj.source_revision != after_rev || before_proj.tir_hash != *after_hash)
    {
        let change_kind = if before_proj.source_revision != after_rev {
            "textual_source_change"
        } else {
            "tir_structural_change"
        };
        textual_changes.push(obj(vec![
            ("entry_id", Value::String(next_entry_id())),
            ("change_kind", string(change_kind)),
            ("subject_id", string(module_id)),
            ("semantic_equivalent", Value::Bool(true)),
            (
                "detail",
                string("The source revision or TIR hash changed without a semantic fact change."),
            ),
        ]));
    }
    let semantic_equivalent = semantic_changes.is_empty();
    Ok(obj(vec![
        ("diff_schema_version", string("1.0")),
        ("baseline", string("prior_reviewed_revision")),
        ("before", before_ref),
        ("after", after_ref),
        ("semantic_changes", Value::Array(semantic_changes)),
        ("textual_changes", Value::Array(textual_changes)),
        ("semantic_equivalent", Value::Bool(semantic_equivalent)),
    ]))
}
