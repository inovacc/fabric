use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckEvidence {
    pub schema_version: u32,
    pub status: String,
    pub project: String,
    pub started_at_unix_ms: u128,
    pub finished_at_unix_ms: u128,
    pub observations: CheckObservations,
    pub tool_versions: ToolVersions,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckObservations {
    pub build: ProcessObservation,
    pub service_address: String,
    pub liveness: HttpObservation,
    pub readiness: HttpObservation,
    pub create: HttpObservation,
    pub read: HttpObservation,
    pub records_matched: bool,
    pub graceful_shutdown: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessObservation {
    pub exit_code: i32,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpObservation {
    pub status_code: u16,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ToolVersions {
    pub cargo: String,
    pub rustc: String,
}
