---
title: Add a create_site MCP tool and list sites on Home
created: 2026-12-05
completed: 2026-12-05
---

The first MCP tool that changes something: `create_site` makes a site from a name, with the caller as its owner, and returns it as `list_sites` does. Home lists the user's sites, so a site made from an assistant shows up there, with an empty state that points to connecting one.

Done when Claude Code, connected with a token from Home, can create a site and it appears on Home, with feature tests for the tool (including a missing or blank name) and for the list.

Related: [ADR-032](../../docs/decisions/ADR-032-run-the-loft-through-mcp-not-built-in-ai.md), [ADR-033](../../docs/decisions/ADR-033-serve-mcp-with-rmcp-and-access-tokens.md), [add-mcp-server](../waiting-on/add-mcp-server.md)
