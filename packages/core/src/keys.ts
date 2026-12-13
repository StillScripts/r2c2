const site = (siteId: string) => `sites/${siteId}`

export const routeKey = (host: string) => `host:${host}`

export const liveKey = (siteId: string, path: string) =>
  `${site(siteId)}/live/${path === "/" ? "" : `${path.slice(1)}/`}index.html`

export const versionKey = (siteId: string, hash: string) =>
  `${site(siteId)}/versions/${hash}.html`

export const assetKey = (siteId: string, hash: string, ext: string) =>
  `${site(siteId)}/assets/${hash}.${ext}`

/** A file of an app build, at its path inside the build such as `assets/index-AbC.js`. */
export const buildKey = (siteId: string, buildId: string, path: string) =>
  `${site(siteId)}/builds/${buildId}/${path}`

/** A rendered draft, written on request for its preview link. */
export const draftKey = (siteId: string, slug: string, hash: string) =>
  `${site(siteId)}/drafts/${slug}/${hash}.html`

export const notFoundKey = (siteId: string) => `${site(siteId)}/404.html`

export const elementsKey = (hash: string) => `shared/elements/${hash}.js`
