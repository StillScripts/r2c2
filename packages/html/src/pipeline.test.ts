import { describe, expect, it } from "vite-plus/test"
import { compileCss } from "./css"
import { THEME } from "./fixtures"
import { respond } from "./pipeline"
import { loadTheme } from "./theme"

describe("respond", () => {
  it("compiles the same CSS as compileCss", async () => {
    const html = '<p class="bg-brand btn">x</p>'
    const css = await respond({
      request: "compileCss",
      theme: THEME,
      classes: ["bg-brand", "btn"],
    })
    expect(css).toBe((await compileCss(html, await loadTheme(THEME))).css)
  })

  it("lists invalid classes", async () => {
    expect(
      await respond({
        request: "invalidClasses",
        theme: THEME,
        classes: ["bg-brand", "bg-red-500"],
      })
    ).toEqual(["bg-red-500"])
  })

  it("reports a theme that doesn't compile, and null for one that does", async () => {
    expect(await respond({ request: "themeProblem", theme: THEME })).toBeNull()
    expect(
      await respond({ request: "themeProblem", theme: "@apply nope;" })
    ).toMatch(/^The theme doesn't compile: /)
  })

  it("validates structure", async () => {
    const issues = await respond({
      request: "validateStructure",
      html: "<h1>A</h1><h3>B</h3>",
    })
    expect(issues).toMatchObject([{ rule: "heading-level" }])
  })
})
