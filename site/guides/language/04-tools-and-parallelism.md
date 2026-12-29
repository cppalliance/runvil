# Tools, Packs, and Parallel Tasks

Use `tools.call` when Lua knows exactly which operation to run. Use `tools.offer` when the model should decide. For independent items, run workers in parallel with `tasks.fanout`; for ongoing two-way coordination, use `tasks.spawn`.

## Declaring Packs with `uses:`

Packs supply built-in tools and optional Lua preludes. List the Packs you need in frontmatter:

```yaml
uses: [std, urls]
```

| Pack | Purpose | Representative entry points |
|---|---|---|
| `std` | Read, search, and edit granted files without shell commands | `std/dir`, `std/glob`, `std/grep`, `std/read`, `std/replace`, `std/write`, `std/rm` |
| `web` | Search and fetch remote content | `web.fetch_to_store(path, url)`, `web/fetch`, `web/search`, `web/download` |
| `urls` | Resolve, normalize, deduplicate, extract, and validate URLs locally | `urls.resolve`, `urls.canonical`, `urls.dedup`, `urls.extract`, `urls.is_public_web` |
| `lexical` | Synchronous text normalization, chunking, BM25, fuzzy match, clustering, and dedup | `lexical.bm25`, `lexical.fuzzy_match`, `lexical.excerpt`, `lexical.dedup`, `lexical.keywords` |
| `rag` | Run-local document index shared across sections and tasks (`lexical`, `semantic`, or `hybrid`) | `rag.create`, `rag.add`, `rag.query`, `rag.context`, `rag.remove`, `rag.clear` |
| `mcp` | Call and offer tools from configured MCP servers | `mcp:servers()`, `mcp:tool(server, name)`, `mcp:offer(...)`, `mcp:offer_dynamic(...)` |
| `terminal` | Run system commands in a granted native directory (including PTY sessions) | `terminal.shell()`, `terminal.run(cmd)`, `terminal.start`, `terminal.write`, `terminal.poll` |
| `bash` | Run a self-contained shell script in a fresh interpreter each time | `bash/shell` |

## Calling and offering tools

- **`tools.call(id_or_tool [, args_table])`** runs a catalog or section-local tool directly from Lua without offering it to the model. Arguments default to `{}`. Tool errors raise with `err.kind == "tool"`. Tools with `model_only_call == true` reject direct Lua calls with `model_only_tool`.
- **`tools.offer([target])`** adds tools to the **Static Set** shown to the model on every round of `models.loop()`.
- **`tools.offer_dynamic([target])`** adds tools to the **Dynamic Set**. The model discovers and invokes them via `GetDynamicTools` and `CallDynamicTool`.

Both offer functions return `nil` and accept a tool ID (`"std/read"`), a Pack ID (`"std"`), a Tool or Pack handle, `tools.packs`, or a flat list of up to 100,000 targets. A static offer always wins over a dynamic offer regardless of order.

Make all offers **before the first round of `models.loop()`**. That round freezes both tool sets for the rest of the section entry. Start a new section to change the offered tools.

## Section-local tools and stop tools

Define custom Lua-backed tools with `tools.adhoc(attrs, handler) -> Tool`. Pass `name` (`^[A-Za-z][A-Za-z0-9_-]{0,63}$`), `description`, and optional `parameters` (either a JSON Schema object or a short map like `{ count = "integer", topic = { "string", "Subject" } }`). Short types are `string`, `integer`, `number`, and `boolean`.

Set `stop = true` to require a validated result from `models.loop()`:

```lua
local finish = tools.adhoc({
  name = "finish",
  description = "Submit the summary",
  parameters = { summary = "string" },
  stop = true,
}, function(a)
  if a.summary == "" then
    return nil, "Supply a summary"
  end
  return a.summary
end)

tools.offer(finish)
context:user(prose)
return models.loop()
```

- Returning a string, number, or `true` ends the loop with that value. A bare `return` ends with `nil`.
- Returning `nil, reason` or `false, reason` sends the reason back to the model as a tool message and continues the loop. Returning `false` alone raises.
- With a stop tool offered, plain text replies trigger a reminder to call the stop tool. The model may call at most one stop tool per turn, as its last call. Hitting `max_tool_iterations` raises `tool_loop_exhausted`.

Inside an adhoc handler, `tools.call` runs with script semantics (`pcall` catches errors, `model_only_call` stays refused). Slice or summarize large payloads before returning because the returned string goes straight back to the model.

## Parallel work with `tasks.fanout`

Use `tasks.fanout([handle,] worker, collection)` to run a relative child section once per item in a nonempty table. Each worker receives the read-only global `item` and a 1-based `sys.index`. Pass a model handle first to configure just the workers.

```lua
local worker = models.get("fast", { max_tokens = 2048 })
local results = tasks.fanout(worker, "Worker", args.urls)
var.summaries = json.array()
for i, r in ipairs(results) do
  if r.ok then
    var.summaries[#var.summaries + 1] = r.text
  end
end
```

`results` comes back in collection order. Each entry has `ok`, `text`, `item`, and `exhausted` (`tostring(r)` returns `r.text`). A worker hitting `max_tool_iterations` yields `ok = false, exhausted = true`; other failures cancel remaining workers and raise.

## Coordinated tasks with `tasks.spawn`

Use `tasks.spawn(target [, { args?, item?, index? }])` when you need explicit waits, timeouts, or message exchanges. It returns a handle `{ task = id }` (maximum call depth 8).

- **`tasks.join(list [, opts]) -> results, timed_out`** waits for all tasks in a nonempty list. Optional `timeout` is in seconds (finite, nonnegative, fractions allowed). Each position gets `{ task, ok, result }`, or `nil` if the timeout expired first.
- **`tasks.join_any(list [, opts]) -> handle, ok, result`** returns the first ready task (ties broken in list order), or `nil` on timeout.
- **`tasks.cancel(task)`** is owner-only and idempotent.
- **`tasks.pending()`**, **`tasks.ready(task)`**, **`tasks.note(text)`**, **`tasks.status(task)`**, and **`tasks.concurrency([limit])`** (default 8) let you inspect and throttle owned tasks.

A timeout leaves unfinished children running. Wait again for only those unfinished tasks. If a stuck child holds the last concurrency slot, call `tasks.cancel(child)` before issuing a new model request, tool call, `store` operation, `call`, `execute`, or `tasks.spawn`.

### Exchanging messages

Each task has one inbox across section changes.

- `tasks.send(task, text) -> bool` queues text, wakes a waiting child, or steers a running `models.loop`.
- `tasks.receive() -> string` waits for the oldest message. Use `context:user(tasks.receive())` to pass it into a model loop.
- `tasks.try_receive() -> string | nil` checks the inbox immediately without waiting.
- `tasks.reply([value]) -> string` publishes an intermediate result to the parent and waits for the next message (child tasks only).
