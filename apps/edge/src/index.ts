import {
  comingSoonHeaders,
  normaliseHost,
  normalisePath,
  redirectLocation,
  FORMS_PREFIX,
  BUILD_PREFIX,
  ASSETS_PREFIX,
  DRAFTS_PREFIX,
  ELEMENTS_PREFIX,
} from "@workspace/core"
import { handleForm } from "./forms"
import { lookup } from "./lookup"
import { builtInPage, notFound, withoutBody } from "./responses"

export { Renderer } from "./renderer"

/** What a coming-soon site still serves: draft previews and the hashed files they load. */
const PREVIEW_PREFIXES = [DRAFTS_PREFIX, ASSETS_PREFIX, ELEMENTS_PREFIX]

async function route(
  request: Request,
  url: URL,
  env: Cloudflare.Env,
  ctx: ExecutionContext
) {
  const entry = await lookup(env.ROUTES, normaliseHost(url))
  if (!entry) return notFound()
  if ("redirect" in entry) {
    return new Response(null, {
      status: 301,
      headers: {
        location: redirectLocation(entry.redirect, url),
        "cache-control": "public, max-age=3600",
      },
    })
  }
  if (
    entry.status === "coming-soon" &&
    !PREVIEW_PREFIXES.some((prefix) => url.pathname.startsWith(prefix))
  ) {
    return new Response(builtInPage("Coming soon"), {
      headers: comingSoonHeaders(entry.site),
    })
  }

  // Build files keep their case; the renderer checks them with parseBuildPath (ADR-021)
  const path = url.pathname.startsWith(BUILD_PREFIX)
    ? url.pathname
    : normalisePath(url.pathname)
  if (!path) return notFound()

  url.pathname = path
  url.search = ""
  // Workers Cache keys on the props, so a new revision is a fresh cache (ADR-043)
  return ctx.exports
    .Renderer({
      props: { siteId: entry.site, revision: entry.revision ?? "0" },
    })
    .fetch(new Request(url, request))
}

export default {
  async fetch(request, env, ctx) {
    const url = new URL(request.url)
    if (url.pathname.startsWith(FORMS_PREFIX)) {
      return handleForm(request, env, url)
    }
    if (request.method !== "GET" && request.method !== "HEAD") {
      return new Response(null, {
        status: 405,
        headers: { allow: "GET, HEAD" },
      })
    }
    const response = await route(request, url, env, ctx)
    return request.method === "HEAD"
      ? withoutBody(response, response)
      : response
  },
} satisfies ExportedHandler<Cloudflare.Env>
