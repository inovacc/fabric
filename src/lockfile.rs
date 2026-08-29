use serde::{Deserialize, Serialize};

use crate::canonical;
use crate::pack::{DependencySelection, Pack};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectLock {
    pub schema_version: u32,
    pub spec_version: String,
    pub pack: LockedPack,
    pub dependencies: Vec<DependencySelection>,
    pub runtime: LockedRuntime,
}

impl ProjectLock {
    pub fn from_pack(pack: &impl Pack) -> Self {
        Self {
            schema_version: 1,
            spec_version: "fabric.inovacc.dev/v1alpha1".to_owned(),
            pack: LockedPack {
                id: pack.id().to_owned(),
                version: pack.version().to_owned(),
            },
            dependencies: pack.dependencies().to_vec(),
            runtime: LockedRuntime {
                language: "rust".to_owned(),
                edition: pack.profile().rust_edition.to_owned(),
            },
        }
    }

    pub fn digest(&self) -> String {
        canonical::digest(self).expect("ProjectLock serialization is infallible")
    }

    pub fn from_json(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        serde_json::from_slice(bytes)
    }

    pub fn to_pretty_json(&self) -> Result<Vec<u8>, serde_json::Error> {
        let mut bytes = serde_json::to_vec_pretty(self)?;
        bytes.push(b'\n');
        Ok(bytes)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LockedPack {
    pub id: String,
    pub version: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LockedRuntime {
    pub language: String,
    pub edition: String,
}

