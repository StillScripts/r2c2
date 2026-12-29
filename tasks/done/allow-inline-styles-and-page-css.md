---
title: Allow inline styles and page CSS
created: 2026-12-05
plan: docs/plans/allow-inline-styles-and-page-css.md
completed: 2026-12-29
---

Support plain CSS alongside Tailwind, which stays the first-party styling: `style` attributes on elements, and CSS a page brings with it (a `<style>` block or a page stylesheet). Today both are refused: the house rules error on `style` (`no-style`), the allowlist has no `<style>`, and the page CSP is `style-src 'self'`, which also blocks `style` attributes.

Check the CSS in Rust with `lightningcss`, keeping the rules the class check has: no `url(` outside the site's media, and no third-party fonts or imports. Decide how it reaches the browser under the CSP: move page CSS into the page's compiled stylesheet, or allow it by hash.

Related: [ADR-018](../../docs/decisions/ADR-018-start-sites-from-tailwind-defaults.md), [ADR-027](../../docs/decisions/ADR-027-compile-tailwind-through-node.md), [SPEC §12](../../SPEC.md#12-html-house-rules)
