//! Deterministic LOAD/MIG fixture builders and runners (THEMIS-REVEVO-001
//! sections 6.2 and 6.3). No clock, no threads, standard library only.

use std::collections::BTreeMap;
use std::path::PathBuf;

use themis_bytecode::{
    Container, Header, Provenance, Section, TirHash, TypeToken, CODE_TAG, FORMAT_VERSION, MAGIC,
    REQUIRED_BIT, REQUIRED_TAG, SCHEMA_VERSION,
};
use themis_vm::Value;

use crate::evolution as evo;
use crate::evolution::{
    generation_name, json_escape, AbiProfile, Carrier, EvolutionErrorCode, EvolutionRuntime,
    FieldLayoutEntry, GenerationState, HandleCategory, MigrationAction, MigrationDirection,
    MigrationRequest, NativeExecutable, NativeFunction, NativeObject, NativeSymbol,
    ReloadableUnitManifest, ReplacementOutcome, RollbackResultKind, RollbackStateMigration,
    ShaRecord, StateMap, StateMigrationContract, StateTransform, Tier, UnitArtifact,
    ValidationCheck, NATIVE_OBJECT_FORMAT_VERSION, RECORD_SCHEMA_VERSION,
};

pub struct FixtureOutcome {
    pub fixture_id: String,
    pub passed: bool,
    pub details: Vec<String>,
    pub records: Vec<String>,
}

impl FixtureOutcome {
    pub fn to_json(&self) -> String {
        let bool_text = if self.passed { "true" } else { "false" };
        format!(
            "{{\"fixture_id\":\"{}\",\"passed\":{},\"details\":[{}],\"records\":[{}]}}",
            json_escape(&self.fixture_id),
            bool_text,
            self.details
                .iter()
                .map(|detail| format!("\"{}\"", json_escape(detail)))
                .collect::<Vec<_>>()
                .join(","),
            self.records
                .iter()
                .map(|record| format!("\"{}\"", json_escape(record)))
                .collect::<Vec<_>>()
                .join(",")
        )
    }
}

pub const FIXTURE_IDS: [&str; 6] = [
    "LOAD-01", "LOAD-02", "LOAD-03", "LOAD-04", "LOAD-05", "MIG-01",
];

pub fn fixture_digest(seed: char) -> ShaRecord {
    assert!(
        matches!(seed, '0'..='9' | 'a'..='f'),
        "fixture digest seed must be a lowercase hex character"
    );
    ShaRecord {
        canonicalization_version: "jcs-rfc8785-1".to_string(),
        hash_algorithm: "sha-256".to_string(),
        digest: std::iter::repeat(seed).take(64).collect(),
    }
}

pub fn build_container(
    module_id: &str,
    generation_name: &str,
    function_id: &str,
    params: &[(&str, &str)],
    result_type: &str,
    result_value: i64,
    digest_seed: char,
    export_symbol: &str,
) -> Container {
    let facts = ["ownership", "lifetime", "effect", "capability"]
        .iter()
        .map(|obligation| {
            format!(
                "{{\"analysis\":\"complete\",\"coverage\":\"absent\",\"fragment\":\"in\",\"obligation\":\"{}\",\"subject\":\"{}\"}}",
                obligation,
                json_escape(function_id)
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let params_json = params
        .iter()
        .map(|(id, ty)| {
            format!(
                "{{\"id\":\"{}\",\"type\":\"{}\"}}",
                json_escape(id),
                json_escape(ty)
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let exports_json = format!(
        "[{{\"function_id\":\"{}\",\"symbol\":\"{}\"}}]",
        json_escape(function_id),
        json_escape(export_symbol)
    );
    let functions_json = format!(
        "[{{\"function_id\":\"{}\",\"params\":[{}],\"result\":\"{}\"}}]",
        json_escape(function_id),
        params_json,
        json_escape(result_type)
    );
    let module_payload = format!(
        "{{\"kind\":\"module\",\"module_id\":\"{}\",\"generation_id\":\"{}\",\"exports\":{},\"functions\":{},\"facts\":[{}]}}",
        json_escape(module_id),
        json_escape(generation_name),
        exports_json,
        functions_json,
        facts
    )
    .into_bytes();
    let code_payload = format!(
        "{{\"functions\":[{{\"body\":{{\"items\":[{{\"id\":\"v0\",\"literal\":{},\"op\":\"const\",\"type\":\"{}\"}}],\"term\":{{\"op\":\"return\",\"value\":\"v0\"}}}},\"function_id\":\"{}\"}}],\"kind\":\"code\"}}",
        result_value,
        json_escape(result_type),
        json_escape(function_id)
    )
    .into_bytes();
    let digest = fixture_digest(digest_seed);
    Container {
        magic: MAGIC.to_string(),
        format_version: FORMAT_VERSION.to_string(),
        schema_version: SCHEMA_VERSION.to_string(),
        header: Header {
            module_id: module_id.to_string(),
            generation_id: generation_name.to_string(),
            tir_hash: TirHash {
                canonicalization_version: digest.canonicalization_version,
                hash_algorithm: digest.hash_algorithm,
                digest: digest.digest,
            },
            provenance: Provenance {
                compiler_version: "0.0.1".to_string(),
                toolchain_pin: None,
            },
        },
        sections: vec![
            Section {
                tag: REQUIRED_TAG,
                flags: REQUIRED_BIT,
                payload: module_payload,
            },
            Section {
                tag: CODE_TAG,
                flags: 0,
                payload: code_payload,
            },
        ],
    }
}

pub fn manifest_for(
    module_id: &str,
    generation_name: &str,
    dispatch_slots: Vec<evo::DispatchSlot>,
    digest_seed: char,
) -> ReloadableUnitManifest {
    ReloadableUnitManifest {
        record_kind: "themis.reloadable_unit_manifest.v1".to_string(),
        schema_version: RECORD_SCHEMA_VERSION.to_string(),
        module_id: module_id.to_string(),
        generation: generation_name.to_string(),
        tier: Tier::L4,
        carrier: Carrier::Bytecode,
        tir_hash: fixture_digest(digest_seed),
        bytecode_version: Some(FORMAT_VERSION.to_string()),
        abi_profile: AbiProfile {
            abi_profile_version: "0.0.1".to_string(),
            target_triple: "arm64-apple-macosx14.0.0".to_string(),
            structures: vec![
                "fat_value".to_string(),
                "handle".to_string(),
                "record".to_string(),
                "scalar".to_string(),
            ],
        },
        field_layout: Some(fixture_field_layout()),
        dispatch_slots,
    }
}

/// One entry of the fixture record field layout (LOAD-05).
pub fn field_entry(
    record: &str,
    field: &str,
    offset: u64,
    size: u64,
    field_type: &str,
) -> FieldLayoutEntry {
    FieldLayoutEntry {
        record: record.to_string(),
        field: field.to_string(),
        offset,
        size,
        field_type: field_type.to_string(),
    }
}

/// The deterministic per-record field layout shared by the LOAD fixtures.
///
/// Record `Order` holds `id: i64` at offset 0, `amount: i64` at offset 8 and
/// `note: text` at offset 16; entries are sorted by record then field.
pub fn fixture_field_layout() -> Vec<FieldLayoutEntry> {
    vec![
        field_entry("Order", "amount", 8, 8, "i64"),
        field_entry("Order", "id", 0, 8, "i64"),
        field_entry("Order", "note", 16, 16, "text"),
    ]
}

pub fn slot(export_name: &str, target_symbol: &str) -> evo::DispatchSlot {
    evo::DispatchSlot {
        export_name: export_name.to_string(),
        slot_symbol: format!("themis_slot_{}", target_symbol),
        target_symbol: target_symbol.to_string(),
    }
}

pub fn unit(
    module_id: &str,
    n: u64,
    function_id: &str,
    export_name: &str,
    result_value: i64,
    seed: char,
) -> (ReloadableUnitManifest, UnitArtifact) {
    let generation = generation_name(module_id, n);
    let container = build_container(
        module_id,
        &generation,
        function_id,
        &[],
        "i64",
        result_value,
        seed,
        export_name,
    );
    let manifest = manifest_for(
        module_id,
        &generation,
        vec![slot(export_name, function_id)],
        seed,
    );
    (manifest, UnitArtifact::Container(container))
}

pub fn unit_with_blocks(
    module_id: &str,
    n: u64,
    function_id: &str,
    export_name: &str,
    result_value: i64,
    seed: char,
    export_suffix: &str,
) -> (ReloadableUnitManifest, UnitArtifact) {
    let generation = generation_name(module_id, n);
    let export = format!("{}{}", export_name, export_suffix);
    let container = build_container(
        module_id,
        &generation,
        function_id,
        &[],
        "i64",
        result_value,
        seed,
        &export,
    );
    let manifest = manifest_for(
        module_id,
        &generation,
        vec![slot(&export, function_id)],
        seed,
    );
    (manifest, UnitArtifact::Container(container))
}

pub fn unit_with_params(
    module_id: &str,
    n: u64,
    function_id: &str,
    export_name: &str,
    params: &[(&str, &str)],
    result_value: i64,
    seed: char,
) -> (ReloadableUnitManifest, UnitArtifact) {
    let generation = generation_name(module_id, n);
    let container = build_container(
        module_id,
        &generation,
        function_id,
        params,
        "i64",
        result_value,
        seed,
        export_name,
    );
    let manifest = manifest_for(
        module_id,
        &generation,
        vec![slot(export_name, function_id)],
        seed,
    );
    (manifest, UnitArtifact::Container(container))
}

/// Build an L0-L3 `aot_native` reloadable unit.
///
/// The manifest is carried as `aot_native` with `bytecode_version` null and
/// the given tier; the artifact is a decoded native object whose native symbol
/// table maps the dispatch target to a deterministic constant result. `tier`
/// must be L0, L1, L2 or L3.
pub fn native_unit(
    module_id: &str,
    n: u64,
    function_id: &str,
    export_name: &str,
    result_value: i64,
    seed: char,
    tier: Tier,
) -> (ReloadableUnitManifest, UnitArtifact) {
    assert!(
        matches!(tier, Tier::L0 | Tier::L1 | Tier::L2 | Tier::L3),
        "native_unit requires an L0-L3 tier"
    );
    let generation = generation_name(module_id, n);
    let mut manifest = manifest_for(
        module_id,
        &generation,
        vec![slot(export_name, function_id)],
        seed,
    );
    manifest.tier = tier;
    manifest.carrier = Carrier::AotNative;
    manifest.bytecode_version = None;
    let object = NativeObject {
        format_version: NATIVE_OBJECT_FORMAT_VERSION.to_string(),
        module_id: module_id.to_string(),
        generation_id: generation,
        tir_hash: fixture_digest(seed),
        abi_profile: manifest.abi_profile.clone(),
        symbols: BTreeMap::from([(
            function_id.to_string(),
            NativeSymbol {
                params: Vec::new(),
                result: TypeToken::I64,
                implementation: NativeFunction::Constant(Value::I64(result_value)),
            },
        )]),
    };
    (manifest, UnitArtifact::Native(object))
}

/// Build an L0-L3 `aot_native` unit whose dispatch symbol executes a native
/// executable produced from the unit by the native toolchain.
///
/// The executable entry point is the nullary `i64` `themis_main` of
/// `themis-build` executable mode; the runtime spawns `program` and maps its
/// exit status to the symbol result. The native object metadata (module id,
/// generation, `tir_hash`, ABI profile) is supplied by the caller and must
/// equal the `themis.module_meta.v1` identity embedded in the executable.
pub fn native_executable_unit(
    module_id: &str,
    n: u64,
    export_name: &str,
    program: PathBuf,
    seed: char,
    tier: Tier,
) -> (ReloadableUnitManifest, UnitArtifact) {
    assert!(
        matches!(tier, Tier::L0 | Tier::L1 | Tier::L2 | Tier::L3),
        "native_executable_unit requires an L0-L3 tier"
    );
    let generation = generation_name(module_id, n);
    let mut manifest = manifest_for(
        module_id,
        &generation,
        vec![slot(export_name, "themis_main")],
        seed,
    );
    manifest.tier = tier;
    manifest.carrier = Carrier::AotNative;
    manifest.bytecode_version = None;
    let object = NativeObject {
        format_version: NATIVE_OBJECT_FORMAT_VERSION.to_string(),
        module_id: module_id.to_string(),
        generation_id: generation,
        tir_hash: fixture_digest(seed),
        abi_profile: manifest.abi_profile.clone(),
        symbols: BTreeMap::from([(
            "themis_main".to_string(),
            NativeSymbol {
                params: Vec::new(),
                result: TypeToken::I64,
                implementation: NativeFunction::Executable(NativeExecutable {
                    program,
                    working_dir: None,
                }),
            },
        )]),
    };
    (manifest, UnitArtifact::Native(object))
}

fn unit_for_path(
    native_path: bool,
    module_id: &str,
    n: u64,
    function_id: &str,
    export_name: &str,
    result_value: i64,
    seed: char,
) -> (ReloadableUnitManifest, UnitArtifact) {
    if native_path {
        native_unit(
            module_id,
            n,
            function_id,
            export_name,
            result_value,
            seed,
            Tier::L2,
        )
    } else {
        unit(module_id, n, function_id, export_name, result_value, seed)
    }
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

fn new_runtime() -> EvolutionRuntime {
    EvolutionRuntime::new(fixture_digest('b'))
}

fn ck(passed: &mut bool, details: &mut Vec<String>, cond: bool, message: impl Into<String>) {
    let message = message.into();
    if cond {
        details.push(format!("ok: {}", message));
    } else {
        *passed = false;
        details.push(format!("FAIL: {}", message));
    }
}

fn ck_for(
    passed: &mut bool,
    details: &mut Vec<String>,
    path: &str,
    cond: bool,
    message: impl Into<String>,
) {
    let message = format!("{}: {}", path, message.into());
    ck(passed, details, cond, message);
}

fn std_checks() -> Vec<ValidationCheck> {
    vec![
        ValidationCheck {
            check_id: "STATE_FIELDS_PRESENT".to_string(),
            description: "every before field present in state".to_string(),
        },
        ValidationCheck {
            check_id: "TRANSFORM_COVERAGE".to_string(),
            description: "every before field covered by a rule".to_string(),
        },
    ]
}

fn contract(
    migration_id: &str,
    from_generation: &str,
    to_generation: &str,
    state_schema_before: &str,
    state_schema_after: &str,
    direction: MigrationDirection,
    transform_rules: &[&str],
    validation_checks: Vec<ValidationCheck>,
    incompatible_fields: &[&str],
) -> StateMigrationContract {
    StateMigrationContract {
        record_kind: "themis.state_migration_contract.v1".to_string(),
        schema_version: RECORD_SCHEMA_VERSION.to_string(),
        migration_id: migration_id.to_string(),
        from_generation: from_generation.to_string(),
        to_generation: to_generation.to_string(),
        state_schema_before: state_schema_before.to_string(),
        state_schema_after: state_schema_after.to_string(),
        direction,
        transform_rules: transform_rules
            .iter()
            .map(|rule| rule.to_string())
            .collect(),
        validation_checks,
        incompatible_fields: incompatible_fields
            .iter()
            .map(|field| field.to_string())
            .collect(),
    }
}

fn state_map(pairs: &[(&str, &str)]) -> StateMap {
    pairs
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

fn state_transform(field_map: &[(&str, &str)], defaults: &[(&str, &str)]) -> StateTransform {
    StateTransform {
        field_map: field_map
            .iter()
            .map(|(field, target)| (field.to_string(), target.to_string()))
            .collect::<BTreeMap<_, _>>(),
        defaults: defaults
            .iter()
            .map(|(target, value)| (target.to_string(), value.to_string()))
            .collect::<BTreeMap<_, _>>(),
    }
}

fn has_generation(
    evidence: &evo::RuntimeEvidence,
    generation: &str,
    state: GenerationState,
) -> bool {
    evidence
        .module_generations
        .iter()
        .any(|entry| entry.generation == generation && entry.state == state)
}

fn has_replacement_outcome(evidence: &evo::RuntimeEvidence, outcome: ReplacementOutcome) -> bool {
    evidence
        .replacement_events
        .iter()
        .any(|event| event.outcome == outcome)
}

fn validation_records(rt: &EvolutionRuntime, out: &mut Vec<String>) {
    for validation in rt.migration_validations() {
        out.push(validation.to_json());
    }
}

// ---------------------------------------------------------------------------
// Fixture runners
// ---------------------------------------------------------------------------

fn run_load_01() -> Result<FixtureOutcome, String> {
    let mut rt = new_runtime();
    let module = "fixture.revevo.order";
    let generation = "fixture.revevo.order@g1";
    let (manifest, artifact) = unit(module, 1, "f.place", "place_order", 1, '1');
    let loaded = rt
        .load_unit(&manifest, artifact)
        .map_err(|error| format!("LOAD-01 load failed: {}", error))?;

    let mut passed = true;
    let mut details = Vec::new();
    ck(
        &mut passed,
        &mut details,
        loaded.number == 1,
        "generation number is 1",
    );
    ck(
        &mut passed,
        &mut details,
        loaded.name == generation,
        "generation name is fixture.revevo.order@g1",
    );
    ck(
        &mut passed,
        &mut details,
        rt.current_generation(module).map(|g| g.name) == Some(generation.to_string()),
        "current generation is @g1",
    );
    ck(
        &mut passed,
        &mut details,
        rt.old_generation(module).is_none(),
        "old generation is absent",
    );
    let target = rt.dispatch_target(module, "place_order");
    ck(
        &mut passed,
        &mut details,
        target.as_ref().map(|t| t.target_symbol.as_str()) == Some("f.place"),
        "dispatch target_symbol is f.place",
    );
    ck(
        &mut passed,
        &mut details,
        target.as_ref().map(|t| t.generation.as_str()) == Some(generation),
        "dispatch generation is @g1",
    );
    ck(
        &mut passed,
        &mut details,
        rt.export_table(module).len() == 1,
        "export table has 1 slot",
    );
    ck(
        &mut passed,
        &mut details,
        rt.call(module, "place_order", &[]) == Ok(Value::I64(1)),
        "call returns 1",
    );

    let evidence = rt.runtime_evidence();
    let evidence_json = evidence.to_json();
    ck(
        &mut passed,
        &mut details,
        has_generation(&evidence, generation, GenerationState::Current),
        "evidence has current generation @g1",
    );
    ck(
        &mut passed,
        &mut details,
        has_replacement_outcome(&evidence, ReplacementOutcome::Committed),
        "evidence has committed replacement event",
    );
    ck(
        &mut passed,
        &mut details,
        evidence_json.contains("\"state\":\"current\"")
            && evidence_json.contains("\"generation\":\"fixture.revevo.order@g1\"")
            && evidence_json.contains("\"outcome\":\"committed\""),
        "evidence JSON carries current generation and committed event",
    );

    let records = vec![evidence_json, manifest.to_json()];
    Ok(FixtureOutcome {
        fixture_id: "LOAD-01".to_string(),
        passed,
        details,
        records,
    })
}

fn load_02_path(path: &str, native_path: bool) -> Result<(bool, Vec<String>, Vec<String>), String> {
    let mut rt = new_runtime();
    let module = "fixture.revevo.order";
    let g1 = "fixture.revevo.order@g1";
    let g2 = "fixture.revevo.order@g2";
    let (m1, a1) = unit_for_path(native_path, module, 1, "f.place", "place_order", 1, '1');
    rt.load_unit(&m1, a1)
        .map_err(|error| format!("LOAD-02 {} load g1 failed: {}", path, error))?;
    let frame = rt
        .enter(module, "place_order")
        .map_err(|error| format!("LOAD-02 {} enter failed: {}", path, error))?;

    let (m2, a2) = unit_for_path(native_path, module, 2, "f.place", "place_order", 2, '2');
    let replaced = rt
        .replace_unit(&m2, a2, None)
        .map_err(|error| format!("LOAD-02 {} replace failed: {}", path, error))?;

    let mut passed = true;
    let mut details = Vec::new();
    ck_for(
        &mut passed,
        &mut details,
        path,
        replaced.generation.name == g2,
        "g2 is current",
    );
    ck_for(
        &mut passed,
        &mut details,
        path,
        rt.current_generation(module).map(|g| g.name) == Some(g2.to_string()),
        "runtime current is g2",
    );
    ck_for(
        &mut passed,
        &mut details,
        path,
        rt.old_generation(module).map(|g| g.name) == Some(g1.to_string()),
        "runtime old is g1",
    );
    ck_for(
        &mut passed,
        &mut details,
        path,
        rt.call(module, "place_order", &[]) == Ok(Value::I64(2)),
        "new call enters g2 and returns 2",
    );
    ck_for(
        &mut passed,
        &mut details,
        path,
        frame.invoke(&[]) == Ok(Value::I64(1)),
        "live frame completes on g1 and returns 1",
    );

    let report = rt
        .reachability_report(module, g1)
        .map_err(|error| format!("LOAD-02 {} report failed: {}", path, error))?;
    ck_for(
        &mut passed,
        &mut details,
        path,
        report.reachable_resources.len() == 1,
        "report lists 1 resource",
    );
    ck_for(
        &mut passed,
        &mut details,
        path,
        report.reachable_resources.first().map(|r| r.category) == Some(HandleCategory::StackFrame),
        "report resource category is stack_frame",
    );
    ck_for(
        &mut passed,
        &mut details,
        path,
        !report.reclaimable,
        "report reclaimable is false",
    );
    let report_json = report.to_json();

    let error = rt
        .unload(module, g1)
        .expect_err("LOAD-02 unload while frame held must fail");
    ck_for(
        &mut passed,
        &mut details,
        path,
        error.code == EvolutionErrorCode::Reachable,
        "unload error code is Reachable",
    );
    ck_for(
        &mut passed,
        &mut details,
        path,
        !error.resources.is_empty(),
        "unload error carries resources",
    );
    ck_for(
        &mut passed,
        &mut details,
        path,
        error.message.contains("REV-E-REACHABLE"),
        "unload error message contains REV-E-REACHABLE",
    );
    ck_for(
        &mut passed,
        &mut details,
        path,
        rt.old_generation(module).map(|g| g.name) == Some(g1.to_string()),
        "old g1 still present after rejected unload",
    );

    rt.release_handle(frame.handle_id())
        .map_err(|error| format!("LOAD-02 {} release failed: {}", path, error))?;
    drop(frame);
    let report_empty = rt
        .reachability_report(module, g1)
        .map_err(|error| format!("LOAD-02 {} empty report failed: {}", path, error))?;
    ck_for(
        &mut passed,
        &mut details,
        path,
        report_empty.reachable_resources.is_empty() && report_empty.reclaimable,
        "report empty and reclaimable after release",
    );
    let quiescence = rt
        .quiesce(module, g1)
        .map_err(|error| format!("LOAD-02 {} quiesce failed: {}", path, error))?;
    ck_for(
        &mut passed,
        &mut details,
        path,
        quiescence.accepted,
        "quiesce accepted",
    );
    ck_for(
        &mut passed,
        &mut details,
        path,
        quiescence.accepted_after_seq.is_some(),
        "quiesce accepted_after_seq is set",
    );
    let quiescence_json = quiescence.to_json();
    let unloaded = rt
        .unload(module, g1)
        .map_err(|error| format!("LOAD-02 {} unload failed: {}", path, error))?;
    ck_for(
        &mut passed,
        &mut details,
        path,
        unloaded.generation.name == g1,
        "unload returns g1",
    );
    ck_for(
        &mut passed,
        &mut details,
        path,
        rt.is_generation_reclaimed(module, g1),
        "g1 reclaimed flag is true",
    );
    ck_for(
        &mut passed,
        &mut details,
        path,
        rt.call(module, "place_order", &[]) == Ok(Value::I64(2)),
        "call still returns 2 after unload g1",
    );
    let evidence = rt.runtime_evidence();
    let expected_carrier = if native_path {
        Carrier::AotNative
    } else {
        Carrier::Bytecode
    };
    let expected_tier = if native_path { Tier::L2 } else { Tier::L4 };
    ck_for(
        &mut passed,
        &mut details,
        path,
        !evidence.module_generations.is_empty()
            && evidence
                .module_generations
                .iter()
                .all(|g| g.carrier == expected_carrier && g.tier == expected_tier),
        "evidence records the expected carrier and tier for both generations",
    );

    let tables = vec![report_json, quiescence_json, evidence.to_json()];
    Ok((passed, details, tables))
}

fn run_load_02() -> Result<FixtureOutcome, String> {
    let (vm_passed, mut details, vm_records) = load_02_path("vm", false)?;
    let (native_passed, native_details, native_records) = load_02_path("native", true)?;
    details.extend(native_details);
    let mut records = vm_records;
    records.extend(native_records);
    Ok(FixtureOutcome {
        fixture_id: "LOAD-02".to_string(),
        passed: vm_passed && native_passed,
        details,
        records,
    })
}

fn load_03_path(path: &str, native_path: bool) -> Result<(bool, Vec<String>, Vec<String>), String> {
    let mut rt = new_runtime();
    let module = "fixture.revevo.order";
    let g1 = "fixture.revevo.order@g1";
    let g2 = "fixture.revevo.order@g2";
    let g3 = "fixture.revevo.order@g3";
    let (m1, a1) = unit_for_path(native_path, module, 1, "f.place", "place_order", 1, '1');
    rt.load_unit(&m1, a1)
        .map_err(|error| format!("LOAD-03 {} load g1 failed: {}", path, error))?;
    let frame = rt
        .enter(module, "place_order")
        .map_err(|error| format!("LOAD-03 {} enter failed: {}", path, error))?;
    let (m2, a2) = unit_for_path(native_path, module, 2, "f.place", "place_order", 2, '2');
    rt.replace_unit(&m2, a2, None)
        .map_err(|error| format!("LOAD-03 {} replace g2 failed: {}", path, error))?;

    let (m3, a3) = unit_for_path(native_path, module, 3, "f.place", "place_order", 3, '3');
    let error = rt
        .load_unit(&m3, a3)
        .expect_err("LOAD-03 third load must fail closed");

    let mut passed = true;
    let mut details = Vec::new();
    ck_for(
        &mut passed,
        &mut details,
        path,
        error.code == EvolutionErrorCode::ThirdLoad,
        "third load error code is ThirdLoad",
    );
    ck_for(
        &mut passed,
        &mut details,
        path,
        error.message.contains("BC-GEN-THIRD-LOAD"),
        "third load error message contains BC-GEN-THIRD-LOAD",
    );
    let evidence = rt.runtime_evidence();
    let rejected: Vec<_> = evidence
        .replacement_events
        .iter()
        .filter(|event| event.outcome == ReplacementOutcome::RejectedThirdGeneration)
        .collect();
    ck_for(
        &mut passed,
        &mut details,
        path,
        rejected.len() == 1,
        "evidence has one rejected_third_generation event",
    );
    ck_for(
        &mut passed,
        &mut details,
        path,
        rejected
            .first()
            .and_then(|event| event.rejection_code.as_deref())
            == Some("BC-GEN-THIRD-LOAD"),
        "rejected event rejection_code is BC-GEN-THIRD-LOAD",
    );
    ck_for(
        &mut passed,
        &mut details,
        path,
        rt.old_generation(module).map(|g| g.name) == Some(g1.to_string()),
        "old g1 still present",
    );
    ck_for(
        &mut passed,
        &mut details,
        path,
        !rt.is_generation_reclaimed(module, g1),
        "g1 not reclaimed",
    );
    ck_for(
        &mut passed,
        &mut details,
        path,
        frame.invoke(&[]) == Ok(Value::I64(1)),
        "live frame still invokes g1 and returns 1",
    );
    ck_for(
        &mut passed,
        &mut details,
        path,
        rt.call(module, "place_order", &[]) == Ok(Value::I64(2)),
        "call still returns 2 with no purge or kill",
    );
    ck_for(
        &mut passed,
        &mut details,
        path,
        rt.current_generation(module).map(|g| g.name) == Some(g2.to_string()),
        "current remains g2",
    );
    ck_for(
        &mut passed,
        &mut details,
        path,
        rt.current_generation(module).map(|g| g.name) != Some(g3.to_string()),
        "rejected g3 was not installed",
    );
    let expected_carrier = if native_path {
        Carrier::AotNative
    } else {
        Carrier::Bytecode
    };
    let expected_tier = if native_path { Tier::L2 } else { Tier::L4 };
    ck_for(
        &mut passed,
        &mut details,
        path,
        evidence
            .module_generations
            .iter()
            .any(|g| g.carrier == expected_carrier && g.tier == expected_tier),
        "evidence records the expected carrier and tier",
    );

    let error_string = error.to_string();
    let evidence_json = evidence.to_json();

    rt.release_handle(frame.handle_id())
        .map_err(|error| format!("LOAD-03 {} release failed: {}", path, error))?;
    drop(frame);
    rt.quiesce(module, g1)
        .map_err(|error| format!("LOAD-03 {} quiesce failed: {}", path, error))?;
    rt.unload(module, g1)
        .map_err(|error| format!("LOAD-03 {} unload failed: {}", path, error))?;
    ck_for(
        &mut passed,
        &mut details,
        path,
        rt.is_generation_reclaimed(module, g1),
        "g1 reclaims after release and quiesce",
    );

    Ok((passed, details, vec![error_string, evidence_json]))
}

fn run_load_03() -> Result<FixtureOutcome, String> {
    let (vm_passed, mut details, vm_records) = load_03_path("vm", false)?;
    let (native_passed, native_details, native_records) = load_03_path("native", true)?;
    details.extend(native_details);
    let mut records = vm_records;
    records.extend(native_records);
    Ok(FixtureOutcome {
        fixture_id: "LOAD-03".to_string(),
        passed: vm_passed && native_passed,
        details,
        records,
    })
}

fn load_04_path(path: &str, native_path: bool) -> Result<(bool, Vec<String>, Vec<String>), String> {
    let mut rt = new_runtime();
    let module = "fixture.revevo.handles";
    let g1 = "fixture.revevo.handles@g1";
    let (m1, a1) = unit_for_path(native_path, module, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1)
        .map_err(|error| format!("LOAD-04 {} load g1 failed: {}", path, error))?;
    let (m2, a2) = unit_for_path(native_path, module, 2, "f.main", "run", 2, '2');
    rt.replace_unit(&m2, a2, None)
        .map_err(|error| format!("LOAD-04 {} replace g2 failed: {}", path, error))?;

    let categories = [
        HandleCategory::StackFrame,
        HandleCategory::Callback,
        HandleCategory::Thread,
        HandleCategory::Task,
        HandleCategory::FunctionReference,
        HandleCategory::ExternalHandle,
    ];
    let mut handles = Vec::new();
    for category in categories {
        let owner = format!("owner-{}", category.as_str());
        let handle = rt
            .register_handle(module, g1, category, &owner)
            .map_err(|error| {
                format!(
                    "LOAD-04 {} register {} failed: {}",
                    path,
                    category.as_str(),
                    error
                )
            })?;
        handles.push((handle, category));
    }

    let mut passed = true;
    let mut details = Vec::new();
    let held_report = rt
        .reachability_report(module, g1)
        .map_err(|error| format!("LOAD-04 {} held report failed: {}", path, error))?;
    ck_for(
        &mut passed,
        &mut details,
        path,
        held_report.reachable_resources.len() == 6,
        "held report lists 6 resources",
    );
    ck_for(
        &mut passed,
        &mut details,
        path,
        held_report
            .reachable_resources
            .iter()
            .map(|r| r.category)
            .eq(categories.iter().copied()),
        "held report resources are in registration order",
    );
    ck_for(
        &mut passed,
        &mut details,
        path,
        !held_report.reclaimable,
        "held report reclaimable is false",
    );

    let error = rt
        .unload(module, g1)
        .expect_err("LOAD-04 unload while all handles held must fail");
    let rejected_unload_message = error.to_string();
    ck_for(
        &mut passed,
        &mut details,
        path,
        error.code == EvolutionErrorCode::Reachable && error.resources.len() == 6,
        "unload rejected with 6 reachable resources",
    );
    ck_for(
        &mut passed,
        &mut details,
        path,
        error.message.contains("REV-E-REACHABLE"),
        "unload error message contains REV-E-REACHABLE",
    );
    ck_for(
        &mut passed,
        &mut details,
        path,
        !rt.is_generation_reclaimed(module, g1),
        "no reclamation while handles held",
    );

    for (index, (handle, _)) in handles.iter().enumerate() {
        rt.release_handle(*handle)
            .map_err(|error| format!("LOAD-04 {} release failed: {}", path, error))?;
        let remaining = handles.len() - index - 1;
        let report = rt
            .reachability_report(module, g1)
            .map_err(|error| format!("LOAD-04 {} report after release failed: {}", path, error))?;
        ck_for(
            &mut passed,
            &mut details,
            path,
            report.reachable_resources.len() == remaining,
            format!("remaining resource count decrements to {}", remaining),
        );
        if remaining > 0 {
            ck_for(
                &mut passed,
                &mut details,
                path,
                !report.reclaimable,
                format!("reclaimable false with {} resources held", remaining),
            );
            let error = rt
                .unload(module, g1)
                .expect_err("LOAD-04 unload must fail while any handle is held");
            ck_for(
                &mut passed,
                &mut details,
                path,
                error.code == EvolutionErrorCode::Reachable && !error.resources.is_empty(),
                format!("unload rejected at removal step {}", index + 1),
            );
            ck_for(
                &mut passed,
                &mut details,
                path,
                !rt.is_generation_reclaimed(module, g1),
                format!("no reclamation at removal step {}", index + 1),
            );
            ck_for(
                &mut passed,
                &mut details,
                path,
                rt.old_generation(module).map(|g| g.name) == Some(g1.to_string()),
                format!("old still present at removal step {}", index + 1),
            );
        } else {
            let final_report_json = report.to_json();
            let quiescence = rt
                .quiesce(module, g1)
                .map_err(|error| format!("LOAD-04 {} quiesce failed: {}", path, error))?;
            ck_for(
                &mut passed,
                &mut details,
                path,
                report.reachable_resources.is_empty() && report.reclaimable,
                "final report empty and reclaimable true",
            );
            ck_for(
                &mut passed,
                &mut details,
                path,
                quiescence.accepted && quiescence.accepted_after_seq.is_some(),
                "quiesce accepted with accepted_after_seq",
            );
            let expected_level = if native_path {
                evo::QuiescenceLevel::Version
            } else {
                evo::QuiescenceLevel::Generation
            };
            ck_for(
                &mut passed,
                &mut details,
                path,
                quiescence.quiescence_level == expected_level,
                "quiescence record carries the tier-mapped level",
            );
            rt.unload(module, g1)
                .map_err(|error| format!("LOAD-04 {} unload failed: {}", path, error))?;
            ck_for(
                &mut passed,
                &mut details,
                path,
                rt.is_generation_reclaimed(module, g1),
                "unload succeeds and marks g1 reclaimed",
            );
            ck_for(
                &mut passed,
                &mut details,
                path,
                rt.old_generation(module).is_none(),
                "old g1 removed after unload",
            );
            let evidence = rt.runtime_evidence();
            let expected_carrier = if native_path {
                Carrier::AotNative
            } else {
                Carrier::Bytecode
            };
            ck_for(
                &mut passed,
                &mut details,
                path,
                evidence
                    .module_generations
                    .iter()
                    .any(|g| g.carrier == expected_carrier),
                "evidence records the expected carrier",
            );
            let records = vec![
                rejected_unload_message,
                final_report_json,
                quiescence.to_json(),
                evidence.to_json(),
            ];
            return Ok((passed, details, records));
        }
    }
    Err(format!("LOAD-04 {} handle list was empty", path))
}

fn run_load_04() -> Result<FixtureOutcome, String> {
    let (vm_passed, mut details, vm_records) = load_04_path("vm", false)?;
    let (native_passed, native_details, native_records) = load_04_path("native", true)?;
    details.extend(native_details);
    let mut records = vm_records;
    records.extend(native_records);
    Ok(FixtureOutcome {
        fixture_id: "LOAD-04".to_string(),
        passed: vm_passed && native_passed,
        details,
        records,
    })
}

fn run_load_05() -> Result<FixtureOutcome, String> {
    let mut rt = new_runtime();
    let mut passed = true;
    let mut details = Vec::new();
    let mut records = Vec::new();

    // Pair A: body-only replacement is accepted.
    let module_a = "fixture.revevo.load05a";
    let (m1, a1) = unit(module_a, 1, "f.place", "run", 1, '1');
    rt.load_unit(&m1, a1)
        .map_err(|error| format!("LOAD-05 pairA load g1 failed: {}", error))?;
    let (m2, a2) = unit(module_a, 2, "f.place", "run", 2, '2');
    let replaced = rt
        .replace_unit(&m2, a2, None)
        .map_err(|error| format!("LOAD-05 pairA replace failed: {}", error))?;
    ck(
        &mut passed,
        &mut details,
        replaced.generation.name == "fixture.revevo.load05a@g2",
        "pairA g2 committed",
    );
    ck(
        &mut passed,
        &mut details,
        rt.call(module_a, "run", &[]) == Ok(Value::I64(2)),
        "pairA call returns 2",
    );
    ck(
        &mut passed,
        &mut details,
        rt.old_generation(module_a).map(|g| g.name)
            == Some("fixture.revevo.load05a@g1".to_string()),
        "pairA old g1 exists",
    );

    // Pair B: export change is rejected with TIR-CHANGE-CLASS-01.
    let module_b = "fixture.revevo.load05b";
    let (m1, a1) = unit(module_b, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1)
        .map_err(|error| format!("LOAD-05 pairB load g1 failed: {}", error))?;
    let generation_b = "fixture.revevo.load05b@g2";
    let changed_container = build_container(
        module_b,
        generation_b,
        "f.main",
        &[],
        "i64",
        2,
        '2',
        "renamed",
    );
    let changed_manifest =
        manifest_for(module_b, generation_b, vec![slot("renamed", "f.main")], '2');
    let error_b = rt
        .replace_unit(
            &changed_manifest,
            UnitArtifact::Container(changed_container),
            None,
        )
        .expect_err("LOAD-05 pairB export change must be rejected");
    ck(
        &mut passed,
        &mut details,
        error_b.code == EvolutionErrorCode::ChangeClass
            && error_b.code.as_str() == "TIR-CHANGE-CLASS-01",
        "pairB export change rejected with TIR-CHANGE-CLASS-01",
    );
    ck(
        &mut passed,
        &mut details,
        rt.current_generation(module_b).map(|g| g.name)
            == Some("fixture.revevo.load05b@g1".to_string()),
        "pairB current remains g1",
    );
    ck(
        &mut passed,
        &mut details,
        rt.old_generation(module_b).is_none(),
        "pairB old is None",
    );
    ck(
        &mut passed,
        &mut details,
        rt.call(module_b, "run", &[]) == Ok(Value::I64(1)),
        "pairB call returns 1",
    );
    records.push(error_b.to_string());

    // Pair C: signature change is rejected with TIR-CHANGE-CLASS-01.
    let module_c = "fixture.revevo.load05c";
    let (m1, a1) = unit(module_c, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1)
        .map_err(|error| format!("LOAD-05 pairC load g1 failed: {}", error))?;
    let (m2, a2) = unit_with_params(module_c, 2, "f.main", "run", &[("p0", "i64")], 2, '2');
    let error_c = rt
        .replace_unit(&m2, a2, None)
        .expect_err("LOAD-05 pairC signature change must be rejected");
    ck(
        &mut passed,
        &mut details,
        error_c.code == EvolutionErrorCode::ChangeClass
            && error_c.code.as_str() == "TIR-CHANGE-CLASS-01",
        "pairC signature change rejected with TIR-CHANGE-CLASS-01",
    );
    ck(
        &mut passed,
        &mut details,
        rt.current_generation(module_c).map(|g| g.name)
            == Some("fixture.revevo.load05c@g1".to_string()),
        "pairC current remains g1",
    );
    ck(
        &mut passed,
        &mut details,
        rt.call(module_c, "run", &[]) == Ok(Value::I64(1)),
        "pairC call returns 1",
    );
    records.push(error_c.to_string());

    // Pair D: a same-size record field-layout change is rejected with
    // REVO-ERR-ABI by the ABI compatibility check (LOAD-05).
    let module_d = "fixture.revevo.load05d";
    let (m1, a1) = unit(module_d, 1, "f.main", "run", 1, '1');
    rt.load_unit(&m1, a1)
        .map_err(|error| format!("LOAD-05 pairD load g1 failed: {}", error))?;
    let (mut m2, a2) = unit(module_d, 2, "f.main", "run", 2, '2');
    // The default layout puts id at offset 0 and amount at offset 8. Swap
    // the two i64 fields: total record size, field count, field types and
    // abi_profile.structures are unchanged, only the offsets change.
    m2.field_layout = Some(vec![
        field_entry("Order", "amount", 0, 8, "i64"),
        field_entry("Order", "id", 8, 8, "i64"),
        field_entry("Order", "note", 16, 16, "text"),
    ]);
    let error_d = rt
        .replace_unit(&m2, a2, None)
        .expect_err("LOAD-05 pairD field-layout change must be rejected");
    ck(
        &mut passed,
        &mut details,
        error_d.code == EvolutionErrorCode::Abi && error_d.code.as_str() == "REVO-ERR-ABI",
        "pairD same-size field-layout change rejected with REVO-ERR-ABI",
    );
    ck(
        &mut passed,
        &mut details,
        rt.current_generation(module_d).map(|g| g.name)
            == Some("fixture.revevo.load05d@g1".to_string()),
        "pairD current remains g1",
    );
    ck(
        &mut passed,
        &mut details,
        rt.old_generation(module_d).is_none(),
        "pairD old is None",
    );
    ck(
        &mut passed,
        &mut details,
        rt.call(module_d, "run", &[]) == Ok(Value::I64(1)),
        "pairD call returns 1",
    );
    records.push(error_d.to_string());
    records.push(rt.runtime_evidence_json());

    Ok(FixtureOutcome {
        fixture_id: "LOAD-05".to_string(),
        passed,
        details,
        records,
    })
}

fn run_mig_01() -> Result<FixtureOutcome, String> {
    let mut passed = true;
    let mut details = Vec::new();
    let mut records = Vec::new();

    // (a) forward migration.
    {
        let mut rt = new_runtime();
        let module = "fixture.revevo.mig.forward";
        let (m1, a1) = unit(module, 1, "f.place", "place_order", 1, '1');
        rt.load_unit(&m1, a1)
            .map_err(|error| format!("MIG-01 forward load g1 failed: {}", error))?;
        rt.seed_state(
            module,
            state_map(&[("cart_items", "3"), ("currency", "USD")]),
        );
        let contract = contract(
            "mig.order.g1-g2",
            "fixture.revevo.mig.forward@g1",
            "fixture.revevo.mig.forward@g2",
            "order_state.v1",
            "order_state.v2",
            MigrationDirection::Forward,
            &[
                "order_state.v1.cart_items -> order_state.v2.lines with quantity default 1",
                "order_state.v1.currency -> order_state.v2.currency_code",
            ],
            std_checks(),
            &[],
        );
        let transform = state_transform(
            &[("cart_items", "lines"), ("currency", "currency_code")],
            &[],
        );
        let (m2, a2) = unit(module, 2, "f.place", "place_order", 2, '2');
        let result = rt
            .replace_unit(
                &m2,
                a2,
                Some(MigrationRequest {
                    contract,
                    transform,
                }),
            )
            .map_err(|error| format!("MIG-01 forward replace failed: {}", error))?;
        ck(
            &mut passed,
            &mut details,
            result.generation.name == "fixture.revevo.mig.forward@g2",
            "forward commits g2",
        );
        let validation = rt.migration_validations().last().cloned();
        ck(
            &mut passed,
            &mut details,
            validation.as_ref().map(|v| v.validated) == Some(true)
                && validation.as_ref().map(|v| v.action) == Some(MigrationAction::Proceed),
            "forward validation validated true action proceed",
        );
        ck(
            &mut passed,
            &mut details,
            rt.state_map(module) == state_map(&[("lines", "3"), ("currency_code", "USD")]),
            "forward state_map renamed to lines/currency_code",
        );
        ck(
            &mut passed,
            &mut details,
            rt.call(module, "place_order", &[]) == Ok(Value::I64(2)),
            "forward call returns g2 result 2",
        );
        validation_records(&rt, &mut records);
        records.push(rt.runtime_evidence_json());
    }

    // (b) reverse migration with declared reverse transform.
    {
        let mut rt = new_runtime();
        let module = "fixture.revevo.mig.reverse";
        let (m1, a1) = unit(module, 1, "f.place", "place_order", 1, '1');
        rt.load_unit(&m1, a1)
            .map_err(|error| format!("MIG-01 reverse load g1 failed: {}", error))?;
        rt.seed_state(module, state_map(&[("amount", "7")]));
        let contract = contract(
            "mig.reverse.g1-g2",
            "fixture.revevo.mig.reverse@g1",
            "fixture.revevo.mig.reverse@g2",
            "reverse_state.v1",
            "reverse_state.v2",
            MigrationDirection::Reverse,
            &["amount -> total"],
            std_checks(),
            &[],
        );
        let transform = state_transform(&[("amount", "total")], &[]);
        let (m2, a2) = unit(module, 2, "f.place", "place_order", 2, '2');
        rt.replace_unit(
            &m2,
            a2,
            Some(MigrationRequest {
                contract,
                transform,
            }),
        )
        .map_err(|error| format!("MIG-01 reverse replace failed: {}", error))?;
        let rollback = rt
            .rollback(module)
            .map_err(|error| format!("MIG-01 reverse rollback failed: {}", error))?;
        ck(
            &mut passed,
            &mut details,
            rollback.state_migration == RollbackStateMigration::ReverseApplied,
            "reverse rollback state_migration is ReverseApplied",
        );
        ck(
            &mut passed,
            &mut details,
            rollback.event.result == RollbackResultKind::Succeeded
                && rollback.event.state_migration == RollbackStateMigration::ReverseApplied,
            "rollback event succeeded/reverse_applied",
        );
        ck(
            &mut passed,
            &mut details,
            rt.state_map(module) == state_map(&[("amount", "7")]),
            "reverse state_map restored to amount=7",
        );
        ck(
            &mut passed,
            &mut details,
            rollback.current.name == "fixture.revevo.mig.reverse@g1",
            "rollback current is g1",
        );
        validation_records(&rt, &mut records);
        records.push(rt.runtime_evidence_json());
    }

    // (c) irreversible migration rollback fails closed.
    {
        let mut rt = new_runtime();
        let module = "fixture.revevo.mig.irreversible";
        let (m1, a1) = unit(module, 1, "f.place", "place_order", 1, '1');
        rt.load_unit(&m1, a1)
            .map_err(|error| format!("MIG-01 irreversible load g1 failed: {}", error))?;
        rt.seed_state(module, state_map(&[("amount", "7")]));
        let contract = contract(
            "mig.irreversible.g1-g2",
            "fixture.revevo.mig.irreversible@g1",
            "fixture.revevo.mig.irreversible@g2",
            "irreversible_state.v1",
            "irreversible_state.v2",
            MigrationDirection::Irreversible,
            &["amount -> total"],
            std_checks(),
            &[],
        );
        let transform = state_transform(&[("amount", "total")], &[]);
        let (m2, a2) = unit(module, 2, "f.place", "place_order", 2, '2');
        rt.replace_unit(
            &m2,
            a2,
            Some(MigrationRequest {
                contract,
                transform,
            }),
        )
        .map_err(|error| format!("MIG-01 irreversible replace failed: {}", error))?;
        let error = rt
            .rollback(module)
            .expect_err("MIG-01 irreversible rollback must fail closed");
        ck(
            &mut passed,
            &mut details,
            error.code == EvolutionErrorCode::IrreversibleRollback,
            "irreversible rollback error code is IrreversibleRollback",
        );
        let evidence = rt.runtime_evidence();
        ck(
            &mut passed,
            &mut details,
            evidence.rollback_events.last().map(|event| event.result)
                == Some(RollbackResultKind::FailedNotAvailable)
                && evidence
                    .rollback_events
                    .last()
                    .map(|event| event.state_migration)
                    == Some(RollbackStateMigration::IrreversibleNoReverse),
            "rollback event failed_not_available/irreversible_no_reverse",
        );
        ck(
            &mut passed,
            &mut details,
            rt.current_generation(module).map(|g| g.name)
                == Some("fixture.revevo.mig.irreversible@g2".to_string()),
            "current remains g2 after failed rollback",
        );
        ck(
            &mut passed,
            &mut details,
            rt.call(module, "place_order", &[]) == Ok(Value::I64(2)),
            "call still works on g2",
        );
        validation_records(&rt, &mut records);
        records.push(evidence.to_json());
    }

    // (d) invalid validation aborts and keeps the old generation.
    {
        let mut rt = new_runtime();
        let module = "fixture.revevo.mig.invalid";
        let (m1, a1) = unit(module, 1, "f.place", "place_order", 1, '1');
        rt.load_unit(&m1, a1)
            .map_err(|error| format!("MIG-01 invalid load g1 failed: {}", error))?;
        rt.seed_state(module, state_map(&[("cart_items", "3")]));
        let contract = contract(
            "mig.invalid.g1-g2",
            "fixture.revevo.mig.invalid@g1",
            "fixture.revevo.mig.invalid@g2",
            "order_state.v1",
            "order_state.v2",
            MigrationDirection::Forward,
            &["cart_items -> lines", "missing_field -> other"],
            std_checks(),
            &[],
        );
        let transform =
            state_transform(&[("cart_items", "lines"), ("missing_field", "other")], &[]);
        let (m2, a2) = unit(module, 2, "f.place", "place_order", 2, '2');
        let error = rt
            .replace_unit(
                &m2,
                a2,
                Some(MigrationRequest {
                    contract,
                    transform,
                }),
            )
            .expect_err("MIG-01 invalid migration must be rejected");
        ck(
            &mut passed,
            &mut details,
            error.code == EvolutionErrorCode::MigrationValidation
                && error.message.contains("REV-E-MIGRATION"),
            "invalid migration error is MigrationValidation with REV-E-MIGRATION",
        );
        let validation = rt.migration_validations().last().cloned();
        ck(
            &mut passed,
            &mut details,
            validation.as_ref().map(|v| v.validated) == Some(false)
                && validation.as_ref().map(|v| v.action)
                    == Some(MigrationAction::AbortKeepOldGeneration),
            "invalid validation validated false action abort_keep_old_generation",
        );
        ck(
            &mut passed,
            &mut details,
            validation.as_ref().map(|v| {
                v.failing_check_ids
                    .iter()
                    .any(|id| id == "STATE_FIELDS_PRESENT")
            }) == Some(true),
            "invalid validation failing ids contain STATE_FIELDS_PRESENT",
        );
        let evidence = rt.runtime_evidence();
        ck(
            &mut passed,
            &mut details,
            evidence
                .replacement_events
                .last()
                .map(|event| event.outcome)
                == Some(ReplacementOutcome::Aborted)
                && evidence
                    .replacement_events
                    .last()
                    .and_then(|event| event.rejection_code.as_deref())
                    == Some("REVO-ERR-MIGRATION-VALIDATION"),
            "invalid replacement event aborted/REVO-ERR-MIGRATION-VALIDATION",
        );
        ck(
            &mut passed,
            &mut details,
            rt.current_generation(module).map(|g| g.name)
                == Some("fixture.revevo.mig.invalid@g1".to_string()),
            "invalid current remains g1",
        );
        ck(
            &mut passed,
            &mut details,
            rt.call(module, "place_order", &[]) == Ok(Value::I64(1)),
            "invalid call still returns 1 on g1",
        );
        validation_records(&rt, &mut records);
        records.push(evidence.to_json());
    }

    // (e) state incompatibility rejects the switch and rolls back.
    {
        let mut rt = new_runtime();
        let module = "fixture.revevo.mig.incompat";
        let (m1, a1) = unit(module, 1, "f.place", "place_order", 1, '1');
        rt.load_unit(&m1, a1)
            .map_err(|error| format!("MIG-01 incompat load g1 failed: {}", error))?;
        rt.seed_state(module, state_map(&[("a", "1"), ("b", "2")]));
        let contract = contract(
            "mig.incompat.g1-g2",
            "fixture.revevo.mig.incompat@g1",
            "fixture.revevo.mig.incompat@g2",
            "compat_state.v1",
            "compat_state.v2",
            MigrationDirection::Forward,
            &["a -> x", "b -> x"],
            std_checks(),
            &[],
        );
        let transform = state_transform(&[("a", "x"), ("b", "x")], &[]);
        let (m2, a2) = unit(module, 2, "f.place", "place_order", 2, '2');
        let error = rt
            .replace_unit(
                &m2,
                a2,
                Some(MigrationRequest {
                    contract,
                    transform,
                }),
            )
            .expect_err("MIG-01 state incompatibility must reject the switch");
        ck(
            &mut passed,
            &mut details,
            error.code == EvolutionErrorCode::Migration,
            "incompat error code is Migration",
        );
        let validation = rt.migration_validations().last().cloned();
        ck(
            &mut passed,
            &mut details,
            validation.as_ref().map(|v| v.action) == Some(MigrationAction::RejectSwitchRollback),
            "incompat migration_validation action reject_switch_rollback",
        );
        let evidence = rt.runtime_evidence();
        ck(
            &mut passed,
            &mut details,
            evidence
                .replacement_events
                .last()
                .map(|event| event.outcome)
                == Some(ReplacementOutcome::RolledBack)
                && evidence
                    .replacement_events
                    .last()
                    .and_then(|event| event.rejection_code.as_deref())
                    == Some("REVO-ERR-MIGRATION"),
            "incompat replacement event rolled_back/REVO-ERR-MIGRATION",
        );
        ck(
            &mut passed,
            &mut details,
            evidence.rollback_events.last().map(|event| event.result)
                == Some(RollbackResultKind::FailedValidation)
                && evidence
                    .rollback_events
                    .last()
                    .map(|event| event.state_migration)
                    == Some(RollbackStateMigration::None),
            "incompat rollback event failed_validation/none",
        );
        ck(
            &mut passed,
            &mut details,
            rt.current_generation(module).map(|g| g.name)
                == Some("fixture.revevo.mig.incompat@g1".to_string()),
            "incompat current remains g1",
        );
        ck(
            &mut passed,
            &mut details,
            rt.call(module, "place_order", &[]) == Ok(Value::I64(1)),
            "incompat call still returns 1 on g1",
        );
        validation_records(&rt, &mut records);
        records.push(evidence.to_json());
    }

    Ok(FixtureOutcome {
        fixture_id: "MIG-01".to_string(),
        passed,
        details,
        records,
    })
}

pub fn run_fixture(id: &str) -> Result<FixtureOutcome, String> {
    match id {
        "LOAD-01" => run_load_01(),
        "LOAD-02" => run_load_02(),
        "LOAD-03" => run_load_03(),
        "LOAD-04" => run_load_04(),
        "LOAD-05" => run_load_05(),
        "MIG-01" => run_mig_01(),
        other => Err(format!("unknown fixture id `{}`", other)),
    }
}

pub fn run_all() -> Vec<FixtureOutcome> {
    FIXTURE_IDS
        .iter()
        .map(|id| {
            run_fixture(id).unwrap_or_else(|error| FixtureOutcome {
                fixture_id: id.to_string(),
                passed: false,
                details: vec![format!("FAIL: {}", error)],
                records: Vec::new(),
            })
        })
        .collect()
}
