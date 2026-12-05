---
title: Spike the Laravel Rust open questions
created: 2026-12-04
completed: 2026-12-04
---

Create a throwaway app with the official installer, read the agent instructions and docs it ships with, and answer the spec's section 11 with small tests. Also answer: does the starter ship Inertia with React; are composite foreign keys and a `form_page` pivot expressible; queues (uniqueness, delays, retries) and the scheduler; mail drivers (Resend?); can the hasher verify Better Auth's scrypt hashes; how a Cargo app sits in a pnpm workspace; and the deploy options. Prove one Tailwind compile route outside Node on the real r2c2 theme (compile, `invalidClasses`, `themeProblem`), since the house rules depend on it. Record the answers in the spec's section 11.

Needs `laravel.com` reachable: run it locally, or add the host to this cloud environment first.

Part of [Replace Convex with Laravel Rust](../someday/replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Read: [spec §2, §11](../../docs/laravel-rust-spec.md#11-open-questions-to-resolve-first).

Resolved in the spec's section 11. The framework was read from the `laravel-rust` 0.2.0 crate on crates.io, because `laravel.com` wasn't reachable. The spec's models and migrations compile unchanged and run on SQLite, and Tailwind compiles from Rust through `packages/html` as a Node process.
