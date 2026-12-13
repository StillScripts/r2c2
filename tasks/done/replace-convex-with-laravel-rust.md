---
title: Replace Convex with Laravel Rust
created: 2026-12-04
completed: 2026-12-13
plan: docs/plans/replace-convex-with-laravel-rust.md
---

Epic. The app never launched, so there's no data to migrate. Rebuild the backend as a Laravel Rust app with a relational schema, alongside Convex, move the edge Worker onto it and delete Convex. The design is the [Laravel Rust spec](../../docs/laravel-rust-spec.md); the plan reviews it against today's app, amends it, and lists the tasks below in order. Since [ADR-032](../../docs/decisions/ADR-032-run-the-loft-through-mcp-not-built-in-ai.md), people work on their sites through their own assistant over MCP, so the MVP comes first: sign in, connect Claude Code, make a site and its pages, and see them in a read-only Loft.

Done so far:

1. [spike-laravel-rust-open-questions](../done/spike-laravel-rust-open-questions.md)
2. [decide-laravel-rust-architecture](../done/decide-laravel-rust-architecture.md)
3. [scaffold-laravel-rust-server](../done/scaffold-laravel-rust-server.md)
4. [add-laravel-rust-schema](../done/add-laravel-rust-schema.md)
5. [port-page-outline-parser](../done/port-page-outline-parser.md)
6. [port-sanitiser-and-element-ids](../done/port-sanitiser-and-element-ids.md)
7. [add-theme-and-stylesheet-snapshots](../done/add-theme-and-stylesheet-snapshots.md)
8. [add-sign-up-and-sign-in-pages](../done/add-sign-up-and-sign-in-pages.md)
9. [add-mcp-endpoint-with-access-tokens](../done/add-mcp-endpoint-with-access-tokens.md)
10. [add-create-site-mcp-tool](../done/add-create-site-mcp-tool.md)
11. [add-page-drafts-and-mcp-tools](../done/add-page-drafts-and-mcp-tools.md)

The MCP-first MVP:

12. [add-page-authoring-guidance](../done/add-page-authoring-guidance.md)
13. [add-site-pages-view](../done/add-site-pages-view.md)
14. [port-publishing-to-laravel](../done/port-publishing-to-laravel.md)
15. [port-edge-sync-to-laravel](../done/port-edge-sync-to-laravel.md)
16. [move-html-pipeline-to-workers](move-html-pipeline-to-workers.md)

The rest of the migration:

17. [port-enquiry-intake-to-laravel](port-enquiry-intake-to-laravel.md)
18. [port-auth-and-access-to-laravel](port-auth-and-access-to-laravel.md)
19. [wire-server-into-vite-plus](wire-server-into-vite-plus.md)
20. [deploy-laravel-to-production](deploy-laravel-to-production.md)
21. [seed-r2c2-site-in-laravel](seed-r2c2-site-in-laravel.md)
22. [cut-edge-over-to-laravel](cut-edge-over-to-laravel.md)
23. [remove-convex-backend](remove-convex-backend.md)

Done when production runs on Laravel Rust, `packages/backend` is gone, and people make, publish and roll back their sites' pages through an assistant over MCP.

Supersedes: [clean-up-convex-schema](../wont-do/clean-up-convex-schema.md)
