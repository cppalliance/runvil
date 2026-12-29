# Runvil Nexus - Internal Product Facts

Source: `rv-nexus/` (`README.md`, `INSTALL.md`, `AGENTS.md`, all 12 docs under `design/`, `migrations/0001`-`0007`, `src/`, `deploy/`, `web/`).

## 1. Product identity and core premise

- Name: **Runvil Nexus** (**the Nexus**). Tagline: *"Share the plan before you write the code."*
- Premise: human judgment is the scarcest resource on an AI-accelerated team; one timely question, counterexample, or linked finding can redirect days of machine work. *"The choice to bring an existing piece of knowledge to someone's attention is itself a contribution."*
- Boundary: coordinates knowledge exchange and authorized server inference on shared material. Never schedules dev workers, builds products, checks out repos, hosts shells, or controls local coding agents.
- Hosting model: self-hosted per org, hosted multi-org, or dedicated isolated deployments; developers can connect to several Nexus servers simultaneously.
- Visual identity rule (`rv-nexus/AGENTS.md`): **avatars are ALWAYS rounded rectangles (23% corner radius), never circles** - photos, initials, and placeholders at every size.

## 2. Core workflows (founding design)

- **Publication and live review**: author publishes an immutable revision snapshot (local edits remain private). Presence shows rounded-rectangle avatars for active viewers. Anchored review threads persist asynchronously across revisions without auto-resolving. Drag-or-pick contributions link a pinned research passage to a plan passage with explanation.
- **Add to Context / Send to Agent**: one click injects pinned attributed text into the recipient's local active session (never just a link). Trust boundary treats shared reports as quoted data (cannot grant tool permissions or control the session). Handles multiple sessions, busy queueing, large-report digests, multi-select comments, and Markdown export fallback.
- **Conversations, huddles, and Scribe**: two transcript sources (published agent conversations with redaction/audience preview, and in-app DMs/group chat/threads/voice huddles). Scribe produces both a 5-minute brief and attributed detailed minutes (proposals, objections, decisions, actions, open questions, polls) while tracking uncertain attributions and keeping transcript, minutes, and confirmed decisions distinct.
- **Cross-project discovery**: *"Partition by trust. Organize by project. Discover by relevance."* One identity navigated by person, project, community, or subject. Private items never leak existence, hints, or match counts.

## 3. Skillgate and learning from transcripts (design)

- Evaluates the relationship between a model reply and the human's response (e.g. *"Show me."* depends on the prior turn).
- Three ordered classifications per human turn: **Fabrication** (contradicted claim), **Reactive** (engagement graded 0 to 3), **Proactive** (new direction, ungraded).
- Windowing: up to 20 human turns per window, carrying following model reply as context. Independent compression down to one unnumbered sentence with inspectable underlying turns.
- Default privacy: private coaching requested by the subject only (no team feed, badge, rank, or routine admin view).
- **Make How-To** distills principles and rationales from a person's own words with evidence packets (cited examples: 120-rule AI-tools manual from 89 transcripts; Rust Rulebook).

## 4. Tools, pipelines, and experiments (design)

- Two catalog forms: **Markdown instructions** (any harness) and **Runvil prompt** (Markdown + Lua orchestration on Runvil Engine).
- Named methods and pipeline: **What to Steal** (comparative research) -> **Architect** (handoff plan consolidation) -> **Library Review** (caller-position declaration review before revealing implementation) -> **Foreman** (declaration-level review), plus **The Briefer** example (cited 50 rounds; 29 fresh reports, 2,292 model calls).
- Edition pinning (adopted editions never silently mutate), explicit capability/data-leaving confirmation, and structured experiment records with side-by-side comparison.

## 5. Privacy, authority, and selective sharing (design)

- Distinct authorizations for publishing, transcribed huddles, research offers, sending passages to agents, tool visibility, and private assessments.
- Audience tiers: private, named people, group/project, organization, public. Derived material (indexes, summaries, embeddings, previews, caches) inherits intersection of input audiences; grants re-checked at retrieval, delivery, and publication.
- No-oracle rule: non-members cannot infer private items exist via search, counts, links, notifications, or summaries.
- Operator honesty: hosted servers' operators can still see processed data; local-only option remains important.

## 6. Inference on the Nexus (design)

- Cost ladder: SQL joins -> exact/symbol search -> semantic + link retrieval -> cited model comparison -> human decision.
- Bounded server workflows (natural fit: Runvil Engine) with explicit triggers, scope, budgets, idempotency, and interruption budget.
- Conflict-detection restraint: checks scope and adoption status before alerting to avoid false alarms. Inspectable permission-filtered RAG pinned to revisions.

## 7. Server architecture and what is built today

### Built today (`rv-nexus/`)
- Rust crate `nexus` v0.1.0 (Rust 2024, `unsafe_code = "forbid"`), embedding built web assets: `axum 0.8` (`ws`), `sqlx 0.8.6` (PostgreSQL 17), `tokio`, `openidconnect 4`, `jsonwebtoken 9`, `ring` (AES-256-GCM), `lettre` (SMTP/TLS), `reqwest 0.12`, `jpeg-decoder`, `psl`, `sha2`.
- Frontend: TypeScript 5.9, esbuild, CodeMirror 6, `markdown-it`, `valibot`, Inter/Manrope/Newsreader fonts. Static docs site served at `/docs/`.
- Migrations `0001`-`0007`: users/identities/sessions/setup_links/attempts/domains/providers/audit, `installation` local-test mode lock, encrypted provider credentials + GitHub manifest setup, membership revisions, operators/registration policies/SMTP mail/invitations, admin login transfer, and workspace tables (`documents`, immutable `editions`, `readers`, `edition_access`, `messages` with quote + idempotent operation, `thread_state` with seen/muted).
- Workspace API (`/api/v1`): `/home`, `/live` WebSocket (`refresh-v1` coalesced invalidation), `/documents`, `/editions`, `/publish` (`snapshot`/`restore`/`revoke`), `/thread` (`send`/`seen`/`mute`). Limits: 1 MiB UTF-8 `.md`/`.markdown`, 128 MiB/workspace, 500 B note, 8,000 B message, 2,000 B quote, 12 live tabs/member. Optimistic `generation` checks on draft saves.
- Auth and admin: `nexus admin-link`, Google/GitHub/Microsoft/Facebook/Apple OAuth + optional Auth0 broker, domain/wildcard rules, invitation-only/review/automatic registration, SES/Gmail/SMTP mail with test-before-save, 192x192 JPEG custom avatar crop/validation, `NEXUS_LOCAL_TEST=true` loopback mode.
- Security: strict `Host`/`Origin`/`x-nexus-request` CSRF guards, `no-store`/`nosniff`/`no-referrer`, strict CSP, request timeouts.
- Deployment: local Docker Compose (`127.0.0.1:18080:8080`, `Start-Nexus.ps1`) and production single-host Compose (`postgres:17-alpine` + read-only `nexus` + `caddy:2-alpine` on 80/443 with custom domain or shortlived IP cert), plus AWS Lightsail scripts (`deploy/pack.ps1`, `publish.ps1`, `lightsail.yaml`, `install.sh`).

### Built today vs founding design
- Shipped: browser Markdown workspace (draft/preview/split), immutable snapshots, per-edition sharing, quoted edition discussions, 1:1 DMs, online roster, Docs reader, full auth/admin/SMTP/OAuth, single-host Compose/Caddy deployment.
- Design intent not built yet: editor/Workshop **Add to Context** delivery, passage-level anchor relocation, Git export/import, voice huddles + WebRTC + Scribe, Skillgate + Make How-To, in-product tool/pipeline catalog + experiments, cross-project pgvector/RAG search, hosted Runvil Engine inference, durable event cursors, object storage for media, and multi-host managed cloud deployments.
