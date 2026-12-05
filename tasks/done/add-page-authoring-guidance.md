---
title: Teach assistants to write R2C2 pages
created: 2026-12-05
plan: docs/plans/add-page-authoring-guidance.md
completed: 2026-12-06
---

An assistant only writes good pages if it knows the rules before it starts. Give it them through MCP: server instructions with the house rules (SPEC.md §12) and how a page is shaped (one document per page, `<site-form>` for forms, the site's component classes over long utility strings), plus tools to read and change the theme: `get_theme` (the CSS, its component classes and tokens) and `update_theme` (checked like the Loft checks it). Use `sites/r2c2` as the worked example of a theme and a page. Start small, then improve it from real sessions in Claude Code.

Done when, starting from a new site, Claude Code sets up a theme and writes a home page that passes the checks on its first or second try.

Part of [Replace Convex with Laravel Rust](../someday/replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Depends on: add-page-drafts-and-mcp-tools.

Related: [ADR-032](../../docs/decisions/ADR-032-run-the-loft-through-mcp-not-built-in-ai.md), [ADR-018](../../docs/decisions/ADR-018-start-sites-from-tailwind-defaults.md), [ADR-027](../../docs/decisions/ADR-027-compile-tailwind-through-node.md)
