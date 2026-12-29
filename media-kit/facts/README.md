# Runvil Internal Product Facts (Single Source of Truth)

Internal factual reference for writing website copy, READMEs, announcements, and marketing artwork prompts. Not user-facing documentation.

Each file separates **built today** from **design / target intent** so copywriters and prompt authors know exactly what ships and what belongs to the finished-product story in `../products.md`.

## Files

- `runvil-agent.md` - CLI and MCP prompt engine (`cppalliance/runvil-agent`), 6 workspace crates, 13 MCP tools, journal/replay/accounting, auth/console/providers, embedded help, and 6-target installers.
- `runvil-workshop.md` - Rust/Tauri desktop IDE (`cppalliance/runvil-workshop`), CodeMirror + dockview + TipTap UI, 5 static Plugins, `.rvwork` workspaces, local Whisper dictation, VS Code/Cursor mapping, and explicit compiler/LSP exclusions.
- `runvil-assistant.md` - Thread-based desktop app (`runvil-assistant`), 7 Rust crates, 104 UI modules, durable per-chat journals, concurrent turns/queueing/steering, Codex comparison, and upstream Runvil gaps.
- `teachpad.md` - Living textbook + tutor (`cppalliance/teachpad` + `teachpad-lessons`), `.teachpad` pack format, **The Secret Life of Tracks**, Gemini 4 Hydrogen turn loop, local STT dictation, and desktop vs iPad concept status.
- `runvil-nexus.md` - Team collaboration server (`rv-nexus`), browser workspace/OAuth/PostgreSQL 17 built today alongside the 12 founding design docs (Add to Context, Skillgate, Scribe huddles, tool pipelines, privacy, hosted inference).

## Cross-product matrix (built today)

| Dimension | Runvil Agent | Runvil Workshop | Runvil Assistant | TeachPad | Runvil Nexus |
| --- | --- | --- | --- | --- | --- |
| Primary shape | Standalone Rust CLI + HTTP/stdio MCP daemon | Cross-platform Tauri v2 desktop IDE (CodeMirror + dockview) | Windows Tauri v2 thread-first chat app | Cross-platform Tauri v2 lesson app + browser mode | Self-hosted Rust/Axum/PostgreSQL 17 web server |
| Core dependency | `runvil-core` (Engine + Harness + Lua 5.5) | `runvil-core` (no Engine/Lua loop in chat) | `runvil-core` (forbids Engine/Harness/Lua) | `runvil-core` (context, host, speech, types) | Standalone server today (no Engine yet) |
| Platforms built today | Linux/macOS/Windows (x64 + arm64) | Windows, macOS, Linux (auto-updates) | Windows portable ZIP | Windows, macOS (arm64/x64), Linux (deb/AppImage) | Linux Docker Compose + Caddy (single host) |
| Speech-to-text (STT) | Not built (out of scope for CLI) | Built (local Whisper + Silero, `Ctrl+Shift+Space`) | Not built (reserve doc only) | Built (local Runvil Speech, 2-min limit) | Not built (huddle transcription is design doc) |
| Text-to-speech (TTS) | Not built | Not built | Not built | Placeholder UI only | Not built |
| Credentials | OS keyring / AES-256-GCM vault + browser console + OpenRouter PKCE | Reads `runvil login` keyring | Reads `runvil login` keyring | Reads Runvil Gemini key or `GEMINI_API_KEY` | Direct OAuth (5 providers) + optional Auth0 + encrypted DB store |
| Persistence | Optional SQLite journal (`--journal`) | `.rvwork` Turso workspace; chat history in memory | Per-chat `runvil-journal` + atomic local drafts | In-memory server sessions (3 max); local review Markdown | PostgreSQL 17 drafts, immutable editions, readers, threads, DMs |
| Plugins / tools | `std`, `terminal`, `urls`, `web`, `lexical`, `rag`, `mcp` (`bashkit` commented out) | `bashkit`, `mcp`, `std`, `terminal`, `web` | `std`, `web`, `terminal` (no write grants), `mcp` | `read_page`, `grade` (tutor loop) | Method/prompt catalog is design doc |
| Avatars rule | N/A | Rounded rectangles when shown | Rounded rectangles when shown | N/A | ALWAYS rounded rectangles (23% radius), never circles |
| Notable scope exclusions | No audio capture; no mandatory Gateway proxy | No compiler integration; no LSP; no VS Code extension host/DAP/SSH | No Dots/Spaces/Pets/Micro/Skydive/Sites; no git/write-terminal yet | iPad is concept only; no code execution in `try_it`; tutor sees text only | Never hosts dev shells, checkouts, builds, or worker scheduling |

## Shared Runvil foundations

- Prompt format: Markdown prose + sandboxed Lua 5.5 (`runvil: 0`).
- Model roles: `default`, `strong`, `fast`, `small`, and `creative`.
- Credential security: native OS keyring with owner-only `AES-256-GCM` encrypted fallback vault (`runvil-host::keys`).
- Local speech: `runvil-speech` (Whisper + Silero VAD) cached under `~/.runvil/speech`, audio stays local.
- Visual brand system: see `../style-system.md` (flat dark glass UI, rounded-rectangle avatars, broad bottom-right diagonal linear amber wash).
