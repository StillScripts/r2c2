---
title: Refuse to start with pending migrations
created: 2026-12-06
completed: 2026-12-25
---

A local database that missed `add_live_paths` gave MCP tools and site pages a 500 that read "Something went wrong" (PR #72 review). `vp run dev` now migrates first, but plain `cargo run`, the queue worker, a copied database and a production deploy that skips `migrate` can still run against an old schema. Check for pending migrations when the server or the queue worker boots, then refuse to start or log a loud error that names them.

Related: #72
