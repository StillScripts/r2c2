---
title: Port enquiry intake to Laravel
created: 2026-12-04
plan: docs/plans/port-enquiry-intake-to-laravel.md
completed: 2026-12-06
---

An intake route that accepts the Worker's existing signed request (`x-r2c2-signature`, `x-r2c2-site`, 60 s window, `R2C2_SIGNING_SECRET`), resolves a form that a live page declares, validates the fields, dedupes within 10 minutes by fingerprint, rate-limits per site, stores the enquiry with page, referrer and UTM, and queues the notification email.

Done when a request signed by `packages/core`'s signing code is accepted and its enquiry is stored, and bad signatures, retired forms and duplicates are refused or dropped.

Part of [Replace Convex with Laravel Rust](replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Depends on: add-laravel-rust-schema. Read: [spec §8.5](../../docs/laravel-rust-spec.md#85-enquiry-intake), SPEC.md §4–5, `enquiries.ts` and `notifications.ts`.
