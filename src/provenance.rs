use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ProvenanceSource {
    User,
    Profile,
    Pack,
    Lock,
    Policy,
    Asset,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProvenanceStep {
    pub source: ProvenanceSource,
    pub reference: String,
}

impl ProvenanceStep {
    pub fn new(source: ProvenanceSource, reference: impl Into<String>) -> Self {
        Self {
            source,
            reference: reference.into(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ResolvedValue<T> {
    pub value: T,
    pub provenance: Vec<ProvenanceStep>,
}

impl<T> ResolvedValue<T> {
    pub fn new(value: T, provenance: Vec<ProvenanceStep>) -> Self {
        Self { value, provenance }
    }

    pub fn provenance_sources(&self) -> Vec<ProvenanceSource> {
        self.provenance.iter().map(|step| step.source).collect()
    }
}
