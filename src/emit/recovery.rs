use std::fs;
use std::path::{Component, Path};

use crate::canonical;
use crate::plan::ActionKind;

use super::transaction::{
    JournalAction, JournalState, TransactionJournal, cleanup_transaction, write_journal,
};
use super::EmitError;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecoveryOutcome {
    Clean,
    Required { transactions: usize },
}

#[derive(Debug)]
pub struct RecoveryManager;

impl RecoveryManager {
    pub fn inspect(root: &Path) -> Result<RecoveryOutcome, EmitError> {
        let transactions = transaction_directories(root)?;
        Ok(if transactions.is_empty() {
            RecoveryOutcome::Clean
        } else {
            RecoveryOutcome::Required {
                transactions: transactions.len(),
            }
        })
    }

    pub fn recover(root: &Path) -> Result<RecoveryOutcome, EmitError> {
        for transaction in transaction_directories(root)? {
            recover_transaction(root, &transaction)?;
        }
        Ok(RecoveryOutcome::Clean)
    }
}

pub(super) fn recover_transaction(root: &Path, transaction: &Path) -> Result<(), EmitError> {
    let bytes = fs::read(transaction.join("journal.json")).map_err(|error| {
        EmitError::new("EMIT.RECOVERY_JOURNAL_READ_FAILED", ".", error.to_string())
    })?;
    let mut journal: TransactionJournal = serde_json::from_slice(&bytes).map_err(|error| {
        EmitError::new("EMIT.RECOVERY_JOURNAL_INVALID", ".", error.to_string())
    })?;
    if journal.schema_version != 1 || journal.plan_digest.is_empty() {
        return Err(EmitError::new(
            "EMIT.RECOVERY_JOURNAL_INVALID",
            ".",
            "unsupported or incomplete transaction journal",
        ));
    }
    for action in &journal.actions {
        validate_action_path(root, &action.path)?;
    }

    if journal.state == JournalState::Complete {
        verify_forward(root, &journal.actions)?;
        cleanup_transaction(transaction);
        return Ok(());
    }

    journal.state = JournalState::Recovering;
    write_journal(transaction, &journal)?;
    for action in journal.actions.iter().rev() {
        rollback_action(root, transaction, action)?;
    }
    cleanup_transaction(transaction);
    Ok(())
}

fn verify_forward(root: &Path, actions: &[JournalAction]) -> Result<(), EmitError> {
    for action in actions {
        let target = root.join(&action.path);
        match action.kind {
            ActionKind::Create | ActionKind::Replace => {
                let expected = action.new_digest.as_deref().ok_or_else(ambiguous)?;
                if digest_if_file(&target)?.as_deref() != Some(expected) {
                    return Err(ambiguous());
                }
            }
            ActionKind::Delete => {
                if path_exists(&target)? {
                    return Err(ambiguous());
                }
            }
            ActionKind::Preserve => return Err(ambiguous()),
        }
    }
    Ok(())
}

fn rollback_action(
    root: &Path,
    transaction: &Path,
    action: &JournalAction,
) -> Result<(), EmitError> {
    let target = root.join(&action.path);
    let backup = transaction.join("backup").join(&action.path);
    match action.kind {
        ActionKind::Create => {
            if let Some(actual) = digest_if_file(&target)? {
                if action.new_digest.as_deref() != Some(actual.as_str()) {
                    return Err(ambiguous());
                }
                fs::remove_file(&target).map_err(recovery_io)?;
                remove_empty_parents(root, &target);
            }
        }
        ActionKind::Replace | ActionKind::Delete => {
            let expected_old = action.old_digest.as_deref().ok_or_else(ambiguous)?;
            if path_exists(&backup)? {
                if digest_if_file(&backup)?.as_deref() != Some(expected_old) {
                    return Err(ambiguous());
                }
                if let Some(actual) = digest_if_file(&target)? {
                    if action.new_digest.as_deref() != Some(actual.as_str()) {
                        return Err(ambiguous());
                    }
                    fs::remove_file(&target).map_err(recovery_io)?;
                }
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent).map_err(recovery_io)?;
                }
                fs::rename(&backup, &target).map_err(recovery_io)?;
            } else if digest_if_file(&target)?.as_deref() != Some(expected_old) {
                return Err(ambiguous());
            }
        }
        ActionKind::Preserve => return Err(ambiguous()),
    }
    Ok(())
}

fn validate_action_path(root: &Path, raw: &str) -> Result<(), EmitError> {
    let path = Path::new(raw);
    if raw.contains('\\')
        || raw.contains(':')
        || path.is_absolute()
        || path.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(ambiguous());
    }
    let mut cursor = root.to_path_buf();
    for component in path.components() {
        cursor.push(component.as_os_str());
        match fs::symlink_metadata(&cursor) {
            Ok(metadata) if is_reparse(&metadata) => return Err(ambiguous()),
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => break,
            Err(error) => return Err(recovery_io(error)),
        }
    }
    Ok(())
}

fn transaction_directories(root: &Path) -> Result<Vec<std::path::PathBuf>, EmitError> {
    let parent = root.parent().ok_or_else(|| {
        EmitError::new(
            "EMIT.NO_TRANSACTION_PARENT",
            ".",
            "project root has no sibling staging location",
        )
    })?;
    let root_name = root
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| EmitError::new("EMIT.INVALID_ROOT_NAME", ".", "invalid root name"))?;
    let prefix = format!(".{root_name}.fabric-");
    let mut transactions = Vec::new();
    for entry in fs::read_dir(parent).map_err(recovery_io)? {
        let entry = entry.map_err(recovery_io)?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(&prefix) && name.ends_with(".txn") && entry.path().is_dir() {
            transactions.push(entry.path());
        }
    }
    transactions.sort();
    Ok(transactions)
}

fn digest_if_file(path: &Path) -> Result<Option<String>, EmitError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if is_reparse(&metadata) || !metadata.is_file() => Err(ambiguous()),
        Ok(_) => fs::read(path)
            .map(|bytes| Some(canonical::sha256_hex(&bytes)))
            .map_err(recovery_io),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(recovery_io(error)),
    }
}

fn path_exists(path: &Path) -> Result<bool, EmitError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if is_reparse(&metadata) => Err(ambiguous()),
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(recovery_io(error)),
    }
}

fn remove_empty_parents(root: &Path, target: &Path) {
    let mut cursor = target.parent();
    while let Some(directory) = cursor {
        if directory == root || fs::remove_dir(directory).is_err() {
            break;
        }
        cursor = directory.parent();
    }
}

fn is_reparse(metadata: &fs::Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn ambiguous() -> EmitError {
    EmitError::new(
        "EMIT.RECOVERY_AMBIGUOUS",
        ".",
        "transaction state does not match recorded old/new digests",
    )
}

fn recovery_io(error: std::io::Error) -> EmitError {
    EmitError::new("EMIT.RECOVERY_IO_FAILED", ".", error.to_string())
}
