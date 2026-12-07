---
title: Cut the edge over to Laravel
depth: simple
created: 2026-12-07
---

# Cut the edge over to Laravel

Point the edge Worker's enquiry intake at the Laravel server instead of Convex, and turn on the server's edge sync in production so it writes the R2 files and KV host entries for its own sites. The R2C2 site then goes live from Laravel at `r2c2.lofty.page`. The code change is small: the edge renames `CONVEX_SITE_URL` to `SERVER_URL`. Most of the work is a runbook for the production steps, which the account owner runs after the PR merges.

## Scope

- In: the edge's `SERVER_URL` (code, types, tests, `.env.example`), `sync-secrets.ts` setting it to `https://lofty.page`, the server's production `.env` template with the edge settings filled in, and a cutover runbook in `docs/deploy.md`, with its checks: a publish, an enquiry and its email.
- Out: `r2c2-site.lofty.page` stays on Convex, serving its last Convex copy until `remove-convex-backend` deletes its KV entry. The Loft Worker keeps running on Convex as it does now. Deleting Convex code is also left to `remove-convex-backend`.

## Action items

- [ ] Rename `CONVEX_SITE_URL` to `SERVER_URL` in `apps/edge` (`src/env.d.ts`, `src/forms.ts` and its log messages, `vite.config.ts` test bindings, `.env.example`), and update `forms.test.ts`.
- [ ] Change `packages/backend/scripts/sync-secrets.ts` so the edge gets `SERVER_URL=https://lofty.page`, plus a `wrangler secret delete` note for the old `CONVEX_SITE_URL`. The Loft keeps its Convex URLs.
- [ ] Fill in the edge block of `apps/server/deploy/env.production.example`, dropping its "stays off until cutover" comment. Note there that `TURNSTILE_SITE_KEY` and `R2C2_SIGNING_SECRET` must match what the edge holds.
- [ ] Write the cutover runbook in `docs/deploy.md`, replacing the "edge sync stays off" notes. In order: set `SERVER_URL` on the edge before the deploy (otherwise intake answers 503), fill in the VM's `.env` and restart, run `site:import r2c2 … --publish` and then `edge:sync r2c2`, `launch_site` over MCP, then the checks (the page loads at `r2c2.lofty.page`, and an enquiry reaches the inbox and sends its email).
- [ ] Update `docs/deploy.md`'s table and secrets step, and the edge README if it mentions Convex intake.
- [ ] Run `vp check` and `vp test`.
- [ ] Tick off `cut-edge-over-to-laravel` in `docs/plans/replace-convex-with-laravel-rust.md` once the runbook has been run.

## Risks

- **Forms break between deploy and secret.** The renamed variable is unset until someone sets it, so the forms route answers 503. Mitigation: the runbook sets `SERVER_URL` before the PR merges. `wrangler secret put` works on the running Worker, and the old code ignores the new name.
- **Hostname clash in KV.** If a Laravel site's address matches a Convex site's hostname, both backends would write the same key. Today Laravel has `r2c2` and Convex has `r2c2-site`, so nothing clashes. R2 keys can't collide, because Laravel's site IDs are integers and Convex's are document IDs.
- **Convex sites' forms stop working.** Every enquiry goes to the server, which doesn't know Convex's site IDs and answers 404. So `r2c2-site.lofty.page`'s contact form stops working, although its pages still load. That's accepted: the R2C2 site's form works at `r2c2.lofty.page`, and the runbook says how to roll back.
- **Turnstile mismatch.** The edge verifies tokens with its widget's secret, so the server's `TURNSTILE_SITE_KEY` must be that same widget's site key, the one Convex has.

## Open questions

- None blocking. The PR can only be marked done once the production steps have run, so it may stay a draft until then.
