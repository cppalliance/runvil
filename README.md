<div align="center">

<img src="site/landing/assets/suite-hero-ribbon.jpg" alt="Runvil - Deterministic Prompting Engine" width="100%">

# Runvil

**The deterministic prompting engine for humans and coding agents.**

[![CI](https://github.com/cppalliance/runvil/actions/workflows/ci.yml/badge.svg)](https://github.com/cppalliance/runvil/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/cppalliance/runvil?include_prereleases&color=0969da)](https://github.com/cppalliance/runvil/releases)
[![Platforms](https://img.shields.io/badge/platforms-Linux%20%7C%20macOS%20%7C%20Windows-1f2328)](#install)
[![Docs](https://img.shields.io/badge/docs-runvil.org-d97706)](https://runvil.org)
[![License](https://img.shields.io/badge/license-BSL--1.0-blue.svg)](LICENSE)

**[runvil.org](https://runvil.org)** &middot; **[Agent Guide](https://runvil.org/agent/)** &middot; **[Language Guide](https://runvil.org/language/)**

</div>

Stop hoping a wall of prose follows instructions on the fifth turn. Runvil pairs Markdown prose with sandboxed Lua 5.5 so your prompts run like real software: deterministic control flow, parallel fan-out, time-travel debugging, and hard token accounting.

This repository is the home of the **Runvil ecosystem**, the **unified suite installers**, and **[runvil.org](https://runvil.org)**.

- **Deterministic prompting engine:** Prose drives model reasoning while Lua controls branching, loops, parallel fan-out, tools, and state.
- **Time-travel debugging and rewind:** Record runs in SQLite (`--journal`), pause at breakpoints (`--stop-after`), inspect intermediate state (`inspect`), and prefix-replay (`replay`) downstream edits without re-running prior LLM or web search calls.
- **Token optimization:** Built-in per-section token accounting, top-call attribution, run diffs, and deterministic Lua filtering cut wasted rounds.
- **Automated prompt engineering:** Instant static checks (`--check`), structured JSON diagnostics, self-hosted docs, and a built-in MCP server let your coding agent write, test, debug, and optimize prompts in a tight loop.

## Install

### Runvil Agent (CLI)

Install `runvil` and its sibling helpers (`terminal-sandbox`, `runvil-runtime/`) into the same `bin/` directory used by Runvil Suite:

**Windows (PowerShell):**

```powershell
irm https://runvil.org/install.ps1 | iex
```

**macOS (zsh):**

```zsh
curl -fsSL https://runvil.org/install.sh | sh
```

**Linux (bash):**

```bash
curl -fsSL https://runvil.org/install.sh | sh
```

### Runvil Suite (Desktop Installer)

Download the unified Runvil Suite installer (Runvil Agent, Runvil Workshop, Runvil Assistant, and TeachPad) from the [suite-nightly release](https://github.com/cppalliance/runvil/releases/tag/suite-nightly) or browse [all releases](https://github.com/cppalliance/runvil/releases):

| Platform | Installer |
| --- | --- |
| Windows x64 | [Runvil-Suite-Nightly_x64-setup.exe](https://github.com/cppalliance/runvil/releases/download/suite-nightly/Runvil-Suite-Nightly_x64-setup.exe) |
| macOS, Apple silicon | [Runvil-Suite-Nightly_aarch64-setup.dmg](https://github.com/cppalliance/runvil/releases/download/suite-nightly/Runvil-Suite-Nightly_aarch64-setup.dmg) |
| macOS, Intel | [Runvil-Suite-Nightly_x64-setup.dmg](https://github.com/cppalliance/runvil/releases/download/suite-nightly/Runvil-Suite-Nightly_x64-setup.dmg) |
| Linux x64 (Ubuntu 22.04, Debian 12, or later) | [Runvil-Suite-Nightly_amd64-setup.run](https://github.com/cppalliance/runvil/releases/download/suite-nightly/Runvil-Suite-Nightly_amd64-setup.run) |
| Linux ARM64 (Ubuntu 24.04, Debian 13, or later) | [Runvil-Suite-Nightly_aarch64-setup.run](https://github.com/cppalliance/runvil/releases/download/suite-nightly/Runvil-Suite-Nightly_aarch64-setup.run) |

## The Runvil Ecosystem

Visit **[runvil.org](https://runvil.org)** to explore the full family of apps:

- **Runvil Agent** ([runvil-core](https://github.com/cppalliance/runvil-core), under `crates-apps/agent`) - CLI and MCP prompt engine for running, inspecting, and replaying Markdown + Lua workflows from any coding harness.
- **TeachPad** ([teachpad](https://github.com/cppalliance/teachpad)) - Living textbook with a personal AI tutor beside every lesson pack and on-device speech-to-text.
- **Runvil Workshop** ([runvil-workshop](https://github.com/cppalliance/runvil-workshop)) - Fast Rust desktop IDE inspired by Visual Studio Code with a built-in agent window and local dictation.
- **Runvil Assistant** ([runvil-assistant](https://github.com/cppalliance/runvil-assistant)) - Codex-style thread-first desktop workspace with concurrent chats, queueing, steering, and durable journals.
- **Runvil Nexus** ([77.113.97.90](https://77.113.97.90/)) - Cloud or self-hosted collaboration server for sharing plans, immutable snapshots, and team reviews.

## Use Your Existing AI Harness via MCP

You do not need to learn a new IDE or hand-write Runvil prompts from scratch. Connect the built-in Runvil Agent MCP server to the harness you already use - **Cursor**, **Grok Build**, **Claude Code**, **Codex**, or any MCP client - and let your agent do the heavy lifting.

```sh
# Install once as a lightweight background service (or use `runvil mcp` on demand)
runvil service install
```

Add one block to `.cursor/mcp.json` (or your client's MCP config):

```json
{
  "mcpServers": {
    "runvil": { "url": "http://127.0.0.1:8190/mcp" }
  }
}
```

Now just open a chat and say:

> *"Help me write a Runvil prompt that researches a topic, deduplicates sources, and writes a brief."*

The editor can call `runvil_doc({"topics":["quickstart"]})` for a complete prompt, `runvil_check` to validate it, and `runvil_run` to execute it.

## Configure Keys and Local Models Once

Run `runvil auth` to open the local credentials console in your browser. Paste a key, click **Test**, and you are done. Runvil stores everything securely in your native OS keyring (Windows Credential Manager, macOS Keychain, Linux Secret Service, or an encrypted fallback vault on headless machines) and remembers your setup across every project and MCP session.

<div align="center">
<img src="site/landing/assets/agent-window-credentials.jpg" alt="Runvil Credentials Console showing Anthropic, OpenAI, Google Gemini, and local Unsloth Studio" width="88%">
</div>

- **Frontier cloud providers:** Anthropic, OpenAI (ChatGPT), Google Gemini, OpenRouter (1-click OAuth PKCE via `runvil auth login openrouter`), xAI, DeepSeek, Groq, Mistral, Cohere, and more.
- **Local models and Unsloth:** First-class support for **[Unsloth](https://unsloth.ai/)** (`unsloth/<model>`), RunPod, and any custom OpenAI-, Anthropic-, or Gemini-compatible local endpoint.
- **Mix models by role:** Bind `default`, `strong`, `fast`, `small`, and `creative` roles once (for example, Claude Opus for `strong`, Gemini Flash for `fast`, and a local Unsloth model for `small`) and switch providers without touching prompt code.

## Find help by task

Use a task, command, tool name, or option. `runvil doc step`, `runvil_doc({"topics":["runvil_replay"]})`, and `runvil://docs/replay` lead to the same worked example on matching builds.

<div align="center">
<img src="site/landing/assets/agent-window-docs.jpg" alt="Terminal preview of runvil doc showing built-in scopes and installed packs" width="88%">
</div>

```sh
runvil --help-model                     # First prompt and topic index
runvil doc engine/language engine/tasks # Syntax and parallel work
runvil doc models engine/models         # Available IDs vs Lua model controls
runvil doc workspaces                   # Run a directory of prompts
runvil daemon doc jobs                  # Recovery on the connected daemon
```

## Hello World

Save as `hello.md`. This first example works offline:

````markdown
---
name: hello
description: Greet a caller using Markdown prose and Lua
runvil: 0
---

## Prepare

```lua
var.name = args.text or "world"
```

## Greet

Hello, {{var.name}}!

```lua
return prose
```
````

Expect **Hello, Ada!** Choose one:

- Local: `runvil hello.md --input Ada --offline`
- Daemon: `runvil daemon run hello.md --input Ada --offline`
- MCP: `runvil_run({"prompt":"hello.md","input":"Ada","offline":true})` with a path the daemon can read.

To validate without running, use `runvil hello.md --check` or `runvil_check({"prompt":"hello.md"})`. Offline execution blocks live inference, Brave search, and outbound MCP calls. Lua and file writes still run.

## Follow a job or debug a recording

`runvil daemon run hello.md --offline --wait-seconds 0` submits background work. Use `runvil daemon get-job JOB_ID --wait-seconds 25` to follow the returned handle. The wait limits how long this call blocks. `--timeout-seconds` limits execution.

Before submitting work you need to recover, generate and save a private random UUID as `retry_key`. If the first reply is lost, call `runvil_get_job({"retry_key":"KEY"})` with the same key. A match confirms admission. A miss after eviction or restart is inconclusive.

For a recording use `runvil hello.md --input Ada --offline --journal runs.db --stop-after Prepare`. Edit Greet and run `runvil replay 1 --journal runs.db --prompt hello.md --until-after Prepare --offline`, substituting the actual ID. Omitting the prompt reuses the archive. Follow each child ID.

## Choose a model and reasoning level

`runvil models --provider anthropic` queries live model IDs. For a live run, select `--model endpoint/model`, set `RUNVIL_MODEL`, or bind a role such as `--role strong=anthropic/claude-opus-4-6`. For an OpenAI-compatible server, register its API root with `runvil auth add-endpoint` and use its ID as the endpoint. The Web Plugin uses a separate Brave key for `web/search`. Use `--offline` for model-free runs.

Use `models.use("strong", {max_tokens = 8192})` to switch models and cap generation. For deployments that support reasoning levels, try this replacement for the Greet Lua block with a live role binding instead of `--offline`:

```lua
local review = models.get("strong", { effort = "highest", max_tokens = 8192 })
return models.infer(review, prose .. "\n\nCaller: " .. (args.text or "world"))
```

Add `--journal runs.db` to record. With the returned ID, `runvil inspect 1 --journal runs.db --manifest --rounds --json` shows the saved setup and each round's provider and model when available.

<details>
<summary>Contributing, CI, and License</summary>

- Pull requests are welcome, and every change must pass the formatting, lint, and test checks that CI runs. [AGENTS.md](AGENTS.md) explains the project's terms and conventions.
- Runvil is distributed under the [Boost Software License 1.0](LICENSE).

</details>

<div align="center">
<img src="site/landing/assets/suite-banner-forge.jpg" alt="Runvil Robotic Blacksmith Forge" width="100%">
</div>

Full documentation, guides, and the Runvil ecosystem live at **[runvil.org](https://runvil.org)**.
