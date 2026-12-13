---
title: Delete the Convex cloud resources
created: 2026-12-08
---

**Waiting on:** the account owner deleting the Convex project `r2c2` in Convex's dashboard (Project settings › Delete project), since 2026-12-13. That removes its dev and production deployments and its Better Auth and Resend settings. Nothing else is left.

`remove-convex-backend` deleted the code; these are what it ran on. Done 2026-12-13, after checking that none of them is bound by the edge, the pipeline, the server or Litestream:

- `r2c2-site.lofty.page`, the last Convex site in production: its KV entry and its three R2 files under `sites/k571w3kehajc5xs65fp2xtg09d8h4txh/`.
- The `r2c2-loft` Worker on `workers.dev`, the TanStack Loft.
- The Convex dev edge: bucket `r2c2-dev` (emptied of 11 files first) and KV namespace `R2C2_ROUTES_DEV` ([ADR-037](../../docs/decisions/ADR-037-give-laravel-its-own-dev-edge.md)).
- The GitHub `production` environment's `CONVEX_DEPLOY_KEY` secret and `VITE_CONVEX_URL` variable.
