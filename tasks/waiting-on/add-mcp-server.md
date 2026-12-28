---
title: Add OAuth to the MCP server
created: 2026-10-24
plan: docs/plans/add-mcp-server.md
---

The MCP server is how people work on their sites ([ADR-032](../../docs/decisions/ADR-032-run-the-loft-through-mcp-not-built-in-ai.md)). The endpoint and personal access tokens landed in [add-mcp-endpoint-with-access-tokens](../done/add-mcp-endpoint-with-access-tokens.md) ([ADR-033](../../docs/decisions/ADR-033-serve-mcp-with-rmcp-and-access-tokens.md)), which covers Claude Code. This adds OAuth 2.1 beside the tokens ([ADR-046](../../docs/decisions/ADR-046-authorize-assistants-with-our-own-oauth-server.md)), so claude.ai, ChatGPT and Claude Code connect by signing in. The tools themselves are their own tasks, such as [add-page-drafts-and-mcp-tools](../done/add-page-drafts-and-mcp-tools.md).

Related: [SPEC §11](../../SPEC.md#11-later-specs-outlines)

After merge:

- [ ] In claude.ai, add a custom connector with `https://lofty.page/api/mcp`, press Allow, and ask it to list your sites.
- [ ] Do the same in ChatGPT.
- [ ] Do the same in Claude Code: `claude mcp add --transport http loft https://lofty.page/api/mcp`, then `/mcp`.
- [ ] Disconnect each one on Home, and check it can no longer list your sites.
- [ ] If one can't reach the server, look in Cloudflare's security events for `lofty.page`, and follow [Connecting assistants](../../docs/deploy.md#connecting-assistants).
