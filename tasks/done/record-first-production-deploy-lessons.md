---
title: Record the first production deploy's lessons
created: 2026-12-06
completed: 2026-12-06
---

The first Lightsail deploy turned up gaps in `docs/deploy.md`: where each secret comes from, that the server's `.env` needs the whole template and not only the secrets, the tunnel wizard's quirks, and how to rerun a failed deploy. Write them into the guide, and commit the edge's `r2c2-backups` bucket binding that wrangler added while the backup bucket was created.

Related: [deploy-laravel-to-production](deploy-laravel-to-production.md), [ADR-041](../../docs/decisions/ADR-041-host-the-app-on-lightsail-behind-a-tunnel.md)
