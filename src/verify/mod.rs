mod evidence;
mod probe;
mod process;

use std::fmt;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub use evidence::CheckEvidence;
use evidence::{
    CheckObservations, HttpObservation, ProcessObservation, ToolVersions,
};
use process::{ManagedChild, run_bounded};
use serde::Deserialize;

const BUILD_TIMEOUT: Duration = Duration::from_secs(300);
const STARTUP_TIMEOUT: Duration = Duration::from_secs(30);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug)]
pub struct VerifyError {
    id: &'static str,
    message: String,
}

impl VerifyError {
    fn new(id: &'static str, message: impl Into<String>) -> Self {
        Self {
            id,
            message: message.into(),
        }
    }

    pub fn id(&self) -> &'static str {
        self.id
    }
}

impl fmt::Display for VerifyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for VerifyError {}

pub struct Verifier;

impl Verifier {
    pub fn check(root: &Path, project_name: &str) -> Result<CheckEvidence, VerifyError> {
        let started_at_unix_ms = unix_ms();
        let tool_versions = ToolVersions {
            cargo: tool_version("cargo", root)?,
            rustc: tool_version("rustc", root)?,
        };

        let mut build_command = Command::new("cargo");
        build_command.arg("build").current_dir(root);
        let build = run_bounded(build_command, BUILD_TIMEOUT)
            .map_err(|error| VerifyError::new("VERIFY.BUILD.START_FAILED", error.to_string()))?
            .ok_or_else(|| {
                VerifyError::new("VERIFY.BUILD.TIMEOUT", "cargo build exceeded 300 seconds")
            })?;
        let build_exit_code = build.status.code().unwrap_or(-1);
        if !build.status.success() {
            return Err(VerifyError::new(
                "VERIFY.BUILD.FAILED",
                format!(
                    "cargo build exited with {build_exit_code}: {}",
                    sanitized_tail(&build.stderr)
                ),
            ));
        }
        let _ = build.stdout;

        let state = root.join(".fabric/state");
        std::fs::create_dir_all(&state).map_err(|error| {
            VerifyError::new("VERIFY.STATE.CREATE_FAILED", error.to_string())
        })?;
        let ready_path = state.join("check-ready.json");
        let shutdown_path = state.join("check-shutdown");
        let database_path = state.join("check.sqlite");
        remove_runtime_files(&ready_path, &shutdown_path, &database_path)?;

        let executable = generated_executable(root, project_name);
        let mut command = Command::new(&executable);
        command
            .current_dir(root)
            .env("FABRIC_BIND_ADDR", "127.0.0.1:0")
            .env(
                "FABRIC_DATABASE_URL",
                format!("sqlite://{}?mode=rwc", database_path.display()),
            )
            .env("FABRIC_PROBE_MODE", "true")
            .env("FABRIC_READY_FILE", &ready_path)
            .env("FABRIC_SHUTDOWN_FILE", &shutdown_path)
            .env("RUST_LOG", "warn");
        let mut child = ManagedChild::spawn(&mut command, true).map_err(|error| {
            VerifyError::new("VERIFY.START.PROCESS_FAILED", error.to_string())
        })?;

        let lifecycle = run_lifecycle(&mut child, &ready_path, &shutdown_path);
        let observations = match lifecycle {
            Ok(observations) => observations,
            Err(error) => {
                child.terminate();
                let (_, stderr) = child.take_captured();
                let suffix = sanitized_tail(&stderr);
                return if suffix.is_empty() {
                    Err(error)
                } else {
                    Err(VerifyError::new(
                        error.id(),
                        format!("{error}; service stderr: {suffix}"),
                    ))
                };
            }
        };
        let _ = child.take_captured();

        let evidence = CheckEvidence {
            schema_version: 1,
            status: "checked".to_owned(),
            project: project_name.to_owned(),
            started_at_unix_ms,
            finished_at_unix_ms: unix_ms(),
            observations: CheckObservations {
                build: ProcessObservation {
                    exit_code: build_exit_code,
                },
                ..observations
            },
            tool_versions,
        };
        write_evidence(&state.join("last-check.json"), &evidence)?;
        Ok(evidence)
    }
}

fn run_lifecycle(
    child: &mut ManagedChild,
    ready_path: &Path,
    shutdown_path: &Path,
) -> Result<CheckObservations, VerifyError> {
    let address = wait_for_ready(child, ready_path, STARTUP_TIMEOUT)?;
    let liveness = probe::request(address, "GET", "/health/live", None, REQUEST_TIMEOUT)?;
    expect_status("liveness", liveness.status_code, 204)?;
    let readiness = probe::request(address, "GET", "/health/ready", None, REQUEST_TIMEOUT)?;
    expect_status("readiness", readiness.status_code, 204)?;
    let create = probe::request(
        address,
        "POST",
        "/__fabric/probe/records",
        Some(br#"{"name":"fabric-check"}"#),
        REQUEST_TIMEOUT,
    )?;
    expect_status("create", create.status_code, 201)?;
    let created: ProbeRecord = serde_json::from_slice(&create.body).map_err(|error| {
        VerifyError::new("VERIFY.PROBE.CREATE_BODY_INVALID", error.to_string())
    })?;
    let read = probe::request(
        address,
        "GET",
        &format!("/__fabric/probe/records/{}", created.id),
        None,
        REQUEST_TIMEOUT,
    )?;
    expect_status("read", read.status_code, 200)?;
    let fetched: ProbeRecord = serde_json::from_slice(&read.body).map_err(|error| {
        VerifyError::new("VERIFY.PROBE.READ_BODY_INVALID", error.to_string())
    })?;
    let records_matched = created == fetched && created.name == "fabric-check";
    if !records_matched {
        return Err(VerifyError::new(
            "VERIFY.PROBE.RECORD_MISMATCH",
            "created and fetched records differed",
        ));
    }

    std::fs::write(shutdown_path, b"shutdown\n").map_err(|error| {
        VerifyError::new("VERIFY.SHUTDOWN.REQUEST_FAILED", error.to_string())
    })?;
    let status = child
        .wait_for_exit(SHUTDOWN_TIMEOUT)
        .map_err(|error| VerifyError::new("VERIFY.SHUTDOWN.WAIT_FAILED", error.to_string()))?
        .ok_or_else(|| {
            VerifyError::new(
                "VERIFY.SHUTDOWN.TIMEOUT",
                "service did not exit within 10 seconds",
            )
        })?;
    if !status.success() {
        return Err(VerifyError::new(
            "VERIFY.SHUTDOWN.NON_ZERO_EXIT",
            format!("service exited with {}", status.code().unwrap_or(-1)),
        ));
    }

    Ok(CheckObservations {
        build: ProcessObservation { exit_code: 0 },
        service_address: address.to_string(),
        liveness: HttpObservation {
            status_code: liveness.status_code,
        },
        readiness: HttpObservation {
            status_code: readiness.status_code,
        },
        create: HttpObservation {
            status_code: create.status_code,
        },
        read: HttpObservation {
            status_code: read.status_code,
        },
        records_matched,
        graceful_shutdown: true,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReadyArtifact {
    schema_version: u32,
    address: SocketAddr,
}

fn wait_for_ready(
    child: &mut ManagedChild,
    path: &Path,
    timeout: Duration,
) -> Result<SocketAddr, VerifyError> {
    let deadline = Instant::now() + timeout;
    loop {
        if path.is_file() {
            let bytes = std::fs::read(path).map_err(|error| {
                VerifyError::new("VERIFY.READINESS.READ_FAILED", error.to_string())
            })?;
            let artifact: ReadyArtifact = serde_json::from_slice(&bytes).map_err(|error| {
                VerifyError::new("VERIFY.READINESS.MALFORMED", error.to_string())
            })?;
            if artifact.schema_version != 1 || !artifact.address.ip().is_loopback() {
                return Err(VerifyError::new(
                    "VERIFY.READINESS.INVALID",
                    "readiness artifact must use schema 1 and a loopback address",
                ));
            }
            return Ok(artifact.address);
        }
        if let Some(status) = child
            .try_wait()
            .map_err(|error| VerifyError::new("VERIFY.START.WAIT_FAILED", error.to_string()))?
        {
            return Err(VerifyError::new(
                "VERIFY.START.CHILD_EXITED",
                format!("service exited before readiness with {status}"),
            ));
        }
        if Instant::now() >= deadline {
            return Err(VerifyError::new(
                "VERIFY.START.TIMEOUT",
                "service did not publish readiness within 30 seconds",
            ));
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

fn expect_status(label: &str, actual: u16, expected: u16) -> Result<(), VerifyError> {
    if actual == expected {
        Ok(())
    } else {
        Err(VerifyError::new(
            "VERIFY.HTTP.UNEXPECTED_STATUS",
            format!("{label} returned HTTP {actual}; expected {expected}"),
        ))
    }
}

#[derive(Debug, Deserialize, PartialEq)]
struct ProbeRecord {
    id: i64,
    name: String,
}

fn generated_executable(root: &Path, project_name: &str) -> PathBuf {
    let mut path = root.join("target/debug").join(project_name);
    if cfg!(windows) {
        path.set_extension("exe");
    }
    path
}

fn remove_runtime_files(
    ready: &Path,
    shutdown: &Path,
    database: &Path,
) -> Result<(), VerifyError> {
    let mut paths = vec![ready.to_owned(), shutdown.to_owned(), database.to_owned()];
    paths.push(PathBuf::from(format!("{}-shm", database.display())));
    paths.push(PathBuf::from(format!("{}-wal", database.display())));
    for path in paths {
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(VerifyError::new(
                    "VERIFY.STATE.CLEAN_FAILED",
                    error.to_string(),
                ));
            }
        }
    }
    Ok(())
}

fn tool_version(program: &str, root: &Path) -> Result<String, VerifyError> {
    let output = Command::new(program)
        .arg("--version")
        .current_dir(root)
        .output()
        .map_err(|error| VerifyError::new("VERIFY.TOOL.VERSION_FAILED", error.to_string()))?;
    if !output.status.success() {
        return Err(VerifyError::new(
            "VERIFY.TOOL.VERSION_FAILED",
            format!("{program} --version exited non-zero"),
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn write_evidence(path: &Path, evidence: &CheckEvidence) -> Result<(), VerifyError> {
    let mut bytes = serde_json::to_vec_pretty(evidence)
        .map_err(|error| VerifyError::new("VERIFY.STATE.SERIALIZE_FAILED", error.to_string()))?;
    bytes.push(b'\n');
    let temporary = path.with_extension("json.tmp");
    std::fs::write(&temporary, bytes)
        .map_err(|error| VerifyError::new("VERIFY.STATE.WRITE_FAILED", error.to_string()))?;
    if path.exists() {
        std::fs::remove_file(path)
            .map_err(|error| VerifyError::new("VERIFY.STATE.WRITE_FAILED", error.to_string()))?;
    }
    std::fs::rename(temporary, path)
        .map_err(|error| VerifyError::new("VERIFY.STATE.WRITE_FAILED", error.to_string()))?;
    Ok(())
}

fn sanitized_tail(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    text.lines()
        .rev()
        .take(20)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(sanitize_line)
        .collect::<Vec<_>>()
        .join("\n")
}

fn sanitize_line(line: &str) -> String {
    let lower = line.to_ascii_lowercase();
    if ["password", "token", "secret", "api_key", "apikey", "authorization"]
        .iter()
        .any(|key| lower.contains(key))
    {
        "[REDACTED SECRET-LIKE OUTPUT]".to_owned()
    } else if line.contains(":\\") || lower.contains("/home/") {
        "[REDACTED PATH-LIKE OUTPUT]".to_owned()
    } else {
        line.to_owned()
    }
}

fn unix_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

#[cfg(test)]
mod tests {
    #[test]
    fn verifier_diagnostic_tail_redacts_secret_and_path_like_lines() {
        let text = super::sanitized_tail(
            b"ordinary error\ntoken=do-not-expose\nfailed at C:\\Users\\name\\project\n",
        );
        assert!(text.contains("ordinary error"));
        assert!(!text.contains("do-not-expose"));
        assert!(!text.contains("Users"));
        assert!(text.contains("[REDACTED SECRET-LIKE OUTPUT]"));
        assert!(text.contains("[REDACTED PATH-LIKE OUTPUT]"));
    }
}
