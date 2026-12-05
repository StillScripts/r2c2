# ADR-026: Rebuild the Loft on Inertia and React

## Status

Accepted

## Date

2026-12-04

## Context

The Loft (`apps/loft`) is TanStack Start on Cloudflare Workers, and reads and writes Convex through React Query hooks. With the backend moving to Laravel Rust (ADR-023), the Loft needs a new data layer. New Laravel Rust apps come with Inertia, React, TypeScript, Tailwind and Vite+: handlers render a React page with props (`inertia::render("Sites/Show", props! { site })`), and form validation errors come back to the page without a client-side API layer.

## Decision

Build a new Loft as Inertia pages inside `apps/server` (`resources/js/pages/`), following the [Loft design spec](../design/loft.md) rather than today's screens: a conversation-first Loft with the views shell, Home, result cards, and "Open the HTML" as the way out. Today's screens aren't ported. `packages/ui`'s glass tokens and the view SVGs carry over as assets. Retire `apps/loft` at the cutover. Authenticate with the framework's session guard and authorise with policies in the handlers.

## Alternatives Considered

### Keep the TanStack Loft and add a JSON API

- Pros: the existing screens keep working; one screen ports at a time
- Cons: two apps and two auth stacks, plus an API layer and client caching to maintain
- Rejected: more moving parts for the same screens

### Server-rendered templates (minijinja)

- Pros: no frontend build
- Cons: the editor needs live preview and checks as you type, which want React
- Rejected: the editor is the heart of the Loft

## Consequences

- One app holds the Loft and the backend, deployed together (ADR-025).
- The editor's live checks become a check route the page calls while typing (spec amendments in the plan).
- No screen is built twice: the design spec's screens are built once, on the new stack. `packages/ui` and the view art carry over; TanStack routing, queries, the Convex hooks and today's screen components don't.
- Open PR #49 (Home on Convex) isn't merged as is. Its wording and chip rules are the reference for the new Home.
- Inertia SSR is optional (`INERTIA_SSR`, a Node process). The Loft sits behind sign-in, so it can start without SSR.
- The starter's npm scripts need to fit the pnpm workspace and Vite+ (ADR-030).

## Related

- Plan: [Replace Convex with Laravel Rust](../plans/replace-convex-with-laravel-rust.md)
- Design: [The Loft design spec](../design/loft.md)
- Related: [ADR-010](ADR-010-host-the-loft-on-cloudflare-workers.md), [ADR-017](ADR-017-call-loft-scenes-views.md)
