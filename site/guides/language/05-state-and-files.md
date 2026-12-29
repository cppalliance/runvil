# State, Store, and Tool Files

Runvil gives you four places to put data, depending on how far it needs to travel. Picking the narrowest scope keeps prompts replayable and prevents parallel tasks from colliding.

| What needs the value? | Where to put it |
|---|---|
| Code in the same `lua` block | A local variable |
| Later sections in the same chain | `var` (JSON values; children see a copy) |
| Other tasks or `call` chains in this prompt | `store` (in-memory text files; shared) |
| A tool (like `std/read`) or a linked prompt (`execute`) | Tool filesystem (mount disk with `--workdir` in CLI) |

`store` and the tool filesystem are separate. Each `execute` call starts with a fresh empty `store`, while sharing the tool filesystem with its caller.

## Working with `store`

All eight `store` operations suspend. Paths must be relative UTF-8 strings up to 1,024 bytes using `/` separators. Avoid leading slashes, `.` or `..` segments, backslashes, control characters, and Windows device names (a virtual file such as `CONIN$.txt` can live in a journal, but exporting to disk rejects it on every platform).

| Function | Behavior |
|---|---|
| `store.write(path, text)` | Overwrites a file, creating missing parents. |
| `store.append(path, text)` | Appends UTF-8 text, creating missing files and parents. |
| `store.read(path [, start [, end]])` | Preserves all line endings on full read. With 1-based inclusive line range, keeps internal separators and drops the final terminator. Starting past EOF returns `""`. |
| `store.read_numbered(path [, start [, end]])` | Prefixes lines with right-aligned numbers (for example, `2\| text`). |
| `store.str_replace(path, old, new)` | Requires exactly one non-overlapping match for nonempty `old`, or raises `anchor`. |
| `store.delete(path)` | Removes a file or empty directory. Missing paths are harmless. Nonempty directories raise `directory_not_empty`. |
| `store.exists(path)` | Returns `true` if a file or directory exists at `path`. |
| `store.glob(pattern)` | Returns matching paths in lexical order. Pattern limit is 1,024 bytes including any trailing slash. |

In `store.glob`, use `*` within a segment and `**` as a whole segment for zero or more levels. A trailing slash selects only directories (omitted from results); other patterns select only files.

## Parallel writes in `store`

Give each concurrent worker a distinct path. Reading, listing, or writing a sibling's path while its writes are unordered raises an uncatchable `determinism` error.

```lua
local path = "out/" .. sys.index .. ".md"
store.write(path, item)
return path
```

Collect returned paths from `tasks.fanout` result order rather than calling `store.glob`, because lexical sorting puts `10.md` before `2.md`. After `tasks.join`, a child's preceding `store` writes are visible to the parent.

## Encoding and decoding JSON

The `json` global converts between Lua tables and JSON (or JSON Lines) while keeping empty arrays distinct from empty objects and preserving explicit nulls.

- `json.array()` creates an empty list (`[]`). An ordinary empty table `{}` encodes as an object. `json.array(t)` marks an existing table in place unless it already has another metatable.
- `json.null` represents JSON `null`. It is truthy in Lua, so test it with `v == json.null`.
- `json.encode(value [, opts])` produces compact JSON with sorted keys. Whole floats in `[-2^63, 2^63)` encode as integers. Holes and mixed object/list keys are rejected. Pass `{ debug = true }` for diagnostics that substitute placeholders for cycles, depth overflow, non-finite numbers, and unreadable views.
- `json.decode(text)` accepts UTF-8 JSON up to 8,388,608 bytes and depth 127. Arrays become marked lists and `null` becomes `json.null`.
- `json.encode_lines(list [, opts])` terminates each item with `\n` (empty list gives `""`).
- `json.decode_lines(text)` accepts any whitespace between values (even `"1 2"` decodes to a list of two numbers).

## Parsing Markdown and the running prompt

Use `markdown` for separate CommonMark documents (up to 1,048,576 bytes; leading BOM stripped, CRLF/CR normalized to LF) and `prompt` for the currently running prompt file.

### `markdown`

- `markdown.parse(text)` returns a marked list of block tables with `kind`, 1-based `line`, `source`, and kind-specific fields:
  - `frontmatter`: `data` (decoded YAML map)
  - `section`: `level` (1 to 6), `title`, `blocks`
  - `prose`: `text`
  - `fence`: `lang` (first info token or `""`), `info`, `text`
  - `list`: `ordered` (boolean), `items` (strings)
  - `rule`: no extra fields
- `markdown.section(blocks, path [, selector [, n]])` and `markdown.section_or(...)` match sections starting with `/` (no `..`). Use `/Top/Guide` for a direct child or `//Guide[-1]` for the last match at any depth. Indices start at 1, count backward from `-1`, and reject `0`. Missing matches raise in `section` and return `nil` in `section_or`.
- `markdown.select(blocks, selector)` searches recursively through all sections and returns a marked list of matching block tables in file order.
- `markdown.render(blocks)` joins `source` fields recursively. To alter rendered output, edit `source` while keeping blank-line separators intact.

```lua
local blocks = markdown.parse(var.report)
local guide = markdown.section_or(blocks, "//Guide[-1]")
local last = markdown.section_or(blocks, "//Guide[-1]", "fence", -1)
var.code = last and last.text or ""
```

### `prompt`

- `prompt.section(path [, selector [, n]]) -> string | block`
- `prompt.section_or(path [, selector [, n]]) -> string | block | nil`

Both accept relative paths (`"Child"`, `"../Sibling"`) or rooted paths (`"/Top/Sub"`). Without `selector`, they return the section's raw Markdown body excluding child subsections and without `{{...}}` substitution. With `selector` (`"prose"`, `"fence"`, `"list"`, `"rule"`, or `"*"`), they return the matching block with prompt-absolute `line` numbers (refusing `"section"` and `"frontmatter"`).
