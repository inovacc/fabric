use std::process::Command;

use fabric::lockfile::ProjectLock;

fn run(root: &std::path::Path, args: &[&str]) -> std::process::Output {
    Command::new(std::env::var("CARGO_BIN_EXE_fabric").unwrap())
        .current_dir(root)
        .args(args)
        .output()
        .unwrap()
}

fn governed_project() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    assert!(run(root.path(), &["init"]).status.success());
    assert!(run(root.path(), &["generate"]).status.success());
    root
}

fn make_lock_stale(root: &std::path::Path) -> Vec<u8> {
    let path = root.join("fabric.lock");
    let mut lock: ProjectLock = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    lock.pack.version = "0.9.0".to_owned();
    let bytes = lock.to_pretty_json().unwrap();
    std::fs::write(path, &bytes).unwrap();
    bytes
}

#[test]
fn ordinary_commands_reject_a_stale_lock_without_rewriting_it() {
    let root = governed_project();
    let stale = make_lock_stale(root.path());

    for command in ["validate", "plan", "generate"] {
        let output = run(root.path(), &["--format", "json", command]);
        assert!(!output.status.success(), "{command} unexpectedly succeeded");
        let diagnostic: serde_json::Value = serde_json::from_slice(&output.stderr).unwrap();
        assert_eq!(diagnostic["id"], "LOCK.PACK.INCOMPATIBLE");
        assert_eq!(std::fs::read(root.path().join("fabric.lock")).unwrap(), stale);
    }
}

#[test]
fn update_lock_is_previewed_without_writes_then_applied_with_generation() {
    let root = governed_project();
    let stale = make_lock_stale(root.path());

    let preview = run(root.path(), &["--format", "json", "plan", "--update-lock"]);

    assert!(
        preview.status.success(),
        "preview failed: {}",
        String::from_utf8_lossy(&preview.stderr)
    );
    let plan: serde_json::Value = serde_json::from_slice(&preview.stdout).unwrap();
    assert_eq!(plan["lockRefresh"]["changed"], true);
    assert_eq!(plan["lockRefresh"]["proposedLock"]["pack"]["version"], "1.0.0");
    assert!(plan["actions"].as_array().unwrap().iter().any(|action| {
        action["kind"] == "replace" && action["path"] == "fabric.lock"
    }));
    assert_eq!(std::fs::read(root.path().join("fabric.lock")).unwrap(), stale);

    let apply = run(
        root.path(),
        &["--format", "json", "generate", "--update-lock"],
    );
    assert!(
        apply.status.success(),
        "apply failed: {}",
        String::from_utf8_lossy(&apply.stderr)
    );
    let refreshed: ProjectLock =
        serde_json::from_slice(&std::fs::read(root.path().join("fabric.lock")).unwrap()).unwrap();
    assert_eq!(refreshed.pack.version, "1.0.0");
    assert!(run(root.path(), &["validate"]).status.success());
}

#[test]
fn explain_traces_resolved_values_and_generated_paths() {
    let root = governed_project();

    let framework = run(
        root.path(),
        &["--format", "json", "explain", "resolved.framework"],
    );
    assert!(framework.status.success());
    let framework: serde_json::Value = serde_json::from_slice(&framework.stdout).unwrap();
    assert_eq!(framework["kind"], "resolvedValue");
    assert_eq!(framework["value"], "axum");
    let sources: Vec<_> = framework["provenance"]
        .as_array()
        .unwrap()
        .iter()
        .map(|step| step["source"].as_str().unwrap())
        .collect();
    assert_eq!(sources, ["profile", "pack", "lock", "policy"]);

    let seed = run(
        root.path(),
        &["--format", "json", "explain", "src/app/mod.rs"],
    );
    assert!(seed.status.success());
    let seed: serde_json::Value = serde_json::from_slice(&seed.stdout).unwrap();
    assert_eq!(seed["kind"], "generatedPath");
    assert_eq!(seed["ownership"], "userSeed");
    assert!(seed["provenance"].as_array().unwrap().iter().any(|step| {
        step["source"] == "asset" && step["reference"] == "src/app/mod.rs"
    }));

    let missing = run(root.path(), &["--format", "json", "explain", "framework"]);
    assert!(!missing.status.success());
    let error: serde_json::Value = serde_json::from_slice(&missing.stderr).unwrap();
    assert_eq!(error["id"], "EXPLAIN.QUERY.NOT_FOUND");
}
