# Worked Example: Parallel Digest Pipeline

This complete prompt summarizes a list of documents in parallel and joins the summaries in input order. It puts the expensive model calls in `## Summarize` and the layout in `## Format` so you can revise formatting offline using replay.

## The prompt (`digest.md`)

````markdown
---
name: digest
description: Summarize documents in order.
runvil: 0
args:
  type: object
  properties:
    docs:
      type: array
      items: { type: string }
  required: [docs]
---

## Summarize

```lua
var.summaries = json.array()
if #args.docs > 0 then
  local results = tasks.fanout("Worker", args.docs)
  for i, result in ipairs(results) do
    assert(result.ok, "Incomplete summary " .. i)
    var.summaries[i] = result.text
  end
end
```

### Worker

Summarize this document in one sentence.

{{item}}

```lua
return models.infer(prose)
```

## Format

```lua
return table.concat(var.summaries, "\n\n")
```
````

## Why each piece is shaped this way

- **`## Summarize` owns the expensive work.** It validates the result of every worker with `assert(result.ok, ...)`, saves summaries in `var.summaries` using `json.array()` so an empty list stays a JSON array, and falls through to `## Format`.
- **`### Worker` is nested under `## Summarize`.** Top-level execution skips child headings automatically, so `### Worker` runs only when `tasks.fanout` dispatches it.
- **`{{item}}` lives in Markdown prose.** Each worker reads its own document through `prose` without building prompt strings in Lua.
- **`## Format` has no model call.** You can change the separator, add headings, or emit JSON later without paying for new summaries.

## Boundary testing and replayable edits

First check the prompt against a boundary input. Put `{"docs":["A short document."]}` in `input.json`. Also test `{"docs":[]}` before running a large batch, because a static `--check` can pass even when a later section reads a missing value.

```sh
runvil digest.md --input-file input.json --check
runvil digest.md --input-file input.json --journal runs.db --stop-after Summarize
```

Replace `1` below with the run ID printed at the pause. Edit `## Format` (for example, change `"\n\n"` to `"\n---\n"`), then replay:

```sh
runvil replay 1 --journal runs.db --prompt digest.md --until-after Summarize --offline
```

The revised `## Format` reuses the saved summaries offline. If you change `### Worker`'s prose or requested effort before `## Format`, replay stops before reaching `## Format` because the recorded prefix no longer matches.

## Extending this pipeline

- **To use a faster model for workers:** Replace `tasks.fanout("Worker", args.docs)` with `tasks.fanout(models.get("fast", { max_tokens = 1024 }), "Worker", args.docs)`.
- **To write summaries to files in parallel:** Have each worker call `store.write("out/" .. sys.index .. ".md", summary)` and return the path. Collect paths from `results[i].text` rather than calling `store.glob`.
- **To share a reusable helper:** Put formatting functions in a nested `### Lib` section and load them with `require("/Summarize/Lib")`.
