---
title: Deploy Laravel Rust to production
depth: detailed
created: 2026-12-06
decisions:
  - docs/decisions/ADR-041-host-the-app-on-lightsail-behind-a-tunnel.md
---

# Deploy Laravel Rust to production

Run `apps/server` at `lofty.page` on an Amazon Lightsail instance in Sydney, reached only
through a Cloudflare Tunnel, with SQLite backed up to R2 by Litestream. The VM is set up from a
script in the repo. Each deploy builds the binary and frontend on a GitHub runner and copies
them to the VM over SSH. [ADR-041](../decisions/ADR-041-host-the-app-on-lightsail-behind-a-tunnel.md)
supersedes [ADR-025](../decisions/ADR-025-host-on-oracle-always-free-vm.md).

> **Changed 2026-12-06: Lightsail instead of Oracle.** Oracle refused the sign-up, because an
> expired university account matched the free tier's one-account rule. Production is now the
> Lightsail instance `r2c2-production`: Ubuntu 24.04, 1 GB, dual-stack and x86_64, so the
> runner is `ubuntu-24.04`. Where the text below still says Oracle, Ampere or the ARM runner,
> read Lightsail and `ubuntu-24.04`. Nothing else in the design changed.

## Context

- **What has to run** (the framework's `docs/deployment.md`, shipped in the
  `laravel-rust` 0.2 crate):
  - one binary, `server` (the Cargo package name), which holds the migrations, the MCP
    instructions and the elements bundle (`include_str!`);
  - next to it, `public/` (with Vite's `public/build/`), `resources/views/` and a writable
    `storage/`;
  - three processes: the server (`server`), `server queue:work`, and `server schedule:run`
    once a minute;
  - `server migrate --force` before the new build serves.
- **What changed since ADR-025:**
  - ADR-039 took Node off the server, because the pipeline Worker now runs Tailwind and
    html-validate. Node is now only needed for `vp build`, which can run anywhere.
  - The repo is public, so GitHub's `ubuntu-24.04-arm` runners are free and build a native
    `aarch64` binary for the Ampere VM.
- **Today's deploys:** `.github/workflows/deploy.yml` runs after CI passes on `master` (ADR-016).
  It deploys Convex, the edge, the Loft Worker, then the pipeline Worker. Each step skips with
  a notice until its secrets are set. The Rust checks run in the path-filtered `server.yml`
  (ADR-035), not in CI.
- **Database:** ADR-024 settled the production `DATABASE_URL` (WAL, `synchronous=normal`),
  `CACHE_STORE=database`, and Litestream to R2.
- **Domains:** the app is Lofty itself, so it lives at `lofty.page`, with `www` redirecting
  there. That replaces ADR-015's rule to keep the Loft off `lofty.page`.
  - Today the root and `www` only get the edge's 404 (checked 2026-12-06). The only live
    site is `r2c2-site.lofty.page`, which will later move to `r2c2.site` as the app's first
    real site.
  - Customer sites stay at `<slug>.lofty.page`, served by the edge.
  - `www` is already a reserved slug.
- **Choices made with the owner (2026-12-06):**
  - build on a GitHub ARM runner;
  - Cloudflare Tunnel in front;
  - `lofty.page` itself;
  - a new Oracle account with Sydney (`ap-sydney-1`) as its home region.

## Approach

**On the VM** (Lightsail `r2c2-production`: Ubuntu 24.04, 1 GB, dual-stack, x86_64):

```
/srv/r2c2/
  releases/<sha>/      server, public/, resources/views/,
                       storage -> ../../shared/storage, .env -> ../../shared/.env
  current -> releases/<sha>
  shared/.env
  shared/storage/      app/database.sqlite (+ -wal, -shm), logs/
```

- **`.env`:** the framework reads `.env` only from the working directory, and it has no
  setting for another path. So every release gets a `.env` symlink to the shared file, and
  every unit and command runs from inside a release folder. Don't use systemd's
  `EnvironmentFile=`: its quoting differs from dotenv's, and the commands you run by hand
  (`migrate`, `key:generate`, the staff commands) need the file anyway.
- **One user:** `r2c2` runs everything that touches the database: the server, the queue,
  the scheduler and Litestream. Deploys also SSH in as `r2c2`. With one user, the database
  and its `-wal` and `-shm` files never end up owned by a different user. A sudoers file lets
  `r2c2` run exactly `/usr/bin/systemctl restart r2c2-server r2c2-queue` and nothing else.
- **systemd units** in `apps/server/deploy/systemd/`:
  - `r2c2-server.service` runs `current/server`, with `WorkingDirectory=/srv/r2c2/current`
    and a `TimeoutStopSec` longer than `SERVER_SHUTDOWN_TIMEOUT`.
  - `r2c2-queue.service` runs `current/server queue:work`.
  - `r2c2-schedule.service` with `r2c2-schedule.timer` runs `schedule:run` every minute. The
    timer runs it, not cron, so the logs go to journald with the rest. It always runs
    whatever `current` points at.
  - `litestream.service` replicates the database, as `r2c2`, because it writes checkpoints.
  - `cloudflared.service` runs the tunnel.
- **Logs:** `LOG_CHANNEL=stderr`, so every unit logs to journald. Read them with
  `journalctl -u r2c2-*`.
- **Network:**
  - The app listens on `127.0.0.1:8000`, the default, and only `cloudflared` reaches it.
  - Lightsail's firewall allows only port 22. Its default HTTP rule is deleted, and
    nothing else gets opened.
  - SSH takes keys only, with password login off.
- **Tunnel:**
  - A remotely managed tunnel, created in the Cloudflare dashboard (✋).
  - Its token goes in the VM's `cloudflared` service.
  - Its public hostname `lofty.page` points to `http://127.0.0.1:8000`. Not `localhost`, which can
    resolve to `::1`.
  - Cloudflare terminates TLS. The app trusts the loopback proxy (`trust_proxies(["127.0.0.1"])`,
    production only). Cloudflare sends `X-Forwarded-For` and `-Proto` and keeps `Host`. Those
    are the headers the framework reads, so `request.ip()` and generated URLs are right.
- **The root domain** (✋ in the dashboard, apart from the route):
  - Remove `lofty.page/*` from the edge's production routes in `apps/edge/wrangler.jsonc`.
    The root then reaches the tunnel, and `*.lofty.page/*` still covers every site.
  - Delete the placeholder `A lofty.page → 192.0.2.1` record, so the tunnel's CNAME can
    take the root.
  - Add a redirect rule from `www.lofty.page/*` to `https://lofty.page/*`. Single redirects run
    before Workers, so the wildcard route doesn't swallow it.
- **Cookies:** sites at `<slug>.lofty.page` share the app's registrable domain, so a page
  there could set a cookie for all of `lofty.page`.
  - Today they can't: the sanitiser keeps only allowlisted elements, so pages have no
    scripts of their own, and the edge never sends `Set-Cookie`.
  - App builds would change that later. So the session cookie is named
    `__Host-lofty_session`, set in code (`src/config/session.rs`) whenever `APP_URL` is `https`. Browsers only accept a `__Host-` cookie that
    is host-only, `Secure` and on `Path=/`, so no subdomain can plant or shadow it.
- **Litestream:**
  - It replicates `shared/storage/app/database.sqlite` to a new private R2 bucket,
    `r2c2-backups` (location `oc`), with an R2 token scoped to that bucket only.
  - Settings: one-second sync, and snapshots kept for 7 days. The config syntax differs
    between Litestream 0.3 and 0.5, so write it for the pinned version.
  - Its config is `apps/server/deploy/litestream.yml`, and its keys go in
    `/etc/litestream.env`.

**Set-up script (`apps/server/deploy/setup.sh`, run as root, idempotent):**

1. Installs the packages:
   - `sqlite3`, for inspection;
   - Litestream, the arm64 `.deb` pinned to a version;
   - `cloudflared`, from Cloudflare's apt repo;
   - `unattended-upgrades`.
2. Creates the `r2c2` user, the `/srv/r2c2` layout, the sudoers file and the units, then enables
   them.
3. Turns off SSH password login.
4. **Restore:** if no database exists and the bucket holds a replica, runs
   `litestream restore -if-replica-exists` before anything starts. That single step makes a
   rebuilt VM come back with its data.
5. Doesn't write `.env` or any secret. It stops with a message naming the missing files
   (`shared/.env`, `/etc/litestream.env`, the tunnel token), so a re-run after filling them
   in finishes the job.

**Release script (`apps/server/deploy/release.sh`, run as `r2c2` on the VM):**

1. Unpacks the tarball into `releases/<sha>`, then links `storage` and `.env`.
2. Runs `./server migrate --force` from inside `releases/<sha>`, so the migration uses the
   new binary and finds `.env`. The old queue worker may be writing at the same moment, so
   `DATABASE_URL` sets a `busy_timeout`.
3. Points `current` at the new release atomically:
   `ln -sfn releases/<sha> current.tmp && mv -T current.tmp current`.
4. Restarts `r2c2-server` and `r2c2-queue`.
5. Polls `http://127.0.0.1:8000/up` for up to 30 seconds. If it never answers, it points
   `current` back, restarts, and exits non-zero so the job fails. The migration stays,
   because migrations are forward-only.
6. Keeps the last 5 releases.

To roll back by hand, point `current` at an older release and restart. Either way, a
rollback runs the old binary against the new schema (see Risks).

**The workflow (`deploy.yml`, new jobs):**

- **`build-server`**, on `ubuntu-24.04`, matching the instance's x86_64 CPU:
  - has the same job-level `if` as `deploy`, so failed and PR CI runs don't start an ARM
    build;
  - checks out `github.event.workflow_run.head_sha || github.sha`, the commit CI checked;
  - sets up Rust stable, `Swatinem/rust-cache` and `setup-vp`, with
    `CARGO_BUILD_BUILD_DIR` set as `server.yml` does, so the cache finds the build;
  - runs `vp install`, `cargo build --release --locked` and `vp run --filter server build`;
  - tars `server`, `public/` and `resources/views/`, because artifacts lose the executable
    bit, and uploads the tarball with `retention-days: 1`.

  It runs alongside the Workers job, and it always rebuilds, even when `apps/server` didn't
  change. A path check isn't worth adding, because the cache makes a no-change build quick.

- **`deploy-server`**, in the `production` environment, `needs: [deploy, build-server]`. Its
  secrets `DEPLOY_SSH_KEY` and `DEPLOY_SSH_KNOWN_HOSTS` and its variable `DEPLOY_HOST` live
  on that environment, as the others do.
  It waits for the Workers job because the server calls the pipeline Worker, so the
  pipeline has to be live first. It:
  - skips with a notice until `DEPLOY_SSH_KEY` and `DEPLOY_HOST` are set, as the other
    steps do;
  - writes the key and `DEPLOY_SSH_KNOWN_HOSTS`, with strict host key checking on;
  - copies the tarball with `scp`;
  - runs `release.sh <sha>` over `ssh`, with the same SHA the build checked out.
- **Trigger and concurrency:** unchanged. It deploys on every green CI run on `master`, or by
  hand, and deploys queue one after another. A release with no server change still rebuilds,
  but rust-cache keeps that to about a minute.

**App changes:**

- `trust_proxies` in production (above).
- `apps/server/deploy/env.production.example`, the template for `shared/.env`:
  - `APP_ENV=production`, `APP_DEBUG=false`, `APP_URL=https://lofty.page`;
  - `SERVER_HOST=127.0.0.1` and `SERVER_PORT=8000`, written out so the health check and the
    tunnel don't rely on the framework's defaults;
  - the ADR-024 `DATABASE_URL`, with the absolute path
    `sqlite:///srv/r2c2/shared/storage/app/database.sqlite?mode=rwc&journal_mode=wal&synchronous=normal&busy_timeout=5000`
    (milliseconds, which the framework parses).
    The framework keeps absolute paths as they are;
  - the cache, queue and session drivers set to `database`;
  - the mail settings from `docs/deploy.md` step 8;
  - `R2C2_SIGNING_SECRET`, `TURNSTILE_SITE_KEY`, `HTML_PIPELINE_URL` and `HTML_PIPELINE_SECRET`;
  - `SITES_DOMAIN=lofty.page`.

  The R2 and KV keys stay **blank**, so publishing skips edge sync. Production KV still holds
  Convex's host entries, and writing it is the cutover's job (`seed-r2c2-site-in-laravel`,
  `cut-edge-over-to-laravel`).

- `APP_KEY` comes from `server key:generate --show`, run once on the VM.

**Docs:** `docs/deploy.md` gets a "Laravel server" section:

- the ✋ steps, in order:
  - the Oracle account: Sydney home region, then upgrade to Pay As You Go, which keeps
    Always Free resources free and exempts them from idle reclamation;
  - the VM and its SSH key;
  - the R2 bucket and token;
  - the tunnel, the root's DNS record and the `www` redirect rule;
  - `.env`;
  - running `setup.sh`;
  - the GitHub secrets;
- a **restore drill:** run `litestream restore -o /tmp/check.sqlite`, then
  `sqlite3 /tmp/check.sqlite 'pragma integrity_check'`;
- how to read logs and roll back.

Steps 8 and 9 there already cover the enquiry settings and the staff commands.

## Alternatives considered

- **Build on the VM (ADR-025 as written):** it puts Rust and Node on the VM, a cold release
  build takes minutes and gigabytes of memory, and the VM's `.git` checkout needs credentials
  or a public clone. The ARM runner is free for a public repo, and the VM ends up running
  only what production needs.
- **Cross-compile on x86 (`cargo-zigbuild` or `cross`):** this works for a private repo, but
  it needs a cross C toolchain for `mimalloc` and friends. A native runner needs none of that.
- **Caddy with Let's Encrypt:** it would mean opening ports 80 and 443 to the internet, and
  the app would face hostile traffic directly. The Tunnel keeps every HTTP port closed and
  puts Cloudflare's WAF in front, which matters for `/api/enquiries` and `/api/mcp`.
- **SSH through the Tunnel (`cloudflared access`):** it would close port 22 too, but it needs
  a Cloudflare Access service token and `cloudflared` on the runner. Key-only SSH on 22 is
  enough for now, and the option can come later.
- **Cron for the scheduler (the framework's example):** it works, but a systemd timer keeps
  its logs in journald and shares the units' environment file.
- **A separate deploy workflow triggered by `Server`:** `server.yml` is path-filtered, so it
  doesn't run on every merge, and `workflow_run` on two workflows would deploy twice. One
  job in `deploy.yml` keeps ADR-016's single, ordered deploy.

## Scope

- **In:**
  - the setup and release scripts, the systemd units and the Litestream config;
  - the production env template and the `trust_proxies` change;
  - the two jobs in `deploy.yml`;
  - the edge's `lofty.page/*` route removed;
  - an ADR amending ADR-025 and ADR-015;
  - the `docs/deploy.md` section, including the restore drill.
- **Out:**
  - creating the Oracle account, VM, tunnel and secrets. Those are the owner's ✋ steps,
    documented here and done when the owner gets to them;
  - edge sync settings and seeding (`seed-r2c2-site-in-laravel`);
  - pointing the edge's intake and KV at the app (`cut-edge-over-to-laravel`);
  - a home page for visitors. It should be a server-rendered view, not Inertia, so search
    engines and link previews get real HTML (a someday task);
  - removing the Convex and Loft Worker steps from `deploy.yml` (`remove-convex-backend`);
  - uptime monitoring, and Access in front of SSH.

## Action items

- [x] Write the ADR: serve the app at `lofty.page` from the VM through a Cloudflare Tunnel,
      built on a GitHub ARM runner, with `__Host-` session cookies. It amends ADR-025 (where
      the app is built) and ADR-015 (the app is no longer kept off `lofty.page`). Update both
      ADRs' statuses.
- [x] Remove `lofty.page/*` from the edge's production routes, and check that nothing in
      `apps/edge` relies on serving the root.
- [x] Check that the session cookie is sent with `Secure`, `Path=/` and no `Domain` when
      `APP_URL` is `https`, so the `__Host-` name is accepted.
- [x] Add `trust_proxies(["127.0.0.1"])` for production in `src/app.rs`, with a test that a
      forwarded request reports the client IP and `https` URLs. Then check that cloudflared's
      headers match what the framework reads, and record the result.
- [x] Add `apps/server/deploy/`: `setup.sh`, `release.sh`, `systemd/*.service` and `*.timer`,
      `litestream.yml`, `sudoers`, and `env.production.example`. Run `shellcheck` on both
      scripts.
- [x] Add `build-server` and `deploy-server` to `.github/workflows/deploy.yml`, skipping with a
      notice until `DEPLOY_SSH_KEY`, `DEPLOY_SSH_KNOWN_HOSTS` and `DEPLOY_HOST` are set.
      Update the header comment.
- [x] Try the release locally: build with `cargo build --release` and
      `vp run --filter server build`, unpack into a temporary `/srv`-shaped folder, and run
      `migrate --force` and the server from `current` against a scratch `.env`. Check `/up`
      and the Loft's login page with its built assets.
- [x] Update `docs/deploy.md`:
  - the parts table;
  - the ✋ steps for Oracle (Sydney, Pay As You Go), the VM, R2, the tunnel, `.env`,
    `setup.sh` and the GitHub secrets;
  - the restore drill, logs and rollback.
- [x] Note ADR-041 and the amended ADR-025 in `docs/plans/replace-convex-with-laravel-rust.md`.
      Its checkbox gets ticked in the follow-up PR, after the production checks.
- [x] Run `vp check`, `vp test`, `vp run --filter server rust:check` and
      `vp run --filter server rust:test`.

**After merge (✋, with the owner):** create the VM, run `setup.sh`, fill in `.env`, set the
GitHub secrets, run **Deploy**, open `https://lofty.page/up`, and run the restore drill.
That's when the task's "done when" is met in production. If the owner wants that proven
before the PR is marked ready, the PR stays a draft until then.

## Testing

- **Rust:** the `trust_proxies` test, plus the existing suite.
- **Scripts:** `shellcheck`, and the local release dry run above. That run covers the
  symlinks, `migrate --force` from the release folder, the server starting from `current`,
  and serving the built assets.
- **Workflow:** on the PR, `deploy.yml` doesn't run, so check it with `actionlint` if
  available. The first real run happens after the merge; until the secrets exist,
  `deploy-server` skips with a notice.
- **Restore:** the drill in `docs/deploy.md` on the real VM, then once more after a rebuild:
  run `setup.sh` on a fresh VM and check that it restores the data.

## Risks

- **Memory on 1 GB:** the app, the queue worker, cloudflared and Litestream fit, with some
  room to spare. If they don't, Lightsail moves to a bigger plan by restoring a snapshot
  onto it.
- **Cost:** about US$7 a month, covered at first by the account's sign-up credits. A budget
  alert flags surprises.
- **A migration that the old binary can't run against:** `migrate` runs before the restart,
  so for a few seconds the old build serves the new schema, and a rollback does the same
  for longer. Migrations are additive in
  practice; a destructive one needs two releases, as ADR-016 already says for Convex.
- **Deploys don't wait for `server.yml`:** a direct push to `master` could deploy Rust that
  never passed its checks. Changes arrive by PR, where `Server` runs. `release.sh`'s health
  check catches a build that won't start.
- **SQLite writes during a restart:** the queue and the server restart one after the other,
  and both stop gracefully, so a write in progress finishes or rolls back. Litestream
  replicates from the WAL, so it's unaffected.
- **cloudflared's forwarded headers:** if the framework reads a header cloudflared doesn't
  set, `request.ip()` returns `127.0.0.1`, and enquiry rate limits (which are per site, not
  per IP) are unaffected. Checked in the second action item.

## Decisions

- [ADR-041](../decisions/ADR-041-host-the-app-on-lightsail-behind-a-tunnel.md): host on Lightsail at `lofty.page` behind a Cloudflare Tunnel, built on a GitHub runner, with `__Host-` session cookies. It supersedes ADR-025 and amends ADR-015.
- [ADR-024](../decisions/ADR-024-use-sqlite-as-the-only-database.md): SQLite and Litestream.
- [ADR-016](../decisions/ADR-016-deploy-production-from-github-actions.md): deploys from
  `deploy.yml`.

## Settled

- **The app's address (2026-12-06):** `lofty.page`, with `www` redirecting to it. Lofty is
  the product, and `r2c2.site` will be the open-source project's site.

## Changes from the plan

- **No `scp`:** the deploy job streams the tarball over one SSH connection, which unpacks
  it into `releases/<sha>-<run id>-<attempt>` and runs the `release.sh` inside it.
  - A re-run gets its own folder, so it never overwrites the release that's serving.
  - `release.sh` ships with each release, so a change to it takes effect on that deploy.
- **The known-hosts line and the host are environment variables, not secrets.** Only the
  private key is a secret.
- **Proxy trust applies in every environment:** loopback is trusted everywhere, because
  only a local process can connect from it. There's no Rust test for it, because that
  would test the framework (AGENTS.md). The local dry run checks the forwarded scheme and
  the cookie instead.
- **The app units have `ConditionPathExists=/srv/r2c2/current`,** so before the first release
  the timer and the units are skipped quietly instead of failing every minute.
- **`setup.sh` creates an empty WAL database** when R2 has no replica, so Litestream always
  has a file to watch.
- **The home page is a someday task:** `add-lofty-public-home-page`.
- **The task stays in `active/`** until the production checks pass after the merge. A
  follow-up PR moves it to `done/` (the owner's call, 2026-12-06).
- **The local dry run** (2026-12-06, macOS, with a stand-in `sudo` that stopped and started
  the server):
  - `release.sh` migrated a fresh WAL database (23 tables) and put the release live. `/up`
    answered 200.
  - Behind forwarded headers, `/` redirected to `https://lofty.page/sign-in`, so the
    forwarded scheme and host were trusted.
  - The session cookie was `__Host-lofty_session` with `Secure`, `Path=/` and no `Domain`.
  - The built assets loaded, and a forged `Host` got 400.
  - A release that wouldn't start failed its health check. `current` went back to the
    previous release, which answered again, and the script exited 1.
  - Litestream 0.5.19 parsed the config, and a file replica restored all three rows. With
    no replica, `restore -if-replica-exists` exited 0 and wrote nothing.
- **Simplify review:**
  - The `__Host-` cookie moved from the env template into `src/config/session.rs`. It is set
    whenever `APP_URL` is `https`, along with the attributes the name needs. A test checks it,
    so a missing line in the VM's `.env` can't quietly turn the protection off.
  - The server's host and port are now written out in the env template.
  - The two jobs share one `if` through a YAML anchor.
  - The docs roll back by re-running an older release's `release.sh`, which keeps the health
    check.
