---
title: T08 Add the signed purge route
created: 2026-10-24
---

**Won't do (2026-12-13):** a publish needs no purge. The site's revision is part of the edge cache key, so each publish starts a fresh cache ([ADR-043](../../docs/decisions/ADR-043-key-the-edge-cache-on-the-site-revision.md)).

Let the backend clear cached pages after a publish.

**Parked by [ADR-011](../../docs/decisions/ADR-011-workers-cache-without-purge.md):** `ctx.cache.purge` reported success but cleared nothing in the T05 spike, so milestone 1 relies on the 60 s `s-maxage` instead. Pick this up only if the custom-domain re-test at T23 shows purge working.

- `POST /_internal/purge` with the signing scheme; purges `site-*` or `page-*` tags in the renderer

Done when unsigned, stale and tampered requests get 401, and a valid one clears a cached page.

Related: [SPEC §5](../../SPEC.md#5-contracts-packagescore)
