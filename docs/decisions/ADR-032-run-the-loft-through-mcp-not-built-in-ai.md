# ADR-032: Run the Loft through MCP, not built-in AI

## Status

Accepted

## Date

2026-12-05

## Context

The [Loft design spec](../design/loft.md) makes the Loft conversation-first: a Concierge inside the Loft that writes drafts, with MCP and the Connect screen left for later (§11). Building that means choosing a model, paying for its tokens, streaming replies, storing conversations and keeping prompts up to date, all to do what Claude and ChatGPT already do well.

Almost all the work on a site will be people asking an assistant they already use to make or change pages. What R2C2 adds is everything around the HTML: storing sites, pages and versions, checking them against the house rules, publishing them to Cloudflare, and handling forms and enquiries.

## Decision

The Loft has no AI of its own. You sign up, connect your assistant to the R2C2 MCP server, and work from there. The server's tools act as the signed-in user and go through the same checks, drafts and publishing as the Loft. The Loft's own screens are for signing up, connecting an assistant, and seeing and approving what happened: drafts, publishes, history and enquiries.

This moves the Connect screen (spec §11) and `add-mcp-server` from later to the main path, and puts `build-conversation-first-loft` and `add-loft-ai-editing` on hold.

## Alternatives Considered

### Build the Concierge, as the design spec says

- Pros: one place to work, with no setup, and full control over prompts and the result cards.
- Cons: the model bill, streaming and prompt upkeep become ours, and it competes with the assistants people already pay for.
- Rejected: it's a lot of work that isn't the product.

### Both: the Concierge and MCP

- Pros: works for people without an assistant.
- Cons: two ways in to build and keep consistent, before either has users.
- Rejected for now: MCP alone covers the people R2C2 is for. A built-in assistant can come back later as another MCP client.

## Consequences

- The sign-up and sign-in experience matters more, since it's most of what a new user sees of the Loft before connecting an assistant.
- Every action a person can take needs an MCP tool, with error messages an assistant can act on. The house rules' line-numbered messages already work that way.
- The spec's conversation screens (Home's core input, result cards, voice) don't get built as designed. The views, glass and the publish sheet still apply.

## Related

- [ADR-026](ADR-026-rebuild-the-loft-on-inertia.md): rebuild the Loft on Inertia
- Tasks: `add-sign-up-and-sign-in-pages`, `add-mcp-server`, `build-conversation-first-loft`, `add-loft-ai-editing`
