mod diff;
mod model;
mod path;

pub use model::{
    ActionKind, GenerationPlan, LockRefreshPreview, Ownership, PlannedAction, PlanningInput, RootSnapshot,
    SnapshotFile, VirtualFile,
};

use std::collections::BTreeMap;
use std::fmt;

use crate::canonical;
use crate::manifest::{Manifest, ManifestEntry};

#[derive(Debug)]
pub struct Planner;

impl Planner {
    pub fn plan(
        input: &PlanningInput,
        snapshot: &RootSnapshot,
    ) -> Result<GenerationPlan, PlanError> {
        let mut normalized = BTreeMap::new();
        let mut collision_keys = BTreeMap::new();
        for file in &input.files {
            let path = path::normalize(&file.path)?;
            path::validate_destination(&snapshot.root, &path)?;
            let collision_key = path.to_lowercase();
            if collision_keys
                .insert(collision_key, path.clone())
                .is_some()
            {
                return Err(PlanError::new(
                    "PATH.CASE_COLLISION",
                    path,
                    "two planned paths collide when compared case-insensitively",
                ));
            }
            if normalized.insert(path.clone(), file.clone()).is_some() {
                return Err(PlanError::new(
                    "PATH.DUPLICATE",
                    path,
                    "planned path is declared more than once",
                ));
            }
        }

        let manifest = build_manifest(input, snapshot, &normalized);
        let actions = diff::build_actions(input, snapshot, &normalized)?;
        let digest = canonical::digest(&PlanDigestInput {
            project_id: &input.project_id,
            spec_digest: &input.spec_digest,
            lock_digest: &input.lock_digest,
            actions: &actions,
            manifest: &manifest,
            snapshot_digest: &snapshot.digest(),
            lock_refresh: &input.lock_refresh,
        })
        .expect("generation plan serialization is infallible");

        Ok(GenerationPlan {
            project_id: input.project_id.clone(),
            spec_digest: input.spec_digest.clone(),
            lock_digest: input.lock_digest.clone(),
            actions,
            manifest,
            snapshot_digest: snapshot.digest(),
            digest,
            lock_refresh: input.lock_refresh.clone(),
        })
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct PlanDigestInput<'a> {
    project_id: &'a str,
    spec_digest: &'a str,
    lock_digest: &'a str,
    actions: &'a [PlannedAction],
    manifest: &'a Manifest,
    snapshot_digest: &'a str,
    lock_refresh: &'a Option<LockRefreshPreview>,
}

fn build_manifest(
    input: &PlanningInput,
    snapshot: &RootSnapshot,
    files: &BTreeMap<String, VirtualFile>,
) -> Manifest {
    let entries = files
        .iter()
        .map(|(path, file)| ManifestEntry {
            path: path.clone(),
            ownership: file.ownership,
            digest: if file.ownership == Ownership::UserSeed {
                snapshot.files.get(path).map_or_else(
                    || canonical::sha256_hex(&file.bytes),
                    |entry| entry.digest.clone(),
                )
            } else {
                canonical::sha256_hex(&file.bytes)
            },
        })
        .collect();
    Manifest {
        schema_version: 1,
        project_id: input.project_id.clone(),
        spec_digest: input.spec_digest.clone(),
        lock_digest: input.lock_digest.clone(),
        entries,
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlanError {
    id: &'static str,
    path: String,
    message: String,
}

impl PlanError {
    pub(crate) fn new(
        id: &'static str,
        path: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            id,
            path: path.into(),
            message: message.into(),
        }
    }

    pub fn id(&self) -> &'static str {
        self.id
    }

    pub fn path(&self) -> &str {
        &self.path
    }
}

impl fmt::Display for PlanError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} at {}: {}", self.id, self.path, self.message)
    }
}

impl std::error::Error for PlanError {}

pub(crate) fn validate_destination(root: &std::path::Path, path: &str) -> Result<(), PlanError> {
    path::validate_destination(root, path)
}
