// Records what this package does on a set of pages, for the Rust port in apps/server to
// replay (tests/html_parity.rs). Update the file with `vp test -u` after changing the pipeline.
import { readFile } from "node:fs/promises"
import { HONEYPOT_FIELD } from "@workspace/core"
import { expect, it } from "vite-plus/test"
import { checkPage } from "./check"
import { CLEAN_BODY, page, THEME } from "./fixtures"
import { assignElementIds } from "./ids"
import { buildRelease, type ReleaseOptions } from "./release"
import { parse, serialise } from "./parse"
import { sanitise } from "./sanitise"
import { loadTheme, type Theme } from "./theme"
import { validateStructure } from "./validator"

const r2c2 = {
  theme: await readFile(
    new URL("../../../sites/r2c2/theme.css", import.meta.url),
    "utf8"
  ),
  page: await readFile(
    new URL("../../../sites/r2c2/index.html", import.meta.url),
    "utf8"
  ),
}
const THEMES: Record<string, string> = {
  fixture: THEME,
  plain: "",
  r2c2: r2c2.theme,
}

const counter = (ids?: string[]) => {
  let n = 0
  return ids ? () => ids[n++]! : () => `id${n++}`
}

/** A theme that remembers what Node was asked, so Rust can be given the same answers. */
async function recording(themeCss: string) {
  const theme = await loadTheme(themeCss)
  const calls = { invalid: [] as string[], classes: [] as string[], css: "" }
  const spy: Theme = {
    ...theme,
    invalidClasses: (classes) => {
      const invalid = theme.invalidClasses(classes)
      calls.invalid.push(...invalid)
      return invalid
    },
    build: async (classes) => {
      calls.classes = classes
      calls.css = await theme.build(classes)
      return calls.css
    },
  }
  return { theme: spy, calls }
}

const SANITISE = [
  page(CLEAN_BODY),
  '<details name="faq" open><summary>Q</summary>A</details>',
  r2c2.page,
  "<script>alert(1)</script>",
  '<p onclick="alert(1)">x</p>',
  '<a href="javascript:alert(1)">x</a>',
  '<a href="JaVaScRiPt:alert(1)">x</a>',
  '<a href="&#106;avascript:alert(1)">x</a>',
  '<a href="java\tscript:alert(1)">x</a>',
  "<svg><script>alert(1)</script></svg>",
  '<math><mtext><table><mglyph><style><img src=x onerror="alert(1)">',
  '<noscript><p title="</noscript><img src=x onerror=alert(1)>">',
  '<iframe src="https://evil.example"></iframe>',
  '<site-form name="c"><form action="https://evil.example"></form></site-form>',
  '<img src="https://cdn.example/a.png" alt="A">',
].map((html) => (html.includes("<html") ? html : page(html)))

const IDS: { html: string; ids?: string[] }[] = [
  {
    html: "<html><head><title>T</title></head><body><p>Hi <a>x</a></p></body></html>",
  },
  {
    html: '<p data-r2c2-id="b">Second</p><p data-r2c2-id="a">First, edited</p><p>New</p>',
  },
  { html: '<p data-r2c2-id="a">One</p><p data-r2c2-id="a">Copy</p>' },
  { html: '<p data-r2c2-id="a"></p><p></p>', ids: ["a", "a", "b"] },
  { html: "<div><p>Café &amp; co</p></div>" },
  { html: page(CLEAN_BODY) },
  // Rust keeps the author's bytes where TypeScript reformats tags, so compare on a page
  // TypeScript has already reformatted.
  { html: serialise(parse(r2c2.page)) },
]

const withTitle = (body: string) =>
  page(body.includes("<h1") ? body : `<h1>Title</h1>\n${body}`)

const CHECKS: { html: string; theme: string }[] = [
  ...[
    CLEAN_BODY,
    `<h1>R<sub>2</sub>C<sup>2</sup></h1>\n<p>Add <code>&lt;site-form&gt;</code> to a page.</p><pre>HTTP/2 200</pre>`,
    '<details name="faq" open><summary>Do you take new patients?</summary><p>Yes.</p></details>',
    '<details open><summary name="faq">Do you take new patients?</summary></details>',
    "<iframe></iframe>",
    "<svg></svg>",
    '<p onclick="go()">x</p>',
    "<p hidden>x</p>",
    '<a href="javascript:go()">Our services</a>',
    '<a href=" JAVA\tSCRIPT:go()">Our services</a>',
    '<site-form name="c"><form action="https://evil.example"></form></site-form>',
    '<img src="https://cdn.example/a.png" alt="A">',
    '<img src="data:image/png;base64,AAAA" alt="A">',
    '<picture><source srcset="/assets/a.webp 1x, //cdn.example/b.webp 2x"><img src="/assets/a.png" alt="A"></picture>',
    '<img src="/assets/a.png" alt=" ">',
    '<a href="/about">Click here</a>',
    '<p class="bg-[url(/assets/a.png)]">x</p>',
    '<p class="md:[background:url(x)]">x</p>',
    '<p class="bg-[URL(x)]">x</p>',
    '<site-form name="c"><form><label for="a">A</label><input id="a"></form></site-form>',
    "<h1>One</h1><h3>Three</h3>",
    "<h1>One</h1><h1>Two</h1>",
    '<site-form name="c"><form><input name="a"></form></site-form>',
    '<a href="/about"></a>',
    '<h1>Title</h1>\n<p>ok</p>\n  <p class="bg-[url(x)]">x</p>',
    `<h1 class="text-[2.5rem] tracking-[-0.02em]">Title</h1>\n<p class="bg-[#1f5b8a] grid-cols-[1fr_2fr] md:hover:[color:red] bg-(--color-brand)">x</p>`,
    '<h1>Title</h1>\n<p class="js-toggle">x</p>\n<p class="bg-red-500">y</p>',
    '<h1>Title</h1><div class="flex p-4 m-2 gap-2 text-ink bg-paper font-sans rounded-card items-center">x</div>',
    '<h1>Title</h1><div class="card flex p-4 m-2 gap-2 text-ink bg-paper font-sans rounded-card items-center">x</div>',
  ].map((body) => ({ html: withTitle(body), theme: "fixture" })),
  ...[
    '<meta name="description" content="d">',
    '<title> </title><meta name="description" content="d">',
    '<title>T</title><meta name="description" content="d"><meta name="robots" content="none">',
  ].map((head) => ({ html: page("<h1>Title</h1>", head), theme: "fixture" })),
  {
    html: `<html lang="en"><body><title>T</title><meta name="description" content="d"><h1>Title</h1></body></html>`,
    theme: "fixture",
  },
  {
    html: page(`<h1 class="text-gray-900 font-serif">Title</h1>
<div class="bg-slate-900 rounded-lg shadow-md p-6"><p class="text-white">x</p></div>`),
    theme: "plain",
  },
  { html: r2c2.page, theme: "r2c2" },
]

const RELEASE_OPTIONS = {
  theme: "fixture",
  canonicalUrl: "https://clinic.example/",
  sitekey: "1x00000000000000000000AA",
  elementsUrl: "/_elements/abc.js",
}

const RELEASES: {
  draft: string
  theme: string
  canonicalUrl?: string
  sitekey?: string
  elementsUrl: string
}[] = [
  {
    draft: page(`<h1 class="text-ink">Welcome</h1>`),
    ...RELEASE_OPTIONS,
  },
  {
    draft: page(`<h1 class="text-ink">Welcome</h1>`),
    ...RELEASE_OPTIONS,
    canonicalUrl: undefined,
  },
  { draft: page(CLEAN_BODY), ...RELEASE_OPTIONS },
  {
    draft: page(CLEAN_BODY),
    ...RELEASE_OPTIONS,
    sitekey: undefined,
  },
  {
    draft: page(CLEAN_BODY.replace('name="email"', `name="${HONEYPOT_FIELD}"`)),
    ...RELEASE_OPTIONS,
  },
  {
    draft: page(`<h1 class="text-ink eyebrow bg-[#1f5b8a]">Welcome</h1>`),
    ...RELEASE_OPTIONS,
  },
  { draft: page(`<p hidden>x</p>`), ...RELEASE_OPTIONS },
  { draft: r2c2.page, ...RELEASE_OPTIONS, theme: "r2c2" },
]

async function fixtures() {
  const checks = []
  for (const { html, theme: themeName } of CHECKS) {
    const { theme, calls } = await recording(THEMES[themeName]!)
    const { errors, warnings, forms } = await checkPage(html, theme)
    checks.push({
      html,
      theme: themeName,
      invalidClasses: calls.invalid,
      structure: await validateStructure(html),
      errors,
      warnings,
      forms,
    })
  }

  const releases = []
  for (const { draft: source, theme: themeName, ...options } of RELEASES) {
    const draft = assignElementIds(source, counter())
    const { theme, calls } = await recording(THEMES[themeName]!)
    const release = await buildRelease(draft, {
      ...options,
      theme,
      cssUrl: (hash) => `/assets/${hash}.css`,
    } satisfies ReleaseOptions)
    releases.push({
      draft,
      theme: themeName,
      ...options,
      invalidClasses: calls.invalid,
      structure: await validateStructure(draft),
      classes: calls.classes,
      css: calls.css,
      ...(release.ok
        ? {
            html: release.html,
            hash: release.hash,
            cssHash: release.cssHash,
            usesElements: release.usesElements,
            warnings: release.warnings,
          }
        : { errors: release.errors, warnings: release.warnings }),
    })
  }

  return {
    themes: THEMES,
    sanitise: SANITISE.map((html) => {
      try {
        sanitise(assignElementIds(html, counter()))
        return { html, refused: false }
      } catch {
        return { html, refused: true }
      }
    }),
    ids: IDS.map(({ html, ids }) => ({
      html,
      ids,
      expected: assignElementIds(html, counter(ids)),
    })),
    checks,
    releases,
  }
}

it("records the pipeline's output for the Rust port", async () => {
  await expect(
    `${JSON.stringify(await fixtures(), null, 2)}\n`
  ).toMatchFileSnapshot("../../../apps/server/tests/fixtures/html-parity.json")
})
