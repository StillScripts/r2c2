---
title: Add page drafts and the MCP page tools
depth: simple
created: 2026-12-05
---

# Add page drafts and the MCP page tools

Saving a draft (spec 8.1) as one model method on `Page`, and five MCP tools on top of it, so Claude Code can make and change a site's pages. The checks, element IDs and outline are already ported (`src/html/`); this wires them to the `pages` table and the MCP server in `src/mcp.rs`.

## Approach

- **Draft service, on the model.** `Page::create_draft(site, path, html, node)` and `page.save_draft(html, node)` run `check_draft` against `site.draft_css`. Errors refuse the save and come back as the problem list. On success, one write stores `draft_html` with its IDs and copies `title` and `description` from the outline. Both return the warnings. `node` is `&impl NodePipeline`, so tools pass `NodeProcess::configured()` and unit tests pass `Replay`.
- **Pages are addressed by path.** The tools take `site` (its slug) and `path` (`/`, `/about`, `/services/roofing`), which is what an assistant thinks in. Paths are checked and normalised by a port of `parsePagePath` in `packages/core/src/pages.ts`: `/` or kebab-case segments, at most 200 characters, lowercased. `slug` is made from the title when the page is created, numbered (`about-us-2`) when another page has it, and never changes. A path already on the site is an `isError` result (the unique index catches it; `db::is_unique_violation`, spec 6.14), not a 500.
- **Membership.** One helper finds the caller's site by slug through their memberships. Owners and editors can both edit pages (spec 8.6). A site the caller isn't on gets the same "no site" message as one that doesn't exist.
- **Tool results.**
  - `list_pages { site }`: each page's path, title and whether it's live, ordered by path.
  - `get_page { site, path }`: title, description, path, live, updated time, and the draft HTML with its element IDs.
  - `create_page { site, path, html }` and `update_page { site, path, html?, new_path? }`: the saved page as `list_pages` gives it, plus warnings. `update_page` changes the HTML, moves the page to `new_path`, or both in one write; it needs at least one. A move to a path another page has is refused.
  - `check_page { site, html }`: errors and warnings without saving.
  - Problems read `Line 12: Images need alt text describing them. (img-alt)`. A refused save is an `isError` result listing them all, so the assistant can fix and retry. `ToolError::Invalid` takes an owned message for this.
- **No publishing.** `live` reads `live_version_id`. Publish, rollback and unpublish are `port-publishing-to-laravel`.

## Scope

- In: path parsing, moving a page with `update_page`, the draft methods, membership lookup, the five tools, feature tests through `/api/mcp` and unit tests for the draft methods.
- Out: deleting a page, the theme tools and server instructions (`add-page-authoring-guidance`), forms and declarations (made at publish), the Loft pages view (`add-site-pages-view`), and conflict handling between two writers (last write wins for now).

## Action items

- [ ] Port `parsePagePath` as `Page::parse_path`, with tests from the TypeScript cases.
- [ ] Add `Page::create_draft`, `Page::save_draft` and a move to a new path, with tests using `Replay`: saves IDs, title and description; refuses errors; returns warnings; a duplicate path or title is a clash, not a failure.
- [ ] Add a membership lookup for a site by slug (`Site::for_member` or on `User`), with a test for a non-member.
- [ ] Let `ToolError::Invalid` carry an owned message, and format problem lists in one place.
- [ ] Add `list_pages`, `get_page`, `create_page`, `update_page` and `check_page` to `Loft`.
- [ ] Feature tests in `tests/mcp.rs` with `laravel::process::fake()` answering the Node pipeline: each tool, a non-member refused, a draft with errors refused and not saved, a fix-and-retry round trip that reads back element IDs.
- [ ] One test through the real Node pipeline (in `tests/html_node.rs`) creating a page from `sites/r2c2`, so the tools are known to work end to end.
- [ ] Run `cargo test`, `cargo fmt --check` and `cargo clippy` in `apps/server` (ADR-031), then try it from Claude Code against `cargo run`.
