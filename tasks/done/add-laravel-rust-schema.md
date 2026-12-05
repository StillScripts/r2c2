---
title: Add the Laravel Rust schema and models
created: 2026-12-04
completed: 2026-12-05
---

Migrations, models, relationships and factories for every table in the spec's section 6, with the plan's amendments: the `form_page` pivot, `stylesheets`, `restrict_on_delete` on `releases.page_version_id`, `text` referrer. Slug hooks with one collision rule for sites and pages, and the same-site rules in 6.14 enforced by composite keys or model methods.

Done when the spec's section 10 holds, and tests show each unique index refuses a duplicate and each cascade or null-on-delete behaves.

Part of [Replace Convex with Laravel Rust](../someday/replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Depends on: scaffold-laravel-rust-server. Read: [spec §3–6, §10](../../docs/laravel-rust-spec.md#6-models-and-migrations).
