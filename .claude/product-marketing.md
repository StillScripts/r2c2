# Lofty: product marketing context

Read by the `copywriting` skill before it writes. Keep it to facts we can back up today; update it when they change.

## What it is

Lofty (`lofty.page`) hosts websites that the customer's own AI writes. They connect an MCP client (Claude Code, Cursor or another client that sends an access token) to their loft, and the AI works on their sites through the Loft's MCP tools. The Loft's web app (at `/home`) is where they see their sites and pages, preview drafts and make access tokens.

## Facts we can claim

- The MCP server has 37 tools, and guides that teach an assistant to build FAQ, hero and services sections, a theme and shared parts: create a site, write and replace pages as whole HTML documents, change the theme (Tailwind CSS), preview a draft, publish, roll back to an earlier version, take a page offline, add people as editors or owners, and launch a site. Count them in `apps/server/src/mcp.rs` before quoting the number.
- Every page is checked against the house rules (SPEC §12) before it's saved: no scripts, inline event handlers or `style` attributes, headings in order, alt text. An error refuses the save, with the line to fix. A class the theme can't compile is only a warning.
- Each publish keeps the version it replaced, and rollback puts an older one back.
- Publishing freezes a page to plain HTML in Cloudflare R2, served from Cloudflare's edge. Page visits don't reach the Loft's server, so sites stay up while it's down.
- Contact forms (`<site-form>`) email each enquiry to the site's people and keep it in the Loft.
- Every site gets `<slug>.lofty.page`.
- Proof: `r2c2.lofty.page` was written by Claude and published from a loft.
- The code is open source: github.com/StillScripts/r2c2.

## Not yet (don't imply otherwise)

- Custom domains, pricing or plans, OAuth sign-in for MCP clients (so clients that only do OAuth can't connect yet), images and media uploads, app builds for customers, a drag-and-drop editor.
- No customer count, testimonials or uptime figures exist. Mark them `[NEED: proof]`.

## Voice

Plain, specific and calm, like the Loft itself (`docs/design/loft.md`). Say what happens, not how clever it is.
