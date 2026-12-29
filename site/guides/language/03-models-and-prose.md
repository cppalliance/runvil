# Prose, Variables, Inputs, and Models

Keep instructions and templates in Markdown above each `lua` block, validate caller input in frontmatter, store cross-section data in `var`, and call models with `models.infer` or `models.loop`.

## Reading `prose` and filling placeholders

Each `lua` block gets the trimmed Markdown immediately above it as the read-only global `prose` (`""` when empty). A thematic break (`---`, `***`, or `___`) clears earlier text. To keep a comment note out of `prose`, put a blank line before the thematic break so Markdown does not turn the note into an underlined heading.

Text after the last `lua` block in a section is commentary and never enters `prose`.

Placeholders are evaluated **once**, on the first read of `prose`. Later reads in the same block return the cached string even if `var` changes afterward. Unread placeholders never evaluate.

Lua locals are invisible to `{{...}}`. Copy computed values to `var` before reading `prose`:

````markdown
Guests: {{var.names}}

```lua
local guests = { "Ada", "Lin" }
var.names = table.concat(guests, ", ")
return prose
```
````

### Placeholder rules

- No whitespace is allowed inside `{{...}}`. Invalid syntax fails when the prompt is parsed.
- `{{args}}` and `{{item}}` render the whole value; `{{args.k}}` and `{{item.k}}` read object fields.
- `{{var.k}}` and `{{sys.k}}` require a field. Bare `{{var}}` or `{{sys}}` fails with `BadPath`.
- `{{name}}` reads Lua global `_G[name]`, and dotted paths traverse object keys (so `{{math.pi}}` works).
- `{{prose}}` fails with `Serialize` because it refers to itself.
- A missing field raises `MissingKey`. A JSON null raises `NullValue`, except bare `{{item}}`, which renders as `null`.
- Outside placeholders, `\\`, `\{`, and `\}` unescape to `\`, `{`, and `}` in one pass.

Strings render verbatim, booleans as `true` or `false`, numbers as decimal text, and arrays or objects as compact JSON with sorted keys.

## Validating inputs with `args`

`args` is the read-only validated input object. Without an `args:` declaration, a prompt accepts an optional string named `text`.

```yaml
args:
  type: object
  properties:
    links:
      type: array
      items: { type: string }
    limit: { type: integer, default: 2 }
  required: [links]
```

Supported JSON Schema keywords are `type`, `properties`, `required`, `additionalProperties`, `items`, `enum`, and `description`, plus `default`.

- Objects reject undeclared fields by default. Set `additionalProperties: true` to allow extras.
- An omitted field uses its `default`, even if listed in `required`. Without a default, a missing required field fails validation and an optional field reads as `nil`.
- Explicit `null` counts as omission only for optional fields. Required fields reject `null` even when they have a default.
- Put defaults on properties (the root and array `items` reject defaults). Every array requires `items`. Only `string` and `integer` accept `enum`.
- Reassigning `args` or mutating nested fields raises an error.

## Passing JSON state with `var`

`var` persists JSON-compatible values across sections in the same chain (`fall-through` and `jump`).

- Root keys must be valid UTF-8 strings.
- Values may be strings, booleans, finite numbers/integers, `json.null`, pure JSON object tables, or contiguous 1-based list tables.
- Mixed object/list tables, cycles, depth over 127, and more than 100,000 held keys are refused.
- Use `table.remove(list, i)` instead of assigning `nil` to a middle element.
- Reassigning `_G.var = ...` fails on the next read-back or section exit.

`call` and `tasks.spawn` copy `var` and discard child writes when the child exits. `tasks.fanout` gives arms a snapshot and discards writes. `execute` starts with an empty `{}`.

## Selecting models and setting effort

The chain starts on the `default` role. Unassigned roles (`strong`, `small`, `fast`, `creative`) use the same model as `default`, each with its own frontmatter requirements.

- `models.get(role_or_handle [, options]) -> handle` returns an immutable handle for one call without changing the chain's current model.
- `models.use(role_or_handle [, options]) -> handle` runs the same checks and switches the current model across subsequent sections.
- `models.current() -> handle` returns the active handle.
- `models.available([kind])` lists catalog handles in order, optionally filtered by `chat`, `embedding`, `classifier`, `speech`, `transcription`, `image`, or `video`.

Handles inherit settings when options are omitted or `nil`. Setting any of `thinking`, `effort`, or `thinking_budget` replaces all three together. Reset the reasoning group to role or provider defaults with `thinking = "default"`.

```lua
local review = models.get("strong", { effort = "highest", max_tokens = 8192 })
context:user(prose)
return models.loop(review)
```

| Option | Meaning |
|---|---|
| `effort` | Case-sensitive level name, `"lowest"`, or `"highest"` (for example, `"highest"` resolves to `high` on Carbon and `xhigh` on Neon). `"max"` is a literal level. |
| `thinking_budget` | Positive whole number of reasoning tokens on deployments with a native budget. |
| `thinking` | `true` turns thinking on; `false` requires actual off; `"default"` resets the reasoning group. |
| `max_tokens` | Caps generation per round (1 to 4,294,967,295), including reasoning where counted. |
| `temperature` | Finite number from 0 to 2, subject to deployment limits. |

You can inspect handle fields directly, such as `review.effort`, `review.thinking`, `review.thinking_mode`, `review.effort_levels`, `review.default_effort`, `review.budget_range`, `review.context`, `review.context_kind`, `review.max_output`, `review.name`, `review.label`, `review.model_id`, `review.provider`, and `review.kind`. Check `budget_range` for `nil` before indexing `.min` or `.max`.

## Calling `models.infer` versus `models.loop`

- **`models.infer([handle,] prompt) -> string`** sends one user message without tools and returns the visible answer (excluding reasoning). It leaves conversation history, inbox, and tool offers alone, and works inside `tools.adhoc` handlers.
- **`models.loop([handle]) -> scalar | nil`** runs a full multi-round conversation using `context` and any tools offered in the current section. The first round freezes both tool sets for this section entry.

On a shared window (`context_kind == "shared"`), `models.loop` reserves `max_tokens` from the window before each round. Above 85% of the input allowance, it can prune or summarize older history; if compaction still cannot fit, it raises `context_exhausted`. `models.infer` sends its input as written without this conversation check.

### Building conversation history with `context`

Each section starts with fresh `context` history. Append entries before calling `models.loop()`:

- `context:system(content)`
- `context:user(content)`
- `context:assistant(content)`

Each method accepts a string or a nonempty list of parts such as `{ type = "text", text = "..." }` or `{ type = "image_url", image_url = { url = "..." } }`. Put system instructions before dialogue. Consecutive user texts are joined with `"\n\n"`.

Only the Engine can append while a loop is running in the section, so appending inside a `tools.adhoc` handler raises.
