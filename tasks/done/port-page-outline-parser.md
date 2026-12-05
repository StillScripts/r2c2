---
title: Port the page outline parser to Rust
created: 2026-12-04
completed: 2026-12-05
---

`PageOutline::parse` and `changes_since` as a pure module on `scraper`/`html5ever`, with no framework dependency. Match `packages/html/src/forms.ts` exactly: `<site-form name>`, `FORM_NAME`, ignored input types, default `text`, tag name as type for `textarea` and `select`, `required` and `maxlength`. Return every problem with a user-facing message.

Done when fixtures copied from `packages/html` tests and every page in `sites/r2c2` give the same forms as the TypeScript extractor.

Part of [Replace Convex with Laravel Rust](../someday/replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Depends on: scaffold-laravel-rust-server. Read: [spec §6.6, §7](../../docs/laravel-rust-spec.md#7-parsing-the-centre-of-the-app), plan's Spec review items 2 and 3.
