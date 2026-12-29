# Lua Globals Reference

Every built-in global available inside a Runvil Lua 5.5 block, grounded in `runvil-core/help/reference/`. Standard Lua libraries loaded in the sandbox are `string`, `table`, `math`, and `utf8` (with deterministic overrides documented in [Sandbox, Untrusted Input, and Safety](06-untrusted-and-safety.md)).

## Data and metadata

| Global | Type | Summary |
|---|---|---|
| `args` | Read-only table | Validated caller input matching frontmatter `args:` (defaults to optional `{ text = string }`). Reassigning or mutating raises. |
| `item` | Read-only value or `nil` | Seeded in `tasks.fanout` and `tasks.spawn(..., { item = ... })` chains. `nil` on the main walk and inside `call`/`execute`. |
| `prose` | Read-only string | Trimmed Markdown immediately above the current `lua` block. Placeholders (`{{...}}`) evaluate once on first read. |
| `var` | Guarded JSON table | Persisted across `fall-through` and `jump`. Copied into `call`, `tasks.spawn`, and `tasks.fanout` (child writes discarded). Empty in `execute`. |
| `sys` | Read-only table | Fields: `sys.when` (RFC 3339 UTC `Z`), `sys.id` (`"0.0"`), `sys.taskid` (`"0"`, `"0.0"`), `sys.section_name`, `sys.section_count`, `sys.index` (only when seeded), `sys.model` (installed after first tool dispatch). |

## Control flow and composition

| Call | Returns | Summary |
|---|---|---|
| `jump(target)` | Does not return | Relative path transfer in the current prompt. Deferred until block exit even inside `pcall`. Forbidden in `tools.adhoc` and `require` loading. |
| `call(target [, args])` | `string \| nil` | Suspends into a relative section chain of the same prompt (max depth 8). Shares `store` and tool VFS; copies `var`, model, and `tasks.concurrency`. |
| `execute(name [, args])` | `string \| nil` | Runs a linked prompt listed in `prompts:` (max depth 8). Validates `args`. Fresh `var`, fresh `store`, child's `default` model; shares tool VFS. |
| `require(path)` | `value` | Loads a rooted (`/Lib/...`) section inside the current VM and caches its return value. Bare/nil/end returns `true`. |
| `log(message)` | `nil` | Records a valid UTF-8 `Event::Lua` checkpoint in the trace and journal without adding a conversation turn. |
| `untrusted(text)` | `string` | Accepts UTF-8 string or number and returns it unchanged (envelope disabled; trust metadata stays in the log). |

## Models and conversation

| Call | Returns | Summary |
|---|---|---|
| `models.get(role_or_handle [, opts])` | `handle` | Returns an immutable model handle without changing the current selection. |
| `models.use(role_or_handle [, opts])` | `handle` | Validates and sets the chain's active model across sections. |
| `models.current()` | `handle` | Returns the active model handle. |
| `models.available([kind])` | `table` | Lists catalog handles, optionally filtered by `chat`, `embedding`, `classifier`, `speech`, `transcription`, `image`, or `video`. |
| `models.infer([handle,] prompt)` | `string` | Single user message without tools; returns visible text only. Leaves `context` and tool offers untouched. |
| `models.loop([handle])` | `scalar \| nil` | Multi-round conversation using `context` and frozen tool offers. Compacts above 85% of input allowance on shared windows. |
| `context:system(content)` | none | Appends system text or part list to this section's conversation. |
| `context:user(content)` | none | Appends user text or part list (consecutive user texts join with `"\n\n"`). |
| `context:assistant(content)` | none | Appends assistant text or part list. |

## Tools

| Call | Returns | Summary |
|---|---|---|
| `tools.call(id_or_tool [, args_table])` | `string \| table` | Calls a catalog or adhoc tool directly from Lua. Refuses `model_only_call` tools. |
| `tools.offer([target])` | `nil` | Adds tool(s) or Pack(s) to the Static Set before the first `models.loop()` round. |
| `tools.offer_dynamic([target])` | `nil` | Adds tool(s) or Pack(s) to the Dynamic Set (`GetDynamicTools` / `CallDynamicTool`). Static always wins. |
| `tools.adhoc(attrs, handler)` | `Tool` | Creates a section-local tool (`name`, `description`, optional `parameters`, optional `stop = true`). |
| `tools.get(id)` | `Tool \| nil` | Returns a frozen handle (`id`, `description`, `parameters`, `pack`, `model_only_call`, `stop`). |
| `tools.packs` | sequence | Read-only Pack handles with `tools.packs.get(name)` and `tools.packs.extras()`. |
| `tools.stats` | `table \| nil` | `nil` until first dispatched call; then holds `packs`, `tools`, and `total` counts. |

## Parallel tasks

| Call | Returns | Summary |
|---|---|---|
| `tasks.fanout([handle,] worker, collection)` | `table` | Runs relative worker per item in collection order. Entries have `ok`, `text`, `item`, `exhausted`. |
| `tasks.spawn(target [, { args?, item?, index? }])` | `{ task = id }` | Starts a child task (max depth 8). |
| `tasks.join(list [, opts])` | `results, timed_out` | Waits for all tasks (`opts.timeout` in seconds). Unfinished slots are `nil` on timeout. |
| `tasks.join_any(list [, opts])` | `handle, ok, result` | Waits for one ready task (tie-break by list order); returns `nil` on timeout. |
| `tasks.send(task, text)` | `bool` | Queues text, wakes a waiting child, or steers a running `models.loop`. |
| `tasks.receive()` | `string` | Takes the oldest inbox message or waits. |
| `tasks.try_receive()` | `string \| nil` | Non-blocking inbox read. |
| `tasks.reply([value])` | `string` | Child only: publishes intermediate scalar and waits for next message. |
| `tasks.cancel(task)` | none | Owner-only, idempotent cancellation. |
| `tasks.pending()` | `table` | Lists live owned handles in spawn order. |
| `tasks.ready(task)` | `bool` | True if complete, canceled, or has an undelivered reply. |
| `tasks.note(text)` | none | Sets the current task's progress note. |
| `tasks.status(task)` | `table` | Returns `{ target, state, section, blocked, ok, turns, tasks, depth, note }`. |
| `tasks.concurrency([limit])` | `integer` | Reads or sets admission limit (default 8; capped by enclosing limit). |

## Storage, JSON, and Markdown

| Call | Returns | Summary |
|---|---|---|
| `store.write(path, text)` / `store.append(path, text)` | none | Writes or appends UTF-8 text in the run-local memory filesystem. |
| `store.read(path [, start [, end]])` | `string` | Reads full text or 1-based inclusive line range. |
| `store.read_numbered(path [, start [, end]])` | `string` | Reads with right-aligned line numbers. |
| `store.str_replace(path, old, new)` | none | Replaces exactly one non-overlapping match or raises `anchor`. |
| `store.delete(path)` / `store.exists(path)` | none / `bool` | Removes a file/empty dir or checks existence. |
| `store.glob(pattern)` | `table` | Lexical path match (`*`, `**`, trailing `/` for directories). |
| `json.array([t])` / `json.null` | `table` / `userdata` | Empty or marked array; explicit JSON null (test with `v == json.null`). |
| `json.encode(value [, opts])` / `json.decode(text)` | `string` / `value` | Compact sorted-key JSON (8 MiB / depth 127 decode limit). |
| `json.encode_lines(list [, opts])` / `json.decode_lines(text)` | `string` / `table` | JSON Lines encoding and decoding. |
| `markdown.parse(text)` / `markdown.render(blocks)` | `table` / `string` | Parse CommonMark (1 MiB limit) into block tables and render via `source`. |
| `markdown.section(blocks, path [, selector [, n]])` | `block` | Rooted (`/Top`, `//Name[-1]`) lookup; raises on miss. Use `markdown.section_or` for `nil`. |
| `markdown.select(blocks, selector)` | `table` | Recursive block search across all sections in file order. |
| `prompt.section(path [, selector [, n]])` | `string \| block` | Reads running prompt (relative or rooted `/Top`). Use `prompt.section_or` for `nil`. |
