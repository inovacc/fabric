mod recovery;
mod transaction;

use std::fmt;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::plan::{GenerationPlan, RootSnapshot};

#[derive(Debug)]
pub struct Emitter;

impl Emitter {
    pub fn apply(plan: &GenerationPlan, root: &Path) -> Result<EmitReceipt, EmitError> {
        if let RecoveryOutcome::Required { transactions } = RecoveryManager::inspect(root)? {
            return Err(EmitError::new(
                "EMIT.RECOVERY_REQUIRED",
                ".",
                format!("{transactions} interrupted transaction(s) require recovery"),
            ));
        }
        let current = RootSnapshot::capture(root).map_err(|error| {
            EmitError::new(
                "EMIT.SNAPSHOT_FAILED",
                root.display().to_string(),
                error.to_string(),
            )
        })?;
        if current.digest() != plan.snapshot_digest {
            return Err(EmitError::new(
                "EMIT.ROOT_CHANGED",
                ".",
                "destination changed after planning",
            ));
        }
        for action in &plan.actions {
            crate::plan::validate_destination(root, &action.path).map_err(|error| {
                EmitError::new(
                    "EMIT.UNSAFE_DESTINATION",
                    &action.path,
                    error.to_string(),
                )
            })?;
        }
        transaction::apply(plan, root)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EmitReceipt {
    pub plan_digest: String,
    pub applied_operations: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EmitError {
    id: &'static str,
    path: String,
    message: String,
}

impl EmitError {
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

impl fmt::Display for EmitError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} at {}: {}", self.id, self.path, self.message)
    }
}

impl std::error::Error for EmitError {}

pub use recovery::{RecoveryManager, RecoveryOutcome};
