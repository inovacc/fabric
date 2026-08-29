# Fabric Rust HTTP Vertical Slice Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use `superpowers:subagent-driven-development` (recommended) or `superpowers:executing-plans` to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> **Planning freeze:** This document does not authorize implementation. Do not create source files, initialize Git, install dependencies, or execute any task until the user explicitly announces that implementation may begin.

**Goal:** Build a standalone deterministic Fabric CLI that generates, transactionally updates, and genuinely runs one Rust/Axum/SQLite HTTP service on Windows.

**Architecture:** Implement one Rust CLI crate around immutable `SpecParser → PolicyEngine → Resolver → Planner → Emitter → Verifier` stages. The embedded Rust HTTP pack contributes versioned capabilities, assets, locked dependencies, and verification recipes; only the emitter may write generated output, and verification must exercise the generated binary through a real SQLite-backed HTTP lifecycle.

**Tech Stack:** Rust; Clap-style CLI parsing; Serde-compatible strict YAML/JSON decoding; SHA-256 canonical digests; strict deterministic template rendering; Axum, Tokio, Tower, SQLx/SQLite, tracing, and OpenTelemetry in the generated service; a blocking Rust HTTP client for verification; Windows process and filesystem APIs through portable Rust abstractions.

**Spec:** `docs/superpowers/specs/2026-08-29-fabric-rust-http-vertical-slice-design.md`

## Global Constraints

- Implementation remains forbidden until the user explicitly lifts the no-code freeze.
- Fabric is standalone and must not depend on ModernLink at build time or runtime.
- The workspace is currently empty and is not a Git repository; do not initialize Git without explicit authorization.
- Work toward the first real generated-service run before hardening, formatter enforcement, CI, packaging, release, or repository-hygiene work.
- The first runtime proof is Windows; retain portable abstractions but make no Linux runtime claim.
- Generate only into an empty directory or a directory carrying a valid Fabric manifest for that exact root.
- Use whole-file ownership; never merge generated blocks into user files.
- Do not provide a force-overwrite path in the first slice.
- Keep `fabric.lock` committed and authoritative; upgrades require explicit preview and application.
- YAML is canonical authoring input and equivalent JSON must normalize identically.
- The embedded Rust pack is the only pack delivered by this slice.
- Exact current crate versions are selected from official project documentation only after implementation authorization; record the selection rationale in the pack lock data.
- Do not add an enforced Rust toolchain pin or formatter gate before the generated application completes its first successful real run.
- Templates render resolved decisions and may not choose architecture, dependencies, defaults, or security posture.
- Compile-only success is insufficient; acceptance requires a real process, migration, health, create/read request, and graceful shutdown.
- Runtime evidence must never influence deterministic generation.
- Preserve all pre-existing user files and all unrelated changes in any referenced repository.
- Do not add CI, release workflows, installers, packaging, badges, licenses, changelogs, or broad documentation trees in this plan.

---

## File and responsibility map

Create files only in the task that first exercises them.

| Path | Responsibility |
|---|---|
| `Cargo.toml` | Fabric crate dependencies and binary/library targets; no toolchain pin |
| `src/main.rs` | Thin process entrypoint calling the library runner |
| `src/lib.rs` | Module boundaries and `run` composition API |
| `src/cli.rs` | Command definitions, argument validation, dispatch, output-format selection |
| `src/diagnostic.rs` | Stable diagnostic families, IDs, causal chains, human/JSON rendering |
| `src/canonical.rs` | Stable JSON serialization and SHA-256 digest helpers |
| `src/spec/mod.rs` | Specification module exports |
| `src/spec/model.rs` | Versioned `ProjectSpec` and strict nested intent models |
| `src/spec/parser.rs` | YAML/JSON detection, parsing, unknown-field rejection, normalization |
| `src/lockfile.rs` | `ProjectLock`, compatibility validation, deterministic lock serialization |
| `src/provenance.rs` | Resolved-value origin and explanation chain types |
| `src/policy/mod.rs` | Pure policy engine interface and ordered result aggregation |
| `src/policy/rules.rs` | First-slice rules with stable IDs |
| `src/pack/mod.rs` | Pack interface, capability, asset, dependency, ownership, and probe declarations |
| `src/pack/rust_http.rs` | Embedded Rust HTTP pack and profile resolution |
| `src/resolve.rs` | Locked deterministic resolution into `ResolvedProject` |
| `src/manifest.rs` | Project-root identity, path ownership, prior managed digests |
| `src/receipt.rs` | Deterministic initialization/generation receipts |
| `src/plan/mod.rs` | Planner orchestration |
| `src/plan/model.rs` | Virtual files, ownership classes, ordered actions, complete plan |
| `src/plan/path.rs` | Cross-platform normalization plus Windows safety checks |
| `src/plan/diff.rs` | Current-tree/manifest comparison and drift classification |
| `src/emit/mod.rs` | Emitter boundary and plan application |
| `src/emit/transaction.rs` | Same-volume staging, journaled commit, rollback |
| `src/emit/recovery.rs` | Detection and recovery of interrupted transactions |
| `src/explain.rs` | Querying resolution provenance and generated-path causes |
| `src/verify/mod.rs` | Verification lifecycle orchestration |
| `src/verify/process.rs` | Bounded child process start, output capture, and cleanup |
| `src/verify/probe.rs` | Readiness, health, create/read, and shutdown protocol |
| `src/verify/evidence.rs` | Sanitized mutable runtime evidence serialization |
| `assets/rust-http/Cargo.toml.j2` | Resolved generated-crate manifest |
| `assets/rust-http/src/main.rs.j2` | Managed generated composition root |
| `assets/rust-http/src/fabric_generated/*.rs.j2` | Managed config, database, telemetry, lifecycle, HTTP, and probe adapters |
| `assets/rust-http/src/app/mod.rs.seed` | User-owned extension seed created only when absent |
| `assets/rust-http/migrations/0001_fabric_probe.sql` | Synthetic probe table migration |
| `tests/support/mod.rs` | Binary runner, isolated project root, tree digest, and bounded process helpers |
| `tests/fixtures/specs/*.yaml` | Canonical, malformed, policy-invalid, and drift specifications |
| `tests/fixtures/specs/*.json` | JSON equivalents and invalid JSON specifications |
| `tests/cli_help.rs` | Runnable CLI and command-surface contract |
| `tests/spec_formats.rs` | Strict parsing and YAML/JSON equivalence |
| `tests/resolution.rs` | Policy, lock, defaults, and provenance behavior |
| `tests/planning.rs` | Complete deterministic non-mutating plans |
| `tests/emission.rs` | Transaction, rollback, recovery, and metadata behavior |
| `tests/init_command.rs` | Empty-root initialization lifecycle |
| `tests/generate_command.rs` | Generated-project and no-op repeat behavior |
| `tests/check_command.rs` | Actual generated-service runtime lifecycle |
| `tests/ownership.rs` | Managed drift and user-owned preservation |
| `tests/lock_refresh.rs` | Explicit lock preview/application and explain output |
| `tests/windows_safety.rs` | Device names, case folding, traversal, junctions, and collision safety |
| `tests/acceptance.rs` | Final Windows end-to-end acceptance chain |

## Stable interface map

The implementation may use Rust visibility narrower than `pub` where tests permit, but names and responsibilities must remain consistent across tasks.

| Interface | Contract |
|---|---|
| `run(args, cwd, io) -> ExitCode` | Executes one CLI invocation without process-global mutable state |
| `SpecParser::parse(bytes, format) -> ProjectSpec` | Strictly parses YAML or JSON into the same versioned model |
| `PolicyEngine::evaluate(spec, pack) -> PolicyReport` | Returns deterministically ordered rule outcomes without I/O |
| `Resolver::resolve(spec, lock, pack, policy) -> ResolvedProject` | Produces a fully explicit model whose resolved values carry provenance |
| `Pack::profile(id) -> PackProfile` | Returns immutable capabilities, dependencies, assets, ownership rules, and probes |
| `Planner::plan(input, root_snapshot) -> GenerationPlan` | Produces all ordered operations and digests without writing |
| `Emitter::apply(plan, root) -> EmitReceipt` | Applies only the validated plan with rollback/recovery semantics |
| `RecoveryManager::recover(root_identity) -> RecoveryOutcome` | Resolves an interrupted transaction before mutation continues |
| `Verifier::check(root, manifest, lock, pack) -> CheckEvidence` | Runs the actual generated binary and returns sanitized factual evidence |
| `Explainer::explain(query, resolved, plan) -> Explanation` | Traces decisions and paths to user values, defaults, lock, pack, policy, and assets |
| Generated `app::routes() -> Router<AppState>` | Versioned user-owned extension that returns routes using the managed public application state |
| Readiness artifact v1 | Ephemeral JSON containing exactly schema version `1` and the bound loopback socket address |

---

### Task 1: Establish the smallest runnable Fabric CLI

**Outcome:** A real Fabric binary builds and runs on Windows, exposes the approved command taxonomy, and performs no project mutation.

**Files:**

- Create: `Cargo.toml`
- Create: `src/main.rs`
- Create: `src/lib.rs`
- Create: `src/cli.rs`
- Create: `src/diagnostic.rs`
- Create: `tests/cli_help.rs`

**Interfaces:**

- Produces: `run(args, cwd, io) -> ExitCode`
- Produces: command variants for `init`, `validate`, `plan`, `generate`, `check`, and `explain`
- Produces: `OutputFormat::{Human, Json}` and stable top-level CLI error rendering

- [ ] **Step 1: Resolve only the dependencies required for this task.**

  Consult current official documentation for the selected CLI and serialization crates. Record exact compatible versions in `Cargo.toml` only; do not create a toolchain pin, CI file, formatter configuration, or release metadata.

- [ ] **Step 2: Write the failing CLI contract test.**

  Assert that the built binary exits successfully for `--help`, lists exactly the approved top-level commands, and rejects an unknown command with a non-zero exit and a structured diagnostic. Assert that invoking an unimplemented command reports a stable `SPEC`-family “not available yet” diagnostic and performs no filesystem write.

- [ ] **Step 3: Run the focused test and observe the expected failure.**

  Run `cargo test --test cli_help`. Expected signal: the binary target or command definitions do not yet exist.

- [ ] **Step 4: Implement the minimal command shell.**

  Keep `main.rs` limited to process argument collection, current-directory capture, and delegation to `run`. Keep dispatch injectable for tests and avoid process-global registries.

- [ ] **Step 5: Run the test and the real binary.**

  Run `cargo test --test cli_help`, then run `cargo run -- --help`. Expected signal: both succeed and no files beyond Cargo build output are created in a supplied temporary project root.

- [ ] **Step 6: Review checkpoint.**

  Confirm the application itself runs before adding parser or generator machinery. If Git has been initialized by the user, stage only Task 1 files and commit with `feat: add runnable fabric cli shell`; otherwise do not initialize Git.

---

### Task 2: Add strict versioned YAML/JSON project specifications

**Outcome:** `fabric validate` parses architectural intent strictly and proves YAML/JSON semantic equivalence without consulting a pack or writing files.

**Files:**

- Create: `src/spec/mod.rs`
- Create: `src/spec/model.rs`
- Create: `src/spec/parser.rs`
- Modify: `src/lib.rs`
- Modify: `src/cli.rs`
- Modify: `src/diagnostic.rs`
- Create: `tests/fixtures/specs/golden.yaml`
- Create: `tests/fixtures/specs/golden.json`
- Create: `tests/fixtures/specs/unknown-field.yaml`
- Create: `tests/fixtures/specs/invalid-name.yaml`
- Create: `tests/spec_formats.rs`

**Interfaces:**

- Consumes: `run`, `OutputFormat`, CLI diagnostics from Task 1
- Produces: `ProjectSpec`, `SpecVersion`, `SpecFormat`, and strict nested intent models
- Produces: `SpecParser::parse(bytes, format) -> ProjectSpec`

- [ ] **Step 1: Write failing format-equivalence tests.**

  Describe the same golden intent in YAML and JSON. Assert equal typed models, equal normalized representations, exact schema-version recognition, rejection of unknown fields, rejection of ambiguous or invalid names, and diagnostics containing the precise specification path.

- [ ] **Step 2: Run the focused tests and observe failure.**

  Run `cargo test --test spec_formats`. Expected signal: specification types and parser are absent.

- [ ] **Step 3: Implement the minimal v1 specification model.**

  Include only the approved identity, target, HTTP service shape, SQLite persistence, lifecycle, observability, security posture, synthetic data policy, user extension, generation policy, and pack-request fields. Deny unknown fields at every nested level.

- [ ] **Step 4: Implement strict parser selection.**

  Select format from the canonical filename or explicit CLI format, never by permissive fallback after a parse error. Convert both formats into the same typed model and stable diagnostic representation.

- [ ] **Step 5: Wire the parsing phase into `validate`.**

  At this checkpoint, a syntactically valid spec reports parse success while later phases report that resolution is not yet available. Invalid input exits non-zero without writing.

- [ ] **Step 6: Run focused and CLI tests.**

  Run `cargo test --test spec_formats --test cli_help`. Expected signal: all pass.

- [ ] **Step 7: Review checkpoint.**

  Verify no architecture choice is hidden in parser code. If Git is available, commit Task 2 files with `feat: parse strict project specifications`.

---

### Task 3: Resolve the embedded Rust HTTP profile through lock and policy

**Outcome:** A valid spec and authoritative lock resolve deterministically into a fully explicit project model with explainable provenance.

**Files:**

- Create: `src/canonical.rs`
- Create: `src/lockfile.rs`
- Create: `src/provenance.rs`
- Create: `src/policy/mod.rs`
- Create: `src/policy/rules.rs`
- Create: `src/pack/mod.rs`
- Create: `src/pack/rust_http.rs`
- Create: `src/resolve.rs`
- Modify: `src/lib.rs`
- Modify: `src/cli.rs`
- Modify: `src/diagnostic.rs`
- Create: `tests/fixtures/specs/invalid-policy.yaml`
- Create: `tests/resolution.rs`

**Interfaces:**

- Consumes: `ProjectSpec` and diagnostics
- Produces: `ProjectLock`, `Pack`, `PackProfile`, `PolicyEngine`, `PolicyReport`, `ResolvedProject`, `ResolvedValue`, and `Provenance`
- Produces: canonical serialization and SHA-256 digest operations used by every later stage

- [ ] **Step 1: Write failing policy, lock, and provenance tests.**

  Assert stable canonical digests, deterministic rule ordering, rejection of an unsupported language/shape/datastore/security combination, rejection of incompatible or stale locks, no silent fallback, explicit resolved defaults, and a provenance chain for representative framework, bind, telemetry, and persistence decisions.

- [ ] **Step 2: Run focused tests and observe failure.**

  Run `cargo test --test resolution`. Expected signal: pack, policy, lock, and resolver interfaces do not exist.

- [ ] **Step 3: Implement canonical serialization and digest rules.**

  Use stable field and map ordering, normalized path separators for model identities, and lowercase hexadecimal SHA-256 output. Exclude clocks, random values, absolute host paths, and runtime evidence.

- [ ] **Step 4: Select candidate generated-stack dependencies and implement the embedded pack declaration.**

  Consult current official project documentation, select mutually compatible exact Axum, Tokio, Tower, SQLx-SQLite, tracing, and OpenTelemetry versions, and record concise selection reasons. Declare only that profile. Keep dependency coordinates as explicit pack data and keep templates out of architecture selection. These are candidate locked selections until Task 7 proves them by compiling and running generated output.

- [ ] **Step 5: Implement first-slice policy rules.**

  Give every rule a stable ID. Cover the supported profile, loopback-first posture, synthetic non-PII probe, secret references, no-network telemetry default, one service/one datastore shape, and unsupported-combination failures.

- [ ] **Step 6: Implement authoritative locked resolution.**

  Resolve spec intent only through compatible locked selections and the embedded pack. Make every convenience default explicit and provenance-bearing. Reject normal resolution when a lock refresh is required.

- [ ] **Step 7: Complete `validate`.**

  `fabric validate` must now execute parser, policy, and locked resolution without destination writes and support equivalent human and JSON diagnostic output.

- [ ] **Step 8: Run focused and accumulated tests.**

  Run `cargo test --test resolution --test spec_formats --test cli_help`, then run `cargo run -- validate` inside a disposable root containing the golden spec and compatible lock fixture.

- [ ] **Step 9: Review checkpoint.**

  Confirm there is no mutable global registry and no wall-clock value in resolved output. If Git is available, commit with `feat: resolve locked rust http architecture`.

---

### Task 4: Produce complete deterministic plans without writing

**Outcome:** `fabric plan` returns every path, ownership class, digest, and action in stable order while leaving the destination unchanged.

**Files:**

- Create: `src/manifest.rs`
- Create: `src/receipt.rs`
- Create: `src/plan/mod.rs`
- Create: `src/plan/model.rs`
- Create: `src/plan/path.rs`
- Create: `src/plan/diff.rs`
- Modify: `src/pack/mod.rs`
- Modify: `src/pack/rust_http.rs`
- Modify: `src/lib.rs`
- Modify: `src/cli.rs`
- Modify: `src/diagnostic.rs`
- Create: `tests/support/mod.rs`
- Create: `tests/planning.rs`

**Interfaces:**

- Consumes: `ResolvedProject`, `PackProfile`, canonical digests, optional prior `Manifest`, and a read-only root snapshot
- Produces: `Ownership::{Managed, UserSeed, Metadata, RuntimeState}`
- Produces: `VirtualFile`, ordered `PlannedAction`, `GenerationPlan`, `Manifest`, and deterministic `GenerationReceipt`

- [ ] **Step 1: Write failing planning tests.**

  Assert complete create plans for an initialized-but-not-generated root, zero filesystem mutation, stable action order, stable plan digest, separate managed/user-seed classifications, complete verification actions, and identical plans across repeated runs with identical inputs.

- [ ] **Step 2: Write failing path-safety unit cases.**

  Cover absolute paths, parent traversal, separator aliases, duplicate normalized paths, case-folded duplicates, Windows device names, alternate data streams, and roots that do not match manifest identity.

- [ ] **Step 3: Run focused tests and observe failure.**

  Run `cargo test --test planning`. Expected signal: planner and manifest models are absent.

- [ ] **Step 4: Implement the virtual tree and ownership model.**

  Require every pack asset to produce exactly one normalized path and one ownership class. Make duplicate insertion an error rather than last-write-wins behavior.

- [ ] **Step 5: Implement plan diff semantics.**

  Produce explicit create, replace, delete, preserve, metadata, and verification actions. Detect managed drift before returning an executable plan. Permit user-seed creation only when absent and preserve it afterward.

- [ ] **Step 6: Implement deterministic manifest and receipt construction.**

  Manifest identity must bind to the canonical root without serializing an environment-specific absolute path into committed deterministic output. Receipt content must be derived only from spec, lock, resolved model, plan, and output digests.

- [ ] **Step 7: Wire `fabric plan`.**

  Support human summaries and a full structured JSON plan. Capture a before/after tree digest in the integration test to prove planning writes nothing.

- [ ] **Step 8: Run focused and accumulated tests.**

  Run `cargo test --test planning --test resolution --test spec_formats` and a real `cargo run -- plan --format json` invocation in the disposable fixture root.

- [ ] **Step 9: Review checkpoint.**

  Confirm that templates still cannot choose architecture and that no pack code has destination-write access. If Git is available, commit with `feat: plan deterministic project output`.

---

### Task 5: Apply plans through one transactional emitter

**Outcome:** Fabric can stage and commit a planned initialized state, roll back ordinary failures, and block mutation when interrupted recovery is unresolved.

**Files:**

- Create: `src/emit/mod.rs`
- Create: `src/emit/transaction.rs`
- Create: `src/emit/recovery.rs`
- Modify: `src/lib.rs`
- Modify: `src/diagnostic.rs`
- Create: `tests/emission.rs`

**Interfaces:**

- Consumes: fully validated `GenerationPlan` and destination root
- Produces: `Emitter::apply(plan, root) -> EmitReceipt`
- Produces: `RecoveryManager::inspect` and `RecoveryManager::recover`
- Produces: fault-injection seam available only to tests

- [ ] **Step 1: Write failing transaction tests.**

  Assert same-volume sibling staging, pre-commit staged digest validation, successful commit, exact rollback after injected failures at each visible-write boundary, refusal to apply a plan whose root snapshot changed, and cleanup only after receipt confirmation.

- [ ] **Step 2: Write failing recovery tests.**

  Construct representative interrupted journal states and assert that every mutating command is blocked until recovery returns the root to either the complete prior state or the complete new state.

- [ ] **Step 3: Run focused tests and observe failure.**

  Run `cargo test --test emission`. Expected signal: emitter interfaces are absent.

- [ ] **Step 4: Implement staging and journal records.**

  Derive transaction identity from deterministic plan/root facts rather than generated output content. Keep staging and rollback material outside the destination on the same volume. Store enough journal state for idempotent recovery.

- [ ] **Step 5: Implement commit and rollback.**

  Use atomic renames where Windows permits, preserve originals until all new digests are confirmed, and return an `EMIT` diagnostic containing the failed operation and rollback outcome without leaking host-sensitive values.

- [ ] **Step 6: Implement recovery gating.**

  Inspect recovery state before every mutating command. Make repeated recovery safe and deterministic.

- [ ] **Step 7: Run focused tests under fault injection.**

  Run `cargo test --test emission`. Expected signal: all visible failure points restore the prior digest state and interrupted journals recover idempotently.

- [ ] **Step 8: Review checkpoint.**

  Confirm the emitter is the sole destination-write path. If Git is available, commit with `feat: emit plans transactionally`.

---

### Task 6: Initialize a governed project through the compiler pipeline

**Outcome:** `fabric init --profile rust-http-sqlite` performs the first complete product operation in an empty directory and establishes spec, lock, manifest, and receipt ownership.

**Files:**

- Modify: `src/cli.rs`
- Modify: `src/lib.rs`
- Modify: `src/pack/rust_http.rs`
- Modify: `src/plan/mod.rs`
- Modify: `src/manifest.rs`
- Modify: `src/receipt.rs`
- Modify: `src/emit/mod.rs`
- Create: `tests/init_command.rs`

**Interfaces:**

- Consumes: parser-independent profile defaults, resolver, planner, and emitter
- Produces: initialized `fabric.yaml`, `fabric.lock`, `.fabric/manifest.json`, and `.fabric/receipt.json`

- [ ] **Step 1: Write failing initialization tests.**

  Assert success only in an empty root, canonical YAML output, a compatible authoritative lock, user ownership for the spec, managed ownership for lock/metadata, deterministic repeated fixture bytes, and zero mutation for non-empty/unmanaged roots.

- [ ] **Step 2: Run the focused test and observe failure.**

  Run `cargo test --test init_command`. Expected signal: `init` does not yet dispatch through planning and emission.

- [ ] **Step 3: Implement initialization as a real compiler transaction.**

  Build an initialization plan from the selected embedded profile, then apply it only through the emitter. Do not create a special direct-write shortcut.

- [ ] **Step 4: Validate initialized artifacts immediately.**

  After commit, re-read the spec, lock, manifest, and receipt through their normal parsers and confirm all recorded digests. Treat failure as an emitter failure with rollback.

- [ ] **Step 5: Run focused and accumulated tests.**

  Run `cargo test --test init_command --test emission --test planning`, then run the real binary in a new temporary directory and invoke `init`, `validate`, and `plan`.

- [ ] **Step 6: Review checkpoint.**

  Confirm Fabric now runs and completes one real governed operation, while no application source exists yet. If Git is available, commit with `feat: initialize governed fabric projects`.

---

### Task 7: Generate and manually run the first Rust HTTP service

**Outcome:** The compiler generates one real Rust/Axum/SQLite service, and that generated binary builds, migrates, starts, answers health plus create/read requests, and shuts down before any later hardening work.

**Files:**

- Create: `assets/rust-http/Cargo.toml.j2`
- Create: `assets/rust-http/src/main.rs.j2`
- Create: `assets/rust-http/src/fabric_generated/mod.rs.j2`
- Create: `assets/rust-http/src/fabric_generated/config.rs.j2`
- Create: `assets/rust-http/src/fabric_generated/database.rs.j2`
- Create: `assets/rust-http/src/fabric_generated/telemetry.rs.j2`
- Create: `assets/rust-http/src/fabric_generated/lifecycle.rs.j2`
- Create: `assets/rust-http/src/fabric_generated/http.rs.j2`
- Create: `assets/rust-http/src/fabric_generated/probe.rs.j2`
- Create: `assets/rust-http/src/app/mod.rs.seed`
- Create: `assets/rust-http/migrations/0001_fabric_probe.sql`
- Modify: `src/pack/mod.rs`
- Modify: `src/pack/rust_http.rs`
- Modify: `src/plan/mod.rs`
- Modify: `src/cli.rs`
- Create: `tests/generate_command.rs`

**Interfaces:**

- Consumes: `ResolvedProject`, locked dependency coordinates, strict renderer, planner, and emitter
- Produces: the generated `fabric_generated` runtime and versioned user-owned `app` extension seam
- Produces: probe-mode configuration for loopback address `:0`, disposable database URL, and atomic readiness artifact path

- [ ] **Step 1: Re-verify the locked generated stack and select the strict renderer.**

  Re-check the Task 3 candidate versions against current official API and compatibility documentation, then select a maintained strict deterministic renderer from its official documentation. Correct locked dependency coordinates only when the evidence requires it, and regenerate all affected fixtures before proceeding. Do not add a Rust toolchain pin or formatter gate.

- [ ] **Step 2: Write the failing generation test.**

  Initialize a temporary project, run `generate`, assert the complete expected managed/user-owned tree, parse the generated manifest, and verify that every emitted byte matches the planned digest.

- [ ] **Step 3: Run the focused test and observe failure.**

  Run `cargo test --test generate_command`. Expected signal: pack assets and rendering are absent.

- [ ] **Step 4: Add the minimum generated service assets.**

  Implement only strict runtime configuration, SQLite pool/migrations, local/no-network telemetry, liveness, database readiness, verification-only synthetic create/read routes, a consistent sanitized problem response, readiness artifact v1, the versioned `app::routes() -> Router<AppState>` composition seam, explicit unauthenticated loopback-only posture, and graceful shutdown.

- [ ] **Step 5: Render assets only from the resolved model.**

  Enable strict undefined-variable behavior. Fail planning if an asset references a missing value. Classify `src/app/mod.rs` as a user seed and all runtime adapters as managed.

- [ ] **Step 6: Complete `fabric generate`.**

  Recompute the locked plan, confirm the destination snapshot still matches, apply it through the emitter, and write deterministic manifest/receipt metadata.

- [ ] **Step 7: Build the generated service.**

  From the generated temporary project, run `cargo build`. Expected signal: the real generated binary compiles with the locked dependencies.

- [ ] **Step 8: Manually exercise the real service before adding verifier machinery.**

  Start the generated binary with a disposable SQLite URL, loopback port zero, verification mode, and readiness artifact. Use a real HTTP client to check liveness/readiness, create a synthetic record, read it back, then request graceful shutdown. Record the exact observed result in the task checkpoint; do not substitute tests or formatting checks for this run.

- [ ] **Step 9: Fix only failures found on this real path and repeat it.**

  The task is incomplete until the generated binary genuinely performs the full lifecycle. Do not begin Task 8 while any part remains source-inspected or compile-only.

- [ ] **Step 10: Run accumulated compiler tests.**

  Run `cargo test --test generate_command --test init_command --test planning --test emission` after the real path succeeds.

- [ ] **Step 11: Review checkpoint.**

  Confirm the first working application exists and runs. If Git is available, commit with `feat: generate runnable rust http service`.

---

### Task 8: Automate the proven lifecycle in `fabric check`

**Outcome:** Fabric itself builds, starts, probes, and stops the generated application with bounded cleanup and factual evidence.

**Files:**

- Create: `src/verify/mod.rs`
- Create: `src/verify/process.rs`
- Create: `src/verify/probe.rs`
- Create: `src/verify/evidence.rs`
- Modify: `src/cli.rs`
- Modify: `src/lib.rs`
- Modify: `src/diagnostic.rs`
- Modify: `tests/support/mod.rs`
- Create: `tests/check_command.rs`

**Interfaces:**

- Consumes: verified manifest, lock, embedded pack build/run/probe recipes, and generated root
- Produces: `Verifier::check(root, manifest, lock, pack) -> CheckEvidence`
- Produces: `.fabric/state/last-check.json` without changing managed source or deterministic metadata

- [ ] **Step 1: Resolve verifier-only runtime dependencies.**

  Consult current official documentation and add only the blocking HTTP client, structured process-control, and Windows process-tree containment dependencies required to automate the already-proven path. Use a Windows Job Object or equivalent supported mechanism for bounded descendant cleanup; do not rely on killing only the immediate child.

- [ ] **Step 2: Write the failing real-lifecycle test.**

  Generate a project, invoke `fabric check`, and assert successful build, migration, readiness artifact, health, create/read probe, graceful shutdown, and factual runtime evidence containing the observed compiler and dependency/tool versions.

- [ ] **Step 3: Write failing bounded-failure tests.**

  Cover build failure, startup timeout, malformed readiness artifact, request timeout, failed create/read comparison, child crash, shutdown timeout, and secret-like output. Assert child cleanup and redacted `VERIFY` diagnostics in every case.

- [ ] **Step 4: Run the focused test and observe failure.**

  Run `cargo test --test check_command`. Expected signal: verifier modules are absent.

- [ ] **Step 5: Implement structured process execution.**

  Use executable-plus-argument arrays and explicit environment maps, never concatenated shell strings. Capture bounded stdout/stderr, kill the full child process tree on failure, and enforce separate build/start/request/shutdown deadlines.

- [ ] **Step 6: Implement the readiness and HTTP probe sequence.**

  Wait for the atomic readiness artifact, validate its schema and loopback address, then execute liveness, readiness, synthetic create, synthetic read, and equality checks in order.

- [ ] **Step 7: Implement sanitized runtime evidence.**

  Record what was actually executed and observed, including timestamps and tool versions, only under mutable runtime state. Redact secret values and environment-sensitive paths. Never update manifest or generation receipt from verification.

- [ ] **Step 8: Run the focused lifecycle repeatedly.**

  Run `cargo test --test check_command` at least twice to expose port, process, or cleanup races. Then invoke the real CLI sequence `init`, `validate`, `plan`, `generate`, and `check` in a fresh temporary root.

- [ ] **Step 9: Review checkpoint.**

  Confirm `fabric check` automates the already-proven manual path and that compile-only status is never labeled verified. If Git is available, commit with `feat: verify generated service end to end`.

---

### Task 9: Enforce repeatability, ownership, drift, and safe deletion

**Outcome:** Repeated generation is byte-stable, user-owned files survive, managed edits block mutation, and obsolete managed files are deleted only when unchanged.

**Files:**

- Modify: `src/manifest.rs`
- Modify: `src/plan/diff.rs`
- Modify: `src/plan/model.rs`
- Modify: `src/emit/mod.rs`
- Modify: `src/diagnostic.rs`
- Modify: `tests/support/mod.rs`
- Create: `tests/ownership.rs`
- Extend: `tests/generate_command.rs`

**Interfaces:**

- Consumes: prior manifest and fresh root snapshot
- Produces: stable no-op plan, `DRIFT` diagnostics, safe managed delete actions, permanent user-seed preservation

- [ ] **Step 1: Write failing repeat-generation tests.**

  Assert zero managed operations after successful generation and identical managed-file, manifest, receipt, and plan digests after a second generation.

- [ ] **Step 2: Write failing ownership tests.**

  Modify the user-owned app seed and assert byte-for-byte preservation. Modify a managed source file and assert planning fails before staging. Remove or rename a pack-managed asset in a controlled test pack and assert deletion occurs only when the old digest still matches.

- [ ] **Step 3: Run focused tests and observe failure.**

  Run `cargo test --test ownership --test generate_command`. Expected signal: at least one repeat, drift, seed, or deletion rule is incomplete.

- [ ] **Step 4: Complete manifest diff semantics.**

  Distinguish absent seed, present user-owned seed, unchanged managed file, changed managed file, obsolete unchanged managed file, obsolete changed managed file, and unmanaged collision as separate exhaustive states.

- [ ] **Step 5: Guarantee deterministic metadata on no-op generation.**

  Do not rewrite deterministic files when their bytes already match. Ensure the receipt has no invocation count, clock, random transaction ID, or absolute environment path.

- [ ] **Step 6: Run focused and full lifecycle tests.**

  Run `cargo test --test ownership --test generate_command --test check_command`, then repeat `plan`, `generate`, and `check` in one real generated project.

- [ ] **Step 7: Review checkpoint.**

  Confirm user content cannot become generator input and there is still no force-overwrite option. If Git is available, commit with `feat: enforce generated file ownership`.

---

### Task 10: Add explicit lock refresh and causal explanations

**Outcome:** Ordinary commands honor the committed lock, intentional upgrades are fully previewable, and users can trace every resolved decision or generated path.

**Files:**

- Create: `src/explain.rs`
- Modify: `src/lockfile.rs`
- Modify: `src/resolve.rs`
- Modify: `src/provenance.rs`
- Modify: `src/plan/model.rs`
- Modify: `src/cli.rs`
- Modify: `src/lib.rs`
- Create: `tests/lock_refresh.rs`

**Interfaces:**

- Consumes: current spec, current lock, embedded pack, resolved model, and generation plan
- Produces: lock-refresh preview embedded in `GenerationPlan`
- Produces: `Explainer::explain(query, resolved, plan) -> Explanation`

- [ ] **Step 1: Write failing ordinary-lock tests.**

  Assert that normal `validate`, `plan`, and `generate` reject a spec/pack combination requiring lock changes and never update the lock implicitly.

- [ ] **Step 2: Write failing refresh tests.**

  Use a controlled newer embedded-pack fixture. Assert `plan --update-lock` shows exact lock and generated-file deltas without writing, while `generate --update-lock` applies both through one transaction.

- [ ] **Step 3: Write failing explanation tests.**

  Query representative framework, database, loopback, telemetry, generated path, and user-seed decisions. Assert the ordered chain identifies explicit input, profile default, pack declaration, lock selection, policy rule, and asset where applicable.

- [ ] **Step 4: Run the focused test and observe failure.**

  Run `cargo test --test lock_refresh`. Expected signal: explicit refresh and explainer behavior are absent.

- [ ] **Step 5: Implement explicit refresh planning and application.**

  Keep normal and refresh resolution paths distinct. Include the proposed lock bytes and digest in the same plan as all generated changes. Apply only through the emitter.

- [ ] **Step 6: Implement explanation lookup.**

  Support exact resolved-model paths and exact generated paths. Reject ambiguous or missing queries with stable diagnostics and nearest valid candidates.

- [ ] **Step 7: Run focused and accumulated tests.**

  Run `cargo test --test lock_refresh --test resolution --test planning --test emission` and manually inspect both human and JSON explanation output.

- [ ] **Step 8: Review checkpoint.**

  Confirm no mutable `latest` resolution occurs in ordinary commands. If Git is available, commit with `feat: explain and review lock updates`.

---

### Task 11: Complete Windows path and recovery hardening

**Outcome:** Representative Windows alias, reparse-point, collision, and crash cases fail closed without changing the governed project.

**Files:**

- Modify: `src/plan/path.rs`
- Modify: `src/plan/diff.rs`
- Modify: `src/emit/transaction.rs`
- Modify: `src/emit/recovery.rs`
- Modify: `src/diagnostic.rs`
- Create: `tests/windows_safety.rs`
- Extend: `tests/emission.rs`

**Interfaces:**

- Consumes: raw pack paths, destination root, filesystem metadata, and transaction journal
- Produces: one canonical collision key per output path and idempotent recovery outcome

- [ ] **Step 1: Write failing Windows path matrix tests.**

  Cover reserved device names with extensions, trailing dot/space aliases, mixed separators, drive-qualified and UNC-like forms, alternate data streams, case-folded duplicates, parent traversal, and normalization collisions.

- [ ] **Step 2: Write failing junction/reparse tests.**

  Place a junction or symlink at a managed ancestor and assert planning fails before rendering or staging. Confirm unrelated user-owned content outside managed paths is not traversed.

- [ ] **Step 3: Write failing crash-state recovery tests.**

  Exercise journal states before backup, after partial backup, after partial replacement, after full replacement but before receipt, and during cleanup. Assert recovery is idempotent and never accepts mixed managed generations.

- [ ] **Step 4: Run focused tests and observe failure.**

  Run `cargo test --test windows_safety --test emission`. Expected signal: at least one alias, reparse, or crash state is not yet handled.

- [ ] **Step 5: Complete canonical path collision rules.**

  Keep destination filesystem checks separate from language-neutral virtual paths. Inspect Windows reparse metadata through supported filesystem or Windows APIs rather than string heuristics. Report both conflicting original paths and the normalized collision key.

- [ ] **Step 6: Complete recovery state transitions.**

  Persist every transition needed for idempotence, verify digests before deciding forward-versus-rollback recovery, and block all mutation while outcome is ambiguous.

- [ ] **Step 7: Run focused tests and the real golden path.**

  Run `cargo test --test windows_safety --test emission`, then repeat the actual generated service lifecycle to ensure hardening did not break the product path.

- [ ] **Step 8: Review checkpoint.**

  Confirm path and recovery diagnostics contain actionable targets without exposing unrelated absolute paths. If Git is available, commit with `fix: fail closed on windows path hazards`.

---

### Task 12: Execute the complete Windows acceptance chain

**Outcome:** The first slice meets every design-spec acceptance criterion through real execution and has an honest evidence boundary.

**Files:**

- Create: `tests/acceptance.rs`
- Modify only if a real acceptance failure requires a focused correction: files owned by the failing earlier task

**Interfaces:**

- Consumes: the complete Fabric CLI and a fresh empty temporary root
- Produces: one automated acceptance result plus the real `.fabric/state/last-check.json` evidence from the generated project

- [ ] **Step 1: Write the failing full-chain acceptance test.**

  Execute `init`, YAML validation, equivalent JSON normalization, non-mutating plan, generation, check, no-op second plan, byte-stable second generation, user-seed preservation, managed-drift refusal, unsafe-path refusal, invalid-policy refusal, and injected commit rollback.

- [ ] **Step 2: Run the acceptance test and observe the first genuine gap.**

  Run `cargo test --test acceptance -- --nocapture`. If it fails, the signal must identify a concrete unmet acceptance criterion rather than a missing broad scaffold. If it already passes, do not manufacture a failure; proceed to the independent real CLI chain.

- [ ] **Step 3: Fix one acceptance failure at a time in its owning module.**

  For each failure, add or refine the narrow focused test in the earlier task’s test file, make the minimum correction, pass that focused test, then rerun the acceptance test. Do not add CI, packaging, formatter gates, toolchain pins, release metadata, or unrelated refactoring.

- [ ] **Step 4: Run the real CLI chain outside the test harness.**

  In a newly created temporary directory, invoke the built Fabric binary through `init`, `validate`, `plan`, `generate`, `check`, second `plan`, and second `generate`. Confirm the generated HTTP service actually performs migration, health, synthetic create/read, and graceful shutdown.

- [ ] **Step 5: Verify the evidence boundary.**

  Confirm deterministic manifest/receipt bytes contain no timestamps or host paths, runtime evidence contains observed versions and timestamps, failures are redacted, and only executed behavior is labeled verified.

- [ ] **Step 6: Run the complete local test suite only after the real path passes.**

  Run `cargo test`. This supports the successful application run and does not replace it.

- [ ] **Step 7: Record unresolved environmental limits honestly.**

  If an external tool or behavior cannot run, provide the built binary and exact human command needed, and mark that behavior unverified. Do not substitute CI or packaging.

- [ ] **Step 8: Final review checkpoint.**

  Compare every result with Section 14 of the design specification. If Git is available, commit the acceptance test and any focused corrections with `test: prove fabric golden path`; otherwise do not initialize Git.

---

## Requirement-to-task traceability

| Design requirement | Owning task(s) |
|---|---|
| Standalone runnable CLI | 1 |
| Strict YAML/JSON typed specification | 2 |
| Embedded Rust pack, policy, lock, provenance | 3 |
| Non-mutating deterministic plan | 4 |
| Whole-file ownership and manifest | 4, 9 |
| Transactional emission and recovery | 5, 11 |
| Empty-root initialization | 6 |
| Generated Axum/SQLite/telemetry service | 7 |
| Real build/start/migrate/HTTP/shutdown verification | 7, 8 |
| Runtime evidence separated from deterministic output | 8, 12 |
| Repeat generation and managed drift | 9 |
| Explicit lock refresh and `explain` | 10 |
| Windows collision, device-name, traversal, junction safety | 4, 11 |
| Full acceptance and honest verification claims | 12 |
| Deferred CI, packaging, toolchain pin, formatter gate, additional platforms | Global constraints, 12 |

## Execution stop condition

This plan ends with a locally run Windows application and factual runtime evidence. It does not authorize or include CI, packaging, releases, additional languages or protocols, TUI work, ModernLink integration, full PII policy, or Linux claims.

Because the user explicitly froze implementation, do not offer or begin an execution mode after writing this document. Execution can be discussed only after a later explicit announcement lifting that freeze.
