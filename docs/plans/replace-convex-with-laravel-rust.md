---
title: Replace Convex with Laravel Rust
depth: detailed
created: 2026-12-04
decisions:
  - docs/decisions/ADR-023-rebuild-backend-on-laravel-rust.md
  - docs/decisions/ADR-024-use-sqlite-as-the-only-database.md
  - docs/decisions/ADR-025-host-on-oracle-always-free-vm.md
  - docs/decisions/ADR-026-rebuild-the-loft-on-inertia.md
  - docs/decisions/ADR-027-compile-tailwind-through-node.md
  - docs/decisions/ADR-028-use-database-ids-as-site-ids.md
  - docs/decisions/ADR-029-register-forms-per-site-with-a-pivot.md
  - docs/decisions/ADR-030-add-a-cargo-app-to-the-monorepo.md
  - docs/decisions/ADR-031-isolate-server-until-cutover.md
  - docs/decisions/ADR-032-run-the-loft-through-mcp-not-built-in-ai.md
  - docs/decisions/ADR-033-serve-mcp-with-rmcp-and-access-tokens.md
  - docs/decisions/ADR-034-add-a-wont-do-task-status.md
  - docs/decisions/ADR-035-run-server-checks-in-ci-before-cutover.md
  - docs/decisions/ADR-036-let-assistants-publish-without-approval.md
  - docs/decisions/ADR-037-give-laravel-its-own-dev-edge.md
  - docs/decisions/ADR-038-sync-each-site-whole-from-one-job.md
  - docs/decisions/ADR-039-run-the-html-pipeline-in-a-worker.md
  - docs/decisions/ADR-040-run-rust-checks-through-vp-run.md
  - docs/decisions/ADR-041-host-the-app-on-lightsail-behind-a-tunnel.md
---

# Replace Convex with Laravel Rust

Rebuild r2c2's backend as a Laravel Rust app with a relational schema, alongside the Convex backend, make it the MCP server people use to build their sites, move the edge Worker over and delete Convex. The design is [the Laravel Rust spec](../laravel-rust-spec.md). This plan reviews that spec against the app as it is today, amends it where they disagree, and splits the work into tasks that each end in one PR.

## Context

- **Today:** Convex (`packages/backend/convex/`) holds sites, drafts, versions, forms, enquiries, memberships and the audit log, runs the publish pipeline, writes to R2 and KV, takes signed enquiries from the Worker and sends email through Resend. The HTML pipeline is TypeScript in `packages/html`: sanitise, element IDs, form extraction, house rules and an in-process Tailwind compile. The Loft (`apps/loft`, TanStack Start on Cloudflare Workers, ADR-010) talks to Convex through React Query hooks. Better Auth handles staff sign-in (ADR-009).
- **Why move:** the data is relational, and the Convex schema has collected hand-made locks (`pageClaims`, `appClaims`), string foreign keys and history that gets overwritten. The spec's six rules (section 3) fix that with pointers, immutable snapshots and one transaction per publish. Rust also gives browser-grade HTML parsing (`html5ever`, `lol_html`) for the part of the app that matters most.
- **Constraints:**
  - Laravel Rust has been in beta since 1 December 2026, and none of the spec's code has been compiled. The spec's own rule stands: the framework's shipped docs and agent instructions win on syntax, and the design in sections 3 to 9 holds unless the framework can't express it.
  - `laravel.com` is not on this cloud environment's network allowlist, so the spike has to run where it is reachable (locally, or here after adding the host).
  - SPEC.md §2 says "TypeScript everywhere. No Rust." This epic overturns that, so [ADR-023](../decisions/ADR-023-rebuild-backend-on-laravel-rust.md) records it.
  - Nothing is deleted until the cutover. Convex keeps serving production until the last phase.
  - The Loft is rebuilt, not ported. Since [ADR-032](../decisions/ADR-032-run-the-loft-through-mcp-not-built-in-ai.md) it has no AI of its own: people work through their own assistant over MCP, starting with Claude Code, and the Loft is for signing up, connecting an assistant and seeing what happened. The [Loft design spec](../design/loft.md)'s views and glass still apply; its conversation screens don't get built.
  - The app has never launched: there are no users, no enquiries and no Loft data to keep. Only the domain set-up in Cloudflare exists. So there is no data import, no backfill and no password migration; the r2c2 marketing site is seeded from `sites/r2c2`.

## Spec review

The schema is sound, and the six rules are a clear improvement. Most of the gaps are behaviour the current app has that the spec doesn't mention, because it was written from the schema outwards. In order of impact:

1. **Tailwind compile has no home.** Today a page's CSS is not the site's stylesheet: `packages/html/src/css.ts` compiles Tailwind v4 (`tailwindcss` `compile()`) from the site theme plus the classes used on that page, so each version has its own compiled CSS. `lightningcss` can parse and minify, but it can't run Tailwind, and `@theme`/`@utility` are Tailwind input, not CSS to pass through. The spec's `themes` row snapshots the source (`draft_css`), which is right for rollback, but the served CSS is a per-version build output that the schema doesn't hold. Tailwind also does two checks: `invalidClasses` (`theme.ts`, used by `checkPage` in `check.ts`) refuses classes that compile to nothing, and `themeProblem` accepts a theme only when Tailwind compiles it. So the Tailwind decision covers the house rules and theme checks on save, not only publish.
2. **Forms are `<site-form>`, not `<form name>`.** The extractor (`packages/html/src/forms.ts`) reads `<site-form name>` with a `FORM_NAME` pattern, skips `submit`/`reset`/`button`/`image`/`hidden` inputs, defaults `type` to `text`, uses the tag name as the type for `textarea` and `select`, and treats the honeypot field and a missing Turnstile site key as publish errors. The spec's `form[name]` selectors would miss every form on every existing site.
3. **A shared form across pages would stop publishing.** Today two live pages may declare the same form when the fields match (a footer contact form on every page), and only different definitions clash (`formClash` in `publishing.ts`). The spec's `unique(site_id, name)` with a single `page_id` makes one page own each form, so the second page with the footer form fails to publish.
4. **Sanitising and house rules are missing.** `packages/html` sanitises against an allowlist (`sanitise.ts`, which refuses a page the sanitiser would change), runs `checkPage` with errors and warnings (such as `UTILITY_WARNING_THRESHOLD`), and adds the canonical URL, the elements script, the Turnstile script and the CSS link at release (`release.ts`). `lol_html` rewrites but doesn't sanitise; `ammonia` (on `html5ever`) is the usual Rust choice.
5. **Element IDs are assigned on save, not at publish.** ADR-005 gives every body element a stable random `data-r2c2-id` when the draft is saved, so the AI and MCP tools can target elements before a publish. Save therefore rewrites the draft, not only publish. If IDs were added at publish, identical drafts would hash differently and "republishing identical HTML reuses the version" would fail.
6. **Draft checks already have warnings.** Section 11 question 9 is answered by the current app: errors block the save and the publish; warnings are returned but don't block. Keep that.
7. **The edge layout differs from today's.** The Worker reads `sites/<siteId>/live/<path>/index.html` from R2 (next to `versions/<hash>.html`, `assets/<hash>.css` and `404.html` under the same prefix) and `host:<hostname>` → `{ site, status }` or `{ redirect }` from KV (`packages/core/src/keys.ts`, `routing.ts`). The spec's "routes: path → HTML hash" and `themes/<hash>.css` would change the renderer. The edge also holds no form registry: the Worker forwards enquiries to the backend, which checks the form.
8. **Site IDs are in every edge key.** ADR-008 uses Convex IDs as site IDs in R2 keys and KV values. New `i64` IDs mean new keys, which costs nothing because no site is live on them yet.
9. **Intake around the edges is missing.** The Worker does Turnstile and rate limits, then signs the request (`x-r2c2-signature`, HMAC over timestamp, site, method, path and body hash, 60 s window). Convex verifies the signature, rate-limits per site (token bucket 20/min, burst 40) and schedules a Resend email (`notifications.ts`). The spec covers none of these.
10. **Things the spec doesn't name:** the per-site 404 page, the shared elements bundle (`shared/elements/<hash>.js`, ADR-012), draft preview and live checks in the editor (`preview.ts`), staff tooling (`staff.ts`: create a site and add a member from the CLI), the theme colour helpers, and `apps/docs`, which documents the Convex setup.
11. **Better Auth password hashes** don't need to carry over: there are no users yet.
12. **Smaller schema notes:**
    - `releases.page_version_id` cascades on delete, so deleting a version would erase history. Versions are never deleted, so `restrict_on_delete` (like `themes`) says what's meant.
    - Enforce the same-site rules in 6.14 in one model method each, with tests, rather than with composite foreign keys.
    - `enquiries.referrer` as `string` (255) will truncate real referrers; use `text`.

## Spec amendments

These win over the spec where they disagree. They were folded into `docs/laravel-rust-spec.md` on 2026-12-04, so later tasks read the spec alone.

- **Forms (fixes 2, 3):** the contract reads `<site-form name>`, and the field rules come from `packages/html/src/forms.ts`. The registry stays one row per `(site_id, name)`, but which live pages declare a form moves to a `form_page` pivot (`form_id`, `page_id`, unique together) in place of `forms.page_id`. A form is retired when no pivot rows remain. Publish fails only when a live page declares the same name with different fields. `enquiries.page_id` stays.
- **CSS (fix 1):** `themes` keeps the source snapshot. Compiled CSS becomes content-addressed rows too: a `stylesheets` table (`site_id`, `theme_id`, `css`, `hash`, unique `(site_id, hash)`) with `page_versions.stylesheet_id`. The Tailwind compile strategy is a decision for the architecture task (see Decisions). `lightningcss` still checks and minifies the output.
- **HTML pipeline (fixes 4, 5, 6):** the save path is sanitise check → element IDs → outline and house rules. Errors refuse the save; warnings are returned. Publish runs the same checks strictly, then the release rewrites in `release.ts`.
- **Version hash:** a version is the served page, so `page_versions.html` holds the release HTML and `hash` covers it, CSS link included. Republishing an unchanged draft with an unchanged theme reuses the version; a theme change makes a new version, because visitors get different bytes. Element IDs on save are what keep the draft stable between publishes.
- **Checks without saving:** the drafts task adds a `check_page` MCP tool (errors and warnings without saving), replacing `preview.ts`, so an assistant can check a page before it saves.
- **Elements bundle:** the Rust app embeds the committed bundle that `packages/elements` builds (ADR-012), and CI keeps checking it is current.
- **Edge (fixes 7, 8):** keep today's Worker, KV entries and R2 key layout for the first cutover, so the Worker doesn't change. A routes manifest can follow later as its own task. Section 8.4's "accepted forms" row is dropped: intake stays in the backend.
- **Intake (fix 9):** the Laravel intake route takes the Worker's existing signed request unchanged (same headers, same `R2C2_SIGNING_SECRET`), rate-limits per site and queues the notification email. Pointing the Worker at it is one variable, `CONVEX_SITE_URL`, which the cutover renames.
- **No import:** the spec's section 9 step 9 is dropped, because nothing has launched. A seeder creates the r2c2 site instead.
- **Schema notes (fix 12):** apply as written above.

## Approach

Five phases. Each task is one PR that ends with passing tests. The Rust app lives in `apps/server` next to the TypeScript apps, so the edge Worker and the elements package stay where they are.

```mermaid
flowchart LR
  P0[0 Decide and scaffold] --> P1[1 Data and parsing]
  P1 --> P2[2 Accounts and MCP]
  P2 --> P3[3 MCP-first MVP]
  P3 --> P4[4 The rest of the backend]
  P4 --> P5[5 Cutover]
```

- **Phase 0, decide and scaffold:** settle the framework's real syntax and the big choices before writing app code.
- **Phase 1, data and parsing:** schema and the pure HTML and CSS modules, with no HTTP and no edge.
- **Phase 2, accounts and MCP:** sign-up and sign-in, the MCP endpoint with access tokens, and the first tools.
- **Phase 3, the MCP-first MVP:** an assistant connected with a token makes a site and its pages, checks and saves drafts, publishes them, and the site serves from the dev bucket through the local Worker. The Loft shows sites and pages read-only, in the glass style. Writing good pages depends on what the assistant is told, so authoring guidance is its own task, improved from real use.
- **Phase 4, the rest of the backend:** enquiry intake and roles, so the r2c2 site can run on it.
- **Phase 5, cutover:** wire the app into the repo's checks, deploy to the production VM, seed the r2c2 site, point the Worker and the Loft's domain at the new app, then delete Convex.

## Alternatives considered

- **Keep Convex and clean up the schema** (`tasks/wont-do/clean-up-convex-schema.md`): fixes the string keys and locks only partly, and leaves relational data in a document store. That task is superseded by this epic.
- **Port the schema to a TypeScript stack (Drizzle and SQLite):** keeps one language, but gives up the reason for the move: Rust parsing and Laravel's conventions.
- **Big-bang rewrite:** too risky on a beta framework. Building in parallel keeps the Convex code as the working reference until the new stack has matched it.
- **Paid hosting (Laravel Cloud, Fly.io):** Laravel Cloud has no SQLite, and both cost money; the Always Free VM costs nothing. _Update 2026-12-06:_ Oracle refused the sign-up, so production is a small paid Lightsail VM after all ([ADR-041](../decisions/ADR-041-host-the-app-on-lightsail-behind-a-tunnel.md)). Laravel Cloud is still out, because it has no SQLite.
- **Keep the TanStack Loft and add a JSON API:** keeps two apps, two auth stacks and a client data layer, for screens the design spec replaces anyway.
- **Port today's screens first, then redesign:** builds every screen twice. The design spec is the target, so build it once.
- **Build the designed Loft (Home, site menu, "Open the HTML") before the MCP tools:** the original order. Since ADR-032 the assistant does the editing, so the tools come first and the Loft only needs read-only views.

## Scope

- In: everything in the spec's sections 3 to 9 with the amendments above; the MCP server with access tokens and the tools to make sites and pages, check, save, publish and roll back; guidance that teaches an assistant the house rules and the site's theme; read-only Loft views of sites and pages; seeding the r2c2 site; production deploy; removing Convex and Better Auth.
- Out: app sites and app builds (spec section 1). Their someday tasks (`add-app-builds-to-loft`, `add-app-deploy-command`, `add-loft-build-upload`, `document-app-deploys-from-ci`) wait until after this epic. Also out: OAuth for claude.ai and ChatGPT connectors (`add-mcp-server`), an HTML editor in the Loft, a routes manifest at the edge, purge, and team members. The conversation-first Loft, voice, phone screens, background jobs and undo/redo are won't do ([ADR-034](../decisions/ADR-034-add-a-wont-do-task-status.md)).

## Action items

Each line is a task in `tasks/` with the same slug, in `done/` once checked. Order is the dependency order; tasks in the same phase marked "parallel" can run side by side.

### Phase 0: decide and scaffold

- [x] `spike-laravel-rust-open-questions`: install the framework, read its shipped docs, and answer spec section 11 plus the questions this review adds.
- [x] `decide-laravel-rust-architecture`: write the ADRs listed under Decisions.
- [x] `scaffold-laravel-rust-server`: `apps/server` from the official installer, on SQLite, in the pnpm workspace. It stays isolated from `vp check`, `vp test` and CI until cutover ([ADR-031](../decisions/ADR-031-isolate-server-until-cutover.md)).

### Phase 1: data and parsing

- [x] `add-laravel-rust-schema`: migrations, models, factories and the spec's section 10 checks, with the amendments.
- [x] `port-page-outline-parser` (parallel with the schema): `PageOutline::parse` and `changes_since` for the `<site-form>` contract, with fixtures from `packages/html`.
- [x] `port-sanitiser-and-element-ids` (after the parser, parallel with the schema): the allowlist sanitiser, ADR-005 IDs and the house-rule checks, as pure Rust.
- [x] `add-theme-and-stylesheet-snapshots`: CSS checks, the chosen Tailwind compile, `themes` and `stylesheets`.

### Phase 2: accounts and MCP

- [x] `add-sign-up-and-sign-in-pages`: sign-up, sign-in and sign-out pages over the Harbour view, with rate-limited sign-in.
- [x] `add-mcp-endpoint-with-access-tokens`: `/api/mcp` on rmcp, personal access tokens made on Home, and `list_sites` ([ADR-033](../decisions/ADR-033-serve-mcp-with-rmcp-and-access-tokens.md)).
- [x] `add-create-site-mcp-tool`: `create_site`, with free DNS-label slugs, and the user's sites on Home.

### Phase 3: the MCP-first MVP

- [x] `add-page-drafts-and-mcp-tools`: the draft service (house rules, element IDs, errors refuse and warnings return) and the `list_pages`, `get_page`, `create_page`, `update_page` and `check_page` tools.
- [x] `add-page-authoring-guidance` (after the page tools): server instructions with the house rules, `get_theme` and `update_theme`, with `sites/r2c2` as the example.
- [x] `add-site-pages-view` (parallel with the guidance): a site's pages on a glass list, read-only.
- [x] `port-publishing-to-laravel`: publish, rollback and unpublish with the edge behind a trait, as MCP tools, with page history in the pages view. Starts with an ADR on whether an assistant may publish on its own.
- [x] `port-edge-sync-to-laravel`: R2 and KV client, the sync job with the stale-revision skip, the rebuild command and the elements bundle upload, writing to the dev bucket in development.
- [x] `move-html-pipeline-to-workers` (after edge sync): run `packages/html`'s Tailwind compile, class and theme checks and html-validate in a Cloudflare Worker that the server calls over HTTP, so the server no longer needs Node (replacing [ADR-027](../decisions/ADR-027-compile-tailwind-through-node.md)). See the follow-up in the [edge sync plan](port-edge-sync-to-laravel.md#follow-up-move-html-pipeline-to-workers-new-phase-3-task).

### Phase 4: the rest of the backend

- [x] `port-enquiry-intake-to-laravel`: signed intake, per-site rate limit, dedupe and email.
- [x] `port-auth-and-access-to-laravel` (parallel): roles and policies, audit log, staff commands.

### Phase 5: cutover

- [x] `wire-server-into-vite-plus`: `vp run` wrappers for `cargo fmt`, clippy and `cargo test`, and the root AGENTS.md link to the app's agent docs ([ADR-040](../decisions/ADR-040-run-rust-checks-through-vp-run.md), ending [ADR-031](../decisions/ADR-031-isolate-server-until-cutover.md)).
- [x] `deploy-laravel-to-production`: a Lightsail VM in Sydney behind a Cloudflare Tunnel, at `lofty.page`. SQLite sits on its disk with Litestream backups to R2, with the queue worker, the scheduler and secrets alongside. A GitHub Actions job builds each release and deploys it over SSH when a PR merges into `master` ([ADR-041](../decisions/ADR-041-host-the-app-on-lightsail-behind-a-tunnel.md); Oracle refused the sign-up).
- [ ] `seed-r2c2-site-in-laravel`: a seeder and staff commands that create the r2c2 site from `sites/r2c2`, its built-in domain and the first owner, then publish it to the edge.
- [ ] `cut-edge-over-to-laravel`: point the Worker's intake, the KV host entries and the Loft's domain at Laravel.
- [ ] `remove-convex-backend`: delete `packages/backend`, Convex, Better Auth and the Convex skills; update SPEC.md, AGENTS.md and `apps/docs`.

Won't do, since ADR-032: `build-loft-shell-on-inertia`, `build-loft-html-escape-hatch`, `build-loft-site-menu`, `build-loft-home-screen`, `build-conversation-first-loft` and `add-loft-background-jobs`. Each says why in `tasks/wont-do/`.

## Testing

- Rust: `cargo test` inside `apps/server`. CI runs it ([ADR-035](../decisions/ADR-035-run-server-checks-in-ci-before-cutover.md)); `vp run --filter server rust:test` runs it from anywhere ([ADR-040](../decisions/ADR-040-run-rust-checks-through-vp-run.md)). SQLite everywhere, with `refresh_database` giving each test its own copy.
- Parser parity: fixtures copied from `packages/html` tests, and a script that runs every page in `sites/r2c2` through both pipelines and compares outlines, forms and compiled CSS hashes. A mismatch blocks the cutover.
- MCP: feature tests call each tool through `/api/mcp` with a real token, including a caller who isn't a member of the site and arguments the tool refuses.
- Publish: republishing identical HTML reuses the version and appends a release; a form clash fails and changes nothing; a shared identical form on two pages publishes; a stale sync job does nothing.
- Intake: a request signed by the current Worker code is accepted, a bad or old signature is refused, dedupe works within 10 minutes, and the rate limit applies.
- Cutover: the seeded r2c2 site serves the same HTML from the edge as the Convex-published copy, before KV flips.

## Risks

- **Beta framework:** syntax or features may be missing (composite keys, queue uniqueness, Inertia SSR). Mitigation: the spike comes first, and the spec's rule applies: stop and ask rather than redesign.
- **Tailwind outside Node:** the compile is the one piece without a Rust equivalent. Mitigation: decide it in phase 0 and prove it on the real r2c2 theme before phase 1 ends.
- **Parser drift:** `html5ever` and `htmlparser2` build different trees from malformed HTML, so outlines, IDs or sanitising can differ. Mitigation: the parity script, run on all real content before cutover.
- **Always Free capacity:** Oracle can refuse new Ampere instances when a region is full, and can reclaim Always Free instances it judges idle. _Update 2026-12-06:_ Oracle refused the sign-up itself, so the app runs on a paid Lightsail instance instead ([ADR-041](../decisions/ADR-041-host-the-app-on-lightsail-behind-a-tunnel.md)).
- **Building Rust on the VM:** a release build on a small VM takes minutes and plenty of memory. Resolved by ADR-041: a GitHub runner builds each release, and the VM only runs it.
- **One VM, no failover:** an outage there stops the Loft and intake, but not the sites, which the edge serves. Enquiries during an outage fail at the Worker. Acceptable for now.

## Decisions

- [ADR-023](../decisions/ADR-023-rebuild-backend-on-laravel-rust.md): Rebuild the backend on Laravel Rust (Accepted)
- [ADR-024](../decisions/ADR-024-use-sqlite-as-the-only-database.md): Use SQLite as the only database (Accepted)
- [ADR-025](../decisions/ADR-025-host-on-oracle-always-free-vm.md): Host on an Oracle Cloud Always Free VM (Superseded by ADR-041)
- [ADR-026](../decisions/ADR-026-rebuild-the-loft-on-inertia.md): Rebuild the Loft on Inertia and React (Accepted)
- [ADR-027](../decisions/ADR-027-compile-tailwind-through-node.md): Compile Tailwind through packages/html in Node (Superseded by ADR-039)
- [ADR-028](../decisions/ADR-028-use-database-ids-as-site-ids.md): Use the sites table's integer IDs as site IDs (Accepted)
- [ADR-029](../decisions/ADR-029-register-forms-per-site-with-a-pivot.md): Register forms per site, with a pivot to the pages that declare them (Accepted)
- [ADR-030](../decisions/ADR-030-add-a-cargo-app-to-the-monorepo.md): Add the Cargo app to the Vite+ monorepo (Accepted, Commands amended by ADR-040)
- [ADR-031](../decisions/ADR-031-isolate-server-until-cutover.md): Keep the server app isolated from Vite+ until cutover (Deprecated by ADR-040)
- [ADR-032](../decisions/ADR-032-run-the-loft-through-mcp-not-built-in-ai.md): Run the Loft through MCP, not built-in AI (Accepted)
- [ADR-033](../decisions/ADR-033-serve-mcp-with-rmcp-and-access-tokens.md): Serve MCP with rmcp and personal access tokens (Accepted)
- [ADR-034](../decisions/ADR-034-add-a-wont-do-task-status.md): Add a won't do task status (Accepted)
- [ADR-035](../decisions/ADR-035-run-server-checks-in-ci-before-cutover.md): Run the server's Rust checks in CI before cutover (Accepted)
- [ADR-036](../decisions/ADR-036-let-assistants-publish-without-approval.md): Let assistants publish without approval (Accepted)
- [ADR-037](../decisions/ADR-037-give-laravel-its-own-dev-edge.md): Give Laravel its own dev edge (Accepted)
- [ADR-038](../decisions/ADR-038-sync-each-site-whole-from-one-job.md): Sync each site whole from one job (Accepted)
- [ADR-039](../decisions/ADR-039-run-the-html-pipeline-in-a-worker.md): Run the HTML pipeline in a Worker (Accepted)
- [ADR-040](../decisions/ADR-040-run-rust-checks-through-vp-run.md): Run the server's Rust checks through `vp run` tasks (Accepted)
- [ADR-041](../decisions/ADR-041-host-the-app-on-lightsail-behind-a-tunnel.md): Host the app on Lightsail at `lofty.page`, behind a tunnel (Accepted)

## Open questions

- Does the sanitiser keep refusing a page it would change, or start fixing pages silently? The plan keeps today's behaviour.
- ~~May an assistant publish on its own, or only ask for a publish the user approves in the Loft?~~ It may, with an owner's or editor's token: [ADR-036](../decisions/ADR-036-let-assistants-publish-without-approval.md).
- ~~Does Laravel share the dev bucket and KV namespace with the Convex dev deployment until cutover, or get its own?~~ Its own bucket and namespace: [ADR-037](../decisions/ADR-037-give-laravel-its-own-dev-edge.md).
