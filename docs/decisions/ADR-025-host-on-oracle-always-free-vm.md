# ADR-025: Host on an Oracle Cloud Always Free VM

## Status

Superseded by [ADR-041](ADR-041-host-the-app-on-lightsail-behind-a-tunnel.md): Oracle refused the sign-up, so the app runs on Amazon Lightsail, built on a GitHub runner and reached through a Cloudflare Tunnel.

## Date

2026-12-04

## Context

The Laravel Rust app (ADR-023) serves the Loft, takes enquiries from the edge Worker, runs a queue worker and a scheduler, and keeps its SQLite file on local disk (ADR-024). Hosting has to cost nothing for now. The edge Worker, R2 and KV stay on Cloudflare, so the app's host only affects staff and enquiry intake, not visitors.

ADR-010 hosts the Loft on Cloudflare Workers, which can't run the Rust app or hold a database file. ADR-016 deploys from GitHub Actions.

## Decision

Run production on one Oracle Cloud Always Free VM, the Ampere A1 (ARM) shape if capacity allows.

- **Set-up:** a script in the repo installs Rust, Node, a reverse proxy with TLS (or puts Cloudflare in front), and systemd units for the app, `queue:work` and the scheduler. Secrets live in the VM's `.env`.
- **Deploys:** when a PR merges into `master`, a GitHub Actions job connects to the VM over SSH. It pulls the commit, builds the release binary and the frontend on the VM, runs `migrate --force` and restarts the services. The SSH key lives in GitHub secrets.
- **Recovery:** the VM can be rebuilt from the set-up script and the SQLite backup in R2. The edge can be rebuilt from the database (spec rule 6).

## Alternatives Considered

### Laravel Cloud

- Pros: the framework's recommended host; push to deploy; managed queues
- Cons: costs money, and offers no SQLite
- Rejected: conflicts with ADR-024 and the zero-cost goal

### Fly.io with a volume

- Pros: containers, volumes for SQLite, simple deploys
- Cons: costs money after small allowances
- Rejected: not free

### Keep the Loft on Cloudflare Workers with a separate API host

- Pros: no change for the Loft
- Cons: two apps and two auth stacks; the Rust app needs a host anyway
- Rejected: the Loft moves into the Rust app on Inertia (ADR-026)

## Consequences

- No hosting bill. Oracle may decline to create an Ampere instance when a region is full; try another availability domain, or the smaller AMD shape.
- Oracle can reclaim Always Free instances it considers idle. Keep the VM rebuildable from the script and the backup, and check Oracle's current idle policy when setting it up.
- One VM, no failover. An outage stops the Loft and enquiry intake (the Worker then rejects form posts), but published sites keep serving from the edge.
- Building Rust on a small ARM VM takes minutes. If deploys get too slow, build an `aarch64` binary in GitHub Actions and copy it over SSH instead.
- Supersedes ADR-010 for the Loft. ADR-016 still holds for the edge Worker; the Convex and Loft steps in `deploy.yml` give way to the SSH job.

## Related

- Plan: [Replace Convex with Laravel Rust](../plans/replace-convex-with-laravel-rust.md)
- Supersedes: [ADR-010](ADR-010-host-the-loft-on-cloudflare-workers.md)
- Extends: [ADR-016](ADR-016-deploy-production-from-github-actions.md)
