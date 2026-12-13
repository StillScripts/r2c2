---
title: Cache sites until the next publish
created: 2026-12-13
plan: docs/plans/cache-sites-until-publish.md
---

Published pages stay in Cloudflare's cache for only 60 seconds, and `lofty.page/` isn't cached at all, so visitors often wait on R2 or the VM. Cache both until something changes: a site's pages until its next publish or rollback, and the home page until the next deploy. Draft previews stay uncached.

After merge (steps 6, 11 and 12 in `docs/deploy.md`):

- [ ] Add **Zone › Cache Purge** to the deploy token, and the `CLOUDFLARE_ZONE_ID` variable to the `production` environment
- [ ] Add the `Home page` Cache Rule in the Cloudflare dashboard
- [ ] Once the release is live, run `./server edge:sync --all` on the VM
- [ ] Smoke checks: `HIT` on the second request to `lofty.page/` and `r2c2.lofty.page/`, and a publish shows within a minute

Related: [ADR-043](../../docs/decisions/ADR-043-key-the-edge-cache-on-the-site-revision.md), replacing [ADR-011](../../docs/decisions/ADR-011-workers-cache-without-purge.md); `tasks/wont-do/add-signed-purge-route.md`
