---
title: Remove the Convex backend
depth: simple
created: 2026-12-08
---

# Remove the Convex backend

Delete Convex, Better Auth and the TanStack Loft from the repo now that the edge posts to the Laravel server and the server syncs its own sites ([cut-edge-over-to-laravel](cut-edge-over-to-laravel.md)). Move the two things that still lived in `packages/backend` (the server's copy of the elements bundle and the edge's secrets sync) to where they're used, and rewrite the docs for the stack that's left. Deleting the cloud resources (the Convex project, the Loft Worker, the dev bucket and namespace, the Convex sites' R2 files and KV entries) is its own task, `delete-convex-cloud-resources`.

## Scope

- In: `packages/backend`, `apps/loft`, their deps and catalog entries, the Convex skills, CI and deploy steps, the edge's Convex dev environment, docs, and the ADRs that no longer hold.
- Out: cloud resources; `r2c2-site.lofty.page`, which keeps serving its old copy until those go; porting app sites (`add-app-deploy-command`).

## Action items

- [x] Delete `packages/backend`, `apps/loft` and the `convex-*` skills; drop their catalog entries, the TanStack skill permissions and `skills-lock.json` entries.
- [x] Build the elements bundle straight into `apps/server/resources/elements` (`vp run --filter @workspace/elements build`), and check it in CI.
- [x] Move `secrets:sync` to the edge, reading `R2C2_SIGNING_SECRET` and `TURNSTILE_SITE_KEY` from the VM's `.env` over SSH.
- [x] Make Laravel's dev edge the edge's only `dev` environment, and point the root `vp run dev` at the server, the pipeline and the edge.
- [x] Drop the Convex and Loft steps from `deploy.yml`.
- [x] Rewrite SPEC.md, AGENTS.md, `docs/deploy.md`, the architecture guide, READMEs and `docs/design/loft.md` for the Rust stack.
- [x] Update the status of ADR-006, 008, 012, 014, 016 and 037.
- [ ] Launch `r2c2` over MCP and finish `cut-edge-over-to-laravel`, then tick `remove-convex-backend` in the [epic plan](replace-convex-with-laravel-rust.md).
