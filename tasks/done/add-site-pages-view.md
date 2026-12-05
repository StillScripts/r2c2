---
title: Show a site's pages in the Loft
created: 2026-12-05
completed: 2026-12-06
---

Clicking a site on Home opens its pages: a glass list in the style of Home, not a plain table, with each page's title, path and whether it's a draft or live, and when it last changed. Read-only: assistants make and change pages ([ADR-032](../../docs/decisions/ADR-032-run-the-loft-through-mcp-not-built-in-ai.md)). An empty site points back to asking the assistant for a page. A non-member gets a 404. It should work at phone widths.

Done when a page an assistant creates shows up under its site, with a feature test for the list and for a non-member.

Part of [Replace Convex with Laravel Rust](../someday/replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Depends on: add-page-drafts-and-mcp-tools.
