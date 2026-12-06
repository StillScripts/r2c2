---
title: Port auth and access to Laravel
created: 2026-12-04
plan: docs/plans/port-auth-and-access-to-laravel.md
completed: 2026-12-06
---

`site_user` memberships and policies: owners manage settings, domains and members; editors edit, publish and handle enquiries. Audit log entries for renames, domains and members. Console commands that replace `staff.ts` for creating a site with its built-in domain and adding a member.

Done when policy tests cover each role on each action, including a non-member being refused.

Part of [Replace Convex with Laravel Rust](replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Depends on: add-laravel-rust-schema. Read: [spec §8.6](../../docs/laravel-rust-spec.md#86-access), `access.ts`, `staff.ts`.
