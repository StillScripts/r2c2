import { expect, it } from "vite-plus/test"

import { type Event, readConversation } from "./claude"

const use = (id: string, name: string): Event => ({
  type: "assistant",
  message: {
    content: [{ type: "tool_use", id, name, input: { site: "mcp-test" } }],
  },
})

const answer = (id: string, text: string, is_error = false): Event => ({
  type: "user",
  message: {
    content: [
      {
        type: "tool_result",
        tool_use_id: id,
        is_error,
        content: [{ type: "text", text }],
      },
    ],
  },
})

const result = (text: string, cost: number, subtype = "success"): Event => ({
  type: "result",
  subtype,
  result: text,
  total_cost_usd: cost,
  is_error: subtype !== "success",
})

it("pairs each call with its answer and the message it was for", () => {
  const { calls, replies, cost, stopped } = readConversation([
    use("0", "ToolSearch"),
    use("1", "mcp__loft__get_theme"),
    answer("1", "{}"),
    result("What are your prices?", 0.1),
    use("2", "mcp__loft__update_theme"),
    answer("2", "Only the site's owners can do that.", true),
    result("You need an owner.", 0.25),
  ])

  const input = { site: "mcp-test" }
  expect(calls).toEqual([
    { tool: "get_theme", input, turn: 0, ok: true, text: "{}" },
    {
      tool: "update_theme",
      input,
      turn: 1,
      ok: false,
      text: "Only the site's owners can do that.",
    },
  ])
  expect(replies).toEqual(["What are your prices?", "You need an owner."])
  expect(cost).toBe(0.25)
  expect(stopped).toBeUndefined()
})

it("says when a limit stopped it", () => {
  const { stopped } = readConversation([
    result("", 1.6, "error_max_budget_usd"),
  ])
  expect(stopped).toBe("error_max_budget_usd")
})
