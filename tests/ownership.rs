use fabric::emit::Emitter;
use fabric::plan::{ActionKind, Planner, PlanningInput, RootSnapshot, VirtualFile};

fn input(files: Vec<VirtualFile>) -> PlanningInput {
    PlanningInput::new("demo", "spec", "lock", files)
}

#[test]
fn snapshot_excludes_build_and_mutable_runtime_state() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("target/debug")).unwrap();
    std::fs::create_dir_all(root.path().join(".fabric/state")).unwrap();
    std::fs::write(root.path().join("target/debug/app.exe"), b"build").unwrap();
    std::fs::write(root.path().join(".fabric/state/last-check.json"), b"state").unwrap();
    std::fs::write(root.path().join("keep.txt"), b"keep").unwrap();

    let snapshot = RootSnapshot::capture(root.path()).unwrap();

    assert_eq!(snapshot.files.keys().collect::<Vec<_>>(), vec!["keep.txt"]);
}

#[test]
fn unmanaged_file_cannot_be_silently_adopted_as_a_user_seed() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("src/app")).unwrap();
    std::fs::write(root.path().join("src/app/mod.rs"), b"user code").unwrap();
    let snapshot = RootSnapshot::capture(root.path()).unwrap();

    let error = Planner::plan(
        &input(vec![VirtualFile::user_seed("src/app/mod.rs", b"seed")]),
        &snapshot,
    )
    .unwrap_err();

    assert_eq!(error.id(), "COLLISION.UNMANAGED_PATH");
}

#[test]
fn owned_user_seed_is_preserved_byte_for_byte() {
    let root = tempfile::tempdir().unwrap();
    let initial = Planner::plan(
        &input(vec![VirtualFile::user_seed("src/app/mod.rs", b"seed")]),
        &RootSnapshot::capture(root.path()).unwrap(),
    )
    .unwrap();
    Emitter::apply(&initial, root.path()).unwrap();
    std::fs::write(root.path().join("src/app/mod.rs"), b"user changed this").unwrap();

    let next = Planner::plan(
        &input(vec![VirtualFile::user_seed("src/app/mod.rs", b"new seed")])
            .with_previous_manifest(initial.manifest),
        &RootSnapshot::capture(root.path()).unwrap(),
    )
    .unwrap();

    assert_eq!(next.actions.len(), 1);
    assert_eq!(next.actions[0].kind, ActionKind::Preserve);
    Emitter::apply(&next, root.path()).unwrap();
    assert_eq!(
        std::fs::read(root.path().join("src/app/mod.rs")).unwrap(),
        b"user changed this"
    );
}

#[test]
fn changed_managed_file_blocks_planning() {
    let root = tempfile::tempdir().unwrap();
    let initial = Planner::plan(
        &input(vec![VirtualFile::managed("src/main.rs", b"generated")]),
        &RootSnapshot::capture(root.path()).unwrap(),
    )
    .unwrap();
    Emitter::apply(&initial, root.path()).unwrap();
    std::fs::write(root.path().join("src/main.rs"), b"manual edit").unwrap();

    let error = Planner::plan(
        &input(vec![VirtualFile::managed("src/main.rs", b"generated")])
            .with_previous_manifest(initial.manifest),
        &RootSnapshot::capture(root.path()).unwrap(),
    )
    .unwrap_err();

    assert_eq!(error.id(), "DRIFT.MANAGED_FILE");
}

#[test]
fn obsolete_managed_file_is_deleted_only_while_unchanged() {
    let root = tempfile::tempdir().unwrap();
    let initial = Planner::plan(
        &input(vec![VirtualFile::managed("obsolete.txt", b"owned")]),
        &RootSnapshot::capture(root.path()).unwrap(),
    )
    .unwrap();
    Emitter::apply(&initial, root.path()).unwrap();

    let deletion = Planner::plan(
        &input(vec![]).with_previous_manifest(initial.manifest.clone()),
        &RootSnapshot::capture(root.path()).unwrap(),
    )
    .unwrap();
    assert_eq!(deletion.actions[0].kind, ActionKind::Delete);

    std::fs::write(root.path().join("obsolete.txt"), b"user edit").unwrap();
    let error = Planner::plan(
        &input(vec![]).with_previous_manifest(initial.manifest),
        &RootSnapshot::capture(root.path()).unwrap(),
    )
    .unwrap_err();
    assert_eq!(error.id(), "DRIFT.MANAGED_FILE");

    std::fs::write(root.path().join("obsolete.txt"), b"owned").unwrap();
    let deletion = Planner::plan(
        &input(vec![]).with_previous_manifest(initial_plan_manifest(root.path())),
        &RootSnapshot::capture(root.path()).unwrap(),
    )
    .unwrap();
    Emitter::apply(&deletion, root.path()).unwrap();
    assert!(!root.path().join("obsolete.txt").exists());
}

fn initial_plan_manifest(root: &std::path::Path) -> fabric::manifest::Manifest {
    let empty = tempfile::tempdir().unwrap();
    let plan = Planner::plan(
        &input(vec![VirtualFile::managed("obsolete.txt", b"owned")]),
        &RootSnapshot::capture(empty.path()).unwrap(),
    )
    .unwrap();
    assert!(root.join("obsolete.txt").is_file());
    plan.manifest
}
