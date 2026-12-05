---
title: Add an MCP server
created: 2026-10-24
---

Add a `/mcp` route on the Loft that calls the same Convex functions as the Loft, with OAuth through Better Auth's MCP plugin.

Blocked until `@convex-dev/better-auth` supports Better Auth 1.7.

Related: [SPEC §11](../../SPEC.md#11-later-specs-outlines)

Moved to the main path by [ADR-032](../../docs/decisions/ADR-032-run-the-loft-through-mcp-not-built-in-ai.md): the MCP server is how people work on their sites. Build it on `apps/server` rather than Convex.
