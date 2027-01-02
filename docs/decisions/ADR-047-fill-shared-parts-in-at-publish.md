# ADR-047: Fill shared parts in at publish

## Status

Accepted

## Date

2026-12-28

## Context

Every page is a whole HTML document, so changing a header or footer meant editing and publishing every page. SPEC §11 asks for shared parts that one change updates everywhere.

Three things made that harder than replacing text:

- A page's draft can hold unfinished edits, and a published version kept only its finished HTML. There was nothing safe to rebuild a live page from.
- The house rules look at a whole page: one `h1`, headings in order, unique form names. A part can break pages it isn't on yet.
- Pages are served as static files. A visit that misses the cache reads one file from R2 and runs no page code.

## Decision

**A page places a part with `<site-part name="header"></site-part>`, and publishing fills it in.** Visitors, the house rules, the CSS compile and the forms registry all see the filled page. The edge doesn't change.

- **Parts have a draft and versions of their own**, in `parts`, `part_versions` and `part_releases`, as pages do. Drafts are checked and previewed with the parts' drafts, and published with the parts' live versions. A part that has never been live goes live with the first page that uses it.
- **A version of a page that uses parts keeps its source**, in `page_versions.source_html`. (Since January 2027 every version keeps it, to tell whether a page has unpublished changes.) Publishing a part rebuilds each live page from that source, so unpublished edits and moves stay unpublished.
- **All pages or none.** Every live page that uses the part is rendered and checked first. Then they all go live in one transaction, with one sync to the edge.
- **The site's revision guards against races.** A publish that uses parts reads it before rendering and only commits if it hasn't moved. Otherwise it renders again, up to three times.
- **Rebuilt pages use the site's current theme**, as publishing a page does.
- **Rollbacks are separate.** Rolling back a part restores it on every page. Rolling back a page that uses parts restores its own content, with today's parts and theme.
- **A part has to be balanced HTML**: every tag closed, nothing closed twice. Otherwise it could swallow or cut short the page around it.

## Alternatives Considered

### Fill parts in at the edge with HTMLRewriter

- Pros: a changed part needs no rebuild.
- Cons: every cache miss reads more files and runs a rewrite. A page's CSS couldn't be compiled ahead for a part that changes later, and the filled page would never be checked.
- Rejected.

### Rebuild pages from their drafts

- Pros: no new column.
- Cons: publishes edits nobody asked to publish.
- Rejected.

### Rebuild each page with the theme it was last published with

- Pros: a part's publish never carries a theme change with it.
- Cons: a header written with new theme classes would be unstyled on every page not published since.
- Rejected.

### Record which pages use which parts in a table

- Pros: no HTML to read when a part changes.
- Cons: a second copy of what the HTML says, to keep in step.
- Rejected while sites are small enough to read.

## Consequences

- Theme changes that haven't reached some pages go live there when a part they use is published.
- Publishing a part takes three pipeline calls for each page that uses it, eight pages at a time. The server logs how long that took. A site with hundreds of pages may need it moved to a queued job.
- Each part publish adds a version for every page it touches, and nothing deletes old versions.
- `page_versions` rows are no longer strictly immutable. When the same HTML is published from a different source, the row takes the new source.
- Moving something between a page and a part in one step can be refused both ways round. The way through is a part with a new name.

## Related

- Plan: [`docs/plans/add-shared-site-parts.md`](../plans/add-shared-site-parts.md)
- [ADR-005](ADR-005-persist-random-element-ids.md), [ADR-038](ADR-038-sync-each-site-whole-from-one-job.md), [ADR-042](ADR-042-serve-public-draft-previews-under-drafts-prefix.md)
