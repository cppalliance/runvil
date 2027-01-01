# Runvil Repositories (`cppalliance`)

| Repository | Visibility | Description |
| --- | --- | --- |
| [runvil](https://github.com/cppalliance/runvil) | Public | Markdown is the program, the model is the CPU - Runvil product installers and releases |
| [runvil-assistant](https://github.com/cppalliance/runvil-assistant) | Public | Codex-style desktop assistant with WebView2 UI built directly on Runvil's Rust crates |
| [runvil-cloud-providers](https://github.com/cppalliance/runvil-cloud-providers) | Public | Rolling GitHub release catalog of live model offerings across 23 AI cloud providers |
| [runvil-core](https://github.com/cppalliance/runvil-core) | Public | Engine, Harness, Host services, speech, Plugin API, first-party Plugins, and Runvil Agent CLI |
| [runvil-plugin-api](https://github.com/cppalliance/runvil-plugin-api) | Public | Read-only mirror of `runvil-core/crates-plugin-api/` (C ABI, raw Rust mirror, and safe SDK) |
| [runvil-workshop](https://github.com/cppalliance/runvil-workshop) | Public | Tauri desktop IDE with editor, chat panel, and local Whisper dictation powered by Runvil |
| [teachpad](https://github.com/cppalliance/teachpad) | Public | Desktop teaching app built on `runvil-core` |

## Organization Policy & Runner Groups (`cppalliance`)

Current verified organization-level Actions settings:

- `default_workflow_permissions`: `read`
- `can_approve_pull_request_reviews`: `false`
- `approval_policy` (fork PRs): `all_external_contributors`
- `sha_pinning_required`: `false` (intentionally left off at the org level so non-Runvil repositories using version tags like `@v4`/`@v5` keep working; enable per repo once a repo's workflows are pinned to 40-char commit SHAs).
- Branch rulesets (`No-Branches` and `No-Rewrites`): managed per repository via `gh new-repo` (not org-level rulesets).

### Runner Groups

- `Default` (id `1`): `visibility: all`, `allows_public_repositories: true` (no runners attached).
- `runvil` (id `3`): `visibility: selected`, `allows_public_repositories: true`, `restricted_to_workflows: false`.
  - Kept unrestricted (Option A) because `selected_workflows` requires an exact ref (like `@refs/heads/master`) and would block pull request CI across the Runvil repositories; fork PR safety relies on `approval_policy: all_external_contributors`.
  - Online runners (24): `org-win-1`..`org-win-4` (labels: `self-hosted`, `Windows`, `X64`, `runvil`), `runvil-linux-1`..`runvil-linux-8` (labels: `self-hosted`, `Linux`, `X64`, `runvil`), `runvil-ubuntu22-1`..`runvil-ubuntu22-4` (labels: `self-hosted`, `Linux`, `X64`, `runvil-ubuntu22`, glibc 2.35 floor - intentionally omits `runvil` so general CI jobs like `dylint` stay on Ubuntu 24.04+/26.04), `runvil-linux-arm-1`..`runvil-linux-arm-4` (labels: `self-hosted`, `Linux`, `ARM64`, `runvil`, Ubuntu 24.04 ARM64), and `runvil-macos-1`..`runvil-macos-4` (labels: `self-hosted`, `macOS`, `ARM64`, `runvil`).
- `runvil-assistant-ui` (id `4`): `visibility: selected`, `allows_public_repositories: true`, `restricted_to_workflows: true`.
  - Intentionally kept separate so interactive desktop sessions on `BIZON-GHA-UI` cannot be targeted by arbitrary workflows or other repositories in group `3`.
  - Allowed workflow: `cppalliance/runvil-assistant/.github/workflows/ui-smoke.yml@refs/heads/master`.
  - Online runner (1): `BIZON-GHA-UI` (labels: `self-hosted`, `Windows`, `X64`, `runvil-ui`).

## How to Wire Self-Hosted Runners into a GitHub Actions Workflow

Before using these labels, make sure the repository is added to runner group `3` (`runvil`):

```powershell
$repo = "<repo>"
$id = gh api "repos/cppalliance/$repo" --jq '.id'
gh api --method PUT "orgs/cppalliance/actions/runner-groups/3/repositories/$id"
```

### Standard Linux, Windows, or macOS job

```yaml
jobs:
  check:
    runs-on: [self-hosted, Linux, X64, runvil]

  windows-check:
    runs-on: [self-hosted, Windows, X64, runvil]

  macos-check:
    runs-on: [self-hosted, macOS, ARM64, runvil]
```

### Cross-platform matrix job

```yaml
jobs:
  test:
    strategy:
      fail-fast: false
      matrix:
        include:
          - os: linux
            runner: [self-hosted, Linux, X64, runvil]
          - os: windows
            runner: [self-hosted, Windows, X64, runvil]
          - os: macos
            runner: [self-hosted, macOS, ARM64, runvil]
    runs-on: ${{ matrix.runner }}
```

### Dedicated interactive runner (pattern from `runvil-assistant`)

For sensitive or interactive desktop runners like `BIZON-GHA-UI`, specify both `group` and `labels`, restrict the runner group to the exact `@refs/heads/master` workflow path, trigger on `workflow_dispatch`, and verify the account is unelevated before checkout:

```yaml
on:
  workflow_dispatch:

permissions:
  contents: read

jobs:
  smoke:
    if: github.event_name == 'workflow_dispatch' && github.ref == 'refs/heads/master'
    runs-on:
      group: runvil-assistant-ui
      labels: [self-hosted, Windows, X64, runvil-ui]
```

## New Repository Setup Checklist

When creating a new `cppalliance/runvil-*` repository (or onboarding an existing one):

1. **Apply per-repo rulesets via `gh new-repo`** (or create `No-Branches` and `No-Rewrites` manually with active enforcement and no bypass actors).
2. **Add explicit workflow hygiene** in `.github/workflows/*.yml`:
   - Top-level `permissions: { contents: read }` (grant `contents: write` only on specific release jobs that need it).
   - Pass `persist-credentials: false` to `actions/checkout`.
   - When ready to enforce SHA pinning on this repo, pin every `uses:` ref to a full 40-character commit SHA (with the version tag as a trailing comment) before setting `sha_pinning_required: true` at the repo level.
3. **Add the repo to runner group `3` (`runvil`)** using the `gh api` snippet above if its workflows use `[self-hosted, ..., runvil]`.
4. **Fork and set local remotes** once the repo has at least one commit (GitHub refuses to fork empty repos):
   - Fork to `vinniefalco/<repo>` and keep its description matching `cppalliance/<repo>`.
   - Local remotes: `upstream` = `git@github.com:cppalliance/<repo>.git`, `origin` = `git@github.com:vinniefalco/<repo>.git`.

## Current Compliance Status

All 7 `vinniefalco` forks match their `cppalliance` descriptions and `master` commits. All 7 `cppalliance` repos have active `No-Branches` and `No-Rewrites` rulesets and inherit org-level `default_workflow_permissions: read`, `can_approve_pull_request_reviews: false`, and `approval_policy: all_external_contributors`.

| Repository | Runner Group | Self-Hosted `runs-on` Lines | Repo `sha_pinning_required` | Unpinned Actions | Missing `permissions:` |
| --- | --- | --- | --- | --- | --- |
| `runvil` | `runvil` (3) | `ci.yml` (Linux) | false | 45 | `ci.yml` |
| `runvil-assistant` | `runvil-assistant-ui` (4) | `ui-smoke.yml` (isolated UI runner) | **true** | 0 | none |
| `runvil-cloud-providers` | `runvil` (3) | none (`ubuntu-24.04` / `ubuntu-latest`) | false | 3 | `models.yml` |
| `runvil-core` | `runvil` (3) | `ci.yml` (Linux, Windows), `mirror-plugin-api.yml` (Linux) | false | 17 | `ci.yml` |
| `runvil-plugin-api` | none (read-only mirror) | none (checked in `runvil-core`) | false | 0 | none |
| `runvil-workshop` | `runvil` (3) | `ci.yml` (Linux), `bundle.yml` (Linux) | false | 27 | `ci.yml` |
| `teachpad` | `runvil` (3) | `ci.yml` (Linux), `release.yml` (Linux) | false | 0 | none |
