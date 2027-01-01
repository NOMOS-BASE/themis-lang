use std::path::PathBuf;

use themis_bytecode::{
    decode, encode, encode_module, Container, DecodeError, ErrorCode, Header, MinimalModule,
    Provenance, Section, TirHash, CODE_TAG, DEBUG_TAG, FORMAT_VERSION, MAGIC, REQUIRED_BIT,
    REQUIRED_TAG, SCHEMA_VERSION,
};

const ALL_CODES: [&str; 16] = [
    "BC-MAGIC",
    "BC-FORMAT-VERSION",
    "BC-SCHEMA-VERSION",
    "BC-SCHEMA-FIELD",
    "BC-HEADER-FIELD",
    "BC-TIR-HASH-TUPLE",
    "BC-GEN-IDENTITY",
    "BC-SECTION-TAG-RESERVED",
    "BC-SECTION-FLAGS",
    "BC-SECTION-LENGTH",
    "BC-SECTION-UNKNOWN-REQUIRED",
    "BC-SECTION-ORDER",
    "BC-SECTION-MISSING-REQUIRED",
    "BC-SECTION-DUPLICATE-REQUIRED",
    "BC-SECTION-CARDINALITY",
    "BC-GEN-THIRD-LOAD",
];

const FUZZ_ITERATIONS: usize = 200_000;

fn fixture(name: &str) -> Vec<u8> {
    let dir = PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../spec/bytecode/fixtures"
    ));
    std::fs::read(dir.join(name)).unwrap()
}

fn assert_known_code(code: ErrorCode) {
    assert!(
        ALL_CODES.contains(&code.as_str()),
        "unknown error code {}",
        code.as_str()
    );
}

fn expect_err(bytes: &[u8], expected: ErrorCode) {
    let err: DecodeError = decode(bytes).expect_err("expected rejection");
    assert_eq!(err.code, expected);
    assert_eq!(err.error_code(), expected);
    assert_eq!(err.to_string(), expected.as_str());
    assert_known_code(err.code);
}

fn text_replace(bytes: &[u8], from: &str, to: &str) -> Vec<u8> {
    let text = std::str::from_utf8(bytes).unwrap();
    assert!(text.contains(from), "missing substring {from:?}");
    text.replacen(from, to, 1).into_bytes()
}

fn sample_tir_hash() -> TirHash {
    TirHash {
        canonicalization_version: "0.0.5".to_string(),
        hash_algorithm: "sha-256".to_string(),
        digest: "a".repeat(64),
    }
}

fn sample_provenance() -> Provenance {
    Provenance {
        compiler_version: "0.0.1".to_string(),
        toolchain_pin: None,
    }
}

fn sample_container() -> Container {
    Container {
        magic: MAGIC.to_string(),
        format_version: FORMAT_VERSION.to_string(),
        schema_version: SCHEMA_VERSION.to_string(),
        header: Header {
            module_id: "sample.module".to_string(),
            generation_id: "gen.sample.0001".to_string(),
            tir_hash: sample_tir_hash(),
            provenance: sample_provenance(),
        },
        sections: vec![Section {
            tag: REQUIRED_TAG,
            flags: REQUIRED_BIT,
            payload: vec![],
        }],
    }
}

#[test]
fn vm_dec_01() {
    let valid = fixture("valid-minimal.json");
    let pair_a = fixture("debug-strip-pair-a.json");
    let pair_b = fixture("debug-strip-pair-b.json");

    let container = decode(&valid).expect("valid-minimal decodes");
    let a = decode(&pair_a).expect("debug strip pair a decodes");
    let b = decode(&pair_b).expect("debug strip pair b decodes");

    assert_eq!(encode(&container), valid);
    assert_eq!(container.magic, "THEMISVM");
    assert_eq!(container.format_version, "0.0.2");
    assert_eq!(container.schema_version, "0.0.2");
    assert_eq!(container.header.module_id, "fixture.bytecode.minimal");
    assert_eq!(container.header.generation_id, "gen.fixture.0001");
    assert_eq!(container.header.tir_hash.canonicalization_version, "0.0.5");
    assert_eq!(container.header.tir_hash.hash_algorithm, "sha-256");
    assert_eq!(
        container.header.tir_hash.digest,
        "a7eef9477fc25b50d8b6f194f945a63448f74f32f45c7987f77afb116017eec8"
    );
    assert_eq!(container.header.provenance.compiler_version, "0.0.1");
    assert_eq!(container.header.provenance.toolchain_pin, None);
    assert_eq!(container.sections.len(), 1);
    assert_eq!(
        container.section(REQUIRED_TAG),
        Some(&Section {
            tag: REQUIRED_TAG,
            flags: REQUIRED_BIT,
            payload: vec![],
        })
    );
    assert_eq!(a.sections.len(), 2);
    assert_eq!(a.section(DEBUG_TAG).unwrap().payload, b"debug:fixture:span");
    assert_eq!(b.sections.len(), 1);
}

#[test]
fn vm_dec_02() {
    let base = sample_container();
    let base_bytes = encode(&base);

    for (name, expected) in [
        (
            "duplicate-required-section.json",
            ErrorCode::SectionDuplicateRequired,
        ),
        ("malformed-length.json", ErrorCode::SectionLength),
        (
            "unknown-required-section.json",
            ErrorCode::SectionUnknownRequired,
        ),
    ] {
        expect_err(&fixture(name), expected);
    }

    let mut wrong_magic = base.clone();
    wrong_magic.magic = "NOPE".to_string();
    expect_err(&encode(&wrong_magic), ErrorCode::Magic);

    let mut wrong_format = base.clone();
    wrong_format.format_version = "9.9.9".to_string();
    expect_err(&encode(&wrong_format), ErrorCode::FormatVersion);

    let mut wrong_schema = base.clone();
    wrong_schema.schema_version = "9.9.9".to_string();
    expect_err(&encode(&wrong_schema), ErrorCode::SchemaVersion);

    expect_err(
        &text_replace(
            &base_bytes,
            "\"magic\":\"THEMISVM\"",
            "\"extra\":0,\"magic\":\"THEMISVM\"",
        ),
        ErrorCode::SchemaField,
    );
    expect_err(b"{", ErrorCode::SchemaField);
    expect_err(b"[]", ErrorCode::SchemaField);
    expect_err(&[0xff, 0xfe], ErrorCode::SchemaField);
    expect_err(
        b"{\"magic\":\"THEMISVM\",\"magic\":\"THEMISVM\"}",
        ErrorCode::SchemaField,
    );
    let mut trailing = base_bytes.clone();
    trailing.push(b'x');
    expect_err(&trailing, ErrorCode::SchemaField);
    let mut deep = "[".repeat(130).into_bytes();
    deep.extend("]".repeat(130).bytes());
    expect_err(&deep, ErrorCode::SchemaField);

    let mut bad_header = base.clone();
    bad_header.header.module_id = String::new();
    expect_err(&encode(&bad_header), ErrorCode::HeaderField);

    let mut bad_tir_hash = base.clone();
    bad_tir_hash.header.tir_hash.hash_algorithm = "md5".to_string();
    expect_err(&encode(&bad_tir_hash), ErrorCode::TirHashTuple);

    let mut bad_generation = base.clone();
    bad_generation.header.generation_id = String::new();
    expect_err(&encode(&bad_generation), ErrorCode::GenIdentity);

    let mut reserved_tag = base.clone();
    reserved_tag.sections = vec![Section {
        tag: 0,
        flags: 0,
        payload: vec![],
    }];
    expect_err(&encode(&reserved_tag), ErrorCode::SectionTagReserved);

    let mut bad_flags = base.clone();
    bad_flags.sections = vec![Section {
        tag: REQUIRED_TAG,
        flags: 0,
        payload: vec![],
    }];
    expect_err(&encode(&bad_flags), ErrorCode::SectionFlags);

    let mut bad_order = base.clone();
    bad_order.sections = vec![
        Section {
            tag: CODE_TAG,
            flags: 0,
            payload: vec![],
        },
        Section {
            tag: REQUIRED_TAG,
            flags: REQUIRED_BIT,
            payload: vec![],
        },
    ];
    expect_err(&encode(&bad_order), ErrorCode::SectionOrder);

    let mut missing_required = base.clone();
    missing_required.sections = vec![Section {
        tag: CODE_TAG,
        flags: 0,
        payload: vec![],
    }];
    expect_err(
        &encode(&missing_required),
        ErrorCode::SectionMissingRequired,
    );

    let mut cardinality = base.clone();
    cardinality.sections = vec![
        Section {
            tag: REQUIRED_TAG,
            flags: REQUIRED_BIT,
            payload: vec![],
        },
        Section {
            tag: CODE_TAG,
            flags: 0,
            payload: vec![],
        },
        Section {
            tag: CODE_TAG,
            flags: 0,
            payload: vec![],
        },
    ];
    expect_err(&encode(&cardinality), ErrorCode::SectionCardinality);

    let table: Vec<&str> = ErrorCode::ALL.iter().map(|code| code.as_str()).collect();
    assert_eq!(table.len(), 16);
    for code in ALL_CODES {
        assert!(table.contains(&code), "missing table code {code}");
    }
}

#[test]
fn vm_sec_01() {
    let module = MinimalModule {
        module_id: "sample.module".to_string(),
        generation_id: "gen.sample.0001".to_string(),
        tir_hash: sample_tir_hash(),
        provenance: sample_provenance(),
        module_payload: vec![0x01, 0x02, 0x03],
        code_payload: None,
        debug_payload: None,
    };
    let base = module.into_container();

    let mut with_unknown = base.clone();
    with_unknown.sections.push(Section {
        tag: 0x0042,
        flags: 0,
        payload: vec![0xde, 0xad, 0xbe, 0xef],
    });
    with_unknown.sections.push(Section {
        tag: 0x0100,
        flags: 0,
        payload: vec![0x00, 0xff],
    });
    let bytes = encode(&with_unknown);
    let decoded = decode(&bytes).expect("unknown optional sections accepted");
    assert_eq!(decoded, with_unknown);
    assert_eq!(decoded.sections.len(), 3);
    assert_eq!(
        decoded.section(0x0042).unwrap().payload,
        vec![0xde, 0xad, 0xbe, 0xef]
    );
    assert_eq!(decoded.section(0x0100).unwrap().payload, vec![0x00, 0xff]);
    assert_eq!(decoded.header, base.header);
    assert_eq!(decoded.section(REQUIRED_TAG), base.section(REQUIRED_TAG));

    let mut unknown_required = base.clone();
    unknown_required.sections.push(Section {
        tag: 0x0042,
        flags: REQUIRED_BIT,
        payload: vec![0x01],
    });
    expect_err(
        &encode(&unknown_required),
        ErrorCode::SectionUnknownRequired,
    );

    let mut order_violation = base.clone();
    order_violation.sections.push(Section {
        tag: 0x0100,
        flags: 0,
        payload: vec![],
    });
    order_violation.sections.push(Section {
        tag: 0x0042,
        flags: 0,
        payload: vec![],
    });
    expect_err(&encode(&order_violation), ErrorCode::SectionOrder);
}

#[test]
fn vm_dbg_01() {
    let a_bytes = fixture("debug-strip-pair-a.json");
    let b_bytes = fixture("debug-strip-pair-b.json");
    let a = decode(&a_bytes).expect("pair a decodes");
    let b = decode(&b_bytes).expect("pair b decodes");

    let stripped = a.strip_debug();
    assert_eq!(encode(&stripped), b_bytes);
    assert_eq!(stripped.header, a.header);
    assert_eq!(b.header, a.header);
    let known_a: Vec<&Section> = a
        .sections
        .iter()
        .filter(|section| section.tag != DEBUG_TAG)
        .collect();
    let known_b: Vec<&Section> = b.sections.iter().collect();
    assert_eq!(known_a, known_b);
    assert_eq!(stripped.sections, b.sections);
    assert!(decode(&encode(&stripped)).is_ok());
}

#[test]
fn vm_gen_01() {
    let valid = fixture("valid-minimal.json");
    let decoded = decode(&valid).expect("valid-minimal decodes");
    assert_eq!(decoded.header.generation_id, "gen.fixture.0001");

    let without_id = text_replace(&valid, "\"generation_id\":\"gen.fixture.0001\",", "");
    expect_err(&without_id, ErrorCode::GenIdentity);
    expect_err(
        &text_replace(
            &valid,
            "\"generation_id\":\"gen.fixture.0001\"",
            "\"generation_id\":\"\"",
        ),
        ErrorCode::GenIdentity,
    );
    expect_err(
        &text_replace(
            &valid,
            "\"generation_id\":\"gen.fixture.0001\"",
            "\"generation_id\":\"   \"",
        ),
        ErrorCode::GenIdentity,
    );

    let base = sample_container();
    for opaque in ["gen-x/1", "0", "opaque:generation/42", "g"] {
        let mut container = base.clone();
        container.header.generation_id = opaque.to_string();
        let bytes = encode(&container);
        let roundtrip = decode(&bytes).expect("opaque generation id accepted");
        assert_eq!(roundtrip.header.generation_id, opaque);
        assert_eq!(roundtrip, container);
    }
}

struct Rng {
    state: u64,
}

impl Rng {
    fn new(seed: u64) -> Self {
        Rng { state: seed }
    }

    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

#[test]
fn vm_fuzz_01() {
    let valid_minimal = fixture("valid-minimal.json");
    let pair_a = fixture("debug-strip-pair-a.json");
    let mut rng = Rng::new(0x1234_5678_9ABC_DEF0);

    for iteration in 0..FUZZ_ITERATIONS {
        let bytes = if iteration % 2 == 0 {
            let len = (rng.next() % 257) as usize;
            let mut buf = vec![0u8; len];
            let mut index = 0;
            while index < len {
                let word = rng.next().to_le_bytes();
                let take = (len - index).min(8);
                buf[index..index + take].copy_from_slice(&word[..take]);
                index += take;
            }
            buf
        } else {
            let source = if rng.next() & 1 == 0 {
                &valid_minimal
            } else {
                &pair_a
            };
            let mut buf = source.clone();
            match rng.next() % 3 {
                0 => {
                    if !buf.is_empty() {
                        let index = (rng.next() as usize) % buf.len();
                        let bit = 1u8 << (rng.next() % 8) as u8;
                        buf[index] ^= bit;
                    }
                }
                1 => {
                    let new_len = if buf.is_empty() {
                        0
                    } else {
                        (rng.next() as usize) % buf.len()
                    };
                    buf.truncate(new_len);
                }
                _ => {
                    if !buf.is_empty() {
                        let index = (rng.next() as usize) % buf.len();
                        buf[index] = (rng.next() & 0xff) as u8;
                    }
                }
            }
            buf
        };

        match decode(&bytes) {
            Err(err) => assert_known_code(err.error_code()),
            Ok(container) => {
                let encoded = encode(&container);
                let decoded = decode(&encoded).expect("re-encoded container decodes");
                assert_eq!(container, decoded);
                assert_eq!(encode(&decoded), encoded);
            }
        }
    }
}

#[test]
fn roundtrip_minimal_module() {
    let module = MinimalModule {
        module_id: "sample.minimal".to_string(),
        generation_id: "gen.sample.0002".to_string(),
        tir_hash: sample_tir_hash(),
        provenance: sample_provenance(),
        module_payload: vec![0, 1, 2, 0xff],
        code_payload: None,
        debug_payload: None,
    };
    let bytes = encode_module(&module);
    let expected = module.into_container();
    let decoded = decode(&bytes).expect("minimal module decodes");
    assert_eq!(decoded, expected);
    assert_eq!(encode(&decoded), bytes);
}

#[test]
fn roundtrip_with_debug_and_unknown_optional() {
    let module = MinimalModule {
        module_id: "sample.full".to_string(),
        generation_id: "gen.sample.0003".to_string(),
        tir_hash: sample_tir_hash(),
        provenance: Provenance {
            compiler_version: "0.0.1".to_string(),
            toolchain_pin: Some("rust-1.101.0".to_string()),
        },
        module_payload: vec![0x10, 0x20],
        code_payload: Some(vec![0x30, 0x40, 0x50]),
        debug_payload: Some(b"debug:payload".to_vec()),
    };
    let mut container = module.into_container();
    container.sections.push(Section {
        tag: 0x0042,
        flags: 0,
        payload: vec![0xee, 0xff],
    });
    container.sections.push(Section {
        tag: 0x0100,
        flags: 0,
        payload: vec![],
    });
    let bytes = encode(&container);
    let decoded = decode(&bytes).expect("container with unknown optional sections decodes");
    assert_eq!(decoded, container);
    assert_eq!(encode(&decoded), bytes);
}

#[test]
fn roundtrip_decode_encode_idempotent() {
    for name in [
        "valid-minimal.json",
        "debug-strip-pair-a.json",
        "debug-strip-pair-b.json",
    ] {
        let bytes = fixture(name);
        let container = decode(&bytes).expect("fixture decodes");
        let encoded = encode(&container);
        assert_eq!(encoded, bytes, "canonical bytes for {name}");
        let decoded = decode(&encoded).expect("canonical bytes decode");
        assert_eq!(decoded, container);
        assert_eq!(encode(&decoded), encoded);
    }

    let container = sample_container();
    let encoded = encode(&container);
    let decoded = decode(&encoded).expect("sample container decodes");
    assert_eq!(decoded, container);
    assert_eq!(encode(&decoded), encoded);
}
