# ADR-043: Key the edge cache on the site's revision

## Status

Accepted

## Date

2026-12-13

## Context

[ADR-011](ADR-011-workers-cache-without-purge.md) cached published pages for 60 seconds (`s-maxage=60`) because `ctx.cache.purge` reported success but cleared nothing in the T05 spike. Each location went back to R2 every minute, so a page read by few visitors was rarely a hit. Sites should feel like a static host: the CDN keeps a page until it changes. The purge re-test on the `lofty.page` zone was never run.

What we know:

- Workers Cache keys the renderer's responses on path plus `props`; the spike confirmed it.
- Every change the server syncs to the edge bumps the site's revision first (`Site::touch`), and the sync job writes the site's KV entry last, after its files.
- The gateway already reads that KV entry on every request.

## Decision

The site's KV entry carries its revision, and the gateway passes `props: { siteId, revision }` to the renderer. A publish, rollback or any other sync gives the site a new revision, so Workers Cache looks the pages up under new keys and old entries age out. Pages and the site's 404 get `public, max-age=0, must-revalidate, s-maxage=31536000`: the edge keeps them until the next revision, and browsers check back on every visit with the etag.

Only the renderer caches. `wrangler.jsonc` turns Workers Cache off for the default entrypoint, the gateway, through `exports`. Otherwise the gateway's own response is cached too, keyed on path without the host, and a hit returns before the gateway reads the revision. The first deploy left it on, and a new revision changed nothing in production until this was fixed. That is also the likely reason purge from the renderer appeared to fail in the T05 spike: the gateway's cached copy answered first.

Nothing purges a site. An entry without a revision (one written before this change) caches under `"0"` until its next sync.

Lofty's own home page isn't served by the Worker. It goes through the zone's cache under a Cache Rule, with `s-maxage=31536000`, and the deploy workflow purges `https://lofty.page/` by URL after each release.

## Alternatives Considered

### Re-test `ctx.cache.purge` on the zone and build the signed purge route (T08)

- Pros: only the changed page leaves the cache
- Cons: a signed route, a secret and a purge call per sync, on a feature that already failed once
- Rejected: revisions need none of it

### Zone purge by tag from the sync job

- Pros: Cloudflare's API, no Worker code
- Cons: unknown whether a zone purge reaches entries Workers Cache made through `ctx.exports`; finding out needs another spike
- Rejected for sites; used for the home page, which the zone cache holds

## Consequences

- Between syncs, every request after the first at a location is a cache hit.
- A publish shows once a location reads the new KV entry: within about a minute, no slower than before.
- Every sync drops all of a site's cached pages, not only the page that changed. That costs one miss per page and location. Draft saves and theme edits don't sync, so they don't.
- An object edited by hand in R2 stays hidden behind the cache until the site syncs again (`edge:sync <slug>` always bumps the revision).
- `add-signed-purge-route` (T08) moves to `wont-do/`. The spike kit in `apps/edge/spike/` stays for reference.
- The deploy token needs **Zone › Cache Purge**, and the deploy workflow needs `CLOUDFLARE_ZONE_ID`.

## Related

- Plan: docs/plans/cache-sites-until-publish.md
- Replaces: [ADR-011](ADR-011-workers-cache-without-purge.md)
