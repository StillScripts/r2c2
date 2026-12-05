---
title: Add sign-up and sign-in pages
created: 2026-12-05
completed: 2026-12-05
---

The front door of the new Loft in `apps/server`: Inertia pages for creating an account and signing in, set over the Harbour view in the Loft's glass (the [Loft design spec](../../docs/design/loft.md) §4–5, with `packages/ui`'s tokens and fonts). Replace the installer's Welcome page. Guests who open any page go to sign-in, signed-in users land on a placeholder home over their own view, and there's a sign-out. Email and password through the framework's session guard ([ADR-009](../../docs/decisions/ADR-009-email-password-sign-in-for-mvp.md)), with failed sign-ins rate limited. No email verification yet: that and social sign-in stay in [add-social-sign-in-and-verification](../someday/add-social-sign-in-and-verification.md).

Done when a new visitor can create an account, sign out and sign back in, each step covered by a feature test.

Related: [ADR-026](../../docs/decisions/ADR-026-rebuild-the-loft-on-inertia.md), [ADR-032](../../docs/decisions/ADR-032-run-the-loft-through-mcp-not-built-in-ai.md)
