# ADR-035: Run the server's Rust checks in CI before cutover

## Status

Accepted

## Date

2026-12-05

## Context

[ADR-031](ADR-031-isolate-server-until-cutover.md) kept `apps/server` out of CI until the cutover. Since then the server has become the main line of work: it has over 100 tests, including parity tests that compare its HTML pipeline and Tailwind output with `packages/html`. Without CI, those only run on one machine. A change to `packages/html` can break them without anyone noticing.

## Decision

Add a separate workflow, `.github/workflows/server.yml`, that runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` in `apps/server`.

- It runs on pull requests and pushes to `master` that touch `apps/server`, `packages/core`, `packages/html`, the pnpm lockfile or workspace, or the workflow itself.
- It installs the workspace with Vite+ because the theme and parity tests call `packages/html` through `vpx`.
- It caches Rust builds with `Swatinem/rust-cache`, building in `apps/server/target` rather than the shared build directory that `.cargo/config.toml` sets.

This replaces ADR-031's "No Rust in CI" rule. The rest of ADR-031 stands: no `vp run` wrappers and no root AGENTS.md link until `wire-server-into-vite-plus`.

## Alternatives Considered

### A job in the main CI workflow

- Pros: one workflow
- Cons: every PR would wait for a Rust build, even PRs that only touch docs or the Loft
- Rejected: a separate workflow with path filters runs only when the server or what it depends on changes

### Wait for `wire-server-into-vite-plus`

- Pros: one change wires up everything
- Cons: the tests stay unchecked through the whole MVP
- Rejected: the tests matter now, and the CI job is cheap to add

## Consequences

- Rust formatting, lint and test failures show on PRs that touch the server or `packages/html`.
- PRs that change neither don't run the workflow. If the workflow is made a required check, those PRs would wait on a check that never runs, so it shouldn't be required while it has path filters.
- `wire-server-into-vite-plus` no longer adds a CI job. It adds the `vp run` wrappers, can fold this workflow into the main one if wanted, and still ends ADR-031.

## Related

- Plan: [Replace Convex with Laravel Rust](../plans/replace-convex-with-laravel-rust.md)
- Amends: [ADR-031](ADR-031-isolate-server-until-cutover.md)
