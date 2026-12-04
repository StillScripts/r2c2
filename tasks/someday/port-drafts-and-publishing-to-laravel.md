---
title: Port drafts and publishing to Laravel
created: 2026-12-04
---

Save, publish, rollback and unpublish as services in one transaction each, with the edge behind a trait and a fake in tests. Save returns errors and warnings and assigns element IDs. A check route returns the same issues and preview HTML without saving, for the editor (replaces `preview.ts`). Publish writes the version, stylesheet, release, live pointer, form registry and revision together. No claim tables.

Done when tests show: republishing identical HTML reuses the version and appends a release; a form with different fields on another live page fails the publish and changes nothing; the same form on two pages publishes; unpublish retires forms only no other live page declares.

Part of [Replace Convex with Laravel Rust](replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Depends on: add-laravel-rust-schema, port-sanitiser-and-element-ids, add-theme-and-stylesheet-snapshots. Read: [spec §8.1–8.3](../../docs/laravel-rust-spec.md#8-behaviour).
