---
name: One button that runs every Runvil test workflow
overview: A new workflow in cppalliance/runvil, All tests, starts the CI workflow of each of the nine Runvil repos that hold code, on master, and three longer test workflows when a person asks for them. It waits for every run, then writes one summary page with each run's result, its failed jobs and failed tests, and test counts read from the job logs. Six other repos each gain one line in their CI workflow so that it can be started this way.
todos:
  - id: plan-copy
    content: "Commit this plan alone on the branch run-all-tests"
    status: completed
  - id: script
    content: "Add tools/run-all-tests.mjs and tools/run-all-tests.test.mjs, the scripts job in ci.yml, all-tests.yml, and workflow_dispatch in runvil's ci.yml"
    status: completed
  - id: local
    content: "Run the unit tests, a read-only --existing run against the master runs of 2026-12-03, the YAML parse and shell-step checks, and docs-claims, and record the results"
    status: completed
  - id: open-checks
    content: "Run actionlint on all-tests.yml and ci.yml, and with Andrew's yes the gh api dispatch of runvil-cloud-providers' CI"
    status: pending
  - id: one-line-commits
    content: "Commit workflow_dispatch in ci.yml in runvil-harness, runvil-workshop, and the four Plugin repos, and push each commit to master"
    status: completed
  - id: prs
    content: "With Andrew's yes, push run-all-tests to his fork and open the runvil pull request"
    status: completed
  - id: review-fixes
    content: "Fix the three findings of CodeRabbit's review that Andrew chose to fix, each with a test"
    status: completed
  - id: token
    content: "After the runvil PR merges, an admin stores a token as RUNVIL_ALL_TESTS_TOKEN in cppalliance/runvil"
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
- **All tests**: the new workflow `.github/workflows/all-tests.yml` in `cppalliance/runvil`, and the name GitHub shows for it on the repo's Actions tab. An All tests run is one start of it.
- **Dispatch**: starting a workflow by hand, with the Run workflow button on its Actions page or with the REST call `POST /repos/{owner}/{repo}/actions/workflows/{file}/dispatches`. GitHub accepts a dispatch only for a workflow whose `on:` block lists `workflow_dispatch`.
- **Extras**: three test workflows that take longer than CI and accept a dispatch already. STT Miri (`runvil-gateway/.github/workflows/stt-miri.yml`, up to about 31 minutes) checks the Gateway's speech-to-text code under Miri, Rust's interpreter that detects undefined behavior. Installers (`runvil/.github/workflows/installers.yml`, about 20 minutes) builds the five installers and installs them on five kinds of machine; a dispatched Installers run keeps the installers as workflow artifacts for 7 days, and Installers publishes a release only when a pushed `vX.Y.Z` tag starts it. Bundle (`runvil-workshop/.github/workflows/bundle.yml`, about 18 minutes) builds Workshop's signed bundles and keeps them as workflow artifacts; it never publishes.
- **The token**: a fine-grained GitHub token, one limited to chosen repos and permissions, stored as the repository secret `RUNVIL_ALL_TESTS_TOKEN` in `cppalliance/runvil`. The token GitHub gives each workflow run can act only on the repo it runs in, so starting and reading runs in the other eight repos needs this second token.
- **Test counts**: the number of tests passed, failed, and skipped, read from the text each test runner prints in a job's log.

<product-contract>

## Product Requirements

Each of the nine repos tests itself on every push to `master`, so finding out whether every Runvil test passes today means opening nine Actions pages, or building and running all nine suites on one machine. On 2026-12-03 a local run of the suites on Andrew's 8-core machine kept the load average near 17 and took the machine's home disk from 36 GB free to 6.4 GB free. All tests starts the nine CI workflows on GitHub's runners and shows every result on one page.

- Problem and users:
  - Andrew is responsible for Runvil's CI; Vinnie Falco gave him that job on 2026-11-19. Everyone with write access to `cppalliance/runvil` can start All tests, and anyone who can open the repo's Actions tab can read its summary.
  - A person who wants to know whether every test passes on `master` now has nine pages to read, and the extras run only when someone starts each one.
- Goals:
  - One Run workflow button, on the All tests page of `cppalliance/runvil`'s Actions tab, dispatches the CI workflow of each of the nine repos on `master`.
  - Three checkboxes on the same form, unticked by default, add STT Miri, Installers, and Bundle.
  - When every run has finished, the All tests run's Summary page shows each run's result, commit, duration, and test counts, and lists every failed job and failed test with links.
- Non-goals:
  - Changing what any CI workflow or extra workflow tests.
  - Testing a branch other than `master`, or a pull request.
- Success criteria:
  - A click with the boxes unticked ends in about the time of the slowest CI run (Gateway CI took 12 to 13 minutes on 2026-11-30) plus up to three minutes: up to one for the last minute's read of the runs, and the rest to set up the job and read the job logs (the read-only run of 2026-12-03 read about 80 logs in 55 seconds).
  - The All tests run ends green exactly when every selected workflow started and its run ended in success.
  - The test counts of a run match the counts its own job logs print.
- Constraints:
  - Andrew's access on all nine repos is write, one level below admin (checked 2026-12-03 with `gh api repos/cppalliance/<repo>`). GitHub lets only admins add repository secrets, so an admin adds the secret. The token in it can belong to anyone with write access to all nine repos, Andrew included, and the admin chooses whose.
  - The script that All tests runs, `tools/run-all-tests.mjs`, needs Node 22 or later and its standard library only, like `tools/docs-claims.mjs`, so the workflow's one job runs it straight after checking out the repo and setting up Node.
  - Each CI workflow puts its runs in the concurrency group `${{ github.workflow }}-${{ github.ref }}` with `cancel-in-progress: true`, so a dispatched run on `master` and a push to `master` share one group, and a push during the All tests run cancels the dispatched run.
- Open questions: None

## Functional Specification

A person clicks Run workflow, ticks the extras they want, and confirms. One job dispatches every selected workflow on `master`, waits until all of them finish, reads their jobs and job logs, and writes the summary. The All tests run fails when GitHub refuses to start at least one selected workflow, or when at least one run it started ends in anything other than success.

- Actors and workflows:
  - A person with write access to `cppalliance/runvil` starts All tests from the Actions tab. GitHub lets only such people dispatch a workflow.
  - The All tests job runs `node tools/run-all-tests.mjs`, with one `--extra <name>` argument per ticked box.
  - The script dispatches each workflow with `return_run_details: true`, so GitHub answers with the new run's ID, and then reads that run's state once a minute.
- Inputs and outputs:
  - Inputs: the booleans `stt-miri`, `installers`, and `bundle`, and the token in `GH_TOKEN`.
  - The script writes the summary to the file `$GITHUB_STEP_SUMMARY` names, which GitHub shows on the run's Summary page, and prints the same Markdown to the job log. Run outside Actions, it prints only.
  - The summary opens with one line giving how many runs passed out of how many workflows were selected.
  - A table follows, one row per workflow. Its columns are the run (repo and workflow, linked to the run), the commit (short SHA, linked), the result, the minutes from start to finish, and the test counts as passed, failed, and skipped.
  - One entry follows for each job that failed, timed out, or was cancelled. It links the job and lists the names of its failed tests, up to 20, then the number left out.
  - For each workflow GitHub refused to start, an entry gives the HTTP status and GitHub's message.
  - A note under the table says that the counts add up every job, so a suite that CI runs on three systems counts three times, and that skipped tests include those a job's filter leaves out. For example, the `live` job of `runvil-workshop`'s CI runs 10 tests against a running Gateway, and nextest reports the other 752 tests of the crates it filters as skipped.
- States and validation:
  - Each workflow moves from dispatched to queued, in progress, and completed, or ends as not started when GitHub refuses the dispatch.
  - A run's result is GitHub's `conclusion`: `success`, `failure`, `cancelled`, `timed_out`, or another value GitHub reports, shown as GitHub writes it. The script adds three results of its own: `not started` when GitHub refuses the dispatch, `unreadable` after five failed reads of the run in a row, and `still running` at the 170-minute limit.
  - Test counts come from three line formats. cargo-nextest prints `Summary [...] N tests run: N passed, N failed, N skipped`, with `(N slow)` after passed in some runs. `cargo test` prints one `test result: ok. N passed; N failed; N ignored; ...` line per test binary. `node --test` on Node 22 prints TAP, the Test Anything Protocol, with `# pass N`, `# fail N`, `# skipped N`, `# cancelled N`, and `# todo N` lines per run. Cancelled counts as failed, and ignored and todo count as skipped.
  - Failed test names come from nextest's `FAIL` and `TIMEOUT` lines and from its lines that start with a signal name such as `SIGSEGV` or `SIGABRT` (a test process killed by that signal), from `cargo test`'s `test <name> ... FAILED` lines, and from TAP's `not ok N - <name>` lines, each name listed once.
  - A job such as `fmt` or `clippy`, which prints none of the three formats, adds only its result to the summary. A job that runs tests and other checks adds the counts of its tests.
  - The script stops waiting 170 minutes after it starts; runs still going then are reported as still running and fail the All tests run. The job's own limit is 180 minutes.
  - The script stops reading jobs and logs 176 minutes after it starts. Each run whose jobs and each job whose log it has not read by then is listed with that reason, the run's result still comes from GitHub, and the summary is written before the job's limit.
  - A run's jobs are those of the attempt whose result the script recorded. A re-run started after that, by the Re-run button on the run's page, adds an attempt whose jobs the summary leaves out.
- Errors and recovery:
  - When `GH_TOKEN` is empty, the script fails at once with a message that names the secret `RUNVIL_ALL_TESTS_TOKEN` and the repo it belongs in.
  - When GitHub refuses a dispatch, that workflow is reported as not started with the HTTP status and GitHub's message, and the others go on. GitHub answers 422 when the workflow's `on:` block lacks `workflow_dispatch`, 401 when the token has expired or been revoked, and 403 or 404 when the token cannot reach the repo.
  - A failed read of a run's state (a network error, or any status other than 200, such as a 5xx or a 401 from a token that expired during the run) is retried on the next minute's round. After five failures in a row for one run, its result reads `unreadable`, the summary gives the last error, and the All tests run fails. A failed read of a run's jobs is listed with its error, and the run's result still comes from GitHub.
  - When a job's log cannot be downloaded, the job adds its result without counts, and the summary lists the error.
  - A cancelled CI run on `master` is listed with the reason most likely for it: a push to `master` cancels a dispatched CI run, and the newer push's own run tests the newer commit. Its failed, timed-out, and cancelled jobs are listed under it, as for any run that did not succeed.
  - Cancelling the All tests run leaves the runs it started running in their own repos.
- Security and privacy behavior:
  - The token reaches the script only through the `GH_TOKEN` environment variable of its step, and GitHub masks secrets in logs. For a failed request the summary gives the HTTP status and GitHub's message, and the script never prints request headers.
  - The workflow gives the run's own token only `contents: read`, which the checkout needs; the script acts with the secret alone.
  - The nine repos are public, so the summary shows only results and logs that anyone can read already.
- Acceptance criteria:
  - With the boxes unticked, the summary lists nine CI runs, and the All tests run passes when all nine pass.
  - A CI workflow whose `on:` block lacks `workflow_dispatch` appears as not started with GitHub's 422 message, and the All tests run fails.
  - The counts for the `master` runs of 2026-12-03 match their logs: `runvil-harness` job `test` 3345 passed and 24 skipped, `runvil-workshop` job `check-workshop` 436 passed and 9 skipped, `runvil-plugin-api` job `test (ubuntu-latest)` 271 passed.

</product-contract>
<implementation-contract>

## Technical Design

A new dispatch-only workflow in `cppalliance/runvil` runs a Node script that drives the GitHub REST API with `fetch`. The script's line parser, summary writer, and main loop are exported functions that its tests import, with GitHub and the clock replaced by stand-ins. Six other repos change by one line each in their CI workflow.

- Architecture:
  - `.github/workflows/all-tests.yml`: `on: workflow_dispatch` with the three boolean inputs; `concurrency: { group: all-tests, cancel-in-progress: false }`, so a second click waits for the first run; `permissions: { contents: read }`; one job on `ubuntu-latest` with `timeout-minutes: 180` that checks out the repo, sets up Node 22, and runs the script with `GH_TOKEN: ${{ secrets.RUNVIL_ALL_TESTS_TOKEN }}`.
  - A normal run calls four endpoints, all under `https://api.github.com/repos/cppalliance/<repo>/actions`.
  - `POST /workflows/<file>/dispatches` with `{"ref": "master", "return_run_details": true}` returns 200 with `workflow_run_id`, `run_url`, and `html_url`.
  - `GET /runs/<id>` gives the run's `status`, `conclusion`, `run_attempt`, `head_sha`, `run_started_at`, and `updated_at`. The script stops reading a run once it is completed.
  - `GET /runs/<id>/attempts/<run_attempt>/jobs?per_page=100&page=<n>` gives the jobs of the attempt the script recorded, 100 at a time; the script asks for the next page until one holds fewer than 100. Reading the run's latest jobs instead could mix in a re-run's jobs.
  - `GET /jobs/<id>/logs` answers 302 with a download address that is valid for one minute. The script reads that address from the reply and downloads the log with a second request that omits the token, because the address points at storage outside GitHub's API.
  - Each API request sends `Accept: application/vnd.github+json` and `X-GitHub-Api-Version: 2022-11-28`, and every request gives up after 30 seconds. A job's log takes at most two requests, so a log read that starts before the 176-minute mark ends by 177 minutes, which leaves time to write the summary.
- Modules and interfaces:
  - `tools/run-all-tests.mjs` holds the list of workflows (the nine CI workflows and the three extras) and exports `parseTestCounts(logText)`, `renderSummary(results)`, `parseArguments(args)`, `githubClient(token)`, and `runAllTests({ github, extras, existing, now, sleep, log })`.
  - `github` holds the two functions that talk to GitHub: `call`, one REST call, which answers the status, the parsed JSON body, and a redirect's address; and `download`, one log download. `githubClient(token)` makes the real pair, and the tests pass a stand-in GitHub. `now` and `sleep` read the clock and wait a minute between rounds; the tests replace them so that a test of the 170-minute limit runs at once. `log` prints the progress lines.
  - The file runs its command-line entry only when it is the program Node started, so the tests can import it.
  - `--existing` replaces each dispatch with a read of the workflow's newest completed run on `master`, a fifth endpoint (`GET /workflows/<file>/runs?branch=master&status=completed&per_page=1`). It only reads, and it is how a person checks the summary against runs that have already finished.
  - `tools/run-all-tests.test.mjs` holds the tests (`node:test`).
- File and public API changes:
  - `cppalliance/runvil`: add `.github/workflows/all-tests.yml`, `tools/run-all-tests.mjs`, and `tools/run-all-tests.test.mjs`; in `.github/workflows/ci.yml` add `workflow_dispatch:` to `on:`, add a job `scripts` that runs `node --test tools/run-all-tests.test.mjs` on Node 22, and add `scripts` to the `needs:` list of `ci-green`.
  - `runvil-harness`, `runvil-workshop`, `runvil-plugin-api`, `runvil-plugin-bashkit`, `runvil-plugin-std`, and `runvil-plugin-web`: add `workflow_dispatch:` under `on:` in `.github/workflows/ci.yml`, one commit per repo pushed to `master` on 2026-12-03. The CI workflows of `runvil-gateway` and `runvil-cloud-providers` list it already.
- Data, persistence, failure, security, and privacy constraints:
  - The script keeps its state in memory for one run, and each run starts from the workflow list in its source.
  - The token needs Actions: Read and write on each of the nine repos: dispatch needs write, and reading runs, jobs, and logs needs read. GitHub's REST pages name only the classic `repo` scope for these calls, so the first real click confirms the fine-grained permission. An organization can require an owner to approve each fine-grained token used on its repos; whether `cppalliance` does is unknown, and if it does, an owner approves the token before the admin adds the secret.
  - Request volume: reading twelve runs once a minute is 720 requests an hour, at most about 2,040 in the 170 minutes. Each job's log takes two requests, one for the download address and one for the log, about 200 for a run without extras. GitHub allows one token 5,000 requests an hour.

</implementation-contract>
<verification-contract>

## Testing Plan

Unit tests cover the three log formats and the summary, using lines copied from job logs. A test with a stand-in GitHub drives the whole flow. A read-only run against the real runs of 2026-12-03 checks the counts, and the first click after merge checks the real dispatch.

- Unit:
  - `parseTestCounts` on excerpts of job logs of 2026-12-03: nextest from `runvil-harness` job `test` (3345 passed, 24 skipped); a failing nextest run (`430 tests run: 426 passed (6 slow), 4 failed, 13 skipped`, with four `FAIL` lines, each name printed twice), taken from a local Linux run that day of the tests of Workshop's crates `workshop`, `workshop-server`, and `workshop-server-api`; `cargo test` from `runvil-plugin-api` (six `test result:` lines adding to 271 passed); TAP from `runvil-harness` job `wording` (3 passed), and a TAP block with a `not ok` line. Each excerpt has the timestamp GitHub puts before every line and the byte-order mark at the start of a log.
  - `renderSummary`: the counts line, a row with a failed job and its test names, a not-started workflow with its message, the cap at 20 names, and a cancelled CI run that lists its failed and cancelled jobs.
  - `parseArguments`: each extra by name, `--existing`, and an unknown extra refused with the list of extras.
- Integration and end-to-end:
  - `runAllTests` against a stand-in GitHub: one dispatch answered 200, one refused with 422, runs that go from in progress to completed over three rounds, two pages of jobs, and job logs. The test checks the summary and that `runAllTests` reports the All tests run as failed. Four more tests cover a run still going at the 170-minute limit, jobs read from the attempt the run reported (attempt 2 in the test), the 176-minute limit on reading, and `--existing`, which must send no dispatch.
  - A read-only local run, `GH_TOKEN=$(gh auth token) node tools/run-all-tests.mjs --existing`, against the `master` runs of 2026-12-03, whose per-job counts must match the three counts under Acceptance criteria.
  - One `gh api` dispatch of `runvil-cloud-providers`'s CI (about one minute; it accepts dispatches already) with `return_run_details: true`, to confirm the reply's fields. It runs only with Andrew's yes, because it starts a run under his name.
  - After merge and the secret: one click with the boxes unticked.
- Regression, security, and performance:
  - `node --test tools/docs-claims.mjs` (this repo's check of how documents use the project's defined terms) and `node --test tools/run-all-tests.test.mjs`.
  - actionlint, a linter for GitHub workflow files, on `all-tests.yml` and `ci.yml`.
  - Security: `all-tests.yml` grants the run's own token only `contents: read`, and the script's only output is the summary and progress lines, checked by reading the code.
  - Performance: the read-only run reads the nine runs and their job logs, about 80, in under 2 minutes.
  - vibelight, the team's tool that outlines Rust crates for review, is not run, because this change is JavaScript and YAML.
- Exit criteria:
  - The unit and stand-in tests pass, the `--existing` counts match the job logs, actionlint reports no error in either workflow file, the `gh api` dispatch returns `workflow_run_id`, and the first real click produces a summary whose rows match the runs it started.

</verification-contract>
<decision-record>

## Decision Record

- Decisions:
  - The button and the script live in `cppalliance/runvil`, and an admin stores the token there. Everyone who can open that repo's Actions tab can read the summary, and each CI run happens in its own repo with its own cache, as on a push. On 2026-12-03 Andrew chose this from three options: this one, a repo of his own with his personal token, and one combined run that calls every CI workflow from `runvil`.
  - All tests always starts the nine CI workflows, and the form offers the extras as checkboxes that start unticked. Andrew chose this over starting the nine CI workflows alone.
  - The summary shows job results and test counts read from job logs, with failed test names. Andrew chose this over job results alone, accepting that a change in a test runner's output format can stop the counts until the parser follows it.
  - The `runvil` change goes up as a pull request from Andrew's fork. The six one-line changes went up first as pull requests too, from forks; Andrew forked the four Plugin repos for them on 2026-12-03, and GitHub makes a fork of a public repo public. Later that day Vinnie Falco asked that one-line changes skip pull requests, so the six pull requests were closed unmerged and each commit was pushed to its repo's `master`.
  - CodeRabbit's review of the `runvil` pull request found three faults, and on 2026-12-03 Andrew chose to fix all three, each with a test. A cancelled CI run listed no failed jobs, against this plan's specification. The script read a run's latest jobs, so a re-run started while All tests was waiting for other runs could mix its jobs and counts into the first attempt's result. Reading jobs and logs had no time limit, so a run that ended at the 170-minute mark could leave the summary unwritten when GitHub stops the job at 180 minutes.
  - The script reads the run ID from the dispatch reply, using `return_run_details`, which GitHub added on 2026-02-19. Matching runs by start time could pick a push run that started in the same minute.
- Rejected alternatives:
  - One combined run in which `runvil`'s workflow calls each CI workflow as a reusable workflow. It works with the run's own token, but each called workflow checks out the calling repo, so every checkout step in all nine CI workflows would need a repository argument, and all nine repos' caches would share `runvil`'s 10 GB cache limit and evict `runvil`'s own. Revisit if the token cannot be had.
  - A repo of Andrew's own holding his personal token. Only he would see the button, and runs would start under his name. Revisit if an admin cannot add the secret.
  - Re-running each repo's last `master` run through the re-run API. It works with the CI workflows as they are, but GitHub re-runs only runs younger than 30 days, and the re-run replaces the original run's results as its second attempt.
  - Running every suite on a developer's machine, which loaded the machine and filled its disk on 2026-12-03.
- Assumptions, risks, and notes:
  - Risk: a fine-grained token expires on the date its creator sets, and from then on every workflow of an All tests run is reported as not started with 401. The admin who adds the secret sets the expiry date and renews the token before it. A GitHub App owned by the organization avoids expiry, at the cost of an app ID and private key as two secrets and a step that mints a token.
  - Note: CI tests Workshop's crates `workshop`, `workshop-server`, and `workshop-server-api` on Windows only; on Linux it only builds them. A local Linux run on 2026-12-03 had 4 failures among their 430 tests while the machine was heavily loaded.
  - Result of the local checks on 2026-12-03, on Andrew's machine:
    - `node --test tools/run-all-tests.test.mjs`: 13 passed. Two deliberately broken copies of the script, one that dropped ignored tests from the `cargo test` counts and one that read only the first page of jobs, each failed one test.
    - `GH_TOKEN=$(gh auth token) node tools/run-all-tests.mjs --existing` read the newest finished `master` run of the nine CI workflows, about 80 jobs, in 55 seconds and reported 9 of 9 passed. The per-job counts match each job's log: `runvil-harness` job `test` 3345 passed and 24 skipped, `runvil-workshop` job `check-workshop` 436 passed and 9 skipped, and `runvil-plugin-api` 271 passed in each of its three test jobs. Each Plugin repo's total is three times its single-system count, because its CI tests on three systems: `runvil-plugin-api` 813, `runvil-plugin-std` 1536, `runvil-plugin-bashkit` 270, and `runvil-plugin-web` 501.
    - `node --test tools/docs-claims.mjs`: 2 passed.
    - Both workflow files parse as YAML, `ci-green` lists the new `scripts` job, and the shell step of `all-tests.yml`, run with `node` replaced by `echo`, passes `--extra stt-miri --extra bundle` for those two boxes and no argument when every box is unticked.
    - actionlint was not run: the permission check of Claude Code, the coding agent that ran these checks, refused to download and run its release binary.
    - The `gh api` dispatch check has not run; it waits for Andrew's yes.
  - Result of the checks after the review fixes, on 2026-12-03:
    - `node --test tools/run-all-tests.test.mjs`: 16 passed. Three copies of the script, each with one fix undone, each failed that fix's test and no other. The new test of a cancelled run also showed that a job with one failed test read "with 1 failed tests", which is fixed.
    - `--existing` read the newest finished `master` runs through the attempt endpoint in 52 seconds and reported 9 of 9 passed. GitHub's log storage answered HTTP 503 to two log downloads, of `runvil-plugin-bashkit`'s `fmt` and `docs` jobs, which run no tests; the summary listed both as not counted.

### Deferred and Out of Scope

- Deferred: a checkbox for `--existing` on the form. Revisit if people want a summary of the last runs without starting new ones.
- Deferred: a nightly schedule for All tests. Revisit once the button has run for a week.
- Deferred: a GitHub App in place of the token. Revisit when the token first comes up for renewal, or if the admin prefers an App.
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
  - Run the unit tests, the read-only `--existing` run, the wording check, the YAML parse, and the shell-step check, and write their results under the Decision Record's notes.
  - Run actionlint on `all-tests.yml` and `ci.yml`, and, with Andrew's yes, the `gh api` dispatch of `runvil-cloud-providers`'s CI, and write their results under the same notes.
  - In each of the six repos, commit `workflow_dispatch:` on a branch `run-all-tests` made from `upstream/master`, and push the commit to `master`.
  - With Andrew's yes, push `run-all-tests` to his fork and open the `runvil` pull request.
  - Fix the review findings Andrew chooses to fix, with a test each, in one commit on the pull request's branch.
  - After the `runvil` pull request merges, ask an admin to add the secret.
  - Click Run workflow, and write the result under the Decision Record's notes.
- Dependencies and verification:
  - The six one-line commits are on `master`, so every CI workflow accepts a dispatch once the `runvil` pull request merges.
  - GitHub shows the Run workflow button only once `all-tests.yml` is on `master` of `cppalliance/runvil`.
  - A local run needs Node 22 or later and a token in `GH_TOKEN`; `--existing` needs only read access.

</execution-plan>
