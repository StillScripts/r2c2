---
title: Remove the Convex backend
created: 2026-12-04
plan: docs/plans/remove-convex-backend.md
---

**Waiting on:** `cut-edge-over-to-laravel`, since 2026-12-12. The code merged in #82; only the last plan step, ticking this off after the cutover, is left.

Once the cutover has held: delete `packages/backend`, the TanStack Loft, Convex and Better Auth dependencies, the Convex skills and the old R2 keys under Convex IDs. Rewrite SPEC.md, AGENTS.md and `apps/docs` for the new stack (Rust + React, Cloudflare + Claude: the README and the marketing site already tell it), and mark the ADRs that no longer hold as superseded. Make the server the source of the edge's `R2C2_SIGNING_SECRET` and `TURNSTILE_SECRET` too: `secrets:sync` still reads them from Convex, and the server's `.env` holds copies made by hand. Docs that still describe Convex: `SPEC.md`, `AGENTS.md`, `apps/docs/src/content/docs/guides/architecture.md`, `apps/edge/README.md`, `apps/loft/README.md`, `packages/core/README.md`, `docs/design/loft.md`, `docs/deploy.md` (steps 1–6) and the README's Convex note.

Part of [Replace Convex with Laravel Rust](replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Depends on: cut-edge-over-to-laravel.
