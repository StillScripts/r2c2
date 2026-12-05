---
title: Build the Loft's site menu
created: 2026-12-04
---

**Won't do (2026-12-05):** replaced by [add-site-pages-view](../someday/add-site-pages-view.md), read-only pages for a site. Enquiries, the theme and domains come to the Loft or to MCP tools as their own tasks ([ADR-032](../../docs/decisions/ADR-032-run-the-loft-through-mcp-not-built-in-ai.md)).

The site switcher in the header ([Loft design spec](../../docs/design/loft.md), §6) opens a menu for the chosen site, and each item opens a quiet glass panel rather than a dashboard: pages (each opens "Open the HTML"), enquiries (newest first, unhandled marked, mark handled), the theme (`draft_css` with its checks), and domains and launch (add and verify a domain, choose the primary, launch the site). Members stay as staff commands for now; the design spec leaves team members until later.

Done when the r2c2 site can be launched on its domain and its enquiries read and handled from the menu.

Part of [Replace Convex with Laravel Rust](../someday/replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Depends on: build-loft-shell-on-inertia, port-edge-sync-to-laravel, port-enquiry-intake-to-laravel.
