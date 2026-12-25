---
title: Support client domains through Cloudflare for SaaS
created: 2026-10-24
completed: 2026-12-25
plan: docs/plans/support-client-custom-domains.md
---

Let an owner move a site from its lofty.page address to a domain of their own, through Cloudflare for SaaS custom hostnames. PR 1 adds it on the server and over MCP; PR 2 adds the Loft's Domains section.

Before PR 1 merges (its deploy adds the `*/*` Worker route):

- [x] Add the Workers route `lofty.page/*` with Worker **None** on the `lofty.page` zone (`docs/deploy.md` step 13.1), so the Loft stays off the edge.
- [x] Turn on Cloudflare for SaaS: Cloudflare refuses the `*/*` route without it, so the first deploy after the merge failed until it was on.
- [x] Check that the deploy token's Workers Routes permission covers `*/*` (the re-run deploy added it).

After PR 1 merges (`docs/deploy.md` step 13):

- [x] Add `AAAA domains → 100::` (proxied) and make `domains.lofty.page` the fallback origin (active).
- [x] Give the server's token (`r2c2_prod_kv_token`) SSL and Certificates: Edit on `lofty.page` and Turnstile: Edit, set `CLOUDFLARE_ZONE_ID` on the VM and restart `r2c2-server r2c2-queue`.
- [x] Check `https://lofty.page/up` still answers 200.

Then:

- [x] PR 2: the Loft's Domains section.
- [x] Acceptance: move R2C2 to `www.r2c2.site` as an ordinary owner, using only what the Loft and MCP show (see the plan). Done over MCP on 2026-12-13; `r2c2.site` redirects there through Caddy (redirect-root-client-domains).

After PR 2 merges:

- [x] Open R2C2's site page in the Loft (https://lofty.page/sites/r2c2) and check the Domains section shows `www.r2c2.site` as primary and `r2c2.site` redirecting to it.

Related: [ADR-044](../../docs/decisions/ADR-044-serve-client-domains-through-cloudflare-for-saas.md), [ADR-015](../../docs/decisions/ADR-015-give-each-site-a-lofty-page-address.md)
