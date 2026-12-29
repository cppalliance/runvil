# Runvil Agent - Internal Product Facts

Source: `runvil-agent/` (`README.md`, `AGENTS.md`, `action.yml`, `install.sh`, `install.ps1`, `docs/`, `design/`, `.github/workflows/`, `crates/`).

## 1. Product identity and crate/binary layout

- Standalone Rust CLI Host (`cppalliance/runvil-agent`, version 0.3.0, Rust 2024, MSRV 1.95, BSL-1.0, `unsafe_code = "forbid"`).
- Runs, checks, records, replays, and debugs Runvil `.md` prompts (Markdown prose + sandboxed Lua 5.5) on `runvil-core`.
- Single shipped binary: `runvil` (`runvil.exe` on Windows). Docs site: `https://runvil.org`.
- Six workspace crates:
  - `crates/agent-auth` - re-exports `runvil_host::keys`, live model discovery, credential probes, OpenRouter OAuth PKCE (`S256`), MCP Registry search adapter, local browser Credentials & Roles Console (`ui.html`, `mcp.js`, `registry.js`).
  - `crates/agent-host` - headless execution host, prompt/plugin discovery, input validation, `Redactor`, JSONL `TraceRecorder`, `SharedRuntime` broker + journal lock guard, `RunCancel`/`RunProgress`, shared `Diagnostic`, windowed journal JSON forensics, direct provider and Brave routing, shared CLI/MCP operation catalog, unified help renderer, RAG support.
  - `crates/agent-service` - loopback daemon discovery (`daemon.json`), stale-reclaiming `daemon.lock`, `/health` and `/internal/shutdown` probes, detached auto-start, OS user logon services.
  - `crates/agent-mcp` - Streamable HTTP MCP daemon (`hyper` + `rmcp` 3.17.0), background job registry, workspace snapshot manager, MCP resources, stdio bridge.
  - `crates/runvil-agent` - binary-only CLI shell (sole crate allowed to depend on `clap`).
  - `crates/build-checks` - structural `#[test]` verification suite (crate boundaries, lint inheritance, `//! ## Invariants`, method/field/function limits).
- Active bundled Plugins: `lexical-plugin`, `rag-plugin`, `mcp-plugin`, `std-plugin`, `terminal-plugin`, `urls-plugin`, `web-plugin`. `bashkit-plugin` is commented out.
- Plugin discovery tiers (highest to lowest): `ExplicitFile` (`--plugin`), `PromptDir`, `CliDir` (`--plugins-dir`), `UserDir` (`~/.runvil/plugins`), `SystemDir`. Disable with `--no-user-plugins`, `--no-system-plugins`, `--no-default-plugins`.
- Run-local RAG (`uses: [rag]`): default hybrid mode uses CPU ONNX Runtime in `runvil-runtime/` beside the executable (override `RUNVIL_ONNX_RUNTIME`) and cached `BGE-small-en-v1.5` (~35 MB) under `~/.runvil/embeddings` (override `RUNVIL_EMBEDDINGS_DIR`). Lexical mode (`method="lexical"`) needs no native assets.

## 2. CLI commands, flags, and workflows

- Subcommands: `run` (default, accepts `-` for stdin), `replay <RUN_ID>`, `continue <RUN_ID>`, `step <RUN_ID> [--effect]`, `runs`, `inspect <RUN_ID>`, `doc [TOPIC...]` (plus `--help-model`), `auth [ui | status | set | remove | test | login | add-endpoint]`, `login [PROVIDER] [--no-open]`, `models [--provider ID] [--json]`, `models role [ROLE] [MODEL | --clear]`, `serve`, `mcp`, `service <install | uninstall | status | start | stop | kill>`, `daemon <catalog-verb>`.
- Key execution flags: `--input`, `--input-file`, `-o`/`--output`, `--prompt`, `--include-dir`/`--prompts-dir`, `--workspace`, `--workdir`, `--check`, `--offline`, `--model`, `--role ROLE=MODEL`, `--brave-key`, `--search-rps` (default 1 per Brave key), `--timeout`/`--timeout-seconds`, `--journal`, `--trace [PATH|-]`, `--dump-store`, `--no-keyring`, `--error-format <text|json>`.
- Breakpoints and replay cutoffs: `--stop-before`, `--stop-after`, `--step <section|effect>`, `--step-section`, `--step-effect`, `--task`, `--until-before`, `--until-after`, `--until-record` (`0` repeats all work including writes), `--until-task`, `--occurrence`.
- Exit codes: 0 success/pause, 1 runtime or local daemon transport error, 2 usage/parse/`--check` failure, 3 provider auth/config/transport failure, 4 timeout or cancellation, 5 Plugin load failure.
- Stream contract: stdout holds pure prompt output (or JSON with `--json`); stderr holds diagnostics, warnings, and `--trace` when targeted there. `runvil auth test --json` keeps probe rows on stdout even on failure.

## 3. MCP server and MCP client

### MCP server
- Loopback Streamable HTTP (`runvil serve`): `http://127.0.0.1:8190/mcp` (override `--port` / `RUNVIL_SERVE_PORT`), plus `/health` and `/internal/shutdown`.
- Stdio bridge (`runvil mcp`): auto-starts and multiplexes onto `runvil serve` (supports `--url`, `--no-autostart`).
- Protocol support: supports 2026-07-28 (`server/discover`, `Mcp-Method`/`Mcp-Name`, optional `io.modelcontextprotocol/tasks` with `resultType: "task"`, `tasks/get`, `tasks/update`, `tasks/cancel`) plus older `initialize` clients (structured content for `>= 2025-06-18`).
- 13 MCP tools (mirrored under `runvil daemon <verb>`):
  - `runvil_cancel`, `runvil_check`, `runvil_close`, `runvil_doc`, `runvil_export`, `runvil_get_job`, `runvil_get_workspace`, `runvil_inspect`, `runvil_models`, `runvil_open`, `runvil_replay`, `runvil_run`, `runvil_runs`.
- MCP resources: `runvil://docs/index`, `runvil://docs/model-card`, `runvil://models/roles` (masked startup snapshot), and template `runvil://docs/{topic}`.
- Error links on `>= 2025-06-18`: attach `runvil://docs/<topic>` for `cli.unknown_help_scope`, `cli.usage`, `job.not_found`, `job.conflict`, and `workspace.unknown`.
- Older MCP clients: `runvil_step` and `runvil_continue` were replaced by `runvil_replay` (with `step: "section"|"effect"` or omitted stop). `workspace` is one-call; `workspace_id` is an open snapshot handle.

### Outbound MCP client
- Prompts declare `uses: [mcp]` (blocked during `--offline`).
- Configured via `runvil auth` > MCP Servers (stored in credential store) or `RUNVIL_MCP_CONFIG` JSON file.
- Browser console includes official MCP Registry search turning entries into reviewable HTTP or stdio drafts.
- Per-server execution limits: `startupTimeout`, `callTimeout`, `maxConcurrentCalls`, `queueCapacity`, `maxResultBytes`.
- Workspace allowlist: `[mcp].servers` in `runvil.toml`.
- Resumable remote MCP jobs in Lua: opt in via `RUNVIL_MCP_TASK_DIR` (encrypted receipts); `mcp/start_task` and `mcp/resume_task`.

## 4. Daemon, jobs, recovery, and workspaces

- Auto-started daemon default idle timeout: 1800 s (30 min). Installed OS services stay running between jobs. Default per-run task concurrency: 8.
- Discovery file: `~/.runvil/run/daemon.json` (override `RUNVIL_RUN_DIR`) protected by stale-reclaiming `daemon.lock`. Auto-start reuses daemons with active jobs or newer version.
- OS user logon services:
  - Windows: Task Scheduler task `RunvilAgentServe`.
  - macOS: LaunchAgent `org.cppalliance.runvil.agent`.
  - Linux: systemd user unit `runvil-agent.service`.
- Background job statuses: `queued`, `running`, `completed`, `failed`, `canceled`, `paused`.
- Limits: `MAX_ACTIVE` 64, `DEFAULT_WORKER_CONCURRENCY` 16, `MAX_RETAINED_COMPLETED` 256, retention 24 hours, `MAX_TASKS` 128, wait window 0 to 120 s (default 25 on `run`/`replay`, 0 on `get-job`), output preview cap 256 KiB.
- Recovery: caller generates random UUID `retry_key` before submission. Same key + canonicalized args returns existing job; changed args returns `job.conflict`; miss after eviction/restart is inconclusive.
- Workspaces: up to 16 open snapshots per daemon, 3600 s idle expiry, up to 1024 UTF-8 files, 16 MiB total per snapshot. Optional `runvil.toml` sections: `[plugins].enable`, `[mcp].servers`, `[models]`, `[files].read`/`write`.

## 5. Journal, time-travel replay, and token accounting

- SQLite journal via `--journal PATH` (or `RUNVIL_JOURNAL` or `.runvil/journal.db`). Daemon `runs`, `inspect`, `replay`, and `export` require explicit `journal`.
- Replay forks a new child run. Omit `--prompt` to reuse archived sources and input; pass `--prompt` for edited sources. Recorded answers replay up to cutoff; new calls resolve from live settings.
- Inspection flags: `--usage` (per-section tokens, cache hits, reasoning, tools, latency), `--top N`, `--diff BASE_RUN_ID`, `--manifest`, `--sources`/`--source NAME`, `--rounds` (binding, attribution, effort/thinking fields), `--details`, `--events`, `--effects`, `--store`, `--vfs`, `--read-store`, `--read-vfs`, `--from-seq`, `--limit` (default 50, max 200), `--tail`, `--max-bytes` (default 32768), `--at N`, `--task ID`.
- Export (`runvil_export`, `runvil daemon export`, `--dump-store DIR`) writes unredacted bytes under `store/<chain>/` and `vfs/`.
- Redacted JSONL streaming trace via `--trace [PATH|-]`. `Redactor` scrubs API keys, auth headers, and secret patterns; logs only `model_origin`.

## 6. Credentials, providers, local models, roles, and reasoning

- Native OS keyring (`CredWriteW`, macOS Keychain, Linux Secret Service) or owner-only `AES-256-GCM` fallback vault (`~/.runvil/credentials.vault.toml` + `credentials.key`).
- Local browser console (`runvil login` / `runvil auth`) for keys, verification probes, custom endpoints, model roles, outbound MCP servers, and MCP Registry search.
- OpenRouter OAuth PKCE (`S256`): `runvil auth login openrouter` / `runvil login openrouter`.
- Built-in provider prefixes: `anthropic`, `openai`, `openai-responses`, `gemini` (alias `google`), `openrouter`, `xai`, `deepseek`, `groq`, `mistral`, `cohere`, `qwen`, `moonshot`, `minimax`, `nvidia`, `stepfun`, `unsloth` (aliases `unsloth-studio`, `unsloth-desktop`), `runpod`, and `<custom-id>` via `runvil auth add-endpoint`. Loopback endpoints can omit keys.
- Non-model credentials: Brave Search (`web/search`, shared per-key rate limiter) and Hugging Face (`hf` / `HF_TOKEN`).
- Five model roles: `default`, `strong`, `fast`, `small`, `creative`.
- Lua controls: `models.use(role, opts)` and `models.get(role, opts)` supporting `effort` (`"lowest"`/`"highest"` or advertised level), `thinking_budget`, `thinking = false`, and `max_tokens`.

## 7. Built-in help system

- Shared across CLI (`runvil doc`, `runvil daemon doc`), MCP tool (`runvil_doc`), and MCP resources (`runvil://docs/*`).
- Embeds `model-card`, `cli`, `mcp-server`, `mcp-client`, generated catalog docs, Core Engine docs, and installed Pack docs.
- `runvil --help-model` prints the worked offline `hello.md` entry card.
- Evaluated across 27 documented model-reader rounds (Round 27: 29/29 direct topics resolved; entry card + index 1,209 tokens, full manual 44,253 tokens).

## 8. Speech / voice

- Not built in `runvil-agent` and explicitly excluded by `design/product-spec-runvil-agent.md`. Speech lives in `runvil-speech` (used by Workshop and TeachPad).

## 9. Packaging, installers, and CI

- Six release targets: Linux (`x86_64`, `aarch64`), macOS (`aarch64`, `x86_64`), Windows (`x86_64`, `aarch64` with static CRT verified by `llvm-objdump`).
- Bundled CPU ONNX Runtime (`runvil-runtime/`) ships in 3 of 6 archives: `x86_64-pc-windows-msvc`, `aarch64-apple-darwin`, `x86_64-unknown-linux-gnu`.
- Installers: `install.sh` (`$HOME/.local/bin`) and `install.ps1` (`%LOCALAPPDATA%\Runvil\bin`), both verifying `SHA256SUMS`.
- GitHub Action: `cppalliance/runvil-agent@v0` (`action.yml`, inputs `version`, output `binary-path`).
- CI workflows: `ci.yml` (`fmt`, `clippy`, `test`, `installer-smoke`, `msrv` 1.95, `docs`, `supply-chain` ensuring `aws-lc-rs` only without `ring`, `ci-green`) and `rag.yml`.

## 10. Built today vs design/historical notes

- Gateway decoupling shipped: Core's `InferenceBroker` talks directly to providers and Brave with no mandatory Gateway proxy.
- Daemon, HTTP/stdio MCP, background jobs, `retry_key`, workspace snapshots, and OS services all shipped (beyond the original single-shot CLI spec).
- Local browser Credentials Console + OpenRouter PKCE + MCP Registry search shipped. `runvil mcp auth slack` from older design notes does not exist.
- `bashkit-plugin` is commented out (not bundled).
- Standalone `runvil-rulebook.md` evolved into the embedded `runvil doc` / `runvil_doc` / `runvil://docs/*` help system.
