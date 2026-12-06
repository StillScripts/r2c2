---
title: Wire the server app into Vite+ and CI
created: 2026-12-05
plan: docs/plans/replace-convex-with-laravel-rust.md
completed: 2026-12-06
---

End [ADR-031](../../docs/decisions/ADR-031-isolate-server-until-cutover.md)'s isolation once `apps/server` is ready to replace Convex. `vp check` and `vp test` are Vite+ built-ins that can't run cargo, so add `rust:check` (`cargo fmt --check` and clippy) and `rust:test` scripts in `apps/server`, run with `vp run --filter server <script>`. Format staged `.rs` files in the pre-commit hook. CI already runs the Rust checks in `.github/workflows/server.yml` ([ADR-035](../../docs/decisions/ADR-035-run-server-checks-in-ci-before-cutover.md)). Point the root AGENTS.md at the app's own agent docs and the two scripts. Then delete the installer's unused `apps/server/.github/` and mark ADR-031 `Deprecated`.

Done when a Rust formatting, lint or test failure fails `vp run --filter server rust:check` or `rust:test`, and the root AGENTS.md says when to run them.

Part of [Replace Convex with Laravel Rust](replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)), phase 5, before `deploy-laravel-to-production`. Depends on: scaffold-laravel-rust-server.

Related: [ADR-040](../../docs/decisions/ADR-040-run-rust-checks-through-vp-run.md)
