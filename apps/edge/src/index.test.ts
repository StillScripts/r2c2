import { env, exports } from "cloudflare:workers"
import {
  assetKey,
  comingSoonHeaders,
  buildKey,
  draftKey,
  liveKey,
  type RouteEntry,
  routeKey,
} from "@workspace/core"
import { describe, expect, it } from "vite-plus/test"

const get = (url: string, init?: RequestInit) =>
  exports.default.fetch(new Request(url, { redirect: "manual", ...init }))

const route = (host: string, entry: unknown) =>
  env.ROUTES.put(routeKey(host), JSON.stringify(entry))

const live = (host: string, site: string) =>
  route(host, { site, status: "live" } satisfies RouteEntry)

describe("gateway", () => {
  it("never lets two sites share a page at the same path", async () => {
    await live("a.test", "site_a")
    await live("b.test", "site_b")
    await env.SITES.put(liveKey("site_a", "/about"), "<p>About A</p>")
    await env.SITES.put(liveKey("site_b", "/about"), "<p>About B</p>")

    for (const [host, body] of [
      ["a.test", "<p>About A</p>"],
      ["b.test", "<p>About B</p>"],
      ["a.test", "<p>About A</p>"],
    ]) {
      expect(await (await get(`https://${host}/about`)).text()).toBe(body)
    }
  })

  // Workers Cache doesn't run in tests, so that a revision starts a fresh cache is checked after
  // deploy (docs/deploy.md)
  it("serves a site whose entry carries its revision", async () => {
    await route("revised.test", {
      site: "site_rev",
      status: "live",
      revision: "7",
    } satisfies RouteEntry)
    await env.SITES.put(liveKey("site_rev", "/"), "<p>Home</p>")
    expect(await (await get("https://revised.test/")).text()).toBe(
      "<p>Home</p>"
    )
  })

  it("renders the site from KV, normalising the host and path", async () => {
    await live("normalised.test", "site_n")
    await env.SITES.put(liveKey("site_n", "/about"), "<p>About</p>")
    const response = await get("https://Normalised.Test./About/?utm_source=x")
    expect(await response.text()).toBe("<p>About</p>")
  })

  it("keeps the case of build file paths", async () => {
    await live("app.test", "site_app")
    await env.SITES.put(
      buildKey("site_app", "0123456789abcdef", "assets/Index-AbC.js"),
      "app()"
    )
    const response = await get(
      "https://app.test/_build/0123456789abcdef/assets/Index-AbC.js?v=1"
    )
    expect(response.status).toBe(200)
    expect(await response.text()).toBe("app()")
  })

  it("returns an uncached 404 for an unknown host", async () => {
    const response = await get("https://unknown.test/")
    expect(response.status).toBe(404)
    expect(response.headers.get("cache-control")).toBe("no-store")
  })

  it("treats a malformed entry as unknown", async () => {
    await route("broken.test", { site: "" })
    expect((await get("https://broken.test/")).status).toBe(404)
  })

  it("rejects paths that escape the site", async () => {
    await live("escape.test", "site_e")
    expect((await get("https://escape.test/about%5c..%5csecret")).status).toBe(
      404
    )
  })

  it("redirects to the primary domain, keeping the path and query", async () => {
    await route("www.r.test", { redirect: "https://r.test" })
    const response = await get("https://www.r.test/About?x=1&utm_source=y")

    expect(response.status).toBe(301)
    expect(response.headers.get("location")).toBe(
      "https://r.test/About?x=1&utm_source=y"
    )
    expect(response.headers.get("cache-control")).toBe("public, max-age=3600")
  })

  it("redirects paths the renderer would reject", async () => {
    await route("www.bad.test", { redirect: "https://bad.test" })
    const response = await get("https://www.bad.test/a/../b")
    expect(response.status).toBe(301)
  })

  it("shows the holding page for a coming-soon site", async () => {
    await route("soon.test", { site: "site_s", status: "coming-soon" })
    await env.SITES.put(liveKey("site_s", "/"), "<p>Unreleased</p>")
    const response = await get("https://soon.test/")

    expect(response.status).toBe(200)
    expect(await response.text()).toContain("Coming soon")
    expect(Object.fromEntries(response.headers)).toMatchObject(
      comingSoonHeaders("site_s")
    )
  })

  it("previews drafts and their styles on a coming-soon site", async () => {
    await route("soon-preview.test", { site: "site_sp", status: "coming-soon" })
    await env.SITES.put(
      draftKey("site_sp", "home", "0123456789abcdef"),
      "<p>Draft</p>"
    )
    await env.SITES.put(
      assetKey("site_sp", "fedcba9876543210", "css"),
      "body{}"
    )

    const draft = await get(
      "https://soon-preview.test/_drafts/home/0123456789abcdef"
    )
    expect(await draft.text()).toBe("<p>Draft</p>")
    expect(draft.headers.get("x-robots-tag")).toBe("noindex, nofollow")
    const css = await get(
      "https://soon-preview.test/assets/fedcba9876543210.css"
    )
    expect(await css.text()).toBe("body{}")
    const other = await get("https://soon-preview.test/about")
    expect(await other.text()).toContain("Coming soon")
  })

  it("serves HEAD without a body for every outcome", async () => {
    await live("head.test", "site_h")
    await env.SITES.put(liveKey("site_h", "/"), "<p>Home</p>")
    await route("soon-head.test", { site: "site_sh", status: "coming-soon" })

    for (const host of ["head.test", "soon-head.test"]) {
      const response = await get(`https://${host}/`, { method: "HEAD" })
      expect(response.status).toBe(200)
      expect(await response.text()).toBe("")
    }
  })

  it.each(["live.test", "soon.test", "unknown.test"])(
    "refuses other methods on %s",
    async (host) => {
      await live("live.test", "site_l")
      const response = await get(`https://${host}/`, { method: "POST" })
      expect(response.status).toBe(405)
      expect(response.headers.get("allow")).toBe("GET, HEAD")
    }
  )
})
