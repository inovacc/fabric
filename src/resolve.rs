use std::fmt;

use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};

use crate::lockfile::ProjectLock;
use crate::pack::{DependencySelection, Pack};
use crate::policy::PolicyReport;
use crate::provenance::{ProvenanceSource, ProvenanceStep, ResolvedValue};
use crate::spec::ProjectSpec;

#[derive(Debug)]
pub struct Resolver;

impl Resolver {
    pub fn resolve(
        spec: &ProjectSpec,
        lock: &ProjectLock,
        pack: &impl Pack,
        policy: &PolicyReport,
    ) -> Result<ResolvedProject, ResolutionError> {
        if let Some(violation) = policy.violations.first() {
            return Err(ResolutionError::new(
                violation.id,
                violation.path,
                violation.message,
            ));
        }
        if spec.pack.id != pack.id() {
            return Err(ResolutionError::new(
                "POLICY.PACK.UNSUPPORTED",
                "pack.id",
                "requested pack is not embedded in this Fabric binary",
            ));
        }
        let requirement = VersionReq::parse(&spec.pack.version).map_err(|error| {
            ResolutionError::new(
                "SPEC.VALUE.INVALID_PACK_VERSION",
                "pack.version",
                error.to_string(),
            )
        })?;
        let pack_version = Version::parse(pack.version()).expect("embedded pack version is valid");
        if !requirement.matches(&pack_version) {
            return Err(ResolutionError::new(
                "POLICY.PACK.VERSION_UNSUPPORTED",
                "pack.version",
                "embedded pack does not satisfy the requested version",
            ));
        }
        if lock.pack.id != pack.id() || lock.pack.version != pack.version() {
            return Err(ResolutionError::new(
                "LOCK.PACK.INCOMPATIBLE",
                "pack.version",
                "locked pack does not match the embedded pack",
            ));
        }
        if lock.dependencies != pack.dependencies() {
            return Err(ResolutionError::new(
                "LOCK.DEPENDENCIES.INCOMPATIBLE",
                "dependencies",
                "locked dependencies do not match the embedded pack",
            ));
        }

        let profile = pack.profile();
        Ok(ResolvedProject {
            name: spec.identity.name.clone(),
            module: spec.identity.module.clone(),
            description: spec.identity.description.clone(),
            owners: spec.identity.owners.clone(),
            rust_edition: user_value(
                spec.target.rust_edition.clone(),
                "target.rustEdition",
            ),
            framework: pack_and_lock_value(profile.framework, "profile.framework"),
            async_runtime: pack_and_lock_value(profile.async_runtime, "profile.asyncRuntime"),
            middleware: pack_and_lock_value(profile.middleware, "profile.middleware"),
            database: user_pack_lock_value(profile.database, "persistence.driver"),
            bind_address: user_pack_value(profile.bind_address, "interface.bind"),
            telemetry_exporter: user_pack_value(
                profile.telemetry_exporter,
                "observability.telemetry",
            ),
            dependencies: lock.dependencies.clone(),
        })
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResolvedProject {
    pub name: String,
    pub module: String,
    pub description: String,
    pub owners: Vec<String>,
    pub rust_edition: ResolvedValue<String>,
    pub framework: ResolvedValue<String>,
    pub async_runtime: ResolvedValue<String>,
    pub middleware: ResolvedValue<String>,
    pub database: ResolvedValue<String>,
    pub bind_address: ResolvedValue<String>,
    pub telemetry_exporter: ResolvedValue<String>,
    pub dependencies: Vec<DependencySelection>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResolutionError {
    id: &'static str,
    path: &'static str,
    message: String,
}

impl ResolutionError {
    fn new(id: &'static str, path: &'static str, message: impl Into<String>) -> Self {
        Self {
            id,
            path,
            message: message.into(),
        }
    }

    pub fn id(&self) -> &'static str {
        self.id
    }

    pub fn path(&self) -> &'static str {
        self.path
    }
}

impl fmt::Display for ResolutionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} at {}: {}", self.id, self.path, self.message)
    }
}

impl std::error::Error for ResolutionError {}

fn user_value(value: String, reference: &str) -> ResolvedValue<String> {
    ResolvedValue::new(
        value,
        vec![ProvenanceStep::new(ProvenanceSource::User, reference)],
    )
}

fn pack_and_lock_value(value: &str, reference: &str) -> ResolvedValue<String> {
    ResolvedValue::new(
        value.to_owned(),
        vec![
            ProvenanceStep::new(ProvenanceSource::Pack, reference),
            ProvenanceStep::new(ProvenanceSource::Lock, reference),
        ],
    )
}

fn user_pack_value(value: &str, reference: &str) -> ResolvedValue<String> {
    ResolvedValue::new(
        value.to_owned(),
        vec![
            ProvenanceStep::new(ProvenanceSource::User, reference),
            ProvenanceStep::new(ProvenanceSource::Pack, reference),
        ],
    )
}

fn user_pack_lock_value(value: &str, reference: &str) -> ResolvedValue<String> {
    ResolvedValue::new(
        value.to_owned(),
        vec![
            ProvenanceStep::new(ProvenanceSource::User, reference),
            ProvenanceStep::new(ProvenanceSource::Pack, reference),
            ProvenanceStep::new(ProvenanceSource::Lock, reference),
        ],
    )
}

