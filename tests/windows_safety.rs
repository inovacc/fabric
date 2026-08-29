use fabric::plan::{Planner, PlanningInput, RootSnapshot, VirtualFile};
use fabric::emit::Emitter;

fn error_for(path: &str) -> String {
    let root = tempfile::tempdir().unwrap();
    Planner::plan(
        &PlanningInput::new(
            "demo",
            "spec",
            "lock",
            vec![VirtualFile::managed(path, b"content")],
        ),
        &RootSnapshot::capture(root.path()).unwrap(),
    )
    .unwrap_err()
    .id()
    .to_owned()
}

#[test]
fn windows_alias_and_escape_matrix_is_rejected() {
    assert_eq!(error_for("CON.txt"), "PATH.WINDOWS_DEVICE_NAME");
    assert_eq!(error_for("aux.config"), "PATH.WINDOWS_DEVICE_NAME");
    assert_eq!(error_for("name."), "PATH.NON_PORTABLE_COMPONENT");
    assert_eq!(error_for("name "), "PATH.NON_PORTABLE_COMPONENT");
    assert_eq!(error_for("dir:stream"), "PATH.ALTERNATE_DATA_STREAM");
    assert_eq!(error_for("../escape"), "PATH.TRAVERSAL");
    assert!(error_for("C:\\escape").starts_with("PATH."));
    assert!(error_for("\\\\server\\share\\escape").starts_with("PATH."));
}

#[test]
fn mixed_separator_normalization_collisions_are_rejected() {
    let root = tempfile::tempdir().unwrap();
    let error = Planner::plan(
        &PlanningInput::new(
            "demo",
            "spec",
            "lock",
            vec![
                VirtualFile::managed("src\\main.rs", b"one"),
                VirtualFile::managed("SRC/main.rs", b"two"),
            ],
        ),
        &RootSnapshot::capture(root.path()).unwrap(),
    )
    .unwrap_err();
    assert_eq!(error.id(), "PATH.CASE_COLLISION");
}

#[cfg(windows)]
#[test]
fn managed_path_cannot_descend_through_a_reparse_point() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    if std::os::windows::fs::symlink_dir(outside.path(), root.path().join("src")).is_err() {
        return;
    }
    let snapshot = RootSnapshot::capture(root.path()).unwrap();

    let error = Planner::plan(
        &PlanningInput::new(
            "demo",
            "spec",
            "lock",
            vec![VirtualFile::managed("src/main.rs", b"content")],
        ),
        &snapshot,
    )
    .unwrap_err();

    assert_eq!(error.id(), "PATH.REPARSE_POINT");
    assert!(!outside.path().join("main.rs").exists());
}

#[cfg(windows)]
#[test]
fn emitter_rechecks_reparse_points_introduced_after_planning() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let plan = Planner::plan(
        &PlanningInput::new(
            "demo",
            "spec",
            "lock",
            vec![VirtualFile::managed("src/main.rs", b"content")],
        ),
        &RootSnapshot::capture(root.path()).unwrap(),
    )
    .unwrap();
    if std::os::windows::fs::symlink_dir(outside.path(), root.path().join("src")).is_err() {
        return;
    }

    let error = Emitter::apply(&plan, root.path()).unwrap_err();

    assert_eq!(error.id(), "EMIT.UNSAFE_DESTINATION");
    assert!(!outside.path().join("main.rs").exists());
}
