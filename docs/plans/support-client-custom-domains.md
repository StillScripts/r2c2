---
title: Support client domains through Cloudflare for SaaS
depth: detailed
created: 2026-12-13
decisions:
  - docs/decisions/ADR-044-serve-client-domains-through-cloudflare-for-saas.md
---

# Support client domains through Cloudflare for SaaS

Let a site's owner serve it from their own domain, so `r2c2.lofty.page` can become `www.r2c2.site`, with `r2c2.site` redirecting to it. The owner adds a hostname from the Loft or over MCP. The server registers it as a Cloudflare for SaaS custom hostname on the `lofty.page` zone, and the owner points a CNAME at `domains.lofty.page`. The server polls Cloudflare until the hostname and its certificate are active, then marks the domain verified. Once the owner makes it the primary domain, the edge serves the site there and redirects every other hostname, the address included.

## Context

Most of the routing already exists:

- `domains` (`apps/server/src/models/domain.rs`) has `hostname` (unique) and `verified_at`, and `sites.primary_domain_id` points at one of them. `Site::set_primary_domain` refuses a domain that is unverified or belongs to another site.
- `routes()` in `apps/server/src/jobs/sync_edge.rs` writes a KV entry for the primary domain, a redirect to it for every other verified domain, and deletes the key of any unverified domain. The edge (`apps/edge/src/index.ts`) routes purely on the `host:<hostname>` KV key. So once a domain is verified and primary, the edge serves it with no code changes.
- [ADR-015](../decisions/ADR-015-give-each-site-a-lofty-page-address.md) gives every site its `<slug>.lofty.page` address for life, and stops owners adding any hostname at or below the sites domain.

What's missing:

- A way to add, list and remove domains, and to choose the primary. Today there are no MCP tools and no Loft UI for it. `SitePolicy::manage_domains` exists but nothing uses it yet.
- A Cloudflare custom hostname for each domain, so Cloudflare accepts its traffic and issues it a certificate.
- A Worker route that sends custom hostnames to the edge. Production routes only `*.lofty.page/*`. `lofty.page` itself is the Laravel app, through its tunnel ([ADR-041](../decisions/ADR-041-host-the-app-on-lightsail-behind-a-tunnel.md)).

## Approach

**Adding a domain.** The owner gives a hostname, such as `r2c2.site` or `www.r2c2.site`. The server normalises it (lowercase, no scheme, path or trailing dot, punycode for IDNs) and refuses:

- anything at or below `SITES_DOMAIN` (ADR-015);
- a hostname another site already has (the unique index);
- anything that isn't a valid public hostname, such as an IP address, `localhost` or a bare TLD.

It then calls `POST /zones/{zone}/custom_hostnames` with `ssl: { method: "http", type: "dv" }`, stores the returned id, and saves the domain unverified. If Cloudflare refuses the hostname, nothing is saved and the owner sees Cloudflare's reason.

**DNS instructions.** Both the Loft and the MCP tool show the one record to add: `CNAME <hostname> → domains.lofty.page`.

- A root domain such as `r2c2.site` turned out not to work as a custom hostname: a flattened root CNAME resolves to Cloudflare's own addresses, which Cloudflare refuses to verify without Enterprise apex proxying. Root domains point an A record at the VM and only redirect instead ([redirect-root-client-domains](redirect-root-client-domains.md), [ADR-045](../decisions/ADR-045-redirect-root-client-domains-through-caddy.md)).
- Lofty can't give out a fixed IP: that needs Cloudflare Enterprise's apex proxying.
- If the customer's own zone is on Cloudflare, the record can be proxied or DNS only. Cloudflare for SaaS handles both ("Orange-to-Orange").

**Verifying.** A scheduled task runs every minute and checks each unverified domain with `GET /zones/{zone}/custom_hostnames/{id}`. When the hostname's `status` and its `ssl.status` are both `active`, it sets `verified_at` and dispatches `SyncEdge` for the site. Before that, it stores Cloudflare's verification errors on the domain, so the owner can see why it's still pending.

- A domain pending for more than 7 days is checked hourly rather than every minute, so abandoned domains don't keep calling the API.
- With HTTP validation, Cloudflare checks ownership and issues the certificate as soon as the CNAME reaches it, so no TXT records are needed.

**Choosing the primary.** `set_primary_domain` takes any verified domain, or none to go back to the address. It writes the audit log and syncs the edge. A pending domain can't be made primary, which matches `Site::set_primary_domain`. Adding a domain never moves the site by itself: when its live address changes is the owner's call. The response tells them to make the domain primary once it's verified.

**Removing a domain.**

- The address can't be removed.
- Removing the primary domain makes the address primary again.
- The server deletes the Cloudflare custom hostname (a 404 counts as success), then deletes the row and syncs the edge.
- The domain's `host:` KV key has to go explicitly. `routes()` only builds deletes from the site's current rows, so once the row is gone it never sees that hostname, and the old entry would keep serving the site. A queued `ForgetHostname` job deletes it under the site's sync lock, so a sync that read the hostname before the removal can't write it back.
- `sites.primary_domain_id` is `null_on_delete`, so deleting the primary row falls back to the address without a separate step.

**Data.** A new migration adds three columns to `domains`. Existing migrations aren't edited.

- `cloudflare_id`: nullable. It's null for addresses, and in dev when Cloudflare isn't configured.
- `problem`: nullable text, Cloudflare's verification errors, shown to the owner.
- `checked_at`: nullable timestamp.

`domains` becomes a reserved slug, so no site's address can be the fallback origin.

`domains` has no kind column (ADR-015's `kind` dates from Convex). The address is the row whose hostname equals `site.address_hostname()`, and `list_domains` derives its kind (address, primary, redirect) that way. Addresses never touch Cloudflare: the zone's wildcard certificate and the `*.lofty.page/*` route already cover them.

**Interfaces.**

- _Audit log:_ adding, removing and making a domain primary each write an audit log entry.
- _MCP tools:_ `list_domains` for any member (each domain's state, whether it's the address, its DNS record and any problem), and, for owners only through `SitePolicy::manage_domains`, `add_domain`, `set_primary_domain` and `remove_domain`. A page's canonical link names the primary domain it was published under, so `set_primary_domain` tells the assistant to offer to republish the live pages.
- _Loft:_ a Domains section on the site page (`resources/js/pages/Site.tsx`). It lists the domains with their status and the CNAME to copy, and lets owners add a domain, make one primary and remove one. Copy goes through `copywriting` and `humanizer`, and design through `no-ai-design-slop`.

**Dev without Cloudflare.** When the zone id or the token isn't set, the Cloudflare call is skipped, matching how the edge counts as unconfigured. In dev, the `domain:verify <hostname>` command marks a domain verified, so the flow can be tried locally. Validation refuses `*.localhost` (it's under the dev `SITES_DOMAIN`), so try it with a `.test` hostname such as `shop.r2c2.test`, sending the request to the dev edge with `curl --resolve` or a hosts entry. Tests fake Cloudflare with the HTTP fake, as the MCP tests do for the pipeline.

**Edge routing.** Production adds a `*/*` Worker route on the `lofty.page` zone. Custom hostnames reach the zone through the fallback origin and match that route. A more specific route with no Worker, `lofty.page/*`, keeps the Laravel app off the edge. More specific routes win, so `*.lofty.page/*` stays as it is. Wrangler can't declare a route with no Worker, so that one is a manual setup step in `docs/deploy.md`.

**Forms.** Turnstile only accepts tokens from hostnames listed on its widget, and subdomains of a listed domain count. The widget update (`PUT /accounts/{account}/challenges/widgets/{sitekey}`) replaces the whole widget, so the server reads it first and sends back its settings with a new list, built from the database alone: the sites domain plus the registrable domain of every verified client domain. Anything else listed on the widget by hand is dropped, and a failed update is put right by the next one. Listing registrable domains lets `r2c2.site` and `www.r2c2.site` share one slot. It sends this after a domain is verified or removed, from a queued job that runs one at a time, so two changes can't drop each other's hostname. The registrable domain needs the Public Suffix List (the `psl` or `publicsuffix` crate). Free widgets allow 10 hostnames, so this caps the number of client domains until we pay for more or change how forms are checked (see Risks).

## Alternatives considered

- **Owners point an A record at an IP we give them:** that needs Cloudflare Enterprise apex proxying or a host outside Cloudflare, and we'd have to issue certificates ourselves. Rejected.
- **Adding each customer's zone to our Cloudflare account:** customers would have to move their nameservers to us and hand over their DNS. Rejected.
- **Promoting a domain to primary automatically once it's verified:** it's convenient, but it moves a live site's address without the owner choosing when. Rejected; the tool response tells them the next step.
- **A Worker route per custom hostname, added through the API:** this avoids the `*/*` route, but means many more API calls and a hard limit on routes. Rejected for the single route with an exclusion.

## Scope

- In: adding, verifying, making primary and removing custom hostnames, with MCP tools, a Loft section, the polling task, the production route setup and Turnstile hostnames. Then moving the R2C2 site to `r2c2.site`.
- Out: buying domains for customers, managing a customer's DNS, wildcard custom domains, Enterprise apex proxying, and emailing owners when a domain becomes verified (a later task).

## Action items

### PR 1: domains on the server, over MCP

- [x] Record the ADR: Cloudflare for SaaS custom hostnames with a `*/*` Worker route and a `lofty.page/*` exclusion (`document-decisions`).
- [x] Add a migration giving `domains` the columns `cloudflare_id`, `problem` and `checked_at`, and add them to the `Domain` model.
- [x] Add `CLOUDFLARE_ZONE_ID` (today only a GitHub deploy variable) to the `CloudflareEdge` config (`src/config/services.rs`), and a small custom-hostname client in a new `src/domains.rs`: create, get and delete.
- [x] Add hostname normalising and validation, with the ADR-015 rules, to `src/domains.rs`.
- [x] Add `Site` methods to add and remove a domain and choose the primary, reusing `set_primary_domain` and syncing the edge after each change.
- [x] Add the MCP tools `list_domains`, `add_domain`, `set_primary_domain` and `remove_domain` to `src/mcp.rs`: listing for any member, changes for owners only.
- [x] Add the scheduled verification task in `src/console/mod.rs`, with backoff after 7 days. It re-reads each domain before writing, so a domain removed mid-check isn't brought back.
- [x] Add the Turnstile hostnames job (updates the widget's list, one at a time), dispatched on verify and remove. It reuses `CLOUDFLARE_ACCOUNT_ID` and the `TURNSTILE_SITE_KEY` already in the VM's `.env`.
- [x] Add `domain:verify` for dev.
- [x] Write the tests (below), then run `vp run --filter server rust:check`, `vp run --filter server rust:test` and `vp test`.
- [x] Update `SPEC.md` §11 and `docs/laravel-rust-spec.md`. Add the setup steps to `docs/deploy.md`: the fallback origin, the routes, the token's permissions and the env vars.

### PR 2: Loft UI

- [x] Add a Domains section to `Site.tsx`, backed by a `sites/domains` sub-resource handler (`store`, `update` for primary, `destroy`), using the same `Site` methods. The site page's own props list the domains, so there's no `index`. `DomainSummary` gained `root`, so the section can leave Make primary off root domains.
- [x] Add feature tests for the handler, and run the copy and design skills on the section.

### Platform setup (production, by the project owner)

These are one-off steps for the platform that a customer never sees, in `docs/deploy.md` step 13. The `lofty.page/*` exclusion and Cloudflare for SaaS both have to be in place **before PR 1 merges**, because the merge deploys the `*/*` route: without SaaS, Cloudflare refuses the route and the deploy fails.

- [x] Enable Cloudflare for SaaS on the `lofty.page` zone, add a proxied `AAAA domains → 100::` record and set `domains.lofty.page` as the fallback origin.
- [x] Add the Workers routes `*/*` → `r2c2-edge` (through `wrangler.jsonc`) and `lofty.page/*` → none (in the dashboard).
- [x] Give the server's Cloudflare token **SSL and Certificates: Edit** on `lofty.page` and **Turnstile: Edit**, and set `CLOUDFLARE_ZONE_ID` in the VM's `.env`. Check that the deploy token's Workers Routes permission covers `*/*`.

### Acceptance: the project owner moves R2C2 as a customer would

The project owner moved the R2C2 site as an ordinary owner would, with an agent following only what Lofty's MCP tools said, on 2026-12-13. `r2c2.site` was bought on Vercel and its DNS is there, so it's the case of an owner whose domain isn't on Cloudflare.

- [x] Over MCP, add `www.r2c2.site` and `r2c2.site`, then follow only the instructions shown: a CNAME for `www.r2c2.site` and, for the root, an A record to the VM, both at Vercel DNS. The root's first instructions (a CNAME, flattened as an ALIAS) couldn't work through Cloudflare for SaaS, which led to [redirect-root-client-domains](redirect-root-client-domains.md) and [ADR-045](../decisions/ADR-045-redirect-root-client-domains-through-caddy.md).
- [x] Watch both domains go from pending to verified without asking anyone, then make `www.r2c2.site` primary.
- [x] Check that `r2c2.site` and `r2c2.lofty.page` redirect to `https://www.r2c2.site`, and that a form posts from it. The enquiry arrived, in junk, as the first email from the noreply sender.
- [x] Note anything confusing or slow, and fix it or file a task for it. Fixed along the way: the CAA records each kind of domain needs, the wording for a verified domain that isn't primary yet, and `redirects_to` as a full https URL.
- [x] Once PR 2 is live, check R2C2's Domains section in the Loft shows `www.r2c2.site` as primary and `r2c2.site` redirecting.

## Testing

- MCP feature tests in `apps/server/tests/mcp.rs`, faking Cloudflare's API:
  - An owner adds a domain and gets the CNAME back.
  - An editor is refused.
  - A hostname under `lofty.page`, a duplicate and an invalid one are refused.
  - Cloudflare's refusal saves nothing.
  - Making a pending domain primary is refused.
  - Removing the primary falls back to the address.
- The verification task, tested directly:
  - Pending stays pending, and stores the status.
  - An active domain gets `verified_at`, and a `SyncEdge` job is queued.
  - An old pending domain is checked hourly.
- `tests/sync_edge.rs` already covers redirects to an active custom primary. Add one case for a verified, non-primary custom domain redirecting to the address, and one checking that removing a domain deletes its KV key.
- The Turnstile job sends `lofty.page` plus one registrable domain for an apex-and-`www` pair.
- Manual checks:
  - In dev: add `shop.r2c2.test` and verify it with the command, make it primary, and check that `r2c2.localhost` redirects to it.
  - In production: the after-merge steps, then `curl -sI` against each hostname.

## Risks

- **The `*/*` route catches the Laravel app** if the `lofty.page/*` exclusion is missing. Mitigation: add the exclusion before the route deploys, and check `https://lofty.page/up` straight after. Today the zone's only other proxied hostnames are the root (excluded) and `www`, so nothing else moves.
- **Turnstile's 10-hostname limit** on free widgets caps forms at 10 client domains. Counting registrable domains stretches it a little. Mitigation: track the count, and add a task to buy more hostnames or verify posts another way before we pass it.
- **Cloudflare for SaaS pricing:** the first 100 custom hostnames are free, then $0.10 a month each. That's fine for now; note it in the ADR.
- **Customers proxying through their own Cloudflare zone:** their zone's settings, such as redirects or caching rules, run before ours and can interfere. Mitigation: the DNS instructions say "DNS only" works too.
- **Stale certificates or KV entries if a remove fails halfway.** Mitigation: delete in Cloudflare first, treating a 404 as success, so a retry finishes the job.

## Decisions

- [ADR-044](../decisions/ADR-044-serve-client-domains-through-cloudflare-for-saas.md): client domains through Cloudflare for SaaS custom hostnames, with HTTP validation, a `domains.lofty.page` fallback origin, a `*/*` Worker route and a `lofty.page/*` exclusion. Builds on ADR-015 and ADR-041.

## Open questions

- Should the Cloudflare token for domains be separate from the KV token (least privilege), or should we add permissions to the existing one? The plan assumes one token with added permissions, to keep a single `CLOUDFLARE_API_TOKEN`.
- Is the Turnstile widget on Cloudflare's free plan? That decides whether the 10-hostname limit applies.
