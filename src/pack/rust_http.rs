use std::collections::BTreeMap;

use crate::plan::{Ownership, VirtualFile};
use crate::resolve::ResolvedProject;

use super::{DependencySelection, Pack, PackProfile, RenderError};

#[derive(Debug)]
pub struct RustHttpPack {
    profile: PackProfile,
    dependencies: Vec<DependencySelection>,
}

impl RustHttpPack {
    pub fn embedded() -> Self {
        Self {
            profile: PackProfile {
                framework: "axum",
                async_runtime: "tokio",
                middleware: "tower",
                database: "sqlite",
                bind_address: "127.0.0.1:8080",
                telemetry_exporter: "stdout",
                rust_edition: "2024",
            },
            dependencies: vec![
                dependency("axum", "0.8.9", "HTTP routing and request handling"),
                dependency("opentelemetry", "0.32.0", "OpenTelemetry API"),
                dependency("opentelemetry-stdout", "0.32.0", "local no-network exporter"),
                dependency("opentelemetry_sdk", "0.32.1", "OpenTelemetry SDK"),
                dependency("serde", "1.0.229", "JSON request and response models"),
                dependency("serde_json", "1.0.151", "JSON runtime protocol"),
                dependency("sqlx", "0.9.0", "SQLite persistence and migrations"),
                dependency("tokio", "1.53.1", "asynchronous runtime"),
                dependency("tower", "0.5.3", "HTTP middleware services"),
                dependency("tracing", "0.1.44", "structured application tracing"),
                dependency(
                    "tracing-opentelemetry",
                    "0.33.0",
                    "tracing and OpenTelemetry bridge",
                ),
                dependency(
                    "tracing-subscriber",
                    "0.3.23",
                    "structured local subscriber",
                ),
            ],
        }
    }

    pub fn initial_spec_yaml(&self) -> &'static [u8] {
        br#"apiVersion: fabric.inovacc.dev/v1alpha1
kind: Project
identity:
  name: demo-service
  module: demo_service
  description: Fabric golden HTTP service
  owners:
    - platform-team
target:
  language: rust
  rustEdition: "2024"
shape:
  kind: httpService
interface:
  transport: rest
  bind: loopback
persistence:
  driver: sqlite
  migrations: true
observability:
  telemetry: local
security:
  authentication: none
  secrets: referencesOnly
dataPolicy:
  classification: syntheticNonPii
extension:
  appModule: true
generation:
  ownership: strict
pack:
  id: rust-http-sqlite
  version: "1"
"#
    }

    pub fn render(&self, resolved: &ResolvedProject) -> Result<Vec<VirtualFile>, RenderError> {
        let mut context = BTreeMap::new();
        context.insert("project_name".to_owned(), resolved.name.clone());
        for dependency in &resolved.dependencies {
            let token = format!("{}_version", dependency.name.replace('-', "_"));
            context.insert(token, dependency.version.clone());
        }

        ASSETS
            .iter()
            .map(|asset| {
                let bytes = render_asset(asset.path, asset.source, &context)?;
                Ok(VirtualFile::new(asset.path, bytes, asset.ownership))
            })
            .collect()
    }
}

impl Pack for RustHttpPack {
    fn id(&self) -> &'static str {
        "rust-http-sqlite"
    }

    fn version(&self) -> &'static str {
        "1.0.0"
    }

    fn profile(&self) -> &PackProfile {
        &self.profile
    }

    fn dependencies(&self) -> &[DependencySelection] {
        &self.dependencies
    }
}

fn dependency(name: &str, version: &str, reason: &str) -> DependencySelection {
    DependencySelection {
        name: name.to_owned(),
        version: version.to_owned(),
        reason: reason.to_owned(),
    }
}

struct Asset {
    path: &'static str,
    source: &'static str,
    ownership: Ownership,
}

const ASSETS: &[Asset] = &[
    Asset {
        path: "Cargo.toml",
        source: include_str!("../../assets/rust-http/Cargo.toml.j2"),
        ownership: Ownership::Managed,
    },
    Asset {
        path: "src/main.rs",
        source: include_str!("../../assets/rust-http/src/main.rs.j2"),
        ownership: Ownership::Managed,
    },
    Asset {
        path: "src/app/mod.rs",
        source: include_str!("../../assets/rust-http/src/app/mod.rs.seed"),
        ownership: Ownership::UserSeed,
    },
    Asset {
        path: "src/fabric_generated/mod.rs",
        source: include_str!("../../assets/rust-http/src/fabric_generated/mod.rs.j2"),
        ownership: Ownership::Managed,
    },
    Asset {
        path: "src/fabric_generated/config.rs",
        source: include_str!("../../assets/rust-http/src/fabric_generated/config.rs.j2"),
        ownership: Ownership::Managed,
    },
    Asset {
        path: "src/fabric_generated/database.rs",
        source: include_str!("../../assets/rust-http/src/fabric_generated/database.rs.j2"),
        ownership: Ownership::Managed,
    },
    Asset {
        path: "src/fabric_generated/telemetry.rs",
        source: include_str!("../../assets/rust-http/src/fabric_generated/telemetry.rs.j2"),
        ownership: Ownership::Managed,
    },
    Asset {
        path: "src/fabric_generated/lifecycle.rs",
        source: include_str!("../../assets/rust-http/src/fabric_generated/lifecycle.rs.j2"),
        ownership: Ownership::Managed,
    },
    Asset {
        path: "src/fabric_generated/http.rs",
        source: include_str!("../../assets/rust-http/src/fabric_generated/http.rs.j2"),
        ownership: Ownership::Managed,
    },
    Asset {
        path: "src/fabric_generated/probe.rs",
        source: include_str!("../../assets/rust-http/src/fabric_generated/probe.rs.j2"),
        ownership: Ownership::Managed,
    },
    Asset {
        path: "migrations/0001_fabric_probe.sql",
        source: include_str!("../../assets/rust-http/migrations/0001_fabric_probe.sql"),
        ownership: Ownership::Managed,
    },
];

fn render_asset(
    path: &str,
    source: &str,
    context: &BTreeMap<String, String>,
) -> Result<Vec<u8>, RenderError> {
    let mut rendered = source.to_owned();
    for (key, value) in context {
        rendered = rendered.replace(&format!("{{{{{key}}}}}"), value);
    }
    if let Some(start) = rendered.find("{{") {
        let remainder = &rendered[start + 2..];
        let token = remainder.split("}}").next().unwrap_or(remainder);
        return Err(RenderError {
            asset: path.to_owned(),
            message: format!("unresolved template value {token:?}"),
        });
    }
    Ok(rendered.into_bytes())
}
