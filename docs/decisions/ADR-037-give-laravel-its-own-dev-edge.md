# ADR-037: Give Laravel its own dev edge

## Status

Accepted. Since `remove-convex-backend`, Laravel's dev edge is the only one: it's the edge's `dev` environment, and the Convex dev bucket and namespace are unused.

## Date

2026-12-06

## Context

Until cutover, two backends run side by side: Convex and the Laravel server ([ADR-031](ADR-031-isolate-server-until-cutover.md)). In development, the Convex deployment writes host entries to the `R2C2_ROUTES_DEV` KV namespace and files to the `r2c2-dev` bucket, and the local Worker reads both (`wrangler dev --env dev`).

Laravel now syncs the same kind of state. If it wrote to the same namespace, a Laravel site would replace a Convex dev site's `host:` entry whenever they share a slug, such as `r2c2`. Site IDs differ between the two backends, so that entry would then point at files the other backend never wrote.

## Decision

In development, Laravel syncs to its own R2 bucket, `r2c2-laravel-dev`, and its own KV namespace, `R2C2_ROUTES_LARAVEL_DEV`.

- `apps/edge/wrangler.jsonc` has an `env.laravel` with remote bindings to both. `vp run --filter edge dev:laravel` serves them locally.
- The R2 API token in `apps/server/.env` is scoped to `r2c2-laravel-dev` alone.
- Production gets its own bucket and namespace in `deploy-laravel-to-production`, and the Worker switches over in `cut-edge-over-to-laravel`.

## Alternatives Considered

### Share Convex dev's namespace and bucket

- Pros: nothing new to create, and one local Worker serves both.
- Cons: same-slug sites overwrite each other's host entries.
- Rejected.

### Own namespace, shared `r2c2-dev` bucket

- Pros: no new bucket or R2 token. R2 keys can't clash, because Laravel's site IDs are numbers and Convex's aren't.
- Cons: the two backends' files mix in one bucket, and a token that can write one can write the other.
- Rejected: keeping them apart until Convex is removed costs one bucket.

## Consequences

- A developer picks which backend the local Worker serves: `dev` for Convex, `dev:laravel` for Laravel.
- Removing Convex (`remove-convex-backend`) can delete `r2c2-dev`, `R2C2_ROUTES_DEV` and the `dev` environment without touching Laravel.

## Related

- [Plan: Port edge sync to Laravel](../plans/port-edge-sync-to-laravel.md)
- [ADR-031](ADR-031-isolate-server-until-cutover.md): isolate the server until cutover
- [ADR-038](ADR-038-sync-each-site-whole-from-one-job.md): sync each site whole from one job
