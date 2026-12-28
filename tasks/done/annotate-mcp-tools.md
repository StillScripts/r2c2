---
title: Mark MCP tools as read-only or destructive
created: 2026-12-27
completed: 2026-12-28
---

None of the MCP server's tools say whether they only read or can destroy something (`readOnlyHint` and `destructiveHint`). Claude and ChatGPT use those to decide when to ask first, and more people can connect them now that they sign in ([ADR-046](../../docs/decisions/ADR-046-authorize-assistants-with-our-own-oauth-server.md)).

Done when: every tool in `apps/server/src/mcp.rs` has the hints that fit, and a test fails for a new tool without them.
