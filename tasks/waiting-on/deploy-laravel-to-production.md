---
title: Deploy Laravel Rust to production
created: 2026-12-04
plan: docs/plans/deploy-laravel-to-production.md
---

Host the app at `lofty.page` on an Amazon Lightsail instance in Sydney, behind a Cloudflare Tunnel ([ADR-041](../../docs/decisions/ADR-041-host-the-app-on-lightsail-behind-a-tunnel.md)); Oracle Cloud's free tier refused the sign-up. A script in the repo sets the VM up: systemd units for the app, the queue worker and the scheduler, and SQLite in WAL mode with Litestream backups to R2. When a PR merges into `master`, GitHub Actions builds the release on a runner, copies it to the VM over SSH, migrates and restarts. Secrets (R2, signing, Turnstile, Resend) live in the VM's `.env`, and the deploy key in GitHub secrets.

Done when merging a PR deploys the app, and a rebuilt VM can restore the database from R2.

- Waiting on: a green Deploy run, `/up` answering 200 at `lofty.page`, and the restore drill, since 2026-12-06

Part of [Replace Convex with Laravel Rust](replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Depends on: decide-laravel-rust-architecture, port-edge-sync-to-laravel, port-enquiry-intake-to-laravel.

Related: [ADR-016](../../docs/decisions/ADR-016-deploy-production-from-github-actions.md)
