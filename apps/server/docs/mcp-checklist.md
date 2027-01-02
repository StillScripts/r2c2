# Manual MCP checklist

A pass over the MCP server's access rules with a real assistant, as an owner, an editor and someone who isn't on the site. `tests/mcp.rs` covers the same rules in process (`an_owner_and_an_editor_work_through_the_access_rules`). `vp run --filter server mcp:smoke` runs most of them against a real server on a fresh database. This pass uses your own local database, and shows how the refusals read to an assistant.

## Set up

1. Start the server and the pipeline Worker, which saving a page needs:

   ```bash
   vp run --filter server dev
   vp run --filter pipeline dev
   ```

2. In `apps/server`, make the accounts:

   ```bash
   cargo run -- mcp:test-accounts
   ```

   It makes the `mcp-test` site and prints a `claude mcp add` command for each account: `loft-owner`, `loft-editor` and `loft-stranger`. Run all three, then start Claude Code and check `/mcp` shows them connected.

To start over, remove the three servers (`claude mcp remove loft-owner`, and so on) and run the command again. It puts the roles back and replaces the tokens, so the old ones stop working. The site keeps its pages, theme and name.

Name the server in each request, such as "using loft-editor, rename the site mcp-test to Blake's Bread".

## Owner (`loft-owner`)

- [ ] `list_sites` shows `mcp-test` with the role `owner`.
- [ ] `create_page` saves a page at `/about`, and `publish_page` publishes it.
- [ ] `create_page` with an inline `onclick` and a `<script>` is refused, and names both.
- [ ] `rename_site` changes the name and keeps the slug. An empty name is refused.
- [ ] `add_member` with an email that has no account says to ask them to sign up first.
- [ ] `add_member` with `mcp-editor@example.com` says they're already a member.
- [ ] As the only owner, `remove_member` and `change_member_role` on `mcp-owner@example.com` are both refused: "A site needs an owner. Make someone else an owner first."

Check the last-owner rule here, with the only owner acting on their own account. An editor who tries it gets the owners-only refusal first, so never reaches the rule.

## Editor (`loft-editor`)

- [ ] `list_sites` shows `mcp-test` with the role `editor`.
- [ ] `get_theme`, `update_page` and `publish_page` work. So does `rollback_page` on `/about`, once it has been published twice.
- [ ] `update_theme`, `launch_site`, `rename_site`, `add_member`, `change_member_role` and `remove_member` are each refused as only for the site's owners.
- [ ] `save_part` makes a `header`, and a page with `<site-part name="header"></site-part>` publishes with it. After another `save_part`, `publish_part` changes the live page.

## Guides

- [ ] In Claude Code, `/skills` lists `faq-section`, `hero-section`, `services-section`, `shared-parts` and `site-theme` from the server. If they don't show, check that the version is 2.1.347 or later.
- [ ] "Add an FAQ to the home page of mcp-test, it's a dentist" loads the FAQ guide, and the assistant asks for the facts before it writes prices or policies.
- [ ] An assistant without skills, such as ChatGPT, calls `get_guide` for the same request.

## Not a member (`loft-stranger`)

- [ ] `list_sites` doesn't show `mcp-test`.
- [ ] `list_pages` on `mcp-test` says "You have no site", and reads the same as on a site that doesn't exist.

## Signing in instead of a token

- [ ] Remove `loft-owner`, then add it again without the header: `claude mcp add --transport http loft-owner http://localhost:8000/api/mcp`. In `/mcp`, choose to sign in. The browser asks to let Claude Code in, names the account and warns that the request comes from this computer.
- [ ] After Allow, `list_sites` works, and Home lists Claude Code as connected.
- [ ] After Disconnect on Home, the next tool call asks to sign in again.

## Changing hands

- [ ] As the owner, make `mcp-editor@example.com` an owner, then make `mcp-owner@example.com` an editor.
- [ ] `loft-owner` can no longer remove anyone.
- [ ] `loft-editor`, now the only owner, can't leave or step down.
- [ ] As `loft-editor`, remove `mcp-owner@example.com`. `loft-owner` no longer sees the site.
