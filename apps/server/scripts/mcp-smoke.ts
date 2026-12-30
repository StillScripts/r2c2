import { deepEqual, equal, match, ok } from "node:assert/strict"
import { execFileSync, spawn } from "node:child_process"
import { randomBytes } from "node:crypto"
import { once } from "node:events"
import { closeSync, mkdtempSync, openSync, readFileSync, rmSync } from "node:fs"
import { createServer } from "node:http"
import type { AddressInfo, Server } from "node:net"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { json } from "node:stream/consumers"
import { setTimeout as sleep } from "node:timers/promises"

import {
  Client,
  StreamableHTTPClientTransport,
  discoverOAuthServerInfo,
  extractWWWAuthenticateParams,
  startAuthorization,
} from "@modelcontextprotocol/client"
import { SkillsClient } from "@modelcontextprotocol/client/ext/skills"
import { parseRequest, respond } from "@workspace/html/pipeline"

// Runs the MCP access rules over HTTP as the three accounts `mcp:test-accounts` makes.
// tests/mcp.rs covers the rules in process, with a fake pipeline. This adds what it can't: the
// built server and its commands on a fresh database file, the official client, and the real
// Tailwind and structure checks. It connects through OAuth too (ADR-046), and races a code and a
// refresh token, which the tests can't: each of those has one database connection.

const SITE = "mcp-test"
const OWNER = "mcp-owner@example.com"
const EDITOR = "mcp-editor@example.com"
const ABOUT = { site: SITE, path: "/about" }
const OWNERS_ONLY = /^Only the site's owners can /
const LAST_OWNER = "A site needs an owner. Make someone else an owner first."

const THEME = `@theme {
  --color-*: initial;
  --color-brand: #2f3bff;
}
@utility btn { color: var(--color-brand); }`

const page = (heading: string) => `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>About Test Bakery</title>
<meta name="description" content="About Test Bakery.">
</head>
<body>
<main><h1>${heading}</h1><a class="btn" href="/">Home</a></main>
</body>
</html>`

type Arguments = Record<string, unknown>
type Account = Awaited<ReturnType<typeof connect>>

async function accessRules(owner: Account, editor: Account, stranger: Account) {
  await step("the guides load as skills and through the tools", async () => {
    const { skills } = await owner.skills.list()
    const { guides } = await owner.answer<{ guides: unknown[] }>("list_guides")
    deepEqual(
      skills.map((skill) => skill.frontmatter),
      guides
    )
    for (const skill of skills) {
      const { body, verified } = await owner.skills.read(skill)
      ok(verified && body)
      const name = skill.frontmatter.name
      equal((await owner.text("get_guide", { name })).trim(), body.trim())
    }
  })

  await step("the owner sets a theme and publishes a page", async () => {
    deepEqual(await owner.answer("list_sites"), {
      sites: [{ name: "MCP Test", slug: SITE, role: "owner" }],
    })
    await owner.answer("update_theme", { site: SITE, css: THEME })
    const saved = await owner.answer<{ warnings: string[] }>("create_page", {
      ...ABOUT,
      html: page("About us"),
    })
    deepEqual(saved.warnings, [])
    await owner.answer("publish_page", ABOUT)
  })

  await step("a page that breaks the rules is refused", async () => {
    const html = page("Menu")
      .replace("<h1>", '<h1 onclick="go()">')
      .replace("</main>", "<h1>Again</h1></main><script>alert(1)</script>")
    const refusal = await owner.refusal("create_page", {
      site: SITE,
      path: "/menu",
      html,
    })
    match(refusal, /no-inline-handlers/)
    match(refusal, /allowed-tags/)
    match(refusal, /heading-level/)
  })

  await step("the owner renames the site", async () => {
    deepEqual(
      await owner.answer("rename_site", { site: SITE, name: "Test Bakery" }),
      { name: "Test Bakery", slug: SITE, role: "owner" }
    )
    equal(
      await owner.refusal("rename_site", { site: SITE, name: "" }),
      "A site needs a name of 1 to 255 characters."
    )
  })

  await step("the only owner can't leave or step down", async () => {
    await onlyOwnerIsKept(owner, OWNER)
    equal(
      await owner.refusal("add_member", {
        site: SITE,
        email: "nobody@example.com",
      }),
      "There's no account for that email. Ask them to sign up first, then add them."
    )
    equal(
      await owner.refusal("add_member", { site: SITE, email: EDITOR }),
      "They're already a member of the site."
    )
  })

  await step("the editor works on pages", async () => {
    deepEqual(await editor.answer("list_sites"), {
      sites: [{ name: "Test Bakery", slug: SITE, role: "editor" }],
    })
    const { releases } = await editor.answer<{
      releases: { version: string }[]
    }>("get_page_history", ABOUT)
    await editor.answer("update_page", { ...ABOUT, html: page("Our bakers") })
    await editor.answer("publish_page", ABOUT)
    const { version } = await editor.answer<{ version: string }>(
      "rollback_page",
      ABOUT
    )
    equal(version, releases[0].version)
  })

  await step("the editor shares a header between pages", async () => {
    const part = { site: SITE, name: "header" }
    const header = (link: string) =>
      `<header>\n<a class="btn" href="/about">${link}</a>\n</header>`
    const withHeader = (heading: string) =>
      page(heading).replace(
        "<body>",
        '<body>\n<site-part name="header"></site-part>'
      )
    match(
      await editor.refusal("update_page", { ...ABOUT, html: withHeader("Us") }),
      /no part named "header"/
    )
    await editor.answer("save_part", { ...part, html: header("About") })
    for (const path of ["/about", "/visit"]) {
      const target = { site: SITE, path }
      const tool = path === "/about" ? "update_page" : "create_page"
      await editor.answer(tool, { ...target, html: withHeader("Us") })
      await editor.answer("publish_page", target)
    }

    await editor.answer("save_part", {
      ...part,
      html: header("Our <h1>bakery</h1>"),
    })
    match(
      await editor.refusal("publish_part", part),
      /Nothing changed[^]*\/about:\nLine[^]*heading-level[^]*\/visit:/
    )
    await editor.answer("save_part", { ...part, html: header("Our bakery") })
    const { live_on, warnings } = await editor.answer<{
      live_on: string[]
      warnings: string[]
    }>("publish_part", part)
    deepEqual(live_on, ["/about", "/visit"])
    deepEqual(warnings, [])
    await editor.answer("rollback_part", part)
    match(await editor.refusal("delete_part", part), /still used on \/about/)
  })

  await step("the editor can't change settings", async () => {
    const settings: [string, Arguments][] = [
      ["update_theme", { css: "" }],
      ["launch_site", { launched: true }],
      ["rename_site", { name: "Editor's Bakery" }],
      ["add_member", { email: "nobody@example.com" }],
      ["change_member_role", { email: OWNER, role: "editor" }],
      ["remove_member", { email: OWNER }],
    ]
    for (const [tool, args] of settings) {
      match(await editor.refusal(tool, { site: SITE, ...args }), OWNERS_ONLY)
    }
  })

  await step("the stranger can't tell the site exists", async () => {
    deepEqual(await stranger.answer("list_sites"), { sites: [] })
    for (const site of [SITE, "no-such-site"]) {
      equal(
        await stranger.refusal("list_pages", { site }),
        `You have no site "${site}". list_sites gives the ones you can work on.`
      )
    }
  })

  await step("ownership changes hands", async () => {
    await owner.answer("change_member_role", {
      site: SITE,
      email: EDITOR,
      role: "owner",
    })
    await owner.answer("change_member_role", {
      site: SITE,
      email: OWNER,
      role: "editor",
    })
    match(
      await owner.refusal("remove_member", { site: SITE, email: EDITOR }),
      OWNERS_ONLY
    )
    await onlyOwnerIsKept(editor, EDITOR)
    await editor.answer("remove_member", { site: SITE, email: OWNER })
    deepEqual(await owner.answer("list_sites"), { sites: [] })
  })
}

const CLAUDE = {
  client_id: "https://claude.ai/oauth/mcp-oauth-client-metadata",
  redirect_uri: "https://claude.ai/api/mcp/auth_callback",
}

/** What a browser adds when a page of ours submits a form, which stands in for a CSRF token. */
const SAME_ORIGIN = { "sec-fetch-site": "same-origin" }

type Tokens = { access_token: string; refresh_token: string }

async function connectsWithOAuth(origin: string) {
  const mcpUrl = `${origin}/api/mcp`
  const { resourceMetadataUrl } = extractWWWAuthenticateParams(
    await fetch(mcpUrl, { method: "POST" })
  )
  const discovered = await discoverOAuthServerInfo(mcpUrl, {
    resourceMetadataUrl,
  })
  // The client falls back to guesses when a document is missing, so check that it wasn't
  ok(resourceMetadataUrl)
  equal(discovered.resourceMetadata?.resource, mcpUrl)
  const metadata = discovered.authorizationServerMetadata
  ok(metadata)
  const tokenEndpoint = metadata.token_endpoint
  const cookie = await signIn(origin)

  const authorize = async () => {
    const { authorizationUrl, codeVerifier } = await startAuthorization(
      discovered.authorizationServerUrl,
      {
        metadata,
        clientInformation: { client_id: CLAUDE.client_id },
        redirectUrl: CLAUDE.redirect_uri,
        resource: mcpUrl,
        state: "smoke",
      }
    )
    const response = await submit(
      authorizationUrl.href,
      { allow: "true" },
      { cookie, ...SAME_ORIGIN }
    )
    const back = new URL(response.headers.get("location") ?? "")
    equal(back.searchParams.get("state"), "smoke")
    equal(back.searchParams.get("iss"), origin)
    return {
      ...CLAUDE,
      grant_type: "authorization_code",
      code: back.searchParams.get("code") ?? "",
      code_verifier: codeVerifier,
      resource: mcpUrl,
    }
  }
  const tokens = async (response: Response) => {
    equal(response.status, 200)
    return (await response.json()) as Tokens
  }

  const connected = await tokens(await submit(tokenEndpoint, await authorize()))
  const account = await connect(new URL(mcpUrl), connected.access_token)
  await account.answer("list_sites")
  await account.close()

  for (let round = 0; round < 5; round++) {
    await race(mcpUrl, tokenEndpoint, await authorize(), 1)

    const { refresh_token } = await tokens(
      await submit(tokenEndpoint, await authorize())
    )
    const refresh = { ...CLAUDE, grant_type: "refresh_token", refresh_token }
    await race(mcpUrl, tokenEndpoint, refresh, 2)
  }
}

async function signIn(origin: string) {
  const response = await submit(
    `${origin}/sign-in`,
    { email: OWNER, password: "password" },
    SAME_ORIGIN
  )
  equal(response.headers.get("location"), `${origin}/home`)
  return response.headers
    .getSetCookie()
    .map((cookie) => cookie.split(";")[0])
    .join("; ")
}

/** Sends the same request eight times at once: `wins` work, then all their tokens stop working. */
async function race(
  mcpUrl: string,
  tokenEndpoint: string,
  body: Record<string, string>,
  wins: number
) {
  const responses = await Promise.all(
    Array.from({ length: 8 }, () => submit(tokenEndpoint, body))
  )
  const statuses = responses.map(({ status }) => status)
  equal(
    statuses.filter((status) => status === 200).length,
    wins,
    statuses.join()
  )
  equal(statuses.filter((status) => status === 400).length, 8 - wins)
  for (const response of responses.filter(({ ok }) => ok)) {
    const { access_token } = (await response.json()) as Tokens
    const headers = { authorization: `Bearer ${access_token}` }
    equal((await fetch(mcpUrl, { method: "POST", headers })).status, 401)
  }
}

const submit = (
  url: string,
  body: Record<string, string>,
  headers: Record<string, string> = {}
) =>
  fetch(url, {
    method: "POST",
    body: new URLSearchParams(body),
    headers,
    redirect: "manual",
  })

async function onlyOwnerIsKept(account: Account, email: string) {
  const member = { site: SITE, email }
  equal(await account.refusal("remove_member", member), LAST_OWNER)
  equal(
    await account.refusal("change_member_role", { ...member, role: "editor" }),
    LAST_OWNER
  )
}

async function step(name: string, check: () => Promise<void>) {
  try {
    await check()
  } catch (error) {
    throw new Error(`Failed: ${name}`, { cause: error })
  }
  console.log(`✓ ${name}`)
}

async function connect(url: URL, token: string) {
  const client = new Client(
    { name: "mcp-smoke", version: "0.0.0" },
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

const app = join(import.meta.dirname, "..")
const binary = join(app, "target/debug/server")
execFileSync("cargo", ["build", "--locked"], { cwd: app, stdio: "inherit" })

const dir = mkdtempSync(join(tmpdir(), "mcp-smoke-"))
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
const command = (...args: string[]) =>
  execFileSync(binary, args, { ...options, encoding: "utf8", stdio: "pipe" })

const accounts: Account[] = []
let stop = async () => {}
try {
  command("migrate", "--force")
  const tokens = [
    ...command("mcp:test-accounts").matchAll(/Bearer (\w+)/g),
  ].map(([, token]) => token)
  equal(tokens.length, 3, "mcp:test-accounts prints three tokens")

  const log = openSync(logPath, "w")
  const server = spawn(binary, { ...options, stdio: ["ignore", log, log] })
  closeSync(log)
  const exited = once(server, "exit")
  stop = async () => {
    server.kill()
    await exited
  }
  await step("the server starts", async () => {
    const deadline = Date.now() + 30_000
    while (!(await fetch(`${origin}/up`).catch(() => null))?.ok) {
      equal(server.exitCode, null, "the server exited")
      ok(Date.now() < deadline, "/up didn't answer in 30 seconds")
      await sleep(100)
    }
  })

  const url = new URL("/api/mcp", origin)
  await step("the endpoint needs a token", async () => {
    equal((await fetch(url, { method: "POST" })).status, 401)
  })
  for (const token of tokens) {
    accounts.push(await connect(url, token))
  }
  await step(
    "an assistant connects with OAuth, and each code and token works once",
    () => connectsWithOAuth(origin)
  )
  const [owner, editor, stranger] = accounts
  await accessRules(owner, editor, stranger)
} catch (error) {
  console.error(error)
  try {
    console.error(`\nServer log:\n${readFileSync(logPath, "utf8")}`)
  } catch {
    console.error("\nThe server never started.")
  }
  process.exitCode = 1
} finally {
  await Promise.allSettled(accounts.map((account) => account.close()))
  await stop()
  pipeline.server.close()
  rmSync(dir, { recursive: true })
}
