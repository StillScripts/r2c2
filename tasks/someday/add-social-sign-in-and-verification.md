---
title: Add social sign-in and password reset
created: 2026-10-25
---

Design the full sign-up and sign-in experience on top of the MVP's email and password ([ADR-009](../../docs/decisions/ADR-009-email-password-sign-in-for-mvp.md)).

- Google, GitHub and possibly Facebook, through laravel-rust's social login
- Password reset through Resend (email verification is done: `verify-user-email-with-resend`)
- Possibly magic links
- One polished sign-up/sign-in form that covers all of the above

Related: [ADR-009](../../docs/decisions/ADR-009-email-password-sign-in-for-mvp.md), `add-staff-sign-in`, `send-enquiry-email-notifications`

Build it on `apps/server`'s auth.
