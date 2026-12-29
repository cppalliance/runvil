# Get started with Runvil Agent

Runvil Agent lets you connect a deterministic prompting engine to the coding harness you already use - Cursor, Grok Build, Claude Code, Codex, Antigravity, or any MCP client. You connect once, save your model keys in a local browser app backed by your OS keyring, and then ask your chat agent to write, check, run, and replay Runvil prompts for you.

## Install Runvil

Run the installer for your platform to put `runvil` on your path (both installers verify `SHA256SUMS`):

Install the Runvil suite (including `runvil`) from [GitHub Releases](https://github.com/cppalliance/runvil/releases/latest), or inspect the Runvil Agent source inside [runvil-core](https://github.com/cppalliance/runvil-core) under `crates-apps/agent`.

## 1. Connect your coding harness

Start Runvil's lightweight background service once so your harness always has a live local endpoint to talk to:

```sh
runvil service install
```

This listens on loopback at `http://127.0.0.1:8190/mcp` (with a health check at `http://127.0.0.1:8190/health`) and stays running across sessions.

Add this entry to your harness's MCP configuration file (for example `.cursor/mcp.json`):

```json
{
  "mcpServers": {
    "runvil": {
      "url": "http://127.0.0.1:8190/mcp"
    }
  }
}
```

If you would rather have your harness start Runvil only when needed instead of keeping a background service installed, use the stdio bridge entry instead:

```json
{
  "mcpServers": {
    "runvil": {
      "command": "runvil",
      "args": ["mcp"]
    }
  }
}
```

## 2. Sign in and set up your keys

Run either command to open the local **Runvil Credentials** web app in your browser:

```sh
runvil auth
```

`runvil auth` opens the same console. From there you can paste cloud API keys, use 1-click OpenRouter sign-in, connect a local Unsloth model, test each connection, and assign your model roles. Runvil stores everything in your native OS keyring (Windows Credential Manager, macOS Keychain, or Linux Secret Service) or in an encrypted fallback vault on headless machines, and reuses it across every project and MCP session.

See [Keys, model roles, and local models with Unsloth](02-local-models-and-keys.md) for the full setup walkthrough.

## 3. Build your first prompt in chat

You do not need to memorize Runvil syntax to start. Open a chat in your connected harness and give it a plain request:

> Help me write a Runvil prompt that reads a topic, checks a few sources, deduplicates them, and writes a short brief.

Here is the loop your harness runs behind the scenes using Runvil's MCP tools:

1. **Learn the format** - calls `runvil_doc` to read the embedded index or a quickstart example.
2. **Draft the prompt** - writes a Markdown file pairing prose instructions with sandboxed Lua control flow.
3. **Validate before spending tokens** - calls `runvil_check` to catch syntax, include, plugin, or input issues without executing the prompt.
4. **Run it** - calls `runvil_run` to execute the prompt (pass offline mode for model-free checks).
5. **Debug and rewind** - if the run records to a SQLite journal, calls `runvil_inspect` to see what happened and `runvil_replay` to fork a new run from an earlier step without repeating earlier model or search calls.

If you change keys, endpoints, or model roles later, wait for any active jobs to finish and restart the background service (`runvil service stop` followed by `runvil service start`) so the daemon picks up the new settings.
