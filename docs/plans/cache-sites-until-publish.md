---
title: Cache sites until the next publish
depth: detailed
created: 2026-12-13
decisions:
  - docs/decisions/ADR-043-key-the-edge-cache-on-the-site-revision.md
---

# Cache sites until the next publish

## Context

Live headers on 2026-12-13:

- `r2c2.lofty.page/`: `public, max-age=0, s-maxage=60, stale-while-revalidate=86400`. Cloudflare holds a page for a minute, then goes back to R2.
- `lofty.page/`: `public, max-age=300, s-maxage=3600, …`, but `cf-cache-status: DYNAMIC`. Cloudflare doesn't cache HTML without a Cache Rule, and step 11 of `docs/deploy.md` hasn't been done, so every visit goes through the tunnel to the VM.
- Draft previews (`/_drafts/<slug>/<hash>`): `no-store`, `BYPASS`. That's right.

[ADR-011](../decisions/ADR-011-workers-cache-without-purge.md) chose the 60 s cache because `ctx.cache.purge` reported success but cleared nothing in the spike. The re-test on our own zone was never run (`docs/plans/deploy-to-production.md`, unticked).

The goal is to cache the way Vercel does: the CDN keeps a page until it changes, and browsers check back each visit with the etag.

## Approach

### Sites: put the site's revision in the cache key

Workers Cache keys the renderer's responses on path plus `props`; the spike confirmed this keeps sites apart on the same path. Add the site's revision to those props, and each publish gets a fresh set of cache entries. Nothing has to be purged, and old entries age out.

- `packages/core/src/routing.ts`: the live entry gains `revision: string`, defaulting to `"0"` in the schema, so entries written before this change still parse. `routeEntries`, the TypeScript mirror of the sync job's entries, takes and writes it too.
- `apps/server/src/jobs/sync_edge.rs`: `routes()` writes `"revision": self.revision` into a site's entry. Routes are already written last, so the new revision only appears once its pages and CSS are in R2.
- `apps/edge/src/index.ts`: pass `{ siteId, revision }` to the renderer.
- `packages/core/src/headers.ts`: pages and the site's 404 get `public, max-age=0, must-revalidate, s-maxage=31536000`. Browsers still revalidate every visit against the etag; the edge keeps the page for up to a year or until the revision changes.
- `Site::touch` bumps the revision for every change it syncs: a publish or rollback, a launch, a primary domain change and `edge:sync`. Draft saves and theme edits don't sync, so they leave the cache alone. A publish drops the whole site's cache, not only the changed page; that costs one miss per page and location.

How fast an update shows up depends on KV. A route entry read at a location can be up to about 60 s old, so a publish appears within a minute at worst, which is no slower than today. Between publishes, every visit after the first at each location is served from the cache.

Coming-soon pages and redirects come from the gateway, not the renderer, so they keep their current short headers.

After deploying, run `edge:sync` for every site so their route entries carry a revision.

### Lofty's home page: cache until the next deploy

- `docs/deploy.md` step 11: the owner adds the Cache Rule for `lofty.page/` (already written).
- `apps/server/src/http/handlers/welcome.rs`: raise `s-maxage` to a year, and keep `max-age=300` for browsers.
- `.github/workflows/deploy.yml`: once the server is live, purge `https://lofty.page/` by URL through the zone's purge API. Zone purge by URL works on every plan, unlike the Worker purge in ADR-011. The step needs `CLOUDFLARE_ZONE_ID` and a token with Zone › Cache Purge, and it skips with a notice until those are set, as the other steps do.

### A small fix on the way

`/_drafts` (no trailing slash, or nothing after the prefix) is normalised to a page path and gets the site's 404 with the 60 s cache. Send it to the draft branch so it gets `no-store` like any other missing draft.

### Follow-up: turn off caching for the gateway

After deploy, a new revision didn't refresh `r2c2.lofty.page/`. Workers Cache caches every entrypoint by default, the gateway included, and its key has no host, so the gateway's cached response answered before it read KV. `wrangler.jsonc` now turns caching off for the `default` entrypoint and keeps it for `Renderer` (per-entrypoint `exports`, Wrangler 4.107+).

## Alternatives considered

- **Re-test `ctx.cache.purge` on the zone and bring back the signed purge route (T08).** This adds a signed route, a secret, and a purge call from the sync job, and it depends on a feature that failed once. Revisions need none of that. Rejected; T08 moves to `wont-do/`.
- **Zone purge by tag from the sync job.** It's unclear whether a zone purge reaches Workers Cache entries made through `ctx.exports`, and testing it means another spike. Rejected for sites; it's used only for the home page, where the zone cache holds it.
- **Shorter s-maxage with stale-while-revalidate.** It's what we have now, and it still sends a request to R2 every minute per location.

## Scope

In: cache keys and headers for site pages and 404s, the home page header and its purge on deploy, the `/_drafts` 404, an ADR replacing ADR-011, and the docs.

Out: custom domains, caching the Loft itself, and immutable headers for the server's hashed `/build/assets` (they get `max-age=14400` now, which is fine).

## Action items

- [x] ADR-043 "Key the edge cache on the site's revision", replacing ADR-011; mark ADR-011 replaced
- [x] `routeEntrySchema` gains an optional `revision`; the gateway passes it to the renderer
- [x] Page and 404 headers use `s-maxage=31536000` with `must-revalidate`
- [x] `SyncEdge` writes the revision into the site's route entry
- [x] `/_drafts` with no draft path gets the draft 404 headers
- [x] Home page `s-maxage` raised to a year
- [x] Deploy workflow purges `https://lofty.page/` after the server deploy
- [x] `docs/deploy.md`: the zone id and token permission, running `edge:sync` for every site once, and a smoke check for `HIT` on a site's second request
- [x] Move `add-signed-purge-route` to `wont-do/`, pointing at the new ADR
- [x] `/_drafts` and the edge README point at the new ADR
- [x] SPEC §4–5 cache text updated

## Testing

- Edge tests (`apps/edge`): an entry with a revision is served; page and 404 headers; `/_drafts` → `no-store`. Workers Cache doesn't run in the test pool, so no test can show a new revision missing the cache; the post-deploy checks do.
- Core tests: the route entry schema with and without `revision`.
- Server tests: `SyncEdge` writes `revision` into live and coming-soon entries but not redirects; the home page sends the new `cache-control`.
- After deploy: two requests to `r2c2.lofty.page/` give `HIT`; after a publish through the MCP, the new page shows within a minute; `lofty.page/` gives `HIT` on the second request and `MISS` right after a deploy.

## Risks

- **Workers Cache stops keying on props.** Every site would share entries for the same path. The spike checked this, and the edge test can't, so the post-deploy smoke check covers it: two sites' `/` must differ.
- **A route entry without a revision after deploy.** It parses as `"0"`, and the next sync fixes it; `edge:sync` for every site does it at once.
- **A hand fix in R2 without a sync.** The cache would keep the old copy. Fix by syncing the site, which bumps its revision.
- **The purge step fails.** The deploy job fails visibly, and the home page stays at its old copy until a re-run.

## Decisions

- [ADR-043](../decisions/ADR-043-key-the-edge-cache-on-the-site-revision.md): key the edge cache on the site's revision, replacing ADR-011.
