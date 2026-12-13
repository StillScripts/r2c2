---
title: Redirect root client domains from a fixed IP
depth: detailed
created: 2026-12-13
decisions:
  - docs/decisions/ADR-045-redirect-root-client-domains-through-caddy.md
---

# Redirect root client domains from a fixed IP

Give owners one fixed IP address for root domains such as `r2c2.site`. Caddy on the VM answers there, gets each root domain a certificate on demand, and hands the request to Lofty, which redirects it to the site's primary domain. Subdomains such as `www.r2c2.site` stay Cloudflare for SaaS custom hostnames, as ADR-044 has them. This works with any registrar or DNS host, because every one of them can add an A record.

## Context

PR 1 of [support-client-custom-domains](support-client-custom-domains.md) (#95) made every client domain a Cloudflare for SaaS custom hostname that the owner points at `domains.lofty.page` with a CNAME. That works for `www.r2c2.site`, and production now serves R2C2 there. It doesn't work for the root:

- A root domain can't have a CNAME. Some DNS hosts flatten one (Vercel's ALIAS, Cloudflare's CNAME flattening, others' ANAME), publishing `domains.lofty.page`'s IP addresses at the root.
- Those addresses are Cloudflare's. Cloudflare then treats the hostname as "using Cloudflare" and refuses to activate it with a TXT or HTTP token: "the DNS target needs to point to the SaaS zone". We hit exactly this with `r2c2.site` on Vercel DNS.
- Cloudflare's answer is apex proxying, a pair of fixed IPs for custom hostnames, which is Enterprise only.

So today an owner whose DNS isn't on Cloudflare can't use their root domain at all, and `add_domain` tells them an ALIAS will work. The test owner bought `r2c2.site` on Vercel and knows nothing about DNS; the instructions Lofty gives their coding agent have to be enough.

What exists:

- `apps/server/src/domains.rs`: adding, removing, verifying and checking client domains (`check_pending` runs every minute).
- `apps/server/src/mcp.rs`: `add_domain`'s `next_steps`, which promises CNAME flattening for roots.
- The VM is a Lightsail instance with a static IPv4 address (52.62.70.107) and IPv6. Visitors reach the app only through a Cloudflare Tunnel; the Lightsail and `ufw` firewalls allow SSH only ([ADR-041](../decisions/ADR-041-host-the-app-on-lightsail-behind-a-tunnel.md)). The app listens on `127.0.0.1:8000`.

## Approach

**A root domain is a redirect, never the primary.** A domain whose hostname is its registrable domain (`registrable_domain(h) == h`) is a root domain. It gets no Cloudflare custom hostname. Lofty only ever redirects it to the site's primary domain, so an owner who wants `r2c2.site` used makes `www.r2c2.site` primary and adds both. `make_primary` refuses a root domain and says to add and use `www.<root>` instead. There's no new column: whether a domain is a root follows from its hostname.

**The DNS record.** A new setting, `ROOT_DOMAIN_IP` (in the `Sites` config section), holds the VM's static IPv4 address. A root domain's `dns` record is `A <root> → ROOT_DOMAIN_IP`. `DomainSummary.dns` becomes a list, so a summary can carry more than one record later. Without `ROOT_DOMAIN_IP`, as in development, `add_domain` still adds a root domain and `domain:verify` verifies it, as with Cloudflare unset.

**Caddy on the VM.** `setup.sh` installs Caddy from its apt repository and the `deploy/Caddyfile`:

- the global option `on_demand_tls { ask http://127.0.0.1:8000/domains/allowed }`, so Caddy only requests certificates for root domains a site has added;
- a catch-all `https://` site with `tls { on_demand }` and `reverse_proxy 127.0.0.1:8000`, keeping the `Host` header;
- a catch-all `http://` site that also proxies to the app, so `http://r2c2.site/x` reaches `https://www.r2c2.site/x` in one redirect. Caddy still answers the ACME HTTP challenge on port 80 before proxying. We don't rely on Caddy's automatic HTTP-to-HTTPS redirect, which it doesn't promise for an on-demand catch-all.

`ufw` opens 80 and 443. The Lightsail firewall opens them by hand (✋). The tunnel keeps serving `lofty.page`; Caddy never sees it.

**Lofty's side.**

Both live in one global middleware, **prepended** so it runs before the framework's `TrustHosts`. In production `TrustHosts` answers 400 to any host other than `APP_URL`'s and its subdomains: Caddy's ask request (`Host: 127.0.0.1:8000`) and every root domain would be refused. Tests don't catch that, because `TrustHosts` is off in testing, so a unit test covers the middleware's order.

- **The ask endpoint.** `GET /domains/allowed?domain=<host>`, answered only when the request comes from loopback (the peer address, not a forwarded one), with 200 when `<host>` is a root domain on some site, verified or not (the certificate has to exist before Lofty can check the domain works), and 404 otherwise. Through the tunnel it falls through to the app's usual 404.
- **The redirect.** A request whose `Host` is a root domain on some site, **pending or verified**, gets a 301 to `https://<site's served hostname><path and query>`. Pending roots redirect too, because the check below needs the request to reach Lofty, and a visitor is better sent to the site than shown an error. `/.well-known/lofty-domain` on such a host answers 200 with the hostname instead, for the check.
- Any other host, including `lofty.page`, carries on untouched. The middleware does one indexed lookup, only for hosts other than the app's own.

**Verifying a root domain.** `check_pending` also picks up pending root domains (no `cloudflare_id`, `ROOT_DOMAIN_IP` set), at the same cadence as custom hostnames:

1. Ask DNS over HTTPS (`https://cloudflare-dns.com/dns-query?name=<root>&type=A`, then `type=AAAA`, with `accept: application/dns-json`, through the existing HTTP client: no new crate) for the root's records, keeping only answers of type 1 (A) and 28 (AAAA): an ALIAS can add CNAME entries. The resolver caches for the records' TTL, so the problem text says a fix can take a few minutes to show.
2. If the A records aren't exactly `ROOT_DOMAIN_IP`, or there is any AAAA record, save a problem naming what it found, such as "r2c2.site points to 216.198.79.1 and 64.29.17.1. Remove those A records and add one pointing to 52.62.70.107. Also remove the AAAA records." and stop.
3. Fetch `https://<root>/.well-known/lofty-domain`, with a 30-second timeout because the first request waits for Caddy to get the certificate. If it answers with the hostname, verify the domain. If TLS fails, save a problem that mentions CAA: "The certificate couldn't be issued yet. If the domain has CAA records, add one allowing letsencrypt.org." After a failed fetch, the next one waits 10 minutes (from `checked_at`), so a broken domain can't run into Let's Encrypt's failed-validation limit. Caddy also backs off failed issuance on its own. The VM fetches its own public IP, which the open firewall allows.

`Domain::verify` runs the same edge and Turnstile syncs for a root domain as for any other. Those jobs already include every verified domain, so skipping them would only delay the same writes. The edge never receives a request for a root domain, since its DNS points at the VM.

**What owners are told.** `add_domain`'s `next_steps` and the instructions:

- Root domain: "Add an A record for r2c2.site pointing to 52.62.70.107, and remove any other A, AAAA, ALIAS or CNAME records for r2c2.site. Lofty redirects r2c2.site to the site's primary domain. It can't be the primary itself: to use r2c2.site, also add www.r2c2.site and make that primary."
- Every domain: "If the domain has CAA records, they have to allow the certificate authority: add `0 issue "letsencrypt.org"` for a root domain, or `0 issue "pki.goog"`, `0 issue "letsencrypt.org"` and `0 issue "ssl.com"` for any other." (Cloudflare picks the CA for custom hostnames; it picked SSL.com for `www.r2c2.site`.)
- A verified domain that isn't primary yet: `list_domains` says it "redirects to <primary> until set_primary_domain makes it the primary domain", so a visitor landing on the old address isn't a surprise.
- `instructions.md` item 9 follows.

**Moving r2c2.site over** (after merge, by the owner's agent over MCP): remove `r2c2.site`, add it again (it's now a root domain with no custom hostname), and follow the new instructions. Removing it deletes its stale custom hostname.

## Alternatives considered

- **Cloudflare apex proxying:** the clean answer, but Enterprise only.
- **Owners move their DNS to Cloudflare:** a flattened root CNAME inside a Cloudflare zone does verify, but it asks a non-technical owner to sign up for Cloudflare and change nameservers.
- **Owners redirect the root at their DNS host:** every host does it differently, some can't do it over HTTPS, and Vercel needs a project. That's what we nearly did by hand.
- **Let a root domain be primary:** the edge would have to serve it, which needs Cloudflare in front of the fixed IP and brings back the same problem. Redirect-only keeps the VM's job tiny.
- **A separate redirect host or Fly.io anycast IP:** another machine and bill to keep up. The VM already has a static IP and spare capacity for redirects.
- **Caddy redirects by itself** (to `www.{host}`): it can't know a site's primary, which may not be `www`. Lofty owns that mapping.

## Scope

- In: root domains as redirects through Caddy on the VM; the ask endpoint, the host middleware and DNS-over-HTTPS checks; `add_domain`/`list_domains` wording (root A record, CAA, redirect-until-primary); `setup.sh`, the Caddyfile and `docs/deploy.md`; an ADR.
- Out: serving a root domain as the primary; IPv6 for root domains (an AAAA can come later from the Lightsail IPv6 address); the Loft's Domains section (PR 2 of the client domains plan).

## Action items

- [x] Record the ADR: root client domains redirect through Caddy with on-demand TLS on the VM, a change to ADR-041's "only the tunnel" and an addition to ADR-044.
- [x] Add `ROOT_DOMAIN_IP` to `Sites`, `.env.example`, `deploy/env.production.example` and the test env.
- [x] In `domains.rs`: `is_root_domain`, root domains skip Cloudflare in `add_domain`/`remove_domain`, `make_primary` refuses them, `DomainSummary.dns` becomes a list with the A record, and the redirect-until-primary wording.
- [x] Check root domains in `check_pending` with DNS over HTTPS and the `/.well-known/lofty-domain` fetch, saving a problem an owner can act on.
- [x] Add the prepended host middleware: the loopback-only ask endpoint, the root-domain redirect (pending or verified) and the `/.well-known/lofty-domain` probe answer.
- [x] Rewrite `next_steps` and `instructions.md` item 9: the root A record, CAA records, and the redirect until primary.
- [x] Add `deploy/Caddyfile`, install Caddy in `setup.sh`, open 80 and 443 in `ufw`, and add the manual steps to `docs/deploy.md` step 13 (Lightsail firewall, `ROOT_DOMAIN_IP`, re-running `setup.sh`).
- [x] Tests: a root domain gets an A record and no Cloudflare call; it can't be primary; the ask endpoint answers 200/404 from loopback and nothing through the tunnel; the middleware runs before `TrustHosts`; the middleware redirects a root host to the primary and leaves `lofty.page` alone; `check_pending` saves the DNS problem and verifies once DNS and the probe work (faked HTTP).
- [x] Update ADR-044, `SPEC.md` §11 and the client domains plan for root domains.
- [x] Run `vp run --filter server rust:check`, `vp run --filter server rust:test` and `vp test`.

## Testing

- Feature tests in `apps/server/tests/client_domains.rs` with `client::fake()` for the DNS-over-HTTPS replies and the probe, and requests with a `Host` header for the middleware and the ask endpoint.
- After merge, in production: `curl` the ask endpoint on the VM, then move `r2c2.site` as the owner would, over MCP, and check `http://r2c2.site/x` and `https://r2c2.site/x` both end at `https://www.r2c2.site/x`.

## Risks

- **Opening the VM to the internet:** only Caddy listens on 80 and 443, and it only proxies to the app. The app already trusts only loopback proxies, and Caddy is on loopback. Keep `unattended-upgrades` on.
- **Certificate abuse:** someone pointing many domains at the IP can't make Caddy request certificates, because the ask endpoint only allows root domains added to a site. Let's Encrypt's rate limits are per registered domain, so one owner can't exhaust another's.
- **The VM's IP is now a contract:** customers' DNS points at it. The Lightsail static IP stays as long as it's attached; moving machines means moving the static IP. Note it in the ADR and deploy docs.
- **The VM is one machine:** if it's down, root domains stop redirecting. `www` keeps working through Cloudflare. Acceptable for redirects.
- **Host header spoofing:** a request to the VM with someone else's root domain as `Host` only gets that site's public redirect.

## Decisions

- [ADR-045](../decisions/ADR-045-redirect-root-client-domains-through-caddy.md): root client domains redirect through Caddy on-demand TLS on the VM, and a root domain can never be primary.
- [ADR-044](../decisions/ADR-044-serve-client-domains-through-cloudflare-for-saas.md) and [ADR-041](../decisions/ADR-041-host-the-app-on-lightsail-behind-a-tunnel.md) are amended by it.
