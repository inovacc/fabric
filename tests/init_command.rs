use std::process::Command;

use fabric::lockfile::ProjectLock;
use fabric::manifest::Manifest;
use fabric::receipt::{GenerationReceipt, ReceiptStatus};
use fabric::spec::{SpecFormat, SpecParser};

fn run(root: &std::path::Path, args: &[&str]) -> std::process::Output {
    Command::new(
        std::env::var("CARGO_BIN_EXE_fabric").expect("Cargo should provide the fabric binary"),
    )
    .current_dir(root)
    .args(args)
    .output()
    .expect("fabric should start")
}

#[test]
fn init_creates_a_governed_project_and_validate_accepts_it() {
    let root = tempfile::tempdir().expect("temporary root");

    let output = run(
        root.path(),
        &["--format", "json", "init", "--profile", "rust-http-sqlite"],
    );

    assert!(
        output.status.success(),
        "init failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["status"], "initialized");
    let spec_bytes = std::fs::read(root.path().join("fabric.yaml")).unwrap();
    SpecParser::parse(&spec_bytes, SpecFormat::Yaml).expect("initialized spec should parse");
    let lock: ProjectLock = serde_json::from_slice(
        &std::fs::read(root.path().join("fabric.lock")).unwrap(),
    )
    .expect("initialized lock should parse");
    assert_eq!(lock.pack.id, "rust-http-sqlite");
    let manifest: Manifest = serde_json::from_slice(
        &std::fs::read(root.path().join(".fabric/manifest.json")).unwrap(),
    )
    .expect("manifest should parse");
    assert_eq!(manifest.project_id, "demo-service");
    let receipt: GenerationReceipt = serde_json::from_slice(
        &std::fs::read(root.path().join(".fabric/receipt.json")).unwrap(),
    )
    .expect("receipt should parse");
    assert_eq!(receipt.status, ReceiptStatus::Initialized);

    let validate = run(root.path(), &["--format", "json", "validate"]);
    assert!(
        validate.status.success(),
        "validate failed: {}",
        String::from_utf8_lossy(&validate.stderr)
    );
}

#[test]
fn init_refuses_a_non_empty_directory_without_changing_it() {
    let root = tempfile::tempdir().expect("temporary root");
    std::fs::write(root.path().join("keep.txt"), b"user content").unwrap();

    let output = run(root.path(), &["--format", "json", "init"]);

    assert_eq!(output.status.code(), Some(2));
    let error: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(error["id"], "COLLISION.NON_EMPTY_ROOT");
    assert_eq!(std::fs::read(root.path().join("keep.txt")).unwrap(), b"user content");
    assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
}

