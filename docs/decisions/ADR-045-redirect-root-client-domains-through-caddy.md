# ADR-045: Redirect root client domains through Caddy on the VM

## Status

Accepted

## Date

2026-12-13

## Context

[ADR-044](ADR-044-serve-client-domains-through-cloudflare-for-saas.md) made every client domain a Cloudflare for SaaS custom hostname, pointed at `domains.lofty.page` with a CNAME. It expected root domains to work wherever the DNS host can flatten a CNAME at the root.

Moving R2C2 to `www.r2c2.site` showed they don't. `r2c2.site` was bought on Vercel, whose ALIAS record flattens to `domains.lofty.page`'s addresses, which are Cloudflare's. Cloudflare then treats the hostname as "using Cloudflare" and refuses to activate it with a TXT or HTTP token: "the DNS target needs to point to the SaaS zone". Cloudflare's fix is apex proxying, fixed IPs for custom hostnames, which is Enterprise only. The same happens with any DNS host other than Cloudflare itself.

The owner we design for bought a domain at Vercel, GoDaddy or wherever and knows nothing about DNS. Their coding agent follows what Lofty's MCP tools tell it. Asking them to move DNS to Cloudflare, or to set up a redirect at their host (which needs a Vercel project on Vercel), is too much.

## Decision

**A root domain points an A record at the VM's static IPv4 address, where Caddy gets it a certificate and Lofty redirects it to the site's primary domain.**

- **Which domains.** A domain is a root domain when its hostname is its registrable domain (`r2c2.site`, `example.co.uk`). It is never a custom hostname, and it can never be the primary domain: it only redirects. An owner who wants `r2c2.site` adds `www.r2c2.site` too and makes that primary.
- **The record.** `A <root> → ROOT_DOMAIN_IP`, the Lightsail static IP. The owner removes any other A, AAAA, ALIAS or CNAME records on the root.
- **Caddy.** It listens on ports 80 and 443 with on-demand TLS. Before it asks Let's Encrypt for a certificate, it asks the app (`/domains/allowed`, answered only from loopback) whether a site has added the domain. It passes every request to the app, keeping the `Host`.
- **The app.** A global middleware, prepended so it runs before `TrustHosts`, answers any host that is a root domain on some site, pending or verified, with a 301 to `https://<primary><path>`.
- **Verifying.** The scheduled check reads the root's A and AAAA records through Cloudflare's DNS over HTTPS. Once they are exactly the VM's address, it fetches `https://<root>/.well-known/lofty-domain`, which makes Caddy get the certificate. A domain that answers with its own name is verified. Otherwise the domain keeps a problem the owner can act on, and a failed HTTPS check waits 10 minutes before the next one.
- **Everything else stays as ADR-044 has it.** `www` and other subdomains are Cloudflare for SaaS custom hostnames, and `lofty.page` reaches the app only through the tunnel.

## Alternatives Considered

### Cloudflare apex proxying

- Pros: the clean answer, with root domains served by the edge
- Cons: Enterprise only
- Rejected: the cost

### Owners move their DNS to Cloudflare

- Pros: a flattened root CNAME inside a Cloudflare zone verifies, with no change to Lofty
- Cons: a non-technical owner signs up for Cloudflare and changes nameservers
- Rejected: too much to ask

### Owners redirect the root at their DNS host

- Pros: nothing new to run
- Cons: every host does it differently, some can't redirect over HTTPS, and Vercel needs a project to do it
- Rejected: the instructions can't be the same for everyone

### A separate redirect host or an anycast IP

- Pros: keeps the app's VM closed to the internet
- Cons: another machine and bill to keep up, for redirects
- Rejected: the VM has a static IP and spare capacity

### Caddy redirects on its own, to `www.<root>`

- Pros: the app isn't involved
- Cons: a site's primary may not be `www`, and Caddy would get certificates for any domain pointed at it
- Rejected: the app owns which domains exist and where they go

## Consequences

- The VM is reachable on ports 80 and 443, through Caddy only. Its Lightsail firewall and `ufw` allow them.
- The VM's static IP is now in customers' DNS. Replacing the VM means moving the static IP to the new one, not taking a new address.
- If the VM is down, root domains stop redirecting. `www` and the other subdomains keep working through Cloudflare.
- Let's Encrypt issues the root domains' certificates, so a root domain with CAA records has to allow `letsencrypt.org`. Cloudflare picks the CA for custom hostnames (SSL.com for `www.r2c2.site`), so `add_domain` lists the CAA records each kind needs.
- Root domains are IPv4 only for now: an AAAA record on one is reported as a problem.
- Requests to the app from loopback are now Caddy's as well as cloudflared's. Both forward the client's address, and the app trusts only loopback proxies.

## Related

- Plan: docs/plans/redirect-root-client-domains.md
- Task: tasks/active/redirect-root-client-domains.md
- Amends: [ADR-044](ADR-044-serve-client-domains-through-cloudflare-for-saas.md), [ADR-041](ADR-041-host-the-app-on-lightsail-behind-a-tunnel.md)
