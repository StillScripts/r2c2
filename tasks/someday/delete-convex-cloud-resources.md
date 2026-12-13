---
title: Delete the Convex cloud resources
created: 2026-12-08
---

`remove-convex-backend` deleted the code; these are what it ran on. Delete them once nothing needs them:

- The Convex project `r2c2` (its dev and production deployments).
- The `r2c2-loft` Worker on `workers.dev`, the TanStack Loft.
- The Convex dev edge: bucket `r2c2-dev` and KV namespace `R2C2_ROUTES_DEV` ([ADR-037](../../docs/decisions/ADR-037-give-laravel-its-own-dev-edge.md)).
- The GitHub `production` environment's `CONVEX_DEPLOY_KEY` secret and `VITE_CONVEX_URL` variable.
- Convex's Better Auth and Resend settings, along with the project.

Done 2026-12-13: `r2c2-site.lofty.page`, the last Convex site in production. Its KV entry and its three R2 files under `sites/k571w3kehajc5xs65fp2xtg09d8h4txh/` are deleted, so only the server's numeric site IDs are left.
