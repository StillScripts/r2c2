# ADR-023: Rebuild the backend on Laravel Rust

## Status

Accepted

## Date

2026-12-04

## Context

The Convex backend (`packages/backend/convex/`) stores relational data in a document store. Over milestone 1 it gained hand-made locks (`pageClaims`, `appClaims`), string foreign keys to Better Auth users, and publish history that a republish overwrites. The [Laravel Rust spec](../laravel-rust-spec.md) redesigns the schema around foreign keys, immutable snapshots and one transaction per publish.

Laravel for Rust (crate `laravel-rust`) went into beta on 1 December 2026. It is built on Axum and Tokio and brings migrations, models with relationships, queues, mail, auth, policies and an Inertia starter. The spike on 2026-12-04 compiled the spec's models and migrations unchanged against version 0.2.0 and ran them on SQLite (spec section 11). Rust also has browser-grade HTML tooling (`html5ever`, `lol_html`, `ammonia`) for the parsing at the centre of the app.

The app has never launched, so there are no users or data to migrate.

## Decision

Rebuild the backend as a Laravel Rust app in `apps/server`, following the spec as amended by the plan. Build it alongside Convex, cut the edge and the Loft over to it, then delete `packages/backend`, Convex and Better Auth.

This overturns SPEC.md §2's "TypeScript everywhere. No Rust." for the backend and the Loft's server. The edge Worker, `packages/core`, `packages/elements` and the Loft's frontend stay TypeScript.

Staff sign-in stays email and password, as ADR-009 decided, but runs on the framework's session guard and bcrypt hashing instead of Better Auth.

## Alternatives Considered

### Keep Convex and clean up its schema

- Pros: no new language or framework; the working code stays
- Cons: relational data stays in a document store; locks and string keys only partly go away
- Rejected: the cleanup (`clean-up-convex-schema`) would fix symptoms, not the data model

### A TypeScript backend on a relational database (for example Drizzle and SQLite)

- Pros: one language across the repo; reuses `packages/html` directly
- Cons: no batteries-included framework for queues, mail, auth and policies; we'd assemble them
- Rejected: Laravel's conventions and Rust's HTML tooling are the point of the move

### Laravel on PHP

- Pros: mature, stable, large ecosystem
- Cons: a third language, and no Rust parsing
- Rejected: Laravel Rust gives the same conventions with Rust underneath

## Consequences

- The framework is a beta before 1.0, and releases may break APIs. Pin `laravel-rust` exactly and read `UPGRADE.md` before each bump.
- The repo gains a Rust toolchain (1.99 or later), and CI needs it (ADR-030).
- Better Auth goes, and ADR-009's decision carries over to the new stack. ADR-014 (Convex skills at the root) is superseded once Convex is deleted.
- Until the cutover, the Convex code is the reference for behaviour, and both stacks live in the repo.

## Related

- Plan: [Replace Convex with Laravel Rust](../plans/replace-convex-with-laravel-rust.md)
- Spec: [r2c2 on Laravel Rust](../laravel-rust-spec.md)
- Related: [ADR-009](ADR-009-email-password-sign-in-for-mvp.md), [ADR-014](ADR-014-install-convex-skills-at-root.md)
