use fabric::spec::{SpecFormat, SpecParser};
use std::process::Command;

const GOLDEN_YAML: &str = include_str!("fixtures/specs/golden.yaml");
const GOLDEN_JSON: &str = include_str!("fixtures/specs/golden.json");

#[test]
fn yaml_and_json_describe_the_same_project() {
    let yaml = SpecParser::parse(GOLDEN_YAML.as_bytes(), SpecFormat::Yaml)
        .expect("golden YAML should parse");
    let json = SpecParser::parse(GOLDEN_JSON.as_bytes(), SpecFormat::Json)
        .expect("golden JSON should parse");

    assert_eq!(yaml, json);
}

#[test]
fn unknown_nested_field_reports_its_specification_path() {
    let error = SpecParser::parse(
        include_bytes!("fixtures/specs/unknown-field.yaml"),
        SpecFormat::Yaml,
    )
    .expect_err("unknown field should be rejected");

    assert_eq!(
        error.id(),
        "SPEC.SCHEMA.UNKNOWN_FIELD",
        "unexpected schema error: {error}"
    );
    assert_eq!(error.path(), "identity.unsupportedOwnerPolicy");
}

#[test]
fn invalid_project_name_reports_the_identity_path() {
    let error = SpecParser::parse(
        include_bytes!("fixtures/specs/invalid-name.yaml"),
        SpecFormat::Yaml,
    )
    .expect_err("invalid name should be rejected");

    assert_eq!(error.id(), "SPEC.VALUE.INVALID_PROJECT_NAME");
    assert_eq!(error.path(), "identity.name");
}

#[test]
fn validate_reads_the_project_specification_from_the_working_directory() {
    let root = tempfile::tempdir().expect("temporary project root");
    std::fs::write(
        root.path().join("fabric.yaml"),
        include_bytes!("fixtures/specs/unknown-field.yaml"),
    )
    .expect("write invalid specification");

    let output = Command::new(
        std::env::var("CARGO_BIN_EXE_fabric").expect("Cargo should provide the fabric binary"),
    )
    .current_dir(root.path())
    .args(["--format", "json", "validate"])
    .output()
    .expect("fabric should start");

    assert_eq!(output.status.code(), Some(2));
    let diagnostic: serde_json::Value =
        serde_json::from_slice(&output.stderr).expect("diagnostic should be JSON");
    assert_eq!(diagnostic["id"], "SPEC.SCHEMA.UNKNOWN_FIELD");
    assert_eq!(diagnostic["path"], "identity.unsupportedOwnerPolicy");
}
