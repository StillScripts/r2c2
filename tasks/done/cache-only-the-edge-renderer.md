---
title: Cache only the edge renderer, not the gateway
created: 2026-12-13
completed: 2026-12-13
plan: docs/plans/cache-sites-until-publish.md
---

After `cache-sites-until-publish` deployed, a new site revision didn't refresh `r2c2.lofty.page/`. Workers Cache caches every entrypoint by default, so the gateway's response was cached on its path, with no host, and a hit returned before the gateway read the revision from KV. `wrangler.jsonc` now turns caching off for the gateway and keeps it on for the renderer.

Related: #91, `tasks/active/cache-sites-until-publish.md`, [ADR-043](../../docs/decisions/ADR-043-key-the-edge-cache-on-the-site-revision.md)
