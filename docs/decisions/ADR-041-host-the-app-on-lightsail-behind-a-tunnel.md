# ADR-041: Host the app on Lightsail at lofty.page, behind a tunnel

## Status

Accepted. Amended by [ADR-045](ADR-045-redirect-root-client-domains-through-caddy.md): Caddy also listens on ports 80 and 443, only for root client domains, which it redirects through the app. `lofty.page` still reaches the app only through the tunnel.

## Date

2026-12-06

## Context

[ADR-025](ADR-025-host-on-oracle-always-free-vm.md) chose an Oracle Cloud Always Free VM, so that hosting cost nothing. It had the VM pull each commit and build the release binary and frontend itself, and it left open how HTTPS reaches the app.

Since then:

- **Oracle refused the sign-up (2026-12-06).** Oracle allows one free account per person, and an expired account from the owner's university days matched. Getting past that depends on Oracle support, with no date.
- **No Node on the server:** [ADR-039](ADR-039-run-the-html-pipeline-in-a-worker.md) moved Tailwind and html-validate into a Worker, so the server no longer needs Node. Only the frontend build does.
- **The domain:** the owner decided that the app is Lofty itself, so it lives at `lofty.page`. Customer sites stay at `<slug>.lofty.page`, and the open-source project's own site moves to `r2c2.site`. Today `lofty.page` and `www.lofty.page` only return the edge's 404.
- **Cookies:** [ADR-015](ADR-015-give-each-site-a-lofty-page-address.md) said to keep the Loft, and anything else that uses cookies, off `lofty.page`, because a page on any `<slug>.lofty.page` could set a cookie for the whole domain.

## Decision

**Run the app on an Amazon Lightsail instance in Sydney.**

- The instance is `r2c2-production`: Ubuntu 24.04, the 1 GB general-purpose plan, dual-stack, about US$7 a month.
- It has a static IP, and only port 22 is open in its firewall.
- The account's sign-up credits cover roughly the first year.
- Hosting is no longer free. The machine is an ordinary Ubuntu VM, so moving to another provider later means running the same set-up script on a new host.

**Build on a GitHub runner and copy the release to the VM.**

- `deploy.yml` builds the release on `ubuntu-24.04`, matching the instance's x86_64 CPU: the binary, `public/` and `resources/views/`, plus `deploy/release.sh`.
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

- The session cookie is `__Host-lofty_session`.
- `src/config/session.rs` sets the name whenever `APP_URL` is `https`, along with the `Secure`, `Path=/` and no-`Domain` attributes it needs, so a missing setting can't quietly turn it off.
- Browsers only accept a `__Host-` cookie that is host-only, `Secure` and on `Path=/`, so no subdomain can set or shadow it.
- This replaces ADR-015's rule to keep cookies off `lofty.page`.

## Alternatives Considered

### Wait for Oracle support (ADR-025)

- Pros: free hosting, and a 4-core, 24 GB Ampere machine
- Cons: no date for an answer, and Oracle can reclaim idle Always Free instances
- Rejected: launch shouldn't wait on Oracle. The scripts don't depend on the host, so moving back costs only a new runner label and the docs.

### A Lightsail IPv6-only plan

- Pros: about US$2 a month cheaper
- Cons: GitHub's hosted runners and `github.com` have no IPv6, so deploys and the Litestream download would fail without extra workarounds
- Rejected: the saving doesn't pay for the workarounds

### Hetzner, DigitalOcean or Vultr

- Pros: similar prices; DigitalOcean and Vultr also have Sydney regions
- Cons: Hetzner's ARM servers are only in Europe, and its sign-up asks some customers for ID
- Rejected: the owner already had a working AWS account. Any of them runs the same scripts.

### Build on the VM (ADR-025 as written)

- Pros: no artifact to move; the VM builds exactly what it runs
- Cons: Rust and Node on the VM, and a cold release build would take minutes on a 1 GB machine, if it could finish at all
- Rejected: building on a runner leaves the VM running only what production needs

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

- **Cost:** about US$7 a month, paid by the sign-up credits at first. A budget alert on the account flags surprises.
- **Memory:** 1 GB holds the app, the queue worker, cloudflared and Litestream. If it gets tight, Lightsail moves to a bigger plan by restoring a snapshot onto it.
- **Deploys:**
  - A deploy is a copy and a restart. Building happens in Actions, where rust-cache keeps a no-change build to about a minute.
  - Every green CI run on `master` deploys the server, even when it didn't change.
  - Releases are kept per attempt, so a rollback runs an older release's own `release.sh`.
  - A rollback runs the old binary against the new schema, so destructive migrations still need two releases.
- **The scripts are versioned:** `release.sh` ships inside each release, so a change to it takes effect on the same deploy.
- **The runner matches the CPU:** the build targets x86_64. On an ARM host, the runner changes to `ubuntu-24.04-arm`, which is free for a public repo.
- **One VM:** `lofty.page` is down whenever the VM is down. Published sites keep serving from the edge. The home page should be a server-rendered view, so Cloudflare can cache it and search engines get real HTML.
- **No ports:** with the tunnel in front, the VM needs no inbound ports except SSH. Closing SSH too, through Cloudflare Access, can come later.
- **Cookie safety depends on `__Host-`:**
  - A future cookie the app sets must also be host-only.
  - The CSRF check treats a post from `<slug>.lofty.page` as same-site, not same-origin, so it requires the token.
  - If app builds ever let sites run arbitrary scripts, revisit the Public Suffix List.
- **Reserved names:** customer slugs can never be `www` (reserved already), and the root isn't a slug.
- Supersedes ADR-025, and amends ADR-015 (the Loft may use `lofty.page`).

## Related

- Plan: [Deploy Laravel Rust to production](../plans/deploy-laravel-to-production.md)
- Supersedes: [ADR-025](ADR-025-host-on-oracle-always-free-vm.md)
- Amends: [ADR-015](ADR-015-give-each-site-a-lofty-page-address.md)
- Extends: [ADR-016](ADR-016-deploy-production-from-github-actions.md)
