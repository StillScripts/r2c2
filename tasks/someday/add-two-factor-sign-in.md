---
title: Add two-factor sign-in
created: 2026-12-13
---

Let people protect their account with a second step at sign-in, choosing either an authenticator app (TOTP codes from 1Password, Google Authenticator and the like) or a device token: a passkey or trusted-device key held by their phone or laptop. Include recovery codes, a way to turn it off again, and a remembered-device option so it isn't asked on every sign-in. Check what laravel-rust offers before building it, and record the choice of methods in an ADR.

Related: [add-forgot-password-flow](../active/add-forgot-password-flow.md), [ADR-009](../../docs/decisions/ADR-009-email-password-sign-in-for-mvp.md)
