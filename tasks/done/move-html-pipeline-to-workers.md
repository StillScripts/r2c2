---
title: Move the HTML pipeline to Workers
created: 2026-12-06
completed: 2026-12-06
plan: docs/plans/move-html-pipeline-to-workers.md
---

The Laravel server spawns `vpx packages/html/src/pipeline-cli.ts` for every page check and publish ([ADR-027](../../docs/decisions/ADR-027-compile-tailwind-through-node.md)). It uses that for four calls behind `NodePipeline` (`apps/server/src/html/node.rs`):

- the Tailwind compile;
- the invalid-class check;
- the theme check;
- html-validate.

This task runs `packages/html`'s `respond()` in a small Cloudflare Worker instead. The Worker takes the same JSON request, with Tailwind's `index.css` bundled as text. The server calls it through an `HttpPipeline` that sends a shared secret. The production VM then needs no Node, and no process is spawned per request.

- Check first that Tailwind's `compile` and html-validate run under workerd, with no `fs` and a static config. Measure a call against the publish budget.
- Keep `NodeProcess` for offline tests until the Worker is proven, then decide whether it stays.
- Record an ADR that replaces ADR-027. Consider having the same Worker write R2 and KV through its bindings, which would take the Cloudflare keys off the server ([ADR-038](../../docs/decisions/ADR-038-sync-each-site-whole-from-one-job.md), alternatives).

Part of [Replace Convex with Laravel Rust](replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Depends on: port-edge-sync-to-laravel. The approach is sketched in the [edge sync plan](../../docs/plans/port-edge-sync-to-laravel.md#follow-up-move-html-pipeline-to-workers-new-phase-3-task).

Related: [ADR-027](../../docs/decisions/ADR-027-compile-tailwind-through-node.md), [ADR-038](../../docs/decisions/ADR-038-sync-each-site-whole-from-one-job.md)
