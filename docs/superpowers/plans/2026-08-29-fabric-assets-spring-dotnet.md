# Fabric assets, Spring Boot, and .NET Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add strict, embedded asset bundles and four locally generated HTTP-service profiles: Spring Boot Maven, Spring Boot Gradle, ASP.NET Core minimal API, and ASP.NET Core controller API.

**Architecture:** `assets/` is the `inovacc/fabric-assets` submodule and owns the versioned, content-addressed catalog plus templates. Fabric imports the checked-out bundle at compile time, rejects contract deviations before rendering, then exposes each catalog profile through its existing typed-spec, lock, plan, ownership, transaction, and check pipeline. The generated applications are intentionally small but expose identical health and synthetic create/read surfaces.

**Tech Stack:** Rust 2024, serde/serde_json, SHA-256, GitHub Actions, Spring Boot 3.x with Maven/Gradle wrappers, .NET 10 SDK with ASP.NET Core and EF Core.

**Spec:** `docs/superpowers/specs/2026-08-29-fabric-assets-spring-dotnet-design.md`

## Global Constraints

- Fabric performs no catalog/template network lookup in `init`, `validate`, `plan`, or `generate`.
- Catalog profile IDs are exactly `spring-boot-maven`, `spring-boot-gradle`, `dotnet-minimal-api`, and `dotnet-controller-api`.
- Dependency IDs, versions, templates, render tokens, output paths, and ownership classes must be catalog allow-listed and pinned.
- Contract failures are terminal and have no force/bypass flag.
- Generated output remains managed through Fabric's existing manifest/receipt ownership model.
- `fabric check` may restore exact locked dependencies on first runtime check; its evidence is factual and redacts secrets and environment-sensitive paths.

---

### Task 1: Establish the versioned asset contract in the submodule

**Files:**
- Create: `assets/CONTRACT.md`
- Create: `assets/contract/fabric-assets.v1.schema.json`
- Create: `assets/catalog/curated-allow-list.json`
- Create: `assets/catalog/spring-boot.json`
- Create: `assets/catalog/dotnet.json`
- Create: `assets/bundles/fabric-assets-v1.json`
- Create: `assets/refresh/state.json`
- Create: `assets/refresh/source-provenance.json`
- Create: `assets/tools/normalize-and-validate.ps1`
- Create: `assets/.github/workflows/validate-assets.yml`
- Test: `assets/tools/normalize-and-validate.ps1`

**Interfaces:**
- Produces a `fabric-assets/v1` bundle manifest with `bundleId`, `bundleVersion`, `contractVersion`, `manifestDigest`, `supportedFabric`, catalogs, and template records.
- Produces `validate-assets` with `-Root`, `-SkipGolden`, and `-ExpectedDigest` parameters and exit code 1 for any structural or semantic violation.
- Consumed by Fabric's compile-time importer in Task 2.

- [ ] **Step 1: Add a failing contract fixture and invoke the validator**

Create a temporary manifest whose dependency version is `latest`, then run:

```powershell
pwsh -File assets/tools/normalize-and-validate.ps1 -Root assets
```

Expected observation: the command exits nonzero and identifies the dynamic version field.

- [ ] **Step 2: Define the schema and semantic rules**

Make the schema require the following minimum manifest shape:

```json
{
  "contractVersion": "fabric-assets/v1",
  "bundleId": "fabric-assets-v1",
  "bundleVersion": "1.0.0",
  "supportedFabric": ">=0.1.0 <0.2.0",
  "catalogs": ["catalog/spring-boot.json", "catalog/dotnet.json"],
  "templates": []
}
```

The PowerShell validator must reject unknown fields, non-SHA-256 template hashes, duplicate/case-folded paths, `..`, rooted/UNC/drive/device/alternate-stream paths, unknown render tokens, non-allow-listed dependency IDs, versions containing `latest`, `+`, `*`, `[`, `]`, `(`, or `)`, and mismatched manifest digest.

- [ ] **Step 3: Add the curated catalog entries**

Encode only these entries and exact versions selected by the bundle: Spring Web, Validation, Actuator, Data JPA, H2, PostgreSQL, Lombok; ASP.NET OpenAPI, EF Core SQLite, and EF Core PostgreSQL. Each catalog entry contains `id`, `platform`, `profiles`, `version`, `coordinates`, `compatibility`, `source`, `license`, and allowed configuration inputs. Place each ID in `curated-allow-list.json`.

- [ ] **Step 4: Run the validator against the checked-in bundle**

Run:

```powershell
pwsh -File assets/tools/normalize-and-validate.ps1 -Root assets
```

Expected observation: it prints the calculated bundle digest and exits zero.

- [ ] **Step 5: Add pull-request validation workflow**

Create `validate-assets.yml` that checks out the repository, runs the validator, renders all four golden profiles through the local renderer command, and fails if `git diff --exit-code -- golden` reports changes.

- [ ] **Step 6: Commit the asset-contract baseline**

```powershell
git -C assets add CONTRACT.md contract catalog bundles refresh tools .github/workflows
git -C assets commit -m "feat: add strict Fabric asset contract"
git -C assets push
```

### Task 2: Add asset refresh automation and the complete catalog templates

**Files:**
- Create: `assets/templates/spring-boot-maven/**`
- Create: `assets/templates/spring-boot-gradle/**`
- Create: `assets/templates/dotnet-minimal-api/**`
- Create: `assets/templates/dotnet-controller-api/**`
- Create: `assets/golden/spring-boot-maven/**`
- Create: `assets/golden/spring-boot-gradle/**`
- Create: `assets/golden/dotnet-minimal-api/**`
- Create: `assets/golden/dotnet-controller-api/**`
- Create: `assets/.github/workflows/refresh-assets.yml`
- Modify: `assets/tools/normalize-and-validate.ps1`
- Test: `assets/.github/workflows/refresh-assets.yml`

**Interfaces:**
- Each template record names a normalized output path, ownership class, SHA-256, declared token list, and supported profile.
- Every generated profile provides a `/health` endpoint plus a synthetic `POST` then `GET` record surface.
- The refresh workflow reads and updates `refresh/state.json` only inside an automatically opened PR.

- [ ] **Step 1: Render a deterministic fixture per profile**

For Spring profiles, render `pom.xml`/`build.gradle`, settings, wrappers, `Application.java`, controller, record DTO, repository, and configuration. For .NET profiles, render `*.csproj`, `Program.cs`, database context, entity/DTO, endpoint/controller, and configuration. Use only declared tokens such as `projectName`, `packageName`, `namespace`, `persistence`, and `port`.

- [ ] **Step 2: Add managed metadata to the bundle**

For each rendered file calculate SHA-256 and append an entry of this shape to `bundles/fabric-assets-v1.json`:

```json
{
  "profile": "spring-boot-maven",
  "source": "templates/spring-boot-maven/pom.xml.j2",
  "output": "pom.xml",
  "ownership": "managed",
  "tokens": ["projectName", "groupId", "artifactId"],
  "sha256": "<64-lowercase-hex>"
}
```

- [ ] **Step 3: Run the asset validator and render goldens**

Run the validator for every profile with no network access. Record the normalized output under each `assets/golden/<profile>` directory. Re-run and compare the byte sequences.

- [ ] **Step 4: Add the weekly/28-day refresh workflow**

Implement `refresh-assets.yml` with `schedule: cron: '17 3 * * 1'` and `workflow_dispatch`. It must read `refresh/state.json`, stop when `lastAcceptedRefresh` is less than 28 days old, obtain sources in a pinned updater environment when due, normalize through the allow-list, validate, update provenance/state, and use `peter-evans/create-pull-request` with a deterministic branch. Do not add merge, release, tag, or publish permissions.

- [ ] **Step 5: Inspect the generated workflow definition**

Run:

```powershell
git -C assets diff --check
```

Expected observation: no whitespace errors are printed. Human review remains required for workflow permissions and upstream-refresh behaviour.

- [ ] **Step 6: Commit catalog templates and automation**

```powershell
git -C assets add templates golden bundles refresh tools .github/workflows
git -C assets commit -m "feat: add curated Spring and .NET asset bundles"
git -C assets push
```

### Task 3: Make Fabric import and enforce one embedded asset bundle

**Files:**
- Create: `src/assets/mod.rs`
- Create: `src/assets/contract.rs`
- Create: `src/assets/import.rs`
- Modify: `src/lib.rs`
- Modify: `src/pack/mod.rs`
- Modify: `src/resolve.rs`
- Modify: `src/lockfile.rs`
- Modify: `src/explain.rs`
- Create: `tests/assets_contract.rs`
- Modify: `tests/resolution.rs`

**Interfaces:**
- `pub struct AssetBundle { pub id: String, pub version: String, pub digest: String, pub profiles: BTreeMap<String, AssetProfile> }`.
- `pub fn embedded_bundle() -> Result<&'static AssetBundle, AssetError>` parses `include_str!("../../assets/bundles/fabric-assets-v1.json")` and validates every catalog/template record once.
- `pub fn profile(id: &str) -> Result<&AssetProfile, AssetError>` rejects an unknown or contract-invalid profile.
- `Lockfile` gains `asset_bundle_id`, `asset_bundle_digest`, and `profile` fields.

- [ ] **Step 1: Write importer failure tests**

Add tests that supply a bundle with a dynamic version, unknown token, duplicate Windows-colliding output, and bad digest. Assert the public error contains the violated field and that resolution returns no result.

- [ ] **Step 2: Implement the typed contract parser and semantic validator**

Use `serde` structs with `deny_unknown_fields`; build the SHA-256 digest from canonical JSON; validate all template paths through the existing plan path policy. Return `AssetError { field, message }` rather than panicking.

- [ ] **Step 3: Wire bundle identity into resolution and locks**

When resolving any non-Rust profile, load the embedded bundle, select its profile, and persist its immutable identity in the lock. On a normal locked run, reject any profile/digest mismatch rather than refreshing from disk/network.

- [ ] **Step 4: Extend `fabric explain` provenance**

Emit this deterministic chain for every selected asset:

```text
explicit typed input -> profile default -> asset catalog entry -> bundle digest -> lock selection -> policy rule -> template asset
```

- [ ] **Step 5: Run targeted importer and resolution tests**

Run:

```powershell
cargo test --test assets_contract --test resolution
```

Expected observation: Cargo reports the test outcomes. These checks do not establish human acceptance of catalog semantics.

- [ ] **Step 6: Commit importer integration**

```powershell
git add src/assets src/lib.rs src/pack src/resolve.rs src/lockfile.rs src/explain.rs tests/assets_contract.rs tests/resolution.rs
git commit -m "feat: import and lock embedded asset bundles"
```

### Task 4: Extend the typed spec and generate Spring Boot profiles

**Files:**
- Modify: `src/spec/model.rs`
- Modify: `src/spec/parser.rs`
- Modify: `src/policy/rules.rs`
- Create: `src/pack/spring_boot.rs`
- Modify: `src/pack/mod.rs`
- Modify: `src/plan/mod.rs`
- Modify: `src/verify/mod.rs`
- Create: `tests/spring_generation.rs`
- Create: `tests/spring_policy.rs`

**Interfaces:**
- `Language` adds `Java` and `CSharp`; `TargetSpec` holds a language-specific target-version enum instead of `rust_edition`.
- Spring persistence accepts only `h2` or `postgresql`; Spring dependencies accept only the curated IDs.
- `SpringBootPack::new(profile: AssetProfile, input: &ResolvedInput) -> Self` implements `Pack` and renders from bundle records.

- [ ] **Step 1: Write a Maven and Gradle spec fixture**

Create YAML fixtures with `language: java`, `pack.id: spring-boot-maven` and `spring-boot-gradle`, a legal Java target, Spring Web/Validation/Actuator/Data JPA, and either H2 or PostgreSQL. Add a fixture with an arbitrary dependency coordinate and assert the diagnostic is `POLICY`.

- [ ] **Step 2: Generalize the spec model without weakening Rust validation**

Replace Rust-only fields with tagged target variants while preserving existing Rust fixture behavior. Validate cross-field combinations in the parser: Java requires a Spring profile and legal persistence; Rust keeps `rust-http-sqlite` and SQLite.

- [ ] **Step 3: Implement catalog-driven Spring rendering**

Render exactly the template records in the selected profile. Maven emits `mvnw`/`.mvn`; Gradle emits `gradlew`/`gradle/wrapper`; both use pinned dependencies from the resolved bundle and the same Java application model.

- [ ] **Step 4: Add deterministic plan and ownership assertions**

Assert Maven and Gradle plans contain no unmanaged output, have a fixed asset digest, and a second plan after generation returns zero managed file changes.

- [ ] **Step 5: Run focused Spring tests**

Run:

```powershell
cargo test --test spring_generation --test spring_policy --test planning --test ownership
```

Expected observation: Cargo reports test outcomes; wrapper downloads and real Spring runtime behaviour remain outside these unit checks.

- [ ] **Step 6: Commit Spring profile support**

```powershell
git add src/spec src/policy src/pack src/plan src/verify tests/spring_generation.rs tests/spring_policy.rs
git commit -m "feat: generate pinned Spring Boot profiles"
```

### Task 5: Generate ASP.NET Core profiles and profile-aware runtime checks

**Files:**
- Create: `src/pack/dotnet.rs`
- Modify: `src/pack/mod.rs`
- Modify: `src/spec/model.rs`
- Modify: `src/spec/parser.rs`
- Modify: `src/policy/rules.rs`
- Modify: `src/verify/process.rs`
- Modify: `src/verify/probe.rs`
- Modify: `src/verify/evidence.rs`
- Create: `tests/dotnet_generation.rs`
- Create: `tests/profile_check_recipes.rs`

**Interfaces:**
- `.NET` profile IDs are `dotnet-minimal-api` and `dotnet-controller-api`.
- Persistence accepts only `sqlite` or `postgresql` and resolves only the pinned EF Core package set.
- `CheckRecipe { build: Vec<String>, start: Vec<String>, readiness: Readiness, probes: Vec<Probe>, shutdown: Shutdown }` becomes profile-selected and array-command-only.

- [ ] **Step 1: Write minimal API/controller fixtures and negative policy cases**

Assert the minimal profile renders route mapping and controller profile renders controller registration. Assert unknown NuGet IDs, arbitrary target frameworks, and invalid persistence values produce structured diagnostics before planning.

- [ ] **Step 2: Implement catalog-driven .NET packs**

Render an SDK-style project, Program bootstrap, database context, entity/DTO, and selected API layout from the embedded templates. Use only exact package versions and `net10.0` (or bundle-selected supported TFM).

- [ ] **Step 3: Implement selected runtime recipes**

For .NET, use array commands equivalent to `dotnet restore`, `dotnet build --no-restore`, and `dotnet run --no-build`; Spring recipes invoke the generated wrapper. Reuse the existing bounded process-tree handling, readiness parsing, health request, create/read probe, and graceful shutdown evidence path. Never concatenate a shell command string.

- [ ] **Step 4: Add evidence-redaction tests**

Provide a process output containing a token-like value and an absolute temporary directory. Assert evidence stores redacted values rather than the raw secret/path.

- [ ] **Step 5: Run focused .NET and recipe tests**

Run:

```powershell
cargo test --test dotnet_generation --test profile_check_recipes --test check_command
```

Expected observation: Cargo reports test outcomes. Live restore/build/start checks require the selected SDKs, a reachable package source, and human assessment of the generated applications.

- [ ] **Step 6: Commit .NET and recipe support**

```powershell
git add src/pack src/spec src/policy src/verify tests/dotnet_generation.rs tests/profile_check_recipes.rs
git commit -m "feat: generate pinned ASP.NET Core profiles"
```

### Task 6: End-to-end offline generation, submodule provenance, and documentation

**Files:**
- Modify: `README.md` or create `README.md`
- Modify: `docs/superpowers/specs/2026-08-29-fabric-assets-spring-dotnet-design.md`
- Create: `tests/assets_end_to_end.rs`
- Modify: `.gitmodules`
- Test: `tests/assets_end_to_end.rs`

**Interfaces:**
- Every lock/planned operation/receipt exposes the asset bundle ID and digest.
- Fabric's source tree references `assets/` only via `include_str!`/`include_bytes!`; no HTTP client or Git invocation is added to generation paths.

- [ ] **Step 1: Write an offline generation test matrix**

For all four profiles, run `init`, `validate`, `plan`, `generate`, then a repeat `plan`/`generate`; assert fixed bundle identity, byte-stable generated managed files, and zero second-generation operations. Make the test fail if source scanning finds `http://`, `https://`, `git clone`, or subprocess catalog lookup in init/validate/plan/generate implementation modules.

- [ ] **Step 2: Document catalog update and import procedure**

Describe the 28-day PR workflow, contract validator command, required human review of a refresh PR, how Fabric pins a submodule revision, and that normal generation is offline.

- [ ] **Step 3: Run the full local machine-check suite**

Run:

```powershell
cargo test
git -C assets status --short
git diff --check
```

Expected observation: record the commands' raw outcomes. These checks do not determine whether the feature meets the human's expected behavior.

- [ ] **Step 4: Commit Fabric's submodule pointer and implementation**

```powershell
git add .gitmodules assets README.md docs src tests Cargo.toml Cargo.lock
git commit -m "feat: add embedded Spring and .NET asset profiles"
```

## Self-Review

**Spec coverage:** Tasks 1-2 provide the asset repository, v1 contract, catalog, templates, goldens, validation, provenance, and 28-day PR-only refresh. Task 3 imports an immutable bundle and locks/proves it. Tasks 4-5 add all four profiles, strict spec/policy boundaries, and process recipes. Task 6 covers offline repeatability, submodule provenance, and documented operations.

**Placeholder scan:** This plan contains no deferred implementation markers. Values that must be selected from a reviewed bundle are explicitly constrained to catalog records and are not caller-controlled.

**Type consistency:** `AssetBundle`, `AssetProfile`, `AssetError`, and `CheckRecipe` are the common boundaries; profile IDs exactly match the design and tasks.

