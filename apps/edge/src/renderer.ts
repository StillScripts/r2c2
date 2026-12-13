import { WorkerEntrypoint } from "cloudflare:workers"
import {
  assetHeaders,
  ASSETS_PREFIX,
  assetKey,
  BUILD_PREFIX,
  buildKey,
  DRAFT_HEADERS,
  DRAFTS_PREFIX,
  draftKey,
  ELEMENTS_PREFIX,
  elementsKey,
  type LivePageMetadata,
  liveKey,
  notFoundHeaders,
  notFoundKey,
  pageHeaders,
  parseAssetName,
  parseBuildPath,
  parseDraftPath,
  siteTag,
} from "@workspace/core"
import { builtInPage, notFound } from "./responses"

/** `revision` isn't read: it's here so Workers Cache, which keys on props, keys on it (ADR-043). */
type RendererProps = { siteId: string; revision: string }

export class Renderer extends WorkerEntrypoint<Cloudflare.Env, RendererProps> {
  get #siteId() {
    return this.ctx.props.siteId
  }

  async fetch(request: Request) {
    const { pathname } = new URL(request.url)
    if (pathname.startsWith(ASSETS_PREFIX)) {
      const asset = parseAssetName(pathname.slice(ASSETS_PREFIX.length))
      return (
        (await this.#asset(
          asset && {
            ...asset,
            key: assetKey(this.#siteId, asset.hash, asset.ext),
          }
        )) ?? notFound()
      )
    }
    if (pathname.startsWith(ELEMENTS_PREFIX)) {
      const script = parseAssetName(pathname.slice(ELEMENTS_PREFIX.length))
      return (
        (await this.#asset(
          script?.ext === "js"
            ? { ...script, key: elementsKey(script.hash) }
            : null
        )) ?? notFound()
      )
    }
    if (pathname.startsWith(BUILD_PREFIX)) {
      const file = parseBuildPath(pathname.slice(BUILD_PREFIX.length))
      return (
        (await this.#asset(
          file && {
            ...file,
            key: buildKey(this.#siteId, file.buildId, file.path),
          }
        )) ?? this.#notFound()
      )
    }
    // `/_drafts/` arrives as `/_drafts` once the gateway trims the slash
    if (`${pathname}/`.startsWith(DRAFTS_PREFIX)) {
      return this.#draft(pathname.slice(DRAFTS_PREFIX.length))
    }
    return this.#page(pathname)
  }

  /** A draft preview: public to anyone with the link, but never cached or indexed. */
  async #draft(rest: string) {
    const draft = parseDraftPath(rest)
    const object =
      draft &&
      (await this.env.SITES.get(draftKey(this.#siteId, draft.slug, draft.hash)))
    if (object) return new Response(object.body, { headers: DRAFT_HEADERS })
    return this.#notFound(DRAFT_HEADERS)
  }

  /** The asset's response, or null when it isn't one we serve or R2 has no such object. */
  async #asset(asset: { key: string; contentType: string } | null) {
    const object = asset && (await this.env.SITES.get(asset.key))
    if (!asset || !object) return null
    return new Response(object.body, {
      headers: assetHeaders(asset.contentType),
    })
  }

  async #page(path: string) {
    const siteId = this.#siteId
    const object = await this.env.SITES.get(liveKey(siteId, path))
    if (!object) return this.#notFound()

    const { page: pageId, hash = object.etag }: Partial<LivePageMetadata> =
      object.customMetadata ?? {}
    const headers = pageHeaders({ siteId, pageId: pageId ?? "", hash })
    if (!pageId) headers["cache-tag"] = siteTag(siteId)
    return new Response(object.body, { headers })
  }

  async #notFound(headers: HeadersInit = notFoundHeaders(this.#siteId)) {
    const object = await this.env.SITES.get(notFoundKey(this.#siteId))
    return new Response(object?.body ?? builtInPage("Page not found"), {
      status: 404,
      headers,
    })
  }
}
