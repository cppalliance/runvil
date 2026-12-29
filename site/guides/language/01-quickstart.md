# Quickstart: Markdown Meets Lua

A Runvil prompt is a single Markdown file where prose tells the model what to think and fenced `lua` blocks control what runs. The Engine executes your Lua deterministically inside a sandboxed Lua 5.5 VM, validates inputs before starting, and records every step so you can inspect or replay runs without paying twice.

**Reading ramp:** This page takes about 5 minutes. Pages 2 to 4 cover daily authoring in about 30 minutes. Pages 5 to 9 cover state, safety, errors, replay, a complete worked pipeline, and the Lua globals reference.

## The mental model

Think of a prompt file as a sequence of headings.

- **Frontmatter (`---` ... `---`)** declares the prompt's name, description, version (`runvil: 0`), input schema (`args`), required Packs (`uses`), model requirements (`models`), and linked prompts (`prompts`).
- **Markdown prose** sitting directly above a `lua` block becomes the read-only global `prose` for that block, with `{{...}}` placeholders filled in when Lua reads it.
- **Fenced `lua` blocks** filter data, branch, loop, call tools, invoke models, and return a final answer.

Each section entry runs in a fresh Lua 5.5 VM. Local variables vanish when the next section begins, so put JSON data for later sections in `var` and in-memory text files shared across tasks in `store`.

## Your first working prompt

Save this as `hello.md`. It accepts an optional name, prepares a greeting message in `var`, and returns the formatted prose without calling a model.

````markdown
---
runvil: 0
name: hello
description: Greet a caller using Markdown prose and Lua.
args:
  type: object
  properties:
    name: { type: string, default: world }
---

## Prepare

```lua
var.name = args.name
```

## Greet

Hello, {{var.name}}!

```lua
return prose
```
````

Notice two things right away:

- `## Prepare` saves `args.name` into `var.name` and **falls through** to `## Greet` because it has no `return`.
- `## Greet` reads `prose`, which evaluates `{{var.name}}` at that moment, and **ends the run** with `return prose`.

## Check and run offline or online

Validate syntax, frontmatter, and input without executing anything:

```sh
runvil hello.md --input Ada --check --error-format json
```

Run it locally with no model required:

```sh
runvil hello.md --input Ada --offline
```

Expect `Hello, Ada!`. Because `--input` receives plain text and `args` has a single string property (`name`), the CLI maps `"Ada"` directly to `args.name`. Pass a JSON object such as `--input '{"name":"Ada"}'` for structured input.

`--offline` blocks live inference, Brave search, and outbound MCP calls, while still running Lua, local tools, and file writes. Pass `--offline` whenever a prompt should not call a model, because `runvil` resolves model routing before any section executes on a fresh run.

To call a model in `## Greet`, configure a model binding (or pass `--model`) and replace `return prose` with:

```lua
return models.infer(prose)
```

Then run online:

```sh
runvil hello.md --model anthropic/claude-sonnet-4-6 --input "Ada"
```

## Where to go next

- Read [Frontmatter, Sections, and Control Flow](02-structure-and-flow.md) to learn how headings execute, how to fall through versus return, and how to branch or call helpers.
- Read [Prose, Variables, Inputs, and Models](03-models-and-prose.md) for placeholders, schema rules, model selection, and `models.loop`.
- Read [Tools, Packs, and Parallel Tasks](04-tools-and-parallelism.md) to connect Packs, offer tools, and fan out work across items.
