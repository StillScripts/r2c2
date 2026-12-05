---
title: Port the sanitiser and element IDs to Rust
created: 2026-12-04
completed: 2026-12-05
---

Port the rest of `packages/html` that save and publish need: the allowlist sanitiser (refusing a page it would change), ADR-005's `data-r2c2-id` assignment on save, the house-rule checks with errors and warnings, and the release rewrites in `release.ts` (canonical URL, CSS link, elements script, Turnstile, honeypot and site key checks), using `ammonia` and `lol_html`.

Done when the parity fixtures produce the same sanitise decisions, IDs, issues and release HTML as the TypeScript pipeline.

Part of [Replace Convex with Laravel Rust](../someday/replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Depends on: port-page-outline-parser, decide-laravel-rust-architecture (the house rules check classes with Tailwind).

Related: [ADR-004](../../docs/decisions/ADR-004-html-pipeline-libraries.md), [ADR-005](../../docs/decisions/ADR-005-persist-random-element-ids.md)
