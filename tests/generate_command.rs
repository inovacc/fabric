use std::process::Command;

use fabric::canonical;
use fabric::manifest::Manifest;
use fabric::plan::Ownership;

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
fn generate_emits_the_complete_owned_rust_service_tree() {
    let root = tempfile::tempdir().expect("temporary root");
    let init = run(root.path(), &["init"]);
    assert!(init.status.success(), "init failed: {}", String::from_utf8_lossy(&init.stderr));

    let generate = run(root.path(), &["--format", "json", "generate"]);

    assert!(
        generate.status.success(),
        "generate failed: {}",
        String::from_utf8_lossy(&generate.stderr)
    );
    let result: serde_json::Value = serde_json::from_slice(&generate.stdout).unwrap();
    assert_eq!(result["status"], "generated");
    for path in [
        "Cargo.toml",
        "migrations/0001_fabric_probe.sql",
        "src/main.rs",
        "src/app/mod.rs",
        "src/fabric_generated/mod.rs",
        "src/fabric_generated/config.rs",
        "src/fabric_generated/database.rs",
        "src/fabric_generated/telemetry.rs",
        "src/fabric_generated/lifecycle.rs",
        "src/fabric_generated/http.rs",
        "src/fabric_generated/probe.rs",
    ] {
        assert!(root.path().join(path).is_file(), "missing generated file {path}");
    }

    let manifest: Manifest = serde_json::from_slice(
        &std::fs::read(root.path().join(".fabric/manifest.json")).unwrap(),
    )
    .unwrap();
    let app = manifest.find("src/app/mod.rs").expect("app seed ownership");
    assert_eq!(app.ownership, Ownership::UserSeed);
    for entry in manifest
        .entries
        .iter()
        .filter(|entry| entry.ownership == Ownership::Managed)
    {
        let bytes = std::fs::read(root.path().join(&entry.path)).unwrap();
        assert_eq!(canonical::sha256_hex(&bytes), entry.digest, "{}", entry.path);
    }
}

#[test]
fn repeat_generation_applies_no_managed_operations_and_preserves_digests() {
    let root = tempfile::tempdir().expect("temporary root");
    assert!(run(root.path(), &["init"]).status.success());
    assert!(run(root.path(), &["generate"]).status.success());

    let manifest_before = std::fs::read(root.path().join(".fabric/manifest.json")).unwrap();
    let receipt_before = std::fs::read(root.path().join(".fabric/receipt.json")).unwrap();
    let manifest: Manifest = serde_json::from_slice(&manifest_before).unwrap();
    let managed_before: Vec<_> = manifest
        .entries
        .iter()
        .filter(|entry| entry.ownership == Ownership::Managed)
        .map(|entry| (entry.path.clone(), entry.digest.clone()))
        .collect();

    let second = run(root.path(), &["--format", "json", "generate"]);

    assert!(
        second.status.success(),
        "second generate failed: {}",
        String::from_utf8_lossy(&second.stderr)
    );
    let result: serde_json::Value = serde_json::from_slice(&second.stdout).unwrap();
    assert_eq!(result["appliedOperations"], 0);
    assert_eq!(
        std::fs::read(root.path().join(".fabric/manifest.json")).unwrap(),
        manifest_before
    );
    assert_eq!(
        std::fs::read(root.path().join(".fabric/receipt.json")).unwrap(),
        receipt_before
    );
    let manifest_after: Manifest = serde_json::from_slice(&manifest_before).unwrap();
    let managed_after: Vec<_> = manifest_after
        .entries
        .iter()
        .filter(|entry| entry.ownership == Ownership::Managed)
        .map(|entry| (entry.path.clone(), entry.digest.clone()))
        .collect();
    assert_eq!(managed_after, managed_before);
}
