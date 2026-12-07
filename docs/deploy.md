# Deploying to production

Production has five parts, all deployed by `.github/workflows/deploy.yml` once CI passes on `master` (or by hand from the Actions tab with **Run workflow**):

| Part     | Where                                                                                                                                                                        | Deploy command                                         |
| -------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------ |
| Convex   | production deployment of project `r2c2`, US East ([ADR-007](decisions/ADR-007-run-convex-in-us-east.md))                                                                     | `vp exec convex deploy` in `packages/backend`          |
| Edge     | Worker `r2c2-edge-production`, route `*.lofty.page/*`                                                                                                                        | `vp run --filter edge deploy`                          |
| Loft     | Worker `r2c2-loft` at `https://r2c2-loft.stillscripts.workers.dev` ([ADR-010](decisions/ADR-010-host-the-loft-on-cloudflare-workers.md))                                     | `vp run --filter loft deploy`                          |
| Server   | The Laravel app at `https://lofty.page`, on a Lightsail VM behind a Cloudflare Tunnel ([ADR-041](decisions/ADR-041-host-the-app-on-lightsail-behind-a-tunnel.md))            | built on a GitHub runner, copied over SSH; see step 10 |
| Pipeline | Worker `r2c2-pipeline` at `https://r2c2-pipeline.stillscripts.workers.dev`, called by the Laravel server ([ADR-039](decisions/ADR-039-run-the-html-pipeline-in-a-worker.md)) | `vp run --filter pipeline deploy`                      |

Convex goes first so the schema and functions are live before the Workers call them. The server is built alongside, and goes out last, once the pipeline Worker it calls is live. A deploy step whose secrets aren't set yet skips with a notice instead of failing, so pushes before setup stay green. That also means the deploy that runs on merge skips if GitHub's secrets come later; run **Deploy** by hand once they're in.

The Loft stays off `lofty.page`: site pages are served from its subdomains and could set cookies for it ([ADR-015](decisions/ADR-015-give-each-site-a-lofty-page-address.md)). `workers.dev` is on the Public Suffix List, so it's safe there.

## One-time setup

Steps marked ✋ need the account owner. Run the `wrangler` commands from `apps/edge` (or `apps/loft` where noted) after `vp exec wrangler login`.

### 1. DNS ✋

1. In Cloudflare, add `lofty.page` as a zone (Free plan is enough). Turn **Bot Preference Sync** off: it prepends Cloudflare's rules to every site's `robots.txt`, and each site's own file should decide that. The AI bot settings on the same screen apply to every site on `*.lofty.page`.
2. Delete every record the scan imports from Vercel (`A` records to `216.198.79.x` and `64.29.17.x`, its `CAA` records and the `_domainconnect` CNAME). At Vercel, turn DNSSEC off if it's on, then change the domain's nameservers to the two Cloudflare gives you. The `.page` registry picked the change up within minutes; Cloudflare then marks the zone **Active**.
3. Add two proxied records that only exist so requests reach the Worker routes (Cloudflare flags `192.0.2.1` as unreachable, which is expected):
   - `A` `lofty.page` → `192.0.2.1`, proxied
   - `A` `*` → `192.0.2.1`, proxied
4. SSL/TLS mode: **Full (strict)**. Universal SSL covers `lofty.page` and `*.lofty.page`.

### 2. Storage

Created already (T23). For a fork, or to recreate them:

```bash
vp exec wrangler r2 bucket create r2c2-sites --location oc
vp exec wrangler kv namespace create R2C2_ROUTES_PROD   # put its id in env.production in wrangler.jsonc
```

### 3. Email ✋

In Resend, add the domain `mail.lofty.page` and copy the records it lists into the zone, typing names without the `lofty.page` suffix. They were a DKIM `TXT` (`resend._domainkey.mail`), two `CNAME`s for SPF and bounces (`send.mail`, `rsend.mail`) and an optional DMARC `TXT` (`_dmarc`). Set both CNAMEs to **DNS only**: Cloudflare proxies new CNAMEs by default, and a proxied one never verifies. Verification took a few minutes.

Then create an API key with **Sending access** on `mail.lofty.page` only.

### 4. Convex ✋

1. In the Convex dashboard for project `r2c2`, create the production deployment in **US East**.
2. Under its settings, generate a **production deploy key** with only `deployment:deploy`, which is all CI runs.
3. Set its environment (from `packages/backend`, `--prod` targets production). Leave `RESEND_TEST_MODE` unset until `mail.lofty.page` verifies, or real sends fail:

```bash
npx convex env set --prod SITES_DOMAIN lofty.page
npx convex env set --prod SITE_URL https://r2c2-loft.<account>.workers.dev   # after the first Loft deploy prints it
npx convex env set --prod BETTER_AUTH_SECRET "$(openssl rand -base64 32)"
npx convex env set --prod R2C2_SIGNING_SECRET "<new secret, also given to the edge>"
npx convex env set --prod TURNSTILE_SITE_KEY <site key>   # vp exec wrangler turnstile widget create r2c2-prod-forms --domain lofty.page --mode managed
npx convex env set --prod EMAIL_FROM "R2C2 <enquiries@mail.lofty.page>"
npx convex env set --prod RESEND_TEST_MODE false
npx convex env set --prod RESEND_API_KEY <key>
# R2: an R2 API token with Object Read & Write on r2c2-sites only (R2 › Manage API tokens; its
# create button can hang, so retry in a window without extensions)
npx convex env set --prod R2_ACCESS_KEY_ID …
npx convex env set --prod R2_SECRET_ACCESS_KEY …
npx convex env set --prod R2_ENDPOINT https://<account-id>.r2.cloudflarestorage.com
npx convex env set --prod R2_BUCKET r2c2-sites
# KV sync: an account API token with only Workers KV Storage: Edit (not the CI token below)
npx convex env set --prod CLOUDFLARE_API_TOKEN …
npx convex env set --prod CLOUDFLARE_ACCOUNT_ID <account-id>
npx convex env set --prod CLOUDFLARE_KV_NAMESPACE_ID e8b454708a764955b7cdc54d98f5a541
```

### 5. Worker secrets

Once both Workers exist (after the first deploy), set their secrets:

```bash
vp run --filter @workspace/backend secrets:sync
```

It copies `R2C2_SIGNING_SECRET` from Convex, fetches `TURNSTILE_SECRET` from the widget whose site key is on Convex, and takes both Convex URLs from the deployment. Then it pipes them to `wrangler secret bulk`: the edge gets `R2C2_SIGNING_SECRET`, `TURNSTILE_SECRET` and `SERVER_URL` (`https://lofty.page`, where it posts enquiries), and the Loft gets `VITE_CONVEX_URL` and `CONVEX_SITE_URL`. Nothing is written to disk or printed. Run it again after rotating any of them.

### 6. GitHub ✋

Create a Cloudflare API token for deploys from the **Edit Cloudflare Workers** template, on your account and with its zone policy changed from all zones to **Specific zone › `lofty.page`**. The deploys need its Workers Scripts and Workers Routes permissions; the rest come with the template.

Do this only once the zone is **Active**, because the edge deploy fails while its routes point at a zone that doesn't exist yet. Then, in the repo's **Settings › Environments**, create `production`, limit its deployment branches to `master`, and add:

| Kind     | Name                    | Value                         |
| -------- | ----------------------- | ----------------------------- |
| Secret   | `CONVEX_DEPLOY_KEY`     | the production deploy key     |
| Secret   | `CLOUDFLARE_API_TOKEN`  | the deploy token above        |
| Variable | `CLOUDFLARE_ACCOUNT_ID` | the account id                |
| Variable | `VITE_CONVEX_URL`       | `https://<prod>.convex.cloud` |

### 7. The pipeline's secret ✋

The pipeline Worker answers only callers that hold its secret. From `apps/pipeline`, set it, then give the same value to the Laravel server as `HTML_PIPELINE_SECRET`, with `HTML_PIPELINE_URL` set to the Worker's URL. Cloudflare never shows a secret again, so keep the value as you set it:

```bash
secret=$(openssl rand -hex 32); echo "$secret" | vp exec wrangler secret put PIPELINE_SECRET; echo "$secret"
```

Only the Laravel server uses this secret, so if the value is lost, run the command again and update the server's `.env`.

`wrangler` is installed in `apps/edge`, `apps/loft` and `apps/pipeline` only. `vp exec wrangler` at the repo root answers "Command 'wrangler' not found".

### 8. The Laravel server's enquiry settings ✋

The server takes enquiries at `POST /api/enquiries`, signed by the edge as Convex's intake is. Give it the edge's `R2C2_SIGNING_SECRET` (the one step 4 set on Convex). Without it, intake answers 503. Enquiry emails go through the `resend` mailer: set `MAIL_MAILER=resend`, `RESEND_API_KEY` and `MAIL_FROM_ADDRESS`. Set `RESEND_TEST_MODE=false` only once `mail.lofty.page` verifies. Until then, every email goes to Resend's test inbox. Intake rate-limits each site through the cache, so use the database or Redis cache store rather than memory. The edge posts there once its `SERVER_URL` points at the server ([Cut the edge over to Laravel](#cut-the-edge-over-to-laravel)).

### 9. Laravel staff commands

Staff make sites, add people to them and load a site's source folder with three commands. On the VM, run them as `r2c2` from the live release, which links the shared `.env`. Use `ssh -t`, so there's a terminal: a new account is asked for a name and a password at a hidden prompt, so with `-n` or no terminal an email that has no account is refused. Locally, `cargo run --` in `apps/server` stands in for `./server`.

```bash
ssh -t ubuntu@<vm-ip>
sudo -u r2c2 -i
cd /srv/r2c2/current
./server site:create "Harbour Bakery" --owner owner@example.com
./server site:add-member harbour-bakery editor@example.com   # --role owner for another owner
```

A site's first member always becomes its owner. After that, owners manage members and the name themselves, through the MCP tools.

**The R2C2 site.** `site:import <slug> <folder>` loads a folder like `sites/r2c2`: `theme.css` as the site's theme, and each `*.html` file as a page's draft (`index.html` is `/`, `about.html` is `/about`). `--publish` publishes every page too, as the site's first owner. Each page is checked by the pipeline Worker, so `HTML_PIPELINE_URL` and its secret must be set (step 7). Importing again overwrites the drafts, and with `--publish` makes new versions. To create it in production, owned by your account (sign up at `lofty.page` first, so you're the admin):

```bash
scp -r sites/r2c2 ubuntu@<vm-ip>:/tmp/r2c2-site   # from the repo root
ssh -t ubuntu@<vm-ip>
sudo -u r2c2 -i
cd /srv/r2c2/current
./server site:create R2C2 --owner you@example.com
./server site:import r2c2 /tmp/r2c2-site --publish
exit
sudo rm -r /tmp/r2c2-site
```

The site lives at `r2c2.lofty.page` and stays on the coming-soon page until it's launched: ask your AI to `launch_site` over MCP. Publishing queues an edge sync, which is skipped until the server has the edge's R2 and Cloudflare settings: see [Cut the edge over to Laravel](#cut-the-edge-over-to-laravel).

### 10. The Laravel server ✋

The app runs on one Amazon Lightsail instance in Sydney ([ADR-041](decisions/ADR-041-host-the-app-on-lightsail-behind-a-tunnel.md)). Each deploy builds it on a GitHub runner, copies it to the VM over SSH and switches to it with `apps/server/deploy/release.sh`. Visitors reach it only through a Cloudflare Tunnel. The VM is set up from `apps/server/deploy/setup.sh`, and its database is backed up to R2 by Litestream.

1. **AWS account.** Turn on MFA for the root user. Upgrade from the Free plan to the **Paid plan**, which keeps the sign-up credits but stops the account expiring after 6 months. Add a budget alert under **Billing › Budgets**.
2. **The instance.** In Lightsail, create an instance:
   - region **Sydney (ap-southeast-2)**;
   - platform **Linux operating system**, blueprint **Ubuntu 24.04 LTS**;
   - your own SSH key, uploaded under **Advanced settings**, for the `ubuntu` user;
   - plan type **General purpose**, network **Dual-stack**, the 1 GB plan;
   - named `r2c2-production`, with automatic snapshots off, because Litestream backs up the database.

   Then, on its **Networking** tab, attach a static IP, which is free while attached. Delete the HTTP (80) rules in both the IPv4 and IPv6 firewalls, keeping only SSH (22). Check you can sign in with `ssh ubuntu@<vm-ip>`.

   The plans are x86_64, which is why `build-server` runs on `ubuntu-24.04`. Don't pick the IPv6-only plans: GitHub's runners and `github.com` have no IPv6, so deploys and `setup.sh` would fail.

3. **The deploy key.** On your machine, make a key for GitHub Actions:

   ```bash
   ssh-keygen -t ed25519 -N '' -C r2c2-deploy -f ~/.ssh/r2c2-deploy
   ```

   Step 7 needs the VM's host key too. `ssh-keyscan` prints a `#` comment first, and only the line starting `<vm-ip> ssh-ed25519` belongs in GitHub.

4. **The backup bucket.** Create a private R2 bucket for the backups, and an R2 API token with **Object Read & Write** on that bucket only:

   ```bash
   vp exec wrangler r2 bucket create r2c2-backups --location oc
   ```

5. **The tunnel.** In Cloudflare, under **Zero Trust › Networks › Tunnels**, create a tunnel named `r2c2` (cloudflared). Copy its token, the long string after `--token` in the install command the wizard shows. Don't run that command on your own machine: `setup.sh` installs the connector on the VM. If you did run it, remove it with `sudo cloudflared service uninstall`, so the tunnel has only the VM's `linux_amd64` replica.

   The wizard's **Continue** stays disabled until a connector is online. You can close it and add the route later from the tunnel's **Published application routes** tab. Then:
   - Give the tunnel the public hostname `lofty.page` with service `http://127.0.0.1:8000`. Use `127.0.0.1`, not `localhost`, which can resolve to IPv6.
   - The route can't add the root's DNS record while the placeholder `A lofty.page → 192.0.2.1` exists. Edit that record into a proxied `CNAME lofty.page → <tunnel-id>.cfargotunnel.com`, or delete it and save the route again. Keep the `A *` record: it covers `www`.
   - Under **Rules › Redirect Rules**, add a redirect from `https://www.lofty.page/*` to `https://lofty.page/${1}`, 301, keeping the query string. The form rejects a source without a protocol, such as `*://…`. Redirect rules run before the edge's `*.lofty.page/*` route.
   - Leave the edge Worker's `lofty.page/*` route under **Workers Routes** until step 8. While it's there, the root keeps answering the edge's 404. Once it's gone, the root answers 502 until the first release is up.

6. **Set up the VM.** From the repo root on your machine, copy the deploy folder and the deploy key's public half over, then run the script:

   ```bash
   scp -r apps/server/deploy ~/.ssh/r2c2-deploy.pub ubuntu@<vm-ip>:
   ssh ubuntu@<vm-ip> sudo ./deploy/setup.sh r2c2-deploy.pub
   ```

   The first run installs packages and creates the `r2c2` user and `/srv/r2c2`. Then it lists the three files still missing. Sign in with `ssh ubuntu@<vm-ip>` and add them as below. In `nano`, paste with Cmd+V, then save and close with Ctrl+O, Enter, Ctrl+X.
   - **The app's `.env`.** Start from the whole template, not an empty file: it holds `DATABASE_URL`, `APP_URL`, `SERVER_PORT` and the other settings the app needs. Without `DATABASE_URL`, the deploy's migrate fails with "unable to open database file".

     ```bash
     sudo install -o r2c2 -g r2c2 -m 600 deploy/env.production.example /srv/r2c2/shared/.env
     sudo nano /srv/r2c2/shared/.env
     ```

     Then fill in the five blanks:

     | Key                    | Where it comes from                                                   |
     | ---------------------- | --------------------------------------------------------------------- |
     | `APP_KEY`              | `cargo run -- key:generate --show` in `apps/server`, on your machine  |
     | `R2C2_SIGNING_SECRET`  | `npx convex env get --prod R2C2_SIGNING_SECRET` in `packages/backend` |
     | `TURNSTILE_SITE_KEY`   | `npx convex env get --prod TURNSTILE_SITE_KEY`                        |
     | `RESEND_API_KEY`       | `npx convex env get --prod RESEND_API_KEY`                            |
     | `HTML_PIPELINE_SECRET` | the value step 7 printed                                              |

   - **`/etc/litestream.env`**, `root:r2c2`, mode 640, with the R2 token from step 4:

     ```
     LITESTREAM_ACCESS_KEY_ID=<the token's access key id>
     LITESTREAM_SECRET_ACCESS_KEY=<the token's secret access key>
     R2_BACKUP_ENDPOINT=https://<account-id>.r2.cloudflarestorage.com
     ```

     ```bash
     sudo nano /etc/litestream.env && sudo chown root:r2c2 /etc/litestream.env && sudo chmod 640 /etc/litestream.env
     ```

   - **`/etc/cloudflared/tunnel-token`**, mode 600, holding only the token from step 5:

     ```bash
     sudo mkdir -p /etc/cloudflared && sudo nano /etc/cloudflared/tunnel-token && sudo chmod 600 /etc/cloudflared/tunnel-token
     ```

   Then run `sudo ./deploy/setup.sh` again. The second run restores the database from R2 if a backup exists. Otherwise it starts an empty one ("No replica in R2 yet"). It then starts Litestream and the tunnel. `systemctl is-active litestream cloudflared r2c2-schedule.timer` should print `active` three times. The app itself starts with the first deploy.

   Each run also installs every pending update, and `unattended-upgrades` applies security updates daily after that. If the script ends by asking for a restart, run `sudo reboot`. Lightsail's console shows security banners, such as "PHP update recommended", for every instance. The Ubuntu blueprint has no PHP, so that one doesn't apply.

7. **GitHub.** In **Settings › Environments › production**, add these, copying each value on your machine:

   | Kind     | Name                     | Copy it with                                           |
   | -------- | ------------------------ | ------------------------------------------------------ |
   | Secret   | `DEPLOY_SSH_KEY`         | `pbcopy < ~/.ssh/r2c2-deploy`, the whole private key   |
   | Variable | `DEPLOY_SSH_KNOWN_HOSTS` | `ssh-keyscan -t ed25519 <vm-ip> 2>/dev/null \| pbcopy` |
   | Variable | `DEPLOY_HOST`            | the VM's public IP                                     |

   Check the deploy key signs in: `ssh -i ~/.ssh/r2c2-deploy r2c2@<vm-ip> whoami` prints `r2c2`.

8. **Go live.** Delete the edge's `lofty.page/*` Workers Route (step 5), then merge, or run **Deploy** by hand. Once it's green, `curl -sI https://lofty.page/up` answers 200.

   The first `build-server` takes about 7 minutes, because rust-cache starts empty. After that it rebuilds only the server's own crates, in a minute or two, until `Cargo.lock` or the toolchain changes.

   If `deploy-server` fails, read its log and rerun only the failed job once it's fixed. The build doesn't run again:

   ```bash
   gh run view <run-id> --log-failed
   gh run rerun <run-id> --failed
   ```

   A failed release never switches `current`, so the previous release (or none) keeps serving. `/up` answering 502 means the tunnel reaches the VM but nothing listens on port 8000 yet.

Edge sync is off while `.env` leaves any R2 or KV key blank. [Cut the edge over to Laravel](#cut-the-edge-over-to-laravel) fills them in.

#### Logs, rollback and the restore drill

```bash
ssh ubuntu@<vm-ip>
journalctl -u r2c2-server -u r2c2-queue -u r2c2-schedule -f     # the app's logs
journalctl -u litestream -u cloudflared --since today
ls -lt /srv/r2c2/releases                                       # the last 5 releases, newest first
```

To roll back, run an older release's own `release.sh`. It switches to that release, restarts and checks `/up`, as a deploy does. The older binary then runs against the newer schema, so check that the migrations in between are additive:

```bash
sudo -u r2c2 /srv/r2c2/releases/<older-id>/release.sh <older-id>
```

Prove the backup restores, now and after any change to Litestream:

```bash
sudo -u r2c2 bash -c 'set -a; . /etc/litestream.env; litestream restore -config /etc/litestream.yml -o /tmp/check.sqlite /srv/r2c2/shared/storage/app/database.sqlite'
sqlite3 /tmp/check.sqlite 'pragma integrity_check; select count(*) from users;' && sudo rm /tmp/check.sqlite   # the copy belongs to r2c2
```

To rebuild the VM, create a new one, update the tunnel's token if you made a new tunnel, and follow steps 6 to 8. `setup.sh` restores the database before anything starts.

## First deploy

1. Run **Deploy** from the Actions tab (or `gh workflow run deploy.yml`). The Loft step prints its `workers.dev` URL.
2. Set `SITE_URL` on Convex to that origin, then run `vp run --filter @workspace/backend secrets:sync` (step 5). The Workers pick their secrets up straight away, with no second deploy.

## Going live

From `packages/backend`:

```bash
vp exec convex run --prod sites:create '{"name": "R2C2", "slug": "r2c2"}'
vp exec convex run --prod staff:create '{"email": "…", "name": "…", "password": "…", "site": "r2c2"}'
vp run site:import -- r2c2 --prod   # add --into <slug> to load sites/r2c2 into a site with another slug
vp exec convex run --prod domains:attach '{"slug": "r2c2", "hostname": "lofty.page", "kind": "primary"}'
vp exec convex run --prod domains:attach '{"slug": "r2c2", "hostname": "www.lofty.page", "kind": "redirect"}'
```

Then sign in to the Loft, publish each page and take the site live. `r2c2.lofty.page` and `www.lofty.page` now redirect to `lofty.page`.

## Cut the edge over to Laravel

Once, to move the edge from Convex to the Laravel server ([plan](plans/cut-edge-over-to-laravel.md)). Afterwards the edge posts every enquiry to `https://lofty.page/api/enquiries`, and the server writes its own sites' files to R2 and their host entries to KV. Convex keeps writing the entries of the sites it published, such as `r2c2-site.lofty.page`, until `remove-convex-backend`. Their pages still load, but their forms stop working: the server doesn't know Convex's site IDs, so it answers 404.

1. **Check the server's enquiry settings (step 8).** On the VM, `/srv/r2c2/shared/.env` must hold the same `R2C2_SIGNING_SECRET` as the edge and the same `TURNSTILE_SITE_KEY` as Convex. From `packages/backend`, `vp exec convex env get --prod <name>` prints each one to compare.
2. **Give the edge its `SERVER_URL` before the deploy.** The new edge code reads only `SERVER_URL`, and the forms route answers 503 until it's set. The running code ignores the new name, so set it first, from `apps/edge`:

   ```bash
   echo https://lofty.page | vp exec wrangler secret put SERVER_URL --env production
   ```

3. **Merge the PR.** The **Deploy** workflow ships the new edge. Then remove the old secret, from `apps/edge`:

   ```bash
   vp exec wrangler secret delete CONVEX_SITE_URL --env production
   ```

4. **Turn on edge sync.** Add the edge block from `apps/server/deploy/env.production.example` to the VM's `.env`. Convex's own values work: from `packages/backend`, `vp exec convex env get --prod R2_ACCESS_KEY_ID` (and `R2_SECRET_ACCESS_KEY`, `R2_ENDPOINT`, `CLOUDFLARE_ACCOUNT_ID`, `CLOUDFLARE_API_TOKEN`) prints each one. Then restart the server and the queue worker, which runs the sync jobs:

   ```bash
   ssh ubuntu@<vm-ip>
   sudo -u r2c2 nano /srv/r2c2/shared/.env
   sudo systemctl restart r2c2-server r2c2-queue
   ```

5. **Publish the R2C2 site.** Load the latest `sites/r2c2` and push it to the edge. If the site doesn't exist yet, run `site:create` first (step 9).

   ```bash
   scp -r sites/r2c2 ubuntu@<vm-ip>:/tmp/r2c2-site   # from the repo root
   ssh -t ubuntu@<vm-ip>
   sudo -u r2c2 -i
   cd /srv/r2c2/current
   ./server site:import r2c2 /tmp/r2c2-site --publish
   ./server edge:sync r2c2                             # prints "Synced `r2c2` at revision N."
   exit
   sudo rm -r /tmp/r2c2-site
   ```

6. **Launch it**, if it isn't already: ask your AI to `launch_site` for `r2c2` over MCP. Until then, `r2c2.lofty.page` shows the coming-soon page.
7. **Check it end to end.** KV and the Worker's cache can take about 60 seconds to catch up.
   - `curl -sI https://r2c2.lofty.page/ | head -1` answers `HTTP/2 200`, and the page matches `sites/r2c2/index.html`.
   - Send the contact form on `r2c2.lofty.page`. Its email arrives (in Resend's test inbox while `RESEND_TEST_MODE=true`). `journalctl -u r2c2-server -f` shows the `POST /api/enquiries`.
   - Change a page over MCP, publish it, and see the change live.

To roll back, point the edge at Convex again: Convex's intake takes the same path and signature.

```bash
vp exec convex env get --prod CONVEX_SITE_URL     # from packages/backend
echo <that url> | vp exec wrangler secret put SERVER_URL --env production   # from apps/edge
```

## Smoke checks

```bash
curl -sI https://lofty.page/ | grep -iE 'cf-cache-status|content-security-policy|strict-transport-security|x-content-type-options'
curl -sI https://lofty.page/ | grep -i cf-cache-status     # HIT on the second request
curl -sI https://www.lofty.page/about | grep -iE '^(HTTP|location)'   # 301 to https://lofty.page/about
curl -sI https://nobody.lofty.page/ | head -1               # 404
```

- Send the contact form on `lofty.page` and check the enquiry email arrives and shows in the Loft's inbox.
- Sign out of the Loft and back in.

## Cache purge re-test

[ADR-011](decisions/ADR-011-workers-cache-without-purge.md) parked purge after it failed on `workers.dev`. To re-test on the zone (from `apps/edge`):

```bash
vp run spike:deploy:zone                 # route spike.lofty.page/*, more specific than *.lofty.page/*
vp run spike:check -- https://spike.lofty.page
vp run spike:delete
```

If purge works, bring back `add-signed-purge-route` (T08) and replace ADR-011.
