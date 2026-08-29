use std::process::Command;

fn run(root: &std::path::Path, args: &[&str]) -> std::process::Output {
    Command::new(
        std::env::var("CARGO_BIN_EXE_fabric").expect("Cargo should provide the fabric binary"),
    )
    .current_dir(root)
    .args(args)
    .output()
    .expect("fabric should start")
}

#[test]
fn check_builds_starts_probes_and_gracefully_stops_the_generated_service() {
    let root = tempfile::tempdir().expect("temporary root");
    let init = run(root.path(), &["init"]);
    assert!(
        init.status.success(),
        "init failed: {}",
        String::from_utf8_lossy(&init.stderr)
    );
    let generate = run(root.path(), &["generate"]);
    assert!(
        generate.status.success(),
        "generate failed: {}",
        String::from_utf8_lossy(&generate.stderr)
    );

    let check = run(root.path(), &["--format", "json", "check"]);

    assert!(
        check.status.success(),
        "check failed: {}",
        String::from_utf8_lossy(&check.stderr)
    );
    let result: serde_json::Value = serde_json::from_slice(&check.stdout).unwrap();
    assert_eq!(result["status"], "checked");
    assert_eq!(result["observations"]["build"]["exitCode"], 0);
    assert_eq!(result["observations"]["liveness"]["statusCode"], 204);
    assert_eq!(result["observations"]["readiness"]["statusCode"], 204);
    assert_eq!(result["observations"]["create"]["statusCode"], 201);
    assert_eq!(result["observations"]["read"]["statusCode"], 200);
    assert_eq!(result["observations"]["recordsMatched"], true);
    assert_eq!(result["observations"]["gracefulShutdown"], true);
    assert!(result["toolVersions"]["cargo"].as_str().is_some());
    assert!(result["toolVersions"]["rustc"].as_str().is_some());

    let evidence_path = root.path().join(".fabric/state/last-check.json");
    assert!(evidence_path.is_file(), "missing check evidence");
    let evidence: serde_json::Value =
        serde_json::from_slice(&std::fs::read(evidence_path).unwrap()).unwrap();
    assert_eq!(evidence, result);
}

#[test]
fn check_reports_a_bounded_redacted_build_failure() {
    let root = tempfile::tempdir().expect("temporary root");
    assert!(run(root.path(), &["init"]).status.success());
    assert!(run(root.path(), &["generate"]).status.success());
    std::fs::write(
        root.path().join("Cargo.toml"),
        b"[package]\nname = \"demo-service\"\ntoken = \"do-not-expose\n",
    )
    .unwrap();

    let check = run(root.path(), &["--format", "json", "check"]);

    assert!(!check.status.success());
    let diagnostic: serde_json::Value = serde_json::from_slice(&check.stderr).unwrap();
    assert_eq!(diagnostic["id"], "VERIFY.BUILD.FAILED");
    let rendered = String::from_utf8_lossy(&check.stderr);
    assert!(!rendered.contains("do-not-expose"));
    assert!(rendered.contains("REDACTED SECRET-LIKE OUTPUT"));
    assert!(
        GetProcessProbe::demo_service_processes().is_empty(),
        "build failure left a demo-service process"
    );
}

struct GetProcessProbe;

impl GetProcessProbe {
    #[cfg(windows)]
    fn demo_service_processes() -> Vec<u32> {
        let output = Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                "@(Get-Process -Name 'demo-service' -ErrorAction SilentlyContinue).Id",
            ])
            .output()
            .unwrap();
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| line.trim().parse().ok())
            .collect()
    }

    #[cfg(not(windows))]
    fn demo_service_processes() -> Vec<u32> {
        Vec::new()
    }
}
