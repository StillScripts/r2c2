# ADR-030: Add the Cargo app to the Vite+ monorepo

## Status

Accepted. The Commands point is amended by [ADR-040](ADR-040-run-rust-checks-through-vp-run.md): `vp check` and `vp test` can't run cargo, so Rust runs through `vp run` tasks of its own. CI runs in its own workflow ([ADR-035](ADR-035-run-server-checks-in-ci-before-cutover.md)). [ADR-031](ADR-031-isolate-server-until-cutover.md) paused these points until cutover and is now deprecated.

## Date

2026-12-04

## Context

The repo is a pnpm workspace run by Vite+: `vp check` and `vp test` cover every package, and CI runs them (`.github/workflows/ci.yml`). The Laravel Rust app (ADR-023) is a Cargo crate whose library must be named `app`. It also has a frontend (`package.json`, `vite.config.ts`, `resources/js`) that its starter builds with Vite+ through npm scripts.

## Decision

- **Location:** put the app in `apps/server` as a single Cargo crate, with no root Cargo workspace until a second crate exists.
- **Frontend:** `apps/server/package.json` joins the pnpm workspace, and its dependencies use the catalog like every other package.
- **Commands:** Rust runs through `vp run` tasks in that package (format check, clippy and `cargo test`), so `vp check` and `vp test` still cover the whole repo.
- **CI:** CI installs the Rust toolchain and caches `~/.cargo` and `apps/server/target`.
- **Agent docs:** the framework's own agent instructions stay in `apps/server`, and the root AGENTS.md points to them.

## Alternatives Considered

### A separate repository for the Rust app

- Pros: no mixed toolchains
- Cons: `packages/ui`, `packages/core` contracts and `packages/html` (ADR-027) are shared, and changes would span two repos
- Rejected: the shared packages belong together

### Running cargo directly, outside Vite+

- Pros: nothing to wire up
- Cons: `vp check` and `vp test` would no longer mean "everything passes"
- Rejected: keeps one command for agents and CI

## Consequences

- Contributors need Rust 1.99 or later alongside Node.
- CI gets slower by a Rust build. The cache keeps repeat runs short.
- The `laravel` CLI (`laravel dev`, `laravel migrate`) still works inside `apps/server`.

## Related

- Plan: [Replace Convex with Laravel Rust](../plans/replace-convex-with-laravel-rust.md)
