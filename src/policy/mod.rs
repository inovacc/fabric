mod rules;

use serde::Serialize;

use crate::pack::Pack;
use crate::spec::ProjectSpec;

#[derive(Debug)]
pub struct PolicyEngine;

impl PolicyEngine {
    pub fn evaluate(spec: &ProjectSpec, pack: &impl Pack) -> PolicyReport {
        rules::evaluate(spec, pack)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PolicyReport {
    pub violations: Vec<PolicyViolation>,
}

impl PolicyReport {
    pub fn is_allowed(&self) -> bool {
        self.violations.is_empty()
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PolicyViolation {
    pub id: &'static str,
    pub path: &'static str,
    pub message: &'static str,
}
