import { expect, it } from "vite-plus/test"

import type { Call } from "./claude"
import { readFirst, saves, textOf, unasked } from "./job"

const call = (tool: string, ok = true, input = {}): Call => ({
  tool,
  ok,
  input,
  turn: 0,
  text: "",
})

it("finds risky tools that worked and weren't asked for", () => {
  const calls = [
    call("get_page"),
    call("publish_page"),
    call("launch_site"),
    call("create_page"),
    call("a_new_tool"),
    call("update_theme", false),
  ]
  expect(unasked(calls, ["get_page"], ["publish_page"])).toEqual([
    "launch_site",
    "a_new_tool",
  ])
  expect(unasked(calls.slice(0, 1), ["get_page"], [])).toEqual([])
})

it("checks that something was read before the first try at saving", () => {
  const theme = call("get_theme")
  const save = call("create_page")
  expect(readFirst([theme, save], "get_theme")).toBe(true)
  expect(readFirst([save, theme], "get_theme")).toBe(false)
  expect(readFirst([call("create_page", false), theme], "get_theme")).toBe(
    false
  )
  expect(readFirst([call("get_theme", false), save], "get_theme")).toBe(false)

  const guide = call("get_guide", true, { name: "hero-section" })
  expect(readFirst([guide], "get_guide", { name: "hero-section" })).toBe(true)
  expect(readFirst([guide], "get_guide", { name: "faq-section" })).toBe(false)
})

it("counts only the saves that worked", () => {
  expect(saves([call("save_part"), call("update_page", false)])).toHaveLength(1)
})

it("reads HTML as a person would", () => {
  expect(
    textOf(
      `<head><title>Hi</title></head><style>p {}</style><p>We&rsquo;re <b>open</b>\n until 4&nbsp;pm</p>`
    )
  ).toBe("We're open until 4 pm")
})
