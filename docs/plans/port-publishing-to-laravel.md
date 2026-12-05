---
title: Port publishing to Laravel
depth: detailed
created: 2026-12-06
decisions:
  - docs/decisions/ADR-036-let-assistants-publish-without-approval.md
---

# Port publishing to Laravel

Publish, rollback and unpublish (spec 8.2–8.3), each as one database transaction on the Laravel server. They are exposed as three MCP tools and a history tool, and each page's history shows in the Loft. An assistant holding a member's token publishes on its own, and a move made with `update_page` takes effect at the page's next release.

## Context

- **What exists:** drafts are saved by `Page::create_draft` and `save_draft` in `apps/server/src/models/page.rs`. `build_release` in `src/html/release.rs` turns a draft into release HTML, CSS and an outline, or returns the problems that block it. The models (`PageVersion`, `Release`, `Theme`, `Stylesheet`, `Form` with the `form_page` pivot) and `Theme::snapshot` / `Stylesheet::snapshot` exist with factories. `Page::set_live_version` is the only writer of `live_version_id`. The MCP tools are in `src/mcp.rs`, and the Loft pages view is `resources/js/pages/Site.tsx`.
- **Reference:** the Convex flow in `packages/backend/convex/publish.ts` and `publishing.ts`: the claim tables, `formClash`, `canonicalUrl` from the primary domain, `TURNSTILE_SITE_KEY`, `/_elements/<hash>.js` and `/assets/<hash>.css`.
- **Next task:** `port-edge-sync-to-laravel` owns the R2 and KV client, the sync job that writes live copies and host entries, and the rebuild command. This task only uploads content-addressed files and bumps `sites.revision`.
- **Decided with the user (2026-12-06):** an assistant with an owner's or editor's token may publish, roll back and unpublish without approval in the Loft. A path change on a live page goes live at the page's next release.

## Approach

**Edge writes go through a storage disk, not a hand-made trait.**

- An `edge` disk is added in `config/filesystems`. It is local (`storage/app/edge`) in development until the next task points it at R2 through the `s3` driver.
- Tests call `storage::fake("edge")`. That is the framework's own fake, and it does the job the task's "edge behind a trait" asked for without a new abstraction.
- Before the transaction, publish puts these on the disk, using today's keys (`packages/core/src/keys.ts`):
  - `sites/<id>/versions/<hash>.html`;
  - `sites/<id>/assets/<css hash>.css`;
  - when the page uses elements, `shared/elements/<hash>.js`.
- These writes are safe to repeat. A publish that then fails in the transaction leaves only unreferenced, content-addressed files behind.

**The elements bundle is committed into the server.**

- `apps/server/resources/elements/site-elements.js` is a copy of `packages/elements/dist/site-elements.js`, compiled in with `include_str!` and hashed once ([ADR-012](../decisions/ADR-012-ship-elements-bundle-as-generated-module.md) keeps the bundle committed).
- `packages/backend/scripts/elements.ts` writes this copy as well as `elements.gen.ts`, so `vp run --filter @workspace/backend elements` refreshes both.

**Release options** come from:

- `canonical_url`: `https://<primary domain hostname><path>`, or none;
- `sitekey`: `TURNSTILE_SITE_KEY`, through a new `Turnstile` section in `config/services.rs`. A form page without one refuses to publish, as in Convex. `.env.example` sets Cloudflare's always-passes test key, `1x00000000000000000000AA`, for development;
- `elements_url`: `/_elements/<hash>.js`;
- `css_url`: `/assets/<hash>.css`.

**Publishing service.**

- `src/publishing.rs` holds three functions, each taking the `Site`, the `Page`, the acting `User` and, for publish, `&impl NodePipeline`:
  - `publish(site, page, user, node) -> Result<Published, PublishError>`;
  - `rollback(site, page, version_hash, user) -> Result<(), PublishError>`;
  - `unpublish(site, page, user) -> Result<(), PublishError>`.
- They are free functions rather than model methods, because each one spans six tables.
- One shared step, `go_live(page, version, user)`, runs inside `db::transaction_with_attempts`. It:
  - appends a `releases` row carrying the page's current `path`;
  - sets `live_version_id` (through `set_live_version`) and `live_path` together;
  - refreshes the forms registry;
  - increments `sites.revision`.
- Publish adds the steps before it:
  1. `build_release` on `draft_html` against `site.draft_css`; any error refuses the publish.
  2. The edge puts.
  3. Inside the same transaction as the go-live step: `Theme::snapshot`, `Stylesheet::snapshot`, then find or create the `page_versions` row by `(page_id, hash)`. `user_id` is the first publisher.
- So a refused publish writes no database rows at all, snapshots included.
- If `build_release` gives back a `draft_with_ids` that differs from the stored draft, publish returns an internal error (`laravel::Error`, a 500 to the assistant), not a `PublishError`. Saves already assign IDs, so this would be a bug. Failing loudly guards the "identical HTML reuses the version" rule instead of saving HTML behind the caller's back.

**Forms registry ([ADR-029](../decisions/ADR-029-register-forms-per-site-with-a-pivot.md)).**

- For each form in the version's outline, the publish looks for the same name on the site. It fails with `PublishError::FormClash { name, path }` when that form has different fields and is attached to another live page.
- Otherwise it upserts by `(site_id, name)`, sets the fields, and attaches this page.
- It then detaches this page from forms the version doesn't declare.
- A clash is checked before anything is written inside the transaction, and the transaction rolls back on any error, so a clash "changes nothing" (no version, release or pointer).
- Unpublish detaches the page from all its forms. A form left with no pages is retired, because that is what an empty pivot means.

**Rollback** puts an existing version of the page live again (spec 8.3). There is no new version and no compile.

- The target is the page's version with that hash. With no hash, it is the newest release that has a version, skipping the current live version and offline releases.
- It works on an offline page too: with no hash, it brings back the last version that was live.
- It refuses when there is no such version or the target is already live.
- It runs the same forms refresh, so it can fail with `FormClash` when another page has since gone live with a different form of the same name.
- A rollback also lands at the page's current `path`, so it applies a pending move like a publish does.

**Unpublish**:

- refuses a page that isn't live;
- appends a release with no version, carrying the `live_path` it was taken from;
- clears both pointers;
- detaches the page's forms;
- bumps the revision.

**Moves take effect at the next release.**

- A new migration adds two columns:
  - `pages.live_path` (nullable): where the live version is served, set and cleared with `live_version_id`;
  - `releases.path`: where that release served the page. It is not null; SQLite needs a default for that, so it is `""` for any existing dev rows.
- `live` stays "has a live version".
- `PageSummary` gains `live_path`, so the Loft and `list_pages` can say "live at /old until next published".
- A path is taken if another page has it as its `path` or its `live_path`. `create_draft` and `save_draft` refuse the second case with a new `DraftError::PathStillLive`. Without this, two pages would be live at one path at the edge.

**MCP tools** (owners and editors, as for drafts):

- `publish_page { site, path }`: returns the page summary, the version hash and the warnings. A refusal lists the problems the way a refused save does.
- `rollback_page { site, path, version? }`: `version` is a hash from `get_page_history`.
- `unpublish_page { site, path }`.
- `get_page_history { site, path }`: the page's releases, newest first. Each gives when, who (name), the path, and the version's hash and title, or "offline".
- `instructions.md` gains a short section: publish when the user asks or has agreed to a page going live, and roll back rather than republish to undo.

**Loft history.**

- A read-only page view at `/sites/{site}/pages/{slug}` (`pages::show`, spec 8.7), reached from each row in the site's pages view.
- It shows the page's title, path, live state and its releases, newest first, in the same glass style. It works at phone widths.
- Non-members get a 404 as on the site view.

## Alternatives considered

- **A hand-written `Edge` trait with a fake:** duplicates what `storage` and `storage::fake` already give, and the R2 driver is the `s3` disk anyway.
- **Approval in the Loft before a publish:** declined by the user. It needs a requests table and the Loft's first write UI. Releases record who published, and rollback undoes.
- **Moving the live copy straight away, or refusing moves while live:** declined by the user. The first puts a half-ready path change live; the second takes the page offline.
- **Recording only `releases.path` and deriving the live path from the latest release:** every page list and the path check would need a join to the newest release. `live_path` sits next to `live_version_id`, which already is the pointer.

## Scope

- In:
  - the migration;
  - `src/publishing.rs`;
  - the edge disk and the elements bundle copy;
  - the Turnstile config;
  - the four MCP tools and the instructions section;
  - the path rule for live paths;
  - `live_path` in `PageSummary`;
  - the page history view;
  - the ADR on assistants publishing;
  - tests.
- Out (`port-edge-sync-to-laravel`):
  - the sync job and `synced_revision`;
  - live copies at `sites/<id>/live/...`;
  - KV host entries;
  - retiring an old path's live key;
  - the rebuild command;
  - real R2 credentials.
- Also out:
  - recording which access token published (a release records the user);
  - deleting pages;
  - a publish button in the Loft.

## Action items

- [x] ADR-036, "Let assistants publish without approval", with `document-decisions`, linked from this plan.
- [x] New migration: `pages.live_path` nullable, `releases.path` string with default `""`. Add both fields to the models and factories. Never edit an existing migration.
- [x] The `edge` disk in a new `src/config/filesystems.rs`, `TURNSTILE_SITE_KEY` in `config/services.rs` and `.env.example`, and the elements bundle copy with its hash. Extend the elements script to write it.
- [x] `src/publishing.rs`: `publish`, `rollback`, `unpublish`, the shared go-live step, form registry refresh and `PublishError`.
- [x] `Page::clash` and the draft methods: refuse a path another page is live at (`DraftError::PathStillLive`).
- [x] `PageSummary.live_path`. Update `all_for` and the MCP test expectations.
- [x] MCP: `publish_page`, `rollback_page`, `unpublish_page` and `get_page_history`, a `PublishError` → `ToolError` mapping, and the instructions section.
- [x] Loft: `pages::show` route and handler, `resources/js/pages/Page.tsx`, rows in `Site.tsx` linking to it, and the "live at /old" note.
- [x] Tests (below). Run `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `vp check` and `npx tsc --noEmit`.
- [x] Tick `port-publishing-to-laravel` in `docs/plans/replace-convex-with-laravel-rust.md` and answer its open question there.

Changes from the plan, made during the work:

- Tests use an in-memory SQLite database each (`DATABASE_URL=sqlite::memory:` in `src/testing.rs`). laravel-rust 0.2 reuses file copies between tests and can hand one back before the last test's connection has closed. Its boot query reads, then writes, in one transaction, and SQLite refuses that upgrade straight away rather than waiting, so the publishing tests failed now and then with "database is locked".
- `PageSummary` gains `slug`, so the pages view can link to `/sites/{site}/pages/{slug}`. The Live/Draft pill, the time format and the "still live at" note are shared in `resources/js/components/page-status.tsx`.

## Testing

`tests/publishing.rs` calls the service directly, with `storage::fake("edge")` and a replayed `NodePipeline`, as the html tests do. It checks:

- **The task's done-when:**
  - republishing identical HTML reuses the version and appends a second release;
  - a form with different fields on another live page fails the publish and leaves versions, releases, the pointer, the forms and the revision unchanged;
  - the same form on two pages publishes, with one form row and two pivot rows;
  - unpublishing one of those leaves the form attached to the other;
  - unpublishing the only page retires its form.
- **Edge files:** the version HTML, CSS and elements script are on the edge disk.
- **Rollback:**
  - to the previous version, with no new version row;
  - to a named hash;
  - of an offline page, with no hash, brings back its last version;
  - refused when the target is already live;
  - refused with a form clash.
- **The clash leaves no theme or stylesheet rows behind.**
- **Unpublish:** a release with no version and the old path; refused when the page isn't live.
- **Moves:**
  - a live page's draft path changes but `live_path` doesn't until the next publish, and the release records the new path;
  - another page can't take a path that is still live.

In `tests/mcp.rs`:

- each tool's happy path;
- an editor can publish;
- a non-member is refused;
- a refused publish lists the problems.

In `tests/site_pages.rs` (or a new `tests/page_history.rs`):

- the history view's props;
- a non-member gets a 404.

## Risks

- **SQLite writer contention between two publishes:** `transaction_with_attempts`, and unique `(page_id, hash)` / `(site_id, name)` indexes turn a race into a retry, not a duplicate.
- **The elements copy drifts from `packages/elements`:** the script writes both copies. A test hashes the committed file so that a change shows up in review.
- **Two saves racing for a still-live path:** `live_path` has no unique index, because a page's own `path` and `live_path` can differ. The check runs inside the save's write. SQLite serialises writers, which makes the race a narrow window, and the next task's sync would show the clash. Accepted for now.
- **The `edge` disk is local only:** the `s3` Cargo feature and R2 settings come in `port-edge-sync-to-laravel`.
- **Uploads before a failed transaction leave orphan files:** they're content-addressed and harmless. The rebuild command in the next task can sweep them.

## Decisions

- [ADR-036](../decisions/ADR-036-let-assistants-publish-without-approval.md): an assistant holding an owner's or editor's access token may publish, roll back and unpublish without approval in the Loft.
- The edge layout stays as [ADR-008](../decisions/ADR-008-use-convex-ids-as-site-ids.md) and spec 8.4 describe it. Nothing new here.

## Open questions

- None blocking. Whether `get_page_history` should also return the version HTML is left out for now: `get_page` covers the draft, and old HTML is rarely what an assistant needs.
