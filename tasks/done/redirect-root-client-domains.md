---
title: Redirect root client domains from a fixed IP
created: 2026-12-13
plan: docs/plans/redirect-root-client-domains.md
completed: 2026-12-13
---

A root domain like `r2c2.site` can't have a CNAME, and Cloudflare for SaaS only gives fixed IPs on Enterprise (apex proxying). A flattened ALIAS at Vercel, GoDaddy and others resolves to Cloudflare's own IPs, which Cloudflare then refuses to verify. So give owners one fixed IP for root domains: Caddy on the VM gets each one a certificate on demand and Lofty redirects it to the site's primary domain. Also fix what `add_domain` tells owners: the A record for a root, a CAA warning, and that a verified domain redirects to the primary until it's made primary.

After merge (`docs/deploy.md` step 13, Root domains):

- [x] Add HTTP (80) and HTTPS (443) to the Lightsail instance's IPv4 firewall.
- [x] Copy `apps/server/deploy` to the VM and re-run `sudo ./deploy/setup.sh`, which installs Caddy.
- [x] Set `ROOT_DOMAIN_IP=52.62.70.107` in `/srv/r2c2/shared/.env` and restart `r2c2-server r2c2-queue`.
- [x] Check the ask endpoint answers 404 for an unknown domain and `caddy` is active.
- [x] Over MCP, as the owner's agent would: remove `r2c2.site`, add it again, follow the new instructions at Vercel (remove the root ALIAS and the `_cf-custom-hostname` TXT, add the A record), and check `http://r2c2.site/x` and `https://r2c2.site/x` end at `https://www.r2c2.site/x`.

Related: [ADR-044](../../docs/decisions/ADR-044-serve-client-domains-through-cloudflare-for-saas.md), [ADR-041](../../docs/decisions/ADR-041-host-the-app-on-lightsail-behind-a-tunnel.md)
