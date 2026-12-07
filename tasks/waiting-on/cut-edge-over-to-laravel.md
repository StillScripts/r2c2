---
title: Cut the edge over to Laravel
created: 2026-12-04
plan: docs/plans/cut-edge-over-to-laravel.md
---

**Waiting on:** launching `r2c2` over the production MCP server, then checking `r2c2.lofty.page` and its contact form's email. The code and the server side shipped in #81.

Point the Worker's intake at Laravel (renaming `CONVEX_SITE_URL`), let Laravel write the KV host entries under the new site IDs, and move the Loft's domain to the Inertia app on the VM. There's no live data, so there's nothing to freeze or copy. Check a publish, an enquiry and its email end to end.

Part of [Replace Convex with Laravel Rust](replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Depends on: seed-r2c2-site-in-laravel.
