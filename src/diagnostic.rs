use std::io::Write;

use clap::error::ErrorKind;
use serde::Serialize;

use crate::cli::OutputFormat;
use crate::emit::EmitError;
use crate::explain::ExplainError;
use crate::plan::PlanError;
use crate::pack::RenderError;
use crate::resolve::ResolutionError;
use crate::spec::SpecError;
use crate::verify::VerifyError;

#[derive(Debug, Serialize)]
pub(crate) struct Diagnostic {
    family: &'static str,
    id: &'static str,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<String>,
}

impl Diagnostic {
    pub(crate) fn from_clap(error: &clap::Error) -> Self {
        let id = match error.kind() {
            ErrorKind::InvalidSubcommand => "SPEC.CLI.UNKNOWN_COMMAND",
            _ => "SPEC.CLI.INVALID_ARGUMENTS",
        };
        Self {
            family: "SPEC",
            id,
            message: error.to_string(),
            path: None,
        }
    }

    pub(crate) fn from_spec(error: &SpecError) -> Self {
        Self {
            family: "SPEC",
            id: error.id(),
            message: error.to_string(),
            path: Some(error.path().to_owned()),
        }
    }

    pub(crate) fn from_resolution(error: &ResolutionError) -> Self {
        let family = error.id().split_once('.').map_or("POLICY", |(family, _)| family);
        Self {
            family,
            id: error.id(),
            message: error.to_string(),
            path: Some(error.path().to_owned()),
        }
    }

    pub(crate) fn from_plan(error: &PlanError) -> Self {
        let family = error.id().split_once('.').map_or("PATH", |(family, _)| family);
        Self {
            family,
            id: error.id(),
            message: error.to_string(),
            path: Some(error.path().to_owned()),
        }
    }

    pub(crate) fn from_emit(error: &EmitError) -> Self {
        Self {
            family: "EMIT",
            id: error.id(),
            message: error.to_string(),
            path: Some(error.path().to_owned()),
        }
    }

    pub(crate) fn from_render(error: &RenderError) -> Self {
        Self {
            family: "PLAN",
            id: "PLAN.RENDER_FAILED",
            message: error.to_string(),
            path: Some(error.asset.clone()),
        }
    }

    pub(crate) fn from_verify(error: &VerifyError) -> Self {
        Self {
            family: "VERIFY",
            id: error.id(),
            message: error.to_string(),
            path: None,
        }
    }

    pub(crate) fn from_explain(error: &ExplainError) -> Self {
        Self {
            family: "EXPLAIN",
            id: error.id(),
            message: error.to_string(),
            path: None,
        }
    }

    pub(crate) fn new(
        family: &'static str,
        id: &'static str,
        message: impl Into<String>,
    ) -> Self {
        Self {
            family,
            id,
            message: message.into(),
            path: None,
        }
    }

    pub(crate) fn write(&self, format: OutputFormat, writer: &mut dyn Write) {
        match format {
            OutputFormat::Human => {
                let _ = writeln!(writer, "{}: {}", self.id, self.message);
            }
            OutputFormat::Json => {
                let _ = serde_json::to_writer(&mut *writer, self);
                let _ = writeln!(writer);
            }
        }
    }
}
