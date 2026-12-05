---
title: Remove the Convex backend
created: 2026-12-04
---

Once the cutover has held: delete `packages/backend`, the TanStack Loft, Convex and Better Auth dependencies, the Convex skills and the old R2 keys under Convex IDs. Rewrite SPEC.md, AGENTS.md and `apps/docs` for the new stack, and mark the ADRs that no longer hold as superseded.

Part of [Replace Convex with Laravel Rust](replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Depends on: cut-edge-over-to-laravel.
