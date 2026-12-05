---
title: Add a CI workflow for the server's Rust checks
created: 2026-12-05
completed: 2026-12-05
---

Run `cargo fmt --check`, clippy and `cargo test` for `apps/server` in a separate GitHub Actions workflow, so its tests (including the parity tests against `packages/html`) stop running only on one machine. Pulled forward from `wire-server-into-vite-plus`, which keeps the `vp run` wrappers and the AGENTS.md link.

Related: [ADR-031](../../docs/decisions/ADR-031-isolate-server-until-cutover.md), [wire-server-into-vite-plus](../someday/wire-server-into-vite-plus.md)
