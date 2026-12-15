// Tests of tools/run-all-tests.mjs: node --test tools/run-all-tests.test.mjs
//
// The log lines below are copied from job logs of 2026-12-03, with the
// timestamp GitHub puts before every line and the byte-order mark at the
// start of a log.
import assert from "node:assert/strict";
import { test } from "node:test";
import { CI_WORKFLOWS, DEFAULT_WORKFLOWS, parseArguments, parseTestCounts, renderSummary, runAllTests } from "./run-all-tests.mjs";

const log = (...lines) => `﻿${lines.map((line) => `2026-12-03T14:09:41.0163847Z ${line}`).join("\n")}\n`;

const NEXTEST_PASS = log(
  "##[group]Run cargo nextest run --locked --workspace --all-features",
  "    Starting 3345 tests across 23 binaries (24 tests skipped)",
  "     Summary [  68.199s] 3345 tests run: 3345 passed, 24 skipped",
);

const FAILED_TESTS = [
  "workshop::bin/runvil-workshop gateway::tests::boot::matching_boot_publication_survives_closure_and_server_teardown",
  "workshop::bin/runvil-workshop gateway::tests::boot::closed_boot_publication_cleans_unpublished_owner_then_continues_teardown",
  "workshop-server::it chat_gate::files::gate_the_models_shell_call_makes_a_file_the_file_tools_read",
  "workshop-server::it chat_gate::files::gate_the_models_file_tool_calls_change_a_file_of_the_run",
];
const NEXTEST_FAIL = log(
  `        FAIL [  44.132s] ( 24/430) ${FAILED_TESTS[0]}`,
  `        FAIL [  76.572s] ( 32/430) ${FAILED_TESTS[1]}`,
  `        FAIL [  11.037s] (308/430) ${FAILED_TESTS[2]}`,
  `        FAIL [  11.274s] (314/430) ${FAILED_TESTS[3]}`,
  "     Summary [ 114.222s] 430 tests run: 426 passed (6 slow), 4 failed, 13 skipped",
  `        FAIL [  44.132s] ( 24/430) ${FAILED_TESTS[0]}`,
  `        FAIL [  76.572s] ( 32/430) ${FAILED_TESTS[1]}`,
  `        FAIL [  11.037s] (308/430) ${FAILED_TESTS[2]}`,
  `        FAIL [  11.274s] (314/430) ${FAILED_TESTS[3]}`,
);

const CARGO_PASS = log(
  "test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.05s",
  "test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s",
  "test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s",
  "test result: ok. 233 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.09s",
  "test result: ok. 23 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s",
  "test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s",
);

const TAP_PASS = log(
  "ok 1 - rulebooks use Engine, Harness, Host, and Plugin as the root AGENTS.md defines them",
  "ok 2 - Engine crates name the caller, never the Host or the Harness's crates and types",
  "ok 3 - the root AGENTS.md and the Pack-facing crates' comments never describe Pack activation",
  "# tests 3",
  "# suites 0",
  "# pass 3",
  "# fail 0",
  "# cancelled 0",
  "# skipped 0",
  "# todo 0",
  "# duration_ms 412.461358",
);

test("nextest's summary line gives the counts of a passing run", () => {
  assert.deepEqual(parseTestCounts(NEXTEST_PASS), { counts: { passed: 3345, failed: 0, skipped: 24 }, failedTests: [] });
});

test("a failing nextest run gives its counts and names each failed test once", () => {
  assert.deepEqual(parseTestCounts(NEXTEST_FAIL), { counts: { passed: 426, failed: 4, skipped: 13 }, failedTests: FAILED_TESTS });
});

test("a nextest test that timed out counts as failed", () => {
  const { counts, failedTests } = parseTestCounts(
    log("     TIMEOUT [ 60.002s] ( 3/9) runvil-engine::it slow::case", "     Summary [  61.000s] 9 tests run: 8 passed, 1 timed out, 2 skipped"),
  );
  assert.deepEqual(counts, { passed: 8, failed: 1, skipped: 2 });
  assert.deepEqual(failedTests, ["runvil-engine::it slow::case"]);
});

test("cargo test's result lines add up over every test binary", () => {
  assert.deepEqual(parseTestCounts(CARGO_PASS), { counts: { passed: 271, failed: 0, skipped: 0 }, failedTests: [] });
});

test("a failing cargo test run names the failed test and counts ignored tests as skipped", () => {
  const { counts, failedTests } = parseTestCounts(
    log(
      "test tools::read::reads_a_file ... ok",
      "test tools::glob::keeps_sorted_order ... FAILED",
      "test result: FAILED. 1 passed; 1 failed; 2 ignored; 0 measured; 0 filtered out; finished in 0.01s",
    ),
  );
  assert.deepEqual(counts, { passed: 1, failed: 1, skipped: 2 });
  assert.deepEqual(failedTests, ["tools::glob::keeps_sorted_order"]);
});

test("node --test TAP summaries add up, with cancelled as failed and todo as skipped", () => {
  const second = log("not ok 2 - the summary lists a failed job", "# pass 4", "# fail 1", "# cancelled 1", "# skipped 2", "# todo 1");
  const { counts, failedTests } = parseTestCounts(TAP_PASS + second);
  assert.deepEqual(counts, { passed: 7, failed: 2, skipped: 3 });
  assert.deepEqual(failedTests, ["the summary lists a failed job"]);
});

test("node --test's spec format on later Node versions gives the same counts", () => {
  const { counts, failedTests } = parseTestCounts(log("✖ a failed Revert All keeps the unsaved edits (138.367043ms)", "ℹ pass 210", "ℹ fail 1"));
  assert.deepEqual(counts, { passed: 210, failed: 1, skipped: 0 });
  assert.deepEqual(failedTests, ["a failed Revert All keeps the unsaved edits"]);
});

test("a log that runs other checks gives no counts", () => {
  assert.deepEqual(parseTestCounts(log("##[group]Run cargo fmt --all --check", "##[endgroup]")), { counts: null, failedTests: [] });
});

test("the command line takes each extra by name and rejects others", () => {
  assert.deepEqual(parseArguments(["--extra", "stt-miri"]), { extras: ["stt-miri"], existing: false });
  assert.deepEqual(parseArguments(["--existing"]), { extras: [], existing: true });
  assert.throws(() => parseArguments(["--extra", "miri"]), { message: "unknown --extra miri; the extras are stt-miri" });
});

function completedRun(id, conclusion, attempt = 1) {
  return {
    id,
    status: "completed",
    conclusion,
    run_attempt: attempt,
    head_sha: "af9eb141d0123456789",
    run_started_at: "2026-12-03T14:08:28Z",
    updated_at: "2026-12-03T14:11:12Z",
  };
}

test("the summary gives one row per workflow and lists what failed", () => {
  const job = (name, conclusion, counts, failedTests = []) => ({ name, url: `https://example.test/${name}`, conclusion, counts, failedTests });
  const results = [
    { workflow: CI_WORKFLOWS[1], runId: 11, run: completedRun(11, "success"), jobs: [job("test", "success", { passed: 3345, failed: 0, skipped: 24 }), job("fmt", "success", null)] },
    {
      workflow: CI_WORKFLOWS[2],
      runId: 12,
      run: completedRun(12, "failure"),
      jobs: [job("check-workshop", "failure", { passed: 426, failed: 25, skipped: 13 }, Array.from({ length: 25 }, (_, i) => `t${i}`))],
    },
    { workflow: CI_WORKFLOWS[6], jobs: [], startError: "HTTP 422: Workflow does not have 'workflow_dispatch' trigger" },
  ];
  const markdown = renderSummary(results);
  assert.match(markdown, /^## All tests: 1 of 3 runs passed$/m);
  assert.ok(
    markdown.includes(
      "| [runvil-harness CI](https://github.com/cppalliance/runvil-harness/actions/runs/11) | [af9eb141d](https://github.com/cppalliance/runvil-harness/commit/af9eb141d0123456789) | success | 3 | 3345 / 0 / 24 |",
    ),
  );
  assert.ok(markdown.includes("| runvil-plugin-api CI | - | not started | - | - |"));
  assert.ok(markdown.includes("  - Job [check-workshop](https://example.test/check-workshop) ended in failure, with 25 failed tests:"));
  assert.ok(markdown.includes("    - `t19`\n    - and 5 more"));
  assert.ok(!markdown.includes("`t20`"));
  assert.ok(markdown.includes("- **runvil-plugin-api CI** could not start: HTTP 422: Workflow does not have 'workflow_dispatch' trigger"));
});

test("a cancelled CI run still lists the jobs that failed and their failed tests", () => {
  const job = (name, conclusion, failedTests = []) => ({ name, url: `https://example.test/${name}`, conclusion, counts: null, failedTests });
  const results = [
    {
      workflow: CI_WORKFLOWS[2],
      runId: 12,
      run: completedRun(12, "cancelled"),
      jobs: [job("check-workshop", "failure", ["t0"]), job("check-gateway", "cancelled"), job("fmt", "success")],
    },
  ];
  const markdown = renderSummary(results);
  assert.ok(markdown.includes("was cancelled. A push to master cancels a CI run on master that is still going"));
  assert.ok(markdown.includes("  - Job [check-workshop](https://example.test/check-workshop) ended in failure, with 1 failed test:\n    - `t0`"));
  assert.ok(markdown.includes("  - Job [check-gateway](https://example.test/check-gateway) ended in cancelled."));
  assert.ok(!markdown.includes("Job [fmt]"));
});

// A stand-in for GitHub's REST API. Each run is in progress for the first
// two reads of its state and then finishes; runvil-plugin-std's CI cannot be
// dispatched, runvil-workshop's CI fails, and runvil-harness has 101 jobs,
// two pages.
function fakeGitHub() {
  const calls = [];
  const reads = new Map();
  const workflowOf = (id) => DEFAULT_WORKFLOWS[id - 1];
  const github = {
    async call(method, path, body) {
      calls.push(`${method} ${path}`);
      let match;
      if ((match = /^\/repos\/cppalliance\/([\w-]+)\/actions\/workflows\/([\w.-]+)\/dispatches$/.exec(path))) {
        assert.deepEqual(body, { ref: "master", return_run_details: true });
        if (match[1] === "runvil-plugin-std" && match[2] === "ci.yml") {
          return { status: 422, data: { message: "Workflow does not have 'workflow_dispatch' trigger" } };
        }
        const id = DEFAULT_WORKFLOWS.findIndex((workflow) => workflow.repo === match[1] && workflow.file === match[2]) + 1;
        return { status: 200, data: { workflow_run_id: id, run_url: "", html_url: "" } };
      }
      if ((match = /^\/repos\/cppalliance\/[\w-]+\/actions\/runs\/(\d+)$/.exec(path))) {
        const id = Number(match[1]);
        reads.set(id, (reads.get(id) ?? 0) + 1);
        if (reads.get(id) <= 2) return { status: 200, data: { id, status: "in_progress", conclusion: null } };
        const workflow = workflowOf(id);
        const failing = workflow.repo === "runvil-workshop" && workflow.file === "ci.yml";
        return { status: 200, data: completedRun(id, failing ? "failure" : "success") };
      }
      if ((match = /^\/repos\/cppalliance\/[\w-]+\/actions\/runs\/(\d+)\/attempts\/1\/jobs\?per_page=100&page=(\d+)$/.exec(path))) {
        const id = Number(match[1]);
        const page = Number(match[2]);
        const workflow = workflowOf(id);
        const count = workflow.repo === "runvil-harness" ? (page === 1 ? 100 : 1) : page === 1 ? 2 : 0;
        const failing = workflow.repo === "runvil-workshop" && workflow.file === "ci.yml";
        const jobs = Array.from({ length: count }, (_, i) => ({
          id: id * 1000 + (page - 1) * 100 + i,
          name: i === 0 ? "test" : `job ${i}`,
          html_url: `https://example.test/jobs/${id}/${i}`,
          conclusion: failing && i === 0 ? "failure" : "success",
        }));
        return { status: 200, data: { jobs } };
      }
      if ((match = /^\/repos\/cppalliance\/[\w-]+\/actions\/jobs\/(\d+)\/logs$/.exec(path))) {
        return { status: 302, data: undefined, location: `https://logs.example.test/${match[1]}` };
      }
      throw new Error(`the stand-in GitHub was asked for ${method} ${path}`);
    },
    async download(url) {
      const jobId = Number(url.split("/").pop());
      const workflow = workflowOf(Math.floor(jobId / 1000));
      if (workflow.repo === "runvil-workshop" && workflow.file === "ci.yml" && jobId % 1000 === 0) return NEXTEST_FAIL;
      return jobId % 1000 === 0 ? NEXTEST_PASS : log("##[group]Run cargo fmt --all --check");
    },
  };
  return { github, calls };
}

test("runAllTests dispatches every default workflow, waits for the runs, and summarizes them", async () => {
  const { github, calls } = fakeGitHub();
  let sleeps = 0;
  const progress = [];
  const { markdown, passed } = await runAllTests({
    github,
    now: () => 0,
    sleep: async () => {
      sleeps += 1;
    },
    log: (line) => progress.push(line),
  });
  assert.equal(passed, false);
  assert.equal(sleeps, 2);
  assert.equal(calls.filter((call) => call.startsWith("POST ")).length, DEFAULT_WORKFLOWS.length);
  assert.match(markdown, new RegExp(`^## All tests: ${DEFAULT_WORKFLOWS.length - 2} of ${DEFAULT_WORKFLOWS.length} runs passed$`, "m"));
  assert.ok(markdown.includes("| runvil-plugin-std CI | - | not started | - | - |"));
  assert.ok(markdown.includes("| [runvil-harness CI](https://github.com/cppalliance/runvil-harness/actions/runs/2) |"));
  assert.ok(markdown.includes("| [runvil-gateway-v2 CI]("));
  assert.ok(markdown.includes("| [runvil-plugin-urls CI]("));
  assert.ok(markdown.includes("| [runvil Installers]("));
  assert.ok(markdown.includes("| [runvil-workshop Bundle]("));
  assert.ok(markdown.includes("| success | 3 | 3345 / 0 / 24 |"));
  assert.ok(markdown.includes("| failure | 3 | 426 / 4 / 13 |"));
  assert.ok(markdown.includes(`    - \`${FAILED_TESTS[3]}\``));
  assert.ok(markdown.includes("- **runvil-plugin-std CI** could not start: HTTP 422: Workflow does not have 'workflow_dispatch' trigger"));
  assert.ok(calls.includes("GET /repos/cppalliance/runvil-harness/actions/runs/2/attempts/1/jobs?per_page=100&page=2"));
  assert.ok(progress.some((line) => line.startsWith(`waiting for ${DEFAULT_WORKFLOWS.length - 1} runs: runvil CI (in_progress)`)));
});

test("a run that is still going at the deadline is reported as still running", async () => {
  const github = {
    async call(method, path) {
      if (method === "POST") return { status: 200, data: { workflow_run_id: 7 } };
      if (path.endsWith("/runs/7")) return { status: 200, data: { id: 7, status: "in_progress", conclusion: null } };
      throw new Error(`unexpected ${method} ${path}`);
    },
  };
  let clock = 0;
  const { markdown, passed } = await runAllTests({
    github,
    now: () => clock,
    sleep: async (ms) => {
      clock += ms;
    },
    log: () => {},
  });
  assert.equal(passed, false);
  assert.ok(markdown.includes("| still running | - | - |"));
  assert.ok(markdown.includes("was still running 170 minutes after this run started."));
});

test("the jobs are read from the attempt whose result was recorded, not from a later re-run", async () => {
  const calls = [];
  const github = {
    async call(method, path) {
      calls.push(`${method} ${path}`);
      if (method === "POST") return { status: 200, data: { workflow_run_id: 7 } };
      if (path.endsWith("/runs/7")) return { status: 200, data: completedRun(7, "failure", 2) };
      if (path.includes("/runs/7/attempts/2/jobs?")) {
        return { status: 200, data: { jobs: [{ id: 70, name: "test", html_url: "https://example.test/70", conclusion: "failure" }] } };
      }
      if (path.endsWith("/jobs/70/logs")) return { status: 302, location: "https://logs.example.test/70" };
      throw new Error(`unexpected ${method} ${path}`);
    },
    async download() {
      return NEXTEST_FAIL;
    },
  };
  const { markdown } = await runAllTests({ github, now: () => 0, sleep: async () => {}, log: () => {} });
  assert.ok(calls.includes("GET /repos/cppalliance/runvil/actions/runs/7/attempts/2/jobs?per_page=100&page=1"));
  assert.ok(!calls.some((call) => call.includes("/attempts/1/") || call.includes("filter=")));
  assert.ok(markdown.includes("| failure | 3 | 426 / 4 / 13 |"));
});

test("near the job's time limit the jobs and logs left unread are listed and the summary is still written", async () => {
  let clock = 0;
  const downloads = [];
  const github = {
    async call(method, path) {
      if (method === "POST") {
        const [, , , repo, , , file] = path.split("/");
        return {
          status: 200,
          data: { workflow_run_id: DEFAULT_WORKFLOWS.findIndex((workflow) => workflow.repo === repo && workflow.file === file) + 1 },
        };
      }
      let match;
      if ((match = /\/runs\/(\d+)$/.exec(path))) return { status: 200, data: completedRun(Number(match[1]), "success") };
      if ((match = /\/runs\/(\d+)\/attempts\/1\/jobs\?/.exec(path))) {
        const id = Number(match[1]);
        const jobs = [0, 1].map((i) => ({ id: id * 10 + i, name: `job ${i}`, html_url: `https://example.test/${id * 10 + i}`, conclusion: "success" }));
        return { status: 200, data: { jobs } };
      }
      if ((match = /\/jobs\/(\d+)\/logs$/.exec(path))) return { status: 302, location: `https://logs.example.test/${match[1]}` };
      throw new Error(`unexpected ${method} ${path}`);
    },
    async download(url) {
      downloads.push(url);
      clock = 176 * 60_000;
      return NEXTEST_PASS;
    },
  };
  const { markdown, passed } = await runAllTests({ github, now: () => clock, sleep: async () => {}, log: () => {} });
  assert.deepEqual(downloads, ["https://logs.example.test/10"]);
  assert.equal(passed, true);
  assert.match(markdown, new RegExp(`^## All tests: ${DEFAULT_WORKFLOWS.length} of ${DEFAULT_WORKFLOWS.length} runs passed$`, "m"));
  assert.ok(markdown.includes("| success | 3 | 3345 / 0 / 24 |"));
  const reason = "All tests stops reading jobs and logs 176 minutes after it starts, so that it writes this summary before GitHub stops its job at 180 minutes";
  assert.ok(markdown.includes(`- **runvil CI**: the tests of job [job 1](https://example.test/11) are not counted: ${reason}`));
  assert.ok(markdown.includes(`- **runvil-harness CI** ([run](https://github.com/cppalliance/runvil-harness/actions/runs/2)): its jobs could not be read: ${reason}`));
});

test("--existing reads the newest finished run of each workflow and starts nothing", async () => {
  const calls = [];
  const github = {
    async call(method, path) {
      calls.push(`${method} ${path}`);
      if (/\/workflows\/[\w.-]+\/runs\?branch=master&status=completed&per_page=1$/.test(path)) {
        return { status: 200, data: { workflow_runs: [{ id: 5 }] } };
      }
      if (path.endsWith("/runs/5")) return { status: 200, data: completedRun(5, "success") };
      if (path.includes("/runs/5/attempts/1/jobs?")) return { status: 200, data: { jobs: [] } };
      throw new Error(`unexpected ${method} ${path}`);
    },
  };
  const { markdown, passed } = await runAllTests({ github, existing: true, now: () => 0, sleep: async () => {}, log: () => {} });
  assert.equal(passed, true);
  assert.equal(calls.filter((call) => call.startsWith("POST ")).length, 0);
  assert.match(markdown, new RegExp(`^## Newest finished runs on master: ${DEFAULT_WORKFLOWS.length} of ${DEFAULT_WORKFLOWS.length} runs passed$`, "m"));
});
