# TeachPad - Internal Product Facts

Source: `teachpad/` (`README.md`, `vision.md`, `docs/`, `crates/`, `ui/`, `.github/workflows/`) and `teachpad-lessons/` (`dist/manifest.json`, `lessons/secret-life-of-tracks/`, `scripts/build.mjs`).

## 1. Product identity and platform/tech stack

- Tagline: *"A living textbook with a tutor beside every lesson."* (`com.runvil.teachpad`, version 0.1.0, BSL-1.0, repos `cppalliance/teachpad` and `cppalliance/teachpad-lessons`).
- Two-pane layout: interactive lesson on the left (white page, serif default; blue info, yellow note/hint, red quiz, green progress callouts) and live dark tutor chat on the right (`#141416`, sans). Home/library uses warm paper (`#f6f3eb` page, `#fffefa` paper, `#133d38` pine).
- **Platforms built today**: **Desktop only** (Windows x64 setup exe, macOS arm64/x64 dmg, Linux amd64 deb/AppImage) plus loopback browser mode. Installers are currently unsigned.
- **iPad status**: concept only (`images/ipad-winter-*.png` mockups; `vision.md` lists tablet under **Next**).
- Rust workspace (1.99, edition 2024): `teachpad-session`, `teachpad-demo`, `teachpad-server` (Axum 0.8 + `rust-embed`), `teachpad-desktop` (Tauri 2, 1280x800 default, min 720x480), `teachpad-installer`.
- Web UI (`ui/`): TypeScript 7, esbuild (`index.html`, `app.js`, `app.css`, `microphone.js` AudioWorklet), Zod schemas, `marked` + `DOMPurify` (no React).
- Pins `cppalliance/runvil-core` (`runvil-context`, `runvil-host`, `runvil-speech`, `runvil-types`).

## 2. Lesson pack format and sample subjects

- Self-contained `.teachpad` ZIP archive (format `1`). Limits: max 64 MiB compressed and expanded, max 1,024 entries, max 64 KiB per metadata/guide file, max 32 KiB combined teaching context, ASCII filenames.
- Required root contents: `manifest.json` (`format`, `id`, `revision`, `locale`, `title`, `summary`, `author`, `style`, `accent`, `level`, `estimatedMinutes`, `prerequisites`, `cover`, `entry`, `plan`), `plan.json` (milestones with `title`, `objective`, optional `tutor` guide), `web/` assets, optional `tutor/` guides.
- Catalog (`teachpad-lessons/dist/manifest.json`) published to GitHub release tag `catalog` with SHA-1/SHA-256 hashes and content-addressed assets.
- Host/pack contract (`MessageChannel`): parent sends `teachpad:start` with checkpoint/pageContext/review flags; pack posts `{previous, next, place, checkpoint, page?}` (`page` includes `id`, `number`, `title`, author `system` advice, `user` task framing without answer keys).
- **Published lesson today (1 pack)**: **The Secret Life of Tracks** (`org.teachpad.secret-life-of-tracks`, rev 2, Beginner, 110 min, ~57 MB). Five US wildlife tracking walks: Winter (Acadia, Maine), Beach (Assateague Island, Maryland), Desert (White Sands, New Mexico), Forest (Shenandoah, Virginia), Swamp (Big Cypress, Florida). Mixes field photos with explicitly labeled generated reconstructions.
- Local JSON scripts (preview only, not on Home): examples include `contact-sheet.json`, `sharing-oranges.json`, `straw-poll.json`.

## 3. Core learning UX and interactive tutoring

- **Home / Library**: synced lesson cards with cover, summary, author, level, duration, **Start lesson**, **Refresh**, and offline fallback (`Offline · N saved lessons`).
- **Packed lesson mode**: sandboxed `iframe` (`allow-scripts allow-downloads`, no network/same-origin) with host Home/Previous/Next and up to 2 lesson actions. Inside **The Secret Life of Tracks**: Field guide index, switchable viewpoints, randomized **I'm ready** photo hunts, **Pin the evidence** photo marking, two-form Field exam (Form A / Form B), downloadable field notes export.
- **Scripted textbook mode**: 21 page commands covering organization (`new_page`, `continue_button`), content (`exposition`, `footnote`, `bar_chart`, `tree_diagram`, `timeline`), callouts (`tip`, `key_idea`, `remember`, `tailored_for_you`, `hint`), assessment (`pop_quiz`, `short_answer`, `short_essay`, `try_it` - text only, no code execution, `quiz_result`), and progress display (`milestone`, `progress`, `section_complete`, `success`).
- **Tutor chat panel**: streaming Markdown, typing dots, suggestion chips, Copy, Regenerate, Enter/Shift+Enter composer, status light (ready/thinking/receiving/offline).
- **Expert review mode (`--review`)**: unlocks direct index jumps, gate skipping, Form A/B switching, and local note capture to `Documents/TeachPad Reviews` (`notes.json`, `review.md`). **Save review** uses Gemini to format raw notes into Markdown.

## 4. AI backend and Runvil integration

- Model: Gemini 4 Hydrogen (`gemini/gemini-4-hydrogen`) with low thinking effort, via Runvil `KeyStore::open_default()` or `GEMINI_API_KEY`.
- Turn loop built on `runvil-context` + `runvil-types`: max 4 model calls/turn, 90 s timeout.
- Tools: `read_page` (scripted lessons) and `grade` (`"correct"` or `"incorrect"` verdict + feedback).
- Prompt isolation: author `system` advice quoted as non-authoritative data; author `user` framing separated from student message. Tutor receives **text context only** (cannot see lesson frame pixels or images).

## 5. Progress tracking, assessment, and mastery

- Choice quizzes (single-choice and select-all): answer key stays in Rust; wrong picks disabled with per-option feedback.
- Free-text/code quizzes: `open`, `submitted`, `right`, `wrong`; failed grading allows `retry <quiz-id>`.
- Sample pack Form A / Form B exam switches forms on miss/clue and distinguishes unseen solves from coached practice; checkpoints persist in browser session storage for the current tab + downloadable field notes.
- **Not built today** (`vision.md` / research only): cross-session student model (BKT/PFA), Lua mastery-gate engine, spaced repetition scheduling, `"partly right"` grading verdict, server-side persistent lesson progress (keeps last 3 opened lessons in memory).

## 6. Speech / voice

- **Dictation (STT) - built and working**: local on-device via `runvil-speech`. Streaming WebSocket `/speech/live` (24 kHz PCM16, live waveform, progressive underlined preview) + fallback `POST /speech` (16 kHz WAV, max 4 MiB). 2-minute cap. Models cached in `~/.runvil/speech`. Audio stays local.
- **Read-aloud (TTS) - not built**: speaker icon and animated wave CSS exist as a visual placeholder only.

## 7. Offline, privacy, and packaging

- Catalog syncs from GitHub releases into local cache (Windows: `%LOCALAPPDATA%\TeachPad\lessons`), verifying UTC `updatedAt`, size, SHA-1, SHA-256. Packs, hunts, exams, and choice quizzes work fully offline; dictation works offline once models download; tutor chat/grading/review formatting require internet + Gemini key.
- Strict CSP on shell and sandboxed lesson iframe (`default-src 'none'`, no network/host storage). External links open in system browser.
- Local dev flags: `--lessons <folder>` (offline catalog), `<file>` (single archive/script preview), `--review`, `--port`, `--fast`, `--ui`.
