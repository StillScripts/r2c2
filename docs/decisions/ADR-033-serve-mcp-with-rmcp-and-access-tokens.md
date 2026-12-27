# ADR-033: Serve MCP with rmcp and personal access tokens

## Status

Accepted

## Date

2026-12-05

## Context

[ADR-032](ADR-032-run-the-loft-through-mcp-not-built-in-ai.md) makes the MCP server the way people work on their sites, so it needs a home in `apps/server` and a way to know who is calling. Laravel for Rust has no MCP support. Assistants can't use the Loft's session cookie: Claude Code and other developer tools send a header you give them, while claude.ai and ChatGPT connectors expect OAuth 2.1 with dynamic client registration.

## Decision

- **Transport:** the official Rust SDK, [`rmcp`](https://crates.io/crates/rmcp), serves streamable HTTP at `/api/mcp`. A Laravel handler passes the request to rmcp's tower service, so routing, middleware and errors stay Laravel's.
- **Stateless:** no MCP sessions (`NeverSessionManager`, JSON responses). Each request carries its token and stands alone, so any server instance can answer it, and nothing is kept between requests.
- **Auth:** a personal access token, made and revoked on Home, sent as `Authorization: Bearer loft_…`. Only its SHA-256 hash is stored. A `RequestGuard` (`AccessTokens`) turns it into the user, so tools act as that user and go through the same checks as the Loft.
- **Context:** rmcp runs tools on its own tasks, which start without Laravel's context. The handler captures the request's context with the user (`Caller`), and the server's `call_tool` runs every tool inside that context, handing it the user as `Extension<User>`. Tools return `ToolError` for failures, which logs them and gives the assistant a message without our internals.

## Alternatives Considered

### Write the MCP protocol by hand

- Pros: no new dependency, and no task-context hand-off.
- Cons: the protocol is still changing (versions, negotiation, streaming), and keeping up is the SDK's job.
- Rejected: rmcp fits behind a Laravel route with little glue.

### OAuth first

- Pros: works with claude.ai and ChatGPT connectors from day one.
- Cons: the app would have to be an authorization server (discovery, dynamic client registration, consent), which Laravel for Rust doesn't provide, before a single tool exists.
- Deferred: tokens prove the tools now. OAuth came later, beside the tokens and in the same guard ([ADR-046](ADR-046-authorize-assistants-with-our-own-oauth-server.md)).

### MCP sessions

- Pros: the default in rmcp, and lets the server push messages mid-session.
- Cons: sessions live in one process's memory, which breaks with more than one instance, and the tools so far are plain request and response.
- Rejected: stateless is simpler and newer protocol versions drop sessions anyway.

## Consequences

- Claude Code connects with `claude mcp add --transport http loft <url>/api/mcp --header "Authorization: Bearer <token>"`, which Home shows when a token is made.
- rmcp's own `Host` check is off: Laravel's `TrustHosts` middleware already checks the Host header against `APP_URL` for the whole app. The 401's `WWW-Authenticate` header points to OAuth discovery ([ADR-046](ADR-046-authorize-assistants-with-our-own-oauth-server.md)).
- A token's `last_used_at` is written at most once a minute, since every MCP message is its own request.

## Related

- [ADR-032](ADR-032-run-the-loft-through-mcp-not-built-in-ai.md): run the Loft through MCP, not built-in AI
- Tasks: `add-mcp-endpoint-with-access-tokens`, `add-mcp-server`
