use fabric::plan::{ActionKind, Ownership, Planner, PlanningInput, RootSnapshot, VirtualFile};
use std::process::Command;

#[test]
fn planner_returns_stable_ordered_creates_without_writing() {
    let root = tempfile::tempdir().expect("temporary root");
    let input = PlanningInput::new(
        "demo-service",
        "spec-digest",
        "lock-digest",
        vec![
            VirtualFile::user_seed("src/app/mod.rs", b"pub fn routes() {}\n"),
            VirtualFile::managed("Cargo.toml", b"[package]\nname = \"demo-service\"\n"),
        ],
    );
    let before = std::fs::read_dir(root.path()).unwrap().count();

    let first = Planner::plan(&input, &RootSnapshot::capture(root.path()).unwrap())
        .expect("plan should succeed");
    let second = Planner::plan(&input, &RootSnapshot::capture(root.path()).unwrap())
        .expect("same plan should succeed");

    assert_eq!(before, 0);
    assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);
    assert_eq!(first.digest, second.digest);
    assert_eq!(first.actions.len(), 2);
    assert_eq!(first.actions[0].path, "Cargo.toml");
    assert_eq!(first.actions[0].kind, ActionKind::Create);
    assert_eq!(first.actions[0].ownership, Ownership::Managed);
    assert_eq!(first.actions[1].path, "src/app/mod.rs");
    assert_eq!(first.actions[1].ownership, Ownership::UserSeed);
    assert_eq!(first.manifest.entries.len(), 2);
}

#[test]
fn planner_rejects_parent_traversal() {
    let root = tempfile::tempdir().expect("temporary root");
    let input = PlanningInput::new(
        "demo-service",
        "spec-digest",
        "lock-digest",
        vec![VirtualFile::managed("../escape.rs", b"escaped")],
    );

    let error = Planner::plan(&input, &RootSnapshot::capture(root.path()).unwrap())
        .expect_err("traversal should fail");

    assert_eq!(error.id(), "PATH.TRAVERSAL");
    assert_eq!(error.path(), "../escape.rs");
    assert!(!root.path().parent().unwrap().join("escape.rs").exists());
}

#[test]
fn planner_rejects_case_folded_collisions() {
    let root = tempfile::tempdir().expect("temporary root");
    let input = PlanningInput::new(
        "demo-service",
        "spec-digest",
        "lock-digest",
        vec![
            VirtualFile::managed("src/Config.rs", b"one"),
            VirtualFile::managed("src/config.rs", b"two"),
        ],
    );

    let error = Planner::plan(&input, &RootSnapshot::capture(root.path()).unwrap())
        .expect_err("case collision should fail");

    assert_eq!(error.id(), "PATH.CASE_COLLISION");
    assert_eq!(error.path(), "src/config.rs");
}

#[test]
fn planner_rejects_windows_device_names() {
    let root = tempfile::tempdir().expect("temporary root");
    let input = PlanningInput::new(
        "demo-service",
        "spec-digest",
        "lock-digest",
        vec![VirtualFile::managed("src/CON.rs", b"invalid")],
    );

    let error = Planner::plan(&input, &RootSnapshot::capture(root.path()).unwrap())
        .expect_err("device name should fail");

    assert_eq!(error.id(), "PATH.WINDOWS_DEVICE_NAME");
    assert_eq!(error.path(), "src/CON.rs");
}

#[test]
fn plan_command_returns_json_without_writing() {
    let root = tempfile::tempdir().expect("temporary root");
    let binary =
        std::env::var("CARGO_BIN_EXE_fabric").expect("Cargo should provide the fabric binary");
    let init = Command::new(&binary)
        .current_dir(root.path())
        .arg("init")
        .output()
        .expect("fabric should start");
    assert!(init.status.success());
    let before = std::fs::read_dir(root.path()).unwrap().count();

    let output = Command::new(binary)
    .current_dir(root.path())
    .args(["--format", "json", "plan"])
    .output()
    .expect("fabric should start");

    assert!(
        output.status.success(),
        "plan failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(plan["projectId"], "demo-service");
    assert!(plan["actions"].as_array().unwrap().len() >= 11);
    assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), before);
}
