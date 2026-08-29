use std::process::{Command, Output};

fn run_fabric(args: &[&str]) -> Output {
    let binary = std::env::var("CARGO_BIN_EXE_fabric")
        .expect("Cargo should provide the fabric binary path to integration tests");
    Command::new(binary)
        .args(args)
        .output()
        .expect("fabric binary should start")
}

#[test]
fn help_exposes_the_approved_command_surface() {
    let output = run_fabric(&["--help"]);

    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("help should be UTF-8");
    for command in ["init", "validate", "plan", "generate", "check", "explain"] {
        assert!(
            stdout.contains(command),
            "help did not include command {command:?}:\n{stdout}"
        );
    }
}

#[test]
fn unknown_command_returns_a_structured_diagnostic() {
    let output = run_fabric(&["--format", "json", "unknown"]);

    assert_eq!(output.status.code(), Some(2));
    let diagnostic: serde_json::Value =
        serde_json::from_slice(&output.stderr).expect("diagnostic should be JSON");
    assert_eq!(diagnostic["family"], "SPEC");
    assert_eq!(diagnostic["id"], "SPEC.CLI.UNKNOWN_COMMAND");
}
