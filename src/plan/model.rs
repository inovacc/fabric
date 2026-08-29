use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::canonical;
use crate::lockfile::ProjectLock;
use crate::manifest::Manifest;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Ownership {
    Managed,
    UserSeed,
    Metadata,
    RuntimeState,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VirtualFile {
    pub path: String,
    pub bytes: Vec<u8>,
    pub ownership: Ownership,
}

impl VirtualFile {
    pub fn managed(path: impl Into<String>, bytes: impl AsRef<[u8]>) -> Self {
        Self::new(path, bytes, Ownership::Managed)
    }

    pub fn user_seed(path: impl Into<String>, bytes: impl AsRef<[u8]>) -> Self {
        Self::new(path, bytes, Ownership::UserSeed)
    }

    pub fn metadata(path: impl Into<String>, bytes: impl AsRef<[u8]>) -> Self {
        Self::new(path, bytes, Ownership::Metadata)
    }

    pub fn new(
        path: impl Into<String>,
        bytes: impl AsRef<[u8]>,
        ownership: Ownership,
    ) -> Self {
        Self {
            path: path.into(),
            bytes: bytes.as_ref().to_vec(),
            ownership,
        }
    }
}

#[derive(Clone, Debug)]
pub struct PlanningInput {
    pub project_id: String,
    pub spec_digest: String,
    pub lock_digest: String,
    pub files: Vec<VirtualFile>,
    pub previous_manifest: Option<Manifest>,
    pub lock_refresh: Option<LockRefreshPreview>,
}

impl PlanningInput {
    pub fn new(
        project_id: impl Into<String>,
        spec_digest: impl Into<String>,
        lock_digest: impl Into<String>,
        files: Vec<VirtualFile>,
    ) -> Self {
        Self {
            project_id: project_id.into(),
            spec_digest: spec_digest.into(),
            lock_digest: lock_digest.into(),
            files,
            previous_manifest: None,
            lock_refresh: None,
        }
    }

    pub fn with_previous_manifest(mut self, manifest: Manifest) -> Self {
        self.previous_manifest = Some(manifest);
        self
    }

    pub fn with_lock_refresh(mut self, refresh: Option<LockRefreshPreview>) -> Self {
        self.lock_refresh = refresh;
        self
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LockRefreshPreview {
    pub changed: bool,
    pub current_digest: String,
    pub proposed_digest: String,
    pub current_file_digest: String,
    pub proposed_lock: ProjectLock,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ActionKind {
    Create,
    Replace,
    Delete,
    Preserve,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlannedAction {
    pub kind: ActionKind,
    pub path: String,
    pub ownership: Ownership,
    pub digest: Option<String>,
    #[serde(skip)]
    pub bytes: Option<Vec<u8>>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GenerationPlan {
    pub project_id: String,
    pub spec_digest: String,
    pub lock_digest: String,
    pub actions: Vec<PlannedAction>,
    pub manifest: Manifest,
    pub snapshot_digest: String,
    pub digest: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lock_refresh: Option<LockRefreshPreview>,
}

#[derive(Clone, Debug)]
pub struct RootSnapshot {
    pub root: PathBuf,
    pub files: BTreeMap<String, SnapshotFile>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotFile {
    pub digest: String,
}

impl RootSnapshot {
    pub fn capture(root: &Path) -> io::Result<Self> {
        let mut files = BTreeMap::new();
        capture_directory(root, root, &mut files)?;
        Ok(Self {
            root: root.to_path_buf(),
            files,
        })
    }

    pub fn digest(&self) -> String {
        canonical::digest(&self.files).expect("root snapshot serialization is infallible")
    }
}

fn capture_directory(
    root: &Path,
    directory: &Path,
    files: &mut BTreeMap<String, SnapshotFile>,
) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            let relative = entry.path().strip_prefix(root).expect("entry is below root").to_path_buf();
            if is_mutable_directory(&relative) {
                continue;
            }
            capture_directory(root, &entry.path(), files)?;
        } else if file_type.is_file() {
            let entry_path = entry.path();
            let relative = entry_path.strip_prefix(root).expect("entry is below root");
            let path = relative.to_string_lossy().replace('\\', "/");
            let bytes = fs::read(&entry_path)?;
            files.insert(
                path,
                SnapshotFile {
                    digest: canonical::sha256_hex(&bytes),
                },
            );
        }
    }
    Ok(())
}

fn is_mutable_directory(relative: &Path) -> bool {
    relative == Path::new("target")
        || relative == Path::new(".fabric/state")
        || relative == Path::new(".git")
}
