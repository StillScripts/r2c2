# ADR-041: Serve the app at lofty.page through a tunnel, built on an ARM runner

## Status

Accepted

## Date

2026-12-06

## Context

[ADR-025](ADR-025-host-on-oracle-always-free-vm.md) put the Laravel Rust app on an Oracle Cloud Always Free VM. It had the VM pull each commit and build the release binary and the frontend itself, and it left open how HTTPS reaches the app.

Since then:

- [ADR-039](ADR-039-run-the-html-pipeline-in-a-worker.md) moved Tailwind and html-validate into a Worker, so the server no longer needs Node. Only the frontend build does.
- The repo is public, so GitHub's `ubuntu-24.04-arm` runners are free. They build a native `aarch64` binary for the Ampere VM.
- The owner decided that the app is Lofty itself, so it should live at `lofty.page`. Customer sites stay at `<slug>.lofty.page`, and the open-source project's own site moves to `r2c2.site`. Today `lofty.page` and `www.lofty.page` only return the edge's 404.

[ADR-015](ADR-015-give-each-site-a-lofty-page-address.md) said to keep the Loft, and anything else that uses cookies, off `lofty.page`, because a page on any `<slug>.lofty.page` could set a cookie for the whole domain.

## Decision

**Build on a GitHub ARM runner and copy the release to the VM.**

- `deploy.yml` builds the release on `ubuntu-24.04-arm`: the binary, `public/` and `resources/views/`, plus `deploy/release.sh`.
- Once the Workers are live, it streams the tarball to the VM over SSH, as the `r2c2` user, into `/srv/r2c2/releases/<sha>-<run>-<attempt>`.
- `release.sh` then:
  - migrates with the new binary;
  - points `current` at the release;
  - restarts the app and the queue worker;
  - goes back to the previous release if `/up` doesn't answer within 30 seconds.
- The VM runs no Rust or Node toolchain. It's set up by `apps/server/deploy/setup.sh`.

**Reach the app only through a Cloudflare Tunnel.**

- The app listens on `127.0.0.1:8000`, and `cloudflared` on the VM connects out to Cloudflare. No HTTP port is open.
- SSH is open, with keys only.
- The app trusts forwarded headers from loopback only.

**Serve the app at `lofty.page`.**

- The tunnel's public hostname is `lofty.page`.
- `www.lofty.page` redirects to it with a Cloudflare redirect rule.
- The edge Worker keeps only its `*.lofty.page/*` route.

**Use a `__Host-` session cookie.**

- The session cookie is `__Host-lofty_session`. `src/config/session.rs` sets the name whenever `APP_URL` is `https`, along with the `Secure`, `Path=/` and no-`Domain` attributes it needs, so a missing setting can't quietly turn it off.
- Browsers only accept a `__Host-` cookie that is host-only, `Secure` and on `Path=/`, so no subdomain can set or shadow it.
- This replaces ADR-015's rule to keep cookies off `lofty.page`.

## Alternatives Considered

### Build on the VM (ADR-025 as written)

- Pros: no artifact to move; the VM builds exactly what it runs
- Cons: Rust and Node on the VM, a cold release build takes minutes and gigabytes of memory, and the VM needs a checkout of the repo
- Rejected: the ARM runner is free and leaves the VM running only what production needs

### Cross-compile on an x86 runner

- Pros: works for a private repo
- Cons: needs a cross C toolchain (`mimalloc` and friends)
- Rejected: a native ARM runner needs none of that

### Caddy with Let's Encrypt on the VM

- Pros: works with any DNS provider
- Cons: ports 80 and 443 open to the internet, and the app faces hostile traffic directly
- Rejected: the tunnel keeps every HTTP port closed and puts Cloudflare's WAF in front of `/api/enquiries` and `/api/mcp`

### The Loft on a subdomain, such as `my.lofty.page`

- Pros: leaves the root for a marketing site served by the edge
- Cons: two addresses for one product, and the root would have nothing to serve until a marketing site exists
- Rejected: the app can render its own home page

### Add `lofty.page` to the Public Suffix List first (ADR-015's condition)

- Pros: every subdomain becomes its own site to browsers, the strongest isolation
- Cons: listing takes weeks, and an app at the suffix itself is an unusual case for browsers' cookie rules
- Rejected for now: site pages can't run their own scripts or set cookies today, and `__Host-` cookies close the gap that app builds would open

## Consequences

- **Deploys:**
  - A deploy is a copy and a restart. Building is in Actions, where rust-cache keeps a no-change build to about a minute.
  - Every green CI run on `master` deploys the server, even when it didn't change.
  - Releases are kept per attempt, so rolling back means pointing `current` at an older folder and restarting.
  - A rollback runs the old binary against the new schema, so destructive migrations still need two releases.
- **The scripts are versioned:** `release.sh` ships inside each release, so a change to it takes effect on the same deploy.
- **ARM only:** the build targets the Ampere VM. If Oracle only gives an AMD micro instance, the runner changes to `ubuntu-24.04`.
- **One VM:** `lofty.page` is down whenever the VM is down. Published sites keep serving from the edge. The home page should be a server-rendered view, so Cloudflare can cache it and search engines get real HTML.
- **No ports:** with the tunnel in front, the VM needs no inbound ports except SSH. Closing SSH too, through Cloudflare Access, can come later.
- **Cookie safety depends on `__Host-`:**
  - A future cookie the app sets must also be host-only.
  - The CSRF check treats a post from `<slug>.lofty.page` as same-site, not same-origin, so it requires the token.
  - If app builds ever let sites run arbitrary scripts, revisit the Public Suffix List.
- **Reserved names:** customer slugs can never be `www` (reserved already), and the root isn't a slug.
- Amends ADR-025 (where the build runs, and the front door) and ADR-015 (the Loft may use `lofty.page`).

## Related

- Plan: [Deploy Laravel Rust to production](../plans/deploy-laravel-to-production.md)
- Amends: [ADR-025](ADR-025-host-on-oracle-always-free-vm.md), [ADR-015](ADR-015-give-each-site-a-lofty-page-address.md)
- Extends: [ADR-016](ADR-016-deploy-production-from-github-actions.md)
