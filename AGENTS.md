# Runvil

Front-facing release hub and documentation site for Runvil Suite and its four applications: Agent, Workshop, Assistant, and TeachPad.

- Each product releases under its own SemVer tag namespace (`agent-vX.Y.Z`, `workshop-vX.Y.Z`, `assistant-vX.Y.Z`, `teachpad-vX.Y.Z`) plus a rolling prerelease nightly tag (`<product>-nightly`).
- Runvil Suite bundles Agent, Workshop, Assistant, and TeachPad under `vX.Y.Z` (GitHub Latest) and `nightly`, leaving speech as an on-demand download.
- Host every mirrored third-party runtime and model under immutable, non-latest release tags recorded in `assets/provenance.toml`. Never overwrite an existing asset tag.
- Leave `runvil-cloud-providers` independent; it manages its own rolling release catalog.
- Run builds, smoke tests, and nightlies on `self-hosted` runners with read-only permissions and no signing secrets; run signing and release publishing on ephemeral `ubuntu-latest` runners.
- Run Blackwell/CUDA rebuilds and smoke tests only on a workflow-restricted GPU runner group.
- Keep `runvil/REPOS.md` and `tools/run-all-tests.mjs` aligned with active repositories only.
- Capitalize Engine, Harness, Host, Pack, and Plugin in comments, docs, and rules; say Packs are installed and instantiated per run.
- While major version is 0, never add backward-compatibility features or legacy code.
- Never commit plan files or scratch logs to the repository.
