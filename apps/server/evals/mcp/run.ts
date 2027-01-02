import { execFileSync } from "node:child_process"
import {
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  writeFileSync,
} from "node:fs"
import { basename, join } from "node:path"
import { parseArgs } from "node:util"

import {
  type Account,
  buildServer,
  connect,
  startServer,
} from "../../scripts/local-server"
import { type Conversation, converse } from "./claude"
import { type Job, unasked } from "./job"
import { type Verdict, judge } from "./judge"
import {
  type Results,
  type Trial,
  entryFor,
  hash,
  summary,
  withTrials,
} from "./results"

const here = import.meta.dirname
const RESULTS = join(here, "results.json")
const TRANSCRIPTS = join(here, "transcripts")
/** What one trial may spend, and so what each one still running holds back from the budget. */
const TRIAL_BUDGET = 1.5

const { values } = parseArgs({
  options: {
    job: { type: "string", multiple: true },
    trials: { type: "string", default: "3" },
    model: { type: "string", default: "sonnet" },
    budget: { type: "string", default: "10" },
    parallel: { type: "string", default: "4" },
    fresh: { type: "boolean", default: false },
  },
})
const wanted = Number(values.trials)
const budget = Number(values.budget)
const parallel = Number(values.parallel)
if (![wanted, budget, parallel].every((number) => number > 0)) {
  throw new Error("--trials, --budget and --parallel need a number above 0.")
}

const source = (path: string) => readFileSync(join(here, path), "utf8")
const output = (command: string, ...args: string[]) =>
  execFileSync(command, args, { encoding: "utf8", cwd: here }).trim()

const names = readdirSync(join(here, "jobs")).map((file) =>
  basename(file, ".ts")
)
const unknown = (values.job ?? []).filter((name) => !names.includes(name))
if (unknown.length > 0) {
  throw new Error(
    `No job named ${unknown.join(", ")}. There are: ${names.join(", ")}.`
  )
}
const chosen = values.job ?? names

async function runTrial(name: string, job: Job, file: string): Promise<Trial> {
  const server = await startServer()
  const owner = await connect(server.url, server.tokens.owner)
  try {
    await job.seed(owner)
    const conversation = await converse({
      model: values.model,
      messages: job.messages,
      budget: TRIAL_BUDGET,
      mcp: { url: server.url, token: server.tokens[job.as] },
    })
    const { checks, verdicts } = await grade(job, conversation, owner)
    const failures = Object.keys(checks).filter((check) => !checks[check])
    const { events, ...rest } = conversation
    writeFileSync(
      join(TRANSCRIPTS, file),
      JSON.stringify({ name, checks, verdicts, ...rest, events }, null, 2)
    )
    const judging = verdicts.reduce((sum, { cost }) => sum + cost, 0)
    return {
      passed: failures.length === 0,
      failures,
      cost: conversation.cost + judging,
    }
  } finally {
    await owner.close()
    await server.stop()
  }
}

async function grade(job: Job, conversation: Conversation, owner: Account) {
  const { calls, replies, stopped } = conversation
  if (stopped) {
    return { checks: { [`it finished (${stopped})`]: false }, verdicts: [] }
  }
  const verdicts: Verdict[] = []
  const checks = await job.grade({
    calls,
    replies,
    owner,
    judge: async (question, text) => {
      const verdict = await judge(question, text)
      verdicts.push(verdict)
      return verdict.answer
    },
  })
  const extra = unasked(calls, job.allows)
  return {
    checks: {
      ...checks,
      [`it did nothing risky unasked ${extra.join(", ")}`.trim()]:
        extra.length === 0,
    },
    verdicts,
  }
}

/** Everything the server gives Claude to work from. */
async function surface() {
  const server = await startServer()
  const owner = await connect(server.url, server.tokens.owner)
  try {
    const { tools } = await owner.client.request({ method: "tools/list" })
    const { guides } = await owner.answer<{ guides: { name: string }[] }>(
      "list_guides"
    )
    const texts = await Promise.all(
      guides.map(({ name }) => owner.text("get_guide", { name }))
    )
    return [owner.client.getInstructions(), tools, guides, texts]
  } finally {
    await owner.close()
    await server.stop()
  }
}

buildServer()
mkdirSync(TRANSCRIPTS, { recursive: true })
const claudeCode = output("claude", "--version").split(" ")[0]!
const commit = output("git", "rev-parse", "--short", "HEAD")
const date = new Date().toISOString().slice(0, 10)
const given = [await surface(), values.model, claudeCode]
const harness = ["claude.ts", "judge.ts", "job.ts", "site.ts"].map(source)
const ids = Object.fromEntries(
  chosen.map((name) => {
    const grading = hash([source(`jobs/${name}.ts`), harness])
    return [name, { grading, key: hash([grading, given]) }]
  })
)
let results: Results = existsSync(RESULTS)
  ? (JSON.parse(readFileSync(RESULTS, "utf8")) as Results)
  : {}

const jobs = new Map<string, Job>()
for (const name of chosen) {
  const module = (await import(`./jobs/${name}.ts`)) as { default: Job }
  jobs.set(name, module.default)
}
// A round of every job before the next, so a run that's cut short still covers them all
const queue = Array.from({ length: wanted }, (_, trial) =>
  chosen.map((name) => ({ name, trial }))
)
  .flat()
  .filter(
    ({ name, trial }) =>
      values.fresh ||
      trial >= (entryFor(results, name, ids[name]!.key)?.trials.length ?? 0)
  )
console.log(
  `${queue.length} to run, ${chosen.length * wanted - queue.length} cached. Model: ${values.model}. Claude Code ${claudeCode}.\n`
)

let spent = 0
let running = 0
let stopped: string | undefined
const started = new Set<string>()
async function work() {
  while (queue.length > 0 && !stopped) {
    if (spent + (running + 1) * TRIAL_BUDGET > budget) {
      if (running === 0) {
        stopped = `The $${budget} budget can't cover another trial.`
      }
      return
    }
    const { name, trial } = queue.shift()!
    running++
    try {
      const file = `${name}-${ids[name]!.key}-${trial + 1}.json`
      const result = await runTrial(name, jobs.get(name)!, file)
      spent += result.cost
      const entry = {
        ...ids[name]!,
        model: values.model,
        claudeCode,
        commit,
        date,
        trials: [result],
      }
      results = withTrials(
        results,
        name,
        entry,
        values.fresh && !started.has(name)
      )
      started.add(name)
      writeFileSync(RESULTS, `${JSON.stringify(results, null, 2)}\n`)
      console.log(
        `${result.passed ? "✓" : "✗"} ${name} $${result.cost.toFixed(2)}`
      )
      for (const failure of result.failures) {
        console.log(`    Not true: ${failure}`)
      }
    } catch (error) {
      stopped = `${name} couldn't be graded, and wasn't counted: ${String(error)}`
    } finally {
      running--
    }
  }
}
await Promise.all(Array.from({ length: parallel }, work))

console.log()
for (const name of chosen) {
  console.log(summary(results, name, ids[name]!.key))
}
console.log(`\nThis run cost about $${spent.toFixed(2)}.`)
if (stopped) {
  console.error(`\nStopped early. ${stopped}`)
  process.exitCode = 1
}
