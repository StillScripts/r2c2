---
title: Deploy Laravel Rust to production
created: 2026-12-04
plan: docs/plans/deploy-laravel-to-production.md
---

Host on an Oracle Cloud Always Free VM (Ampere A1 if capacity allows), to keep hosting free. Set it up from a script in the repo: Rust, Node, a reverse proxy with TLS (or Cloudflare in front), systemd units for the app, the queue worker and the scheduler, and SQLite in WAL mode with Litestream backups to R2. A GitHub Actions job runs when a PR merges into `master`: it connects over SSH, pulls, builds the release binary and frontend on the VM, migrates and restarts. Secrets (R2, KV, signing, Turnstile, Resend) live in the VM's `.env` and the deploy key in GitHub secrets.

Done when merging a PR deploys the app, and a rebuilt VM can restore the database from R2.

Part of [Replace Convex with Laravel Rust](replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Depends on: decide-laravel-rust-architecture, port-edge-sync-to-laravel, port-enquiry-intake-to-laravel.

Related: [ADR-016](../../docs/decisions/ADR-016-deploy-production-from-github-actions.md)
