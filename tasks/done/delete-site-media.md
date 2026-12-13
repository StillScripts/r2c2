---
title: Delete images from a site's media library
created: 2026-12-13
completed: 2026-12-13
plan: docs/plans/delete-site-media.md
---

Owners can delete an image from a site's media library in the Loft or with the `delete_media` MCP tool. An image that a page's draft, live version or any earlier version uses, or that the theme uses, is refused, so a rollback can't bring back a broken image. Deleting removes the row, then the R2 object. An hourly scheduled task sweeps upload links that expired unfinished, with their staging objects.

Related: [add-site-media-library](add-site-media-library.md)
