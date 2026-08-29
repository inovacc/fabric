use std::fmt;

use serde::Serialize;

use crate::plan::{GenerationPlan, Ownership};
use crate::provenance::{ProvenanceSource, ProvenanceStep};
use crate::resolve::ResolvedProject;

const RESOLVED_QUERIES: &[&str] = &[
    "resolved.rustEdition",
    "resolved.framework",
    "resolved.asyncRuntime",
    "resolved.middleware",
    "resolved.database",
    "resolved.bindAddress",
    "resolved.telemetryExporter",
];

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ExplanationKind {
    ResolvedValue,
    GeneratedPath,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Explanation {
    pub query: String,
    pub kind: ExplanationKind,
    pub value: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ownership: Option<Ownership>,
    pub provenance: Vec<ProvenanceStep>,
}

#[derive(Clone, Debug)]
pub struct ExplainError {
    id: &'static str,
    message: String,
}

impl ExplainError {
    pub fn id(&self) -> &'static str {
        self.id
    }
}

impl fmt::Display for ExplainError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for ExplainError {}

pub struct Explainer;

impl Explainer {
    pub fn explain(
        query: &str,
        resolved: &ResolvedProject,
        plan: &GenerationPlan,
    ) -> Result<Explanation, ExplainError> {
        if let Some((value, provenance)) = resolved_value(query, resolved) {
            return Ok(Explanation {
                query: query.to_owned(),
                kind: ExplanationKind::ResolvedValue,
                value,
                ownership: None,
                provenance,
            });
        }
        if let Some(entry) = plan.manifest.find(query) {
            let mut provenance = Vec::new();
            if entry.ownership == Ownership::UserSeed {
                provenance.push(step(ProvenanceSource::User, "extension.appModule"));
            }
            provenance.extend([
                step(ProvenanceSource::Pack, "rust-http-sqlite@1.0.0"),
                step(ProvenanceSource::Lock, "fabric.lock"),
                step(ProvenanceSource::Policy, "generation.ownership=strict"),
                step(ProvenanceSource::Asset, query),
            ]);
            return Ok(Explanation {
                query: query.to_owned(),
                kind: ExplanationKind::GeneratedPath,
                value: entry.digest.clone(),
                ownership: Some(entry.ownership),
                provenance,
            });
        }

        let mut candidates = RESOLVED_QUERIES.to_vec();
        candidates.extend(plan.manifest.entries.iter().map(|entry| entry.path.as_str()));
        candidates.sort_unstable();
        Err(ExplainError {
            id: "EXPLAIN.QUERY.NOT_FOUND",
            message: format!(
                "query {query:?} is not exact; valid queries include {}",
                candidates.into_iter().take(8).collect::<Vec<_>>().join(", ")
            ),
        })
    }
}

fn resolved_value(
    query: &str,
    resolved: &ResolvedProject,
) -> Option<(String, Vec<ProvenanceStep>)> {
    let profile = |field: &str, dependency: Option<&str>| {
        let mut steps = vec![
            step(ProvenanceSource::Profile, format!("profile.{field}")),
            step(ProvenanceSource::Pack, "rust-http-sqlite@1.0.0"),
        ];
        if let Some(dependency) = dependency {
            steps.push(step(
                ProvenanceSource::Lock,
                format!("dependencies.{dependency}"),
            ));
        }
        steps.push(step(
            ProvenanceSource::Policy,
            "POLICY.RUST_HTTP.EMBEDDED_PROFILE",
        ));
        steps
    };
    match query {
        "resolved.rustEdition" => Some((
            resolved.rust_edition.value.clone(),
            vec![
                step(ProvenanceSource::User, "target.rustEdition"),
                step(ProvenanceSource::Profile, "profile.rustEdition"),
                step(ProvenanceSource::Lock, "runtime.edition"),
                step(ProvenanceSource::Policy, "POLICY.RUST_HTTP.RUST_EDITION"),
            ],
        )),
        "resolved.framework" => Some((
            resolved.framework.value.clone(),
            profile("framework", Some("axum")),
        )),
        "resolved.asyncRuntime" => Some((
            resolved.async_runtime.value.clone(),
            profile("asyncRuntime", Some("tokio")),
        )),
        "resolved.middleware" => Some((
            resolved.middleware.value.clone(),
            profile("middleware", Some("tower")),
        )),
        "resolved.database" => {
            let mut provenance = vec![step(ProvenanceSource::User, "persistence.driver")];
            provenance.extend(profile("database", Some("sqlx")));
            Some((resolved.database.value.clone(), provenance))
        }
        "resolved.bindAddress" => Some((
            resolved.bind_address.value.clone(),
            vec![
                step(ProvenanceSource::User, "interface.bind"),
                step(ProvenanceSource::Profile, "profile.bindAddress"),
                step(ProvenanceSource::Pack, "rust-http-sqlite@1.0.0"),
                step(ProvenanceSource::Policy, "POLICY.RUST_HTTP.LOOPBACK_DEFAULT"),
            ],
        )),
        "resolved.telemetryExporter" => Some((
            resolved.telemetry_exporter.value.clone(),
            vec![
                step(ProvenanceSource::User, "observability.telemetry"),
                step(ProvenanceSource::Profile, "profile.telemetryExporter"),
                step(ProvenanceSource::Pack, "rust-http-sqlite@1.0.0"),
                step(ProvenanceSource::Policy, "POLICY.RUST_HTTP.LOCAL_TELEMETRY"),
            ],
        )),
        _ => None,
    }
}

fn step(source: ProvenanceSource, reference: impl Into<String>) -> ProvenanceStep {
    ProvenanceStep::new(source, reference)
}
