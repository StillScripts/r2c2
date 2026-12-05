---
title: Add page drafts and the MCP page tools
created: 2026-12-05
plan: docs/plans/add-page-drafts-and-mcp-tools.md
completed: 2026-12-05
---

The save half of drafts and publishing, and the tools an assistant uses to make pages. A draft service saves a page's HTML in one transaction: it runs the house rules against the site's theme, refuses the save on errors and returns warnings, assigns element IDs (ADR-005), and fills the title and description from the page's metadata. MCP tools on top: `list_pages`, `get_page` (draft HTML, path, live or not), `create_page`, `update_page` and `check_page` (the same problems with line numbers, without saving). Each checks that the caller belongs to the site. Problems come back as `isError` results the assistant can fix and retry.

Done when Claude Code, connected with a token from Home, can create a page on a site it made, fix a problem the checks report, and read the saved draft back with its element IDs, with feature tests for each tool, a non-member being refused, and a draft with errors being refused.

Part of [Replace Convex with Laravel Rust](replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Depends on: add-create-site-mcp-tool. Read: [spec §8.1](../../docs/laravel-rust-spec.md#8-behaviour), SPEC.md §12.

Related: [ADR-032](../../docs/decisions/ADR-032-run-the-loft-through-mcp-not-built-in-ai.md), [ADR-033](../../docs/decisions/ADR-033-serve-mcp-with-rmcp-and-access-tokens.md)
