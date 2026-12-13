---
title: Upgrade laravel-rust to 0.3
created: 2026-12-12
completed: 2026-12-12
---

`apps/server` runs on `laravel-rust` 0.2.0 and 0.3.0 is out. Bump it, then work through the 0.3 section of the framework's bundled `docs/upgrade.md` with the app's `upgrading-laravel-rust` skill, applying each breaking change that touches this app. Refresh the framework's agent skills in `apps/server/.agents/skills/` if 0.3 ships newer ones, and note any config or default changes the production VM's `.env` needs.

Done when the server builds on 0.3, `vp run --filter server rust:check` and `rust:test` pass, and `cargo run -- route:list` runs.
