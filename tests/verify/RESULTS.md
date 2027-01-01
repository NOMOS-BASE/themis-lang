# Independent TIR verifier conformance suite results

Deterministic record of the last run; no timestamps, paths or process ids.

- Total: 39
- Passed: 39
- Failed: 0
- Ruleset: `themis-verify.obligations.v3` 0.2.0
- TIR schema: `0.0.9` (canonical form `0.0.9`)

| Case | Title | Result | Checks | Spec |
|---|---|---|---|---|
| V01 | Moved value is not used after its move (VR-OWN) | PASS | 9 | THEMIS-ASSURANCE-SPEC-001 5.2 VR-OWN; WP-32 |
| V02 | Moved result used once is proven (VR-OWN) | PASS | 10 | THEMIS-ASSURANCE-SPEC-001 5.2 VR-OWN; WP-32 |
| V03 | Closed switch exhaustiveness is proven (VR-EXH) | PASS | 10 | THEMIS-ASSURANCE-SPEC-001 5.2 VR-EXH; WP-32 |
| V04 | Open record match with default is proven (VR-EXH) | PASS | 10 | THEMIS-ASSURANCE-SPEC-001 5.2 VR-EXH; WP-32 |
| V05 | Payload reading a different scrutinee is rejected (VR-EXH) | PASS | 9 | THEMIS-ASSURANCE-SPEC-001 5.2 VR-EXH; WP-32 |
| V06 | themis_main with the fixed () -> i64 signature is accepted (VR-ABI) | PASS | 10 | THEMIS-ABI-001 3.1; THEMIS-ASSURANCE-SPEC-001 5.2 VR-ABI; WP-32 |
| V07 | themis_main with parameters is rejected (VR-ABI) | PASS | 9 | THEMIS-ABI-001 3.1; WP-32 |
| V08 | themis_main const export is rejected (VR-ABI) | PASS | 9 | THEMIS-ABI-001 3.1; WP-32 |
| V09 | Exported function with private visibility is rejected (VR-ABI) | PASS | 9 | THEMIS-ABI-001 3.3; WP-32 |
| V10 | Exported capability without a grant boundary is rejected (VR-ABI) | PASS | 9 | THEMIS-ABI-001 3.5; WP-32 |
| V11 | Export table with fn, capability and const entries is proven (VR-ABI) | PASS | 10 | THEMIS-TIR-SCHEMA-001 1.2.1; WP-32 |
| V12 | Capability with sufficient derived rights is proven (VR-CAP) | PASS | 10 | THEMIS-LANG-LDS-001 8.2; THEMIS-ASSURANCE-SPEC-001 5.2 VR-CAP; WP-32 |
| V13 | Attenuated capability missing a required right is rejected (VR-CAP) | PASS | 9 | THEMIS-LANG-LDS-001 8.2; WP-32 |
| V14 | Bytes conversion primitives in a declared region are proven (VR-RGN) | PASS | 10 | THEMIS-TIR-SCHEMA-001 0.0.9 bytes_from_text/text_from_bytes/byte_text; WP-32 |
| V15 | Bytes conversion allocator mismatch is rejected (VR-RGN) | PASS | 9 | THEMIS-TIR-SCHEMA-001 1.6; WP-32 |
| V16 | Bytes conversion used outside its region is rejected (VR-RGN) | PASS | 9 | THEMIS-TIR-SCHEMA-001 1.6; WP-32 |
| V17 | bytes_eq operands are type-checked and accepted (VR-STRUCT) | PASS | 10 | THEMIS-TIR-SCHEMA-001 0.0.9 bytes_eq; WP-32 |
| V18 | Indirect call through a direct fn_ref includes callee effects (VR-EFF) | PASS | 10 | THEMIS-TIR-SCHEMA-001 0.0.9 fn_ref/call_indirect; WP-32 |
| V19 | Indirect call target effect outside the declared set is rejected (VR-EFF) | PASS | 9 | THEMIS-TIR-SCHEMA-001 0.0.9 fn_ref/call_indirect; WP-32 |
| V20 | Indirect call inside a task region is analyzed interprocedurally (VR-CONC) | PASS | 10 | THEMIS-TIR-SCHEMA-001 0.0.9 call_indirect; WP-32 pass 2 |
| V21 | Dispatch effects are resolved through the export table (VR-EFF) | PASS | 10 | THEMIS-TIR-SCHEMA-001 1.2.1 export table; WP-32 pass 2 |
| V22 | Dispatch target effect outside the declared set is rejected (VR-EFF) | PASS | 9 | THEMIS-ASSURANCE-SPEC-001 5.2 VR-EFF; WP-32 pass 2 |
| V23 | Indirect call through a statically known fn type checks matching candidates (VR-EFF) | PASS | 9 | THEMIS-TIR-SCHEMA-001 0.0.9 fn_ref/call_indirect; WP-32 pass 2 |
| V24 | Required rights through a block-parameter join are intersected (VR-CAP) | PASS | 9 | THEMIS-LANG-LDS-001 8.2; WP-32 pass 2 |
| V25 | Interprocedural callee write through a shared argument is a data race (VR-CONC) | PASS | 9 | THEMIS-ASSURANCE-SPEC-001 13; DR-LDS-D04; WP-32 pass 2 |
| V26 | Scope timeout in seconds is modeled (VR-SCP) | PASS | 10 | THEMIS-TIR-SCHEMA-001 1.5 timeout seconds; WP-32 pass 2 |
| V27 | Host-provisioned boundary capability_grant is exempt from class effects (VR-EFF) | PASS | 10 | THEMIS-STDLIB-001 14.4; WP-32 grant exemption |
| V28 | capability_derive still requires its class effect (VR-EFF) | PASS | 9 | THEMIS-STDLIB-001 14.4; WP-32 grant exemption |
| V29 | low_level functions with modeled instructions are analyzed (VR-RGN/EFF/CAP/ERR) | PASS | 10 | THEMIS-TIR-SCHEMA-001 1.8 low_level; WP-32 pass 3 |
| V30 | low_level with unsupported_construct stays unknown (VR RGN/EFF/CAP/ERR) | PASS | 10 | THEMIS-TIR-SCHEMA-001 1.6 unsupported_construct; WP-32 pass 3 |
| V31 | Capability returned from a call keeps its rights (VR-CAP) | PASS | 10 | DR-LDS-O13; WP-32 pass 3 |
| V32 | Capability narrowed by a callee return cannot satisfy a write requirement (VR-CAP) | PASS | 9 | DR-LDS-O13; WP-32 pass 3 |
| V33 | Capability narrowed by a callee return cannot be widened by attenuation (VR-CAP) | PASS | 9 | DR-LDS-O13; WP-32 pass 3 |
| V34 | Capability extracted from a composite argument is an explicit out-of-subset unknown (VR-CAP) | PASS | 9 | DR-LDS-O13; WP-32 pass 3 |
| V35 | call_indirect with an uninhabited fn type is out-of-fragment unknown (VR-CONC/EFF/CAP) | PASS | 10 | THEMIS-TIR-SCHEMA-001 0.0.9 call_indirect; WP-32 pass 3 |
| V36 | Canonical TIR corpus differential: 50 positive, 46 negative, VR-EXH/VR-ABI pass | PASS | 4 | THEMIS-TIR-SCHEMA-001 5; THEMIS-ASSURANCE-SPEC-001 5.2; WP-32 |
| V37 | Seeded fuzz run is deterministic with zero crashes and zero hangs | PASS | 7 | THEMIS-ASSURANCE-SPEC-001 15; docs/design/verifier-fuzz-report.md |
| V38 | --claims and --json report modes agree byte-for-byte | PASS | 3 | THEMIS-ASSURANCE-SPEC-001 5.2; WP-32 |
| V39 | TIR 0.0.10 external-reference fixture is accepted and a malformed external import is rejected | PASS | 6 | THEMIS-TIR-SCHEMA-001 1.12; docs/design/verifier-release-record.md |

Observed behaviour and known limits are recorded in README.md and
FEATURE-MAP.md beside this file.
