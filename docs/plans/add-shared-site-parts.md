---
title: Add shared parts with `<site-part>`
depth: detailed
created: 2026-12-28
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
- `page_versions.source_html`, nullable: the draft a version was rendered from, saved only when it uses parts. Existing versions use none, so nothing needs backfilling.
- `releases.part`, nullable: the name of the part whose publish or rollback caused that release, so a page's history can say so.

Which pages use a part is read from their HTML, not stored in another table.

### Rules for the tag

- `<site-part name="…">` must be empty, closed, and in the body. A name with no part is an error that says which parts exist.
- A page can use each part once. Element ids and form names stay unique that way.
- A part holds body HTML only: no `html`, `head`, `body`, `title` or `meta`, and no other parts. At most 100 KB, and the filled page still has to fit in 500 KB.

### Filling and checking

A new `src/html/parts.rs` replaces each tag with its part's HTML. The filled page then goes through the existing checks and `build_release` unchanged, so the rules, forms, CSS classes and image checks see what visitors get, and the pipeline Worker never sees the tag.

- **Draft kept as written.** Element ids are assigned to the page's draft and to the part's draft separately. `get_page` returns the tag, never the part's HTML.
- **Line numbers.** Filling moves lines, so problems are mapped back: to the page's own line, or to "in the part `header`, line 3".
- **Current page.** A link in a part whose `href` is exactly the page's served path gets `aria-current="page"`, unless the link already has `aria-current`. A shared menu can't mark the current page any other way.
- **Checking a part on its own.** Saving a part checks it inside a minimal page, dropping only the `heading-level` rule, since a footer's `h2` is only right or wrong in context.

### Which version of a part a page gets

| Action                                               | Part HTML used                                          |
| ---------------------------------------------------- | ------------------------------------------------------- |
| Save, check or preview a page                        | the part's draft                                        |
| Publish a page                                       | the part's live version                                 |
| Publish a page using a part that has never been live | its draft, which goes live in the same transaction      |
| Publish or roll back a part                          | the version going live, on every live page that uses it |

So a live page always shows the live part, whichever way it got there. When a preview shows part changes that aren't live yet, its result says so and names `publish_part`.

### Publishing a part

1. Read the site's revision, then find the live pages whose `source_html` uses the part.
2. Render each from `source_html`, not its draft, with every other part's live version, the site's current theme, and a canonical link to the address it's served at now. Render up to eight at a time.
3. If any page fails, change nothing and list each page with its problems.
4. In one transaction: check the revision hasn't moved, save the part version and the page versions, move every pointer without changing any page's `live_path`, add the releases, sync the forms, and call `Site::touch` once.
5. If the revision moved, someone published meanwhile: start again, up to three times, then refuse with "try again".

`publish` and `rollback` for a page that uses parts make the same revision check, so they can't put an old part live beside a new one.

**Forms in parts.** A form clash is checked against live pages outside the batch, and pages inside it must agree with each other. Changing a footer form's fields then works, because all its pages change together.

**Theme.** Rebuilt pages use the site's current theme, exactly as `publish_page` does. A part is written and previewed against that theme. The cost: theme changes not yet published to those pages go live with the part. The tool's description says so.

### Undoing

- **A part:** `rollback_part` puts the previous version live, or one named by its hash, and rebuilds the pages the same way. The draft stays.
- **A page:** `rollback_page` brings back the page's own content, with today's live parts and that version's own theme. With no version given, it goes to the last release whose own content differs, skipping releases a part caused. "Own content" is `source_html`, or `html` for a version without parts. Versions without parts roll back as they do now, with no render.
- **Deleting:** `delete_part` is refused while any page's draft or live version uses the part. Rolling a page back to a version whose part is gone is refused, naming the part.

### MCP tools

`list_parts`, `get_part` (draft, live state, versions, and the pages using it), `save_part` (creates or replaces the draft), `publish_part`, `rollback_part` and `delete_part`. Owners and editors may use them all, as they already may publish any page. Each gets the three hints from `annotate-mcp-tools`: `save_part` and `delete_part` can overwrite; `publish_part` and `rollback_part` can too, and are public.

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

- [ ] Add the migration, `Part` and `PartVersion` models with factories, `PageVersion::source_html` and `Release::part`.
- [ ] Add `src/html/parts.rs`: find tags, check the tag rules, fill, mark the current link, and map lines. Give `Problem` an optional part name.
- [ ] Fill before `check_draft`, `check_page` and `build_release`, keeping the draft and its ids separate from the filled page.
- [ ] Add saving a part, with its own checks.
- [ ] Save `source_html` on publish, use live parts, put a new part live with its first page, and check the revision.
- [ ] Add publishing and rolling back a part in one transaction, with a `go_live` that can keep the served path and touches the site once.
- [ ] Change page rollback to re-render versions with a source, and to skip releases caused by a part.
- [ ] Add deleting a part, and count part drafts and versions as using an image (`media::users_of`).
- [ ] Add the six MCP tools with hints, update `resources/mcp/instructions.md`, and add a part to `scripts/mcp-smoke.ts`.
- [ ] Add the Loft card and history note, following `docs/design/loft.md`, with copy through `copywriting` and `humanizer`.
- [ ] Record the ADR; update SPEC §4, §6, §11 and §12.
- [ ] Run `vp check`, `vp test`, `vp run build`, `vp run --filter server rust:check`, `rust:test` and `mcp:smoke`, and look at the Loft in a browser.

## Testing

- **Filling:** missing part, used twice, not empty, self-closed, in the head, nested, over the size limit; problems name the right line and part.
- **Publishing a part:** every live page changes and the others don't; an unfinished draft and a pending move both stay unpublished; one failing page changes nothing; one site sync is queued.
- **Forms:** a footer form's fields can change; a clash with a page outside the batch is refused.
- **Concurrency:** a page published while a part renders doesn't end up with the old part.
- **Undo:** page rollback keeps the live header and skips part releases; part rollback restores every page.
- **Unchanged pages:** a page without parts publishes with the same hash as before.
- **Access:** a stranger can't tell the site exists.

## Risks

- **One bad part reaches every page:** the whole batch is checked first, `rollback_part` undoes it, and the instructions ask for a preview and agreement.
- **Large sites:** each page needs three calls to the pipeline Worker. Eight at a time should take seconds for tens of pages; hundreds could outlast an assistant's timeout. Log how long a batch takes, and move it to a job if that happens.
- **More database growth:** each part publish adds a version per page. Versions are already kept forever; pruning is a separate problem.

## Decisions

- Needs ADR: fill parts at publish, rebuild live pages from their saved source, and version parts separately from pages.

## Open questions

- Should publishing a part use the site's current theme (assumed), or each page's last published one?
