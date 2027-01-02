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
  type LocalServer,
  buildServer,
  connect,
  startServer,
} from "../../scripts/local-server"
import { converse } from "./claude"
import { grade } from "./grade"
import { type Job, TRIAL_BUDGET, failed } from "./job"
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

async function withServer<T>(
  use: (owner: Account, server: LocalServer) => Promise<T>
) {
  const server = await startServer()
  let owner: Account | undefined
  try {
    owner = await connect(server.url, server.tokens.owner)
    return await use(owner, server)
  } finally {
    await owner?.close()
    await server.stop()
  }
}

/** Everything the server gives Claude to work from. */
const surface = () =>
  withServer(async (owner) => {
    const { tools } = await owner.client.request({ method: "tools/list" })
    const { guides } = await owner.answer<{ guides: { name: string }[] }>(
      "list_guides"
    )
    const texts = await Promise.all(
      guides.map(({ name }) => owner.text("get_guide", { name }))
    )
    return {
      instructions: owner.client.getInstructions(),
      tools,
      guides,
      texts,
    }
  })

buildServer()
mkdirSync(TRANSCRIPTS, { recursive: true })
const claudeCode = output("claude", "--version").split(" ")[0]!
const commit = output("git", "rev-parse", "--short", "HEAD")
const date = new Date().toISOString().slice(0, 10)
const given = await surface()
const readOnly = given.tools
  .filter(({ annotations }) => annotations?.readOnlyHint)
  .map(({ name }) => name)
const ungraded = ["run.ts", "results.ts"]
const harness = readdirSync(here)
  .filter((file) => /(?<!\.test)\.ts$/.test(file) && !ungraded.includes(file))
  .toSorted()
  .map(source)
const jobs = await Promise.all(
  chosen.map(async (name) => {
    const { default: job } = (await import(`./jobs/${name}.ts`)) as {
      default: Job
    }
    const grading = hash([source(`jobs/${name}.ts`), harness])
    const key = hash([grading, given, values.model, claudeCode])
    return { name, job, grading, key }
  })
)
type Chosen = (typeof jobs)[number]

const runTrial = ({ name, job, key }: Chosen, trial: number): Promise<Trial> =>
  withServer(async (owner, server) => {
    await job.seed(owner)
    const { events, ...conversation } = await converse({
      model: values.model,
      messages: job.messages,
      budget: TRIAL_BUDGET,
      mcp: { url: server.url, token: server.tokens[job.as] },
    })
    const graded = await grade(job, conversation, owner, readOnly)
    writeFileSync(
      join(TRANSCRIPTS, `${name}-${key}-${trial + 1}.json`),
      JSON.stringify({ name, ...graded, ...conversation, events }, null, 2)
    )
    const failures = failed(graded.checks)
    const judging = graded.verdicts.reduce((sum, { cost }) => sum + cost, 0)
    return {
      passed: failures.length === 0,
      failures,
      cost: conversation.cost + judging,
    }
  })

let results: Results = existsSync(RESULTS)
  ? (JSON.parse(readFileSync(RESULTS, "utf8")) as Results)
  : {}

// A round of every job before the next, so a run that's cut short still covers them all
const queue = Array.from({ length: wanted }, (_, trial) =>
  jobs.map((job) => ({ job, trial }))
)
  .flat()
  .filter(
    ({ job: { name, key }, trial }) =>
      values.fresh ||
      trial >= (entryFor(results, name, key)?.trials.length ?? 0)
  )
console.log(
  `${queue.length} to run, ${chosen.length * wanted - queue.length} cached. Model: ${values.model}. Claude Code ${claudeCode}.\n`
)

let spent = 0
let running = 0
let stopped: string | undefined
const replaced = new Set(values.fresh ? chosen : [])
async function work() {
  while (queue.length > 0 && !stopped) {
    if (spent + (running + 1) * TRIAL_BUDGET > budget) {
      if (running === 0) {
        stopped = `The $${budget} budget can't cover another trial.`
      }
      return
    }
    const { job, trial } = queue.shift()!
    const { name, key, grading } = job
    running++
    try {
      const result = await runTrial(job, trial)
      spent += result.cost
      const entry = {
        key,
        grading,
        model: values.model,
        claudeCode,
        commit,
        date,
        trials: [result],
      }
      results = withTrials(results, name, entry, replaced.delete(name))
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
for (const { name, key } of jobs) {
  console.log(summary(results, name, key))
}
console.log(`\nThis run cost about $${spent.toFixed(2)}.`)
if (stopped) {
  console.error(`\nStopped early. ${stopped}`)
  process.exitCode = 1
}
