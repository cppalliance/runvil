// Starts the test workflows of the Runvil repositories on master (every CI
// workflow plus Installers and Bundle), waits for every run, and writes one
// summary: each run's result, commit, duration, and test counts, then every
// failed job and failed test.
//
// Usage: node tools/run-all-tests.mjs [--extra <name>]... [--existing]
//   --extra <name>  also start an optional workflow: stt-miri
//   --existing      start nothing, and summarize the newest finished run
//                   of each workflow on master
//
// Environment:
//   GH_TOKEN             a token with Actions read and write on every
//                        repository in DEFAULT_WORKFLOWS; --existing needs
//                        read only
//   GITHUB_STEP_SUMMARY  set by GitHub Actions; the summary is appended to
//                        the file it names as well as printed
//
// The All tests workflow (.github/workflows/all-tests.yml) runs this script
// with the repository secret RUNVIL_ALL_TESTS_TOKEN.
//
// Needs Node 22 or later, and no install.
import { appendFile } from "node:fs/promises";
import { setTimeout as delay } from "node:timers/promises";
import { parseArgs } from "node:util";

const OWNER = "cppalliance";
const BRANCH = "master";
const API = "https://api.github.com";

export const CI_WORKFLOWS = [
  "runvil",
  "runvil-core",
  "runvil-workshop",
  "runvil-gateway",
  "runvil-gateway-v2",
  "runvil-cloud-providers",
  "runvil-plugin-api",
  "runvil-plugin-bashkit",
  "runvil-plugin-std",
  "runvil-plugin-urls",
  "runvil-plugin-web",
  "runvil-agent",
].map((repo) => ({ repo, file: "ci.yml", name: "CI" }));

export const PACKAGING_WORKFLOWS = [
  { repo: "runvil", file: "installers.yml", name: "Installers" },
  { repo: "runvil-workshop", file: "bundle.yml", name: "Bundle" },
];

export const DEFAULT_WORKFLOWS = [...CI_WORKFLOWS, ...PACKAGING_WORKFLOWS];

export const EXTRA_WORKFLOWS = {
  "stt-miri": { repo: "runvil-gateway", file: "stt-miri.yml", name: "STT Miri" },
};

const POLL_MS = 60_000;
// The workflow's job stops at 180 minutes; stopping here first leaves time
// to read the finished runs and write the summary.
const DEADLINE_MS = 170 * 60_000;
// Reading one job's log takes up to two requests of REQUEST_TIMEOUT_MS each,
// so the last read that starts by this time ends a minute later, which
// leaves time to write the summary before the job stops.
const LOG_DEADLINE_MS = 176 * 60_000;
const TIME_LIMIT_TEXT = `All tests stops reading jobs and logs ${LOG_DEADLINE_MS / 60_000} minutes after it starts, so that it writes this summary before GitHub stops its job at 180 minutes`;
const MAX_READ_FAILURES = 5;
const REQUEST_TIMEOUT_MS = 30_000;
const JOBS_PER_PAGE = 100;
const MAX_LISTED_TESTS = 20;

// GitHub starts each line of a job log with a timestamp, and the log with a
// byte-order mark.
const LOG_PREFIX = /^﻿?\d{4}-\d\d-\d\dT[\d:.]+Z /;
const COLOR = /\x1b\[[0-9;]*m/g;
const NEXTEST_SUMMARY = /^\s*Summary \[[^\]]*\] \d+(?:\/\d+)? tests? run: (.*)$/;
const NEXTEST_FAILURE = /^\s*(?:FAIL|TIMEOUT|ABORT|SIG[A-Z]+) \[\s*[\d.]+s\] (?:\(\s*\d+\/\d+\) )?(.+?)\s*$/;
const CARGO_RESULT = /^test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored;/;
const CARGO_FAILURE = /^test (\S+) \.\.\. FAILED$/;
// `node --test` prints TAP on Node 22 and its spec format on later versions.
const NODE_COUNT = /^(?:#|ℹ) (pass|fail|cancelled|skipped|todo) (\d+)$/;
const TAP_FAILURE = /^\s*not ok \d+ - (.+?)(?: # .*)?$/;
const SPEC_FAILURE = /^\s*✖ (.+?) \([\d.]+m?s\)$/;
const NODE_BUCKET = { pass: "passed", fail: "failed", cancelled: "failed", skipped: "skipped", todo: "skipped" };

/**
 * Reads the test counts that cargo-nextest, `cargo test`, and `node --test`
 * print in one job log.
 *
 * @param {string} logText
 * @returns {{ counts: { passed: number, failed: number, skipped: number } | null, failedTests: string[] }}
 *   `counts` is null when the log holds none of the three runners' summaries.
 */
export function parseTestCounts(logText) {
  const counts = { passed: 0, failed: 0, skipped: 0 };
  const failedTests = new Set();
  let found = false;
  for (const raw of logText.split(/\r?\n/)) {
    const line = raw.replace(LOG_PREFIX, "").replace(COLOR, "");
    let match;
    if ((match = NEXTEST_SUMMARY.exec(line))) {
      found = true;
      for (const [, n, outcome] of match[1].matchAll(/(\d+) (passed|failed|timed out|skipped)/g)) {
        counts[outcome === "timed out" ? "failed" : outcome] += Number(n);
      }
    } else if ((match = CARGO_RESULT.exec(line))) {
      found = true;
      counts.passed += Number(match[1]);
      counts.failed += Number(match[2]);
      counts.skipped += Number(match[3]);
    } else if ((match = NODE_COUNT.exec(line))) {
      found = true;
      counts[NODE_BUCKET[match[1]]] += Number(match[2]);
    } else if (
      (match = NEXTEST_FAILURE.exec(line) ?? CARGO_FAILURE.exec(line) ?? TAP_FAILURE.exec(line) ?? SPEC_FAILURE.exec(line))
    ) {
      failedTests.add(match[1]);
    }
  }
  return { counts: found ? counts : null, failedTests: [...failedTests] };
}

/**
 * Reads the command line.
 *
 * @param {string[]} args
 * @returns {{ extras: string[], existing: boolean }}
 */
export function parseArguments(args) {
  const { values } = parseArgs({
    args,
    options: { extra: { type: "string", multiple: true }, existing: { type: "boolean" } },
  });
  const extras = values.extra ?? [];
  for (const extra of extras) {
    if (!Object.hasOwn(EXTRA_WORKFLOWS, extra)) {
      throw new Error(`unknown --extra ${extra}; the extras are ${Object.keys(EXTRA_WORKFLOWS).join(", ")}`);
    }
  }
  return { extras, existing: values.existing ?? false };
}

/**
 * A GitHub REST API client for `runAllTests`.
 *
 * `call` answers `{ status, data, location }`: `data` is the parsed JSON
 * body, and `location` the target of a redirect, which `call` leaves to the
 * caller. `download` fetches a log from the address a redirect gave.
 *
 * @param {string} token
 */
export function githubClient(token) {
  return {
    async call(method, path, body) {
      const response = await fetch(`${API}${path}`, {
        method,
        headers: {
          Accept: "application/vnd.github+json",
          Authorization: `Bearer ${token}`,
          "User-Agent": "runvil-all-tests",
          "X-GitHub-Api-Version": "2022-11-28",
          ...(body === undefined ? {} : { "Content-Type": "application/json" }),
        },
        body: body === undefined ? undefined : JSON.stringify(body),
        // A log redirect points at a storage address outside GitHub's API,
        // which must receive the request without the token.
        redirect: "manual",
        signal: AbortSignal.timeout(REQUEST_TIMEOUT_MS),
      });
      const text = await response.text();
      return {
        status: response.status,
        data: text === "" ? undefined : parseJson(text),
        location: response.headers.get("location") ?? undefined,
      };
    },
    async download(url) {
      const response = await fetch(url, { signal: AbortSignal.timeout(REQUEST_TIMEOUT_MS) });
      if (!response.ok) throw new Error(`download of a job log answered HTTP ${response.status}`);
      return response.text();
    },
  };
}

function parseJson(text) {
  try {
    return JSON.parse(text);
  } catch {
    return { message: text.slice(0, 200) };
  }
}

/**
 * Starts every default workflow (all CI workflows plus Installers and
 * Bundle), and each extra asked for, on master; waits for the runs; reads
 * their jobs and logs; and returns the summary.
 *
 * @param {object} options
 * @param {ReturnType<typeof githubClient>} options.github
 * @param {string[]} [options.extras] keys of EXTRA_WORKFLOWS
 * @param {boolean} [options.existing] read the newest finished runs and start nothing
 * @param {() => number} [options.now]
 * @param {(ms: number) => Promise<unknown>} [options.sleep]
 * @param {(line: string) => void} [options.log] progress lines
 * @returns {Promise<{ markdown: string, passed: boolean }>}
 */
export async function runAllTests({ github, extras = [], existing = false, now = Date.now, sleep = delay, log = console.log }) {
  const workflows = [...DEFAULT_WORKFLOWS, ...extras.map((extra) => EXTRA_WORKFLOWS[extra])];
  const results = workflows.map((workflow) => ({ workflow, jobs: [], readFailures: 0 }));
  const started = now();
  for (const result of results) {
    await start(github, result, existing);
    if (result.runId !== undefined) log(`${label(result)}: ${runUrl(result)}`);
  }
  await waitForRuns(github, results, { deadline: started + DEADLINE_MS, now, sleep, log });
  const reading = { deadline: started + LOG_DEADLINE_MS, now };
  for (const result of results) {
    if (result.run?.status === "completed") await readJobs(github, result, reading);
  }
  return { markdown: renderSummary(results, { existing }), passed: results.every(passedRun) };
}

async function start(github, result, existing) {
  const { repo, file } = result.workflow;
  const workflowPath = `/repos/${OWNER}/${repo}/actions/workflows/${file}`;
  try {
    if (existing) {
      const response = await github.call("GET", `${workflowPath}/runs?branch=${BRANCH}&status=completed&per_page=1`);
      if (response.status !== 200) {
        result.startError = describe(response);
      } else if (response.data.workflow_runs.length === 0) {
        result.startError = `${file} has no finished run on ${BRANCH}`;
      } else {
        result.runId = response.data.workflow_runs[0].id;
      }
      return;
    }
    const response = await github.call("POST", `${workflowPath}/dispatches`, { ref: BRANCH, return_run_details: true });
    if (response.status === 200 && Number.isInteger(response.data?.workflow_run_id)) {
      result.runId = response.data.workflow_run_id;
    } else if (response.status === 204) {
      result.startError = "GitHub started a run and answered HTTP 204 without its ID, so the run cannot be followed";
    } else {
      result.startError = describe(response);
    }
  } catch (error) {
    result.startError = errorText(error);
  }
}

async function waitForRuns(github, results, { deadline, now, sleep, log }) {
  let waiting = results.filter((result) => result.runId !== undefined);
  for (;;) {
    for (const result of waiting) await readRun(github, result);
    waiting = waiting.filter((result) => result.run?.status !== "completed" && result.readError === undefined);
    if (waiting.length === 0) return;
    if (now() >= deadline) {
      for (const result of waiting) result.stillRunning = true;
      return;
    }
    log(`waiting for ${waiting.length} runs: ${waiting.map((result) => `${label(result)} (${result.run?.status ?? "not read yet"})`).join(", ")}`);
    await sleep(POLL_MS);
  }
}

async function readRun(github, result) {
  try {
    const response = await github.call("GET", `/repos/${OWNER}/${result.workflow.repo}/actions/runs/${result.runId}`);
    if (response.status === 200) {
      result.run = response.data;
      result.readFailures = 0;
      return;
    }
    noteReadFailure(result, describe(response));
  } catch (error) {
    noteReadFailure(result, errorText(error));
  }
}

function noteReadFailure(result, message) {
  result.readFailures += 1;
  if (result.readFailures >= MAX_READ_FAILURES) result.readError = message;
}

// The jobs come from the attempt whose result `readRun` recorded, so a
// re-run started while other runs are still going cannot mix two attempts.
async function readJobs(github, result, reading) {
  const { repo } = result.workflow;
  try {
    for (let page = 1; ; page += 1) {
      if (reading.now() >= reading.deadline) {
        result.jobsError = TIME_LIMIT_TEXT;
        return;
      }
      const response = await github.call(
        "GET",
        `/repos/${OWNER}/${repo}/actions/runs/${result.runId}/attempts/${result.run.run_attempt}/jobs?per_page=${JOBS_PER_PAGE}&page=${page}`,
      );
      if (response.status !== 200) {
        result.jobsError = describe(response);
        return;
      }
      for (const job of response.data.jobs) result.jobs.push(await readJob(github, repo, job, reading));
      if (response.data.jobs.length < JOBS_PER_PAGE) return;
    }
  } catch (error) {
    result.jobsError = errorText(error);
  }
}

async function readJob(github, repo, job, reading) {
  const entry = { name: job.name, url: job.html_url, conclusion: job.conclusion, counts: null, failedTests: [] };
  if (job.conclusion === null || job.conclusion === "skipped") return entry;
  if (reading.now() >= reading.deadline) {
    entry.logError = TIME_LIMIT_TEXT;
    return entry;
  }
  try {
    const response = await github.call("GET", `/repos/${OWNER}/${repo}/actions/jobs/${job.id}/logs`);
    if (response.status !== 302 || response.location === undefined) {
      entry.logError = describe(response);
      return entry;
    }
    const parsed = parseTestCounts(await github.download(response.location));
    entry.counts = parsed.counts;
    entry.failedTests = parsed.failedTests;
  } catch (error) {
    entry.logError = errorText(error);
  }
  return entry;
}

function describe(response) {
  const message = response.data?.message;
  return message === undefined ? `HTTP ${response.status}` : `HTTP ${response.status}: ${message}`;
}

function errorText(error) {
  return error instanceof Error ? error.message : String(error);
}

function label(result) {
  return `${result.workflow.repo} ${result.workflow.name}`;
}

function runUrl(result) {
  return `https://github.com/${OWNER}/${result.workflow.repo}/actions/runs/${result.runId}`;
}

function passedRun(result) {
  return result.run?.status === "completed" && result.run.conclusion === "success" && result.readError === undefined;
}

/**
 * Writes the Markdown summary of the runs `runAllTests` followed.
 *
 * @param {object[]} results
 * @param {{ existing?: boolean }} [options]
 * @returns {string}
 */
export function renderSummary(results, { existing = false } = {}) {
  const title = existing ? `Newest finished runs on ${BRANCH}` : "All tests";
  const lines = [
    `## ${title}: ${results.filter(passedRun).length} of ${results.length} runs passed`,
    "",
    "| Run | Commit | Result | Minutes | Tests passed / failed / skipped |",
    "| --- | --- | --- | --- | --- |",
    ...results.map(tableRow),
    "",
    "The test counts add up every job of a run, so a suite that a workflow runs on three systems counts three times. Skipped tests include those a job's filter leaves out.",
  ];
  const problems = results.flatMap(problemLines);
  if (problems.length > 0) lines.push("", "### What failed, and what could not be read", "", ...problems);
  return `${lines.join("\n")}\n`;
}

function tableRow(result) {
  const run = result.run;
  const name = result.runId === undefined ? label(result) : `[${label(result)}](${runUrl(result)})`;
  const sha = run?.head_sha;
  const commit = sha === undefined ? "-" : `[${sha.slice(0, 9)}](https://github.com/${OWNER}/${result.workflow.repo}/commit/${sha})`;
  const minutes =
    run?.status === "completed" ? String(Math.round((Date.parse(run.updated_at) - Date.parse(run.run_started_at)) / 60_000)) : "-";
  return `| ${name} | ${commit} | ${resultText(result)} | ${minutes} | ${countsText(result.jobs)} |`;
}

function resultText(result) {
  if (result.startError !== undefined) return "not started";
  if (result.readError !== undefined) return "unreadable";
  if (result.stillRunning) return "still running";
  if (result.run === undefined) return "-";
  return result.run.status === "completed" ? result.run.conclusion : result.run.status;
}

function countsText(jobs) {
  const counted = jobs.filter((job) => job.counts !== null);
  if (counted.length === 0) return "-";
  const sum = (key) => counted.reduce((total, job) => total + job.counts[key], 0);
  return `${sum("passed")} / ${sum("failed")} / ${sum("skipped")}`;
}

function problemLines(result) {
  const name = `**${label(result)}**`;
  if (result.startError !== undefined) return [`- ${name} could not start: ${result.startError}`];
  const run = `([run](${runUrl(result)}))`;
  if (result.readError !== undefined) return [`- ${name} ${run}: its state could not be read: ${result.readError}`];
  if (result.stillRunning) return [`- ${name} ${run} was still running ${DEADLINE_MS / 60_000} minutes after this run started.`];
  const lines = [];
  if (result.run.conclusion !== "success") {
    if (result.run.conclusion === "cancelled" && result.workflow.file === "ci.yml") {
      lines.push(
        `- ${name} ${run} was cancelled. A push to ${BRANCH} cancels a CI run on ${BRANCH} that is still going, and the push's own CI run tests the newer commit.`,
      );
    } else {
      lines.push(`- ${name} ${run} ended in ${result.run.conclusion}.`);
    }
    for (const job of result.jobs.filter((entry) => !["success", "skipped", null].includes(entry.conclusion))) {
      lines.push(...failedJobLines(job));
    }
  }
  if (result.jobsError !== undefined) lines.push(`- ${name} ${run}: its jobs could not be read: ${result.jobsError}`);
  for (const job of result.jobs.filter((entry) => entry.logError !== undefined)) {
    lines.push(`- ${name}: the tests of job [${job.name}](${job.url}) are not counted: ${job.logError}`);
  }
  return lines;
}

function failedJobLines(job) {
  const head = `  - Job [${job.name}](${job.url}) ended in ${job.conclusion}`;
  if (job.failedTests.length === 0) return [`${head}.`];
  const shown = job.failedTests.slice(0, MAX_LISTED_TESTS).map((test) => `    - \`${test.replaceAll("`", "'")}\``);
  const left = job.failedTests.length - shown.length;
  return [
    `${head}, with ${job.failedTests.length} failed ${job.failedTests.length === 1 ? "test" : "tests"}:`,
    ...shown,
    ...(left > 0 ? [`    - and ${left} more`] : []),
  ];
}

async function main() {
  const { extras, existing } = parseArguments(process.argv.slice(2));
  const token = process.env.GH_TOKEN ?? "";
  if (token === "") {
    throw new Error(
      "GH_TOKEN is empty. In GitHub Actions it comes from the repository secret RUNVIL_ALL_TESTS_TOKEN of cppalliance/runvil; for a local run, export a token, such as `GH_TOKEN=$(gh auth token)`.",
    );
  }
  const { markdown, passed } = await runAllTests({ github: githubClient(token), extras, existing });
  console.log(markdown);
  if (process.env.GITHUB_STEP_SUMMARY) await appendFile(process.env.GITHUB_STEP_SUMMARY, markdown);
  process.exitCode = passed ? 0 : 1;
}

// The tests import this file, so the command runs only when Node started
// this file itself.
if (process.argv[1] === import.meta.filename) {
  try {
    await main();
  } catch (error) {
    console.error(`run-all-tests: ${errorText(error)}`);
    process.exitCode = 1;
  }
}
