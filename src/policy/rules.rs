use crate::pack::Pack;
use crate::spec::ProjectSpec;

use super::{PolicyReport, PolicyViolation};

pub(super) fn evaluate(spec: &ProjectSpec, _pack: &impl Pack) -> PolicyReport {
    let mut violations = Vec::new();
    if !spec.persistence.migrations {
        violations.push(PolicyViolation {
            id: "POLICY.RUST_HTTP.MIGRATIONS_REQUIRED",
            path: "persistence.migrations",
            message: "the Rust HTTP profile requires managed SQLite migrations",
        });
    }
    if !spec.extension.app_module {
        violations.push(PolicyViolation {
            id: "POLICY.RUST_HTTP.APP_EXTENSION_REQUIRED",
            path: "extension.appModule",
            message: "the Rust HTTP profile requires a user-owned application extension",
        });
    }
    PolicyReport { violations }
}

