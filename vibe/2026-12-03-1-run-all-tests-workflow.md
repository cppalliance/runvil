---
name: One button that runs every Runvil test workflow
overview: A new workflow in cppalliance/runvil, All tests, starts the CI workflow of each of the nine Runvil repos that hold code, on master, and three longer test workflows when a person asks for them. It waits for every run, then writes one summary page with each run's result, its failed jobs and failed tests, and test counts read from the job logs. Six other repos each gain one line in their CI workflow so that it can be started this way.
todos:
  - id: plan-copy
    content: "Commit this plan alone on the branch run-all-tests"
    status: pending
  - id: script
    content: "Add tools/run-all-tests.mjs and tools/run-all-tests.test.mjs, the scripts job in ci.yml, all-tests.yml, and workflow_dispatch in runvil's ci.yml"
    status: pending
  - id: local
    content: "Run the unit tests, a read-only --existing run against today's master runs, actionlint, docs-claims, and vibelight"
    status: pending
  - id: one-line-prs
    content: "With Andrew's yes, fork the four Plugin repos and add workflow_dispatch to ci.yml in runvil-harness, runvil-workshop, and the four Plugin repos, one branch and one PR each"
    status: pending
  - id: token
    content: "After the runvil PR merges, an admin creates the token and stores it as RUNVIL_ALL_TESTS_TOKEN in cppalliance/runvil"
    status: pending
  - id: first-run
    content: "Click Run workflow and record the result in this plan"
    status: pending
isProject: false
---

# One button that runs every Runvil test workflow

This plan uses these terms:

- **CI workflow**: `.github/workflows/ci.yml` in a Runvil repo. GitHub runs it on every push to `master` and on every pull request, and its `ci-green` job is the check that branch protection requires.
- **The nine repos**: the Runvil repos that hold code and a CI workflow: `runvil`, `runvil-harness`, `runvil-workshop`, `runvil-gateway`, `runvil-cloud-providers`, `runvil-plugin-api`, `runvil-plugin-bashkit`, `runvil-plugin-std`, and `runvil-plugin-web`, all owned by `cppalliance`. `runvil-classroom`, `runvil-design`, and `runvil-docs` hold only prose.
- **Dispatch**: starting a workflow by hand, with the Run workflow button on its Actions page or with the REST call `POST /repos/{owner}/{repo}/actions/workflows/{file}/dispatches`. GitHub accepts a dispatch only for a workflow whose `on:` block lists `workflow_dispatch`.
- **Extras**: three test workflows that take longer than CI and accept a dispatch already. STT Miri (`runvil-gateway/.github/workflows/stt-miri.yml`, up to about 31 minutes) checks the Gateway's speech-to-text code under Miri, Rust's interpreter that detects undefined behavior. Installers (`runvil/.github/workflows/installers.yml`, about 20 minutes) builds the five installers and installs them on five kinds of machine. Bundle (`runvil-workshop/.github/workflows/bundle.yml`, about 18 minutes) builds Workshop's signed bundles. A dispatched Installers run keeps its installers as workflow artifacts for 7 days and publishes a release only for a pushed `vX.Y.Z` tag. Bundle keeps its bundles as workflow artifacts, and the Installers workflow publishes releases.
- **The token**: a GitHub token stored as the repository secret `RUNVIL_ALL_TESTS_TOKEN` in `cppalliance/runvil`. The token GitHub gives each workflow run can act only on the repo it runs in, so starting and reading runs in the other eight repos needs this second token.
- **Test counts**: the number of tests passed, failed, and skipped, read from the text each test runner prints in a job's log.

<product-contract>

## Product Requirements

Each of the nine repos tests itself on every push to `master`, so "does every Runvil test pass" today means opening nine Actions pages, or building and running all nine suites on one machine. On 2026-12-03 a local run of all nine suites on Andrew's 8-core machine kept the load average near 17 and filled the disk to 6.4 GB free. All tests moves that work to GitHub's runners and puts the answer on one page.

- Problem and users:
  - Andrew owns Runvil's CI; Vinnie Falco assigned it to him in class 8 on 2026-11-19. Anyone with write access to `cppalliance/runvil` can use the button.
  - A person who wants to know whether every test passes on `master` now has nine pages to read, and the extras run only when someone starts each one.
- Goals:
  - One Run workflow button, on the All tests page of `cppalliance/runvil`'s Actions tab, dispatches the CI workflow of each of the nine repos on `master`.
  - Three checkboxes on the same form, unticked by default, add STT Miri, Installers, and Bundle.
  - When every run has finished, the All tests run's Summary page shows each run's result, commit, duration, and test counts, and lists every failed job and failed test with links.
- Non-goals:
  - Changing what any CI workflow or extra tests.
  - Testing a branch other than `master`, or a pull request.
- Success criteria:
  - A click with the boxes unticked ends in about the time of the slowest CI run (Gateway CI took 12 to 13 minutes on 2026-11-30) plus up to one minute.
  - The All tests run ends green exactly when every run it started ends in success.
  - The test counts of a run match the counts its own job logs print.
- Constraints:
  - Andrew's access on all nine repos is write, one level below admin (checked 2026-12-03 with `gh api repos/cppalliance/<repo>`). GitHub lets only admins add repository secrets, so an admin creates the token and the secret.
  - The script runs on Node 22 with the standard library only, like `tools/docs-claims.mjs`, so the job runs it straight after checking out the repo and setting up Node.
  - Each CI workflow puts its runs in the concurrency group `${{ github.workflow }}-${{ github.ref }}` with `cancel-in-progress: true`, so a dispatched run on `master` and a push to `master` share one group, and a push during the All tests run cancels the dispatched run.
- Open questions: None

## Functional Specification

A person clicks Run workflow, ticks the extras they want, and confirms. One job dispatches every selected workflow on `master`, waits until all of them finish, reads their jobs and job logs, and writes the summary. The job fails when any started run fails, is cancelled, or could not start.

- Actors and workflows:
  - A person with write access to `cppalliance/runvil` starts All tests from the Actions tab. GitHub lets only such people dispatch a workflow.
  - The All tests job runs `node tools/run-all-tests.mjs`, with one `--extra <name>` argument per ticked box.
  - The script dispatches each workflow with `return_run_details: true`, so GitHub answers with the new run's ID, and then reads that run's state once a minute.
- Inputs and outputs:
  - Inputs: the booleans `stt-miri`, `installers`, and `bundle`, and the token in `GH_TOKEN`.
  - The script writes the summary to the file `$GITHUB_STEP_SUMMARY` names, which GitHub shows on the run's Summary page, and prints the same Markdown to the job log. Run outside Actions, it prints only.
  - The summary opens with one line giving how many runs passed out of how many started.
  - A table follows, one row per workflow. Its columns are the run (repo and workflow, linked to the run), the commit (short SHA, linked), the result, the minutes from start to finish, and the test counts as passed, failed, and skipped.
  - One entry follows for each job that failed, timed out, or was cancelled. It links the job and lists the names of its failed tests, up to 20, then the number left out.
  - For each workflow GitHub refused to start, an entry gives the HTTP status and GitHub's message.
  - A note under the table says that the counts add up every job, so a suite that CI runs on three systems counts three times.
- States and validation:
  - Each workflow moves from dispatched to queued, in progress, and completed, or ends as not started when GitHub refuses the dispatch.
  - A run's result is GitHub's `conclusion`: `success`, `failure`, `cancelled`, `timed_out`, or another value GitHub reports, shown as GitHub writes it.
  - Test counts come from three line formats. cargo-nextest prints `Summary [...] N tests run: N passed, N failed, N skipped`, with `(N slow)` after passed in some runs. `cargo test` prints one `test result: ok. N passed; N failed; N ignored; ...` line per test binary. `node --test` on Node 22 prints TAP, the Test Anything Protocol, with `# pass N`, `# fail N`, `# skipped N`, `# cancelled N`, and `# todo N` lines per run. Cancelled counts as failed, and ignored and todo count as skipped.
  - Failed test names come from nextest's `FAIL`, `TIMEOUT`, and `SIG...` lines, from `cargo test`'s `test <name> ... FAILED` lines, and from TAP's `not ok N - <name>` lines, each name listed once.
  - A job that runs other checks, such as `fmt` or `clippy`, shows its result alone.
  - The script stops waiting 170 minutes after it starts; runs still going then are reported as still running and fail the All tests run. The job's own limit is 180 minutes.
- Errors and recovery:
  - When `GH_TOKEN` is empty, the script fails at once with a message that names the secret `RUNVIL_ALL_TESTS_TOKEN` and the repo it belongs in.
  - When GitHub refuses a dispatch (422 when the workflow's `on:` block lacks `workflow_dispatch`, 403 or 404 when the token cannot reach the repo), that workflow is reported as not started and the others go on.
  - A failed read of a run's state or jobs (a network error or a 5xx status) is retried on the next minute's round, up to five times in a row for one run, then that run is reported with the last error.
  - When a job's log cannot be downloaded, that job shows its result alone and the error is listed; the run's result still comes from GitHub.
  - A cancelled CI run on `master` is listed with the reason most likely for it: a push to `master` cancels a dispatched CI run, and the newer push's own run tests the newer commit.
  - Cancelling the All tests run leaves the runs it started running in their own repos.
- Security and privacy behavior:
  - The token reaches the script only through the `GH_TOKEN` environment variable of its step, and GitHub masks secrets in logs. For a failed request the script prints the method, the address, the status, and GitHub's message, and never the request headers.
  - The workflow sets `permissions: {}` for the run's own token, because the script uses only the secret.
  - The nine repos are public, so the summary shows only results and logs that anyone can read already.
- Acceptance criteria:
  - With the boxes unticked, the summary lists nine CI runs, and the All tests run passes when all nine pass.
  - Before the six one-line pull requests merge, the six workflows whose `on:` block lacks `workflow_dispatch` appear as not started with GitHub's 422 message, and the run fails.
  - The counts for today's `master` runs match their logs: `runvil-harness` job `test` 3345 passed and 24 skipped, `runvil-workshop` job `check-workshop` 436 passed and 9 skipped, `runvil-plugin-api` job `test (ubuntu-latest)` 271 passed.

</product-contract>
<implementation-contract>

## Technical Design

A new dispatch-only workflow in `cppalliance/runvil` runs a Node script that drives the GitHub REST API with `fetch`. The script's line parsers and summary writer are plain functions that its tests import. The other repos change by one line each in their CI workflow.

- Architecture:
  - `.github/workflows/all-tests.yml`: `on: workflow_dispatch` with the three boolean inputs; `concurrency: { group: all-tests, cancel-in-progress: false }`, so a second click waits for the first run; `permissions: {}`; one job on `ubuntu-latest` with `timeout-minutes: 180` that checks out the repo, sets up Node 22, and runs the script with `GH_TOKEN: ${{ secrets.RUNVIL_ALL_TESTS_TOKEN }}`.
  - The script calls four endpoints, all under `https://api.github.com/repos/cppalliance/<repo>/actions`.
  - `POST /workflows/<file>/dispatches` with `{"ref": "master", "return_run_details": true}` returns 200 with `workflow_run_id`, `run_url`, and `html_url`.
  - `GET /runs/<id>` gives the run's `status`, `conclusion`, `head_sha`, `run_started_at`, and `updated_at`.
  - `GET /runs/<id>/jobs?filter=latest&per_page=100` gives the jobs, page by page through the `Link` header.
  - `GET /jobs/<id>/logs` answers 302 with a download address that is valid for one minute; `fetch` follows it and drops the `Authorization` header when it leaves `api.github.com`.
  - Each request sends `Accept: application/vnd.github+json`, `X-GitHub-Api-Version: 2022-11-28`, and a 30-second timeout.
- Modules and interfaces:
  - `tools/run-all-tests.mjs` holds the list of workflows (the nine CI workflows and the three extras) and exports `parseTestCounts(logText)`, `renderSummary(results)`, and `runAllTests({ request, extras, existing, now, sleep })`. `request` is the function that performs one HTTP call, which the tests replace with a stand-in GitHub.
  - The file runs its command-line entry only when it is the program Node started, so the tests can import it.
  - `--existing` replaces each dispatch with a read of the workflow's newest completed run on `master` (`GET /workflows/<file>/runs?branch=master&status=completed&per_page=1`). It only reads, and it is how a person checks the summary against runs that have already finished.
  - `tools/run-all-tests.test.mjs` holds the tests (`node:test`).
- File and public API changes:
  - `cppalliance/runvil`: add `.github/workflows/all-tests.yml`, `tools/run-all-tests.mjs`, and `tools/run-all-tests.test.mjs`; in `.github/workflows/ci.yml` add `workflow_dispatch:` to `on:`, add a job `scripts` that runs `node --test tools/run-all-tests.test.mjs` on Node 22, and add `scripts` to the `needs:` list of `ci-green`.
  - `runvil-harness`, `runvil-workshop`, `runvil-plugin-api`, `runvil-plugin-bashkit`, `runvil-plugin-std`, and `runvil-plugin-web`: add `workflow_dispatch:` under `on:` in `.github/workflows/ci.yml`. `runvil-gateway` and `runvil-cloud-providers` list it already.
- Data, persistence, failure, security, and privacy constraints:
  - The script keeps its state in memory for one run, and each run starts from the workflow list in its source.
  - The token needs, on each of the nine repos, the fine-grained permission Actions: Read and write (dispatch needs write, and reading runs, jobs, and logs needs read). Its owner must have write access to all nine repos.
  - Request volume: twelve runs read once a minute for at most 170 minutes is about 2,000 requests, plus about two per job for logs, which stays under the 5,000 requests an hour GitHub allows one token.

</implementation-contract>
<verification-contract>

## Testing Plan

Unit tests cover the three log formats and the summary, using lines copied from real job logs. A test with a stand-in GitHub drives the whole flow. A read-only run against the real runs of 2026-12-03 checks the counts, and the first click after merge checks the real dispatch.

- Unit:
  - `parseTestCounts` on excerpts of today's logs: nextest from `runvil-harness` job `test` (3345 passed, 24 skipped) and a failing nextest summary (`430 tests run: 426 passed (6 slow), 4 failed, 13 skipped` with four `FAIL` lines, each name listed twice in the log); `cargo test` from `runvil-plugin-api` (six `test result:` lines adding to 271 passed); TAP from `runvil-harness` job `wording` (3 passed), and a TAP block with a `not ok` line. Each excerpt keeps the timestamp GitHub puts before every line and the byte-order mark at the start of a log.
  - `renderSummary`: the counts line, a row with a failed job and its test names, a not-started workflow with its message, and the cap at 20 names.
- Integration and end-to-end:
  - `runAllTests` against a stand-in GitHub: one dispatch answered 200, one refused with 422, a run that goes from queued to completed over three rounds, two pages of jobs, and job logs. The test checks the summary and that the run counts as failed.
  - A read-only local run, `GH_TOKEN=$(gh auth token) node tools/run-all-tests.mjs --existing`, against the `master` runs of 2026-12-03, compared with the counts under Acceptance criteria.
  - One `gh api` dispatch of `runvil-cloud-providers`'s CI (about one minute; it accepts dispatches already) with `return_run_details: true`, to confirm the response fields, only with Andrew's yes because it starts a run under his name.
  - After merge and the secret: one click with the boxes unticked.
- Regression, security, and performance:
  - `node --test tools/docs-claims.mjs` and `node --test tools/run-all-tests.test.mjs`.
  - actionlint on `all-tests.yml` and `ci.yml`.
  - vibelight in the repo root.
- Exit criteria:
  - Every test above passes, the `--existing` counts match, and the first real click produces a summary whose rows match the runs it started.

</verification-contract>
<decision-record>

## Decision Record

- Decisions:
  - The button and the script live in `cppalliance/runvil`, and an admin stores the token there. The team sees one page, and each CI run happens in its own repo with its own cache, as on a push. Andrew chose "runvil + admin token".
  - All tests always starts the nine CI workflows, and the form offers the extras as checkboxes that start unticked. Andrew chose "CI + optional extras".
  - The summary shows job results and test counts read from job logs, with failed test names. Andrew chose "Jobs, plus test counts", accepting that a change in a test runner's output format can stop the counts until the parser follows it.
  - Andrew's fork of each of the four Plugin repos (`runvil-plugin-api`, `runvil-plugin-bashkit`, `runvil-plugin-std`, `runvil-plugin-web`) is created for their pull requests. Andrew chose "Create the four forks".
  - The script reads the run ID from the dispatch response, using `return_run_details`, which GitHub added on 2026-02-19. Matching runs by start time could pick a push run that started in the same minute.
- Rejected alternatives:
  - One combined run in which `runvil`'s workflow calls each CI workflow as a reusable workflow. It works with the run's own token, but each called workflow checks out the calling repo, so every checkout step in all nine CI workflows would need a repository argument, and all nine repos' caches would share `runvil`'s 10 GB cache limit and evict `runvil`'s own. Revisit if the token cannot be had.
  - A repo of Andrew's own holding his personal token. Only he would see the button, and runs would start under his name. Revisit if an admin cannot create the token.
  - Re-running each repo's last `master` run through the re-run API. It works with the CI workflows as they are, but GitHub re-runs only runs younger than 30 days, and the re-run replaces the original run's results as its second attempt.
  - Running every suite on a developer's machine, which loaded the machine and filled its disk on 2026-12-03.
- Assumptions, risks, and notes:
  - Assumption: Actions: Read and write is the fine-grained permission that dispatch, runs, jobs, and logs need. GitHub's REST pages name only the classic `repo` scope. The first real click confirms it.
  - Assumption: the `cppalliance` organization allows fine-grained tokens on its repos. An organization can require an owner to approve each one.
  - Risk: a fine-grained token expires on the date its creator sets, and the All tests run then fails at its first dispatch with 401. A GitHub App owned by the organization avoids expiry, at the cost of an app ID and private key as two secrets and a step that mints a token.
  - Risk: a push to `master` during a run cancels that repo's dispatched CI run, and the summary reports it cancelled.
  - Note: CI tests Workshop's crates `workshop`, `workshop-server`, and `workshop-server-api` on Windows only; on Linux it only builds them. A local Linux run on 2026-12-03 had 4 failures among their 430 tests while the machine was heavily loaded. All tests reports what CI runs and leaves this gap as it is.

### Deferred and Out of Scope

- Deferred: a checkbox for `--existing` on the form. Revisit if people want a summary of the last runs without starting new ones.
- Deferred: a nightly schedule for All tests. Revisit once the button has run for a week.
- Out of scope: what each CI workflow tests, including a Linux job for Workshop's three app crates, which needs its own plan.

</decision-record>
<project-survey>

## Project Survey

None

</project-survey>
<execution-plan>

## Execution Instructions

- Work items:
  - Commit this plan alone on the branch `run-all-tests`, made from `upstream/master`.
  - Add `tools/run-all-tests.mjs`, `tools/run-all-tests.test.mjs`, and `.github/workflows/all-tests.yml`, and change `.github/workflows/ci.yml`, in one commit.
  - Run the Testing Plan's local checks and record the results in this plan.
  - With Andrew's yes, create the four Plugin forks, and in each of the six repos make the branch `run-all-tests` from `upstream/master` with one commit adding `workflow_dispatch:`.
  - With Andrew's yes, push the seven branches to his forks and open the seven pull requests, `runvil` first; the other six link to it.
  - After the `runvil` pull request merges, ask an admin to create the token and the secret.
  - Click Run workflow, and record the result in this plan.
- Dependencies and verification:
  - The six one-line pull requests and the `runvil` pull request can merge in any order. Until a repo's line merges, its row reads not started.
  - GitHub shows the Run workflow button only once `all-tests.yml` is on `master` of `cppalliance/runvil`.
  - A local run needs Node 22 or later and a token in `GH_TOKEN`; `--existing` needs only read access.

</execution-plan>
