# Runvil Assistant - Internal Product Facts

Source: `runvil-assistant/` (`README.md`, `design/architecture.md`, `AGENTS.md`, `todo.md`, `runvil-gaps.md`, `Cargo.toml`, `crates/`, `ui/src/`) and `codex/` reference.

## 1. Product identity and architecture

- Native Windows desktop thread-first AI chat and tool-use app (`com.runvil.assistant`, version 0.1.0, Rust 2024, Rust 1.95+, `unsafe_code = "forbid"`).
- Tauri 2.11 shell wrapping an in-process Axum 0.8 HTTP/WebSocket server on an OS-assigned loopback port, rendering a TypeScript SPA in WebView2. Distributed as portable `runvil-assistant-windows.zip`.
- Uses `runvil-core` public services (`runvil-host`, `runvil-journal`, `runvil-context`, `runvil-types`, `runvil-tools`, `runvil-plugin-sdk`) and static Plugins (`plugin-std`, `plugin-web`, `plugin-terminal`, `plugin-mcp-client`). Explicitly forbids `runvil-engine`, `runvil-harness`, and `runvil-lua`.
- Seven Rust workspace crates: `runvil-assistant`, `assistant-protocol` (generates `ui/src/protocol.ts` via `ts-rs`), `assistant-server`, `assistant-threads`, `assistant-chat`, `assistant-plugins`, `assistant-mcp`.
- 104 UI modules under `ui/src/` (each handwritten module capped at 300 lines).
- Explicit non-goals: Dots, Spaces, Pets, Codex Micro, Codex Skydive, Sites.

## 2. Core thread-based workflow (built today)

- **Concurrent chats**: up to 64 active chats in one window, each with its own turn, spinner, approval queue, Stop control, and follow-up queue (1 active turn per chat).
- **Durable history and drafts**: one `runvil-journal` directory per submitted chat; unsent drafts, model/plugin choices, projects, theme, and sidebar preferences persist atomically. `RUNVIL_ASSISTANT_DATA_DIR` overrides profile dir.
- **Queueing, steering, recall**: queue up to 8 follow-ups per chat (reorderable, editable with Ctrl+Z restore); **Steer** redirects active turn with text-only message (up to 8 steers/turn); Stop/error/disconnect pauses queue for explicit **Resume**; empty-composer Up/Down recalls last 20 prompts.
- **Projects and local Files panel**: add local folders (`Ctrl+O`), pin/unpin, rename, remove. Right-side Files panel (`Ctrl+Alt+B`) with preview + live tree, resizable dividers, Full view (`Ctrl+Shift+F`), multi-tab (reopen up to 25 via `Ctrl+Shift+T`), Quick open (`Ctrl+P`). Strict local read-only browsing (UTF-8 up to 1 MiB, Markdown up to 64 KiB, PNG/JPEG up to 4 MiB, unified diff/patch up to 10,000 lines, go-to-line `Ctrl+L`). **@** mentions via Glob (`read-only /project/`). Open `AGENTS.md`/`AGENTS.override.md` and click **Use for this turn** (up to 32 KiB).
- **Attachments, quotes, images**: up to 8 files (1 MB text, 4 MB image, 64 KB prompt allowance with **On request** copies for Read/Grep); **Add to chat** (`Ctrl+1`) quotes up to 8 passages (64 KB total); image zoom/pan/Copy image.
- **Navigation and UX**: Pinned/Projects/Recents sections, Alt+1..9 badges, rename (`Ctrl+Alt+R`), pin (`Ctrl+Alt+P`), delete (`Ctrl+Shift+Delete`), Unread/Mark all read (`Ctrl+Shift+U`), Activity panel (`Ctrl+Alt+U`), Search chats (`Ctrl+K`), Command palette (`Ctrl+Shift+P`), Find (`Ctrl+F`), turn marks rail + bookmarks, copy message/answer/code/last code (`Ctrl+Shift+;`)/turn/chat as Markdown, Light/Dark/System themes, zoom 50% to 200%, fullscreen (`F11`).
- **Recovery and limits**: WebSocket auto-reconnect (3 retries) while turns keep running in Rust; webview reload recovers pending turns, approvals, draft (64 KiB), and paused queue; cold restart marks unfinished turns interrupted. Limits: 64 tool reviews, 12 tool errors, 4 MiB output, 8 steers, 300 s request timeout.

## 3. Codex comparison and difference from Workshop

- **Codex as design reference**: shares thread/turn/item lifecycle, independent multi-thread admission, reconnect with original approval replay, steering/queueing, side-by-side Files/diff preview, command palette, Activity, and separating tool exposure from execution registration.
- **Codex features NOT built today in Assistant**: Git diff/review/worktrees (`runvil-plugin-git` unimplemented), writable sandboxed PTY terminal grants, subagents/thread forking/handoffs/archive, Goals/Persistent modes/scheduled automations, local `SKILL.md` discovery, plugin marketplace/hooks/connector OAuth, built-in browser/computer-use/image gen/Spaces, voice/dictation, mobile remote control, OS notifications, automatic context compaction, and persistent "Always approve" policies.
- **Difference from Workshop**: Workshop is a folder-and-editor IDE with in-memory chat history, 5 static plugins (including `bashkit`), local Whisper dictation, and cross-platform bundles. Assistant is a thread-first multi-conversation workspace with durable per-chat journals, concurrent turns, queueing/steering, approval recovery, and local read-only file preview.

## 4. Auth, models, plugins/MCP, memory, and safety

- **Auth**: provider-agnostic; reads local Runvil `KeyStore::open_default()`. No Assistant account login or cloud backend today.
- **Models**: shared `BrokerPool`; **Load models** fetches up to 4,096 entries (cached); `Ctrl+Shift+M` picker, `Alt+M` recent 3, inline `/model`. Reasoning effort gated on Runvil tool compatibility (`ModelControlSupport`/`ThinkingSupport`). Live context ring + `Projection::precheck`. Private continuation binds chat to original model/endpoint/dialect.
- **Plugins and MCP**: `plugin-std` (static, read-only `/project/`), `plugin-web` (static, Brave key at call time), `plugin-terminal` (dynamic, no writable grants yet), `plugin-mcp-client` (dynamic via `GetDynamicTools`/`CallDynamicTool`, 12 s connect timeout, 64 KiB max result). Sidebar **Plugins** browser + composer **All installed / subset / None** chooser.
- **Memory**: 3-way split (Public history in `runvil-journal`, Model history in `runvil_context::Conversation`, Live state). No cross-chat long-term memory, automatic compaction persistence, or journal pruning yet.
- **Approvals**: decentralized (plugins own policy/fields; host renders generic card). Actions: **Allow once**, **Deny**, and in-memory **Disable approvals until restart**.

## 5. Speech / voice

- Not built today in `runvil-assistant`. `design/reserve/voice.md` documents ChatGPT/Codex live voice and dictation as a future reference only.

## 6. Desktop, mobile, and cross-surface

- Built today: Windows desktop portable ZIP only (Tauri 2.11 + WebView2). CI runs headless UI checks, Rust lint/tests/boundary checks on self-hosted Windows runners, plus manual `ui-smoke.yml`.
- Narrow-window ergonomics expand Files and previews to fill the window.
- Mobile remote control (`design/reserve/mobile.md`) and OS notifications are future references only.

## 7. Built today vs design intent and upstream gaps

- **Design intent (not shipped today)**: multi-root projects, branch tracking, file editing/artifact viewer + LaTeX/PDF, automatic context compaction persistence, Goals/Persistent modes, typed user-input questions, OS notifications, isolated built-in browser view, unified action registry / slash commands beyond `/model`.
- **Blocked on upstream Runvil gaps (`runvil-gaps.md`)**: writable terminal workspace grants, `runvil-plugin-git` diff service, local Skills API, structured STD failure outcomes, journal retention/compaction, and outbound web domain filtering before request.
