---
title: Add Lofty's public home page
created: 2026-12-06
completed: 2026-12-13
plan: docs/plans/add-lofty-public-home-page.md
---

`lofty.page` is the Laravel app itself ([ADR-041](../../docs/decisions/ADR-041-host-the-app-on-lightsail-behind-a-tunnel.md)), so signed-out visitors need a home page there that says what Lofty is and links to sign in. Render it as a server-side view, not an Inertia page, so search engines and link previews get real HTML without Inertia SSR, which would need Node on the server (ADR-039). Cache it at Cloudflare, so it stays fast worldwide and keeps serving through short outages of the one VM. Mark the signed-in Loft `noindex`.

Related: [deploy-laravel-to-production](../done/deploy-laravel-to-production.md)
