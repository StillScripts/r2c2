---
title: Add draft preview links
depth: detailed
created: 2026-12-13
decisions:
  - docs/decisions/ADR-042-serve-public-draft-previews-under-drafts-prefix.md
---

# Add draft preview links

Let anyone see a page's saved draft on the site's own domain before it's published, at a route every site has: `/_drafts/<page-slug>/<hash>`. The server renders the draft the way publish does, writes it to R2 under a drafts prefix, and returns the link. The edge serves that prefix with `no-store` and `noindex`, even before the site launches. Links are public for now. Private previews are a follow-up (`add-private-draft-previews`).

## Context

- Drafts live only in the database (`pages.draft_html`). Nothing reaches R2 until `publishing::publish` builds a release (`build_release` in `apps/server/src/html/release.rs`) and the queued `SyncEdge` job (`apps/server/src/jobs/sync_edge.rs`) copies it there. So today an agent working over MCP can't show the user a change before it goes live. That gap showed up when testing the edit-and-publish flow on r2c2.lofty.page.
- The edge (`apps/edge/src/index.ts`, `renderer.ts`) maps the host to a site through KV, then serves `live/`, `/assets/`, `/_elements/` and `/_build/` from R2. A coming-soon site gets the holding page for every path.
- SPEC §11 outlined `/_draft/<token>/<path>` with signed, expiring tokens. The user chose public links now and auth later.
- Keys and prefixes are contracts kept in step between `packages/core` (TypeScript) and `apps/server/src/edge.rs` (Rust), with a test on each side.

## Approach

**URL and key.** `https://<site host>/_drafts/<page-slug>/<hash>`. `<page-slug>` is the page's `slug`, which never changes. `<hash>` is the 16-hex release hash of the rendered draft, so the same draft always gets the same link. It can differ from the hash the draft gets when it's published, because the preview has no canonical link. R2 key: `sites/<siteId>/drafts/<page-slug>/<hash>.html`. The leading underscore keeps the route away from author paths: `Page::parse_path` only allows kebab-case segments, so no page can be at `/_drafts`.

**Server.** Add `publishing::preview(site, page, pipeline) -> Result<Preview, PublishError>`:

- Build the release from the draft with the same options as publish, except there's no canonical URL. Share the options with `publish` rather than copy them. Keep publish's guard that the saved draft already has its element ids, or the hash would change every time.
- Write the stylesheet to `assets/<cssHash>.css`, the elements script if the page uses it, and the HTML to the drafts key, straight to R2 through `Edge`. No queue, so the link works when it's returned. Writing nothing to the database means a preview never touches versions, releases or the site's revision.
- Return the URL on the site's served host: its primary domain, else its address.
- A failed upload fails the call, because the link wouldn't work. When the edge isn't configured (tests, fresh checkouts), skip the upload and still return the URL, logging as `SyncEdge` does.
- Add `Site::served_hostname()` (the primary domain, or else the address), shared by the MCP tool and the Loft handler.

Tests point the edge settings at the HTTP fake, as the `SyncEdge` tests do, so no extra seam is needed.

**MCP.** Add a `preview_page` tool (`site`, `path`) that returns `{ url, hash, warnings }`. Its description says the link is public and isn't indexed. Add a line to the server's MCP instructions for the flow: save, `preview_page`, show the user the link, then publish once they agree.

**Loft.** Add a "Preview draft" link on the page view (`apps/server/resources/js/pages/Page.tsx`). It opens `GET /sites/{site}/pages/{page}/preview` in a new tab, which writes the preview and redirects to it. A `GET` is fine here because writing the same draft twice gives the same object.

**Edge.**

- `packages/core`: add `DRAFTS_PREFIX = "/_drafts/"`, `draftKey(siteId, slug, hash)`, `parseDraftPath(rest)` (slug as kebab-case, hash as 16 hex; anything else is null) and `draftHeaders(siteId)`. `draftHeaders` uses `Cache-Control: no-store`, `X-Robots-Tag: noindex, nofollow`, the page CSP, HSTS and nosniff, with no cache tag and no etag.
- `index.ts`: on a coming-soon site, still send `/_drafts/`, `/assets/` and `/_elements/` to the renderer, so a site can be previewed, styled, before launch. Assets are named by their hash, so this reveals nothing guessable. Every other path still gets the holding page, and redirect hosts still redirect. The gateway's `normalisePath` lowercases the path, so the link is case-insensitive, which is harmless.
- `renderer.ts`: serve the draft from R2. A missing or malformed draft gets the site's 404 page, with `no-store` and `X-Robots-Tag: noindex, nofollow` in place of the usual `s-maxage=60`, so a link opened a moment early doesn't stay a 404.

**Docs.** Replace the draft-previews outline in SPEC §11, add the drafts key and headers row to SPEC §5, and record the route as an ADR.

## Alternatives considered

- **Upload a preview on every save** (`update_page` returns the link): every save would pay an R2 round trip and fail when R2 does. An explicit tool keeps saves fast and independent of R2. We can switch later without changing the URL.
- **`/drafts/…` without the underscore** (the user's example): it would clash with an author's own `/drafts` page. Every platform prefix starts with `_` (`/_api`, `/_build`, `/_elements`).
- **Serve drafts from the Loft** (`lofty.page/sites/r2c2/preview/...`): the preview wouldn't be on the site's own domain and assets, and the Loft is behind sign-in.
- **Reuse `versions/<hash>.html`**: that prefix holds published snapshots and is rebuilt from the database, while drafts are throwaway. A separate prefix keeps them apart and makes a later expiry rule easy.

## Scope

- **In:** the core keys and headers, the edge route, `publishing::preview`, the `preview_page` MCP tool and its instructions, the Loft preview button, tests, SPEC, and an ADR.
- **Out:** auth on previews and cleanup of old draft objects (`add-private-draft-previews`); form posts from previews (a draft's new form isn't registered, so a test post gets `400`); app sites, which have no drafts.

## Action items

- [x] Add `DRAFTS_PREFIX`, `draftKey`, `parseDraftPath` and `draftHeaders` to `packages/core`, with tests.
- [x] Route `/_drafts/` (plus `/assets/` and `/_elements/`) past the coming-soon check in `apps/edge/src/index.ts`, and serve drafts in `renderer.ts`, with tests for live, coming-soon (styled), missing and malformed drafts and their headers.
- [x] Add `draft_key` to `apps/server/src/edge.rs`, checked against core in `keys_match_packages_core`.
- [x] Add `publishing::preview` (shared release options, the element-id guard, CSS, the elements script and the HTML upload) plus `Site::served_hostname()`.
- [x] Add the `preview_page` MCP tool and the instructions line, with tests: the editor policy, the URL shape, house-rule errors, and a stable hash for an unchanged draft.
- [x] Add the `GET /sites/{site}/pages/{page}/preview` route, its handler and the "Preview draft" link in `Page.tsx`.
- [x] Update SPEC §5 and §11, and the MCP instructions.
- [x] Record the ADR with `document-decisions`.
- [x] Run `vp check`, `vp test`, `vp run --filter server rust:check` and `vp run --filter server rust:test`.

## Testing

- Core and edge: Vitest unit tests for `parseDraftPath` (traversal, uppercase, a wrong hash length), and edge tests with Miniflare R2 and KV for each route and header.
- Server: Rust tests that `preview` doesn't change versions, releases or the revision, returns the same hash for the same draft, and refuses a draft that breaks the house rules. MCP tool tests follow the pattern of the existing ones.
- Manual: when the dev edge is configured, preview an r2c2 page and check the headers with `curl -I`.

## Risks

- **Public, guessable links:** a hash is 64 bits and the slug is visible, so a link is hard to guess but works for anyone who has it. That's accepted for now; the tool description and the Loft say so.
- **Search engines:** `noindex` on every preview response, and previews are never linked from pages or sitemaps.
- **R2 growth:** each distinct draft is about one small HTML object, cleaned up in the follow-up task.

## Decisions

- [ADR-042](../decisions/ADR-042-serve-public-draft-previews-under-drafts-prefix.md): serve public draft previews at `/_drafts/<page-slug>/<hash>` on each site's own domain, written on demand.
