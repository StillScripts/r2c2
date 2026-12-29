# ADR-048: Serve a page's own CSS from its stylesheet

## Status

Accepted

## Date

2026-12-29

## Context

Pages could only be styled with Tailwind classes. `<style>` blocks and `style` attributes were refused, so HTML from anywhere else had to be rewritten before it could be saved.

The refusal wasn't only taste. Every page is served with `style-src 'self'`, so the browser ignores both. CSS can also load files from other hosts, which tells them who visited, and pages make no third-party requests.

## Decision

**Pages and shared parts can hold plain CSS, and publishing moves it into the page's stylesheet.** The draft keeps it as written. The page policy, the edge and the database don't change.

- **`lightningcss` checks it on save.** Broken CSS, `@import`, `@namespace` and Tailwind's own at-rules and functions are errors with a line. `url()` can only load the site's images from `/assets/`.
- **What's served is what was parsed.** The CSS is printed back from its parsed form, so a brace left open can't reach the CSS after it.
- **A `style` attribute becomes a class.** Its rule carries `:not(#\#)` three times, which matches every element and outweighs the page's other rules, as the attribute did.
- **Tailwind compiles it with the theme.** The Worker gets it as `css` on `compileCss`. Theme variables that only this CSS uses are kept. The order is theme, page, then inline styles.
- **Each page compiles alone.** The Worker reused one compiler per theme, which remembered the classes of every page before, so pages got rules they didn't use. It now starts a compiler for each page.

This amends [ADR-018](ADR-018-start-sites-from-tailwind-defaults.md), which counted on the sanitiser stripping `style` attributes.

## Alternatives Considered

### Allow inline styles in the page policy with hashes

- Pros: the HTML is served as written.
- Cons: `style` attributes need `'unsafe-hashes'` too, and the edge would need a different policy for each page.
- Rejected.

### Add `'unsafe-inline'` to the page policy

- Pros: the smallest change.
- Cons: weakens every page, including those with no CSS of their own.
- Rejected.

### Add the CSS in Rust, after Tailwind

- Pros: no change to the Worker.
- Cons: Tailwind drops theme variables no class uses, so `var(--color-brand)` would do nothing.
- Rejected.

### Use `!important` for inline styles

- Pros: a shorter rule.
- Cons: they would beat a page's own `!important` rules, which a `style` attribute doesn't.
- Rejected.

### Limit a part's CSS to the part

- Pros: a part couldn't restyle the page around it.
- Cons: it changes what the author wrote, and `:root` or `body` rules would stop working.
- Rejected. Assistants are told to start a part's class names with its name.

## Consequences

- HTML with its own CSS can be saved as it is, once its images are in the media library.
- Colours written straight into a page don't follow a rebrand. Assistants are told to use the theme first.
- `data:` images in CSS are refused, small icons included.
- An inline `!important` loses to an `!important` Tailwind class such as `flex!`, because CSS layers reverse the order for `!important`.
- Compiling takes about 20 ms more for each page.
- `packages/html`'s own checker, which production doesn't use, still refuses inline styles.

## Related

- Plan: [`docs/plans/allow-inline-styles-and-page-css.md`](../plans/allow-inline-styles-and-page-css.md)
- [ADR-018](ADR-018-start-sites-from-tailwind-defaults.md), [ADR-047](ADR-047-fill-shared-parts-in-at-publish.md)
