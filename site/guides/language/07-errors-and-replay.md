# Errors, Retries, and Replay

When a Lua call fails, Runvil gives you a structured error table you can inspect and recover from. When a run stops mid-way or you revise a late section, SQLite journals let you inspect what happened and replay only the changed suffix.

## Catchable versus run-fatal errors

Caught Engine errors are Lua tables with `{ kind, code, message, ... }`. Calling `tostring(err)` returns `err.message`.

`pcall` and `xpcall` catch plain Lua errors, synchronous Engine callbacks, and suspending Engine errors, **except** four run-fatal errors that never catch:

- `canceled`: the run or host canceled execution.
- `determinism`: concurrent tasks violated deterministic ordering (such as conflicting writes in `store`), or replay diverged from the recorded prefix.
- `stalled`: execution could not make progress.
- `stamp_limit_exceeded`: a task hit the limit of 4,294,967,295 replay positions for events and effects combined.

## Recovering from model option errors

`models.get` and `models.use` validate options before changing selection or calling a model. Catch only the specific error you can replace:

```lua
local base = models.get("strong", { max_tokens = 4096 })
local ok, review = pcall(models.get, base, { effort = "xhigh" })
if not ok then
  local err = review
  if type(err) == "table" and err.reason == "unsupported_setting" and err.name == "effort" then
    review = models.get(base, { effort = "high" })
  else
    error(err)
  end
end
return models.infer(review, prose)
```

Option error `reason` values:

- `unsupported_setting`: deployment lacks this setting or level. Only `err.name == "effort"` means the deployment has active levels but lacks the literal level you requested.
- `unknown_capability`: needed thinking support or default is unknown.
- `conflicting_settings`: the combination cannot work together.
- `requirement_conflict`: the change would violate a frontmatter role requirement (such as turning off required thinking).
- `invalid_value`: a key, type, value, or limit is invalid.

## Recording, inspecting, and replaying

Pass `--journal runs.db` to record a run. Pause before a late section with `--stop-after`, inspect the state, edit your prompt, and fork a new child run with `replay`.

```sh
runvil hello.md --input Ada --offline --journal runs.db --stop-after Prepare
runvil inspect 1 --journal runs.db --manifest --rounds --tail 3 --json
# Edit Greet in hello.md, then replay from after Prepare:
runvil replay 1 --journal runs.db --prompt hello.md --until-after Prepare --offline
```

Key replay rules:

- Always pass `--prompt` (even for in-place edits). Omitting it reuses the archived source stored in the journal.
- Replay creates a **new child run** and checks the recorded prefix. Changing a prompt section or model option before the cutoff stops replay with a mismatch.
- Choose one replay cutoff: `until_before`, `until_after`, or `until_record`. Section cutoffs accept `until_task` and a 1-based `occurrence`. `until_record: 0` repeats every action from the start, including writes.
- Choose one live stop: `stop_before`, `stop_after`, or `step` (`section` or `effect`). Local shortcuts are `runvil continue ID`, `runvil step ID`, and `runvil step ID --effect`.
- Repeat `--workdir` grants for live disk access during replay. `--offline` still allows local file writes.
- On `inspect`, pass `--at N` using `run.paused_at_seq` to exclude cleanup events recorded after the pause.

### Model selection during replay

- Inside the recorded prefix, replay returns saved replies, recorded `models.available()` lists, model handle properties, and `sys.model` observations in task order.
- A refused model choice (like a caught `pcall(models.use, "fast", { effort = "high" })`) replays the same refusal even if the current model supports it.
- After the cutoff, new calls use today's model assignment and current local catalog (which can be empty). Unanswered requests at the cutoff also use today's assignment.

## Background jobs and safe retries

When submitting long work to the daemon, generate a private random UUID **before** submission and pass it as `--retry-key KEY`.

```sh
runvil daemon run hello.md --offline --journal runs.db --retry-key KEY --wait-seconds 0
runvil daemon get-job --retry-key KEY
```

- If a submission reply is lost, look up the job with the saved key. This lookup never starts new work.
- A returned job confirms admission; follow its `job_id` until status is `completed`, `failed`, `canceled`, or `paused`.
- The daemon retains at most 256 completed jobs for up to 24 hours. After eviction or restart, a miss is inconclusive: inspect the journal and check side effects before deciding whether to resubmit.

## Preserving journals

Keep a journal database together with its `-wal` and `-shm` files after an interruption. Before copying the main `.db` file alone, verify `PRAGMA main.wal_checkpoint(TRUNCATE)` returns `0, 0, 0` with writers idle. Journals and exports (`runvil export` / `runvil daemon export`) are **unredacted**, so protect them like secrets.
