---
title: Allow inline styles and page CSS
depth: detailed
created: 2026-12-28
decisions:
  - docs/decisions/ADR-048-serve-a-pages-own-css-from-its-stylesheet.md
---

# Allow inline styles and page CSS

Let pages and shared parts use plain CSS: `<style>` blocks, and `style` attributes on elements. The server checks it and, at publish, moves it into the page's own stylesheet, so the page security policy stays exactly as strict as it is. Tailwind and the site's theme stay the main way to style a site.

## Context

HTML from elsewhere often carries a little plain CSS, and some designs need CSS that Tailwind classes express badly, such as keyframes or a one-off gradient. Both forms are refused today: `attribute_problem` (`src/html/allowlist.rs`) gives `no-style`, and `style` isn't in `ALLOWED_TAGS`.

What shapes the work (paths are under `apps/server` unless they start elsewhere):

- **The page policy** is `style-src 'self'` (`packages/core/src/headers.ts`), one fixed header for every page. It blocks `<style>` and `style` attributes in the browser. With `default-src 'self'` and `img-src 'self' data:`, it also stops CSS loading anything from another host.
- **Each page already has its own stylesheet.** `build_release` (`src/html/release.rs`) collects the page's classes, and the pipeline Worker (`apps/pipeline`, running `packages/html`) compiles them with the theme. The CSS is stored as a `stylesheets` row and served as `/assets/<hash>.css`.
- **Tailwind drops theme variables nothing uses.** In a test, `--color-brand` was missing from the CSS when no class used it, so `var(--color-brand)` in a page's own CSS would silently do nothing. Compiling the page's CSS together with the theme kept it, and put that CSS after Tailwind's layers. It took about 25 ms.
- **An existing bug:** `packages/html/src/theme.ts` caches one compiler per theme, and Tailwind's `build()` remembers every class it has been given. A page's stylesheet can hold classes from pages compiled earlier with the same theme, so its hash depends on what else was published. Any use of a theme variable would leak the same way.
- `lightningcss` is already a dependency and checks themes for syntax errors (`src/html/theme.rs`).
- **Image deletion** (`users_of` in `src/media.rs`) searches page, part and theme text for an image's URL. Nothing searches compiled stylesheets, which is where a published page's CSS will be.

## Approach

### What an author can write

- `<style>` blocks in the page's `<head>` or `<body>`, or in a shared part. No attributes: `media` belongs in an `@media` rule, and `type="text/tailwindcss"` belongs in the theme.
- `style` attributes on any allowed element, `<html>` and `<body>` included.
- The draft keeps both as written, and `get_page` returns them. A `<style>` gets no `data-r2c2-id`.
- A page's CSS applies to that page only. A part's CSS applies on every page that uses the part.

### What's checked

A new `src/html/css.rs` parses each block and attribute with `lightningcss` and its `visitor` feature. Problems carry a line, so `Filled::locate` maps them to the page or the part. All of these are errors:

| Problem                                                                                                                                 | Rule           |
| --------------------------------------------------------------------------------------------------------------------------------------- | -------------- |
| The CSS has a syntax error                                                                                                              | `css-syntax`   |
| `@import` or `@namespace`, or Tailwind's own `@theme`, `@utility`, `@apply` and `@tailwind`, or any at-rule `lightningcss` doesn't know | `css-at-rule`  |
| A `url()` that isn't an image in the site's media library, such as another host, `data:` or a font file                                 | `css-url`      |
| A Tailwind function: `theme()`, `--theme()`, `--alpha()` or `--spacing()`                                                               | `css-function` |

- Everything else is allowed: `@media`, `@supports`, `@container`, `@keyframes`, `@layer`, `@property`, `@font-face` with `local()`, nesting and custom properties.
- Whether the library holds an `/assets/` image is checked at publish and preview, as it is for `<img>`: `media_urls` also returns the ones in CSS.
- An unknown property or value isn't an error. Browsers ignore those.
- The errors for Tailwind's at-rules point to `update_theme`, and those for its functions to `var(--…)`. Tailwind throws on a bad `theme()` value, which would otherwise surface only at publish, with no line.
- CSS counts towards the page's 500 KB or the part's 100 KB.

The checks give clear errors early. The page policy is still what stops a request to another host, so a URL the parser misses can't leak anything.

### How it's published

`build_release` renders the page as now, then:

1. **Takes the `<style>` blocks out** of the HTML in document order, and prints each from its parsed form, so nothing left open can affect what follows.
2. **Replaces each `style` attribute** with a class, `s-` plus a hash of its declarations. Equal styles share one class. The rule is `.s-<hash>:not(#\#):not(#\#):not(#\#)`: the `:not()`s match everything and add the weight of three ids, so an inline style still beats the page's other rules. One difference from a browser is accepted: an inline `!important` loses to an `!important` Tailwind class such as `flex!`, because CSS layers reverse the order for `!important`. The attribute's value has its entities decoded first (`font-family: &quot;Inter&quot;`), because `lol_html` gives it as written and the checks see it decoded.
3. **Sends the CSS** to the Worker with the classes, in a new optional `css` field on `compileCss`. The Worker compiles the theme, then the page's CSS, then the inline rules.

What's served has no `<style>` and no `style` attribute; a release that still has one fails with an internal error. The page policy, the edge and the database don't change. Previews and part publishes go through the same code.

Generated classes aren't sent as Tailwind candidates, so they get no `unknown-class` warning. An author's own classes, defined in the page's `<style>`, would get that warning wrongly, so class names used in the page's CSS are left out of the check. They're still sent to be compiled, so a page can add to the theme's `btn`. A part checked alone can't see the page's CSS, so a class defined only there still gets the warning, which blocks nothing.

### The compiler bug

`Theme.build` in `packages/html/src/theme.ts` starts a fresh compiler for each call, with the page's CSS if there is any, so it becomes async. The cached design system, which answers the class check, stays, and loading a theme still compiles it once, which is how `themeProblem` finds errors. So a page's CSS depends only on its theme, its classes and its own CSS. Some pages get a new stylesheet hash the next time they're published. Nothing changes on live pages until then.

### Deleting images

`users_of` also searches the stylesheets of a page's versions, so an image used only in published CSS can't be deleted.

### What assistants are told

`resources/mcp/instructions.md` drops the ban and says when to use each: the theme for anything that repeats, a `<style>` block for what one page needs, and `style` for a one-off value. It says to use the theme's variables (`var(--color-brand)`), so a rebrand still reaches the page.

## Alternatives considered

- **Allow each page's CSS by hash in the policy:** the policy would differ per page, so every hash would have to reach the edge with the page. `style` attributes also need `'unsafe-hashes'`.
- **`style-src 'unsafe-inline'`:** simplest, but it gives up a protection on every site for a feature few pages use.
- **Add the page's CSS in Rust, after Tailwind's:** no change to the Worker, but theme variables that no class uses would be missing.
- **Turn inline styles into `!important` rules:** they would then beat the author's own `!important` rules, which real inline styles don't.
- **Scope a part's CSS to the part:** safer by default, but it surprises anyone pasting CSS that styles `body`. An author can use `@scope`.
- **Allow `data:` images:** the policy permits them and pasted CSS uses them for small icons. They're usually SVG, which the media library refuses, so this keeps one rule. It can be relaxed later.

## Scope

- In: `<style>` and `style` in pages and parts, the checks, publishing, previews, image use, the compiler fix, assistant instructions, SPEC §12 and an ADR.
- Out: a separate stylesheet file for each page, web fonts in the media library, `data:` images, changes to theme rules, and `packages/html`'s own TypeScript checker, which production doesn't use. It stays strict.

## Action items

- [x] Add failing tests in `packages/html` and `apps/pipeline`: one page's classes don't appear in the next page's CSS, and `compileCss` with `css` keeps the theme variables it uses.
- [x] Fix `Theme.build`, and add the optional `css` field to `PipelineRequest`, `parseRequest` and `respond`.
- [x] Add `css` to `Pipeline::compile_css` in `src/html/pipeline.rs`, its Worker client and the test doubles.
- [x] Turn on `lightningcss`'s `visitor` feature and write `src/html/css.rs`: check a block or an attribute, list its image URLs and class names, and print it.
- [x] Allow `<style>` and `style` in `src/html/allowlist.rs` and `sanitise.rs` (`ammonia` panics unless `style` also leaves its `clean_content_tags`), replace `StyleAttribute` with the new problem kinds, and run the CSS checks in `house_rules`.
- [x] Skip `<style>` in `assign_element_ids`, name it in the `OpenPart` message for a part that leaves one open, and add CSS to `media_urls`.
- [x] Move the CSS in `build_release`.
- [x] Search stylesheets in `users_of`.
- [x] Drop the two inline-style cases from `packages/html/src/parity.test.ts` and update its fixture, with a Rust test for each instead.
- [x] Update `resources/mcp/instructions.md`, `scripts/mcp-smoke.ts` and `tests/mcp.rs` with its snapshot (both expect `no-style`) and `docs/mcp-checklist.md`.
- [x] Record the ADR, and update SPEC §12 and `docs/laravel-rust-spec.md` §7.
- [x] Run `vp check`, `vp test`, `vp run --filter server rust:check`, `rust:test` and `mcp:smoke`.

## Testing

- **Checks:** each error with its line, in a page and in a part. `url()` inside `var()` fallbacks, `image-set()` and custom properties. Nested at-rules. Tailwind functions. Quotes written as `&quot;` in a `style` attribute. `</style>` inside a CSS string or comment.
- **Publishing:** no `<style>` or `style=` is left in the HTML. Equal inline styles share a class. An existing `class` attribute is kept. The CSS order is theme, page, inline. A page without its own CSS gives the same HTML as before.
- **Real Tailwind**, in `apps/pipeline`'s tests: theme variables, `@keyframes`, `@media` and a rule that overrides a utility.
- **In a browser**, with the real page policy: a page using a `<style>` block, inline styles, a theme variable, a part's CSS and a background image looks right and logs no policy errors. An inline style beats an id rule and loses to a page rule's `!important`.
- **Images:** one used only in a published page's CSS can't be deleted.

## Risks

- **The two parsers disagree about where a `<style>` ends.** `lol_html` rewrites and `html5ever` checks. Publishing fails if the release still holds a `<style>` or a `style` attribute.
- **Pages drift from the theme.** The instructions put the theme first, and `prefer-components` still warns. A rebrand won't reach colours written straight into a page.
- **Part CSS reaches the whole page.** The instructions tell authors to use class names that start with the part's name.
- **The server and the Worker deploy separately.** An old Worker would ignore `css`. `deploy.yml` deploys the Worker first, so a new server never meets an old one unless the Worker's deploy was skipped.
- **`lightningcss` is an alpha release.** It's pinned, and themes already rely on it.

## Decisions

- [ADR-048](../decisions/ADR-048-serve-a-pages-own-css-from-its-stylesheet.md): allow plain CSS in pages, and serve it from the page's stylesheet instead of loosening the page policy. It amends ADR-018.
