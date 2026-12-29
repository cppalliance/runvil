# Frontmatter, Sections, and Control Flow

Runvil executes a prompt's headings in file order as a chain of isolated Lua 5.5 blocks. Understanding frontmatter declarations, heading depth, and the difference between falling through and returning keeps multi-step prompts predictable.

## Frontmatter declarations

Every runnable prompt starts with a YAML frontmatter block between `---` lines.

| Field | Required | Purpose |
|---|---|---|
| `name` | Yes | Prompt identifier matching `^[A-Za-z][A-Za-z0-9_-]{0,63}$`. Also used as the tool name. |
| `description` | Yes | Short description. Use YAML `\|` to preserve line breaks. |
| `runvil` | Yes | Must be `0` on the entry prompt and every linked file in `prompts:`. |
| `uses` | No | List of Pack IDs or `vendor/id` names. Bare IDs resolve to `runvil/<id>`. Each ID must be unique across vendors. The Engine reserves `adhoc`, `dynamic`, and `engine`. |
| `args` | No | JSON Schema subset (`type: object`) that validates caller input. |
| `models` | No | Role map (`default`, `strong`, `small`, `fast`, `creative`) to `{ min_context?: 1..=4294967295, thinking?: bool }`. |
| `prompts` | No | Distinct, nonempty names this prompt may run with `execute`. Each prompt declares its own list. |
| `max_tool_iterations` | No | Integer from 1 to 1000. Default is 24. |
| `title`, `annotations` | No | Optional display title and MCP behavior hints (`readOnlyHint`, `destructiveHint`, `idempotentHint`, `openWorldHint`). |

The entry prompt and all linked prompts share model roles. The largest `min_context` declared for each role applies across the entire prompt graph, even on an untaken branch.

## Sections and heading depth

- If the body begins with an H1 (`# Title`), Runvil ignores it as a document title. Any second H1 fails with `structure_invalid`.
- Text before the first section heading forms the preamble (`""`). It runs only if it contains a `lua` block.
- **Top-level sections** use the shallowest heading level after the title (usually `##`). They run in file order and automatically skip child headings.
- **Child sections** sit exactly one level deeper (`###` under `##`). Once entered, a child continues to its next sibling unless it returns or transfers control.
- Section names use decoded heading text. In a multiline underlined (Setext) heading, each line break becomes one space, so `Alpha` over `Beta` is addressed as `Alpha Beta`.

## Lua fences

Open a Lua block with three backticks followed by lowercase `lua`, and close it with three backticks. Both lines must start in column 1 and contain nothing else.

- Any other label starting with `lua` in any case (such as `Lua` or `lua extra`) raises `fence_invalid`.
- Fences with unrelated labels (such as `json`) stay inside the Markdown read as `prose`.

## Returning versus falling through

- **Fall through:** Let execution reach the end of the `lua` block to continue to the next section in the chain.
- **Return:** A top-level `return` ends the current chain. Only the first value counts. Strings, numbers, and booleans become text; tables, functions, and userdata raise errors.
- A bare `return`, `return ...`, or `return nil` ends the main run as `done`, or returns `nil` to a `call` or `execute` caller. Use `return ""` when you want empty text.

```lua
-- Save work for the next section, then fall through.
var.items = json.array()
for _, entry in ipairs(args.items) do
  if entry ~= "" then
    var.items[#var.items + 1] = entry
  end
end
```

```lua
-- Final section: return the result.
return table.concat(var.items, ", ")
```

## Choosing a control-flow primitive

Use the smallest mechanism that fits the job.

| Primitive | Scope | What it shares | Max depth |
|---|---|---|---|
| `jump(target)` | Same prompt | Replaces the current walk position (or pushes a child slice). Does not return. | Does not add depth |
| `call(target [, args])` | Same prompt | Copies `var`, current model, and `tasks.concurrency`. Shares `store`, `sys.taskid`, inbox, cancel flag, and tool VFS. | 8 |
| `execute(name [, args])` | Linked file in `prompts:` | Starts with empty `var`, fresh empty `store`, child's `default` model, and child's `uses:` and `max_tool_iterations`. Shares `sys.taskid`, inbox, cancel flag, and tool VFS. | 8 |
| `require(path)` | Same prompt | Loads a library section inside the current VM and caches its return value. | Current VM |

### `jump(target)`

`jump` takes a relative path such as `"NextSection"` or `"../Sibling"`. It records the target and exits the block when the block finishes, discarding any return value or error even inside `pcall`. A later `jump` in the same block overwrites the target.

Target lookup runs after block teardown (`var` save), so an invalid target fails outside the block. `jump` is forbidden inside `tools.adhoc` handlers and while a `require` library is loading.

### `call(target [, args])`

`call` runs another section chain in the same prompt and resumes the caller with the returned string or `nil`. Target paths must be relative (leading `/` raises).

- Pass a string to wrap it as `{ text = s }`.
- Pass a JSON object table (lists are rejected; not checked against prompt `args:` schema).
- Pass `nil` or omit `args` to inherit the caller's `args`.

Changes to `var` and `models.use` stay inside the child chain. Give a helper section an explicit `return` so it does not fall through into its next sibling.

### `execute(name [, args])`

`execute` runs a sibling prompt listed in `prompts:` and waits for its result. It validates `args` against the child prompt's `args:` schema (raising `args_invalid` on mismatch). Passing `nil` or omitting `args` sends `{}`; passing a string wraps it as `{ text = s }`.

Encode structured return values with `json.encode` before returning from the child.

### `require(path)`

`require` loads reusable Lua functions from a section in the current prompt. It is one of the few APIs that accepts paths starting with `/` (along with `prompt.section` and `prompt.section_or`). Standard Lua `package` is absent, so `require` never reads files from disk.

Nest library sections under a parent heading (such as `### Lib`) or place them after a `return` so normal top-level execution skips them. A bare `return`, `return nil`, or reaching the end of the library returns `true`. Each section VM caches the loaded value by resolved section identity.

## Path syntax summary

- Relative paths (`"Child"`, `"../Sibling"`) are used by `jump`, `call`, `tasks.spawn`, and `tasks.fanout`. Escape special characters with `\/`, `\\`, and `\[`.
- Rooted paths starting with `/` (`"/Lib/Format"`) are accepted only by `require`, `prompt.section`, and `prompt.section_or`.
