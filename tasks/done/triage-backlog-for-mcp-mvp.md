---
title: Triage the backlog and re-plan around the MCP-first MVP
created: 2026-12-05
completed: 2026-12-05
plan: docs/plans/replace-convex-with-laravel-rust.md
---

ADR-032 moved the product to MCP: people sign in, connect Claude Code, and make sites and pages from there, while the Loft only shows what happened. The backlog and the Convex replacement plan still describe the designed, conversation-first Loft. Add a "won't do" status for tasks that no longer apply, file the backlog against the new direction, and rewrite the plan's phases around the MVP: page drafts and MCP page tools, authoring guidance for assistants, read-only Loft views, publishing, edge sync to the dev bucket, then the rest of the migration.

Done when every someday task is still wanted, rescoped or marked won't do, and the plan's phases list the MVP path in order.

Related: [ADR-032](../../docs/decisions/ADR-032-run-the-loft-through-mcp-not-built-in-ai.md), [ADR-033](../../docs/decisions/ADR-033-serve-mcp-with-rmcp-and-access-tokens.md)
