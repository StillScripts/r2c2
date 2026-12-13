---
title: Add Lofty's public home page
depth: simple
created: 2026-12-13
---

# Add Lofty's public home page

`lofty.page/` becomes a public home page for everyone, rendered as a server-side Jinja view with no JavaScript, and cached at Cloudflare. The Loft moves from `/` to `/home`, so `/` never serves a private page and one plain cache rule is safe.

## Scope

- In:
  - **Routes:** `GET /` renders the `home` view for everyone. The Loft's home moves to `GET /home`. Everything that redirects to `home::show` (sign-in, verification, reset, tokens) follows it. Hard-coded links to `/` in the React pages point to `/home`.
  - **The page:** one view, `resources/views/home.html`, styled with its own small Tailwind entry (`resources/css/home.css`) built by Vite. It uses the Loft's look (the Harbour view behind dark glass, the serif headings, the lamp button) and has no scripts. Sections:
    1. **Hero:** "Websites written by the AI you already use", with how to connect and what the AI does, and "Create your loft" (`/sign-up`). "Sign in" sits in the header.
    2. **The 20 tools:** what the AI can do, the house-rule check before saving, versions and rollback, and `r2c2.lofty.page` as proof. The longest section.
    3. **The edge:** published pages are plain HTML served by Cloudflare, so sites stay up while the Loft is down.
    4. **Enquiries:** contact forms email each enquiry and keep it in the loft.
    5. **What it doesn't do yet:** no custom domains yet, and no drag-and-drop editor.
    6. **Start:** "Create your loft" again, then a footer with sign in and the source on GitHub.

    The copy went through the `copywriting` and `humanizer` skills, and the layout through `no-ai-design-slop`: one column of prose under the hero instead of feature cards, no "how it works" steps, and only claims in `.claude/product-marketing.md`.

  - **Head:** title, description, canonical URL, Open Graph and Twitter tags, the theme colour.
  - **Caching:** `/` sends `Cache-Control: public, max-age=300, s-maxage=3600, stale-while-revalidate=86400, stale-if-error=604800` and no `Set-Cookie`. Cloudflare won't cache a response that sets a cookie, so `/` runs without the session, CSRF and Inertia middleware.
  - **Indexing:** every Loft and auth response gets `X-Robots-Tag: noindex`. `public/robots.txt` allows everything, since a disallowed page can't be crawled to find its `noindex`.
  - **Tests:** `/` renders for a guest and a member, carries the cache header and no cookie; `/home` needs sign-in; Loft pages carry `noindex`; sign-in lands on `/home`.
- Out:
  - A Cloudflare Cache Rule: HTML isn't cached by default. After merging, you add one rule in the dashboard (hostname `lofty.page`, path `/`, eligible for cache, respect origin headers). The PR gives the exact steps.
  - A share image for link previews (there's no image pipeline for the app yet), pricing, and a docs site.

## Action items

- [x] Move the Loft to `/home` and update links and tests.
- [x] Add the `home` view, its CSS entry, head tags and copy.
- [x] Send the cache header from `/` and make sure it sets no cookie.
- [x] Add the `noindex` header to the Loft and `robots.txt`.
- [x] Add tests; screenshot the page at desktop and phone widths.
- [x] Note the cache rule in `docs/deploy.md`.
- [x] Run `vp check`, `vp test`, `vp run build` and the Rust checks.
