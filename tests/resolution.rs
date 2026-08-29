use fabric::lockfile::ProjectLock;
use fabric::pack::RustHttpPack;
use fabric::policy::PolicyEngine;
use fabric::provenance::ProvenanceSource;
use fabric::resolve::Resolver;
use fabric::spec::{SpecFormat, SpecParser};
use std::process::Command;

fn golden_spec() -> fabric::spec::ProjectSpec {
    SpecParser::parse(
        include_bytes!("fixtures/specs/golden.yaml"),
        SpecFormat::Yaml,
    )
    .expect("golden specification should parse")
}

#[test]
fn embedded_pack_resolves_explicit_defaults_with_provenance() {
    let spec = golden_spec();
    let pack = RustHttpPack::embedded();
    let lock = ProjectLock::from_pack(&pack);
    let policy = PolicyEngine::evaluate(&spec, &pack);

    assert!(policy.is_allowed());
    let resolved = Resolver::resolve(&spec, &lock, &pack, &policy)
        .expect("golden project should resolve");

    assert_eq!(resolved.framework.value, "axum");
    assert_eq!(resolved.database.value, "sqlite");
    assert_eq!(resolved.bind_address.value, "127.0.0.1:8080");
    assert_eq!(resolved.telemetry_exporter.value, "stdout");
    assert_eq!(
        resolved.framework.provenance_sources(),
        vec![ProvenanceSource::Pack, ProvenanceSource::Lock]
    );
    assert_eq!(resolved.dependencies, lock.dependencies);
}

#[test]
fn policy_rejects_disabled_migrations_with_a_stable_rule_id() {
    let spec = SpecParser::parse(
        include_bytes!("fixtures/specs/invalid-policy.yaml"),
        SpecFormat::Yaml,
    )
    .expect("policy-invalid specification should still parse");
    let pack = RustHttpPack::embedded();

    let report = PolicyEngine::evaluate(&spec, &pack);

    assert_eq!(report.violations.len(), 1);
    assert_eq!(
        report.violations[0].id,
        "POLICY.RUST_HTTP.MIGRATIONS_REQUIRED"
    );
    assert_eq!(report.violations[0].path, "persistence.migrations");
}

#[test]
fn incompatible_pack_lock_never_falls_back() {
    let spec = golden_spec();
    let pack = RustHttpPack::embedded();
    let mut lock = ProjectLock::from_pack(&pack);
    lock.pack.version = "2.0.0".to_owned();
    let policy = PolicyEngine::evaluate(&spec, &pack);

    let error = Resolver::resolve(&spec, &lock, &pack, &policy)
        .expect_err("incompatible lock should fail");

    assert_eq!(error.id(), "LOCK.PACK.INCOMPATIBLE");
    assert_eq!(error.path(), "pack.version");
}

#[test]
fn canonical_lock_digest_is_stable() {
    let pack = RustHttpPack::embedded();
    let lock = ProjectLock::from_pack(&pack);

    assert_eq!(lock.digest(), lock.digest());
    assert_eq!(lock.digest().len(), 64);
}

#[test]
fn validate_completes_locked_resolution_without_writing() {
    let root = tempfile::tempdir().expect("temporary project root");
    std::fs::write(
        root.path().join("fabric.yaml"),
        include_bytes!("fixtures/specs/golden.yaml"),
    )
    .expect("write specification");
    let lock = ProjectLock::from_pack(&RustHttpPack::embedded());
    std::fs::write(
        root.path().join("fabric.lock"),
        lock.to_pretty_json().expect("serialize lock"),
    )
    .expect("write lock");

    let output = Command::new(
        std::env::var("CARGO_BIN_EXE_fabric").expect("Cargo should provide the fabric binary"),
    )
    .current_dir(root.path())
    .args(["--format", "json", "validate"])
    .output()
    .expect("fabric should start");

    assert!(
        output.status.success(),
        "validate failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let result: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("validation result should be JSON");
    assert_eq!(result["status"], "validated");
    assert_eq!(result["lockDigest"], lock.digest());
    assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 2);
}
