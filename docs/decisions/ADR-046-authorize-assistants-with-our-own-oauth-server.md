# ADR-046: Authorize assistants with our own OAuth server

## Status

Accepted

## Date

2026-12-27

## Context

[ADR-033](ADR-033-serve-mcp-with-rmcp-and-access-tokens.md) gave the MCP server personal access tokens and put OAuth off. claude.ai and ChatGPT can't send a token someone pastes: they need an OAuth 2.1 authorization server, and Laravel for Rust has none.

The MCP specification changed in the meantime. Its 2026-07-28 release deprecates dynamic client registration in favour of client ID metadata documents: an assistant's `client_id` is an HTTPS address that serves its name and redirect addresses. Claude, Claude Code and ChatGPT each publish one.

## Decision

**The app is a small authorization server for its own MCP endpoint, for a fixed list of assistants.**

- **Known clients.** Claude, Claude Code and ChatGPT are constants in `src/oauth.rs`, with their metadata addresses and redirects. Nothing is fetched, and any other client is refused and logged.
- **One scope.** `loft` means working on your sites as you, which is what a personal access token does.
- **Consent every time.** The page names the assistant, the account and where the browser goes next. It warns when that's an app on the same computer, because any program there can claim to be Claude Code.
- **Tokens are random and stored as hashes**, so Disconnect works at once. Access lasts an hour. A refresh token lasts 60 days and is replaced on every use. It can be used once more within 30 seconds, for an assistant that never got the answer. Any other reuse ends the connection.
- **Codes** last a minute and work once. Using one twice ends the connection it made.
- **A password reset disconnects every assistant.** Personal access tokens stay.
- **Personal access tokens stay** for tools that can't sign in, checked by the same guard.

The code is ours: the rules in `src/oauth.rs`, the codes and connections as models, and four small handlers.

## Alternatives Considered

### Dynamic client registration

- Pros: any assistant can connect without a release
- Cons: deprecated, and a public endpoint that writes to our database for anyone
- Rejected: the assistants we want don't need it

### Fetching metadata documents

- Pros: what the specification intends, and new assistants just work
- Cons: the server requests addresses strangers choose, and a stranger's app can ask for access under any name
- Rejected for now: it looks up three answers we already know

### `laravel-rust-mcp-oauth` 0.5

- Pros: covers most of this design, for our framework
- Cons: needs Laravel for Rust 0.5 when we're on 0.3, is marked alpha, and adds registration, fetching and its own consent template
- Rejected: worth another look after a framework upgrade

### `oauth-provider` 0.1

- Pros: careful code with no web framework or database of its own, and a conformance suite for storage
- Cons: a month old. It supports client secrets, registration and introspection, which we'd have to turn off or leave unused. Its storage trait needs about 20 methods, more code than our whole flow, and any reuse of a refresh token disconnects, even a retry
- Rejected: we'd write as much code and still depend on it. Its storage tests shaped ours

### A hosted identity service

- Pros: what OpenAI recommends, and less security code to own
- Cons: accounts live here, so sign-in would have to move or be bridged, and it costs money
- Rejected: the owner is happy for us to own this

### Signed tokens (JWT)

- Pros: no database lookup
- Cons: can't be ended at once
- Rejected: Disconnect has to work straight away

## Consequences

- A new assistant, or one that changes its addresses, needs a code change. The refused address is in the logs, and a personal access token works meanwhile.
- We own security code. Each refusal has a test in `tests/oauth.rs`, and `mcp:smoke` races codes and refresh tokens against a real server.
- An assistant that loses our answer twice in a row, or takes longer than 30 seconds to retry, has to connect again.
- Cloudflare can block the assistants' servers. `docs/deploy.md` says where to look.

## Related

- [ADR-033](ADR-033-serve-mcp-with-rmcp-and-access-tokens.md): personal access tokens, and the MCP server itself
- Plan: [add-mcp-server](../plans/add-mcp-server.md)
