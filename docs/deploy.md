# Deploying to production

Production has three parts, all deployed by `.github/workflows/deploy.yml` once CI passes on `master` (or by hand from the Actions tab with **Run workflow**):

| Part     | Where                                                                                                                                                                        | Deploy command                                         |
| -------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------ |
| Edge     | Worker `r2c2-edge-production`, route `*.lofty.page/*`                                                                                                                        | `vp run --filter edge deploy`                          |
| Server   | The Laravel app at `https://lofty.page`, on a Lightsail VM behind a Cloudflare Tunnel ([ADR-041](decisions/ADR-041-host-the-app-on-lightsail-behind-a-tunnel.md))            | built on a GitHub runner, copied over SSH; see step 10 |
| Pipeline | Worker `r2c2-pipeline` at `https://r2c2-pipeline.stillscripts.workers.dev`, called by the Laravel server ([ADR-039](decisions/ADR-039-run-the-html-pipeline-in-a-worker.md)) | `vp run --filter pipeline deploy`                      |

The two Workers go first. The server is built alongside, and goes out last, once the pipeline Worker it calls is live. A deploy step whose secrets aren't set yet skips with a notice instead of failing, so pushes before setup stay green. That also means the deploy that runs on merge skips if GitHub's secrets come later; run **Deploy** by hand once they're in.

## One-time setup

Steps marked ✋ need the account owner. Run the `wrangler` commands from `apps/edge` after `vp exec wrangler login`.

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

In Resend, add the domain `mail.lofty.page` and copy the records it lists into the zone, typing names without the `lofty.page` suffix. They were a DKIM `TXT` (`resend._domainkey.mail`), two `CNAME`s for SPF and bounces (`send.mail`, `rsend.mail`) and an optional DMARC `TXT` (`_dmarc`). Use the DMARC record below instead of Resend's: a domain with two `_dmarc` records has no working policy. Set both CNAMEs to **DNS only**: Cloudflare proxies new CNAMEs by default, and a proxied one never verifies. Verification took a few minutes.

Then create an API key with **Sending access** on `mail.lofty.page` only.

#### Keeping email out of junk ✋

The app sends from `noreply@mail.lofty.page` (`MAIL_FROM_ADDRESS`, step 10). Enquiry emails set Reply-To to the visitor, so replies still reach a person. Resend's DKIM and SPF records above sign the mail, but mail providers, Outlook especially, also want to see a DMARC policy that tells them to act on mail that fails those checks. With `p=none` they treat the domain as unprotected, and a new domain's first emails go to Junk.

In Cloudflare, under the zone's **Email › DMARC Management**, turn it on. It gives you a report address and a dashboard of who sends as `lofty.page`. Then set these two `TXT` records under **DNS › Records**:

| Name     | Content                                                                    | Why                                                                                                 |
| -------- | -------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------- |
| `_dmarc` | `v=DMARC1; p=quarantine; adkim=r; aspf=r; rua=mailto:<the report address>` | Mail that fails DKIM and SPF goes to junk. The subdomain `mail.lofty.page` inherits this policy.    |
| `@`      | `v=spf1 -all`                                                              | `lofty.page` itself sends no mail, so nobody can send as it. This doesn't affect `mail.lofty.page`. |

Only Resend sends as the domain, so `quarantine` is safe straight away. After a couple of weeks of clean reports in DMARC Management, move to `p=reject`.

Reputation builds with use. Until then, an email that lands in Junk should be marked **Not junk**, which teaches that provider to trust the sender. Resend's open and click tracking stay off, because tracking rewrites links to another domain, and filters count that against an email.

### 4. Turnstile ✋

Create the widget that guards every site's forms. Its site key goes in the server's `.env` as `TURNSTILE_SITE_KEY` (step 10), which renders it on published forms, and step 5 gives the edge its secret:

```bash
vp exec wrangler turnstile widget create r2c2-prod-forms --domain lofty.page --mode managed
```

### 5. Worker secrets

Once the edge exists (after the first deploy) and the VM's `.env` is filled in (step 10), set the edge's secrets from the server's:

```bash
vp run --filter edge secrets:sync <vm-ip>
```

It reads `R2C2_SIGNING_SECRET` and `TURNSTILE_SITE_KEY` from `/srv/r2c2/shared/.env` over SSH as `r2c2`, with the deploy key from step 10 (`~/.ssh/r2c2-deploy`), and fetches `TURNSTILE_SECRET` from the widget with that site key. Then it pipes both secrets to `wrangler secret bulk`. Nothing is written to disk or printed. Run it again after rotating either of them.

### 6. GitHub ✋

Create a Cloudflare API token for deploys from the **Edit Cloudflare Workers** template, on your account and with its zone policy changed from all zones to **Specific zone › `lofty.page`**. The deploys need its Workers Scripts and Workers Routes permissions; the rest come with the template. It also needs to purge the cache: after each release the deploy purges `https://lofty.page/`, which Cloudflare otherwise keeps for a year (step 11). The token is an account token (`r2c2_ci_deploy`, under **Manage account → Account API tokens**, not My Profile). Edit it, open its `lofty.page` policy, search the permission groups for "purge", tick **Cache & Performance → Cache → Purge**, and save. The token's value doesn't change.

Do this only once the zone is **Active**, because the edge deploy fails while its routes point at a zone that doesn't exist yet. Then, in the repo's **Settings › Environments**, create `production`, limit its deployment branches to `master`, and add:

| Kind     | Name                    | Value                                                       |
| -------- | ----------------------- | ----------------------------------------------------------- |
| Secret   | `CLOUDFLARE_API_TOKEN`  | the deploy token above                                      |
| Variable | `CLOUDFLARE_ACCOUNT_ID` | the account id                                              |
| Variable | `CLOUDFLARE_ZONE_ID`    | the `lofty.page` zone id, from the zone's **Overview** page |

### 7. The pipeline's secret ✋

The pipeline Worker answers only callers that hold its secret. From `apps/pipeline`, set it, then give the same value to the Laravel server as `HTML_PIPELINE_SECRET`, with `HTML_PIPELINE_URL` set to the Worker's URL. Cloudflare never shows a secret again, so keep the value as you set it:

```bash
secret=$(openssl rand -hex 32); echo "$secret" | vp exec wrangler secret put PIPELINE_SECRET; echo "$secret"
```

Only the Laravel server uses this secret, so if the value is lost, run the command again and update the server's `.env`.

`wrangler` is installed in `apps/edge` and `apps/pipeline` only. `vp exec wrangler` at the repo root answers "Command 'wrangler' not found".

### 8. The Laravel server's enquiry settings ✋

The server takes enquiries at `POST /api/enquiries`, signed by the edge. Its `R2C2_SIGNING_SECRET` (step 10) is the source of the edge's copy, which step 5 sets. Without it, intake answers 503. Enquiry and verification emails go through the `resend` mailer: set `MAIL_MAILER=resend`, `RESEND_API_KEY` and `MAIL_FROM_ADDRESS`. Set `RESEND_TEST_MODE=false` only once `mail.lofty.page` verifies. Until then, every email goes to Resend's test inbox. To keep email out of junk folders, see step 3. Intake rate-limits each site through the cache, so use the database or Redis cache store rather than memory. The edge posts there through its `SERVER_URL` var, in `apps/edge/wrangler.jsonc`.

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

The site lives at `r2c2.lofty.page` and stays on the coming-soon page until it's launched: ask your AI to `launch_site` over MCP. Publishing queues an edge sync, which is skipped until the server has the edge's R2 and Cloudflare settings (step 10). To push a site again by hand, run `./server edge:sync r2c2` (or `--behind` or `--all`).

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

     Then fill in the blanks:

     | Key                                        | Where it comes from                                                                                                                                 |
     | ------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------- |
     | `APP_KEY`                                  | `cargo run -- key:generate --show` in `apps/server`, on your machine                                                                                |
     | `R2C2_SIGNING_SECRET`                      | `openssl rand -hex 32`; step 5 gives the edge the same one                                                                                          |
     | `TURNSTILE_SITE_KEY`                       | the widget from step 4                                                                                                                              |
     | `RESEND_API_KEY`                           | the key from step 3                                                                                                                                 |
     | `HTML_PIPELINE_SECRET`                     | the value step 7 printed                                                                                                                            |
     | `R2_ACCESS_KEY_ID`, `R2_SECRET_ACCESS_KEY` | an R2 API token with **Object Read & Write** on `r2c2-sites` only (R2 › Manage API tokens; its create button can hang, so retry without extensions) |
     | `R2_ENDPOINT`, `CLOUDFLARE_ACCOUNT_ID`     | your Cloudflare account id                                                                                                                          |
     | `CLOUDFLARE_API_TOKEN`                     | an account API token with only **Workers KV Storage: Edit**, not the deploy token from step 6                                                       |

     Leave any of the last five blank and the server still publishes, but nothing reaches the edge. After changing `.env`, run `sudo systemctl restart r2c2-server r2c2-queue`: the queue worker runs the edge syncs.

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

#### Logs, rollback and the restore drill

```bash
ssh ubuntu@<vm-ip>
journalctl -u r2c2-server -u r2c2-queue -u r2c2-schedule -f     # the app's logs
journalctl -u litestream -u cloudflared --since today
ls -lt /srv/r2c2/releases                                       # the last 5 releases, newest first
```

The server and the queue worker refuse to start while their release has migrations the database hasn't run, and the error in `journalctl -u r2c2-server` (or `-u r2c2-queue`) names them. `release.sh` migrates first, so a deploy only meets this if that step was skipped: run `./server migrate --force` in `/srv/r2c2/current` as `r2c2`. A database ahead of the release is fine, so a rollback still starts.

To roll back, run an older release's own `release.sh`. It switches to that release, restarts and checks `/up`, as a deploy does. The older binary then runs against the newer schema, so check that the migrations in between are additive:

```bash
sudo -u r2c2 /srv/r2c2/releases/<older-id>/release.sh <older-id>
```

Prove the backup restores, now and after any change to Litestream:

```bash
sudo -u r2c2 bash -c 'set -a; . /etc/litestream.env; litestream restore -config /etc/litestream.yml -o /tmp/check.sqlite /srv/r2c2/shared/storage/app/database.sqlite'
sqlite3 /tmp/check.sqlite 'pragma integrity_check; select count(*) from users;' && sudo rm /tmp/check.sqlite   # the copy belongs to r2c2
```

A new setting in `deploy/env.production.example` doesn't reach a running VM: its `.env` was copied once and each release only links it. Add the line to `/srv/r2c2/shared/.env` by hand, then `sudo systemctl restart r2c2-server`. `SERVER_IDLE_TIMEOUT=120` (laravel-rust 0.3) is one such line.

To rebuild the VM, create a new one, update the tunnel's token if you made a new tunnel, and follow steps 6 to 8. `setup.sh` restores the database before anything starts.

### 11. Cache the home page ✋

`lofty.page/` is the public home page, the same for every visitor and with no cookies, so Cloudflare can serve it while the VM is down. Cloudflare doesn't cache HTML unless a rule says so. In the dashboard, open the `lofty.page` zone, then **Caching → Cache Rules → Create rule**:

- **Rule name:** `Home page`
- **When incoming requests match:** a custom filter expression, `(http.host eq "lofty.page" and http.request.uri.path eq "/")`
- **Then:** Cache eligibility **Eligible for cache**. Leave Edge TTL and Browser TTL on **Use cache-control header if present**, so the app's `Cache-Control` decides: Cloudflare keeps the page until the deploy workflow purges it after a release (step 6), and serves stale copies for a week if the VM is down.

Only `/` matches, so no Loft page can ever be cached. The Loft lives at `/home` and sends `x-robots-tag: noindex`.

### 12. Give every site a revision ✋

The edge caches a site's pages under its revision, which comes from the site's KV entry ([ADR-043](decisions/ADR-043-key-the-edge-cache-on-the-site-revision.md)), so a publish starts a fresh cache. Entries written before that have no revision and share revision `0` until the site's next sync. Once, after the release that added revisions, sync every site from `/srv/r2c2/current` on the VM:

```bash
./server edge:sync --all
```

### 13. Client domains ✋

Owners can move a site to a domain of their own ([ADR-044](decisions/ADR-044-serve-client-domains-through-cloudflare-for-saas.md)). Each one is a Cloudflare for SaaS custom hostname on the `lofty.page` zone, pointed by a CNAME at `domains.lofty.page`. Do these in order, and do the first two **before** the release that adds the `*/*` route deploys. Without the `lofty.page/*` exclusion, that route sends the Loft to the edge. Without Cloudflare for SaaS, Cloudflare refuses the route ("You cannot use a wildcard host without Cloudflare for SaaS", code 10022) and the deploy fails before the server ships.

1. **Keep the Loft off the edge.** In the `lofty.page` zone, open **Workers Routes** (`https://dash.cloudflare.com/?to=/:account/:zone/workers`) and add the route `lofty.page/*` with Worker **None**. The more specific route wins, so `*/*` never reaches the Loft.
2. **Turn on Cloudflare for SaaS.** In the zone, open **SSL/TLS › Custom Hostnames** (`https://dash.cloudflare.com/?to=/:account/:zone/ssl-tls/custom-hostnames`) and enable it. The first 100 custom hostnames are free, then $0.10 a month each. If a deploy already failed on the route, re-run it now (`gh run rerun <run-id>`).
3. **The fallback origin.** Under **DNS › Records**, add a proxied `AAAA domains → 100::`. Then, back in **Custom Hostnames**, set the fallback origin to `domains.lofty.page` and wait for it to show **Active**. The `*.lofty.page/*` route sends that hostname to the edge, so it never needs an origin of its own.
4. **The server's token.** Edit the server's `CLOUDFLARE_API_TOKEN` account token (`r2c2_prod_kv_token`) (`https://dash.cloudflare.com/?to=/:account/api-tokens`) to add **Zone › SSL and Certificates › Edit** on `lofty.page` and **Account › Turnstile › Edit**. Its value doesn't change.
5. **The zone id.** Copy the zone id from the zone's **Overview** page into `/srv/r2c2/shared/.env` on the VM as `CLOUDFLARE_ZONE_ID`, then run `sudo systemctl restart r2c2-server r2c2-queue`. The scheduled check reads it on its next run.
6. **Check the Loft.** Once the release is out, `curl -sI https://lofty.page/up` still answers 200. A 404 means `*/*` caught the Loft: check the route from 1.

The server checks pending domains every minute and verifies each one once Cloudflare has issued its certificate. It also lists each verified client domain on the Turnstile widget, so forms on it pass. A free widget allows 10 hostnames, and `lofty.page` takes one.

#### Root domains ✋

A root domain such as `r2c2.site` can't be a custom hostname without Cloudflare Enterprise, so it points an A record at the VM instead, where Caddy gets it a certificate and the app redirects it to the site's primary domain ([ADR-045](decisions/ADR-045-redirect-root-client-domains-through-caddy.md)). Once the release with Caddy is out:

1. **Open the VM's firewall.** On the Lightsail instance's **Networking** tab (`https://lightsail.aws.amazon.com/ls/webapp/ap-southeast-2/instances/r2c2-production/networking`), add **HTTP (80)** and **HTTPS (443)** to the IPv4 firewall. Leave the IPv6 one at SSH only: root domains are IPv4 only.
2. **Install Caddy.** From the repo root, copy the deploy folder over and run the script again. It installs Caddy and its `Caddyfile`, and opens the same ports in `ufw` if it's on:

   ```bash
   scp -r apps/server/deploy ubuntu@<vm-ip>:
   ssh ubuntu@<vm-ip> sudo ./deploy/setup.sh
   ```

3. **The address.** Add the VM's static IP to `/srv/r2c2/shared/.env` as `ROOT_DOMAIN_IP`, then run `sudo systemctl restart r2c2-server r2c2-queue`. Until it's set, `add_domain` gives root domains no record to add.
4. **Check it.** On the VM, `curl -s -o /dev/null -w '%{http_code}\n' 'http://127.0.0.1:8000/domains/allowed?domain=example.com'` prints 404, and `systemctl is-active caddy` prints `active`. Once a site has added a root domain and its A record is in, `curl -sI http://<root>/` answers 301 to the site's primary domain.

The static IP is now in customers' DNS: keep it attached, and move it to any VM that replaces this one.

## First deploy

1. Run **Deploy** from the Actions tab (or `gh workflow run deploy.yml`).
2. Run `vp run --filter edge secrets:sync <vm-ip>` (step 5). The edge picks its secrets up straight away, with no second deploy.

## Going live

Sign up at `lofty.page`, create the R2C2 site and publish it (step 9), then ask your AI to `launch_site` for `r2c2` over MCP. Until then, `r2c2.lofty.page` shows the coming-soon page. KV and the Worker's cache can take about 60 seconds to catch up.

## Smoke checks

```bash
curl -sI https://r2c2.lofty.page/ | grep -iE 'cf-cache-status|content-security-policy|strict-transport-security|x-content-type-options'
curl -sI https://r2c2.lofty.page/ | grep -i cf-cache-status     # HIT on the second request
curl -sI https://www.lofty.page/about | grep -iE '^(HTTP|location)'   # 301 to https://lofty.page/about
curl -sI https://nobody.lofty.page/ | head -1                   # 404
curl -sI https://lofty.page/up | head -1                        # 200, the Laravel app
curl -sI https://lofty.page/ | grep -i cf-cache-status        # HIT on the second request (step 11)
curl -s https://r2c2.lofty.page/ | head -c 300; curl -s https://<another-site>.lofty.page/ | head -c 300   # different pages: sites never share a cache entry
```

- Send the contact form on `r2c2.lofty.page` and check the enquiry email arrives (in Resend's test inbox while `RESEND_TEST_MODE=true`). `journalctl -u r2c2-server -f` shows the `POST /api/enquiries`.
- Change a page over MCP, publish it, and see the change live within a minute, with `cf-cache-status: MISS` on the first request after the publish and `HIT` after it.
- Sign out of the Loft and back in.

### Connecting assistants

Claude and ChatGPT call `/.well-known/oauth-*`, `/oauth/token` and `/api/mcp` from their own servers, so Cloudflare's bot rules can block them. If connecting fails before the sign-in page or straight after Allow:

1. In the `lofty.page` zone, open **Security → Events** and look for blocked or challenged requests to those paths.
2. If there are any, add a custom rule that skips the rule that blocked them, for those paths only. The app checks every token itself.
3. If there are none, look in the app's logs for "refused an unknown OAuth client or redirect". It means the assistant changed its address, which needs a change to `CLIENTS` in `apps/server/src/oauth.rs`.

## Cache purge

Nothing purges a site's pages: each publish moves the site to a new revision, and the edge caches pages under it ([ADR-043](decisions/ADR-043-key-the-edge-cache-on-the-site-revision.md), which replaced ADR-011). To make the edge drop a site's cached pages by hand, sync it: `./server edge:sync <slug>` always bumps the revision. A hand edit in R2 stays hidden behind the cache until then, so don't make one without syncing.
