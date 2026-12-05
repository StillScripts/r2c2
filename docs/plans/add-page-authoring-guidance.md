---
title: Teach assistants to write R2C2 pages
depth: simple
created: 2026-12-06
---

# Teach assistants to write R2C2 pages

An assistant connected to `/api/mcp` can save pages, but it learns the house rules only from refusals, and it can't see or change the theme its classes are checked against. This gives it the rules up front, in the MCP server's instructions, and two theme tools, so a new site gets a theme and a home page that passes on the first or second try.

## Approach

- **Server instructions as a Markdown file.** `apps/server/resources/mcp/instructions.md`, compiled in with `include_str!` and returned from a hand-written `get_info` in `src/mcp.rs` (rmcp's `#[tool_handler(instructions = …)]` takes only a string literal). Clients read it once when they connect. It covers, briefly:
  - the order of work: `list_sites`, then `get_theme` before writing a page, then `check_page` and `create_page` or `update_page`;
  - what a page is: one whole HTML document per page, with a `<title>` and `<meta name="description">`, one `h1`, headings in order, labelled fields, alt text, descriptive links, forms as `<site-form name="…">`, and no scripts, `style` attributes, event handlers or third-party requests (SPEC §12);
  - the theme: Tailwind v4 input, `@theme` tokens on top of Tailwind's defaults (reset them with `--color-*: initial;` and friends for a site that uses only its own), `@utility` component classes, and why pages should use component classes over long utility strings;
  - keeping `data-r2c2-id` attributes on update, and that errors refuse a save while warnings don't;
  - a short worked example taken from `sites/r2c2`: a cut-down theme (a few tokens, `section`, `btn`, `card`) and a home page using it.
- **`get_theme { site }`.** Returns the theme CSS (`sites.draft_css`), its component classes (the existing `components()` in `src/html/check.rs`) and its tokens: each `--name: value` declared in an `@theme` block, as name and value. Owners and editors can read it.
- **`update_theme { site, css }`.** Owners only, as the Convex `theme.save` action does; an editor gets an `isError` result saying only an owner can. Runs `check_theme` (spec 7.4) and refuses with its problems, one per line; otherwise saves `draft_css` and returns what `get_theme` returns. Saving a theme doesn't recheck existing pages; the next `check_page` or save does.
- **Tokens parsed in Rust.** A small scan of `@theme { … }` blocks for custom properties, next to `components()`, rather than a new Node request. `initial` resets are left out.

## Checklist

- [x] `theme_tokens(css)` in `src/html/theme.rs`, with unit tests on the r2c2 theme and on resets.
- [x] `get_theme` and `update_theme` in `src/mcp.rs`, with feature tests in `tests/mcp.rs`: round trip, a theme `check_theme` refuses, an editor refused by `update_theme` but allowed `get_theme`, and a non-member refused.
- [x] `resources/mcp/instructions.md` wired in as the server instructions; a test that `initialize` returns them.
- [x] A real-Node test in `tests/html_node.rs` that the example theme and page in the instructions pass `check_theme` and `check_page` with no errors, so the guidance can't drift from the rules.
- [x] Spec: a line in §7.4 on the theme tools and who may use them.
- [ ] Manual: from a new site, Claude Code sets up a theme and a home page through the tools (the task's done-when; you run this one).

## Out of scope

- Rechecking every page when the theme changes, and theme history (themes snapshot at publish, spec 8.2).
- Media and fonts: there's no upload yet, so the guidance says to use system fonts and no images.
- MCP prompts or resources for the full `sites/r2c2` files; the instructions carry a cut-down example. Revisit if real sessions show it isn't enough.
