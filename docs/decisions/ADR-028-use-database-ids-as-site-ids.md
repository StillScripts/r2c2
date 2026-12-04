# ADR-028: Use the sites table's integer IDs as site IDs

## Status

Proposed

## Date

2026-12-04

## Context

A site's ID appears in KV routing entries, R2 keys (`sites/<siteId>/...`), cache tags and the signed `x-r2c2-site` header (ADR-008). Today it's the Convex document ID. The new schema gives each site an `i64` primary key from `table.id()`. Nothing is live under the Convex IDs, so changing costs nothing now. Later, it would mean rewriting every R2 object and KV entry.

## Decision

The public site ID is `sites.id`, written in decimal (for example `sites/42/live/about/index.html` and `{ "site": "42", "status": "live" }`). The key layout in `packages/core/src/keys.ts` and the Worker don't change; only the IDs do.

## Alternatives Considered

### Keep the Convex IDs in a `sites.edge_key` column

- Pros: no edge rewrite for existing sites
- Cons: a second identifier forever, and no live sites to protect
- Rejected: nothing to preserve

### A random public ID (UUID or ULID)

- Pros: doesn't reveal how many sites exist; can't be guessed
- Cons: a second key; the ID is already visible in cache tags and not secret
- Rejected: enumeration isn't a concern for public sites

## Consequences

- The edge holds integer site IDs. The Worker treats them as opaque strings, as it does today.
- Supersedes ADR-008 once the cutover ships.

## Related

- Plan: [Replace Convex with Laravel Rust](../plans/replace-convex-with-laravel-rust.md)
- Supersedes: [ADR-008](ADR-008-use-convex-ids-as-site-ids.md)
