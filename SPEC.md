# R2C2 spec

R2C2 (Rust + React, Cloudflare + Claude) is an open-source architecture for running many websites from one Cloudflare Worker. Pages are written by an AI over MCP (Claude, or Copilot, ChatGPT, Cursor or any MCP client) through the R2C2 Loft (a Rust server with a React front end), frozen to plain HTML in R2 at publish time, and served from Cloudflare's edge, so a visit almost never runs our code. The Loft holds sites, drafts, versions and enquiries, but it is never in the path that serves a page.

This file is the reference for every task in `tasks/`. Read the sections a task points to before starting it.

## 1. Milestone 1

**Goal:** a public repo that hosts the R2C2 marketing site on R2C2 itself, published from the Loft, and takes enquiries through its contact form. Milestone 1 was first built on Convex and a TanStack Start Loft, then rebuilt on the Rust server ([ADR-023](docs/decisions/ADR-023-rebuild-backend-on-laravel-rust.md), [plan](docs/plans/replace-convex-with-laravel-rust.md)); this spec describes the rebuild.

In scope:

- Monorepo, tooling and CI
- Edge Worker: domain → site → cached page, assets, `/_api` forms route
- The Loft's server: sites, domains, pages, versions, enquiries, audit log, publish pipeline to R2
- The Loft: sign-in, sites, pages, publish, versions, rollback, with the work done over MCP ([ADR-032](docs/decisions/ADR-032-run-the-loft-through-mcp-not-built-in-ai.md))
- `<site-form>` element and the enquiry path end to end, with email notification
- The marketing site as the first real site, live on its own domain

**The Loft** is the app where people manage their sites. It should feel elegant, simple, clean and calm: a quiet place to get something done, with nothing competing for attention. In practice that means generous whitespace, one primary action per screen, a live preview next to whatever you're editing, and no dashboards full of numbers. Over time the main way in becomes a conversation (typed or spoken), with the same tools the MCP server exposes.

Out of scope for milestone 1 (see section 11): AI editing in the Loft, MCP OAuth, draft preview links, client custom domains through Cloudflare for SaaS, live-data tags, bookings, payments, docs site.

## 2. Locked decisions

| Area            | Decision                                                                                                                                                                                                                                 |
| --------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Language        | Rust for the Loft's server; TypeScript for the Workers, the shared packages and the Loft's front end ([ADR-023](docs/decisions/ADR-023-rebuild-backend-on-laravel-rust.md))                                                              |
| Package manager | pnpm 12 workspaces, versions pinned once in the pnpm catalog; Cargo for `apps/server`                                                                                                                                                    |
| Toolchain       | Vite+ (`vite-plus`): `vp dev`, `vp build`, `vp check` (format, lint, type check), `vp test`, `vp run` for workspace tasks, including the server's cargo tasks ([ADR-040](docs/decisions/ADR-040-run-rust-checks-through-vp-run.md))      |
| TypeScript      | 7.x                                                                                                                                                                                                                                      |
| Server          | Laravel for Rust (`apps/server`): routes, models, migrations, queue, mail, policies ([ADR-023](docs/decisions/ADR-023-rebuild-backend-on-laravel-rust.md))                                                                               |
| Database        | SQLite, backed up to R2 by Litestream ([ADR-024](docs/decisions/ADR-024-use-sqlite-as-the-only-database.md))                                                                                                                             |
| Hosting         | One Amazon Lightsail VM in Sydney behind a Cloudflare Tunnel, at `lofty.page` ([ADR-041](docs/decisions/ADR-041-host-the-app-on-lightsail-behind-a-tunnel.md))                                                                           |
| Loft            | React through Inertia, Tailwind v4, shadcn components on Base UI ([ADR-026](docs/decisions/ADR-026-rebuild-the-loft-on-inertia.md))                                                                                                      |
| Auth            | The framework's session guard with email and password ([ADR-009](docs/decisions/ADR-009-email-password-sign-in-for-mvp.md)); personal access tokens for MCP ([ADR-033](docs/decisions/ADR-033-serve-mcp-with-rmcp-and-access-tokens.md)) |
| MCP             | `rmcp` at `/api/mcp`, the main way to work on sites ([ADR-032](docs/decisions/ADR-032-run-the-loft-through-mcp-not-built-in-ai.md))                                                                                                      |
| HTML pipeline   | Sanitising, IDs and outlines in Rust; Tailwind compile and html-validate from `packages/html` in the `apps/pipeline` Worker ([ADR-039](docs/decisions/ADR-039-run-the-html-pipeline-in-a-worker.md))                                     |
| Storage         | Cloudflare R2, one bucket, Oceania location hint                                                                                                                                                                                         |
| Serving         | One Cloudflare Worker: gateway entrypoint (every request) and renderer entrypoint (behind Workers Cache)                                                                                                                                 |
| Routing table   | Cloudflare KV: hostname → site                                                                                                                                                                                                           |
| Email           | Resend, through the framework's `resend` mailer                                                                                                                                                                                          |
| Validation      | zod schemas in `packages/core` for anything crossing a network boundary; the server checks again on its side                                                                                                                             |
| Public pages    | No framework. Finished HTML plus one small shared script for custom elements                                                                                                                                                             |

Versions are pinned in the `catalog` in `pnpm-workspace.yaml` and in `apps/server/Cargo.toml`. Check them with `vp outdated` and `cargo outdated`.

Known compatibility notes:

- `pnpm-workspace.yaml` needs `overrides: { "vite@*": "catalog:" }` (the catalog's `vite` is `npm:@voidzero-dev/vite-plus-core`), `peerDependencyRules.allowedVersions: { vite: "*" }` and `allowBuilds: { esbuild: true }`. pnpm 11+ ignores the `pnpm` field in `package.json`.
- `@cloudflare/vitest-pool-workers` is deprecated and renamed `@cloudflare/vitest-plugin`, which supports Vitest 5. `apps/edge` runs its Workers runtime tests through that plugin under `vp test`, alongside everything else. Keep Worker logic in `packages/core` as pure functions where possible.

## 3. Repo layout

```
r2c2/
├─ apps/
│  ├─ server/            Laravel for Rust + Inertia React: the Loft, the product, and its MCP server
│  ├─ edge/              Cloudflare Worker: gateway, renderer, /_api
│  ├─ pipeline/          Cloudflare Worker: Tailwind compile and html-validate for the server
│  └─ docs/              the docs site (Starlight)
├─ packages/
│  ├─ core/              contracts shared by the edge, the pipeline and the server
│  ├─ html/              sanitise, element IDs, form registry, Tailwind compile
│  ├─ elements/          <site-form> and future custom elements
│  └─ ui/                shadcn components on Base UI for the Loft
├─ sites/
│  └─ r2c2/              source HTML of the marketing site (seed content)
├─ docs/                 plans/, decisions/ (ADRs), deploy.md
├─ tasks/                one file per task, folder = status
├─ pnpm-workspace.yaml
├─ vite.config.ts        root Vite+ config: lint, format, test for all
├─ AGENTS.md
└─ SPEC.md
```

Internal packages ship as source (`exports` point at `src`) and are consumed with `workspace:*`. No build step for internal packages.

## 4. How it works

**Serving a page**

1. The site's domain points at Cloudflare and reaches the Worker.
2. The gateway lowercases the host, strips the port and trailing dot, normalises the path, and drops the query string before calling the renderer, so query variations (tracking parameters, cache-busters) share one cache entry. Pages read nothing from the query; `<site-form>` reads `?sent=` in the browser.
3. The gateway reads `host:<hostname>` from KV. Unknown host: 404. Redirect entry: 301. `coming-soon`: holding page.
4. The gateway calls the renderer entrypoint with `props: { siteId, revision }`, the revision from the site's KV entry (`"0"` when it has none). Workers Cache keys on path plus props, so sites never share entries, and a new revision starts a fresh cache ([ADR-043](docs/decisions/ADR-043-key-the-edge-cache-on-the-site-revision.md)). A hit returns here.
5. On a miss, the renderer reads `sites/<siteId>/live/<path>/index.html` from R2 and returns it with the headers in section 5.

**Publishing a page** (on the server; detail in [the server spec §8.2](docs/laravel-rust-spec.md#82-publishing-a-page))

1. Check the house rules (section 12) and stop with readable errors if any fail. Sanitise the HTML, add stable `data-r2c2-id` attributes to elements, and parse the page's outline: title, description and each `<site-form>` with its fields.
2. Compile the page's Tailwind with the site's theme in the pipeline Worker, and hash it. CSS the page brings in `<style>` blocks and `style` attributes moves into the same file ([ADR-048](docs/decisions/ADR-048-serve-a-pages-own-css-from-its-stylesheet.md)).
3. Upload `versions/<hash>.html` and `assets/<cssHash>.css` to R2.
4. In one transaction, point the page at its version, append a release, refresh the form registry and bump the site's revision. A queued job then copies the version to `live/<path>/index.html` and writes the site's KV entries. The KV entry carries the new revision, so the edge serves the new page as soon as a location reads the entry, within about a minute. There's no purge ([ADR-043](docs/decisions/ADR-043-key-the-edge-cache-on-the-site-revision.md)).

Rollback is step 4 with an older version.

A page can place shared parts with `<site-part name="header"></site-part>`. They're filled in before step 1, and publishing a changed part puts every live page that uses it through these steps, all in one transaction ([ADR-047](docs/decisions/ADR-047-fill-shared-parts-in-at-publish.md)).

**Taking an enquiry**

1. `<site-form>` wraps a real `<form method="post" action="/_api/forms/<name>">`, so it works without JavaScript.
2. The gateway rate-limits, checks size, checks Turnstile, derives `siteId` from the hostname, validates the body against the zod schema, and signs the request.
3. The server's `POST /api/enquiries` verifies the signature, checks the fields against that form's registry from publish, stores the enquiry and queues an email to the site's members.

## 5. Contracts (`packages/core`)

**KV routing entries**

```jsonc
// key: host:r2c2.dev
// site: the server's `sites.id` (ADR-028)
{ "site": "1", "status": "live" }  // status: live | coming-soon
// key: host:www.r2c2.dev
{ "redirect": "https://r2c2.dev" }
```

**R2 keys**

```
sites/<siteId>/live/<path>/index.html     current page, one read per miss
sites/<siteId>/versions/<hash>.html       every publish, immutable
sites/<siteId>/assets/<hash>.<ext>        CSS, JS, images, immutable
sites/<siteId>/uploads/<random>           an image sent to a signed upload link, until it's added or the link expires (ADR-043)
sites/<siteId>/builds/<buildId>/<path>    every file of an app build, immutable
sites/<siteId>/drafts/<slug>/<hash>.html  a draft written for its preview link (ADR-042)
sites/<siteId>/404.html                   per-site not-found page
shared/elements/<hash>.js                 custom elements script
```

Path rules: `/` → `index.html`; `/about` and `/about/` → `about/index.html`; lowercase; no `..`.

Build files: `/_build/<buildId>/<path>` → `builds/<buildId>/<path>`, decoded but keeping the path's case, no `..` or empty segments, and only `ASSET_CONTENT_TYPES` plus `json`, so no HTML or SVG ([ADR-020](docs/decisions/ADR-020-serve-app-builds-under-build-prefix.md), [ADR-021](docs/decisions/ADR-021-keep-path-case-for-build-files.md)).

**Response headers**

| Response      | Cache-Control                                           | Other                                                                                                              |
| ------------- | ------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------ |
| Page HTML     | `public, max-age=0, must-revalidate, s-maxage=31536000` | `cache-tag: site-<id>,page-<pageId>`, `etag: "<hash>"`, CSP, HSTS, `x-content-type-options: nosniff`               |
| Hashed assets | `public, max-age=31536000, immutable`                   |                                                                                                                    |
| Build files   | `public, max-age=31536000, immutable`                   | a missing or refused file gets the site's 404                                                                      |
| Draft preview | `no-store`                                              | `x-robots-tag: noindex, nofollow`, CSP, HSTS, nosniff; a missing draft gets the site's 404 page with these headers |
| `/_api/*`     | `no-store`                                              |                                                                                                                    |
| 404           | `public, max-age=0, must-revalidate, s-maxage=31536000` |                                                                                                                    |

CSP for pages: `default-src 'self'; script-src 'self' https://challenges.cloudflare.com; frame-src https://challenges.cloudflare.com; img-src 'self' data:; style-src 'self'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'`.

**Signed requests (Worker → server)**

- Header `x-r2c2-signature: t=<unix seconds>,v1=<hex HMAC-SHA256>` over `t + "\n" + siteId + "\n" + method + "\n" + path + "\n" + sha256(body)`.
- Header `x-r2c2-site: <siteId>`.
- The server rejects missing, invalid, or older than 60 seconds. One shared secret, `R2C2_SIGNING_SECRET`, in the Worker's secrets and the server's `.env`.
- Nothing is signed in the other direction (server → Worker): a publish needs no purge (ADR-043).

**Enquiry API**

- `POST /_api/forms/:form`, JSON or form-encoded, max 32 KB.
- Body: declared fields plus `cf-turnstile-response` and `_source` (`{ page, referrer, utm }`, filled by the element).
- Responses: `201 { ok: true }`, `400 { ok: false, errors }`, `429`, `403` for failed bot check. HTML form posts get a 303 to `?sent=<form>` on the same page, so only the form that was sent confirms.

## 6. Data model

SQLite, through the framework's migrations in `apps/server/database/migrations`. [The server spec](docs/laravel-rust-spec.md) (§3 to §6) has every table and the rules they follow: HTML is the source, drafts are columns, snapshots are rows named by their hash, live is a pointer, and the edge is a copy that can be rebuilt from the database.

| Table           | Holds                                                                                                                                                        |
| --------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `users`         | accounts, their view and `is_admin` (the first account)                                                                                                      |
| `site_user`     | membership, with role `owner` or `editor`                                                                                                                    |
| `sites`         | name, slug, draft CSS, `launched_at`, `revision` and `synced_revision` for edge sync                                                                         |
| `domains`       | every hostname that reaches a site                                                                                                                           |
| `themes`        | immutable snapshots of a site's CSS                                                                                                                          |
| `stylesheets`   | immutable compiled CSS                                                                                                                                       |
| `pages`         | path, title, draft HTML and `live_version_id`                                                                                                                |
| `page_versions` | immutable published HTML with its outline                                                                                                                    |
| `parts`         | each site's shared HTML, such as its header: name, draft HTML and `live_version_id` ([ADR-047](docs/decisions/ADR-047-fill-shared-parts-in-at-publish.md))   |
| `part_versions` | immutable published HTML of a part                                                                                                                           |
| `part_releases` | each time a part went live                                                                                                                                   |
| `releases`      | each move of a page's live pointer: publish, rollback, unpublish                                                                                             |
| `forms`         | the forms intake accepts, with their fields ([ADR-029](docs/decisions/ADR-029-register-forms-per-site-with-a-pivot.md))                                      |
| `form_page`     | which live pages declare each form                                                                                                                           |
| `enquiries`     | form submissions, with `handled_at`                                                                                                                          |
| `audit_logs`    | settings changes: renames, domains, members                                                                                                                  |
| `access_tokens` | hashed personal access tokens for MCP                                                                                                                        |
| `media`         | each site's images, named by their hash, stored in R2 under `assets/` ([ADR-043](docs/decisions/ADR-043-store-site-media-in-r2-through-the-storage-disk.md)) |
| `media_uploads` | signed upload links issued to assistants, until finished, or swept hourly once expired                                                                       |

Every site has `<slug>.<SITES_DOMAIN>` (e.g. `acme-dental.lofty.page`) as a domain from the moment it's created. It serves the site until a custom primary is set, then redirects to it ([ADR-015](docs/decisions/ADR-015-give-each-site-a-lofty-page-address.md)). A site whose `launched_at` is empty serves the coming-soon page.

Access goes through policies: a site the caller isn't a member of is not found, the same as a missing one. Owners manage the site's settings, domains and members; editors edit and publish pages.

## 7. Security rules

- The site comes from the hostname at the edge. Never trust a site ID sent by a browser.
- Public sites call nothing on the server directly. `/_api` routes at the edge sign their requests, and the server refuses unsigned ones.
- Validate at the edge (zod) and again on the server.
- Sanitise every published page: no `<script>` except the platform elements script, no inline event handlers, no `javascript:` URLs, allow-listed tags and attributes.
- Rate limit `/_api` per IP and per site at the edge, and again per site on the server.
- Enquiries dedupe on (site, form, body hash, 10-minute window).
- Secrets live only where used: the Resend key and R2 and KV credentials on the server; the signing secret on both; the Turnstile secret in the Worker; the pipeline secret on the server and the pipeline Worker.
- Every publish, rollback and unpublish appends a release with who did it, and settings changes write an audit entry.
- Every Loft page and MCP tool checks the caller's membership for the site.

## 8. Environments and secrets

| Where    | Name                                                                                                                                                  | Purpose                                                                                                                            |
| -------- | ----------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| Edge     | `SITES` (R2 binding), `ROUTES` (KV binding)                                                                                                           | storage and routing                                                                                                                |
| Edge     | `R2C2_SIGNING_SECRET`, `TURNSTILE_SECRET` (secrets); `SERVER_URL` (var)                                                                               | signing, bot check, intake                                                                                                         |
| Pipeline | `PIPELINE_SECRET`                                                                                                                                     | who may call it                                                                                                                    |
| Server   | `R2C2_SIGNING_SECRET`                                                                                                                                 | signing                                                                                                                            |
| Server   | `TURNSTILE_SITE_KEY`                                                                                                                                  | `sitekey` on published forms                                                                                                       |
| Server   | `HTML_PIPELINE_URL`, `HTML_PIPELINE_SECRET`                                                                                                           | the pipeline Worker                                                                                                                |
| Server   | `R2_ENDPOINT`, `R2_BUCKET`, `R2_ACCESS_KEY_ID`, `R2_SECRET_ACCESS_KEY`, `CLOUDFLARE_ACCOUNT_ID`, `CLOUDFLARE_API_TOKEN`, `CLOUDFLARE_KV_NAMESPACE_ID` | edge sync (off while any is blank); the first four also hold site media, which falls back to `storage/app/edge` while any is blank |
| Server   | `MAIL_MAILER`, `RESEND_API_KEY`, `MAIL_FROM_ADDRESS`, `RESEND_TEST_MODE` (on unless `false`)                                                          | enquiry and verification emails                                                                                                    |
| Server   | `SITES_DOMAIN` (`lofty.page`; `localhost` in development)                                                                                             | each site's own address                                                                                                            |
| Server   | `APP_KEY`, `APP_URL`, `DATABASE_URL`                                                                                                                  | the app itself                                                                                                                     |
| GitHub   | `CLOUDFLARE_API_TOKEN`, `DEPLOY_SSH_KEY` (secrets); `CLOUDFLARE_ACCOUNT_ID`, `DEPLOY_HOST`, `DEPLOY_SSH_KNOWN_HOSTS` (variables)                      | production deploys                                                                                                                 |

The server's keys live in `apps/server/.env` (from `.env.example`) in development and in `/srv/r2c2/shared/.env` on the VM (from `deploy/env.production.example`). Commit `.env.example` files only. Development syncs to its own bucket `r2c2-laravel-dev` and namespace `R2C2_ROUTES_LARAVEL_DEV` ([ADR-037](docs/decisions/ADR-037-give-laravel-its-own-dev-edge.md)); production uses bucket `r2c2-sites` and namespace `R2C2_ROUTES_PROD`. Environments: local (`vp run dev`: the server, the pipeline Worker and the edge with remote dev bindings), preview per PR later, production (the edge on `*.lofty.page`, the Loft on `lofty.page`), deployed by GitHub Actions after CI passes on `master` (ADR-016, `docs/deploy.md`).

## 9. Working rules

**Branches and PRs**

- Run each task with the `handle-task` skill, which follows the naming conventions in `AGENTS.md`: one task, one branch, from an up-to-date `master`, and the task moves to `tasks/done/` in the same PR.
- Small commits. List the task's "Done when" criteria in the PR as a checklist.
- CI must pass: `vp check`, `vp test` and `vp run build`, plus the server's cargo checks when it changes. Squash merge. Delete the branch.

**Definition of done**

- Acceptance criteria met and ticked in the PR.
- Tests cover the behaviour, not the implementation.
- No new lint, format or type errors.
- New env vars added to `.env.example` (and `deploy/env.production.example` for the server) and section 8.
- Contracts changed only in `packages/core`, with both sides updated in the same PR.

**Review checkpoints.** Pause for an outside review (a fresh Claude session given repo access) after T07 (edge serving), T13 (publish pipeline) and T21 (enquiry path).

## 10. Things to prove early (T05 spike)

Workers Cache launched in July 2026. Before building on it, confirm:

1. Passing `siteId` as `props` from the gateway isolates cache entries across hostnames.
2. `ctx.cache.purge({ tags })` called from the renderer clears the page in every location.
3. `s-maxage` is honoured separately from `max-age`.

If any fails, fall back to the Cache API (`caches.default` with `Cache-Tag`) and zone-level purge by tag. Either way, record the decision as an ADR in `docs/decisions/`.

**Result:** 1 and 3 hold, but 2 failed on `workers.dev`: the purge reported success and cleared nothing. [ADR-011](docs/decisions/ADR-011-workers-cache-without-purge.md) keeps Workers Cache without purge for milestone 1 and re-tests purge on a custom domain at T23. [ADR-043](docs/decisions/ADR-043-key-the-edge-cache-on-the-site-revision.md) later replaced it: the site's revision is part of the cache key, so no purge is needed.

## 11. Later specs (outlines)

**Draft previews.** Built ([ADR-042](docs/decisions/ADR-042-serve-public-draft-previews-under-drafts-prefix.md)): `/_drafts/<page-slug>/<hash>` on every site's own domain, served from R2 `sites/<siteId>/drafts/<page-slug>/<hash>.html`, which the server writes when `preview_page` or the Loft asks. Public to anyone with the link, `no-store`, `noindex`, and served before launch. Still to come: private previews as an optional per-site setting, with signed, expiring tokens or sign-in, and cleanup of old drafts (`add-private-draft-previews`).

**AI editing in the Loft.** Replaced by working over MCP ([ADR-032](docs/decisions/ADR-032-run-the-loft-through-mcp-not-built-in-ai.md)); kept as the outline it was. Select an element by `data-r2c2-id`, prompt, receive a patch for that element only, review a before/after, apply to the draft. Uses the site's theme tokens and allowed tags as context. Server-side validation returns readable errors the model can fix.

**MCP server.** Live at `/api/mcp` on the Loft (Streamable HTTP, `rmcp`), authenticated with OAuth 2.1 for Claude, Claude Code and ChatGPT ([ADR-046](docs/decisions/ADR-046-authorize-assistants-with-our-own-oauth-server.md)), or with personal access tokens made in the Loft ([ADR-033](docs/decisions/ADR-033-serve-mcp-with-rmcp-and-access-tokens.md)). Its tools cover sites, members, pages, drafts, publishing and launching. Still to come: enquiry tools. Treat enquiry text as untrusted data in tool results.

**Client domains.** Built over MCP and in the Loft's Domains section ([ADR-044](docs/decisions/ADR-044-serve-client-domains-through-cloudflare-for-saas.md)): `add_domain` makes a Cloudflare for SaaS custom hostname and gives the owner a CNAME to `domains.lofty.page`. A scheduled check verifies it once its certificate is active and adds it to the Turnstile widget, and `set_primary_domain` serves the site there, with every other domain redirecting. A root domain such as `r2c2.site` points an A record at the VM instead, where Caddy gets it a certificate and the app redirects it to the primary domain; it can't be primary itself ([ADR-045](docs/decisions/ADR-045-redirect-root-client-domains-through-caddy.md)). Still to come: more Turnstile hostnames than a free widget's 10.

**Live-data tags.** `<site-hours>`, `<site-listings>`: a cached data entrypoint (60 s, purge by `data-<key>` tag) and HTMLRewriter in the renderer. Pages that bake site data republish automatically when it changes.

**Bookings.** `<site-booking>`: slots from `/_api/availability` (cached 30 s), holds and confirmations in one server transaction each, so double-booking is impossible, optional Stripe deposit, calendar sync.

**Payments.** Stripe Connect, each business a connected account, optional platform fee. `<site-buy>` asks the server to create a Checkout session with server-side prices. Stripe webhooks go straight to a server route that verifies Stripe's signature.

**Docs site.** Markdown in `docs/`, published through R2C2 as its own site.

**Templates.** Copy what's content, reference what's design.

- Referenced, so one change updates every page: the theme, component classes, shared parts placed with `<site-part name="header"></site-part>` and filled in at publish (built, [ADR-047](docs/decisions/ADR-047-fill-shared-parts-in-at-publish.md)), and collection templates (one item template filled from data, such as listings or staff).
- Written fresh each time, from a guide: sections (hero, services and FAQ now; team, testimonials and contact later). The MCP server gives each guide as a skill and through `get_guide` ([ADR-049](docs/decisions/ADR-049-guide-assistants-with-mcp-skills.md)).
- Site kits bundle a theme, parts and guides for a kind of business, such as a dental clinic kit. They live in the repo as plain folders: `kits/<name>/` with `theme.css`, `parts/`, `guides/` and `kit.json`, so the community can contribute them.
- The AI gets the site's kit and the house rules as context on every edit. The MCP server gives a kit's guides the same way as its own.
- In the Loft this stays nearly invisible: "Start from a kit" for a new site and one small theme panel with a live preview.

**App sites.** Built on Convex, and not yet ported to the server (`add-app-deploy-command`); below is the design to port. A site kind, `app`, whose content is one prebuilt static build (an `index.html` plus JS, CSS and media) deployed as-is instead of pages written in the Loft. The first is the surf game at `surf.lofty.page`, deployed from its own repo. A site is either pages or one app build, never both. App sites reuse hostname routing, R2, immutable versions, Workers Cache and the page security policy unchanged; staff only until `lofty.page` is on the Public Suffix List ([ADR-015](docs/decisions/ADR-015-give-each-site-a-lofty-page-address.md)). No server code, `/_api` routes or loosened policy for apps.

- Data: `sites.kind` (`pages` | `app`, missing means `pages`) and `sites.liveBuildId`; an `appBuilds` table (files, `htmlHash`, who and when) for history and rollback; a `deployTokens` table holding only token hashes.
- R2: every file of a build at `sites/<siteId>/builds/<buildId>/<path>`, immutable. `buildId` is the first 16 hex characters of a SHA-256 over the sorted file list and file hashes, so a re-deploy uploads nothing. The build's rewritten `index.html` goes to `versions/<hash>.html` and `live/index.html` as a page publish does.
- Deploy: a start call checks the file list (root `index.html`, allow-listed extensions with no SVG and no other HTML, relative paths without `..`, 10 MB a file, 50 MB a build), claims the site for 15 minutes and returns presigned R2 PUT URLs for files not yet stored. The client uploads straight to R2 ([ADR-022](docs/decisions/ADR-022-upload-app-builds-with-presigned-urls.md)). A finish call confirms every object, rewrites `./` URLs in `index.html` to `/_build/<buildId>/`, checks it against the app shell rules (no inline scripts, styles, handlers or `style` attributes, no third-party URLs), then makes it live and records the build. Rollback repeats the last writes with an older build's HTML.
- Serving: `/` is the live page as today. `/_build/<buildId>/<path>` serves build files with the immutable asset headers, keeping the path's case because bundlers emit mixed-case names.
- From other repos: a per-site deploy token lets CI deploy one site and nothing else, through `POST /deploy/start` and `POST /deploy/finish`.

## 12. HTML house rules

Every page is checked at publish in `packages/html`, whether it came from a person, the Loft's AI or an MCP client. A failure stops the publish and returns specific, fixable messages with line numbers, such as: `Line 12: bg-[#1f5b8a] isn't a theme colour. Use bg-brand.`

- Only allowed tags, attributes and platform custom tags. No scripts or inline event handlers.
- A page or part can hold plain CSS in `<style>` blocks and `style` attributes, after the theme. It can't import other CSS or use Tailwind's own syntax, and `url()` only loads the site's images. Publishing moves it to the page's stylesheet, so the page policy stays strict ([ADR-048](docs/decisions/ADR-048-serve-a-pages-own-css-from-its-stylesheet.md)).
- A page's shared parts are filled in first, so these rules apply to the page visitors get.
- Classes must compile against the site's theme, which sits on top of Tailwind's defaults; a theme that wants only its own colours, fonts, radii and shadows resets them with `--color-*: initial;` and friends. Arbitrary values such as `max-w-[1200px]` are allowed, except `url(`. A class the theme can't compile is a warning, not an error, since it has no effect ([ADR-018](docs/decisions/ADR-018-start-sites-from-tailwind-defaults.md)).
- Prefer the site's component classes (`btn`, `card`, `section`, `prose`) over long utility strings, so a rebrand is a theme change.
- Images come from the site's media in R2, never hotlinked, and have alt text.
- One `h1` per page, headings in order, labelled form fields, descriptive link text.
- Every page has a title and description. The canonical URL is added automatically.
- Fonts are self-hosted. No third-party requests from a page.
- A size limit per page (start at 500 KB of HTML).

An HTML linter such as html-validate can cover structure and accessibility; the theme and class checks are our own rules on top.
