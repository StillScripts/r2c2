---
title: Seed the r2c2 site in Laravel
created: 2026-12-04
completed: 2026-12-06
---

The app has no users or data to import, so production starts from a seeder. Create the r2c2 marketing site from `sites/r2c2` (its theme and pages), its built-in domain and the first owner through the staff commands, then publish it so the edge holds it under the new site ID. Replaces `packages/backend/convex/seed.ts`.

Done when a fresh production database plus the seeder and one publish gives a site the local Worker serves.

Part of [Replace Convex with Laravel Rust](replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Depends on: deploy-laravel-to-production, port-auth-and-access-to-laravel, port-publishing-to-laravel.

Also, from the owner (2026-12-06): R2C2 now stands for **Rust + React, Cloudflare + Claude** (or Copilot, ChatGPT, Cursor: any C will do). Rust and React are the Loft, Cloudflare is the edge, and Claude is the way in, over MCP. Retell the stack in the marketing site, the README and the taglines, ahead of `remove-convex-backend`.
