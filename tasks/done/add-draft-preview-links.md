---
title: Add draft preview links
created: 2026-10-24
plan: docs/plans/add-draft-preview-links.md
completed: 2026-12-13
---

Let anyone with the link see a page's saved draft on the site's own domain, at a route every site has (`/_drafts/<page-slug>/<hash>`), before it's published. Previews are never indexed (`X-Robots-Tag: noindex, nofollow`) or cached (`no-store`), and work before the site launches. For now the links are public; requiring sign-in for previews is a follow-up (`add-private-draft-previews`).

Related: [SPEC §11](../../SPEC.md#11-later-specs-outlines)
