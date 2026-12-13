---
title: Delete images from a site's media library
depth: simple
created: 2026-12-13
---

# Delete images from a site's media library

Let a site's owners delete an image from its media library, in the Loft and over MCP, and refuse any image that something could still show: a page's draft, its live version, any older version a rollback could bring back, or the theme. Deleting removes the `media` row, then the R2 object. An hourly scheduled task sweeps upload links that expired unfinished, with anything sent to them. This finishes what [ADR-043](../decisions/ADR-043-store-site-media-in-r2-through-the-storage-disk.md) left for later.

## Scope

- In:
  - `media::delete(site, url)`: find the image by its `/assets/<hash>.<ext>` URL, refuse it while it's in use, then delete the row and the R2 object;
  - the in-use check: any page on the site whose draft or any version holds the URL, and the site's draft theme or any theme snapshot (a theme may use `url(/assets/…)`);
  - `DELETE /sites/{site}/media/{file}` in the Loft, with a delete button and confirm dialog on each thumbnail, for owners only;
  - a `delete_media` MCP tool, for owners only;
  - `media::sweep_uploads`, run hourly by the scheduler, deleting expired `media_uploads` rows and their staging objects;
  - MCP instructions, SPEC and tests.
- Out:
  - pruning old page versions, so an image that has ever gone live can be deleted;
  - purging Cloudflare's cache of the deleted file (nothing links to it any more);
  - cleaning up R2 objects when a whole site is deleted.

## Action items

- [x] Add `MediaError::NoSuchImage` and `MediaError::InUse`, and `media::delete` with its in-use check, in `apps/server/src/media.rs`.
- [x] Add `SitePolicy::delete_media` (owners only).
- [x] Add `DELETE /sites/{site}/media/{file}` (`media::destroy`) and a delete button with a confirm dialog in `media-library.tsx`, shown to owners.
- [x] Add the `delete_media` MCP tool.
- [x] Add `media::sweep_uploads` and schedule it hourly in `src/console/mod.rs`.
- [x] Update `resources/mcp/instructions.md` and SPEC §5.
- [x] Add tests: an owner deletes an unused image (row and object gone); refusals for a draft, a live page, an earlier version and the theme; an editor and a stranger are refused; the sweep removes only expired uploads.
- [x] Run `vp check`, `vp test`, `vp run build`, `vp run --filter server rust:check` and `vp run --filter server rust:test`.

## Decisions taken without the user

The owner wasn't available to approve this plan, so these are the conservative, reversible choices:

- **Any version counts as a use.** Pages keep every version they've published, and `rollback_page` can bring back any of them by hash. So an image that has ever gone live on a page can't be deleted while that page exists. Pruning history would loosen this later; deleting a used image can't be undone.
- **Drafts count too.** Deleting an image a draft uses would make that draft fail to publish.
- **Matching is by text.** An image is in use if its URL appears anywhere in a draft, version or theme, not only in `src` or `srcset`. That can refuse an image only mentioned in text, never allow one that's used.
- **Owners only.** The task says owners; editors can add images but not remove them, as with other destructive site actions.
- **Row first, then the object.** If the R2 delete fails, the object is left behind unused; the other order could leave a row for a missing file, which publish would accept.
- **Expired uploads are swept hourly**, across all sites, by the scheduler that already runs every minute in production.
