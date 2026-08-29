use fabric::canonical;
use fabric::emit::{Emitter, RecoveryManager, RecoveryOutcome};
use fabric::plan::{Planner, PlanningInput, RootSnapshot, VirtualFile};

#[test]
fn emitter_applies_exactly_the_planned_bytes() {
    let root = tempfile::tempdir().expect("temporary root");
    let input = PlanningInput::new(
        "demo-service",
        "spec-digest",
        "lock-digest",
        vec![
            VirtualFile::managed("Cargo.toml", b"[package]\nname = \"demo\"\n"),
            VirtualFile::user_seed("src/app/mod.rs", b"pub fn routes() {}\n"),
        ],
    );
    let plan = Planner::plan(&input, &RootSnapshot::capture(root.path()).unwrap()).unwrap();

    let receipt = Emitter::apply(&plan, root.path()).expect("emission should succeed");

    assert_eq!(receipt.plan_digest, plan.digest);
    assert_eq!(receipt.applied_operations, 2);
    assert_eq!(
        std::fs::read(root.path().join("Cargo.toml")).unwrap(),
        b"[package]\nname = \"demo\"\n"
    );
    assert_eq!(
        std::fs::read(root.path().join("src/app/mod.rs")).unwrap(),
        b"pub fn routes() {}\n"
    );
}

#[test]
fn emitter_rejects_a_root_changed_after_planning() {
    let root = tempfile::tempdir().expect("temporary root");
    let input = PlanningInput::new(
        "demo-service",
        "spec-digest",
        "lock-digest",
        vec![VirtualFile::managed("Cargo.toml", b"planned")],
    );
    let plan = Planner::plan(&input, &RootSnapshot::capture(root.path()).unwrap()).unwrap();
    std::fs::write(root.path().join("unmanaged.txt"), b"appeared after plan").unwrap();

    let error = Emitter::apply(&plan, root.path()).expect_err("changed root should fail");

    assert_eq!(error.id(), "EMIT.ROOT_CHANGED");
    assert!(!root.path().join("Cargo.toml").exists());
    assert_eq!(
        std::fs::read(root.path().join("unmanaged.txt")).unwrap(),
        b"appeared after plan"
    );
}

#[test]
fn emitter_blocks_when_an_interrupted_transaction_exists() {
    let root = tempfile::tempdir().expect("temporary root");
    let root_name = root.path().file_name().unwrap().to_string_lossy();
    let stale = root
        .path()
        .parent()
        .unwrap()
        .join(format!(".{root_name}.fabric-stale.txn"));
    std::fs::create_dir(&stale).unwrap();
    std::fs::write(stale.join("journal.json"), b"{}\n").unwrap();
    let input = PlanningInput::new(
        "demo-service",
        "spec-digest",
        "lock-digest",
        vec![VirtualFile::managed("Cargo.toml", b"planned")],
    );
    let plan = Planner::plan(&input, &RootSnapshot::capture(root.path()).unwrap()).unwrap();

    let error = Emitter::apply(&plan, root.path()).expect_err("stale transaction should block");

    assert_eq!(error.id(), "EMIT.RECOVERY_REQUIRED");
    assert!(!root.path().join("Cargo.toml").exists());
    std::fs::remove_dir_all(stale).unwrap();
}

#[test]
fn interrupted_replace_states_roll_back_idempotently() {
    for (phase, action_index, placement) in [
        ("prepared", None, "old-target"),
        ("backingUp", Some(0), "backup-only"),
        ("committing", Some(0), "backup-and-new"),
        ("applied", Some(0), "backup-and-new"),
        ("recovering", None, "backup-and-new"),
    ] {
        let root = tempfile::tempdir().unwrap();
        let transaction = transaction_dir(root.path(), phase);
        std::fs::create_dir_all(transaction.join("backup")).unwrap();
        match placement {
            "old-target" => std::fs::write(root.path().join("managed.txt"), b"old").unwrap(),
            "backup-only" => {
                std::fs::write(transaction.join("backup/managed.txt"), b"old").unwrap()
            }
            "backup-and-new" => {
                std::fs::write(transaction.join("backup/managed.txt"), b"old").unwrap();
                std::fs::write(root.path().join("managed.txt"), b"new").unwrap();
            }
            _ => unreachable!(),
        }
        write_replace_journal(&transaction, phase, action_index);

        let outcome = RecoveryManager::recover(root.path()).unwrap();

        assert_eq!(outcome, RecoveryOutcome::Clean, "{phase}");
        assert_eq!(std::fs::read(root.path().join("managed.txt")).unwrap(), b"old");
        assert!(!transaction.exists());
        assert_eq!(
            RecoveryManager::recover(root.path()).unwrap(),
            RecoveryOutcome::Clean
        );
    }
}

#[test]
fn complete_transaction_is_accepted_only_when_new_digests_match() {
    let root = tempfile::tempdir().unwrap();
    let transaction = transaction_dir(root.path(), "complete");
    std::fs::create_dir_all(transaction.join("backup")).unwrap();
    std::fs::write(transaction.join("backup/managed.txt"), b"old").unwrap();
    std::fs::write(root.path().join("managed.txt"), b"new").unwrap();
    write_replace_journal(&transaction, "complete", None);

    assert_eq!(
        RecoveryManager::recover(root.path()).unwrap(),
        RecoveryOutcome::Clean
    );
    assert_eq!(std::fs::read(root.path().join("managed.txt")).unwrap(), b"new");
    assert!(!transaction.exists());
}

#[test]
fn ambiguous_recovery_state_remains_blocked() {
    let root = tempfile::tempdir().unwrap();
    let transaction = transaction_dir(root.path(), "ambiguous");
    std::fs::create_dir_all(&transaction).unwrap();
    std::fs::write(root.path().join("managed.txt"), b"new").unwrap();
    write_replace_journal(&transaction, "applied", Some(0));

    let error = RecoveryManager::recover(root.path()).unwrap_err();

    assert_eq!(error.id(), "EMIT.RECOVERY_AMBIGUOUS");
    assert!(transaction.exists());
    assert_eq!(std::fs::read(root.path().join("managed.txt")).unwrap(), b"new");
}

fn transaction_dir(root: &std::path::Path, suffix: &str) -> std::path::PathBuf {
    let name = root.file_name().unwrap().to_string_lossy();
    root.parent()
        .unwrap()
        .join(format!(".{name}.fabric-{suffix}.txn"))
}

fn write_replace_journal(
    transaction: &std::path::Path,
    phase: &str,
    action_index: Option<usize>,
) {
    std::fs::create_dir_all(transaction).unwrap();
    let mut state = serde_json::json!({"phase": phase});
    if let Some(index) = action_index {
        state["action_index"] = serde_json::json!(index);
    }
    let journal = serde_json::json!({
        "schemaVersion": 1,
        "planDigest": "test-plan",
        "state": state,
        "actions": [{
            "kind": "replace",
            "path": "managed.txt",
            "oldDigest": canonical::sha256_hex(b"old"),
            "newDigest": canonical::sha256_hex(b"new")
        }]
    });
    std::fs::write(
        transaction.join("journal.json"),
        serde_json::to_vec_pretty(&journal).unwrap(),
    )
    .unwrap();
}
