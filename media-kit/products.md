# Runvil Product Suite

This document is the shared marketing and visual-direction brief for the Runvil product family. Every product is described in its finished state so website copy, READMEs, and artwork tell one consistent story.

## The shared foundation

Runvil runs AI prompt pipelines written in a single Markdown file. Prose guides the model, and embedded Lua controls branching, loops, tools, parallel work, and state. Every product in the suite shares the same prompt format, the same model role system (`default`, `strong`, `fast`, `small`, and `creative`), the same secure OS credential store, and the same recorded run history.

## 1. Runvil Agent

Runvil Agent is the command-line tool and MCP service for writing, running, debugging, and optimizing Runvil prompts from the coding harness you already own.

Point Claude Code, Cursor, Grok Build, Antigravity, Codex, or any MCP client at the Runvil Agent MCP server and your existing assistant gains a complete prompt engineering workflow without forcing you into a new editor.

What it does:

- Runs Markdown and Lua prompts directly from the terminal, as background jobs, or through MCP.
- Ships a built-in help system that gives both humans and coding agents task-oriented docs, worked examples, and exact tool schemas on demand.
- Supports time-travel debugging: record runs, pause at breakpoints, launch or stop work cleanly, inspect intermediate state, and replay downstream edits without repeating earlier model or web calls.
- Tracks token usage by section and call so you can spot waste and tighten prompts deterministically.
- Configures API keys and local model endpoints through a simple local browser console backed by your native OS credential store.

Best visual framing: flat dark desktop window, contextual callout pop-up, modal dialog, and crisp dark terminal or credentials views.

## 2. Runvil Workshop

Runvil Workshop is a fast, project- and editor-oriented desktop IDE written in Rust. It feels familiar if you live in Visual Studio Code, with a built-in agent window sitting directly beside your files and editor.

Open a folder, edit code and Markdown prompts side by side, run agents against local or cloud models, and review every recorded run without leaving your project workspace.

What it does:

- Organizes work around repositories, folders, files, and tabs.
- Pairs a native Rust editor with a live agent window where every agent is a Runvil prompt you can inspect, customize, or swap.
- Streams runs with full visibility into tool calls, citations, edits, and recorded history.
- Works offline or online using the same OS credential store and model roles configured once in Runvil.

Best visual framing: flat tilted desktop window with left icon rail, code or prompt content, and optional flat contextual callout pop-up.

## 3. Runvil Assistant

Runvil Assistant is a focused, thread-based desktop and mobile workspace built around ongoing conversations and tasks, similar in flow to Codex.

Where Workshop centers on a project tree and code editor, Assistant centers on threads. You start a task, talk through it, attach context, review results, and keep every thread moving in parallel without opening a full IDE.

What it does:

- Uses a clean thread-first conversation flow for delegating, reviewing, and steering AI work.
- Brings research, files, and prior run results straight into the active thread with one click.
- Keeps multiple independent tasks organized as readable, resumable threads backed by recorded Runvil runs.
- Lets you move smoothly between desktop and phone while keeping the same account, models, and history.

Best visual framing: flat window or mobile phone frame showing clean thread cards, highlighted excerpts, and a single clear primary action.

## 4. Teach Pad

Teach Pad is an interactive learning app for iPad that turns structured lesson packs into a calm, personal tutor.

Load a lesson pack, open it in landscape on your iPad, and learn a subject through guided explanations, worked examples, and interactive back-and-forth with an AI instructor powered by Runvil prompts.

What it does:

- Loads self-contained lesson packs for any subject, from programming languages and systems design to math and writing.
- Adapts pacing, hints, and examples to what you understand right now instead of marching through a static textbook.
- Pairs focused lesson content on one side with interactive review, practice, and AI Q&A on the other.
- Remembers where you left off across sessions so each sitting picks up cleanly.

Best visual framing: real iPad held in someone's hands in landscape orientation, showing a clean two-column dark glass lesson and AI guidance interface.

## 5. Runvil Nexus

Runvil Nexus is the cloud or self-hosted collaboration server that connects people, research, plans, and agents across a team. *"Share the plan before you write the code."*

Publish a Markdown plan, invite teammates to review specific passages, attach prior research directly to a decision, and bring a colleague's evidence into your active local agent session with one click.

What it does:

- Stores immutable published revisions, anchored review threads, and attributed contributions linking evidence to decisions.
- Delivers teammate research straight into your running agent session via **Add to Context** while treating shared material strictly as quoted data.
- Captures team discussions and voice huddles with Scribe-generated briefs, decisions, open questions, and speaker attribution.
- Provides private Skillgate transcript coaching, reusable tool pipelines (What to Steal, Architect, Library Review), and cross-project discovery that respects strict audience privacy.
- Runs as a cloud service or a self-hosted deployment with your own OAuth providers, invitation rules, and encrypted PostgreSQL storage.

Best visual framing: flat dark desktop window with flat overlay callout (`popup-and-callout.md`), modal sharing dialog (`dialog.md`), and three-stage pipeline or revision flow (`04-three-stage-flow`).

## 6. Voice and Speech (Across Every Product)

Speech-to-text is built into every product in the Runvil suite so you can talk directly to the Agent, Workshop, Assistant, Teach Pad, and Nexus.

What it does:

- Lets you dictate prompts, questions, review comments, and replies naturally instead of typing.
- Works directly inside each app with the same fast, low-friction voice control whether you are at your desk, walking with your phone, or holding an iPad.
- Feeds transcripts straight into the active prompt, thread, lesson, or huddle so voice becomes a first-class input everywhere in Runvil.

Best visual framing: phone app or clean flat callout overlay featuring a minimal amber voice indicator and concise transcript snippet.

## Product lineup at a glance

| Product | Primary mental model | Where it lives | Core visual template |
| --- | --- | --- | --- |
| Runvil Agent | CLI + MCP engine for your existing harness | Terminal, browser console, MCP | `desktop-window.md`, `popup-and-callout.md`, `dialog.md` |
| Runvil Workshop | Project- and editor-oriented IDE (like Visual Studio Code) | Desktop (Rust) | `desktop-window.md`, `popup-and-callout.md` |
| Runvil Assistant | Thread-based conversation workspace (like Codex) | Desktop, phone | `phone-app.md`, `popup-and-callout.md`, `desktop-window.md` |
| Teach Pad | Interactive learning app with lesson packs | iPad (landscape) | `tablet-landscape.md` |
| Runvil Nexus | Team collaboration server for plans, research, and reviews | Cloud or self-hosted web service | `popup-and-callout.md`, `dialog.md`, `desktop-window.md` |
| Voice and Speech | Talk to every Runvil app | Cross-product | `phone-app.md`, `popup-and-callout.md` |
