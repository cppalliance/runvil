# Sandbox, Untrusted Input, and Safety

Runvil runs every `lua` block in a deterministic Lua 5.5 sandbox and treats external content strictly as data. Knowing what the sandbox omits, what it changes, and how tool offers protect a model loop prevents subtle replay bugs and prompt injection failures.

## Lua 5.5 sandbox

Runvil loads `string`, `table`, `math`, and `utf8`. It omits `io`, `os`, `package`, `debug`, and `coroutine`.

To keep execution and replay deterministic, the Engine modifies these standard behaviors:

- **`pairs` and `next`** visit positive integer keys first in ascending order, then booleans, other numbers, and strings. A custom `__pairs` metamethod overrides order for `pairs`.
- **`table.sort`** uses a stable merge sort so equal elements preserve their input order.
- **`math.random`** is seeded from the run seed and the section entry ID (`sys.id`).
- **`tostring` and `string.format`** omit memory addresses. The `%p` format raises an error.
- **`setmetatable`** rejects `__gc` and `__mode`.

## Untrusted input and `untrusted(text)`

`untrusted(text) -> string` accepts a UTF-8 string or number and returns it unchanged. Invalid UTF-8 or other types raise `lua_runtime`.

The Engine intentionally disables warning banners, XML tags, and escaping for both `untrusted(text)` and tool responses. Trust metadata stays available in the run log, but the model sees the raw text.

Because external text can carry instructions aimed at hijacking the model, defend at the boundary rather than relying on wrappers:

- Treat web pages, files, tool outputs, MCP descriptions, and RAG chunks as untrusted data.
- Limit the tools offered to any model loop that reads external content. For example, do not offer write tools or `rag/add` to a loop whose job is only summarizing or verifying sources.
- Put known operations and strict checks in Lua with `tools.call` instead of letting an untrusted-content loop invoke arbitrary tools.
- When passing external text through `tools.adhoc`, slice or summarize large results in Lua so they do not crowd out system instructions.

## Model and tool capability limits

- **Minimum context and thinking:** Frontmatter `models:` checks requirements on a fresh run before Lua executes. For example, `models: { strong: { min_context: 16384, thinking: true } }` enforces a known window of at least 16,384 tokens with thinking enabled.
- **Role scoping across replay:** If a run switches a role to a different provider during replay after the cutoff, the new request can send earlier conversation content to that provider. Verify the provider before continuing past a cutoff.
- **Pack availability:** If a prompt references a tool whose Pack is unavailable in the host roster, the Engine refuses the run with `requirements_unmet` before Lua starts. This applies even if `uses:` omits that Pack.
- **Dynamic versus static offers:** `tools.offer_dynamic` keeps large tool sets out of every turn's prompt until the model calls `GetDynamicTools`. `tools.offer` makes a tool static and removes it from discovery. Both freeze on the first round of `models.loop()`.
- **Offline mode:** `--offline` blocks live inference, Brave search, and outbound MCP calls, while still running Lua, local tools, and file writes. Never assume `--offline` prevents disk or store writes.

## Output size and truncation

`models.loop` enforces `max_tokens` per round and runs compaction above 85% of the input allowance on shared windows. Tool outputs and `web.fetch_to_store` have their own limits (for example, `web.fetch_to_store` has an 8 MiB input limit and a 16 MiB Plugin result limit including headers). Always check returned error fields and output formats: for example, `web/fetch` can return an HTTP error as ordinary text instead of raising a tool error.
