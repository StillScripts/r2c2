# ADR-036: Let assistants publish without approval

## Status

Accepted

## Date

2026-12-06

## Context

[ADR-032](ADR-032-run-the-loft-through-mcp-not-built-in-ai.md) makes an assistant connected over MCP the way people make and change their sites. The Loft only shows sites and pages; it has no buttons that change anything. Publishing puts a page in front of the public, so the question was whether an assistant may publish on its own or only file a request that a person approves in the Loft.

## Decision

An assistant holding an owner's or an editor's access token ([ADR-033](ADR-033-serve-mcp-with-rmcp-and-access-tokens.md)) may publish, roll back and unpublish pages straight away through `publish_page`, `rollback_page` and `unpublish_page`. These tools follow the same membership rule as saving drafts: owners and editors may use them (spec 8.6).

The safety net is history, not a gate:

- Every move of a page's live pointer is a `releases` row naming the user whose token made it.
- Versions are never deleted, so any earlier version can be put back with `rollback_page`.
- The server's instructions tell the assistant to publish only when the user has asked for it or agreed to it.

## Alternatives Considered

### The assistant asks, a person approves in the Loft

- Pros: nothing goes public without a click from a person.
- Cons: it needs a publish requests table, approve and reject actions, and the Loft's first write UI. It also adds a round trip to every change the user already asked their assistant for.
- Rejected: the user already directs the assistant in the conversation, and rollback undoes a mistake in one call.

### A publish permission on each token

- Pros: a user could hand out a token that drafts but can't publish.
- Cons: it adds a column, a way to set it and an error path, before anyone needs it.
- Deferred: it can be added later without changing the tools.

## Consequences

- An assistant can take a site from nothing to live in one conversation.
- A leaked token can publish. Tokens are already revocable on Home, and every release records whose token made it.
- A release records the user, not which of their tokens made it. That can be added if it's ever needed.

## Related

- [Plan: Port publishing to Laravel](../plans/port-publishing-to-laravel.md)
- [Plan: Replace Convex with Laravel Rust](../plans/replace-convex-with-laravel-rust.md)
- [ADR-032](ADR-032-run-the-loft-through-mcp-not-built-in-ai.md): run the Loft through MCP, not built-in AI
- [ADR-033](ADR-033-serve-mcp-with-rmcp-and-access-tokens.md): serve MCP with rmcp and access tokens
