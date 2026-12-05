---
title: Scaffold the Laravel Rust server app
created: 2026-12-04
---

Create `apps/server` with the official installer and keep its shipped agent docs. Use SQLite (the `database-sqlite` feature) everywhere, `vp run` tasks that wrap the Rust build, check and test so `vp check` and `vp test` still cover everything, and a CI job with the Rust toolchain and cache. Point AGENTS.md at the app's own agent instructions.

Done when a fresh clone can run the server, migrate an empty database and pass CI.

Part of [Replace Convex with Laravel Rust](replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Depends on: decide-laravel-rust-architecture.

For now `apps/server` stays isolated: run it with `cargo` and its own scripts, and leave the `vp run` wrappers and the root AGENTS.md link until the user is ready.
