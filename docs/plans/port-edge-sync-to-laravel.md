---
title: Port edge sync to Laravel
depth: detailed
created: 2026-12-06
decisions:
  - docs/decisions/ADR-037-give-laravel-its-own-dev-edge.md
  - docs/decisions/ADR-038-sync-each-site-whole-from-one-job.md
---

# Port edge sync to Laravel

The Laravel server pushes what the edge serves to Cloudflare: page files to R2, and host entries to KV. One queued job syncs a site's whole edge state from the database whenever its `revision` goes up. It skips stale work, and a command rebuilds or retries sites that are behind. In development it writes to a bucket and KV namespace of Laravel's own, so a page published over MCP opens at `<slug>.localhost` through the local Worker. The Worker doesn't change.

## Context

- **What exists:**
  - `src/publishing.rs` publishes, rolls back and unpublishes in one transaction each, and bumps `sites.revision`.
  - Publish also puts the version HTML, the page CSS and the elements script on a local `edge` storage disk (`src/config/filesystems.rs`). Nothing writes live copies or host entries yet.
  - `Site::create_for` makes a site with no `domains` row, so a new site has no address yet.
  - Nothing sets `launched_at`, so every site is coming soon.
- **The contract the Worker reads** (`packages/core/src/keys.ts`, `routing.ts`, `headers.ts`, `apps/edge/src/renderer.ts`):
  - KV `host:<hostname>` holds `{ site, status }` or `{ redirect }`.
  - R2 holds `sites/<id>/live/<path>/index.html` (custom metadata `page` and `hash`), `sites/<id>/versions/<hash>.html`, `sites/<id>/assets/<hash>.css`, `shared/elements/<hash>.js`, and optionally `sites/<id>/404.html`.
- **Reference:** the Convex flow.
  - `convex/routes.ts` syncs KV through Cloudflare's REST API (`bulk` PUT and `bulk/delete`), with a version check and retries.
  - `convex/publish.ts` writes live copies with metadata through the S3 API. It writes the live copy last, so a page never goes live before its CSS.
  - Convex never writes a per-site `404.html`; the Worker falls back to its built-in "Page not found".
- **Framework** (laravel-rust 0.2):
  - Queued jobs take `tries` and `backoff`. A job dispatched inside `db::transaction` is pushed only on commit. Tests run jobs on the `sync` connection and can use `queue::fake()`.
  - `laravel::http::client` has `client::fake()`, which can inspect requests and block stray ones.
  - The S3 storage disk sets the content type from the key's extension but can't set custom metadata.
  - `aws-sigv4` 1.6 is already in `Cargo.lock`, through the `sqs` feature.
- **Decided with the user:**
  - 2026-12-05: Laravel gets its own dev KV namespace, not `R2C2_ROUTES_DEV`.
  - 2026-12-06: it gets its own dev bucket too, and an owner-only `launch_site` MCP tool.

## Approach

**One writer: the sync job.**

- `SyncEdge { site_id, revision }` (`src/jobs/sync_edge.rs`) writes the whole edge state of one site, built from the database alone.
- Publish no longer uploads anything. The `edge` storage disk and `src/config/filesystems.rs` go.
- The rebuild command and the retry list are then the same code as a normal sync, and the database stays the one source of truth (spec 8.4).

**Bumping the revision.**

- `Site::touch(site_id)` increments `revision` and dispatches `SyncEdge` with the new value.
- Called inside a transaction, the dispatch waits for the commit, so a rolled-back publish never syncs.
- Callers:
  - `go_live` (publish, rollback, unpublish), in place of its own increment;
  - `Site::create_for`, which now also creates the address domain;
  - `set_primary_domain`;
  - the new `launch_site` tool.

**What a sync does, in order** (the Worker never sees a live page before its files):

1. Skip if the site is gone, if `site.revision > revision` (a newer job is queued), or if `synced_revision >= revision`.
2. Skip with a log line when the edge isn't configured, as Convex does. `synced_revision` stays behind, so `edge:sync --behind` can catch up later.
3. Put the content-addressed files for every live page:
   - `versions/<hash>.html` from `page_versions.html`;
   - `assets/<hash>.css` from `stylesheets.css`;
   - `shared/elements/<hash>.js` when any live version references `/_elements/`.
4. Put each live page's copy at `liveKey(site, served_path)` with `x-amz-meta-page` and `x-amz-meta-hash`.
5. Delete the live copies the site no longer serves: every `releases.path` of the site's pages that isn't a currently served path. Releases record every path a page was ever served at, so no bucket listing is needed. This also retires a moved page's old path.
6. Write the KV entries with `bulk` PUT and `bulk/delete`, following `routeEntries`:
   - Every verified domain is active, and unverified ones are deleted.
   - The primary is `primary_domain_id` if it's verified, else the address domain.
   - The primary's entry is `{ site: "<id>", status: "live" | "coming-soon" }`, from `launched_at`. Every other active domain gets `{ redirect: "https://<primary>" }`.
7. Set `synced_revision = revision` where it is still lower.

- Retries: `retry_for = 1h` with `max_errors = 5` and a backoff of 5s, 30s, 2m and 10m, as Convex did. A job that fails for good stays in `failed_jobs`, and the site shows in `--behind`.
- The job holds a per-site cache lock (10 minute TTL) while it writes. If another sync of the same site holds it, the job releases itself to run again in 10 seconds. A release isn't an error, so it doesn't count against `max_errors`.
- A dispatch inside `db::transaction_with_attempts` is pushed only after the attempt that commits. A rolled-back attempt discards its dispatch, so retries don't queue duplicates.
- R2 puts run a few at a time, not all at once.

**The edge client** (`src/edge.rs`).

- `Edge` is built from a config section. Its methods are `put`, `delete` and `put_routes`/`delete_routes`, all through `laravel::http::client`, so tests fake them with `client::fake()`.
- R2 is reached through its S3 API, with requests signed by `aws-sigv4`. It is a new direct dependency, already in the lockfile.
- KV is reached through Cloudflare's REST API with a bearer token, as Convex does.
- Config is a `CloudflareEdge` section in `config/services.rs`, with the same names as Convex's environment: `R2_ENDPOINT`, `R2_BUCKET`, `R2_ACCESS_KEY_ID`, `R2_SECRET_ACCESS_KEY`, `CLOUDFLARE_ACCOUNT_ID`, `CLOUDFLARE_API_TOKEN`, `CLOUDFLARE_KV_NAMESPACE_ID`. The edge counts as configured only when all of them are set.
- `src/testing.rs` blanks them all, so a developer's `.env` never reaches Cloudflare from tests. Sync tests use their own app factory with fake values, plus `client::fake().prevent_stray_requests()`.

**Addresses.**

- A `Sites` config section reads `SITES_DOMAIN` (default `localhost`, as Convex).
- `Site::create_for` creates the verified domain `<slug>.<SITES_DOMAIN>`, and `Site::address()` finds it. Spec 6.4 drops the domain kind on purpose: the address is the row whose hostname is the slug plus `SITES_DOMAIN`. Slugs never change, so no `kind` column is added.
- Sites made before this change have no address row. The `edge:sync` command creates any missing ones before syncing, so local dev databases recover with one command.

**`launch_site` MCP tool.**

- Owner only: `{ site, launched }` sets or clears `launched_at` and touches the site.
- It returns the site's address URL.
- The server instructions say to launch only when the user asks.

**The `edge:sync` command** (`src/console/edge_sync.rs`):

- `edge:sync <slug>` rebuilds one site now: it increments the revision without dispatching and runs `SyncEdge` with `dispatch_sync`, so only one sync runs.
- `edge:sync --behind` lists the sites where `revision != synced_revision` and re-queues them.
- `edge:sync --all` rebuilds every site.

**404.** No per-site 404 is written, matching Convex today. The Worker's built-in page serves. A site's own not-found page can be a later task.

**Development setup.**

- A new R2 bucket `r2c2-laravel-dev` and KV namespace `R2C2_ROUTES_LARAVEL_DEV`.
- A wrangler `env.laravel` with remote bindings to both, and an edge script `dev:laravel` (`wrangler dev --env laravel`).
- An R2 API token scoped to the new bucket, and the variables above in `apps/server/.env` (`.env.example` lists them empty).
- The edge README and the server's agent docs explain the setup.

## Alternatives considered

- **Keep uploads in publish and sync only KV and live copies:** two writers, and a rebuild would need its own upload path. One full-site writer is simpler, and the extra puts for a small site are cheap.
- **The framework's `s3` storage disk for R2:** it can't set the `page` and `hash` metadata the Worker reads, and it would also pull in `aws-sdk-s3`.
- **`aws-sdk-s3` directly:** a large dependency for three calls, and it bypasses `client::fake()`, so tests would need a local S3.
- **Laravel posts to an authenticated Worker endpoint that writes R2 and KV through its bindings:** no Cloudflare keys on the server, but it changes the Worker, which spec 8.4 keeps fixed for now. Worth revisiting with the pipeline Worker below.
- **Share `r2c2-dev` with Convex dev:** keys wouldn't clash, but a separate bucket keeps the two backends' state apart until Convex is removed.

## Scope

- In:
  - `src/edge.rs` and `src/jobs/sync_edge.rs`;
  - `Site::touch`, address domains and `SITES_DOMAIN`;
  - `launch_site` and the `edge:sync` command;
  - removing the publish-time uploads and the `edge` disk;
  - the dev bucket, namespace and wrangler env;
  - tests, ADRs and docs.
- Out:
  - removing the edge state of a deleted page or site. Nothing deletes pages or sites yet; the task that adds deleting does the cleanup;
  - custom domains and their verification, removing a domain (and its KV delete), and per-site 404 pages;
  - production buckets and namespaces (`deploy-laravel-to-production`) and the cutover (`cut-edge-over-to-laravel`);
  - running the Tailwind and html-validate pipeline on Workers. That is the new task `move-html-pipeline-to-workers` (below).

## Action items

- [x] Record the ADRs:
  - [x] Laravel's own dev bucket and KV namespace;
  - [x] one sync job that writes a site's whole edge state, signed with `aws-sigv4` over the framework's HTTP client.
- [x] Add the `CloudflareEdge` and `Sites` config sections, blank the edge variables in `src/testing.rs`, and list them in `.env.example`.
- [x] Add `src/edge.rs`: SigV4-signed R2 put and delete with content type and metadata, and KV bulk put and delete. Unit-test the signing against AWS's S3 SigV4 example (with `x-amz-content-sha256`).
- [x] Add `Site::touch` and the address domain to `Site::create_for`. Use `touch` in `go_live` and `set_primary_domain`.
- [x] Add the `SyncEdge` job with the skips, the ordered writes, the stale live-copy deletes, the KV entries and the `synced_revision` update.
- [x] Remove the publish-time uploads, the `edge` disk and `filesystems.rs`, and move the key helpers and elements constants to `src/edge.rs`.
- [x] Add the `launch_site` tool and its line in `resources/mcp/instructions.md`.
- [x] Add the `edge:sync` command (`<slug>`, `--behind`, `--all`), creating missing address domains.
- [x] Tests:
  - [x] the stale-revision skip, and the already-synced skip;
  - [x] the order of the files written, and their keys and metadata;
  - [x] a moved page's old path deleted, and an unpublished page's copy deleted;
  - [x] KV entries for coming-soon, live, a primary with redirects, and unverified domains;
  - [x] an unconfigured edge skips without failing;
  - [x] a failed request fails the job and leaves `synced_revision` behind;
  - [x] publish dispatches one sync;
  - [x] `launch_site` is owner only;
  - [x] `edge:sync --behind` lists and re-queues.
- [x] Create the dev bucket and namespace, add `env.laravel` and `dev:laravel` to `apps/edge`, and document the setup.
- [ ] Verify end to end: create, publish and launch a site over MCP, run `laravel queue:work` and `vp run --filter edge dev:laravel`, and open `<slug>.localhost`.
- [x] Run `cargo test`, `cargo clippy --all-targets` and `vp check`.
- [x] Add `move-html-pipeline-to-workers` to Phase 3 of the epic plan, and record the open question as answered.

## Changes from the plan

- The end-to-end check is left for the user to run. The dev bucket, the namespace and `env.laravel` exist, and `apps/server/.env.example` lists the settings. The R2 API token and the KV token still need adding to a local `.env`.
- `edge:sync --all` queues a sync of every site through `Site::touch`, rather than running each one in the command.
- `Site::set_primary_domain` updates the pointer and then touches the site, outside a transaction. A failed touch leaves the site's edge behind, and `--behind` catches it.

## Testing

- Job tests run `app.job(SyncEdge { .. })` under an app factory that has fake edge settings and `client::fake().prevent_stray_requests()`. They assert on the recorded requests: method, URL (key), headers (content type, `x-amz-meta-*`) and KV bodies.
- Publishing and MCP tests keep running with the edge unconfigured, so the dispatched sync skips. One test uses `queue::fake()` to check that publish dispatches `SyncEdge` with the new revision.
- The signing is unit-tested against AWS's S3 SigV4 example, so a regression shows up without Cloudflare.
- Manual check: the end-to-end item above, against the real dev bucket and namespace.

## Risks

- **Two workers sync the same site at once:** an older job could write after a newer one. The revision check at the start narrows the window, and the job holds a per-site cache lock, releasing itself when the lock is held.
- **A dev `.env` with real keys reaching Cloudflare from tests:** `src/testing.rs` blanks every edge variable, and sync tests block stray requests.
- **Hand-rolled request signing:** `aws-sigv4` does the signing; we only build the request and check it against a test vector.
- **Older elements scripts:** a sync can only write the current `shared/elements/<hash>.js`. A live version built against an older bundle keeps its old URL. R2 never deletes `shared/elements`, so this only bites when rebuilding into an empty bucket, and republishing the page fixes it.
- **Re-uploading every page on each sync** grows with site size. It's fine for small sites. Content-addressed files could later be skipped with a HEAD request or a record of what's already uploaded.

## Decisions

- [ADR-037](../decisions/ADR-037-give-laravel-its-own-dev-edge.md): Laravel syncs to its own dev R2 bucket and KV namespace.
- [ADR-038](../decisions/ADR-038-sync-each-site-whole-from-one-job.md): one queued job writes a site's whole edge state from the database, over SigV4-signed HTTP, and publish no longer uploads.

## Follow-up: `move-html-pipeline-to-workers` (new Phase 3 task)

Done: see [its plan](move-html-pipeline-to-workers.md) and [ADR-039](../decisions/ADR-039-run-the-html-pipeline-in-a-worker.md).

The user wants Node out of the Rust workflow (ADR-027 runs `packages/html/src/pipeline-cli.ts` through `vpx` for every check and publish). `NodePipeline` (`src/html/node.rs`) is already the seam, with four calls:

- `invalid_classes`
- `compile_css`
- `validate_structure`
- `theme_problem`

The task would:

- Deploy `packages/html`'s `respond(request)` as a small Worker, `apps/pipeline`. It takes the same `PipelineRequest` JSON, with Tailwind's `index.css` bundled as text.
- Add an `HttpPipeline` implementation that POSTs to it with a shared secret, chosen by config. `NodeProcess` stays for offline tests until the Worker is proven.
- Check first that html-validate and Tailwind's `compile` run under workerd: no `fs`, static config. Measure request time against the per-publish budget.
- Mean the production VM needs no Node, and spawning a process per request goes away.
- Record a new ADR that supersedes ADR-027.

That Worker could later also take over the R2 and KV writes through its bindings (the alternative above), which would remove the Cloudflare keys from the server.
