---
title: Delete the Convex cloud resources
created: 2026-12-08
---

`remove-convex-backend` deleted the code; these are what it ran on. Delete them once nothing needs them:

- The Convex project `r2c2` (its dev and production deployments).
- The `r2c2-loft` Worker on `workers.dev`, the TanStack Loft.
- The Convex dev edge: bucket `r2c2-dev` and KV namespace `R2C2_ROUTES_DEV` ([ADR-037](../../docs/decisions/ADR-037-give-laravel-its-own-dev-edge.md)).
- In production, the R2 files under Convex site IDs (`sites/<convex-id>/…` in `r2c2-sites`) and the KV `host:` entries pointing at them, such as `host:r2c2-site.lofty.page`. The server's sites have numeric IDs, so leave those.
- The GitHub `production` environment's `CONVEX_DEPLOY_KEY` secret and `VITE_CONVEX_URL` variable.
- Convex's Better Auth and Resend settings, along with the project.
