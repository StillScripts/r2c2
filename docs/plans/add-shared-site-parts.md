---
title: Add shared parts with `<site-part>`
depth: detailed
created: 2026-12-28
decisions:
  - docs/decisions/ADR-047-fill-shared-parts-in-at-publish.md
---

# Add shared parts with `<site-part>`

Let a site keep its header, footer and other repeated pieces in one place. A page puts `<site-part name="header"></site-part>` where the part goes, and publishing fills it in, so what's served is still plain HTML. Publishing a changed part rebuilds every live page that uses it, all together or not at all.

## Context

Every page is a whole HTML document (`pages.draft_html`), so a new phone number in the footer means editing and publishing every page. SPEC §11 outlines shared parts; `add-site-kits-dental-clinic` needs them.

What shapes the work:

- **Publishing** (`src/publishing.rs`) renders a page's draft with the site's theme through `build_release` (`src/html/release.rs`) and saves an immutable `page_versions` row holding only the finished HTML. The live pointer, a `releases` row, the forms registry and the site's revision move in one transaction (`go_live`). `SyncEdge` then writes the whole site to the edge.
- **A page's draft can be ahead of what's live.** Rebuilding a live page from its draft would publish unfinished edits. Its live version doesn't keep the HTML it was rendered from, so today there's nothing else to rebuild it from.
- **A moved page** stays at its old address (`live_path`) until its next publish. `go_live` applies the move, which a part's publish mustn't.
- **The house rules look at a whole page:** one `h1`, headings in order, unique form names. A part can only be fully checked on the pages that use it.
- **Assistants do the work** over MCP ([ADR-032](../decisions/ADR-032-run-the-loft-through-mcp-not-built-in-ai.md)); the Loft shows it read-only.

## Approach

### What a part is

A named piece of body HTML belonging to a site, with a draft and published versions, as pages have.

- `parts`: `site_id`, `name` (lowercase words and hyphens, unique on the site), `draft_html`, `live_version_id`.
- `part_versions`: `part_id`, `user_id`, `html`, `hash`, unique on the part and hash. Immutable, for undo.
- `part_releases`: `part_id`, `part_version_id`, `user_id`. One row each time a part goes live, by publish or rollback. "Previous version" means the newest release whose version isn't the live one, as for pages.
- `page_versions.source_html`, nullable: the draft a version was rendered from, saved only when it uses parts. Existing versions use none, so nothing needs backfilling. When a publish makes HTML identical to an earlier version, that row is reused as now, and takes the new source (or none).
- `releases.part_release_id`, nullable: the part release that caused a page's release, so its history can say so.

Which pages use a part is read from their HTML, not stored in another table.

### Rules for the tag

- `<site-part name="…">` must be empty, closed, and directly inside `body`, `header`, `footer`, `main`, `nav`, `section`, `article`, `aside` or `div`, where any block HTML is valid. A name with no part is an error that says which parts exist.
- A page can use each part once. An `id` that appears both on the page and in a part, or in two parts, is an error.
- A part holds body HTML only: no `html`, `head`, `body`, `title` or `meta`, and no other parts. Tags are checked as written, because the parser adds or drops the first three. At most 100 KB, and the filled page still has to fit in 500 KB.

### Filling and checking

A new `src/html/parts.rs` replaces each tag with its part's HTML. The filled page then goes through the existing checks and `build_release`, so the rules, forms, CSS classes and image checks see what visitors get, and the pipeline Worker never sees the tag.

- **Draft kept as written.** Element ids are assigned to the page's draft and to the part's draft separately. `get_page` returns the tag, never the part's HTML.
- **Balanced HTML.** Every tag in a part has to be closed, and nothing closed twice or left open. Otherwise it could swallow or close something on the page. Refusing it, instead of repairing it, keeps the author's HTML and exact line numbers.
- **Element ids.** A part's `data-r2c2-id`s get its name in front when filled in (`header-1a2b3c4d`). They can't clash with the page's, and the same inputs always give the same page. `render`'s check that a draft already has its ids compares the filled page.
- **Line numbers.** A filled part starts and ends on its own line, so each problem maps back exactly: to the page's own line, or to "in the part `header`, line 3".
- **Current page.** A link in a part whose `href` is exactly the page's address gets `aria-current="page"`, unless the link already has `aria-current`. A shared menu can't mark the current page any other way.
- **Checking a part on its own.** Saving a part checks it inside a minimal page, dropping only the `heading-level` rule, since a footer's `h2` is only right or wrong in context.

### Which version of a part a page gets

| Action                                               | Part HTML used                                          |
| ---------------------------------------------------- | ------------------------------------------------------- |
| Save, check or preview a page                        | the part's draft                                        |
| Publish a page                                       | the part's live version                                 |
| Publish a page using a part that has never been live | its draft, which goes live in the same transaction      |
| Publish or roll back a part                          | the version going live, on every live page that uses it |

The page's address, for its canonical link and current link, is `path` when a page is published, rolled back or previewed, because those apply a pending move. It's `live_path` when a part rebuilds the page, because that doesn't. `go_live` and `set_live_version` take the address instead of reading `path`.

So a live page always shows the live part, whichever way it got there. When a preview shows part changes that aren't live yet, its result says so and names `publish_part`.

### Publishing a part

1. Refuse if the draft is already live. Read the site and its revision, then find the live pages whose `source_html` uses the part.
2. Render each from `source_html`, not its draft, with every other part's live version, the site's current theme, and a canonical link to the address it's served at now. Render up to eight at a time.
3. If any page fails, change nothing and list each page with its problems.
4. In one transaction: check the revision hasn't moved, save the part version and the page versions, move every pointer without changing any page's `live_path`, add the releases, sync the forms, and call `Site::touch` once, even when no live page uses the part.
5. If the revision moved, someone published meanwhile: start again from step 1 with everything re-read, up to three times, then refuse with "try again".

`publish` and `rollback` for a page that uses parts make the same check with the same retries, so they can't put an old part live beside a new one.

**Forms in parts.** A form clash is checked against live pages outside the batch, and pages inside it must agree with each other. Changing a footer form's fields then works, because all its pages change together.

**Theme.** Whenever a page with parts is rebuilt, by a part or by a page rollback, it uses the site's current theme, exactly as `publish_page` does. Parts are written and previewed against that theme, so an older one could leave them unstyled. The cost: theme changes not yet published to those pages go live with the part. The tool's description says so.

**Changing a page and a part together**, such as moving the `h1` into the header, can leave each blocking the other. The way through is a part with a new name: publish the pages that use it one by one, then delete the old part. The instructions and the refusal say so.

### Undoing

- **A part:** `rollback_part` puts the previous version live, or one named by its hash, and rebuilds the pages the same way. The draft stays.
- **A page:** `rollback_page` brings back the page's own content, with today's live parts and theme. With no version given, it goes to the last release whose own content differs, which skips releases a part caused. "Own content" is `source_html`, or `html` for a version without parts. A version whose own content is already live is refused as already live. Undoing only a theme change on these pages means changing the theme back. Versions without parts roll back exactly as they do now, theme included, with no render.
- **Deleting:** `delete_part` is refused while any page's draft or live version uses the part, checked inside the transaction. Rolling a page back to a version whose part is gone is refused, naming the part.

### MCP tools

`list_parts`, `get_part` (its draft, its live HTML when that differs, its versions, and the pages using it), `save_part` (creates or replaces the draft), `publish_part`, `rollback_part` and `delete_part`. Owners and editors may use them all, as they already may publish any page. Each gets the three hints from `annotate-mcp-tools`: `save_part` and `delete_part` can overwrite; `publish_part` and `rollback_part` can too, and are public.

The instructions gain a short section: use parts for anything on more than one page, link to sections as `/#contact`, style the current link with `[aria-current=page]`, preview on a page before publishing, and publish a part only when the user agrees.

### The Loft

A read-only "Shared parts" card on the site page: each part's name, how many live pages use it, and whether it has unpublished changes. Hidden when there are none. A page's history names the part behind a release.

## Alternatives considered

- **Fill parts at the edge, with HTMLRewriter:** a change would need no rebuild. But every visit that misses the cache would run code and read more files, a page's CSS couldn't be compiled ahead for a part that changes later, and the live HTML would skip the whole-page checks.
- **Rebuild from page drafts:** no new column, but it publishes unfinished edits.
- **Swap the old part's HTML for the new inside the live HTML:** no source needed, but CSS, forms and checks would still have to be redone, and finding the old part's edges is fragile.
- **Parts without a draft, live on save:** fewer tools, but one save would change every page with nothing to preview.
- **Rebuild with each page's own last theme:** never publishes a theme change early, but a header using a new theme class would be unstyled on every page not published since.
- **A table linking pages to parts:** a second copy of what the HTML says. Sites are small enough to read it.

## Scope

- In: the tables, filling and checks, publish, rollback and delete, the MCP tools and instructions, the Loft card and history note, image-in-use checks for parts, SPEC, an ADR and tests.
- Out:
  - parts with settings or slots, and parts inside parts;
  - publishing a theme to every page;
  - reading `parts/` in `site:import`, which `add-site-kits-dental-clinic` can add;
  - turning repeated HTML in existing pages into parts (an assistant can do it);
  - editing in the Loft.

## Action items

- [x] Add the migration, `Part`, `PartVersion` and `PartRelease` models with factories, `PageVersion::source_html` and `Release::part_release_id`.
- [x] Add `src/html/parts.rs`: find tags, check the tag rules, fill, prefix ids, mark the current link, and map lines. Give `Problem` an optional part name.
- [x] Fill before `check_draft`, `check_page` and `build_release`, keeping the draft and its ids separate from the filled page. `publishing::rollback` takes the site.
- [x] Add saving a part, with its own checks.
- [x] Save `source_html` on publish, use live parts, put a new part live with its first page, and check the revision.
- [x] Add publishing and rolling back a part in one transaction, with a `go_live` that can keep the served path and touches the site once.
- [x] Change page rollback to re-render versions with a source, and to skip releases caused by a part.
- [x] Add deleting a part, and count part drafts and versions as using an image (`media::users_of`).
- [x] Add the six MCP tools with hints, update `resources/mcp/instructions.md`, and add a part to `scripts/mcp-smoke.ts`.
- [x] Add the Loft card and history note, following `docs/design/loft.md`, with copy through `copywriting` and `humanizer`.
- [x] Record the ADR; update SPEC §4, §6, §11 and §12.
- [x] Run `vp check`, `vp test`, `vp run build`, `vp run --filter server rust:check`, `rust:test` and `mcp:smoke`, and look at the Loft in a browser.

## Testing

- **Filling:** missing part, used twice, not empty, self-closed, in the head or a `<p>`, nested, over the size limit, a repeated `id`, and unclosed or stray tags in a part; problems name the right line and part.
- **Publishing a part:** every live page changes and the others don't; an unfinished draft and a pending move both stay unpublished; one failing page changes nothing; one site sync is queued.
- **Forms:** a footer form's fields can change; a clash with a page outside the batch is refused.
- **Concurrency:** a page published while a part renders doesn't end up with the old part.
- **Same HTML, new source:** a header moved into a part word for word is still rebuilt when the part changes.
- **Undo:** page rollback keeps the live header and skips part releases; part rollback restores every page.
- **Unchanged pages:** a page without parts publishes with the same hash as before.
- **Access:** a stranger can't tell the site exists.

## Risks

- **One bad part reaches every page:** the whole batch is checked first, `rollback_part` undoes it, and the instructions ask for a preview and agreement.
- **Large sites:** each page needs three calls to the pipeline Worker. Eight at a time should take seconds for tens of pages; hundreds could outlast an assistant's timeout. Log how long a batch takes, and move it to a job if that happens.
- **More database growth:** each part publish adds a version per page. Versions are already kept forever; pruning is a separate problem.

## Decisions

- [ADR-047](../decisions/ADR-047-fill-shared-parts-in-at-publish.md): fill parts in at publish, rebuild live pages from their saved source, and version parts separately from pages.
