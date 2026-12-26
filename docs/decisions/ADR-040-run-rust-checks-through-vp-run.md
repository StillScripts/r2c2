# ADR-040: Run the server's Rust checks through `vp run` tasks

## Status

Accepted

## Date

2026-12-06

## Context

[ADR-030](ADR-030-add-a-cargo-app-to-the-monorepo.md) said the Rust checks would run through `vp run` tasks "so `vp check` and `vp test` still cover the whole repo". [ADR-031](ADR-031-isolate-server-until-cutover.md) paused that until cutover, and [ADR-035](ADR-035-run-server-checks-in-ci-before-cutover.md) has since put the checks in CI.

With cutover next, `wire-server-into-vite-plus` ends the isolation. But `vp check` and `vp test` are Vite+ built-ins: one runs Oxfmt, Oxlint and the type checks, the other runs Vitest. Neither has a way to run another tool, so they can't run cargo.

## Decision

- **Commands:** `apps/server/package.json` has two scripts.
  - `rust:check` runs `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings`.
  - `rust:test` runs `cargo test --locked`.
  - Run them from anywhere with `vp run --filter server <script>`. `vp check` and `vp test` stay as they are and don't cover Rust.
- **Pre-commit:** the `staged` block in the root `vite.config.ts` runs `rustfmt` on staged `.rs` files, so formatting is fixed before it reaches CI. The edition lives in `apps/server/rustfmt.toml`, where rustfmt finds it.
- **CI:** stays as ADR-035 set it up, in its own path-filtered `server.yml`.
- **Agent docs:** the root AGENTS.md links to `apps/server/AGENTS.md` and says when to run the two scripts.

This replaces ADR-030's "so `vp check` and `vp test` still cover the whole repo". ADR-030's other points stand, and ADR-031 is now `Deprecated`.

## Alternatives Considered

### A Vitest test that runs cargo

- Pros: a plain `vp test` fails when Rust does, as ADR-030 meant.
- Cons: every `vp test`, including the main CI job and work that never touches Rust, would need the Rust toolchain and wait for a full Rust build. It also hides cargo's output inside a test failure.
- Rejected: the cost lands on all work to cover the part that has its own CI job.

### Root `check:all` and `test:all` scripts

- Pros: one command for everything.
- Cons: everyone, agents included, would have to learn a second pair of commands for every change. Most changes don't touch Rust.
- Rejected: two scripts named in AGENTS.md for the changes that need them are enough.

## Consequences

- A green `vp check` and `vp test` still says nothing about Rust. CI's `server.yml` is the gate, and AGENTS.md tells agents to run the scripts when they change the server or what it depends on.
- `server.yml` runs the same cargo commands as the scripts, not the scripts themselves, so its Rust job needs no Node and keeps its cache step between format and clippy. (Since 2026-12-25 the job ends with `mcp:smoke`, which does set up Node, after the cargo steps.) A change to the flags goes in both places.
- Anyone who commits a `.rs` file needs `rustfmt` installed. Only people working on the server do that, and they have Rust anyway.

## Related

- Plan: [Replace Convex with Laravel Rust](../plans/replace-convex-with-laravel-rust.md)
- Amends: [ADR-030](ADR-030-add-a-cargo-app-to-the-monorepo.md) (Commands)
- Deprecates: [ADR-031](ADR-031-isolate-server-until-cutover.md)
- Keeps: [ADR-035](ADR-035-run-server-checks-in-ci-before-cutover.md)
