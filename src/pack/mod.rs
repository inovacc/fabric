mod rust_http;

use serde::{Deserialize, Serialize};
use std::fmt;

pub use rust_http::RustHttpPack;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RenderError {
    pub asset: String,
    pub message: String,
}

impl fmt::Display for RenderError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "asset {}: {}", self.asset, self.message)
    }
}

impl std::error::Error for RenderError {}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DependencySelection {
    pub name: String,
    pub version: String,
    pub reason: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PackProfile {
    pub framework: &'static str,
    pub async_runtime: &'static str,
    pub middleware: &'static str,
    pub database: &'static str,
    pub bind_address: &'static str,
    pub telemetry_exporter: &'static str,
    pub rust_edition: &'static str,
}

pub trait Pack {
    fn id(&self) -> &'static str;
    fn version(&self) -> &'static str;
    fn profile(&self) -> &PackProfile;
    fn dependencies(&self) -> &[DependencySelection];
}
