---
title: Build the Loft shell on Inertia
created: 2026-12-04
---

**Won't do (2026-12-05):** the sign-up, sign-in and Home pages already set up Inertia, the glass tokens and the views. The rest (site switcher, jobs pill, window frame) served the conversation-first Loft ([ADR-032](../../docs/decisions/ADR-032-run-the-loft-through-mcp-not-built-in-ai.md)).

Set up Inertia with React in `apps/server` and build the shell from the [Loft design spec](../../docs/design/loft.md), §4–6, not today's screens: the glass tokens and fonts, the Harbour, Coast and Alps views with the window frame, the header (wordmark, site switcher, jobs pill, view and time pill with the avatar), and the view switcher saved in `users.view`. Sign-in comes from add-sign-up-and-sign-in-pages. Reuse what's already built as assets: `packages/ui`'s glass tokens and the view SVGs in `apps/loft/public/views/`.

Done when signing in lands on an empty shell over your chosen view, and switching views cross-fades.

Part of [Replace Convex with Laravel Rust](../someday/replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Depends on: port-auth-and-access-to-laravel.

Related: [ADR-017](../../docs/decisions/ADR-017-call-loft-scenes-views.md), [ADR-026](../../docs/decisions/ADR-026-rebuild-the-loft-on-inertia.md)
