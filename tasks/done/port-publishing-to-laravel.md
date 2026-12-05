---
title: Port publishing to Laravel
created: 2026-12-04
plan: docs/plans/port-publishing-to-laravel.md
completed: 2026-12-06
---

Publish, rollback and unpublish as services in one transaction each, with the edge behind a trait and a fake in tests. Publish writes the version, stylesheet, release, live pointer, form registry and revision together. No claim tables. Saving drafts and the check came first, in [add-page-drafts-and-mcp-tools](./add-page-drafts-and-mcp-tools.md).

Expose them as MCP tools (`publish_page`, `rollback_page`, `unpublish_page`) and show each page's history in [the site's pages view](./add-site-pages-view.md). Decide first whether an assistant may publish on its own, or only ask for a publish the user approves in the Loft, and record it as an ADR.

`update_page` can move a live page to a new path, and `live` then shows at the new path while the edge still serves the last release at the old one. Decide whether a move takes effect at the next publish (retiring the old path's key then) or straight away, and whether `live` means published at the current path.

Done when tests show: republishing identical HTML reuses the version and appends a release; a form with different fields on another live page fails the publish and changes nothing; the same form on two pages publishes; unpublish retires forms only no other live page declares.

Part of [Replace Convex with Laravel Rust](../someday/replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Depends on: add-page-drafts-and-mcp-tools. Read: [spec §8.2–8.3](../../docs/laravel-rust-spec.md#8-behaviour).
