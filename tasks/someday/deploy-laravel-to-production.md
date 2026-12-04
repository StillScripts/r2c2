---
title: Deploy Laravel Rust to production
created: 2026-12-04
---

Production hosting from the architecture ADR: the app on a persistent disk, SQLite in WAL mode with continuous backups (such as Litestream to R2), a queue worker, secrets (R2, KV, signing, Turnstile, mail) and a GitHub Actions deploy next to the existing one. It runs empty, on a staging hostname, before any import.

Part of [Replace Convex with Laravel Rust](replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Depends on: decide-laravel-rust-architecture, port-edge-sync-to-laravel, port-enquiry-intake-to-laravel.

Related: [ADR-016](../../docs/decisions/ADR-016-deploy-production-from-github-actions.md)
