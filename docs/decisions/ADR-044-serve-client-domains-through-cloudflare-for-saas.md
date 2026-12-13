# ADR-044: Serve client domains through Cloudflare for SaaS

## Status

Accepted. Root domains are amended by [ADR-045](ADR-045-redirect-root-client-domains-through-caddy.md): a flattened root CNAME resolves to Cloudflare's own addresses, which Cloudflare refuses to verify, so root domains point an A record at the VM and only redirect.

## Date

2026-12-13

## Context

Every site has a `<slug>.lofty.page` address for life ([ADR-015](ADR-015-give-each-site-a-lofty-page-address.md)), and owners want to move a site to a domain of their own, such as `www.r2c2.site`. The edge already routes purely on the hostname's KV entry, and the server already writes a primary entry and redirects for a site's verified domains. What's missing is a way for a hostname we don't own to reach the edge with a valid certificate.

The constraints:

- Customers keep their DNS wherever it is. Most can add a CNAME; few will move nameservers.
- The edge is a Worker on the `lofty.page` zone. `lofty.page` itself is the Laravel app, behind a tunnel ([ADR-041](ADR-041-host-the-app-on-lightsail-behind-a-tunnel.md)).
- Forms are guarded by one Turnstile widget, which only accepts tokens from the hostnames it lists.

## Decision

Each client domain is a Cloudflare for SaaS custom hostname on the `lofty.page` zone, created by the server through Cloudflare's API with HTTP domain control validation.

- **DNS.** The owner adds `CNAME <hostname> → domains.lofty.page`, the zone's fallback origin. Once the record reaches Cloudflare, it validates the hostname over HTTP and issues the certificate, so there are no TXT records to add.
- **Routing.** A `*/*` Worker route on the zone sends custom hostnames to the edge. A more specific `lofty.page/*` route with no Worker keeps the Laravel app off it. Wrangler can't declare a route with no Worker, so that one is set up by hand (`docs/deploy.md` step 13).
- **Verifying.** The server polls each pending custom hostname every minute, and hourly after a week. When the hostname and its certificate are both active, it sets `verified_at`, which the existing edge sync turns into KV entries.
- **Moving.** Adding a domain never moves the site. The owner makes a verified domain primary when they choose, and every other domain, the address included, redirects there.
- **Forms.** The server sets the Turnstile widget's hostnames from the database: the sites domain plus each verified client domain's registrable domain, so `r2c2.site` and `www.r2c2.site` take one slot. Each update replaces the whole list, so updates run one at a time, and anything listed by hand is dropped.
- **Root domains** work when the owner's DNS provider can flatten a CNAME at the root (Cloudflare, among others). Otherwise they use a `www` primary and redirect the root at their registrar.

## Alternatives Considered

### Give owners an IP address for an A record

- Pros: works with every DNS provider, root domains included
- Cons: needs Cloudflare Enterprise's apex proxying, or an origin outside Cloudflare that issues certificates itself
- Rejected: far more cost or moving parts than a CNAME

### Add each customer's zone to our Cloudflare account

- Pros: Universal SSL per zone, and no custom hostname limits
- Cons: customers hand us their DNS by changing nameservers, and we'd manage every record on their domain
- Rejected: too much to ask of a small-business owner, and too much for us to hold

### One Worker route per custom hostname

- Pros: no catch-all route, so the Loft can't be caught by mistake
- Cons: an API call per domain, a cap on routes per zone, and one more thing to clean up on removal
- Rejected: one catch-all with one exclusion is simpler

### Promote a domain to primary as soon as it's verified

- Pros: one fewer step for the owner
- Cons: moves a live site's address without the owner choosing when
- Rejected: the owner decides, and the tools say what's next

## Consequences

- The first 100 custom hostnames are free; each one after costs $0.10 a month.
- A free Turnstile widget lists at most 10 hostnames, and `lofty.page` takes one, so forms on more than about 9 client domains need a paid widget or another way to verify posts.
- If the `lofty.page/*` exclusion is ever deleted, `*/*` sends the Loft to the edge, which answers 404.
- The server's Cloudflare token now also needs SSL and Certificates: Edit on the zone and Turnstile: Edit.
- A customer whose own zone is on Cloudflare can proxy the record or leave it DNS only. If they proxy it, their zone's rules run first.
- `domains` is a reserved slug, so no site's address can be `domains.lofty.page`.

## Related

- Plan: docs/plans/support-client-custom-domains.md
- Task: tasks/waiting-on/support-client-custom-domains.md
- Builds on: [ADR-015](ADR-015-give-each-site-a-lofty-page-address.md), [ADR-041](ADR-041-host-the-app-on-lightsail-behind-a-tunnel.md), [ADR-043](ADR-043-key-the-edge-cache-on-the-site-revision.md)
