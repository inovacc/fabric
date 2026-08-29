use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::canonical;
use crate::plan::{ActionKind, GenerationPlan, PlannedAction};

use super::{EmitError, EmitReceipt};

pub(super) fn apply(plan: &GenerationPlan, root: &Path) -> Result<EmitReceipt, EmitError> {
    apply_inner(plan, root, None)
}

fn apply_inner(
    plan: &GenerationPlan,
    root: &Path,
    fail_after: Option<usize>,
) -> Result<EmitReceipt, EmitError> {
    let transaction_root = transaction_root(root, &plan.digest)?;
    if transaction_root.exists() {
        return Err(EmitError::new(
            "EMIT.RECOVERY_REQUIRED",
            ".",
            "transaction workspace already exists",
        ));
    }
    let staged_root = transaction_root.join("staged");
    let backup_root = transaction_root.join("backup");
    fs::create_dir_all(&staged_root)
        .map_err(|error| emit_io("EMIT.STAGE_CREATE_FAILED", error))?;
    fs::create_dir_all(&backup_root)
        .map_err(|error| emit_io("EMIT.STAGE_CREATE_FAILED", error))?;

    if let Err(error) = stage(plan, &staged_root) {
        cleanup_transaction(&transaction_root);
        return Err(error);
    }
    let mut journal = build_journal(plan, root)?;
    write_journal(&transaction_root, &journal)?;

    let mut applied_operations = 0;
    let mut created_directories = Vec::new();
    for (index, action) in plan
        .actions
        .iter()
        .filter(|action| action.kind != ActionKind::Preserve)
        .enumerate()
    {
        if let Err(error) = apply_action(
            action,
            index,
            root,
            &staged_root,
            &backup_root,
            &transaction_root,
            &mut journal,
            &mut created_directories,
        ) {
            return recover_after_failure(root, &transaction_root, error);
        }
        applied_operations += 1;
        if fail_after.is_some_and(|limit| applied_operations == limit) {
            return recover_after_failure(
                root,
                &transaction_root,
                EmitError::new(
                    "EMIT.INJECTED_FAILURE",
                    &action.path,
                    "test fault after a visible operation",
                ),
            );
        }
    }

    journal.state = JournalState::Complete;
    write_journal(&transaction_root, &journal)?;
    cleanup_transaction(&transaction_root);
    Ok(EmitReceipt {
        plan_digest: plan.digest.clone(),
        applied_operations,
    })
}

fn recover_after_failure<T>(
    root: &Path,
    transaction_root: &Path,
    original: EmitError,
) -> Result<T, EmitError> {
    match super::recovery::recover_transaction(root, transaction_root) {
        Ok(()) => Err(original),
        Err(recovery) => Err(EmitError::new(
            "EMIT.ROLLBACK_FAILED",
            ".",
            format!("original error: {original}; recovery error: {recovery}"),
        )),
    }
}

#[cfg(test)]
fn apply_with_fault(
    plan: &GenerationPlan,
    root: &Path,
    fail_after: usize,
) -> Result<EmitReceipt, EmitError> {
    apply_inner(plan, root, Some(fail_after))
}

fn build_journal(plan: &GenerationPlan, root: &Path) -> Result<TransactionJournal, EmitError> {
    let mut actions = Vec::new();
    for action in plan
        .actions
        .iter()
        .filter(|action| action.kind != ActionKind::Preserve)
    {
        let old_digest = match action.kind {
            ActionKind::Replace | ActionKind::Delete => Some(canonical::sha256_hex(
                &fs::read(root.join(&action.path))
                    .map_err(|error| emit_io("EMIT.JOURNAL_SOURCE_READ_FAILED", error))?,
            )),
            ActionKind::Create | ActionKind::Preserve => None,
        };
        actions.push(JournalAction {
            kind: action.kind,
            path: action.path.clone(),
            old_digest,
            new_digest: action.digest.clone(),
        });
    }
    Ok(TransactionJournal {
        schema_version: 1,
        plan_digest: plan.digest.clone(),
        state: JournalState::Prepared,
        actions,
    })
}

fn stage(plan: &GenerationPlan, staged_root: &Path) -> Result<(), EmitError> {
    for action in &plan.actions {
        if !matches!(action.kind, ActionKind::Create | ActionKind::Replace) {
            continue;
        }
        let bytes = action.bytes.as_ref().ok_or_else(|| {
            EmitError::new(
                "EMIT.PLAN_CONTENT_MISSING",
                &action.path,
                "create or replace action has no content",
            )
        })?;
        let expected = action.digest.as_deref().ok_or_else(|| {
            EmitError::new(
                "EMIT.PLAN_DIGEST_MISSING",
                &action.path,
                "create or replace action has no digest",
            )
        })?;
        if canonical::sha256_hex(bytes) != expected {
            return Err(EmitError::new(
                "EMIT.PLAN_DIGEST_MISMATCH",
                &action.path,
                "planned content does not match its digest",
            ));
        }
        let staged = staged_root.join(&action.path);
        if let Some(parent) = staged.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| emit_io("EMIT.STAGE_CREATE_FAILED", error))?;
        }
        fs::write(&staged, bytes).map_err(|error| emit_io("EMIT.STAGE_WRITE_FAILED", error))?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn apply_action(
    action: &PlannedAction,
    index: usize,
    root: &Path,
    staged_root: &Path,
    backup_root: &Path,
    transaction_root: &Path,
    journal: &mut TransactionJournal,
    created_directories: &mut Vec<PathBuf>,
) -> Result<(), EmitError> {
    let target = root.join(&action.path);
    let backup = backup_root.join(&action.path);
    match action.kind {
        ActionKind::Create => {
            journal.state = JournalState::Committing {
                action_index: index,
            };
            write_journal(transaction_root, journal)?;
            create_parent_directories(root, &target, created_directories)?;
            fs::rename(staged_root.join(&action.path), &target)
                .map_err(|error| emit_io("EMIT.COMMIT_CREATE_FAILED", error))?;
        }
        ActionKind::Replace => {
            journal.state = JournalState::BackingUp {
                action_index: index,
            };
            write_journal(transaction_root, journal)?;
            create_backup_parent(&backup)?;
            fs::rename(&target, &backup)
                .map_err(|error| emit_io("EMIT.BACKUP_FAILED", error))?;
            journal.state = JournalState::Committing {
                action_index: index,
            };
            write_journal(transaction_root, journal)?;
            fs::rename(staged_root.join(&action.path), &target)
                .map_err(|error| emit_io("EMIT.COMMIT_REPLACE_FAILED", error))?;
        }
        ActionKind::Delete => {
            journal.state = JournalState::BackingUp {
                action_index: index,
            };
            write_journal(transaction_root, journal)?;
            create_backup_parent(&backup)?;
            fs::rename(&target, &backup)
                .map_err(|error| emit_io("EMIT.COMMIT_DELETE_FAILED", error))?;
        }
        ActionKind::Preserve => return Ok(()),
    }
    journal.state = JournalState::Applied {
        action_index: index,
    };
    write_journal(transaction_root, journal)
}

fn create_backup_parent(backup: &Path) -> Result<(), EmitError> {
    if let Some(parent) = backup.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| emit_io("EMIT.BACKUP_CREATE_FAILED", error))?;
    }
    Ok(())
}

fn create_parent_directories(
    root: &Path,
    target: &Path,
    created: &mut Vec<PathBuf>,
) -> Result<(), EmitError> {
    let Some(parent) = target.parent() else {
        return Ok(());
    };
    let mut missing = Vec::new();
    let mut cursor = parent;
    while cursor != root && !cursor.exists() {
        missing.push(cursor.to_path_buf());
        cursor = cursor.parent().ok_or_else(|| {
            EmitError::new(
                "EMIT.PATH_ESCAPE",
                ".",
                "target parent escaped the project root",
            )
        })?;
    }
    for directory in missing.iter().rev() {
        fs::create_dir(directory)
            .map_err(|error| emit_io("EMIT.DIRECTORY_CREATE_FAILED", error))?;
        created.push(directory.clone());
    }
    Ok(())
}

pub(super) fn write_journal(
    transaction_root: &Path,
    journal: &TransactionJournal,
) -> Result<(), EmitError> {
    let mut bytes = serde_json::to_vec_pretty(journal).map_err(|error| {
        EmitError::new("EMIT.JOURNAL_SERIALIZE_FAILED", ".", error.to_string())
    })?;
    bytes.push(b'\n');
    fs::write(transaction_root.join("journal.json"), bytes)
        .map_err(|error| emit_io("EMIT.JOURNAL_WRITE_FAILED", error))
}

pub(super) fn cleanup_transaction(path: &Path) {
    if path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with('.') && name.ends_with(".txn"))
    {
        let _ = fs::remove_dir_all(path);
    }
}

fn transaction_root(root: &Path, plan_digest: &str) -> Result<PathBuf, EmitError> {
    let parent = root.parent().ok_or_else(|| {
        EmitError::new(
            "EMIT.NO_TRANSACTION_PARENT",
            ".",
            "project root has no sibling staging location",
        )
    })?;
    let name = root
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| EmitError::new("EMIT.INVALID_ROOT_NAME", ".", "invalid root name"))?;
    Ok(parent.join(format!(
        ".{name}.fabric-{}-{}.txn",
        &plan_digest[..12],
        std::process::id()
    )))
}

fn emit_io(id: &'static str, error: io::Error) -> EmitError {
    EmitError::new(id, ".", error.to_string())
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct TransactionJournal {
    pub(super) schema_version: u32,
    pub(super) plan_digest: String,
    pub(super) state: JournalState,
    pub(super) actions: Vec<JournalAction>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "phase", rename_all = "camelCase")]
pub(super) enum JournalState {
    Prepared,
    BackingUp { action_index: usize },
    Committing { action_index: usize },
    Applied { action_index: usize },
    Complete,
    Recovering,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct JournalAction {
    pub(super) kind: ActionKind,
    pub(super) path: String,
    pub(super) old_digest: Option<String>,
    pub(super) new_digest: Option<String>,
}

#[cfg(test)]
mod tests {
    use crate::plan::{Planner, PlanningInput, RootSnapshot, VirtualFile};

    #[test]
    fn injected_visible_failure_rolls_back_files_and_directories() {
        let root = tempfile::tempdir().expect("temporary root");
        let input = PlanningInput::new(
            "demo-service",
            "spec-digest",
            "lock-digest",
            vec![
                VirtualFile::managed("first.txt", b"first"),
                VirtualFile::managed("nested/second.txt", b"second"),
            ],
        );
        let plan = Planner::plan(&input, &RootSnapshot::capture(root.path()).unwrap()).unwrap();

        let error = super::apply_with_fault(&plan, root.path(), 1)
            .expect_err("injected failure should abort");

        assert_eq!(error.id(), "EMIT.INJECTED_FAILURE");
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);
    }
}
