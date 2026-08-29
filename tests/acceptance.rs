use std::process::Command;

use fabric::canonical;
use fabric::manifest::Manifest;
use fabric::plan::{Planner, PlanningInput, RootSnapshot, VirtualFile};
use fabric::receipt::GenerationReceipt;
use fabric::spec::{SpecFormat, SpecParser};

fn run(root: &std::path::Path, args: &[&str]) -> std::process::Output {
    Command::new(std::env::var("CARGO_BIN_EXE_fabric").unwrap())
        .current_dir(root)
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn windows_golden_slice_executes_with_deterministic_and_ownership_boundaries() {
    let root = tempfile::tempdir().unwrap();
    let init = run(root.path(), &["--format", "json", "init"]);
    assert!(init.status.success(), "{}", String::from_utf8_lossy(&init.stderr));

    let yaml_bytes = std::fs::read(root.path().join("fabric.yaml")).unwrap();
    let yaml = SpecParser::parse(&yaml_bytes, SpecFormat::Yaml).unwrap();
    let validate_yaml = run(root.path(), &["--format", "json", "validate"]);
    assert!(validate_yaml.status.success());

    let json_root = tempfile::tempdir().unwrap();
    let json_bytes = serde_json::to_vec_pretty(&yaml).unwrap();
    std::fs::write(json_root.path().join("fabric.json"), &json_bytes).unwrap();
    std::fs::copy(
        root.path().join("fabric.lock"),
        json_root.path().join("fabric.lock"),
    )
    .unwrap();
    let json = SpecParser::parse(&json_bytes, SpecFormat::Json).unwrap();
    assert_eq!(canonical::digest(&yaml).unwrap(), canonical::digest(&json).unwrap());
    assert!(run(json_root.path(), &["validate"]).status.success());

    let before_plan = deterministic_files(root.path());
    let plan = run(root.path(), &["--format", "json", "plan"]);
    assert!(plan.status.success(), "{}", String::from_utf8_lossy(&plan.stderr));
    assert_eq!(deterministic_files(root.path()), before_plan);
    assert!(!root.path().join("Cargo.toml").exists());

    let generate = run(root.path(), &["--format", "json", "generate"]);
    assert!(
        generate.status.success(),
        "{}",
        String::from_utf8_lossy(&generate.stderr)
    );
    let manifest: Manifest = serde_json::from_slice(
        &std::fs::read(root.path().join(".fabric/manifest.json")).unwrap(),
    )
    .unwrap();
    let receipt_bytes = std::fs::read(root.path().join(".fabric/receipt.json")).unwrap();
    let _: GenerationReceipt = serde_json::from_slice(&receipt_bytes).unwrap();

    let check = run(root.path(), &["--format", "json", "check"]);
    assert!(check.status.success(), "{}", String::from_utf8_lossy(&check.stderr));
    let evidence: serde_json::Value = serde_json::from_slice(&check.stdout).unwrap();
    assert_eq!(evidence["observations"]["build"]["exitCode"], 0);
    assert_eq!(evidence["observations"]["liveness"]["statusCode"], 204);
    assert_eq!(evidence["observations"]["readiness"]["statusCode"], 204);
    assert_eq!(evidence["observations"]["create"]["statusCode"], 201);
    assert_eq!(evidence["observations"]["read"]["statusCode"], 200);
    assert_eq!(evidence["observations"]["recordsMatched"], true);
    assert_eq!(evidence["observations"]["gracefulShutdown"], true);
    assert!(evidence["startedAtUnixMs"].as_u64().is_some());
    assert!(evidence["toolVersions"]["cargo"].as_str().is_some());
    assert!(evidence["toolVersions"]["rustc"].as_str().is_some());

    let managed_before: Vec<_> = manifest
        .entries
        .iter()
        .filter(|entry| matches!(entry.ownership, fabric::plan::Ownership::Managed))
        .map(|entry| {
            (
                entry.path.clone(),
                std::fs::read(root.path().join(&entry.path)).unwrap(),
            )
        })
        .collect();
    let manifest_before = std::fs::read(root.path().join(".fabric/manifest.json")).unwrap();
    let receipt_before = std::fs::read(root.path().join(".fabric/receipt.json")).unwrap();
    let second_plan = run(root.path(), &["--format", "json", "plan"]);
    assert!(second_plan.status.success());
    let second_plan: serde_json::Value = serde_json::from_slice(&second_plan.stdout).unwrap();
    assert!(second_plan["actions"].as_array().unwrap().iter().all(|action| {
        action["kind"] == "preserve"
    }));
    let second_generate = run(root.path(), &["--format", "json", "generate"]);
    assert!(second_generate.status.success());
    let result: serde_json::Value = serde_json::from_slice(&second_generate.stdout).unwrap();
    assert_eq!(result["appliedOperations"], 0);
    assert_eq!(
        std::fs::read(root.path().join(".fabric/manifest.json")).unwrap(),
        manifest_before
    );
    assert_eq!(
        std::fs::read(root.path().join(".fabric/receipt.json")).unwrap(),
        receipt_before
    );
    for (path, bytes) in managed_before {
        assert_eq!(std::fs::read(root.path().join(path)).unwrap(), bytes);
    }

    let custom_seed = b"pub fn user_extension() -> &'static str { \"mine\" }\n";
    std::fs::write(root.path().join("src/app/mod.rs"), custom_seed).unwrap();
    assert!(run(root.path(), &["generate"]).status.success());
    assert_eq!(std::fs::read(root.path().join("src/app/mod.rs")).unwrap(), custom_seed);

    std::fs::write(root.path().join("src/main.rs"), b"managed drift\n").unwrap();
    let drift_receipt = std::fs::read(root.path().join(".fabric/receipt.json")).unwrap();
    let drift = run(root.path(), &["--format", "json", "plan"]);
    assert!(!drift.status.success());
    let diagnostic: serde_json::Value = serde_json::from_slice(&drift.stderr).unwrap();
    assert_eq!(diagnostic["id"], "DRIFT.MANAGED_FILE");
    assert_eq!(std::fs::read(root.path().join("src/main.rs")).unwrap(), b"managed drift\n");
    assert_eq!(
        std::fs::read(root.path().join(".fabric/receipt.json")).unwrap(),
        drift_receipt
    );

    let unsafe_root = tempfile::tempdir().unwrap();
    let unsafe_before = RootSnapshot::capture(unsafe_root.path()).unwrap().digest();
    for path in ["../escape", "CON.txt", "dir:stream"] {
        assert!(Planner::plan(
            &PlanningInput::new(
                "demo",
                "spec",
                "lock",
                vec![VirtualFile::managed(path, b"unsafe")],
            ),
            &RootSnapshot::capture(unsafe_root.path()).unwrap(),
        )
        .is_err());
    }
    let collision = Planner::plan(
        &PlanningInput::new(
            "demo",
            "spec",
            "lock",
            vec![
                VirtualFile::managed("src/main.rs", b"one"),
                VirtualFile::managed("SRC\\main.rs", b"two"),
            ],
        ),
        &RootSnapshot::capture(unsafe_root.path()).unwrap(),
    )
    .unwrap_err();
    assert_eq!(collision.id(), "PATH.CASE_COLLISION");
    assert_eq!(RootSnapshot::capture(unsafe_root.path()).unwrap().digest(), unsafe_before);

    let invalid = tempfile::tempdir().unwrap();
    assert!(run(invalid.path(), &["init"]).status.success());
    let invalid_yaml = String::from_utf8(
        std::fs::read(invalid.path().join("fabric.yaml")).unwrap(),
    )
    .unwrap()
    .replace("migrations: true", "migrations: false");
    std::fs::write(invalid.path().join("fabric.yaml"), invalid_yaml).unwrap();
    let invalid_result = run(invalid.path(), &["--format", "json", "validate"]);
    assert!(!invalid_result.status.success());
    let invalid_diagnostic: serde_json::Value =
        serde_json::from_slice(&invalid_result.stderr).unwrap();
    assert_eq!(
        invalid_diagnostic["id"],
        "POLICY.RUST_HTTP.MIGRATIONS_REQUIRED"
    );

    let deterministic_text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&manifest_before),
        String::from_utf8_lossy(&receipt_before)
    );
    assert!(!deterministic_text.contains("startedAt"));
    assert!(!deterministic_text.contains(":\\"));
    assert!(root.path().join(".fabric/state/last-check.json").is_file());
}

fn deterministic_files(root: &std::path::Path) -> Vec<(String, String)> {
    let mut files = Vec::new();
    for path in ["fabric.yaml", "fabric.lock", ".fabric/manifest.json", ".fabric/receipt.json"] {
        let full = root.join(path);
        if full.is_file() {
            files.push((
                path.to_owned(),
                canonical::sha256_hex(&std::fs::read(full).unwrap()),
            ));
        }
    }
    files
}
