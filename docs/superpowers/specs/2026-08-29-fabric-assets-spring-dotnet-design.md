# Fabric assets, Spring Boot, and .NET design

## Status

User-reviewed on 2026-08-29; implementation began after explicit direction.

Implemented so far: the public `inovacc/fabric-assets` repository, the
`assets/` submodule pin in Fabric, a v1 bundle manifest, curated catalog
allow-list, source-provenance records, and a local fail-closed validator.
The Spring Boot/.NET template profiles, Fabric importer/packs, goldens, and
scheduled refresh workflow remain implementation work; the rest of this design
is therefore a target architecture, not a claim that those profiles exist.

## 1. Purpose

Fabric will add locally generated Spring Boot and ASP.NET Core HTTP-service projects while preserving its existing deterministic compiler model:

```text
typed project spec -> pinned asset bundle -> strict policy -> plan -> owned files -> transaction -> runtime check
```

Changing upstream ecosystems must not change Fabric output implicitly. Spring Initializr and .NET template data are discovery sources for a curated catalog; Fabric never calls either service during `init`, `validate`, `plan`, or `generate`.

## 2. Scope

### Included

- A new `inovacc/fabric-assets` repository as the source of truth for mutable catalogs, templates, and bundle provenance.
- A strict, versioned asset contract enforced in both `fabric-assets` and Fabric.
- Immutable, content-addressed asset bundle releases imported deliberately into Fabric.
- Curated Spring Boot HTTP-service variants for Maven and Gradle.
- Curated ASP.NET Core HTTP-service variants for minimal APIs and controllers.
- A scheduled GitHub Actions refresh process that automatically opens, but never merges, a pull request when at least 28 days have elapsed since the last accepted refresh.
- Runtime verification that may use generated wrappers/restore commands to download already pinned build tools and dependencies on a first run.

### Curated capabilities

| Platform | Included variants | Included choices |
|---|---|---|
| Spring Boot | Maven, Gradle | Spring Web, Validation, Actuator, Spring Data JPA, H2, PostgreSQL, Lombok |
| ASP.NET Core | Minimal API, Controller API | OpenAPI, EF Core SQLite, EF Core PostgreSQL |

### Excluded from this slice

- Full or automatically expanding parity with every Spring Initializr dependency or every `dotnet new` template.
- Runtime download of asset metadata/templates by Fabric.
- Automatic merge of an asset-refresh pull request.
- Automatic Fabric release/publish after an asset update.
- Arbitrary dependency coordinates, loose versions, `latest`, unapproved version ranges, or user-supplied remote template URLs.
- UI, hosted generator API, IDE plugin, or archive-download endpoint parity with start.spring.io.

## 3. Repository boundary

### `inovacc/fabric-assets`

This repository owns material expected to change with upstream platforms:

- Spring Boot versions, dependency IDs, compatibility ranges, and Maven/Gradle coordinates.
- .NET SDK/TFM support, NuGet package versions, and ASP.NET Core variant metadata.
- Template sources, wrapper metadata, generated-file ownership declarations, and render inputs.
- Upstream source snapshots, normalized catalog data, content hashes, refresh history, and release manifests.

It does not own Fabric’s compiler behavior.

### Fabric

Fabric owns stable behavior:

- Specification parsing and semantic policy.
- Lockfile creation and explicit refresh.
- Resolution, provenance, deterministic planning, ownership/drift checks, path safety, emission, and recovery.
- Runtime verification and evidence/redaction semantics.
- Importing one named asset bundle version into the binary at Fabric build/release time.

Fabric embeds the imported assets. It has no network fallback, dynamic clone, submodule requirement, or unpinned asset resolution at user-generation time.

## 4. Asset repository layout

```text
fabric-assets/
  CONTRACT.md
  contract/
    fabric-assets.v1.schema.json
    semantic-rules.md
  catalog/
    spring-boot.json
    dotnet.json
    curated-allow-list.json
  templates/
    spring-boot-maven/
    spring-boot-gradle/
    dotnet-minimal-api/
    dotnet-controller-api/
  golden/
    spring-boot-maven/
    spring-boot-gradle/
    dotnet-minimal-api/
    dotnet-controller-api/
  bundles/
    fabric-assets-v1.json
  refresh/
    state.json
    source-provenance.json
  tools/
    normalize-and-validate
  .github/workflows/
    refresh-assets.yml
    validate-assets.yml
```

The exact implementation language for `normalize-and-validate` is an implementation concern. Its output contract is not.

## 5. Strict asset contract v1

Every published bundle must satisfy both JSON-schema structure and semantic validation. Contract failure is terminal; no bypass/force flag exists.

### Bundle identity

Each bundle declares:

- `contractVersion: fabric-assets/v1`
- immutable `bundleId` and semantic bundle version
- canonical manifest digest
- creation source/provenance records
- supported Fabric import range

### Catalog entry requirements

Every dependency/template choice declares:

- stable ID and display name
- platform and supported profile/variant
- exact pinned version or platform-managed version source
- explicit compatibility range
- source URL/reference and license information
- exact generated build coordinates or package mapping
- allowed configuration inputs and defaults

The curated allow-list is authoritative. A discovered upstream entry absent from it is not published.

### Template requirements

Every template asset declares:

- normalized relative output path
- ownership class (`managed`, `userSeed`, `metadata`, or `runtimeState`)
- content SHA-256
- declared render tokens and token types
- allowed profiles/variants

Contract validation rejects unknown tokens, unresolved tokens, duplicate paths, case-folded Windows collisions, parent traversal, drive/UNC/alternate-stream forms, device names, reparse-point hazards, and an ownership-class change at an existing path.

### Dependency and version rules

The contract rejects:

- `latest`, dynamic versions, or implicit remote lookup;
- arbitrary Maven/NuGet coordinates;
- unapproved dependency IDs;
- a dependency incompatible with its selected Spring Boot/.NET platform version;
- a wrapper/distribution reference missing its digest and provenance;
- a dependency that is available only through a profile not selected by the project.

## 6. Fabric project model and profiles

Fabric will extend its typed project model rather than accept arbitrary Initializr-style query parameters.

### Spring Boot profiles

- `spring-boot-maven`
- `spring-boot-gradle`

Both render the same resolved HTTP-service application model. They differ only in build files, wrapper assets, and build/run recipes.

### .NET profiles

- `dotnet-minimal-api`
- `dotnet-controller-api`

Both render the same HTTP-service verification surface. They differ in application structure and endpoint registration style.

### Explicit model inputs

The extended typed specification will include only contract-approved values for:

- language/runtime and target version;
- profile/build variant;
- project coordinates and namespace/package;
- packaging mode where supported;
- curated dependency IDs;
- persistence provider (H2/PostgreSQL or SQLite/PostgreSQL);
- observability/probe settings;
- ownership policy.

Any unsupported value is a structured specification or policy diagnostic. No permissive pass-through is allowed.

## 7. Locking, rendering, and provenance

`fabric.lock` records the selected bundle ID/digest, profile, platform version, exact resolved dependency set, wrapper/tool references, and generated-runtime recipe.

Normal `validate`, `plan`, and `generate` use only this lock. They reject an incompatible embedded bundle rather than resolving new data. `--update-lock` is the only refresh path and remains previewable through `plan --update-lock` before `generate --update-lock` applies it transactionally.

`fabric explain` exposes the causal chain for every selected dependency and output path:

```text
explicit typed input -> profile default -> asset catalog entry -> bundle digest -> lock selection -> policy rule -> template asset
```

## 8. Asset refresh workflow

The `refresh-assets.yml` workflow is scheduled weekly. It exits without a pull request until `refresh/state.json` shows that 28 days have elapsed since the last accepted refresh.

When due, it:

1. Fetches Spring Initializr metadata and inspects the .NET template/package sources in a pinned updater environment.
2. Stores source provenance and raw snapshots.
3. Applies the curated allow-list and normalizes accepted entries.
4. Produces a candidate v1 bundle and recomputes every content hash.
5. Enforces schema, semantic, compatibility, provenance, path, and ownership rules.
6. Renders deterministic golden projects for Maven, Gradle, minimal API, and controller API.
7. Runs each generated project’s defined build/probe recipe where the updater environment supports it.
8. Opens a pull request containing catalog/template diffs, compatibility changes, golden diff, source provenance, and proposed bundle digest.

The workflow may open the pull request automatically. It does not merge the pull request, tag a release, modify Fabric, or publish a Fabric binary.

`validate-assets.yml` runs the same contract and golden checks for every pull request. A release/tag can be created only from an accepted commit with the published manifest digest.

## 9. Build and runtime verification

Generation itself is offline after Fabric has been built with an embedded asset bundle.

`fabric check` may use:

- generated Maven/Gradle wrappers for Spring projects;
- `dotnet restore/build/run` for .NET projects;
- network access on first build to retrieve the exact build tool/dependencies specified by the lock.

The verifier uses array-based commands, bounded output, separate build/start/request/shutdown deadlines, process-tree containment, readiness artifacts, health checks, synthetic create/read probes, graceful application shutdown, and redacted evidence under `.fabric/state`.

A missing tool, unavailable network, failed restore, invalid readiness artifact, failed probe, or shutdown timeout is reported as a factual structured `VERIFY` diagnostic. It does not rewrite deterministic generated source/metadata.

## 10. Enforcement points

| Boundary | Enforcement |
|---|---|
| Asset pull request | Contract schema + semantic validator + golden renders + provenance checks |
| Asset release | Immutable manifest/version/digest and supported Fabric import range |
| Fabric build/import | Contract version, bundle digest, asset hashes, profile catalog, template tokens |
| `fabric validate` | Typed spec, policy, lock/bundle compatibility |
| `fabric plan` | Lock-only resolution, ownership, deterministic render, path and collision safety |
| `fabric generate` | Revalidated destination safety, transactional emission, recovery blocking |
| `fabric check` | Pinned recipe execution, bounded process control, redacted factual evidence |

## 11. Acceptance criteria

The implementation is acceptable only when:

1. `inovacc/fabric-assets` is created with contract, catalog, templates, golden fixtures, and both workflows.
2. Invalid catalog entries/templates are rejected in asset CI and by Fabric import tests.
3. A scheduled workflow opens a refresh PR only after the 28-day gate and never auto-merges it.
4. Fabric embeds a specific approved bundle and performs no asset network lookup during `init`, `validate`, `plan`, or `generate`.
5. Maven and Gradle Spring projects generate from identical resolved application inputs and build/run through their own recipes.
6. Minimal API and controller API .NET projects generate from identical resolved application inputs and build/run through their own recipes.
7. Each profile runs its migration/health/create-read/graceful-shutdown check where required tools/network are available.
8. Asset bundle, lock, plan, managed source, manifest, and receipt stay byte-stable across normal repeat generation.
9. Unapproved catalog/template/dependency/path/ownership deviations fail closed before destination mutation.
10. Runtime evidence contains only observed facts and redacts secret-like values and environment-sensitive paths.

## 12. External references

- Spring Initializr user guide: <https://github.com/spring-io/start.spring.io/blob/main/USING.adoc>
- Spring Initializr reference/API guide: <https://docs.spring.io/initializr/docs/current/reference/html/>
- .NET SDK templates: <https://learn.microsoft.com/en-us/dotnet/core/tools/dotnet-new-sdk-templates>
