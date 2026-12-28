---
title: Add an MCP endpoint with access tokens
created: 2026-12-05
completed: 2026-12-05
---

The first slice of the MCP server, and a spike for the parts every later tool depends on: an MCP endpoint inside `apps/server` built on `rmcp` (the official Rust SDK) over streamable HTTP, authenticated by a personal access token that a signed-in user creates, and can revoke, on Home. One tool, `list_sites`, lists the sites the token's user belongs to. Record the transport and auth choice as an ADR. OAuth for claude.ai and ChatGPT connectors comes later, in [add-mcp-server](../waiting-on/add-mcp-server.md).

Done when Claude Code, connected with a token from Home, can call `list_sites` and gets back only that user's sites, with feature tests for the endpoint and the tokens.

Related: [ADR-032](../../docs/decisions/ADR-032-run-the-loft-through-mcp-not-built-in-ai.md), [ADR-033](../../docs/decisions/ADR-033-serve-mcp-with-rmcp-and-access-tokens.md)
