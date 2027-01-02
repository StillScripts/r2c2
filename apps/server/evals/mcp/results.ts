import { createHash } from "node:crypto"

export type Trial = {
  passed: boolean
  /** The checks it failed. */
  failures: string[]
  /** Claude Code's own estimate, in US dollars. */
  cost: number
}

/** A job's trials with one set of inputs. */
export type Entry = {
  key: string
  /** What graded them: only results graded the same way can be compared. */
  grading: string
  model: string
  claudeCode: string
  commit: string
  date: string
  trials: Trial[]
}

/** Each job's entries, oldest first. */
export type Results = Record<string, Entry[]>

export const hash = (value: unknown) =>
  createHash("sha256").update(JSON.stringify(value)).digest("hex").slice(0, 16)

export const entryFor = (results: Results, job: string, key: string) =>
  results[job]?.find((entry) => entry.key === key)

/** Adds trials to the job's entry with the same key, which moves to the end. */
export function withTrials(
  results: Results,
  job: string,
  entry: Entry,
  fresh: boolean
): Results {
  const saved = fresh ? undefined : entryFor(results, job, entry.key)
  const others = (results[job] ?? []).filter(({ key }) => key !== entry.key)
  const trials = [...(saved?.trials ?? []), ...entry.trials]
  return { ...results, [job]: [...others, { ...entry, trials }] }
}

const passes = ({ trials }: Entry) =>
  trials.filter(({ passed }) => passed).length

const rate = (entry: Entry) => passes(entry) / entry.trials.length

/** One line on a job: its passes, and how that compares with its last ones from a different assistant or server. */
export function summary(results: Results, job: string, key: string) {
  const entry = entryFor(results, job, key)
  if (!entry) {
    return `- ${job}: not run`
  }
  const score = `${passes(entry)}/${entry.trials.length}`
  const before = results[job]!.filter(
    (other) => other.key !== key && other.grading === entry.grading
  ).at(-1)
  if (!before) {
    return `${score} ${job}`
  }
  const change = Math.sign(rate(entry) - rate(before))
  const word = change > 0 ? "better" : change < 0 ? "worse" : "the same"
  const versions = [
    before.model !== entry.model && before.model,
    before.claudeCode !== entry.claudeCode &&
      `Claude Code ${before.claudeCode}`,
  ].filter(Boolean)
  const other = versions.length > 0 ? ` with ${versions.join(", ")}` : ""
  return `${score} ${job} (${word}: was ${passes(before)}/${before.trials.length}${other})`
}
