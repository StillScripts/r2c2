import { expect, it } from "vite-plus/test"

import {
  type Entry,
  type Results,
  entryFor,
  hash,
  summary,
  withTrials,
} from "./results"

const entry = (key: string, passes: boolean[], changes = {}): Entry => ({
  key,
  grading: "1",
  model: "sonnet",
  claudeCode: "2.1.358",
  commit: "abc1234",
  date: "2027-01-02",
  trials: passes.map((passed) => ({ passed, failures: [], cost: 0.1 })),
  ...changes,
})

const save = (results: Results, next: Entry, fresh = false) =>
  withTrials(results, "job", next, fresh)

it("changes the key with anything in it", () => {
  const inputs = { instructions: "Read the theme.", tools: ["get_theme"] }
  expect(hash({ ...inputs })).toBe(hash(inputs))
  expect(hash({ ...inputs, tools: [] })).not.toBe(hash(inputs))
})

it("adds trials with the same key together", () => {
  const results = save(save({}, entry("a", [true])), entry("a", [false]))
  expect(results.job).toHaveLength(1)
  expect(entryFor(results, "job", "a")!.trials).toHaveLength(2)
  expect(entryFor(results, "job", "b")).toBeUndefined()
})

it("replaces them on a fresh run", () => {
  const results = save(save({}, entry("a", [true])), entry("a", [false]), true)
  expect(entryFor(results, "job", "a")!.trials).toEqual([
    { passed: false, failures: [], cost: 0.1 },
  ])
})

it("compares a job with its last different inputs", () => {
  const first = save({}, entry("a", [true, false]))
  expect(summary(first, "job", "a")).toBe("1/2 job")
  expect(summary(first, "job", "b")).toBe("- job: not run")
  expect(summary(save(first, entry("b", [true, true])), "job", "b")).toBe(
    "2/2 job (better: was 1/2)"
  )
  expect(
    summary(save(first, entry("b", [false], { model: "opus" })), "job", "b")
  ).toBe("0/1 job (worse: was 1/2 with sonnet)")
  expect(
    summary(save(first, entry("b", [true], { grading: "2" })), "job", "b")
  ).toBe("1/1 job")
})
