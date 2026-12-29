# Runvil Workshop - Internal Product Facts

Source: `runvil-workshop/`, `runvil-design/specs/vscode/ui-catalog.md`.

## 1. Product identity and architecture

- Cross-platform Rust desktop IDE (`cppalliance/runvil-workshop`, version 0.3.1, Rust 2024, BSL-1.0) that opens a folder, edits files, and runs a native Rust chat loop beside the editor.
- Tauri v2 (`~2.11`) wrapping an in-process Axum `0.8` loopback server (`127.0.0.1:0`). Unsafe code is isolated to `crates/workshop/desktop/src/bridge.rs` (Windows COM).
- UI stack: TypeScript bundled with `esbuild` and embedded via `rust-embed` (no React). Uses `dockview` (`^8.3.1`), CodeMirror 6 (JS, JSON, Markdown, Python, Rust, YAML, legacy modes), TipTap 3 composer, `marked`, `dompurify`, `shiki`.
- Three npm workspace packages under `crates/workshop/`: `ui`, `platform` (registries for actions, commands, menus, keybindings, context keys, panels, quick access, services, status bar), and `look` (Cursor Dark tokens, codicons, modal, dropdown, toast, progress, shimmer).
- Key Rust crates: `build-ui`, `build-workshop`, `build-xtask`, `desktop`, `server-api`, `server`, `protocol`, `registry`, `support`, `menu`, `status`, `user-state`, `workspace` (confined roots + `.rvwork` Turso SQLite documents), `agents`, `tools`, `turn` (max 32 rounds, max 128 calls).
- Pinned to `cppalliance/runvil-core` for `runvil-context`, `runvil-host`, `runvil-prompt`, `runvil-speech`, `runvil-types`, `runvil-plugin-sdk`, and 5 static Plugins.

## 2. Implemented features in `runvil-workshop` today

- **Editor**: multi-tab CodeMirror 6 with untitled buffers, Save / Save As / Save All / Revert, Reopen Closed (`Ctrl+Shift+T`), four directional splits, Find/Replace (`Ctrl+F`, `Ctrl+H`), Go to Line (`Ctrl+G`), Go to Bracket, comments, indent/outdent, line move/copy/duplicate, multi-cursor, smart select, Word Wrap (`Alt+Z`), Column Selection, whitespace/control chars toggles, diagnostics navigation (`F8`/`Shift+F8`).
- **Workspace and `.rvwork` documents**: Explorer tree (`Ctrl+Shift+E`, toggle `Ctrl+B`), Open File/Folder, Add Folder, drag-and-drop granting. All filesystem access is jailed to granted roots in `workshop-workspace`. `.rvwork` Turso documents store grants, native window geometry, dock layout, expanded folders, and closed editor stack. Quick Open (`Ctrl+P`) and Open Recent.
- **Agent chat window and panel**: right-zone dockview panel (`Ctrl+L`/`Ctrl+I`, new chat `Ctrl+Shift+L`/`Ctrl+Shift+I`, detached New Agents Window `Ctrl+Alt+N`). Multiple renameable tabs, TipTap composer, streaming markdown transcript, tool call lines, collapsible sections, web hover cards, mode chip (`Ctrl+.`), model picker (`Ctrl+/`), Stop (`Ctrl+Shift+Backspace`). History is in memory for the process lifetime.
- **Five statically linked Plugins** (`runvil-workshop --plugins`): `bashkit` (`Shell`), `mcp` (`runvil/mcp`), `std` (`Read`, `ListDir`, `Grep`, `Write`, `StrReplace`, `Delete`), `terminal` (`exec_command`, `write_stdin`), `web` (`web_fetch`, `web_search`). Optional dynamic Plugins dir via `[agents] plugins` in `workshop.toml`.
- **Run window**: read-only prompt contract inspector (`POST /prompts/contract`) showing declared tool metadata, `runvil` major version, `max_tool_iterations`, `uses` Packs, and model role requirements. Does not execute prompts or stream run logs yet.
- **Chrome and quick access**: Command Palette (`Ctrl+Shift+P`/`F1`), `?` help, `:` go-to-line, full screen (`F11`), zoom, primary/secondary sidebar toggles, status bar with busy/idle activity + mic level meter, account-scoped `ui-state.json` persistence.
- **Stubbed menu rows** (registered disabled today): Auto Save, Close Folder, Keyboard Shortcuts, Snippets, Themes, Search in Files, Source Control, Output, Terminal panel/split, Zen Mode, Centered Layout, Minimap, Breadcrumbs, Sticky Scroll, grid presets, nav Back/Forward, tab Pin/Close Right/Close Saved/Close All, Release Notes, Issue Reporter.

## 3. Target IDE capabilities to include (VS Code / Cursor parity, minus compiler & LSP)

- **Editor**: tab pinning, preview tabs, Close Saved/Right/All, grid presets, Zen Mode, Centered Layout, Auto Save, minimap, sticky scroll, file-path breadcrumbs, syntax/indent code folding, Markdown preview, image/binary viewers, Settings and Keyboard Shortcuts editors, Welcome screen.
- **Project tree**: create/rename/delete/move/copy with confirmation, Open Editors section, git status decorations, drag-and-drop reordering, multi-root workspace management.
- **Workspace search**: Find and Replace across files (`Ctrl+Shift+F`/`Ctrl+Shift+H`) with match case, whole word, regex, include/exclude globs, results tree, Search Editor.
- **Source Control and diff**: Git status, stage/unstage, commit, status-bar branch indicator, side-by-side and inline diff editors (also used to review agent edits), merge conflict markers.
- **Integrated terminal and output/logs**: bottom panel (`Ctrl+J`), interactive terminal sessions (new, split, profiles, find), read-only Output / run log viewer with channel picker, filtering, and auto-scroll.
- **Agent window**: persistent chat history, live run log streaming beside prompt contract inspection, inline diff review of agent edits.
- **Workbench chrome**: unsaved-changes prompts, notification center / Do Not Disturb, color/icon themes, keybinding customization, focus navigation.
- **Plugin boundary**: native Runvil Plugin SDK (`runvil-plugin-sdk`) only.

## 4. Explicit exclusions (out of scope)

- **Compiler integration**: no build system orchestration, compiler invocation pipelines, compiler diagnostic parsing, or build/task runner integration.
- **Language server / LSP integration**: no LSP client or language servers. Excludes Go to Definition (`F12`), Declaration, Type Definition, Implementation, References (`Shift+F12`), semantic workspace/document symbols (`Ctrl+T`, `Ctrl+Shift+O`), Rename Symbol, semantic hover/inlay hints/CodeLens, signature hints, and semantic Problems diagnostics.
- **Also excluded**: VS Code extension host/marketplace, debuggers/DAP/breakpoints, remote SSH/tunnels, Settings Sync.

## 5. Speech / voice (built today)

- Local streaming dictation end-to-end via `runvil-speech` (`/v1/realtime` WebSocket).
- Entry points: microphone button in empty chat composer or `Ctrl+Shift+Space` (`Cmd+Shift+Space` on macOS).
- Live red indicator + status-bar level meter, dim interim text refined before finalizing, single-step Undo restores replaced selection, Enter sends visible draft.
- First use downloads Whisper + Silero VAD models into `~/.runvil/speech`. Audio stays local; chat receives only text the user sends.

## 6. Packaging, updates, and connection model

- Built with `cargo workshop` (debug) and `cargo workshop bundle` (release).
- Windows: NSIS installer (`%LOCALAPPDATA%\Runvil`, embedded WebView2 bootstrapper). macOS: `Runvil.app`. Linux: AppImage.
- Signed auto-updates via `tauri-plugin-updater` checking `github.com/cppalliance/runvil/releases/download/workshop-latest/latest.json`.
- Direct inference via `runvil-host` (`BrokerPool`) - no separate daemon required. Credentials come from `runvil login` (`KeyStore::open_default()`).
- Optional `workshop.toml` beside executable, cwd, or `~/.runvil/workshop.toml`. Single TLS backend (`aws-lc-rs`).
