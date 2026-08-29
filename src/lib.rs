mod cli;
pub mod canonical;
mod diagnostic;
pub mod explain;
pub mod emit;
pub mod lockfile;
pub mod manifest;
pub mod pack;
pub mod plan;
pub mod policy;
pub mod provenance;
pub mod receipt;
pub mod resolve;
pub mod spec;
pub mod verify;

use std::ffi::OsString;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use clap::Parser;
use cli::{Cli, Command, OutputFormat};
use diagnostic::Diagnostic;
use emit::Emitter;
use lockfile::ProjectLock;
use manifest::Manifest;
use pack::RustHttpPack;
use plan::{
    GenerationPlan, LockRefreshPreview, Planner, PlanningInput, RootSnapshot, VirtualFile,
};
use policy::PolicyEngine;
use resolve::{ResolvedProject, Resolver};
use receipt::{GenerationReceipt, ReceiptStatus};
use serde::Serialize;
use spec::{ProjectSpec, SpecFormat, SpecParser};

pub fn run<I, T>(
    args: I,
    cwd: &Path,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> ExitCode
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let args: Vec<OsString> = args.into_iter().map(Into::into).collect();
    let output_format = OutputFormat::from_raw_args(&args);

    let cli = match Cli::try_parse_from(&args) {
        Ok(cli) => cli,
        Err(error) if error.use_stderr() => {
            let diagnostic = Diagnostic::from_clap(&error);
            diagnostic.write(output_format, stderr);
            return ExitCode::from(2);
        }
        Err(error) => {
            let _ = write!(stdout, "{error}");
            return ExitCode::SUCCESS;
        }
    };

    match &cli.command {
        Command::Init { profile } => {
            return init(cwd, profile, cli.format, stdout, stderr);
        }
        Command::Validate => return validate(cwd, cli.format, stdout, stderr),
        Command::Plan { update_lock } => {
            return plan(cwd, *update_lock, cli.format, stdout, stderr);
        }
        Command::Generate { update_lock } => {
            return generate(cwd, *update_lock, cli.format, stdout, stderr);
        }
        Command::Check => return check(cwd, cli.format, stdout, stderr),
        Command::Explain { query } => {
            return explain_command(cwd, query, cli.format, stdout, stderr);
        }
    }
}

fn init(
    cwd: &Path,
    profile: &str,
    format: OutputFormat,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> ExitCode {
    if profile != "rust-http-sqlite" {
        Diagnostic::new(
            "POLICY",
            "POLICY.PACK.UNSUPPORTED",
            format!("profile {profile:?} is not embedded in this Fabric binary"),
        )
        .write(format, stderr);
        return ExitCode::from(2);
    }
    let is_empty = match std::fs::read_dir(cwd) {
        Ok(mut entries) => entries.next().is_none(),
        Err(error) => {
            Diagnostic::new("PATH", "PATH.ROOT_READ_FAILED", error.to_string())
                .write(format, stderr);
            return ExitCode::from(2);
        }
    };
    if !is_empty {
        Diagnostic::new(
            "COLLISION",
            "COLLISION.NON_EMPTY_ROOT",
            "init requires an empty project root",
        )
        .write(format, stderr);
        return ExitCode::from(2);
    }

    let pack = RustHttpPack::embedded();
    let spec_bytes = pack.initial_spec_yaml();
    let spec = match SpecParser::parse(spec_bytes, SpecFormat::Yaml) {
        Ok(spec) => spec,
        Err(error) => {
            Diagnostic::from_spec(&error).write(format, stderr);
            return ExitCode::from(2);
        }
    };
    let lock = ProjectLock::from_pack(&pack);
    let lock_bytes = match lock.to_pretty_json() {
        Ok(bytes) => bytes,
        Err(error) => {
            Diagnostic::new("LOCK", "LOCK.SERIALIZE_FAILED", error.to_string())
                .write(format, stderr);
            return ExitCode::from(2);
        }
    };
    let spec_digest = canonical::digest(&spec).expect("ProjectSpec serialization is infallible");
    let snapshot = match RootSnapshot::capture(cwd) {
        Ok(snapshot) => snapshot,
        Err(error) => {
            Diagnostic::new("PATH", "PATH.SNAPSHOT_FAILED", error.to_string())
                .write(format, stderr);
            return ExitCode::from(2);
        }
    };
    let base_files = vec![
        VirtualFile::user_seed("fabric.yaml", spec_bytes),
        VirtualFile::metadata("fabric.lock", &lock_bytes),
    ];
    let base_plan = match Planner::plan(
        &PlanningInput::new(
            &spec.identity.name,
            &spec_digest,
            lock.digest(),
            base_files.clone(),
        ),
        &snapshot,
    ) {
        Ok(plan) => plan,
        Err(error) => {
            Diagnostic::from_plan(&error).write(format, stderr);
            return ExitCode::from(2);
        }
    };
    let mut manifest_bytes =
        serde_json::to_vec_pretty(&base_plan.manifest).expect("Manifest serialization is infallible");
    manifest_bytes.push(b'\n');
    let receipt = GenerationReceipt {
        schema_version: 1,
        project_id: spec.identity.name.clone(),
        spec_digest: spec_digest.clone(),
        lock_digest: lock.digest(),
        plan_digest: canonical::digest(&base_plan.manifest)
            .expect("Manifest serialization is infallible"),
        manifest_digest: canonical::sha256_hex(&manifest_bytes),
        status: ReceiptStatus::Initialized,
    };
    let mut receipt_bytes =
        serde_json::to_vec_pretty(&receipt).expect("Receipt serialization is infallible");
    receipt_bytes.push(b'\n');
    let final_files = vec![
        VirtualFile::user_seed("fabric.yaml", spec_bytes),
        VirtualFile::metadata("fabric.lock", &lock_bytes),
        VirtualFile::metadata(".fabric/manifest.json", &manifest_bytes),
        VirtualFile::metadata(".fabric/receipt.json", &receipt_bytes),
    ];
    let final_plan = match Planner::plan(
        &PlanningInput::new(
            &spec.identity.name,
            &spec_digest,
            lock.digest(),
            final_files,
        ),
        &snapshot,
    ) {
        Ok(plan) => plan,
        Err(error) => {
            Diagnostic::from_plan(&error).write(format, stderr);
            return ExitCode::from(2);
        }
    };
    if let Err(error) = Emitter::apply(&final_plan, cwd) {
        Diagnostic::from_emit(&error).write(format, stderr);
        return ExitCode::from(2);
    }

    let result = InitResult {
        status: "initialized",
        project: &spec.identity.name,
        lock_digest: lock.digest(),
    };
    match format {
        OutputFormat::Human => {
            let _ = writeln!(stdout, "initialized project {:?}", result.project);
        }
        OutputFormat::Json => {
            let _ = serde_json::to_writer(&mut *stdout, &result);
            let _ = writeln!(stdout);
        }
    }
    ExitCode::SUCCESS
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InitResult<'a> {
    status: &'static str,
    project: &'a str,
    lock_digest: String,
}

fn validate(
    cwd: &Path,
    format: OutputFormat,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> ExitCode {
    let project = match load_project(cwd, false) {
        Ok(project) => project,
        Err(diagnostic) => {
            diagnostic.write(format, stderr);
            return ExitCode::from(2);
        }
    };
    let result = ValidationResult {
        status: "validated",
        project: &project.resolved.name,
        lock_digest: project.lock.digest(),
    };
    match format {
        OutputFormat::Human => {
            let _ = writeln!(
                stdout,
                "validated project {:?} with lock {}",
                result.project, result.lock_digest
            );
        }
        OutputFormat::Json => {
            let _ = serde_json::to_writer(&mut *stdout, &result);
            let _ = writeln!(stdout);
        }
    }
    ExitCode::SUCCESS
}

fn plan(
    cwd: &Path,
    update_lock: bool,
    format: OutputFormat,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> ExitCode {
    let project = match load_project(cwd, update_lock) {
        Ok(project) => project,
        Err(diagnostic) => {
            diagnostic.write(format, stderr);
            return ExitCode::from(2);
        }
    };
    let plan = match build_generation_plan(cwd, &project) {
        Ok(plan) => plan,
        Err(diagnostic) => {
            diagnostic.write(format, stderr);
            return ExitCode::from(2);
        }
    };
    match format {
        OutputFormat::Human => {
            let _ = writeln!(
                stdout,
                "plan {} contains {} operation(s)",
                plan.digest,
                plan.actions.len()
            );
        }
        OutputFormat::Json => {
            let _ = serde_json::to_writer(&mut *stdout, &plan);
            let _ = writeln!(stdout);
        }
    }
    ExitCode::SUCCESS
}

fn generate(
    cwd: &Path,
    update_lock: bool,
    format: OutputFormat,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> ExitCode {
    let project = match load_project(cwd, update_lock) {
        Ok(project) => project,
        Err(diagnostic) => {
            diagnostic.write(format, stderr);
            return ExitCode::from(2);
        }
    };
    let plan = match build_generation_plan(cwd, &project) {
        Ok(plan) => plan,
        Err(diagnostic) => {
            diagnostic.write(format, stderr);
            return ExitCode::from(2);
        }
    };
    let receipt = match Emitter::apply(&plan, cwd) {
        Ok(receipt) => receipt,
        Err(error) => {
            Diagnostic::from_emit(&error).write(format, stderr);
            return ExitCode::from(2);
        }
    };
    let result = GenerationResult {
        status: "generated",
        project: &project.resolved.name,
        plan_digest: &plan.digest,
        applied_operations: receipt.applied_operations,
    };
    match format {
        OutputFormat::Human => {
            let _ = writeln!(
                stdout,
                "generated project {:?} with {} operation(s)",
                result.project, result.applied_operations
            );
        }
        OutputFormat::Json => {
            let _ = serde_json::to_writer(&mut *stdout, &result);
            let _ = writeln!(stdout);
        }
    }
    ExitCode::SUCCESS
}

fn check(
    cwd: &Path,
    format: OutputFormat,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> ExitCode {
    let project = match load_project(cwd, false) {
        Ok(project) => project,
        Err(diagnostic) => {
            diagnostic.write(format, stderr);
            return ExitCode::from(2);
        }
    };
    let evidence = match verify::Verifier::check(cwd, &project.resolved.name) {
        Ok(evidence) => evidence,
        Err(error) => {
            Diagnostic::from_verify(&error).write(format, stderr);
            return ExitCode::from(2);
        }
    };
    match format {
        OutputFormat::Human => {
            let _ = writeln!(
                stdout,
                "check observations recorded for project {:?}",
                evidence.project
            );
        }
        OutputFormat::Json => {
            let _ = serde_json::to_writer(&mut *stdout, &evidence);
            let _ = writeln!(stdout);
        }
    }
    ExitCode::SUCCESS
}

fn explain_command(
    cwd: &Path,
    query: &str,
    format: OutputFormat,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> ExitCode {
    let project = match load_project(cwd, false) {
        Ok(project) => project,
        Err(diagnostic) => {
            diagnostic.write(format, stderr);
            return ExitCode::from(2);
        }
    };
    let plan = match build_generation_plan(cwd, &project) {
        Ok(plan) => plan,
        Err(diagnostic) => {
            diagnostic.write(format, stderr);
            return ExitCode::from(2);
        }
    };
    let explanation = match explain::Explainer::explain(query, &project.resolved, &plan) {
        Ok(explanation) => explanation,
        Err(error) => {
            Diagnostic::from_explain(&error).write(format, stderr);
            return ExitCode::from(2);
        }
    };
    match format {
        OutputFormat::Human => {
            let chain = explanation
                .provenance
                .iter()
                .map(|step| format!("{:?}:{}", step.source, step.reference))
                .collect::<Vec<_>>()
                .join(" -> ");
            let _ = writeln!(
                stdout,
                "{} = {} ({chain})",
                explanation.query, explanation.value
            );
        }
        OutputFormat::Json => {
            let _ = serde_json::to_writer(&mut *stdout, &explanation);
            let _ = writeln!(stdout);
        }
    }
    ExitCode::SUCCESS
}

fn build_generation_plan(
    cwd: &Path,
    project: &LoadedProject,
) -> Result<GenerationPlan, Diagnostic> {
    let snapshot = RootSnapshot::capture(cwd).map_err(|error| {
        Diagnostic::new("PATH", "PATH.SNAPSHOT_FAILED", error.to_string())
    })?;
    let manifest_bytes = std::fs::read(cwd.join(".fabric/manifest.json")).map_err(|error| {
        Diagnostic::new("MANIFEST", "MANIFEST.IO.READ_FAILED", error.to_string())
    })?;
    let previous_manifest: Manifest = serde_json::from_slice(&manifest_bytes).map_err(|error| {
        Diagnostic::new("MANIFEST", "MANIFEST.SCHEMA.INVALID", error.to_string())
    })?;
    if previous_manifest.project_id != project.resolved.name {
        return Err(Diagnostic::new(
            "MANIFEST",
            "MANIFEST.PROJECT_MISMATCH",
            "manifest project identity does not match the specification",
        ));
    }

    let pack = RustHttpPack::embedded();
    let mut files = vec![
        VirtualFile::user_seed(&project.spec_file_name, &project.spec_bytes),
        VirtualFile::metadata("fabric.lock", &project.lock_bytes),
    ];
    files.extend(
        pack.render(&project.resolved)
            .map_err(|error| Diagnostic::from_render(&error))?,
    );
    let input = PlanningInput::new(
        &project.resolved.name,
        canonical::digest(&project.spec).expect("ProjectSpec serialization is infallible"),
        project.lock.digest(),
        files.clone(),
    )
    .with_previous_manifest(previous_manifest.clone())
    .with_lock_refresh(project.lock_refresh.clone());
    let base_plan = Planner::plan(&input, &snapshot).map_err(|error| Diagnostic::from_plan(&error))?;
    let mut next_manifest_bytes = serde_json::to_vec_pretty(&base_plan.manifest)
        .expect("Manifest serialization is infallible");
    next_manifest_bytes.push(b'\n');
    let receipt = GenerationReceipt {
        schema_version: 1,
        project_id: project.resolved.name.clone(),
        spec_digest: base_plan.spec_digest.clone(),
        lock_digest: base_plan.lock_digest.clone(),
        plan_digest: canonical::digest(&base_plan.manifest)
            .expect("Manifest serialization is infallible"),
        manifest_digest: canonical::sha256_hex(&next_manifest_bytes),
        status: ReceiptStatus::Generated,
    };
    let mut receipt_bytes =
        serde_json::to_vec_pretty(&receipt).expect("Receipt serialization is infallible");
    receipt_bytes.push(b'\n');
    files.push(VirtualFile::metadata(
        ".fabric/manifest.json",
        &next_manifest_bytes,
    ));
    files.push(VirtualFile::metadata(
        ".fabric/receipt.json",
        &receipt_bytes,
    ));
    let final_input = PlanningInput::new(
        &project.resolved.name,
        base_plan.spec_digest.clone(),
        base_plan.lock_digest.clone(),
        files,
    )
    .with_previous_manifest(previous_manifest)
    .with_lock_refresh(project.lock_refresh.clone());
    Planner::plan(&final_input, &snapshot).map_err(|error| Diagnostic::from_plan(&error))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GenerationResult<'a> {
    status: &'static str,
    project: &'a str,
    plan_digest: &'a str,
    applied_operations: usize,
}

struct LoadedProject {
    spec: ProjectSpec,
    spec_file_name: String,
    spec_bytes: Vec<u8>,
    lock: ProjectLock,
    lock_bytes: Vec<u8>,
    lock_refresh: Option<LockRefreshPreview>,
    resolved: ResolvedProject,
}

fn load_project(cwd: &Path, update_lock: bool) -> Result<LoadedProject, Diagnostic> {
    let yaml = cwd.join("fabric.yaml");
    let json = cwd.join("fabric.json");
    let (path, spec_format) = match (yaml.is_file(), json.is_file()) {
        (true, false) => (yaml, SpecFormat::Yaml),
        (false, true) => (json, SpecFormat::Json),
        (true, true) => {
            return Err(Diagnostic::new(
                "SPEC",
                "SPEC.IO.MULTIPLE_SPECIFICATIONS",
                "project root contains both fabric.yaml and fabric.json",
            ));
        }
        (false, false) => {
            return Err(Diagnostic::new(
                "SPEC",
                "SPEC.IO.MISSING_SPECIFICATION",
                "project root must contain fabric.yaml or fabric.json",
            ));
        }
    };
    let spec_file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .expect("canonical spec filenames are valid UTF-8")
        .to_owned();
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            return Err(Diagnostic::new(
                "SPEC",
                "SPEC.IO.READ_FAILED",
                error.to_string(),
            ));
        }
    };
    let spec = match SpecParser::parse(&bytes, spec_format) {
        Ok(spec) => spec,
        Err(error) => return Err(Diagnostic::from_spec(&error)),
    };
    let lock_path = cwd.join("fabric.lock");
    let lock_bytes = match std::fs::read(&lock_path) {
        Ok(bytes) => bytes,
        Err(error) => {
            return Err(Diagnostic::new(
                "LOCK",
                "LOCK.IO.READ_FAILED",
                error.to_string(),
            ));
        }
    };
    let current_lock = match ProjectLock::from_json(&lock_bytes) {
        Ok(lock) => lock,
        Err(error) => {
            return Err(Diagnostic::new(
                "LOCK",
                "LOCK.SCHEMA.INVALID",
                error.to_string(),
            ));
        }
    };
    let pack = RustHttpPack::embedded();
    let (lock, lock_bytes, lock_refresh) = if update_lock {
        let proposed_lock = ProjectLock::from_pack(&pack);
        let proposed_bytes = proposed_lock.to_pretty_json().map_err(|error| {
            Diagnostic::new("LOCK", "LOCK.SERIALIZE_FAILED", error.to_string())
        })?;
        let preview = LockRefreshPreview {
            changed: current_lock != proposed_lock,
            current_digest: current_lock.digest(),
            proposed_digest: proposed_lock.digest(),
            current_file_digest: canonical::sha256_hex(&lock_bytes),
            proposed_lock: proposed_lock.clone(),
        };
        (proposed_lock, proposed_bytes, Some(preview))
    } else {
        (current_lock, lock_bytes, None)
    };
    let policy = PolicyEngine::evaluate(&spec, &pack);
    let resolved = match Resolver::resolve(&spec, &lock, &pack, &policy) {
        Ok(resolved) => resolved,
        Err(error) => return Err(Diagnostic::from_resolution(&error)),
    };
    Ok(LoadedProject {
        spec,
        spec_file_name,
        spec_bytes: bytes,
        lock,
        lock_bytes,
        lock_refresh,
        resolved,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ValidationResult<'a> {
    status: &'static str,
    project: &'a str,
    lock_digest: String,
}
