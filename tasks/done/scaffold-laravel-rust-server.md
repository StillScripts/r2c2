---
title: Scaffold the Laravel Rust server app
created: 2026-12-04
completed: 2026-12-05
plan: docs/plans/replace-convex-with-laravel-rust.md
---

Create `apps/server` with the official installer and keep its shipped agent docs. Use SQLite (the `database-sqlite` feature) everywhere. The app joins the pnpm workspace, but stays isolated from `vp check`, `vp test`, CI and the root AGENTS.md until cutover ([ADR-031](../../docs/decisions/ADR-031-isolate-server-until-cutover.md)). That wiring is `wire-server-into-vite-plus`.

Done when a fresh clone can run the server, migrate an empty database and pass CI.

Part of [Replace Convex with Laravel Rust](../someday/replace-convex-with-laravel-rust.md). Depends on: decide-laravel-rust-architecture.
