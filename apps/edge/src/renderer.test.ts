import { env, exports } from "cloudflare:workers"
import {
  assetHeaders,
  assetKey,
  buildKey,
  DRAFT_HEADERS,
  draftKey,
  elementsKey,
  liveKey,
  type LivePageMetadata,
  notFoundHeaders,
  notFoundKey,
  pageHeaders,
} from "@workspace/core"
import { describe, expect, it } from "vite-plus/test"

const HASH = "0123456789abcdef"
const page = "<!doctype html><title>Home</title>"
const metadata: LivePageMetadata = { page: "p_home", hash: "v1" }

let sites = 0
/** A fresh site per test, so neither R2 nor Workers Cache leaks between tests. */
const site = () => `site_${++sites}`

const putPage = (siteId: string, path = "/") =>
  env.SITES.put(liveKey(siteId, path), page, { customMetadata: metadata })

const request = (siteId: string, path: string, init?: RequestInit) =>
  exports
    .Renderer({ props: { siteId, revision: "1" } })
    .fetch(`https://site.test${path}`, init)

const headersOf = (response: Response) =>
  Object.fromEntries(response.headers.entries())

describe("renderer pages", () => {
  it("serves a live page with the page headers", async () => {
    const siteId = site()
    await putPage(siteId, "/about")
    const response = await request(siteId, "/about")

    expect(response.status).toBe(200)
    expect(await response.text()).toBe(page)
    expect(headersOf(response)).toMatchObject(
      pageHeaders({ siteId, pageId: metadata.page, hash: metadata.hash })
    )
  })

  it("tags by site and uses R2's etag when the metadata is missing", async () => {
    const siteId = site()
    const object = await env.SITES.put(liveKey(siteId, "/"), page)
    const response = await request(siteId, "/")

    expect(response.headers.get("cache-tag")).toBe(`site-${siteId}`)
    expect(response.headers.get("etag")).toBe(`"${object!.etag}"`)
  })
})

describe("renderer draft previews", () => {
  it("serves a draft, never cached or indexed", async () => {
    const siteId = site()
    await env.SITES.put(draftKey(siteId, "about-us", HASH), page)
    const response = await request(siteId, `/_drafts/about-us/${HASH}`)

    expect(response.status).toBe(200)
    expect(await response.text()).toBe(page)
    expect(headersOf(response)).toMatchObject(DRAFT_HEADERS)
    expect(response.headers.has("cache-tag")).toBe(false)
  })

  it.each([
    "/_drafts",
    `/_drafts/about-us/${HASH}`,
    "/_drafts/about-us/not-a-hash",
    `/_drafts/about-us/${HASH}/extra`,
  ])("serves the site's 404 for %s without caching it", async (path) => {
    const siteId = site()
    await env.SITES.put(notFoundKey(siteId), "<p>Lost</p>")
    const response = await request(siteId, path)

    expect(response.status).toBe(404)
    expect(await response.text()).toBe("<p>Lost</p>")
    expect(headersOf(response)).toMatchObject(DRAFT_HEADERS)
  })

  it("doesn't serve another site's draft", async () => {
    const owner = site()
    await env.SITES.put(draftKey(owner, "about-us", HASH), page)
    const response = await request(site(), `/_drafts/about-us/${HASH}`)

    expect(response.status).toBe(404)
  })
})

describe("renderer not found", () => {
  it("serves the site's 404 page", async () => {
    const siteId = site()
    await env.SITES.put(notFoundKey(siteId), "<h1>Lost?</h1>")
    const response = await request(siteId, "/missing")

    expect(response.status).toBe(404)
    expect(await response.text()).toBe("<h1>Lost?</h1>")
    expect(headersOf(response)).toMatchObject(notFoundHeaders(siteId))
  })

  it("falls back to a built-in 404 page", async () => {
    const siteId = site()
    const response = await request(siteId, "/missing")

    expect(response.status).toBe(404)
    expect(await response.text()).toContain("Page not found")
    expect(headersOf(response)).toMatchObject(notFoundHeaders(siteId))
  })
})

describe("renderer assets", () => {
  it.each([
    ["css", "text/css; charset=utf-8"],
    ["webp", "image/webp"],
  ])("serves a %s asset as immutable", async (ext, contentType) => {
    const siteId = site()
    await env.SITES.put(assetKey(siteId, HASH, ext), "asset")
    const response = await request(siteId, `/assets/${HASH}.${ext}`)

    expect(response.status).toBe(200)
    expect(await response.text()).toBe("asset")
    expect(headersOf(response)).toMatchObject(assetHeaders(contentType))
  })

  it("doesn't serve another site's asset", async () => {
    const owner = site()
    await env.SITES.put(assetKey(owner, HASH, "css"), "asset")
    const response = await request(site(), `/assets/${HASH}.css`)
    expect(response.status).toBe(404)
  })

  it.each([
    ["a malformed name", "/assets/not-a-hash.css"],
    ["an unknown extension", `/assets/${HASH}.svg`],
    ["a non-JS elements file", `/_elements/${HASH}.css`],
  ])("returns a plain 404 for %s", async (_, path) => {
    const siteId = site()
    await env.SITES.put(assetKey(siteId, HASH, "svg"), "<svg/>")
    await env.SITES.put(notFoundKey(siteId), "<h1>Lost?</h1>")
    const response = await request(siteId, path)
    expect(response.status).toBe(404)
    expect(await response.text()).toBe("Not found")
  })

  it("serves the shared elements script", async () => {
    await env.SITES.put(elementsKey(HASH), "customElements.define()")
    const response = await request(site(), `/_elements/${HASH}.js`)

    expect(response.status).toBe(200)
    expect(await response.text()).toBe("customElements.define()")
    expect(headersOf(response)).toMatchObject(
      assetHeaders("text/javascript; charset=utf-8")
    )
  })
})

describe("renderer build files", () => {
  const BUILD = "fedcba9876543210"

  it("serves a build file under its own name and case, as immutable", async () => {
    const siteId = site()
    await env.SITES.put(
      buildKey(siteId, BUILD, "assets/Index-AbC.js"),
      "console.log(1)"
    )
    const response = await request(
      siteId,
      `/_build/${BUILD}/assets/Index-AbC.js`
    )

    expect(response.status).toBe(200)
    expect(await response.text()).toBe("console.log(1)")
    expect(headersOf(response)).toMatchObject(
      assetHeaders("text/javascript; charset=utf-8")
    )
  })

  it("doesn't serve another site's build", async () => {
    const owner = site()
    await env.SITES.put(buildKey(owner, BUILD, "a.js"), "a")
    const response = await request(site(), `/_build/${BUILD}/a.js`)
    expect(response.status).toBe(404)
  })

  it.each([
    ["an encoded parent segment", `/_build/${BUILD}/assets/..%2Fa.js`],
    ["HTML", `/_build/${BUILD}/index.html`],
    ["SVG", `/_build/${BUILD}/logo.svg`],
    ["a missing file", `/_build/${BUILD}/missing.js`],
    ["the wrong case", `/_build/${BUILD}/assets/index-abc.js`],
  ])("returns the site's 404 for %s", async (_, path) => {
    const siteId = site()
    for (const file of [
      "index.html",
      "logo.svg",
      "a.js",
      "assets/Index-AbC.js",
    ]) {
      await env.SITES.put(buildKey(siteId, BUILD, file), "x")
    }
    await env.SITES.put(notFoundKey(siteId), "<h1>Lost?</h1>")
    const response = await request(siteId, path)

    expect(response.status).toBe(404)
    expect(await response.text()).toBe("<h1>Lost?</h1>")
    expect(headersOf(response)).toMatchObject(notFoundHeaders(siteId))
  })
})
