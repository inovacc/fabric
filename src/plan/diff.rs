use std::collections::BTreeMap;

use crate::canonical;

use super::{
    ActionKind, Ownership, PlanError, PlannedAction, PlanningInput, RootSnapshot, VirtualFile,
};

pub(super) fn build_actions(
    input: &PlanningInput,
    snapshot: &RootSnapshot,
    files: &BTreeMap<String, VirtualFile>,
) -> Result<Vec<PlannedAction>, PlanError> {
    let mut actions = Vec::new();
    for (path, file) in files {
        let digest = canonical::sha256_hex(&file.bytes);
        let previous = input
            .previous_manifest
            .as_ref()
            .and_then(|manifest| manifest.find(path));
        if let Some(previous) = previous
            && previous.ownership != file.ownership
        {
            return Err(PlanError::new(
                "COLLISION.OWNERSHIP_CHANGE",
                path,
                "a previously owned path cannot change ownership class",
            ));
        }
        match snapshot.files.get(path) {
            None => actions.push(PlannedAction {
                kind: ActionKind::Create,
                path: path.clone(),
                ownership: file.ownership,
                digest: Some(digest),
                bytes: Some(file.bytes.clone()),
            }),
            Some(existing) if file.ownership == Ownership::UserSeed => {
                if previous.is_none() {
                    return Err(PlanError::new(
                        "COLLISION.UNMANAGED_PATH",
                        path,
                        "user seed path already exists without Fabric ownership",
                    ));
                }
                actions.push(PlannedAction {
                    kind: ActionKind::Preserve,
                    path: path.clone(),
                    ownership: file.ownership,
                    digest: Some(existing.digest.clone()),
                    bytes: None,
                });
            }
            Some(existing) => {
                if previous.is_none()
                    && file.ownership == Ownership::Metadata
                    && matches!(
                        path.as_str(),
                        ".fabric/manifest.json" | ".fabric/receipt.json"
                    )
                {
                    if existing.digest != digest {
                        actions.push(PlannedAction {
                            kind: ActionKind::Replace,
                            path: path.clone(),
                            ownership: file.ownership,
                            digest: Some(digest),
                            bytes: Some(file.bytes.clone()),
                        });
                    }
                    continue;
                }
                let previous = previous.ok_or_else(|| {
                        PlanError::new(
                            "COLLISION.UNMANAGED_PATH",
                            path,
                            "planned managed path already exists without Fabric ownership",
                        )
                    })?;
                let explicit_lock_refresh = path == "fabric.lock"
                    && file.ownership == Ownership::Metadata
                    && input.lock_refresh.as_ref().is_some_and(|refresh| {
                        refresh.changed && existing.digest == refresh.current_file_digest
                    });
                if existing.digest != previous.digest && !explicit_lock_refresh {
                    return Err(PlanError::new(
                        "DRIFT.MANAGED_FILE",
                        path,
                        "managed file differs from the previous manifest",
                    ));
                }
                if existing.digest != digest {
                    actions.push(PlannedAction {
                        kind: ActionKind::Replace,
                        path: path.clone(),
                        ownership: file.ownership,
                        digest: Some(digest),
                        bytes: Some(file.bytes.clone()),
                    });
                }
            }
        }
    }

    if let Some(previous) = &input.previous_manifest {
        for old in &previous.entries {
            if !matches!(old.ownership, Ownership::Managed | Ownership::Metadata)
                || files.contains_key(&old.path)
            {
                continue;
            }
            if let Some(existing) = snapshot.files.get(&old.path) {
                if existing.digest != old.digest {
                    return Err(PlanError::new(
                        "DRIFT.MANAGED_FILE",
                        &old.path,
                        "obsolete managed file was modified",
                    ));
                }
                actions.push(PlannedAction {
                    kind: ActionKind::Delete,
                    path: old.path.clone(),
                    ownership: old.ownership,
                    digest: None,
                    bytes: None,
                });
            }
        }
    }
    actions.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(actions)
}
