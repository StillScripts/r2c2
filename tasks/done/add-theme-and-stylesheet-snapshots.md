---
title: Add theme and stylesheet snapshots
created: 2026-12-04
completed: 2026-12-05
---

Check `sites.draft_css` on save, reporting every problem: `lightningcss` for syntax and Tailwind for `themeProblem`. At publish, snapshot it as a `themes` row and compile each page's CSS with the Tailwind approach the architecture ADR chose, stored as a content-addressed `stylesheets` row and minified with `lightningcss` (pinned).

Done when the r2c2 theme compiles to the same CSS hash as `packages/html/src/css.ts` for each of its pages.

Part of [Replace Convex with Laravel Rust](../someday/replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Depends on: add-laravel-rust-schema, decide-laravel-rust-architecture. Read: [spec §6.5, §7.4](../../docs/laravel-rust-spec.md#74-css), plan's Spec review item 1.

Related: [ADR-018](../../docs/decisions/ADR-018-start-sites-from-tailwind-defaults.md)
