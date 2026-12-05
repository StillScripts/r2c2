---
title: Wire the server app into Vite+ and CI
created: 2026-12-05
plan: docs/plans/replace-convex-with-laravel-rust.md
---

End [ADR-031](../../docs/decisions/ADR-031-isolate-server-until-cutover.md)'s isolation once `apps/server` is ready to replace Convex. Add `vp run` tasks in `apps/server` for `cargo fmt --check`, clippy and `cargo test`, so `vp check` and `vp test` cover the Rust code. CI already runs the Rust checks in `.github/workflows/server.yml` ([ADR-035](../../docs/decisions/ADR-035-run-server-checks-in-ci-before-cutover.md)); fold it into the main workflow if that's simpler once `vp` covers Rust. Point the root AGENTS.md at the app's own agent docs. Then delete the installer's unused `apps/server/.github/` and mark ADR-031 `Deprecated`.

Done when a Rust formatting, lint or test failure fails `vp check` and `vp test`.

Part of [Replace Convex with Laravel Rust](replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)), phase 4, before `deploy-laravel-to-production`. Depends on: scaffold-laravel-rust-server.
