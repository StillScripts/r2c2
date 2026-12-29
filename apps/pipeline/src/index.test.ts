import { exports } from "cloudflare:workers"
import type { PipelineRequest } from "@workspace/html/pipeline"
import { afterAll, beforeAll, describe, expect, it } from "vite-plus/test"
import fixtures from "../../server/tests/fixtures/html-parity.json"
import instructions from "../../server/resources/mcp/instructions.md?raw"

const guides = import.meta.glob<string>(
  "../../server/resources/mcp/skills/*/SKILL.md",
  { query: "?raw", import: "default", eager: true }
)

const post = (body: unknown, secret = "test-secret") =>
  exports.default.fetch(
    new Request("https://pipeline.test/", {
      method: "POST",
      headers: { Authorization: `Bearer ${secret}` },
      body: typeof body === "string" ? body : JSON.stringify(body),
    })
  )

async function ask(request: PipelineRequest) {
  const response = await post(request)
  expect(response.status).toBe(200)
  return response.json()
}

const themes: Record<string, string> = fixtures.themes

/** The fenced ```{lang} blocks in some Markdown. */
const blocks = (markdown: string, lang: string) =>
  markdown
    .split(`\`\`\`${lang}\n`)
    .slice(1)
    .map((block) => block.split("```")[0]!)

const classesIn = (html: string) => [
  ...new Set(
    [...html.matchAll(/class="([^"]*)"/g)].flatMap((match) =>
      match[1]!.split(/\s+/).filter(Boolean)
    )
  ),
]

// A deployed Worker can't generate code during a request, but the test runner can, so the
// tests forbid it too. The Worker warms html-validate up at load for this reason.
const { Function: realFunction } = globalThis
beforeAll(async () => {
  await post({ request: "themeProblem", theme: "" }) // loads the Worker's module
  globalThis.Function = new Proxy(realFunction, {
    apply: () => {
      throw new EvalError("Code generation from strings disallowed")
    },
    construct: () => {
      throw new EvalError("Code generation from strings disallowed")
    },
  })
})
afterAll(() => {
  globalThis.Function = realFunction
})

describe("the pipeline Worker", () => {
  it("refuses a request without the secret", async () => {
    const response = await post({ request: "themeProblem", theme: "" }, "nope")
    expect(response.status).toBe(401)
  })

  it("refuses a body that isn't a pipeline request", async () => {
    for (const body of [
      "not json",
      { request: "deleteEverything" },
      { request: "compileCss", theme: "", classes: [1] },
      { request: "compileCss", theme: "", classes: [], css: 1 },
      { request: "validateStructure" },
    ]) {
      expect((await post(body)).status).toBe(400)
    }
  })

  it("compiles the same CSS Node did for every release in the parity fixtures", async () => {
    // A release the checks refused never compiled, so it has no CSS
    for (const release of fixtures.releases.filter(({ css }) => css)) {
      const css = await ask({
        request: "compileCss",
        theme: themes[release.theme]!,
        classes: release.classes,
      })
      expect(css).toBe(release.css)
    }
  })

  it("compiles a page's own CSS after the theme", async () => {
    const css = await ask({
      request: "compileCss",
      theme: "@theme { --color-brand: #123456; }",
      classes: ["flex"],
      css: `@media (min-width: 40rem) { .hero { color: var(--color-brand); animation: spin 1s } }
@keyframes spin { to { rotate: 1turn } }
.s-1:not(#\\#) { color: red }`,
    })
    expect(css).toContain("--color-brand: #123456")
    expect(css).toMatch(
      /display: flex[^]*@media \(min-width: 40rem\)[^]*@keyframes spin[^]*\.s-1:not\(#\\#\)/
    )
  })

  it("reports the same structure issues Node did", async () => {
    for (const { html, structure } of [
      ...fixtures.checks,
      ...fixtures.releases.map(({ draft, structure }) => ({
        html: draft,
        structure,
      })),
    ]) {
      expect(await ask({ request: "validateStructure", html })).toEqual(
        structure
      )
    }
  })

  it("lists the classes the theme can't compile", async () => {
    expect(
      await ask({
        request: "invalidClasses",
        theme: themes.fixture!,
        classes: ["bg-brand", "btn", "bg-red-500", "nope-xyz"],
      })
    ).toEqual(["bg-red-500", "nope-xyz"])
  })

  it("accepts the r2c2 theme and explains a broken one", async () => {
    expect(await ask({ request: "themeProblem", theme: themes.r2c2! })).toBe(
      null
    )
    expect(
      await ask({ request: "themeProblem", theme: ".a { @apply nope; }" })
    ).toMatch(/^The theme doesn't compile: /)
  })

  it("refuses a theme that imports anything but Tailwind", async () => {
    expect(
      await ask({ request: "themeProblem", theme: '@import "./other.css";' })
    ).toMatch(/a theme can only import Tailwind/)
  })

  it("passes the example in the MCP instructions", async () => {
    const [theme] = blocks(instructions, "css") as [string]
    const [html] = blocks(instructions, "html") as [string]
    const classes = classesIn(html)

    expect(await ask({ request: "themeProblem", theme })).toBe(null)
    expect(await ask({ request: "invalidClasses", theme, classes })).toEqual([])
    expect(await ask({ request: "validateStructure", html })).toEqual([])
  })

  it("passes the samples in the section guides", async () => {
    const [theme] = blocks(instructions, "css") as [string]
    const samples = Object.values(guides).flatMap((guide) =>
      blocks(guide, "html")
    )
    expect(samples).toHaveLength(6)
    for (const sample of samples) {
      const html = sample.includes("<h1") ? sample : `<h1>Title</h1>${sample}`
      const classes = classesIn(sample)
      expect(await ask({ request: "invalidClasses", theme, classes })).toEqual(
        []
      )
      expect(await ask({ request: "validateStructure", html })).toEqual([])
    }
  })
})
