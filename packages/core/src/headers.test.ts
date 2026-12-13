import { describe, expect, it } from "vite-plus/test"
import {
  API_HEADERS,
  ASSET_HEADERS,
  assetHeaders,
  comingSoonHeaders,
  CSP,
  DRAFT_HEADERS,
  notFoundHeaders,
  pageHeaders,
} from "./headers"

describe("response headers", () => {
  it("builds page headers with tags, etag and security headers", () => {
    expect(
      pageHeaders({ siteId: "s_r2c2", pageId: "p_home", hash: "abc" })
    ).toEqual({
      "cache-control": "public, max-age=0, must-revalidate, s-maxage=31536000",
      "cache-tag": "site-s_r2c2,page-p_home",
      etag: '"abc"',
      "content-type": "text/html; charset=utf-8",
      "content-security-policy": CSP,
      "strict-transport-security": "max-age=31536000",
      "x-content-type-options": "nosniff",
    })
  })

  it("builds the page CSP from SPEC §5", () => {
    expect(CSP).toBe(
      "default-src 'self'; script-src 'self' https://challenges.cloudflare.com; frame-src https://challenges.cloudflare.com; img-src 'self' data:; style-src 'self'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'"
    )
  })

  it("caches 404s like pages, under the site tag", () => {
    expect(notFoundHeaders("s_r2c2")).toMatchObject({
      "cache-control": "public, max-age=0, must-revalidate, s-maxage=31536000",
      "cache-tag": "site-s_r2c2",
      "x-content-type-options": "nosniff",
    })
  })

  it("caches assets forever and never caches the API", () => {
    expect(ASSET_HEADERS).toEqual({
      "cache-control": "public, max-age=31536000, immutable",
    })
    expect(API_HEADERS).toEqual({ "cache-control": "no-store" })
  })

  it("adds the content type and nosniff to asset headers", () => {
    expect(assetHeaders("image/webp")).toEqual({
      ...ASSET_HEADERS,
      "content-type": "image/webp",
      "x-content-type-options": "nosniff",
    })
  })

  it("hides coming-soon pages from search engines", () => {
    expect(comingSoonHeaders("s_r2c2")).toMatchObject({
      "cache-control": "public, max-age=0, s-maxage=60",
      "cache-tag": "site-s_r2c2",
      "content-security-policy": CSP,
      "x-robots-tag": "noindex",
    })
  })

  it("never caches or indexes draft previews", () => {
    expect(DRAFT_HEADERS).toMatchObject({
      "cache-control": "no-store",
      "content-security-policy": CSP,
      "x-content-type-options": "nosniff",
      "x-robots-tag": "noindex, nofollow",
    })
    expect(DRAFT_HEADERS).not.toHaveProperty("cache-tag")
  })
})
