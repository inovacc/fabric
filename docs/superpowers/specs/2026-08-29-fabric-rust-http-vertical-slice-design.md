# Fabric Rust HTTP Vertical Slice — Design Specification

**Date:** 2026-08-29  
**Status:** Design approved; implementation is not authorized  
**Scope:** Standalone Fabric compiler core plus one Windows-proven Rust/Axum/SQLite generated service

## 1. Purpose

Fabric is a deterministic project architecture compiler. It accepts a versioned architectural specification, resolves that intent against a pinned language pack and policy rules, plans every resulting operation before mutation, emits only files it owns, and verifies the generated application by running it.

The first slice exists to prove one complete path:

1. Run the Fabric CLI.
2. Initialize and validate a project specification.
3. Produce a deterministic, non-mutating generation plan.
4. Generate a Rust HTTP service transactionally.
5. Build and start the generated service.
6. Apply SQLite migrations.
7. Complete real health and database-backed create/read HTTP probes.
8. Shut the service down cleanly.
9. Repeat generation without a managed diff.

This specification does not authorize implementation. It records the approved product and architecture decisions for a later implementation plan.

## 2. Approved product boundaries

### 2.1 Standalone product

Fabric v1 is a standalone CLI and compiler rooted in its own repository. ModernLink may inform its design and may integrate through a future explicit contract, but Fabric does not depend on ModernLink at build time or runtime.

### 2.2 Safe destination policy

Fabric may initialize only an empty directory. After initialization, it may operate only on a directory carrying a valid Fabric ownership manifest for that exact project root.

Fabric v1 does not adopt arbitrary existing projects and has no force-overwrite mode.

### 2.3 Architecture, not business-domain generation

The project specification describes architecture and operational capabilities. It does not describe domain entities, business rules, or general-purpose CRUD models.

The generated golden service contains one fixed synthetic, non-PII record solely to prove the runtime stack. That probe is not presented as an application domain.

### 2.4 Whole-file ownership

Every path has exactly one owner:

- Fabric-managed files may be replaced or removed only when their current digest matches the prior manifest.
- User-owned seed files are created only when absent and are never rewritten or deleted by Fabric.
- Fabric does not merge generated blocks into user files.
- Users do not edit Fabric-managed files as an extension mechanism.

### 2.5 Reproducibility lock

`fabric.lock` is committed and authoritative. Ordinary planning and generation honor it. Pack or dependency changes require an explicit lock-refresh operation whose full effect is visible in a non-mutating plan before application.

### 2.6 First pack delivery

The first Rust pack is embedded, versioned, and source-controlled within the Fabric binary. It implements the same conceptual pack boundary intended for later external packs, but v1 includes no plugin loader or separate pack distribution system.

### 2.7 Specification formats

YAML is the documented human-authoring format. Equivalent JSON input is accepted. Both formats map into the same strict typed model, reject unknown fields, and normalize identically.

### 2.8 Golden stack and topology

The first generated application is one Rust binary crate using:

- Axum for HTTP routing;
- Tokio for asynchronous execution;
- Tower-compatible middleware;
- SQLx with SQLite and migrations;
- tracing and OpenTelemetry integration;
- one local/no-network telemetry default.

Exact compatible versions are implementation-time resolution facts. They must be verified against current official sources and pinned in `fabric.lock`; no mutable `latest` selection is allowed after resolution.

### 2.9 User extension surface

Fabric owns bootstrap and runtime adapters. It seeds a versioned user-owned `src/app/` extension surface once. Later generations preserve that surface byte-for-byte.

An incompatible extension-contract upgrade must fail with migration guidance. Fabric does not rewrite user code to satisfy a new contract.

### 2.10 First platform proof

The first slice must run successfully on Windows in the available environment. Core path, process, signal, and transaction abstractions must remain portable. Linux runtime parity is the next milestone and is not claimed by this slice.

## 3. Architectural approach

Fabric uses an immutable compiler pipeline:

```text
ProjectSpec + fabric.lock + embedded Rust pack
                      |
                      v
SpecParser -> PolicyEngine -> Resolver -> Planner -> Emitter -> Verifier
                                      |          |          |
                               resolved model   staged     factual
                               + provenance      commit      receipt
```

The initial implementation remains one CLI crate with focused modules. A module or crate is created only when the golden path exercises it; empty architectural placeholders are forbidden.

### 3.1 `SpecParser`

Responsibilities:

- parse versioned YAML or JSON;
- reject unknown, duplicate, ambiguous, or invalid fields;
- normalize equivalent syntax into one typed `ProjectSpec`;
- report errors with stable IDs and exact specification paths.

The parser performs no architecture selection and no destination writes.

### 3.2 `PolicyEngine`

Responsibilities:

- evaluate pure deterministic rules;
- identify every rule by a stable ID;
- report incompatible or prohibited combinations with actionable guidance;
- enforce the first slice's narrow safety posture.

The policy engine performs no rendering, process execution, or destination writes.

### 3.3 `Resolver`

Responsibilities:

- combine explicit intent, compatible locked selections, pack declarations, and policy results;
- produce a fully explicit immutable `ResolvedProject`;
- attach provenance to every default and selection;
- reject unsupported capabilities instead of silently substituting an alternative.

The resolved model is the sole architectural input to planning.

### 3.4 `Pack`

The embedded Rust pack declares:

- supported specification versions and capabilities;
- capability constraints;
- dependency and asset selections;
- compatibility rules;
- ownership classifications;
- formatter, build, migration, run, and probe recipes;
- templates and static assets.

A pack cannot write to the destination. A template receives an already-resolved model and cannot select frameworks, architecture, security posture, or defaults.

### 3.5 `Planner`

Responsibilities:

- render the resolved model into an in-memory virtual tree;
- normalize and validate every path;
- classify every path by ownership;
- calculate content and operation digests;
- compare planned managed output with the prior manifest and current destination;
- produce every create, replace, delete, preserve, metadata, lock, and verification action before mutation.

Planning performs no destination writes.

### 3.6 `Emitter`

The emitter is the only component with destination-write authority. It validates the finalized plan, stages all new managed content outside the destination on the same volume, applies a journaled commit, and rolls back ordinary failures.

Packs, templates, policies, and verification recipes cannot bypass the emitter.

### 3.7 `Verifier`

Responsibilities:

- confirm managed-file digests;
- execute pack-declared build, migration, run, protocol, and shutdown steps;
- distinguish declared or planned facts from runtime-verified facts;
- record tool versions, observations, and sanitized failures outside deterministic generation state.

Compile-only success is insufficient.

## 4. Commands and lifecycle

Fabric operates from the generated project root.

### 4.1 `fabric init --profile rust-http-sqlite`

- Accepts only an empty destination.
- Creates the canonical YAML specification, initial pinned lock, initial ownership manifest, and deterministic initialization receipt through the planner/emitter transaction.
- Marks the specification as user-owned and the lock/metadata as Fabric-managed.
- Does not generate application source.

### 4.2 `fabric validate`

- Parses the selected YAML or JSON specification.
- Validates schema, lock compatibility, capability rules, and destination identity.
- Performs no writes.

### 4.3 `fabric plan`

- Uses the committed lock without refreshing selections.
- Produces the complete normalized model and ordered operation plan.
- Performs no writes.

### 4.4 `fabric plan --update-lock`

- Explicitly resolves permitted newer pack or dependency selections.
- Shows the lock delta and every resulting generated-file operation together.
- Performs no writes.

### 4.5 `fabric generate`

- Recomputes and validates the locked plan.
- Rejects unresolved lock drift or destination drift.
- Applies the plan through the transactional emitter.

### 4.6 `fabric generate --update-lock`

- Explicitly applies a reviewed lock refresh and all resulting generated-file changes in one transaction.
- Does not make an implicit upgrade decision.

### 4.7 `fabric check`

- Verifies managed digests.
- Builds and runs the generated application.
- Executes the real database-backed HTTP lifecycle described in this specification.
- Writes only mutable runtime evidence, never managed source.

### 4.8 `fabric explain <decision-or-path>`

Reports the complete causal chain for a resolved value or generated path:

- explicit user field, if present;
- profile default;
- pack declaration;
- locked selection;
- applicable policy rule;
- template or asset responsible for a generated path.

## 5. Project artifacts

### 5.1 `fabric.yaml` or `fabric.json`

Exactly one canonical project specification is active. `init` creates YAML. The specification is user-owned architectural intent.

### 5.2 `fabric.lock`

The lock is Fabric-managed and committed. It pins:

- exact pack and asset versions;
- selected framework and dependency versions;
- compatibility decisions;
- supported specification-schema version;
- build, migration, run, and probe recipes;
- generated/user ownership contract version;
- supported Rust runtime and edition constraints.

The exact Rust compiler used by `fabric check` is recorded as runtime evidence. An enforced toolchain pin and formatter gate are deferred until after the first generated application has run successfully.

### 5.3 `.fabric/manifest.json`

The manifest is deterministic and committed. It records:

- project-root identity;
- canonical ownership classification for every known path;
- expected digest for every managed file;
- initial seed provenance for user-owned paths without treating later user content as managed;
- lock, resolved-model, plan, and manifest schema versions.

### 5.4 `.fabric/receipt.json`

The generation receipt is deterministic and committed. It contains specification, lock, resolved-model, plan, and output digests plus the completed emitter outcome. It contains no wall-clock values or environment-dependent paths.

### 5.5 `.fabric/state/last-check.json`

Runtime evidence is mutable and excluded from generation determinism and source control. It may contain timestamps, observed tool versions, executed commands represented structurally, probe outcomes, and sanitized failure details.

Runtime state is never an input to parsing, policy, resolution, planning, or rendering.

## 6. Canonical project specification

The v1 `ProjectSpec` contains these explicit areas:

| Area | Golden-path intent |
|---|---|
| Identity | Project name, Rust crate/module name, description, owners |
| Target | Rust and a supported runtime/edition constraint |
| Shape | One long-running HTTP service |
| Interface | JSON REST, liveness, readiness, synthetic verification resource |
| Persistence | SQLite through SQLx with migrations enabled |
| Lifecycle | Startup, migration, readiness, and graceful shutdown |
| Observability | Structured tracing and local/no-network OpenTelemetry behavior |
| Security | Loopback-first binding, explicit authentication posture, no embedded secrets |
| Data policy | Synthetic non-PII probe data and redaction requirements |
| Extension | User-owned application extension enabled |
| Generation | Strict ownership and locked-update policy |
| Pack request | Rust HTTP profile and compatible version constraint |

The authoring specification may omit documented convenience values. Resolution must make every omission explicit and record why the value was selected. Hidden runtime or template defaults are forbidden.

Unsupported combinations, ambiguous names, incompatible locks, conflicting ports, or unavailable pack capabilities fail. Fabric never silently falls back to another framework, datastore, transport, runtime, or security posture.

## 7. Generated project design

The generated application is one binary crate:

```text
src/
|-- main.rs                 Fabric-managed composition root
|-- fabric_generated/       Fabric-managed runtime adapters
|   |-- config
|   |-- database
|   |-- telemetry
|   |-- lifecycle
|   |-- http
|   `-- probe
`-- app/                    user-owned extension surface, seeded once
```

The logical generated modules have one responsibility each:

- configuration parses runtime inputs strictly and exposes no hidden production defaults;
- database owns pool creation, migration execution, and readiness checks;
- telemetry installs structured tracing and a local/no-network default;
- lifecycle coordinates startup and graceful termination;
- HTTP composes health, managed probe, and user extension routes;
- probe implements the synthetic verification-only database path;
- `app` is the versioned user-owned extension contract.

The generated service binds loopback by default. Broader exposure requires explicit runtime configuration and remains visible in the generated configuration contract.

## 8. Runtime verification protocol

The managed verification resource uses a reserved `fabric_probe_records` table and reserved HTTP routes. Those routes are enabled only when Fabric starts the service in verification mode. They are unavailable during an ordinary run.

`fabric check` executes this lifecycle:

1. Verify current managed-file digests.
2. Compile the generated service.
3. Create a disposable SQLite database in a temporary directory.
4. Start the actual generated binary on an operating-system-assigned loopback port with verification mode enabled.
5. Wait for an atomic machine-readable readiness artifact containing the bound address.
6. Exercise liveness.
7. Exercise database-backed readiness.
8. Create one obviously synthetic non-PII record over HTTP.
9. Read that record back over HTTP and compare its fields.
10. Request graceful shutdown.
11. Verify a clean process exit.
12. Record structured runtime evidence and remove disposable data.

The verifier must use structured process arguments rather than concatenated shell commands. It must enforce bounded startup, request, and shutdown timeouts, terminate child processes on failure, and sanitize captured output.

## 9. Ownership and path safety

Before rendering or mutation, Fabric rejects:

- absolute output paths;
- parent-directory traversal;
- paths escaping the project root after normalization or canonicalization;
- managed traversal through symlinks, junctions, or other reparse points;
- Windows device names and alternate data streams;
- duplicate normalized paths;
- case-folded collisions;
- path forms that cannot be represented portably by the selected pack.

For an existing managed project:

- a managed file may be replaced or deleted only if its current digest matches the prior manifest;
- a modified managed file produces a `DRIFT` failure;
- a user-owned path is preserved regardless of its current digest;
- an obsolete managed file is removed only after the same digest check;
- an unmanaged collision blocks planning before the first destination write.

## 10. Transaction model

The emitter follows this sequence:

1. Validate destination identity and the complete finalized plan.
2. Render all new managed content into a same-volume sibling staging directory.
3. Validate staged digests against the plan.
4. Create a durable external transaction journal.
5. Preserve current managed files needed for rollback.
6. Apply replacements and metadata with atomic rename operations where the platform permits.
7. Confirm every committed digest.
8. Remove rollback material only after successful confirmation.

An ordinary commit failure triggers rollback to the exact pre-commit managed state. A process crash may leave an external recovery journal; the next Fabric invocation must recover or complete that transaction before another mutating command can proceed.

Staging or journal artifacts must not masquerade as a successful project receipt.

## 11. Failure and diagnostic model

Stable failure families are:

| Family | Meaning |
|---|---|
| `SPEC` | Invalid syntax, schema, names, or unknown fields |
| `POLICY` | Incompatible or prohibited architectural intent |
| `LOCK` | Missing, stale, incompatible, or unauthorized resolution change |
| `PATH` | Unsafe, escaping, aliased, or non-portable path |
| `COLLISION` | Unmanaged destination content or duplicate normalized path |
| `DRIFT` | Managed content differs from its recorded digest |
| `EMIT` | Staging, commit, rollback, or recovery failure |
| `VERIFY` | Formatter, build, startup, migration, probe, or shutdown failure |

Every diagnostic contains:

- a stable error or rule ID;
- compiler stage;
- relevant specification or output path;
- concise explanation;
- causal chain;
- actionable recovery guidance.

Human-readable and structured JSON output expose the same facts.

Validation, resolution, and planning failures perform no destination writes. Emission is all-or-rollback for ordinary failures. A verification failure does not undo a successfully generated project because verification does not modify managed source.

Source inspection may be described only as declared or planned. Runtime behavior may be described as verified only after the matching executable probe succeeds.

## 12. First-slice policy posture

The first slice enforces only policy needed by its golden path:

- probe fixtures are synthetic and non-PII;
- secret values are referenced rather than embedded in generated files;
- loopback is the development default;
- telemetry has a local/no-network default;
- diagnostics, receipts, logs, and probe output redact secret-like values;
- unsupported security posture is rejected rather than weakened silently.

This is not a claim of legal or regulatory compliance. The full PII classification, retention, residency, deletion, processor, and data-flow system requires its own follow-on specification.

## 13. Determinism requirements

Given identical Fabric binary, specification, lock, destination manifest, managed content, and user-owned content presence:

- resolution produces the same canonical model;
- planning produces the same ordered operations and digests;
- rendering produces identical managed bytes;
- metadata serialization uses stable key and path ordering;
- the generation receipt contains no clock, random, host-path, or environment-dependent values;
- a second normal plan after generation reports zero managed operations;
- a second normal generation produces identical managed, manifest, and receipt digests.

Runtime evidence is intentionally excluded because it records environmental facts.

## 14. Acceptance criteria

The slice is accepted only when one real Windows execution proves all of the following:

1. The Fabric binary builds and runs.
2. `init` creates a valid initialized project in an empty directory.
3. YAML validates and equivalent JSON normalizes identically.
4. `plan` reports the complete generation without writing application source.
5. `generate` commits the project transactionally.
6. `check` builds and starts the generated binary.
7. SQLite migrations execute against a disposable database.
8. Liveness and readiness succeed.
9. A synthetic record is created and read back through real HTTP requests.
10. Graceful shutdown completes with a clean exit.
11. A second plan has zero managed operations.
12. A second generation has identical managed, manifest, and receipt digests.
13. A changed user-owned seed is preserved byte-for-byte.
14. A changed managed file causes drift failure without destination mutation.
15. Representative collision, traversal, invalid-capability, and injected commit failures leave the destination at its prior digest state.
16. Runtime evidence distinguishes executed facts from source-derived claims.

Compile-only tests do not satisfy these criteria.

## 15. Supporting verification

Supporting tests and probes cover:

- YAML/JSON semantic equivalence;
- strict unknown-field and ambiguity rejection;
- canonical serialization and stable ordering;
- deterministic resolution and provenance;
- policy conflict IDs and `explain` chains;
- Windows normalization, reserved names, case folding, and junction defense;
- locked generation versus explicit lock-refresh planning;
- planner create, replace, delete, preserve, and no-op behavior;
- modified managed and user-owned file behavior;
- emitter rollback and crash-recovery behavior under injected faults;
- bounded child-process cleanup;
- diagnostic and runtime-evidence sanitization.

These checks support the real runtime path; they do not replace it.

## 16. Explicit non-goals

The first slice does not include:

- external or dynamically installed packs;
- Java, Python, TypeScript, or Go generation;
- gRPC, GraphQL, MCP, queues, schedulers, daemons, gateways, or multi-process topologies;
- arbitrary domain or API-schema generation;
- full PII/data-governance policy bundles;
- AI harness projection or deployment;
- a TUI or interactive wizard;
- adoption of arbitrary existing projects;
- Docker or deployment packaging;
- CI pipelines, installers, releases, publishing, badges, changelogs, or broad documentation trees;
- a Linux runtime claim before a real Linux run.

## 17. Expansion rules

Later capabilities must enter through the same parse–policy–resolve–plan–emit–verify pipeline.

The first slice retains only extension seams exercised by real work:

- packs provide versioned capability and verification declarations;
- policies operate on typed models with stable rule IDs;
- resolved decisions carry provenance;
- plans use a language-neutral virtual tree and action model;
- emitters are language-agnostic and write-authority exclusive;
- verifiers execute pack-declared probes;
- generated user-extension contracts are versioned;
- receipts distinguish planned, generated, and runtime-verified facts.

No empty harness adapter, external-pack loader, protocol framework, or multi-language abstraction is created merely to reserve a name.

## 18. Follow-on design sequence

After this slice is implemented and run successfully, candidate follow-on specifications are ordered by dependency:

1. Linux runtime parity and portability corrections found by a real run.
2. Full security and PII/data-protection policy bundles.
3. A second protocol through the existing pipeline, with MCP considered only alongside a real client interaction.
4. Neutral AI bundle projection and explicit ModernLink/host integration.
5. A second language pack to validate that pack boundaries are genuinely language-neutral.
6. TUI and broader project-shape composition only after the compiler contract is stable.

Each follow-on requires its own brainstorm, approved design, specification, and implementation plan.

## 19. Deferred resolution facts

The design intentionally does not pin dependency versions, exact OpenTelemetry exporter crates, or protocol-spec revisions. Those values change over time and must be selected from current official sources when implementation is explicitly authorized. The selected dependency values and reasons become lockfile facts, not hidden assumptions in templates.

The first successful runtime path uses an available compatible Rust toolchain and records the exact observed version in runtime evidence. Enforced toolchain pinning and formatter gating are later hardening decisions, after the generated application has run successfully.
