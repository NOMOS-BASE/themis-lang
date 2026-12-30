use std::path::PathBuf;

use themis_bytecode::{
    check_generation, check_load_generation, decode, encode, validate, Container, Coverage,
    ErrorCode, Header, Obligation, Provenance, Section, TirHash, ValidationCode, CODE_TAG,
    FORMAT_VERSION, MAGIC, REQUIRED_BIT, REQUIRED_TAG, SCHEMA_VERSION,
};

const MODULE_ID: &str = "m.fixture.validate";
const GENERATION_ID: &str = "gen.fixture.0001";

const VALIDATION_CODE_STRINGS: [&str; 13] = [
    "BV-PAYLOAD-FORM",
    "BV-IDENTITY-MISMATCH",
    "BV-DUPLICATE-DEF",
    "BV-FUNCTION-SET",
    "BV-UNDECLARED-VALUE",
    "BV-TYPE-MISMATCH",
    "BV-ARITY-MISMATCH",
    "BV-UNKNOWN-CALLEE",
    "BV-UNKNOWN-LABEL",
    "BV-CF-UNSTRUCTURED",
    "BV-CF-MISSING-TERMINATOR",
    "BV-FACT-COVERAGE",
    "BV-GEN-MISMATCH",
];

fn fixture(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name);
    std::fs::read(path).unwrap()
}

fn assert_known_code(code: ValidationCode) {
    assert!(
        ValidationCode::ALL.contains(&code),
        "unknown code {:?}",
        code
    );
    assert!(code.as_str().starts_with("BV-"));
}

fn expect_validation_fixture(name: &str, expected: ValidationCode) {
    let container = decode(&fixture(name)).unwrap_or_else(|err| panic!("{name}: {err}"));
    let err = validate(&container).expect_err("expected rejection");
    assert_eq!(err.code, expected, "{name}");
    assert_eq!(err.to_string(), expected.as_str(), "{name}");
    assert_known_code(err.code);
}

fn expect_validation(container: &Container, expected: ValidationCode) {
    let err = validate(container).expect_err("expected rejection");
    assert_eq!(err.code, expected);
    assert_eq!(err.to_string(), expected.as_str());
    assert_known_code(err.code);
}

fn tir_hash() -> TirHash {
    TirHash {
        canonicalization_version: "0.0.5".to_string(),
        hash_algorithm: "sha-256".to_string(),
        digest: "a".repeat(64),
    }
}

fn provenance() -> Provenance {
    Provenance {
        compiler_version: "0.0.1".to_string(),
        toolchain_pin: None,
    }
}

fn container(module_payload: Vec<u8>, code_payload: Option<Vec<u8>>) -> Container {
    let mut sections = vec![Section {
        tag: REQUIRED_TAG,
        flags: REQUIRED_BIT,
        payload: module_payload,
    }];
    if let Some(payload) = code_payload {
        sections.push(Section {
            tag: CODE_TAG,
            flags: 0,
            payload,
        });
    }
    Container {
        magic: MAGIC.to_string(),
        format_version: FORMAT_VERSION.to_string(),
        schema_version: SCHEMA_VERSION.to_string(),
        header: Header {
            module_id: MODULE_ID.to_string(),
            generation_id: GENERATION_ID.to_string(),
            tir_hash: tir_hash(),
            provenance: provenance(),
        },
        sections,
    }
}

fn join(items: &[String]) -> String {
    items.join(",")
}

fn fact_json(
    obligation: &str,
    subject: &str,
    fragment: &str,
    analysis: &str,
    coverage: &str,
) -> String {
    format!(
        "{{\"analysis\":\"{analysis}\",\"coverage\":\"{coverage}\",\"fragment\":\"{fragment}\",\"obligation\":\"{obligation}\",\"subject\":\"{subject}\"}}"
    )
}

fn absent_fact(obligation: &str, subject: &str) -> String {
    fact_json(obligation, subject, "in", "complete", "absent")
}

fn main_absent_facts() -> Vec<String> {
    ["ownership", "lifetime", "effect", "capability"]
        .iter()
        .map(|obligation| absent_fact(obligation, "f.main"))
        .collect()
}

fn func_json(id: &str, params: &[(&str, &str)], result: &str) -> String {
    let params = params
        .iter()
        .map(|(param_id, ty)| format!("{{\"id\":\"{param_id}\",\"type\":\"{ty}\"}}"))
        .collect::<Vec<_>>()
        .join(",");
    format!("{{\"function_id\":\"{id}\",\"params\":[{params}],\"result\":\"{result}\"}}")
}

fn export_json(symbol: &str, function_id: &str) -> String {
    format!("{{\"function_id\":\"{function_id}\",\"symbol\":\"{symbol}\"}}")
}

fn module_payload_with(
    generation_id: Option<&str>,
    functions: &[String],
    exports: &[String],
    facts: &[String],
) -> Vec<u8> {
    let generation = generation_id
        .map(|id| format!("\"generation_id\":\"{id}\","))
        .unwrap_or_default();
    format!(
        "{{\"exports\":[{}],\"facts\":[{}],\"functions\":[{}],{generation}\"kind\":\"module\",\"module_id\":\"{MODULE_ID}\"}}",
        join(exports),
        join(facts),
        join(functions)
    )
    .into_bytes()
}

fn module_payload(functions: &[String], exports: &[String], facts: &[String]) -> Vec<u8> {
    module_payload_with(Some(GENERATION_ID), functions, exports, facts)
}

fn code_payload(functions: &[String]) -> Vec<u8> {
    format!("{{\"functions\":[{}],\"kind\":\"code\"}}", join(functions)).into_bytes()
}

fn code_function_json(function_id: &str, body: &str) -> String {
    format!("{{\"body\":{body},\"function_id\":\"{function_id}\"}}")
}

fn body_json_opt(items: &[String], term: Option<&str>) -> String {
    match term {
        Some(term) => format!("{{\"items\":[{}],\"term\":{}}}", join(items), term),
        None => format!("{{\"items\":[{}]}}", join(items)),
    }
}

fn body_json(items: &[String], term: &str) -> String {
    body_json_opt(items, Some(term))
}

fn const_item(id: &str, ty: &str, literal: &str) -> String {
    format!("{{\"id\":\"{id}\",\"literal\":{literal},\"op\":\"const\",\"type\":\"{ty}\"}}")
}

fn let_item(id: &str, value: &str) -> String {
    format!("{{\"id\":\"{id}\",\"op\":\"let\",\"value\":\"{value}\"}}")
}

fn binop_item(id: &str, binop: &str, lhs: &str, rhs: &str) -> String {
    format!(
        "{{\"binop\":\"{binop}\",\"id\":\"{id}\",\"lhs\":\"{lhs}\",\"op\":\"binop\",\"rhs\":\"{rhs}\"}}"
    )
}

fn call_item(id: &str, callee: &str, args: &[&str]) -> String {
    let args = args
        .iter()
        .map(|arg| format!("\"{arg}\""))
        .collect::<Vec<_>>()
        .join(",");
    format!("{{\"args\":[{args}],\"callee\":\"{callee}\",\"id\":\"{id}\",\"op\":\"call\"}}")
}

fn block_item(label: &str, body: &str) -> String {
    format!("{{\"body\":{body},\"label\":\"{label}\",\"op\":\"block\"}}")
}

fn loop_item(label: &str, body: &str) -> String {
    format!("{{\"body\":{body},\"label\":\"{label}\",\"op\":\"loop\"}}")
}

fn if_item(label: &str, cond: &str, then_body: &str, else_body: &str) -> String {
    format!(
        "{{\"cond\":\"{cond}\",\"else\":{else_body},\"label\":\"{label}\",\"op\":\"if\",\"then\":{then_body}}}"
    )
}

fn return_term(value: &str) -> String {
    format!("{{\"op\":\"return\",\"value\":\"{value}\"}}")
}

fn cond_br_term(cond: &str, if_label: &str, else_label: &str) -> String {
    format!(
        "{{\"cond\":\"{cond}\",\"else\":\"{else_label}\",\"if\":\"{if_label}\",\"op\":\"cond_br\"}}"
    )
}

fn standard_module() -> Vec<u8> {
    let functions = vec![func_json("f.main", &[("p0", "i64")], "i64")];
    let exports = vec![export_json("sym.main", "f.main")];
    let facts = main_absent_facts();
    module_payload(&functions, &exports, &facts)
}

fn standard_code() -> Vec<u8> {
    let items = vec![
        const_item("v1", "i64", "1"),
        binop_item("v2", "add", "p0", "v1"),
        let_item("v3", "v2"),
    ];
    let body = body_json(&items, &return_term("v3"));
    code_payload(&[code_function_json("f.main", &body)])
}

fn standard_container() -> Container {
    container(standard_module(), Some(standard_code()))
}

fn validate_direct(
    module: Vec<u8>,
    code: Option<Vec<u8>>,
) -> Result<themis_bytecode::ValidatedModule, themis_bytecode::ValidationError> {
    validate(&container(module, code))
}

#[test]
fn vm_val_01() {
    let decoded = decode(&fixture("valid_module.json")).expect("valid module decodes");
    let validated = validate(&decoded).expect("valid module validates");
    assert_eq!(validated.module_id(), "m.fixture.validate");
    assert_eq!(validated.generation_id(), "gen.fixture.0001");
    assert_eq!(validated.function_ids(), vec!["f.main"]);
    assert_eq!(validated.functions().len(), 1);

    let err = decode(&fixture("reject_missing_required_section.json")).unwrap_err();
    assert_eq!(err.code, ErrorCode::SectionMissingRequired);
    assert_eq!(err.error_code().as_str(), "BC-SECTION-MISSING-REQUIRED");
    assert_eq!(err.to_string(), "BC-SECTION-MISSING-REQUIRED");

    let err = decode(&fixture("reject_bad_generation_id.json")).unwrap_err();
    assert_eq!(err.code, ErrorCode::GenIdentity);
    assert_eq!(err.error_code().as_str(), "BC-GEN-IDENTITY");
    assert_eq!(err.to_string(), "BC-GEN-IDENTITY");

    expect_validation_fixture(
        "reject_operand_type_mismatch.json",
        ValidationCode::TypeMismatch,
    );
    expect_validation_fixture(
        "reject_call_arg_type_mismatch.json",
        ValidationCode::TypeMismatch,
    );
    expect_validation_fixture(
        "reject_cond_br_cond_not_bool.json",
        ValidationCode::TypeMismatch,
    );
    expect_validation_fixture(
        "reject_undeclared_value.json",
        ValidationCode::UndeclaredValue,
    );
    expect_validation_fixture(
        "reject_out_of_scope_value.json",
        ValidationCode::UndeclaredValue,
    );
    expect_validation_fixture("reject_duplicate_def.json", ValidationCode::DuplicateDef);
    expect_validation_fixture("reject_arity_mismatch.json", ValidationCode::ArityMismatch);
    expect_validation_fixture("reject_unknown_callee.json", ValidationCode::UnknownCallee);
    expect_validation_fixture(
        "reject_identity_mismatch.json",
        ValidationCode::IdentityMismatch,
    );
    expect_validation_fixture("reject_unstructured_jump.json", ValidationCode::PayloadForm);
    expect_validation_fixture("reject_if_missing_arm.json", ValidationCode::PayloadForm);
    expect_validation_fixture(
        "reject_jump_into_block.json",
        ValidationCode::CfUnstructured,
    );
    expect_validation_fixture("reject_unknown_label.json", ValidationCode::UnknownLabel);
    expect_validation_fixture(
        "reject_missing_terminator.json",
        ValidationCode::CfMissingTerminator,
    );
    expect_validation_fixture(
        "reject_terminator_in_items.json",
        ValidationCode::CfMissingTerminator,
    );

    assert_eq!(ValidationCode::ALL.len(), 13);
    for expected in VALIDATION_CODE_STRINGS {
        assert!(
            ValidationCode::ALL
                .iter()
                .any(|code| code.as_str() == expected),
            "registry missing {expected}"
        );
    }
    for code in ValidationCode::ALL {
        assert!(VALIDATION_CODE_STRINGS.contains(&code.as_str()));
        assert!(code.as_str().starts_with("BV-"));
    }

    let undeclared_source = {
        let body = body_json(&[let_item("v1", "missing")], &return_term("p0"));
        validate_direct(
            standard_module(),
            Some(code_payload(&[code_function_json("f.main", &body)])),
        )
    };
    assert_eq!(
        undeclared_source.unwrap_err().code,
        ValidationCode::UndeclaredValue
    );

    let return_type_mismatch = {
        let functions = vec![func_json("f.main", &[("p0", "i64")], "bool")];
        let module = module_payload(
            &functions,
            &[export_json("sym.main", "f.main")],
            &main_absent_facts(),
        );
        let body = body_json(&[const_item("v1", "i64", "1")], &return_term("v1"));
        validate_direct(
            module,
            Some(code_payload(&[code_function_json("f.main", &body)])),
        )
    };
    expect_validation(
        &container(standard_module(), None),
        ValidationCode::FunctionSet,
    );
    assert_eq!(
        return_type_mismatch.unwrap_err().code,
        ValidationCode::TypeMismatch
    );

    let if_cond_not_bool = {
        let then_body = body_json(&[], &return_term("v1"));
        let else_body = body_json(&[], &return_term("v1"));
        let items = vec![
            const_item("v1", "i64", "1"),
            const_item("c", "i64", "1"),
            if_item("L2", "c", &then_body, &else_body),
        ];
        let body = body_json(&items, &return_term("v1"));
        validate_direct(
            standard_module(),
            Some(code_payload(&[code_function_json("f.main", &body)])),
        )
    };
    assert_eq!(
        if_cond_not_bool.unwrap_err().code,
        ValidationCode::TypeMismatch
    );

    let missing_generation = module_payload_with(
        None,
        &[func_json("f.main", &[("p0", "i64")], "i64")],
        &[export_json("sym.main", "f.main")],
        &main_absent_facts(),
    );
    let missing_generation_result = validate_direct(missing_generation, Some(standard_code()));
    assert_eq!(
        missing_generation_result.unwrap_err().code,
        ValidationCode::PayloadForm
    );

    let not_json_result = validate_direct(b"notjson".to_vec(), Some(standard_code()));
    assert_eq!(
        not_json_result.unwrap_err().code,
        ValidationCode::PayloadForm
    );

    let out_of_range_literal = {
        let body = body_json(
            &[const_item("v1", "i64", "9223372036854775808")],
            &return_term("v1"),
        );
        validate_direct(
            standard_module(),
            Some(code_payload(&[code_function_json("f.main", &body)])),
        )
    };
    assert_eq!(
        out_of_range_literal.unwrap_err().code,
        ValidationCode::PayloadForm
    );

    let bool_string_literal = {
        let body = body_json(&[const_item("b", "bool", "\"true\"")], &return_term("b"));
        validate_direct(
            standard_module(),
            Some(code_payload(&[code_function_json("f.main", &body)])),
        )
    };
    assert_eq!(
        bool_string_literal.unwrap_err().code,
        ValidationCode::PayloadForm
    );

    let unknown_type_token = {
        let body = body_json(&[const_item("v1", "f32", "1")], &return_term("p0"));
        validate_direct(
            standard_module(),
            Some(code_payload(&[code_function_json("f.main", &body)])),
        )
    };
    assert_eq!(
        unknown_type_token.unwrap_err().code,
        ValidationCode::PayloadForm
    );

    let duplicate_function = {
        let functions = vec![
            func_json("f.main", &[("p0", "i64")], "i64"),
            func_json("f.main", &[("p0", "i64")], "i64"),
        ];
        let module = module_payload(
            &functions,
            &[export_json("sym.main", "f.main")],
            &main_absent_facts(),
        );
        validate_direct(module, Some(standard_code()))
    };
    assert_eq!(
        duplicate_function.unwrap_err().code,
        ValidationCode::DuplicateDef
    );

    let code_missing = validate_direct(standard_module(), None);
    assert_eq!(code_missing.unwrap_err().code, ValidationCode::FunctionSet);

    let code_for_undeclared = {
        let body = body_json_opt(&[], Some(&return_term("v1")));
        let code = code_payload(&[code_function_json("f.other", &body)]);
        validate_direct(standard_module(), Some(code))
    };
    assert_eq!(
        code_for_undeclared.unwrap_err().code,
        ValidationCode::FunctionSet
    );

    let export_undeclared = {
        let module = module_payload(
            &[func_json("f.main", &[("p0", "i64")], "i64")],
            &[export_json("sym.x", "f.nope")],
            &main_absent_facts(),
        );
        validate_direct(module, Some(standard_code()))
    };
    assert_eq!(
        export_undeclared.unwrap_err().code,
        ValidationCode::FunctionSet
    );

    let duplicate_code_body = {
        let body = body_json(
            &[
                const_item("v1", "i64", "1"),
                binop_item("v2", "add", "p0", "v1"),
                let_item("v3", "v2"),
            ],
            &return_term("v3"),
        );
        let function = code_function_json("f.main", &body);
        validate_direct(
            standard_module(),
            Some(code_payload(&[function.clone(), function])),
        )
    };
    assert_eq!(
        duplicate_code_body.unwrap_err().code,
        ValidationCode::DuplicateDef
    );

    let generation_mismatch = {
        let module = module_payload_with(
            Some("gen.other.0001"),
            &[func_json("f.main", &[("p0", "i64")], "i64")],
            &[export_json("sym.main", "f.main")],
            &main_absent_facts(),
        );
        validate_direct(module, Some(standard_code()))
    };
    assert_eq!(
        generation_mismatch.unwrap_err().code,
        ValidationCode::IdentityMismatch
    );

    let two_functions = {
        let functions = vec![
            func_json("f.main", &[("p0", "i64")], "i64"),
            func_json("f.helper", &[("x", "i64")], "i64"),
        ];
        let exports = vec![
            export_json("sym.main", "f.main"),
            export_json("sym.helper", "f.helper"),
        ];
        let mut facts = main_absent_facts();
        for obligation in ["ownership", "lifetime", "effect", "capability"] {
            facts.push(absent_fact(obligation, "f.helper"));
        }
        let module = module_payload(&functions, &exports, &facts);
        let main_items = vec![
            const_item("v1", "i64", "1"),
            let_item("v2", "v1"),
            binop_item("v3", "add", "p0", "v1"),
            call_item("v4", "sym.helper", &["v3"]),
        ];
        let main_body = body_json(&main_items, &return_term("v4"));
        let helper_items = vec![
            const_item("v1", "i64", "2"),
            binop_item("v2", "add", "x", "v1"),
        ];
        let helper_body = body_json(&helper_items, &return_term("v2"));
        let code = code_payload(&[
            code_function_json("f.main", &main_body),
            code_function_json("f.helper", &helper_body),
        ]);
        validate_direct(module, Some(code))
    };
    let two_functions = two_functions.expect("two-function direct module validates");
    assert_eq!(two_functions.function_ids(), vec!["f.main", "f.helper"]);
}

#[test]
fn vm_val_02() {
    let c = const_item("c", "bool", "true");
    let v1 = const_item("v1", "i64", "1");
    let ret = return_term("v1");
    let if_then = body_json(&[], &ret);
    let if_else = body_json(&[], &ret);
    let if_body = if_item("L3", "c", &if_then, &if_else);
    let loop_body = body_json(&[if_body], &cond_br_term("c", "L2", "L1"));
    let block_body = body_json(&[loop_item("L2", &loop_body)], &ret);
    let root = body_json(&[c, v1, block_item("L1", &block_body)], &ret);
    let code = code_payload(&[code_function_json("f.main", &root)]);
    let valid_container = container(standard_module(), Some(code));
    validate(&valid_container).expect("structured CF validates");

    expect_validation_fixture("reject_unstructured_jump.json", ValidationCode::PayloadForm);
    expect_validation_fixture("reject_if_missing_arm.json", ValidationCode::PayloadForm);
    expect_validation_fixture(
        "reject_jump_into_block.json",
        ValidationCode::CfUnstructured,
    );
    expect_validation_fixture("reject_unknown_label.json", ValidationCode::UnknownLabel);
    expect_validation_fixture(
        "reject_missing_terminator.json",
        ValidationCode::CfMissingTerminator,
    );
    expect_validation_fixture(
        "reject_terminator_in_items.json",
        ValidationCode::CfMissingTerminator,
    );
    expect_validation_fixture(
        "reject_cond_br_cond_not_bool.json",
        ValidationCode::TypeMismatch,
    );

    let jump_into_block = {
        let ret = return_term("v1");
        let block_body = body_json(&[], &ret);
        let root = body_json(
            &[
                const_item("c", "bool", "true"),
                const_item("v1", "i64", "1"),
                block_item("L1", &block_body),
            ],
            &cond_br_term("c", "L1", "L1"),
        );
        let code = code_payload(&[code_function_json("f.main", &root)]);
        container(standard_module(), Some(code))
    };
    expect_validation(&jump_into_block, ValidationCode::CfUnstructured);

    let enclosing_label = {
        let ret = return_term("v1");
        let loop_body = body_json(&[], &cond_br_term("c", "L1", "L1"));
        let root = body_json(
            &[
                const_item("c", "bool", "true"),
                const_item("v1", "i64", "1"),
                loop_item("L1", &loop_body),
            ],
            &ret,
        );
        let code = code_payload(&[code_function_json("f.main", &root)]);
        container(standard_module(), Some(code))
    };
    validate(&enclosing_label).expect("enclosing label targets validate");
}

#[test]
fn vm_gen_01() {
    let decoded = decode(&fixture("valid_module.json")).unwrap();
    let validated = validate(&decoded).unwrap();
    assert!(check_generation("gen.fixture.0001", "gen.fixture.0002").is_err());
    assert!(check_generation("gen.fixture.0001", "gen.fixture.0001").is_ok());

    let err = check_generation("gen.fixture.0001", "gen.fixture.0002").unwrap_err();
    assert_eq!(err.code, ValidationCode::GenMismatch);
    assert_eq!(err.code.as_str(), "BV-GEN-MISMATCH");
    assert_eq!(err.to_string(), "BV-GEN-MISMATCH");

    let err = validated.check_generation("gen.fixture.0002").unwrap_err();
    assert_eq!(err.code, ValidationCode::GenMismatch);
    assert!(!validated.check_generation("gen.fixture.0001").is_err());

    let err = check_load_generation(Some("g2"), Some("g1"), true, "g3").unwrap_err();
    assert_eq!(err, ErrorCode::GenThirdLoad);
    assert_eq!(err.as_str(), "BC-GEN-THIRD-LOAD");
    assert!(check_load_generation(Some("g2"), Some("g1"), true, "g2").is_ok());
    assert!(check_load_generation(Some("g2"), Some("g1"), true, "g1").is_ok());
    assert!(check_load_generation(Some("g2"), Some("g1"), false, "g3").is_ok());
    assert!(check_load_generation(Some("g1"), None, true, "g2").is_ok());

    let err = decode(&fixture("reject_missing_required_section.json")).unwrap_err();
    assert_eq!(err.code, ErrorCode::SectionMissingRequired);
    let err = decode(&fixture("reject_bad_generation_id.json")).unwrap_err();
    assert_eq!(err.code, ErrorCode::GenIdentity);
}

#[test]
fn vm_obj_01() {
    assert_eq!(Coverage::ALL.len(), 4);
    assert_eq!(Coverage::Absent.as_str(), "absent");
    assert_eq!(Coverage::Partial.as_str(), "partial");
    assert_eq!(Coverage::Unsupported.as_str(), "unsupported");
    assert_eq!(Coverage::Unknown.as_str(), "unknown");
    assert!(!Coverage::Partial.is_absent());
    assert!(!Coverage::Unsupported.is_absent());
    assert!(!Coverage::Unknown.is_absent());
    assert!(Coverage::Absent.is_absent());
    assert!(Coverage::Unknown.blocks_promotion());
    assert!(Coverage::Unsupported.blocks_promotion());
    assert!(!Coverage::Absent.blocks_promotion());
    assert!(!Coverage::Partial.blocks_promotion());

    let all_absent = validate(&standard_container()).expect("all absent validates");
    for obligation in Obligation::ALL {
        assert_eq!(
            all_absent.coverage("f.main", obligation),
            Some(Coverage::Absent)
        );
    }

    let cells = [
        ("ownership", "in", "complete", "partial", Coverage::Partial),
        (
            "lifetime",
            "out",
            "complete",
            "unsupported",
            Coverage::Unsupported,
        ),
        ("effect", "in", "undecided", "unknown", Coverage::Unknown),
        ("capability", "in", "complete", "absent", Coverage::Absent),
    ];
    let facts = cells
        .iter()
        .map(|(obligation, fragment, analysis, coverage, _)| {
            fact_json(obligation, "f.main", fragment, analysis, coverage)
        })
        .collect::<Vec<_>>();
    let functions = vec![func_json("f.main", &[("p0", "i64")], "i64")];
    let exports = vec![export_json("sym.main", "f.main")];
    let module = module_payload(&functions, &exports, &facts);
    let validated =
        validate(&container(module, Some(standard_code()))).expect("mixed cells validate");
    for (obligation, _, _, _, expected) in cells {
        let actual = validated
            .coverage("f.main", obligation_from_str(obligation))
            .expect("cell present");
        assert!(!actual.is_absent() || expected == Coverage::Absent);
        match expected {
            Coverage::Partial => assert!(matches!(actual, Coverage::Partial)),
            Coverage::Unsupported => assert!(matches!(actual, Coverage::Unsupported)),
            Coverage::Unknown => assert!(matches!(actual, Coverage::Unknown)),
            Coverage::Absent => assert!(matches!(actual, Coverage::Absent)),
        }
    }

    expect_validation_fixture("reject_missing_fact.json", ValidationCode::FactCoverage);
    expect_validation_fixture("reject_duplicate_fact.json", ValidationCode::DuplicateDef);
    expect_validation_fixture(
        "reject_absent_out_of_fragment.json",
        ValidationCode::FactCoverage,
    );
    expect_validation_fixture(
        "reject_absent_partial_analysis.json",
        ValidationCode::FactCoverage,
    );
    expect_validation_fixture(
        "reject_bad_obligation_token.json",
        ValidationCode::FactCoverage,
    );
    expect_validation_fixture(
        "reject_bad_coverage_token.json",
        ValidationCode::FactCoverage,
    );

    let functions = vec![func_json("f.main", &[("p0", "i64")], "i64")];
    let exports = vec![export_json("sym.main", "f.main")];
    let build = |facts: Vec<String>| {
        container(
            module_payload(&functions, &exports, &facts),
            Some(standard_code()),
        )
    };

    let absent_undecided = build(vec![
        fact_json("ownership", "f.main", "in", "undecided", "absent"),
        absent_fact("lifetime", "f.main"),
        absent_fact("effect", "f.main"),
        absent_fact("capability", "f.main"),
    ]);
    expect_validation(&absent_undecided, ValidationCode::FactCoverage);

    let fragment_maybe = build(vec![
        fact_json("ownership", "f.main", "maybe", "complete", "absent"),
        absent_fact("lifetime", "f.main"),
        absent_fact("effect", "f.main"),
        absent_fact("capability", "f.main"),
    ]);
    expect_validation(&fragment_maybe, ValidationCode::FactCoverage);

    let analysis_done = build(vec![
        fact_json("ownership", "f.main", "in", "done", "absent"),
        absent_fact("lifetime", "f.main"),
        absent_fact("effect", "f.main"),
        absent_fact("capability", "f.main"),
    ]);
    expect_validation(&analysis_done, ValidationCode::FactCoverage);

    let absent_out = build(vec![
        fact_json("ownership", "f.main", "out", "complete", "absent"),
        absent_fact("lifetime", "f.main"),
        absent_fact("effect", "f.main"),
        absent_fact("capability", "f.main"),
    ]);
    expect_validation(&absent_out, ValidationCode::FactCoverage);

    let extra_subject = build(vec![
        absent_fact("ownership", "f.main"),
        absent_fact("lifetime", "f.main"),
        absent_fact("effect", "f.main"),
        absent_fact("capability", "f.main"),
        absent_fact("ownership", "f.ghost"),
    ]);
    expect_validation(&extra_subject, ValidationCode::FactCoverage);
}

fn obligation_from_str(text: &str) -> Obligation {
    match text {
        "ownership" => Obligation::Ownership,
        "lifetime" => Obligation::Lifetime,
        "effect" => Obligation::Effect,
        "capability" => Obligation::Capability,
        _ => panic!("unknown obligation {text}"),
    }
}

#[test]
fn vm_val_fuzz() {
    let valid = fixture("valid_module.json");
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };

    for _ in 0..20_000 {
        let choice = next() % 4;
        let bytes: Vec<u8> = match choice {
            0 => {
                let len = (next() % 96) as usize;
                (0..len).map(|_| next() as u8).collect()
            }
            1 => {
                let mut mutated = valid.clone();
                let index = (next() as usize) % mutated.len();
                mutated[index] ^= 1u8 << (next() % 8);
                mutated
            }
            2 => {
                let mut mutated = valid.clone();
                let len = (next() as usize) % mutated.len();
                mutated.truncate(len);
                mutated
            }
            _ => {
                let mut mutated = valid.clone();
                let index = (next() as usize) % mutated.len();
                mutated[index] = next() as u8;
                mutated
            }
        };
        if let Ok(container) = decode(&bytes) {
            if let Err(err) = validate(&container) {
                assert!(
                    ValidationCode::ALL.contains(&err.code),
                    "unknown validation code {:?}",
                    err.code
                );
            }
            let encoded = encode(&container);
            let roundtrip = decode(&encoded).expect("encoded container decodes");
            assert_eq!(roundtrip, container);
        }
    }
}
