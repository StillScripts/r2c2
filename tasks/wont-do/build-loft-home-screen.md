---
title: Build the Loft home screen
created: 2026-10-28
---

**Won't do (2026-12-05):** "Lately", suggestion chips and the summary were built around the conversation ([ADR-032](../../docs/decisions/ADR-032-run-the-loft-through-mcp-not-built-in-ai.md)). Home lists your sites and connects an assistant; [add-site-pages-view](../someday/add-site-pages-view.md) shows a site's pages.

The screen you land on ([Loft design spec](../../docs/design/loft.md), §8 A): a greeting by time of day and a one-line summary of what happened since your last visit, the big talk-or-type input (hidden until the conversation ships) with live suggestion chips, then "Lately" and your sites. Build it on Inertia and Laravel, not Convex.

- "Lately" reads from `releases` (published, rolled back, taken offline), page creations and drafts waiting, and new enquiries grouped by form, with no actor and no tool names. Settings changes from `audit_logs` stay out, as the design spec says.
- "Since your last visit" needs `users.last_seen_at` (or a `visits` table), and "drafts waiting" needs `pages.draft_changed_at`.
- PR #49 built this screen on Convex. Its wording, summary and chip rules (`apps/loft/src/lib/home.ts`, with tests) and its plan are the reference to port.

Done when Home shows real activity for r2c2 ("2 new enquiries", "Published /pricing").

Part of [Replace Convex with Laravel Rust](../someday/replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Depends on: build-loft-shell-on-inertia, build-loft-html-escape-hatch.

Related: [Loft design spec §8](../../docs/design/loft.md#8-screens), [§9](../../docs/design/loft.md#9-behaviour)
