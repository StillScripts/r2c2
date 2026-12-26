---
title: Add OAuth to the MCP server
created: 2026-10-24
plan: docs/plans/add-mcp-server.md
---

The MCP server is how people work on their sites ([ADR-032](../../docs/decisions/ADR-032-run-the-loft-through-mcp-not-built-in-ai.md)). The endpoint and personal access tokens landed in [add-mcp-endpoint-with-access-tokens](../done/add-mcp-endpoint-with-access-tokens.md) ([ADR-033](../../docs/decisions/ADR-033-serve-mcp-with-rmcp-and-access-tokens.md)), which covers Claude Code. What's left is OAuth 2.1 with dynamic client registration beside the tokens, so claude.ai and ChatGPT connectors can connect, plus the `WWW-Authenticate` header that points them to it.

Later, once Claude Code is working well end to end. The tools themselves are their own tasks, such as [add-page-drafts-and-mcp-tools](../done/add-page-drafts-and-mcp-tools.md).

Related: [SPEC §11](../../SPEC.md#11-later-specs-outlines)
