---
title: Port edge sync to Laravel
created: 2026-12-04
---

The real edge client: R2 writes and KV host entries in today's key layout (`packages/core/src/keys.ts`, `routing.ts`), so the Worker doesn't change. A queued sync job pushes a site's state and sets `synced_revision`, skipping when it holds an older revision. A command rebuilds a site's edge state from the database, and lists or retries sites where `revision != synced_revision`. Also upload the shared elements bundle (embedded from the committed `packages/elements` build) and the per-site 404, ported from how Convex produces it today.

Done when the stale-revision skip is tested and a rebuilt site serves through the local Worker.

Part of [Replace Convex with Laravel Rust](replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Depends on: port-drafts-and-publishing-to-laravel. Read: [spec §8.4](../../docs/laravel-rust-spec.md#84-what-the-edge-holds), SPEC.md §5.

Related: [ADR-011](../../docs/decisions/ADR-011-workers-cache-without-purge.md), [ADR-012](../../docs/decisions/ADR-012-ship-elements-bundle-as-generated-module.md), [ADR-015](../../docs/decisions/ADR-015-give-each-site-a-lofty-page-address.md)
