---
title: Replace Convex with Laravel Rust
created: 2026-12-04
plan: docs/plans/replace-convex-with-laravel-rust.md
---

Epic. The app never launched, so there's no data to migrate. Rebuild the backend as a Laravel Rust app with a relational schema, alongside Convex, then build a new Loft from the [design spec](../../docs/design/loft.md) on Inertia, move the edge Worker onto it and delete Convex. The design is the [Laravel Rust spec](../../docs/laravel-rust-spec.md); the plan reviews it against today's app, amends it, and lists the tasks below in order.

1. [spike-laravel-rust-open-questions](spike-laravel-rust-open-questions.md)
2. [decide-laravel-rust-architecture](decide-laravel-rust-architecture.md)
3. [scaffold-laravel-rust-server](scaffold-laravel-rust-server.md)
4. [add-laravel-rust-schema](add-laravel-rust-schema.md)
5. [port-page-outline-parser](port-page-outline-parser.md)
6. [port-sanitiser-and-element-ids](port-sanitiser-and-element-ids.md)
7. [add-theme-and-stylesheet-snapshots](add-theme-and-stylesheet-snapshots.md)
8. [port-drafts-and-publishing-to-laravel](port-drafts-and-publishing-to-laravel.md)
9. [port-edge-sync-to-laravel](port-edge-sync-to-laravel.md)
10. [port-enquiry-intake-to-laravel](port-enquiry-intake-to-laravel.md)
11. [port-auth-and-access-to-laravel](port-auth-and-access-to-laravel.md)
12. [build-loft-shell-on-inertia](build-loft-shell-on-inertia.md)
13. [build-loft-html-escape-hatch](build-loft-html-escape-hatch.md)
14. [build-loft-site-menu](build-loft-site-menu.md)
15. [build-loft-home-screen](build-loft-home-screen.md)
16. [deploy-laravel-to-production](deploy-laravel-to-production.md)
17. [seed-r2c2-site-in-laravel](seed-r2c2-site-in-laravel.md)
18. [cut-edge-over-to-laravel](cut-edge-over-to-laravel.md)
19. [remove-convex-backend](remove-convex-backend.md)
20. [build-conversation-first-loft](build-conversation-first-loft.md)
21. [add-loft-background-jobs](add-loft-background-jobs.md)

Done when production runs on Laravel Rust, `packages/backend` is gone, and the Loft works the way the design spec describes, conversation included.

Supersedes: [clean-up-convex-schema](clean-up-convex-schema.md)
