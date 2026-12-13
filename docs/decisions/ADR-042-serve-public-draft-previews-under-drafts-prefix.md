# ADR-042: Serve public draft previews at `/_drafts/<page-slug>/<hash>`

## Status

Accepted

## Date

2026-12-13

## Context

A page's draft lives only in the database (`pages.draft_html`). Nothing reaches the edge until it's published. An assistant working over MCP could change a page and publish it, but the user had no way to see the change first. That gap showed up when the edit-and-publish flow was tried on `r2c2.lofty.page`.

SPEC §11 outlined draft previews at `/_draft/<token>/<path>`, with signed, expiring tokens. The owner decided that preview links can be public for now, and that private links should come later as an optional per-site setting.

Constraints:

- A preview should look exactly like the published page: same domain, same CSS and the same elements script, under the page security policy.
- Pages are served from R2 by the edge Worker, which can't reach the database (spec §4).
- A preview mustn't be indexed or cached, or count as a release.

## Decision

**Every site serves draft previews at `/_drafts/<page-slug>/<hash>` on its own domain.**

- `<page-slug>` is the page's `slug`, which never changes. `<hash>` is the 16-hex hash of the rendered draft, so the same draft always gets the same link, and a changed draft gets a new one.
- The server writes a preview on request: the MCP `preview_page` tool, or "Preview draft" in the Loft. It renders the draft the way publish does, but without a canonical link. It then writes the CSS, the elements script if the page uses it, and the HTML to R2, in that order, at `sites/<siteId>/drafts/<page-slug>/<hash>.html`. Nothing is written to the database, so a preview never creates a version or a release, or bumps the site's revision.
- The edge serves the prefix with `Cache-Control: no-store` and `X-Robots-Tag: noindex, nofollow`, plus the page CSP, HSTS and nosniff. A missing draft gets the site's 404 page with the same headers, so a link opened early isn't cached as a 404.
- A coming-soon site still serves `/_drafts/`, `/assets/` and `/_elements/`, so a site can be previewed, styled, before it launches. Assets are named by their hash, so this reveals nothing that can be guessed. Every other path still gets the holding page.
- Links are public to anyone who has them. The MCP tool and the Loft both say so.

## Alternatives Considered

### Signed, expiring tokens now (SPEC §11's outline)

- Pros: a leaked link stops working.
- Cons: needs a secret shared with the edge, verification in the Worker, and a way to issue links, all before the basic flow is proven.
- Deferred: the owner wanted public links first. Private previews are `add-private-draft-previews`.

### `/drafts/...` without the underscore

- Pros: the URL the owner first sketched.
- Rejected: it would clash with an author's own `/drafts` page. Every platform route starts with `_` (`/_api`, `/_build`, `/_elements`).

### Write a preview on every save

- Pros: every save would come back with a link.
- Cons: every save would pay for an R2 round trip, and would fail whenever R2 does.
- Rejected for now: writing a preview only when asked keeps saves independent of the edge. The URL would stay the same if we switch later.

### Serve previews from the Loft

- Pros: it's already behind sign-in.
- Rejected: the preview wouldn't be on the site's domain or load the site's assets, so it wouldn't show what the published page looks like.

### Reuse `versions/<hash>.html`

- Rejected: that prefix holds published snapshots, which can be rebuilt from the database. Drafts are throwaway. A separate prefix keeps them apart, and allows an expiry rule later.

## Consequences

- An assistant can save a page, preview it, show the user the link, and publish only once they agree.
- Anyone with a link can see that draft, including after it's published or replaced. The hash makes a link hard to guess, but a shared link can't be revoked yet.
- Preview objects build up in R2, about one small HTML file per distinct draft, until cleanup arrives with private previews.
- A form added in a draft can't be submitted from its preview: intake only accepts forms from live pages, so the post gets a `400`.
- `DRAFTS_PREFIX`, `draftKey` and `parseDraftPath` in `packages/core` match `DRAFTS_PREFIX` and `draft_key` in `apps/server/src/edge.rs`, and a test on each side checks them.

## Related

- Plan: docs/plans/add-draft-preview-links.md
- SPEC §5 and §11
- Follow-up: tasks/someday/add-private-draft-previews.md
