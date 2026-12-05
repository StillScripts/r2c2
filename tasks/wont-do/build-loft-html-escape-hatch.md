---
title: Build the Loft's Open the HTML screen
created: 2026-12-04
---

**Won't do (2026-12-05):** assistants create and edit pages through the MCP page tools ([add-page-drafts-and-mcp-tools](../someday/add-page-drafts-and-mcp-tools.md)), and the Loft only shows them ([ADR-032](../../docs/decisions/ADR-032-run-the-loft-through-mcp-not-built-in-ai.md)). An HTML editor can come back if people need one.

The way out of the conversation ([Loft design spec](../../docs/design/loft.md), §1 and §7): "Open the HTML" from a result card or the site menu opens a page's draft in an HTML editor with live checks (errors and warnings as you type) and a preview. From there: create a page, publish through the publish sheet (the lamp Publish button, "It goes live within a minute, and you can roll it back"), and see the page's history from `releases`, labelled with `changes_since`, with rollback and unpublish. Drafts save as you go; there's no Save step.

Done when a page can be created, edited, published, rolled back and unpublished without the conversation.

Part of [Replace Convex with Laravel Rust](../someday/replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Depends on: build-loft-shell-on-inertia, port-edge-sync-to-laravel.
