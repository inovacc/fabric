use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GenerationReceipt {
    pub schema_version: u32,
    pub project_id: String,
    pub spec_digest: String,
    pub lock_digest: String,
    pub plan_digest: String,
    pub manifest_digest: String,
    pub status: ReceiptStatus,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ReceiptStatus {
    Initialized,
    Generated,
}

