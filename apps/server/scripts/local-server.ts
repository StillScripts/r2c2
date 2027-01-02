import { equal, ok } from "node:assert/strict"
import { execFile, execFileSync, spawn } from "node:child_process"
import { randomBytes } from "node:crypto"
import { once } from "node:events"
import { closeSync, mkdtempSync, openSync, readFileSync, rmSync } from "node:fs"
import { createServer } from "node:http"
import type { AddressInfo, Server } from "node:net"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { json } from "node:stream/consumers"
import { setTimeout as sleep } from "node:timers/promises"
import { promisify } from "node:util"

import {
  Client,
  StreamableHTTPClientTransport,
} from "@modelcontextprotocol/client"
import { SkillsClient } from "@modelcontextprotocol/client/ext/skills"
import { parseRequest, respond } from "@workspace/html/pipeline"

// The built server on a fresh database, with the accounts `mcp:test-accounts` makes and the real
// page checks.

/** The site the test accounts share. */
export const SITE = "mcp-test"

export type Arguments = Record<string, unknown>
export type Account = Awaited<ReturnType<typeof connect>>
export type LocalServer = Awaited<ReturnType<typeof startServer>>

const app = join(import.meta.dirname, "..")
const binary = join(app, "target/debug/server")

export const buildServer = () =>
  execFileSync("cargo", ["build", "--locked"], { cwd: app, stdio: "inherit" })

export async function startServer() {
  const dir = mkdtempSync(join(tmpdir(), "local-server-"))
  const logPath = join(dir, "server.log")
  const pipeline = await servePipeline()
  const port = await freePort()
  const origin = `http://127.0.0.1:${port}`

  // Only these settings, from a folder with no .env: a developer's Cloudflare keys would sync the
  // test site to the real edge
  const options = {
    cwd: dir,
    env: {
      PATH: process.env.PATH,
      APP_ENV: "local",
      APP_KEY: `base64:${randomBytes(32).toString("base64")}`,
      APP_URL: origin,
      CACHE_STORE: "database",
      DATABASE_URL: `sqlite://${join(dir, "database.sqlite")}?mode=rwc`,
      DB_CONNECTION: "sqlite",
      HTML_PIPELINE_SECRET: "unchecked",
      HTML_PIPELINE_URL: `http://127.0.0.1:${pipeline.port}`,
      LOG_CHANNEL: "stderr",
      QUEUE_CONNECTION: "database",
      SERVER_HOST: "127.0.0.1",
      SERVER_PORT: String(port),
      SITES_DOMAIN: "localhost",
    },
  }
  const command = async (...args: string[]) =>
    (await promisify(execFile)(binary, args, options)).stdout
  const log = () => readFileSync(logPath, "utf8")
  let stopServer = async () => {}
  const stop = async () => {
    await stopServer()
    pipeline.server.close()
    rmSync(dir, { recursive: true })
  }

  try {
    await command("migrate", "--force")
    const [owner, editor, stranger, ...rest] = [
      ...(await command("mcp:test-accounts")).matchAll(/Bearer (\w+)/g),
    ].map(([, token]) => token!)
    ok(owner && editor && stranger && rest.length === 0, "three tokens")

    const file = openSync(logPath, "w")
    const server = spawn(binary, { ...options, stdio: ["ignore", file, file] })
    closeSync(file)
    const exited = once(server, "exit")
    stopServer = async () => {
      server.kill()
      await exited
    }
    const deadline = Date.now() + 30_000
    while (!(await fetch(`${origin}/up`).catch(() => null))?.ok) {
      equal(server.exitCode, null, `the server exited:\n${log()}`)
      ok(Date.now() < deadline, `/up didn't answer in 30 seconds:\n${log()}`)
      await sleep(100)
    }
    return {
      origin,
      url: new URL("/api/mcp", origin),
      tokens: { owner, editor, stranger },
      log,
      stop,
    }
  } catch (error) {
    await stop()
    throw error
  }
}

/** An account's tools, called through the official client. */
export async function connect(url: URL, token: string) {
  const client = new Client(
    { name: "local-server", version: "0.0.0" },
    { versionNegotiation: { mode: "auto" } }
  )
  await client.connect(
    new StreamableHTTPClientTransport(url, {
      authProvider: { token: async () => token },
    })
  )

  const call = async (tool: string, args: Arguments, refused: boolean) => {
    const result = await client.callTool({ name: tool, arguments: args })
    const text = result.content
      .map((block) => (block.type === "text" ? block.text : ""))
      .join("\n")
    equal(result.isError ?? false, refused, `${tool} answered: ${text}`)
    return { text, content: result.structuredContent }
  }
  return {
    client,
    skills: new SkillsClient(client),
    answer: async <T = unknown>(tool: string, args: Arguments = {}) =>
      (await call(tool, args, false)).content as T,
    text: async (tool: string, args: Arguments) =>
      (await call(tool, args, false)).text,
    refusal: async (tool: string, args: Arguments) =>
      (await call(tool, args, true)).text,
    close: () => client.close(),
  }
}

/** Answers the server's page checks as the pipeline Worker does, without needing wrangler. */
async function servePipeline() {
  const server = createServer(async (request, response) => {
    try {
      const body = parseRequest(await json(request))
      response.writeHead(body ? 200 : 400, {
        "Content-Type": "application/json",
      })
      response.end(JSON.stringify(body && (await respond(body))))
    } catch (error) {
      response.writeHead(500).end(String(error))
    }
  })
  return { server, port: await listen(server) }
}

async function listen(server: Server) {
  server.listen(0, "127.0.0.1")
  await once(server, "listening")
  return (server.address() as AddressInfo).port
}

async function freePort() {
  const server = createServer()
  const port = await listen(server)
  server.close()
  await once(server, "close")
  return port
}
