# Runvil Repositories (`cppalliance`)

| Repository | Visibility | Description |
| --- | --- | --- |
| [runvil](https://github.com/cppalliance/runvil) | Public | Markdown is the program, the model is the CPU - Runvil product installers and releases |
| [runvil-agent](https://github.com/cppalliance/runvil-agent) | Public | Standalone CLI host pairing Markdown prose with sandboxed Lua 5.5, SQLite time-travel replay, and an MCP server |
| [runvil-assistant](https://github.com/cppalliance/runvil-assistant) | Public | Codex-style desktop assistant with WebView2 UI built directly on Runvil's Rust crates |
| [runvil-cloud-providers](https://github.com/cppalliance/runvil-cloud-providers) | Public | Rolling GitHub release catalog of live model offerings across 23 AI cloud providers |
| [runvil-core](https://github.com/cppalliance/runvil-core) | Public | Engine-independent host, deterministic Lua prompt engine, async harness, and local Whisper speech crates |
| [runvil-plugin-api](https://github.com/cppalliance/runvil-plugin-api) | Public | Stable C ABI, raw Rust mirror, and safe SDK decoupling Runvil plugins from the engine and harness |
| [runvil-plugin-bashkit](https://github.com/cppalliance/runvil-plugin-bashkit) | Public | Virtual Bash shell plugin exposing 160+ LLM-friendly commands without touching the host OS |
| [runvil-plugin-git](https://github.com/cppalliance/runvil-plugin-git) | Public | Policy-gated Git plugin exposing status, diff, history, branching, and commit operations to Runvil prompts and agents |
| [runvil-plugin-mcp](https://github.com/cppalliance/runvil-plugin-mcp) | Public | MCP client plugin supporting stdio and Streamable HTTP, dynamic discovery, and encrypted task recovery |
| [runvil-plugin-rag](https://github.com/cppalliance/runvil-plugin-rag) | Public | In-memory hybrid BM25 and local-embedding RAG plugin with deterministic replay support |
| [runvil-plugin-std](https://github.com/cppalliance/runvil-plugin-std) | Public | Standard coding-agent file tools (Read, ListDir, Grep, Write, StrReplace, Delete, Glob) behind host policy |
| [runvil-plugin-terminal](https://github.com/cppalliance/runvil-plugin-terminal) | Public | OS-sandboxed native terminal plugin backed by MXC (Windows), bubblewrap (Linux), and Seatbelt (macOS) |
| [runvil-plugin-urls](https://github.com/cppalliance/runvil-plugin-urls) | Public | RFC 3986 URL parsing, canonicalization, deduplication, and extraction Lua prelude modeled on Boost.URL |
| [runvil-plugin-web](https://github.com/cppalliance/runvil-plugin-web) | Public | WebSearch and WebFetch tool pack for Runvil prompts and coding agents |
| [runvil-workshop](https://github.com/cppalliance/runvil-workshop) | Public | Tauri desktop IDE with editor, chat panel, and local Whisper dictation powered by Runvil |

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
  - Online runners (12): `org-win-1`..`org-win-4` (labels: `self-hosted`, `Windows`, `X64`, `runvil`) and `runvil-linux-1`..`runvil-linux-8` (labels: `self-hosted`, `Linux`, `X64`, `runvil`).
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

### Standard Linux or Windows job

```yaml
jobs:
  check:
    runs-on: [self-hosted, Linux, X64, runvil]

  windows-check:
    runs-on: [self-hosted, Windows, X64, runvil]
```

### Cross-platform matrix job

Use GitHub-hosted runners for macOS and ARM (there are no self-hosted macOS or ARM runners in group `3`):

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
            runner: macos-latest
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

All 15 `vinniefalco` forks match their `cppalliance` descriptions and `master` commits. All 15 `cppalliance` repos have active `No-Branches` and `No-Rewrites` rulesets and inherit org-level `default_workflow_permissions: read`, `can_approve_pull_request_reviews: false`, and `approval_policy: all_external_contributors`.

| Repository | Runner Group | Self-Hosted `runs-on` Lines | Repo `sha_pinning_required` | Unpinned Actions | Missing `permissions:` |
| --- | --- | --- | --- | --- | --- |
| `runvil` | `runvil` (3) | `ci.yml` (Linux) | false | 45 | `ci.yml` |
| `runvil-agent` | `runvil` (3) | `ci.yml` (Linux, Windows), `rag.yml` (Windows) | false | 30 | `ci.yml` |
| `runvil-assistant` | `runvil-assistant-ui` (4) | `ui-smoke.yml` (isolated UI runner) | **true** | 0 | none |
| `runvil-cloud-providers` | `runvil` (3) | none (`ubuntu-24.04` / `ubuntu-latest`) | false | 3 | `models.yml` |
| `runvil-core` | `runvil` (3) | `ci.yml` (Linux, Windows) | false | 17 | `ci.yml` |
| `runvil-plugin-api` | `runvil` (3) | `ci.yml` (Linux, Windows) | false | 6 | `ci.yml` |
| `runvil-plugin-bashkit` | `runvil` (3) | `ci.yml` (Linux, Windows) | false | 5 | `ci.yml` |
| `runvil-plugin-git` | none | none (no workflows yet) | **true** | 0 | none |
| `runvil-plugin-mcp` | `runvil` (3) | `ci.yml` (Linux; Windows uses `windows-latest`) | **true** | 0 | none |
| `runvil-plugin-rag` | `runvil` (3) | `checks.yml` (Linux) | false | 4 | none |
| `runvil-plugin-std` | `runvil` (3) | `ci.yml` (Linux, Windows) | false | 5 | `ci.yml` |
| `runvil-plugin-terminal` | `runvil` (3) (added) | `ci.yml` (Linux, Windows) | **true** | 0 | none |
| `runvil-plugin-urls` | `runvil` (3) | `ci.yml` (Linux, Windows) | false | 4 | `ci.yml` |
| `runvil-plugin-web` | `runvil` (3) | `ci.yml` (Linux, Windows) | false | 6 | `ci.yml` |
| `runvil-workshop` | `runvil` (3) | `ci.yml` (Linux), `bundle.yml` (Linux) | false | 27 | `ci.yml` |
