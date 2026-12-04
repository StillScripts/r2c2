# ADR-024: Use SQLite as the only database

## Status

Accepted

## Date

2026-12-04

## Context

The Laravel Rust app needs one relational database (ADR-023). The framework supports PostgreSQL, MySQL and SQLite, chosen with a Cargo feature, and new apps default to PostgreSQL. r2c2 is small: a handful of staff edit sites, and visitors never reach the database, because the edge serves pages from R2. The writes are draft saves, publishes and enquiries. Hosting has to be free for now (ADR-025).

The spike ran the whole schema on SQLite, including the follow-up migration that adds foreign keys to existing tables. The framework does that by rebuilding the table.

## Decision

Use SQLite everywhere: development, tests and production. Enable the `database-sqlite` feature, and in production connect with:

```ini
DATABASE_URL=sqlite://storage/app/database.sqlite?mode=rwc&journal_mode=wal&synchronous=normal
```

Back the file up continuously to R2 with Litestream (or an equivalent), so a lost VM loses at most seconds of data. Set `CACHE_STORE=database`, so rate limits, debounced jobs and locks are shared between the app and the queue worker.

## Alternatives Considered

### PostgreSQL

- Pros: the framework's default; row locks; many writers; composite and deferred constraints are routine
- Cons: a second server to run, back up and secure on the VM, or a paid managed service
- Rejected: more operations than this workload needs

### MySQL

- Pros: supported, and managed on Laravel Cloud
- Cons: the same server overhead as PostgreSQL, and DDL isn't transactional, so a failed migration can leave half its changes applied
- Rejected: no advantage here

## Consequences

- One file holds all the data: copying, inspecting and resetting it is simple, and tests get their own copy each through `refresh_database`.
- One writer at a time. The app, the queue worker and the scheduler share the file, so wrap writes that can contend in `db::transaction_with_attempts`. There are no row locks; publish relies on transactions and unique indexes (spec section 8.2).
- Text comparisons are case-sensitive, so hostnames and emails are lowercased before they're stored.
- Laravel Cloud offers only MySQL and PostgreSQL, so production needs a host with a persistent disk (ADR-025).
- Moving to PostgreSQL later is a Cargo feature, a `DATABASE_URL` and a data copy, because migrations are database-neutral.
- Supersedes ADR-007: there is no Convex deployment region to choose.

## Related

- Plan: [Replace Convex with Laravel Rust](../plans/replace-convex-with-laravel-rust.md)
- Supersedes: [ADR-007](ADR-007-run-convex-in-us-east.md)
