---
title: Decide the Laravel Rust architecture
created: 2026-12-04
completed: 2026-12-04
---

Turn the spike's answers into ADRs: adopt Laravel Rust (overturning SPEC.md §2's "No Rust"); SQLite (already decided) and a host with a persistent disk and backups; the Loft on Inertia or a JSON API under TanStack; Tailwind through `packages/html` as a Node process (proved in the spike); `i64` site IDs at the edge; the forms registry with a `form_page` pivot; and a Cargo app inside the Vite+ monorepo. Fold the agreed amendments into the spec.

Part of [Replace Convex with Laravel Rust](replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Depends on: spike-laravel-rust-open-questions.

Related: [ADR-007](../../docs/decisions/ADR-007-run-convex-in-us-east.md), [ADR-008](../../docs/decisions/ADR-008-use-convex-ids-as-site-ids.md), [ADR-009](../../docs/decisions/ADR-009-email-password-sign-in-for-mvp.md), [ADR-010](../../docs/decisions/ADR-010-host-the-loft-on-cloudflare-workers.md), [ADR-014](../../docs/decisions/ADR-014-install-convex-skills-at-root.md)

Wrote ADR-023 to ADR-030 and folded the plan's amendments into the spec. ADR-023 (Laravel Rust), ADR-024 (SQLite) and ADR-025 (Oracle Always Free VM) are accepted; the rest are proposed. ADR-007 and ADR-010 are superseded.
