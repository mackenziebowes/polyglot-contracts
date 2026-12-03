use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use platonic_types::grammar::GRAMMAR_REF;
use platonic_types::{check_dir, compile_str, emit_to_dir, CompileError};

fn unique_temp_dir(label: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("platonic_{label}_{}_{}", std::process::id(), nanos));
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn kokumi_example_parses_and_validates() {
    let src = fs::read_to_string(Path::new("examples/kokumi.pt")).unwrap();
    let schema = compile_str(&src).expect("kokumi.pt should compile cleanly");
    assert_eq!(schema.types.len(), 4);
}

#[test]
fn emit_check_and_detect_drift() {
    let out = unique_temp_dir("drift");
    let schema_path = Path::new("examples/kokumi.pt");

    let bundle = emit_to_dir(schema_path, &out).expect("emit should succeed");
    assert!(bundle.sql_schema.contains("CREATE TABLE IF NOT EXISTS leads"));
    assert!(bundle
        .sql_schema
        .contains("CREATE TABLE IF NOT EXISTS beacon_hits"));
    assert!(bundle.ts_contracts.contains("export function parseLeadInput"));
    assert!(bundle.ts_contracts.contains("export function parseBeaconHit"));
    assert!(bundle.ts_contracts.contains("export function parseDeliveryState"));

    let clean = check_dir(schema_path, &out).expect("check should succeed");
    assert!(clean.drifted_files.is_empty());

    // Tamper with generated rust/mod.rs
    let rust_path = out.join("rust/mod.rs");
    let mut tampered = fs::read_to_string(&rust_path).unwrap();
    tampered.push_str("\n// sneaky direct edit\n");
    fs::write(&rust_path, tampered).unwrap();

    let drifted = check_dir(schema_path, &out).expect("check should report drift");
    assert_eq!(drifted.drifted_files, vec![rust_path]);

    let _ = fs::remove_dir_all(&out);
}

#[test]
fn self_teaching_diagnostics() {
    // 1. Unknown decorator @not_empty
    let err = compile_str("record A { msg: string @not_empty }").unwrap_err();
    let msg = err.to_string();
    assert!(matches!(err, CompileError::Parse(_)));
    assert!(msg.contains("string(1..=N) @trim"));
    assert!(msg.contains("platonic grammar"));

    // 2. Reversed range 10..=5
    let err = compile_str("record A { msg: string(10..=5) }").unwrap_err();
    assert!(matches!(err, CompileError::Ir(_)));
    assert!(err.to_string().contains("10..=5"));

    // 3. Unknown type ref
    let err = compile_str("record A { kind: MissingEnum }").unwrap_err();
    assert!(matches!(err, CompileError::Ir(_)));
    assert!(err.to_string().contains("MissingEnum"));

    // 4. Cyclic record
    let err = compile_str("record A { b: B }\nrecord B { a: A }").unwrap_err();
    assert!(matches!(err, CompileError::Ir(_)));
    assert!(err.to_string().contains("cyclic"));
}

#[test]
fn grammar_reference_stays_under_3200_chars() {
    assert!(
        GRAMMAR_REF.len() < 3200,
        "grammar reference length {} exceeded 3200 chars",
        GRAMMAR_REF.len()
    );
}

#[test]
fn emitted_rust_compiles_and_passes_all_golden_vectors() {
    let out = unique_temp_dir("rustc_test");
    let schema_path = Path::new("examples/kokumi.pt");
    emit_to_dir(schema_path, &out).unwrap();

    let rust_mod = out.join("rust/mod.rs");
    let test_bin = out.join("rust_mod_test");

    // 1. Compile and run embedded #[cfg(test)] inside emitted rust/mod.rs
    let status = Command::new("rustc")
        .args([
            "--edition",
            "2021",
            "--test",
            rust_mod.to_str().unwrap(),
            "-o",
            test_bin.to_str().unwrap(),
        ])
        .status()
        .expect("rustc must be available");
    assert!(status.success(), "rustc --test on emitted rust/mod.rs failed");

    let run = Command::new(&test_bin).status().unwrap();
    assert!(run.success(), "emitted rust/mod.rs unit tests failed");

    // 2. Compile and run a driver verifying every golden vector in vectors/golden.json
    let golden_path = out.join("vectors/golden.json");
    let driver_rs = out.join("golden_driver.rs");
    let driver_bin = out.join("golden_driver_bin");

    let driver_src = format!(
        r##"#[allow(dead_code)]
mod generated {{
    include!({rust_mod:?});
}}
use generated::{{parse_beacon_hit_value, parse_delivery_state_value, parse_lead_input_value, JsonValue}};

fn main() {{
    let raw = std::fs::read_to_string({golden_path:?}).unwrap();
    let root = JsonValue::parse(&raw).unwrap();
    let JsonValue::Object(entries) = root else {{ panic!("root must be object") }};
    let cases = entries.iter().find(|(k, _)| k == "cases").unwrap().1.clone();
    let JsonValue::Array(items) = cases else {{ panic!("cases must be array") }};
    assert!(!items.is_empty());

    for item in &items {{
        let JsonValue::Object(map) = item else {{ panic!("case must be object") }};
        let get = |key: &str| &map.iter().find(|(k, _)| k == key).unwrap().1;
        let JsonValue::Str(target) = get("target") else {{ panic!() }};
        let JsonValue::Str(name) = get("name") else {{ panic!() }};
        let JsonValue::Bool(expected_valid) = get("valid") else {{ panic!() }};
        let input = get("input");

        let res = match target.as_str() {{
            "LeadInput" => parse_lead_input_value(input, "$").map(|_| ()),
            "BeaconHit" => parse_beacon_hit_value(input, "$").map(|_| ()),
            "DeliveryState" => parse_delivery_state_value(input, "$").map(|_| ()),
            other => panic!("unexpected target {{other}}"),
        }};
        assert_eq!(
            res.is_ok(),
            *expected_valid,
            "vector mismatch for {{target}}.{{name}}: got {{res:?}}, expected valid={{expected_valid}}"
        );
        if !expected_valid {{
            if let JsonValue::Str(exp_field) = get("error_field") {{
                let err = res.unwrap_err();
                assert_eq!(err.field, exp_field, "wrong error field on {{target}}.{{name}}");
            }}
        }}
    }}

    // Verify @trim and @alias precedence behavior specifically
    let trimmed = generated::parse_lead_input(
        r#"{{"kind":"consult","email":"  hi@example.com  ","message":"  hello world  "}}"#
    ).unwrap();
    assert_eq!(trimmed.email, "hi@example.com");
    assert_eq!(trimmed.message, "hello world");

    let primary_wins = generated::parse_beacon_hit(
        r#"{{"path":"/post","publishedAt":"2026-12-02T14:30:00Z","published":"2020-01-01"}}"#
    ).unwrap();
    assert_eq!(primary_wins.published_at.as_deref(), Some("2026-12-02T14:30:00Z"));

    let fallback_used = generated::parse_beacon_hit(
        r#"{{"path":"/post","published":"2026-12-01"}}"#
    ).unwrap();
    assert_eq!(fallback_used.published_at.as_deref(), Some("2026-12-01"));
}}
"##,
        rust_mod = rust_mod,
        golden_path = golden_path,
    );
    fs::write(&driver_rs, driver_src).unwrap();

    let status2 = Command::new("rustc")
        .args([
            "--edition",
            "2021",
            driver_rs.to_str().unwrap(),
            "-o",
            driver_bin.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(status2.success(), "golden_driver compilation failed");

    let run2 = Command::new(&driver_bin).status().unwrap();
    assert!(run2.success(), "golden_driver execution failed");

    let _ = fs::remove_dir_all(&out);
}
