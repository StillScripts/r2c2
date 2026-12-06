# ADR-031: Keep the server app isolated from Vite+ until cutover

## Status

Deprecated by [ADR-040](ADR-040-run-rust-checks-through-vp-run.md) once `wire-server-into-vite-plus` wired the server in. Its "No Rust in CI" rule was already superseded by [ADR-035](ADR-035-run-server-checks-in-ci-before-cutover.md).

## Date

2026-12-05

## Context

ADR-030 adds the Laravel Rust app (`apps/server`) to the Vite+ monorepo. Rust runs through `vp run` tasks so `vp check` and `vp test` cover it, CI installs the Rust toolchain, and the root AGENTS.md points to the app's own agent instructions.

The scaffold is merged (`scaffold-laravel-rust-server`), but the app is not yet a replacement for Convex. It is a place to try the framework, and its code will change a lot before phase 4 of the plan. Wiring it into every repo-wide command now means every experiment has to pass the repo's checks, and Rust failures would block unrelated PRs.

## Decision

Until the app is ready to replace Convex, keep `apps/server` isolated from the repo's toolchain:

- **No `vp run` wrappers:** `vp check` and `vp test` don't run `cargo fmt`, clippy or `cargo test`. Run them with `cargo` inside `apps/server`.
- **No Rust in CI:** the root CI workflow doesn't install the Rust toolchain or build the app. The app's own `apps/server/.github/workflows/ci.yml` stays as the installer wrote it, and GitHub doesn't run it from that nested path.
- **No root AGENTS.md link:** the app's `AGENTS.md`, `CLAUDE.md` and `.agents/skills/` apply only when working inside `apps/server`.

These parts of ADR-030 still apply:

- The app lives in `apps/server` as a single Cargo crate.
- Its `package.json` stays in the pnpm workspace and uses the catalog. The `apps/*` glob includes it anyway, and leaving it out would need its own npm lockfile again.
- `vp check` lints and formats its TypeScript like every other package.
- The root Vitest projects exclude it (`"!apps/server"`), because it has no JS tests and its Laravel Vite plugin refuses to start under CI.

The wiring that ADR-030 describes is done in the `wire-server-into-vite-plus` task, before the cutover in phase 4 of the plan.

## Alternatives Considered

### Wire it in now, as ADR-030 says

- Pros: `vp check` and `vp test` keep meaning "everything passes", and CI catches Rust breakage on every PR.
- Cons: Every experiment has to pass clippy and the Rust tests to merge, and CI pays for a Rust build while the app does nothing in production.
- Rejected for now: the app isn't used yet, so catching its breakage is worth less than being free to experiment.

### Leave the pnpm workspace too

- Pros: the app is fully separate, with its own `npm` install like the installer set it up.
- Cons: It needs an `apps/*` exclusion and a second lockfile, and its frontend dependencies drift from the catalog that ADR-030 relies on later.
- Rejected: the workspace costs nothing day to day, and keeps the later wiring small.

## Consequences

- A green `vp check`, `vp test` and CI says nothing about the Rust code. Anyone changing `apps/server` runs `cargo build` and `cargo test` there themselves.
- Rust 1.99 or later is only needed when working on `apps/server`.
- Agents working at the repo root don't load the framework's instructions. Work in `apps/server` should start from its `AGENTS.md`.
- When the wiring lands, ADR-030's commands, CI and agent-docs points apply again unchanged, and this ADR becomes `Deprecated`.

## Related

- Plan: [Replace Convex with Laravel Rust](../plans/replace-convex-with-laravel-rust.md)
- Supersedes in part: [ADR-030](ADR-030-add-a-cargo-app-to-the-monorepo.md) (Commands, CI and Agent docs, until cutover)
