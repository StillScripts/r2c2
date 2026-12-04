---
title: Replace Convex with Laravel Rust
created: 2026-12-04
plan: docs/plans/replace-convex-with-laravel-rust.md
---

Epic. The app never launched, so there's no data to migrate. Rebuild the backend as a Laravel Rust app with a relational schema, alongside Convex, then move the Loft (on Inertia) and the edge Worker onto it and delete Convex. The design is the [Laravel Rust spec](../../docs/laravel-rust-spec.md); the plan reviews it against today's app, amends it, and lists the tasks below in order.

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
13. [port-page-editor-to-inertia](port-page-editor-to-inertia.md)
14. [port-site-settings-to-inertia](port-site-settings-to-inertia.md)
15. [port-enquiries-inbox-to-inertia](port-enquiries-inbox-to-inertia.md)
16. [deploy-laravel-to-production](deploy-laravel-to-production.md)
17. [seed-r2c2-site-in-laravel](seed-r2c2-site-in-laravel.md)
18. [cut-edge-over-to-laravel](cut-edge-over-to-laravel.md)
19. [remove-convex-backend](remove-convex-backend.md)

Done when production runs on Laravel Rust and `packages/backend` is gone.

Supersedes: [clean-up-convex-schema](clean-up-convex-schema.md)
