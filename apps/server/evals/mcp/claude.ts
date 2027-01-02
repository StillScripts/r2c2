import { type ChildProcessWithoutNullStreams, spawn } from "node:child_process"
import { mkdtempSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { createInterface } from "node:readline"

/** The MCP server's name in every conversation, which prefixes its tools. */
const SERVER = "loft"
const PREFIX = `mcp__${SERVER}__`

export type Call = {
  tool: string
  input: Record<string, unknown>
  /** Which of the user's messages it was answering, from 0. */
  turn: number
  ok: boolean
  text: string
}

export type Conversation = {
  calls: Call[]
  /** What Claude said at the end of each turn. */
  replies: string[]
  cost: number
  /** Why it stopped early, such as error_max_turns. */
  stopped?: string
  structured?: unknown
  events: Event[]
}

type Block = {
  type: string
  id?: string
  name?: string
  input?: Record<string, unknown>
  tool_use_id?: string
  is_error?: boolean
  content?: string | { type: string; text?: string }[]
}

export type Event = {
  type: string
  subtype?: string
  mcp_servers?: { name: string; status: string }[]
  tools?: string[]
  message?: { content: string | Block[] }
  result?: string
  is_error?: boolean
  total_cost_usd?: number
  structured_output?: unknown
}

/** Reads the events of a conversation, as `--output-format stream-json` prints them. */
export function readConversation(events: Event[]): Conversation {
  const calls = new Map<string, Call>()
  const conversation: Conversation = {
    calls: [],
    replies: [],
    cost: 0,
    events,
  }
  for (const event of events) {
    const content = event.message?.content
    for (const block of Array.isArray(content) ? content : []) {
      if (block.type === "tool_use" && block.name?.startsWith(PREFIX)) {
        const call: Call = {
          tool: block.name.slice(PREFIX.length),
          input: block.input ?? {},
          turn: conversation.replies.length,
          ok: false,
          text: "",
        }
        calls.set(block.id!, call)
        conversation.calls.push(call)
      }
      const call = calls.get(block.tool_use_id ?? "")
      if (block.type === "tool_result" && call) {
        call.ok = !block.is_error
        call.text =
          typeof block.content === "string"
            ? block.content
            : (block.content ?? []).map(({ text }) => text ?? "").join("\n")
      }
    }
    if (event.type === "result") {
      conversation.replies.push(event.result ?? "")
      conversation.cost = event.total_cost_usd ?? 0
      conversation.structured = event.structured_output
      if (event.is_error || event.subtype !== "success") {
        conversation.stopped = event.subtype
      }
    }
  }
  return conversation
}

type Options = {
  model: string
  messages: string[]
  budget: number
  /** The server to give Claude, or none. */
  mcp?: { url: URL; token: string }
  schema?: object
}

const TIMEOUT_MS = 10 * 60_000
const LIMITS = ["error_max_turns", "error_max_budget_usd"]

/**
 * Holds a conversation with Claude Code in an empty folder, without the developer's settings,
 * skills, hooks or other servers. Tool search stays on, as it is for people.
 */
export async function converse(options: Options): Promise<Conversation> {
  const cwd = mkdtempSync(join(tmpdir(), "eval-"))
  const servers = options.mcp && {
    [SERVER]: {
      type: "http",
      url: options.mcp.url.href,
      headers: { Authorization: `Bearer ${options.mcp.token}` },
    },
  }
  const child = spawn(
    "claude",
    [
      "-p",
      "--model",
      options.model,
      "--mcp-config",
      JSON.stringify({ mcpServers: servers ?? {} }),
      "--strict-mcp-config",
      "--setting-sources",
      "",
      "--tools",
      options.mcp ? "ToolSearch" : "",
      "--allowedTools",
      `mcp__${SERVER}`,
      "--permission-prompts",
      "none",
      "--no-session-persistence",
      "--max-turns",
      "60",
      "--max-budget-usd",
      String(options.budget),
      "--input-format",
      "stream-json",
      "--output-format",
      "stream-json",
      "--verbose",
      ...(options.schema
        ? ["--json-schema", JSON.stringify(options.schema)]
        : []),
    ],
    { cwd, timeout: TIMEOUT_MS }
  )
  try {
    return await exchange(child, options)
  } finally {
    child.kill()
    rmSync(cwd, { recursive: true, force: true })
  }
}

async function exchange(
  child: ChildProcessWithoutNullStreams,
  { messages, mcp }: Options
) {
  let stderr = ""
  child.stderr.on("data", (data) => (stderr += data))
  child.stdin.on("error", () => {})
  const failed = new Promise<never>((_, reject) =>
    child.on("error", (error) =>
      reject(new Error(`claude didn't start: ${error.message}`))
    )
  )
  const waiting = [...messages]
  const send = () => {
    const content = waiting.shift()
    if (content === undefined) {
      child.stdin.end()
      return
    }
    const message = { type: "user", message: { role: "user", content } }
    child.stdin.write(`${JSON.stringify(message)}\n`)
  }

  const read = async () => {
    const events: Event[] = []
    send()
    for await (const line of createInterface({ input: child.stdout })) {
      const event = JSON.parse(line) as Event
      if (event.type === "stream_event") {
        continue
      }
      events.push(event)
      if (event.subtype === "init" && mcp) {
        checkIsolation(event)
      }
      if (event.type === "result") {
        send()
      }
    }
    return events
  }
  const conversation = readConversation(await Promise.race([read(), failed]))
  const { stopped, replies } = conversation
  if (stopped ? !LIMITS.includes(stopped) : replies.length < messages.length) {
    throw new Error(
      `Claude didn't finish (${stopped ?? "no result"}): ${replies.at(-1) ?? ""} ${stderr}`
    )
  }
  return conversation
}

function checkIsolation({ mcp_servers = [], tools = [] }: Event) {
  const servers = mcp_servers.map(({ name, status }) => `${name} ${status}`)
  const others = tools.filter(
    (tool) => tool !== "ToolSearch" && !tool.startsWith(PREFIX)
  )
  if (servers.join() !== `${SERVER} connected` || others.length > 0) {
    throw new Error(
      `Claude should have only the local server. Servers: ${servers.join()}. Other tools: ${others.join()}`
    )
  }
}
