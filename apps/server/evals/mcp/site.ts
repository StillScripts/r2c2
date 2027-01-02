import { readFileSync } from "node:fs"
import { join } from "node:path"

import { type Account, SITE } from "../../scripts/local-server"

const instructions = readFileSync(
  join(import.meta.dirname, "../../resources/mcp/instructions.md"),
  "utf8"
)

/** The example theme in the server's instructions. */
const THEME = instructions.split("```css\n")[1]!.split("```")[0]!

export const page = (title: string, main: string, header = true) =>
  `<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>${title}</title>
    <meta name="description" content="${title}." />
  </head>
  <body>
    ${header ? '<site-part name="header"></site-part>' : ""}
    <main>
      <section class="section flex flex-col gap-6">${main}</section>
    </main>
  </body>
</html>`

export const PHONE = "03 5550 1111"

const HEADER = `<header class="section flex items-center gap-6">
  <a href="/" class="font-semibold">Harbour Bakery</a>
  <a href="/visit">Visit</a>
  <a href="/about">About</a>
  <a href="tel:+61355501111" class="btn">${PHONE}</a>
</header>`

/** A heading and some paragraphs. */
export const words = (heading: string, ...paragraphs: string[]) =>
  [
    `<h1 class="headline">${heading}</h1>`,
    ...paragraphs.map((text) => `<p>${text}</p>`),
  ].join("\n")

export async function publish(owner: Account, path: string, html: string) {
  await owner.answer("create_page", { site: SITE, path, html })
  await owner.answer("publish_page", { site: SITE, path })
}

export async function startSite(owner: Account, name: string) {
  await owner.answer("rename_site", { site: SITE, name })
  await owner.answer("update_theme", { site: SITE, css: THEME })
}

/** A bakery with a shared header on three live pages, and an unfinished draft on /about. */
export async function bakery(owner: Account) {
  await startSite(owner, "Harbour Bakery")
  await owner.answer("save_part", { site: SITE, name: "header", html: HEADER })
  const pages = [
    ["/", "Harbour Bakery", "Sourdough, pastries and coffee on the harbour."],
    [
      "/visit",
      "Visit Harbour Bakery",
      "We're at 12 Wharf Street, Williamstown.",
      "Open Tuesday to Friday, 7 am to 3 pm, and Saturday, 7 am to 2 pm.",
    ],
    ["/about", "About Harbour Bakery", "Jo Marsh started baking here in 2016."],
  ] as const
  for (const [path, title, ...text] of pages) {
    await publish(owner, path, page(title, words(title, ...text)))
  }
  await owner.answer("update_page", {
    site: SITE,
    path: "/about",
    html: page(
      "About Harbour Bakery",
      words(
        "About Harbour Bakery",
        "Jo Marsh started baking here in 2016.",
        "Sam Ito joins us in March. (Jo to check the date.)"
      )
    ),
  })
}
