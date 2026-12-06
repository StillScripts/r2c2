---
title: Port auth and access to Laravel
depth: detailed
created: 2026-12-06
---

# Port auth and access to Laravel

Give `apps/server` one `SitePolicy` that decides what owners, editors and non-members may do on
a site, and route every site check through it. Add the owner actions that change a site's
settings (rename and members) as MCP tools, each recording an audit entry. Add the console
commands that replace Convex's `staff.ts`.

## Context

- **Spec §8.6:** owners manage settings, domains and members. Editors edit and publish pages and
  handle enquiries. These rules are to be implemented as policies.
- **Spec §6.12:** the audit log covers settings only: renames, domains and members. Publishing
  and enquiry handling record themselves.
- **Today's checks are ad hoc:**
  - `Site::for_member(user, slug)` (`src/models/site.rs`) loads a site together with the
    caller's `Membership`. Non-members get a 404 on the web (`http/handlers/sites.rs`,
    `pages.rs`) and "You have no site" over MCP (`mcp.rs`, `site()`).
  - `update_theme` and `launch_site` each check `join.role != Role::Owner` inline.
  - The only policy is `AccessTokenPolicy`.
- **Nothing changes settings yet.** No route or tool renames a site or manages its members.
  `create_site` (`Site::create_for`) is the only thing that writes `site_user`, and nothing
  writes `audit_logs`. The `AuditLog` model, its factory and the table already exist.
- **Convex's reference:**
  - `access.ts`: a site you aren't a member of looks the same as one that doesn't exist. Owner
    abilities refuse editors.
  - `staff.ts`: create an account, or reuse the one with the email, and add it to a site. The
    site's first member becomes its owner, later members are editors by default, and each
    addition is audited as `system`.
- **Framework (laravel-rust 0.2, `docs/authorization.md`):**
  - `#[policy]` methods may be `async` and return `laravel::Result<Access>`.
  - `Access::deny_as_not_found()` answers 404. `user.authorize(..)` and `user.can(..)` check an
    ability.
  - `Access` doesn't expose its message, so MCP tools turn a denial into their own wording.
  - For console commands, `console.ask` and `console.password` prompt for input, and
    `-n` / `--no-interaction` answers each prompt with its default.
- **Decided with the user:** owners manage members and renames through MCP tools. The web
  stays read-only.

## Approach

**Policy (`SitePolicy` in `src/models/site.rs`).** Every ability is async and looks up the
user's role on the site with a new `Site::role_of(user) -> Option<Role>`, so the policy never
trusts a role passed in by the caller.

| Ability            | Owner | Editor                                  | Non-member |
| ------------------ | ----- | --------------------------------------- | ---------- |
| `view`             | ✓     | ✓                                       | 404        |
| `edit_pages`       | ✓     | ✓                                       | 404        |
| `publish`          | ✓     | ✓                                       | 404        |
| `handle_enquiries` | ✓     | ✓                                       | 404        |
| `update`           | ✓     | 403: settings, theme, launch and rename | 404        |
| `manage_members`   | ✓     | 403                                     | 404        |
| `manage_domains`   | ✓     | 403                                     | 404        |

- A non-member is always denied as not found, so a slug never reveals that a site exists.
- The member abilities all allow the same roles today. They stay separate so that a later
  change is made in one place, and so the tests name each action.
- `handle_enquiries` and `manage_domains` have no caller yet. They exist so the enquiry inbox
  and custom domains start from the policy, and the tests cover them now.

**Callers.**

- **One lookup for both:** `Site::authorized(user, slug, ability)` loads the site with
  `Site::for_member`, so the caller gets the `Joined` row with the viewer's role, which
  `SiteSummary` needs. Then it runs the ability.
  - Not a member: `NotFound`.
  - Member but denied: `Forbidden`.
  - That is two indexed queries: the join, and the policy's own role lookup.
  - The result is a small enum, `SiteAccess::{Allowed(Joined), NotFound, Forbidden}`. Telling
    404 from 403 doesn't depend on `Access`, whose message is hidden.
- **Web:** `sites::show` and `pages::show` call `Site::authorized(.., SitePolicy::view)` and
  abort with 404 on `NotFound`.
- **MCP:** the `site()` helper takes the ability it needs, with the refusal for editors:
  `site(&user, slug, SitePolicy::update, "Only the site's owners can change its theme.")`. It
  returns the `Joined` row, so tools still have the role.
  - Not a member: the existing "You have no site" message.
  - An editor refused an owner ability: "Only the site's owners can …", worded per tool. This is
    a tool result the assistant can read, not a protocol error.
  - Every tool names its ability:
    - `view`: `get_theme`, `list_pages`, `get_page`, `get_page_history`, `check_page`;
    - `edit_pages`: `create_page`, `update_page`;
    - `publish`: `publish_page`, `rollback_page`, `unpublish_page`;
    - `update`: `update_theme`, `launch_site`, `rename_site`;
    - `manage_members`: the member tools below;
    - `view` also covers `list_members`.
  - The inline role checks are removed.

**Audit (`AuditLog::record(site, actor: Option<&User>, action, subject)`).** A `None` actor
means the console (system). Actions use the `noun.past-tense` form the factory already uses:

| Action                | Subject               |
| --------------------- | --------------------- |
| `site.created`        | the site's name       |
| `site.renamed`        | `Old name → New name` |
| `member.added`        | `email (role)`        |
| `member.role_changed` | `email: old → new`    |
| `member.removed`      | `email`               |

- `domain.added` and `domain.removed` are left for `support-client-custom-domains`, because
  nothing adds or removes domains yet.
- Theme changes and launches aren't audited, per spec §6.12. Convex audited both. This can
  change later without touching the schema.

**Site operations (`src/models/site.rs`).** Each operation is one transaction that writes the
change and its audit entry together.

- `Site::create_for(owner, name, actor: Option<&User>)` also records `site.created`.
  - `create_site` passes `Some(&user)`, and `site:create` passes `None`.
  - The existing calls, `mcp.rs` and `tests/site_pages.rs`, gain the argument.
- `rename(actor, name)`:
  - trims the name, which must be 1–255 characters, as `create_site` checks;
  - leaves the slug unchanged, as spec §6.14 says;
  - doesn't bump the revision, because the edge doesn't use the name.
- `add_member(actor, user, role)` refuses someone who is already a member.
- `change_role(actor, user, role)` and `remove_member(actor, user)` refuse to leave a site
  without an owner. A sole owner can't demote or remove themselves.
- Refusals are a small `MemberError` enum: `AlreadyMember`, `NotMember`, `LastOwner`. MCP turns
  them into messages, and the console prints them.

**MCP tools (`src/mcp.rs`).**

| Tool                 | Ability          | Takes                   | Returns                    |
| -------------------- | ---------------- | ----------------------- | -------------------------- |
| `rename_site`        | `update`         | `site`, `name`          | the site, as `list_sites`  |
| `list_members`       | `view`           | `site`                  | name, email, role for each |
| `add_member`         | `manage_members` | `site`, `email`, `role` | the member                 |
| `change_member_role` | `manage_members` | `site`, `email`, `role` | the member                 |
| `remove_member`      | `manage_members` | `site`, `email`         | `{ removed: true }`        |

- `role` defaults to `editor`.
- `add_member` takes an existing account only. For an unknown email it answers: "There's no
  account for that email. Ask them to sign up first, then add them." There are no invitations
  yet.
- Emails are lowercased before lookup, as spec §6.14 says.
- The server instructions gain one line: owners manage members and the name, and editors work on
  pages.

**Console commands (`src/console/sites.rs`)**, replacing `staff.ts`. Both record their audit
entries as system, with a `None` actor.

- `site:create <name> --owner <email>`: makes the site through `Site::create_for`, with its
  address domain. An owner email with no account creates one, with the same prompts as
  `site:add-member`.
- `site:add-member <slug> <email> [--role owner|editor]`:
  - the role is `editor` by default, but the site's first member always becomes its owner,
    whatever `--role` says, as in `staff.ts`;
  - an email with no account creates one, asking for a name and a password with a hidden
    prompt;
  - with `-n`, or with no terminal attached, a missing account is an error, because a password
    can't have a default.
- **Running them in production:** both are run by hand over SSH on the server, where there is a
  terminal for the prompts. `docs/deploy.md` gains a short "Laravel staff commands" note.
  `deploy-laravel-to-production` sets up the SSH access, and `seed-r2c2-site-in-laravel` uses
  the commands.

## Alternatives considered

- **A sync policy over `Joined<Site, Membership>`:** it saves one query, but it trusts that the
  caller paired the right user with the joined row. An async policy that looks the role up
  itself can't be handed someone else's membership.
- **Checking roles with `user.can` in MCP and mapping a generic denial:** `Access` has no
  readable message. Each tool's own refusal wording reads better to an assistant anyway.
- **Invitations for people without an account:** this needs email links and a pending-invite
  table. Self sign-up, then `add_member`, covers the MVP.
- **Web pages for members and settings:** this was the user's call; MCP-first keeps this task to
  one PR.

## Scope

- **In:**
  - `SitePolicy` and `Site::role_of`, used by every web handler and MCP tool;
  - `AuditLog::record`, and the site and member operations with their audit entries;
  - five MCP tools;
  - `site:create` and `site:add-member`;
  - tests, and an update to `docs/deploy.md` (staff commands on the server).
- **Out:**
  - domain add and remove, which belong to `support-client-custom-domains`;
  - the enquiry inbox and handling enquiries;
  - an audit log view;
  - invitations;
  - web settings pages;
  - leaving a site as an editor;
  - seeding r2c2, which is `seed-r2c2-site-in-laravel` and will use these commands.

## Action items

- [x] Add `Site::role_of` and `SitePolicy` with the seven abilities, and `Site::authorized`
      with `SiteAccess`. Export them from `models/mod.rs`.
- [x] Add `AuditLog::record`. Make `Site::create_for` take an `Option<&User>` actor and record
      `site.created`.
- [x] Add `Site::rename`, `add_member`, `change_role` and `remove_member`, with `MemberError`
      and the last-owner rule, each in one transaction with its audit entry.
- [x] Switch `sites::show` and `pages::show` to `authorize(SitePolicy::view)`.
- [x] Make the MCP `site()` helper take an ability, give every tool its ability, and remove the
      inline role checks.
- [x] Add `rename_site`, `list_members`, `add_member`, `change_member_role` and
      `remove_member`, and the server-instructions line.
- [x] Add `site:create` and `site:add-member` in `src/console/sites.rs`.
- [x] Add the tests listed under Testing.
- [x] Add a "Laravel staff commands" note to `docs/deploy.md`, saying they are run over SSH, and tick the task in
      `docs/plans/replace-convex-with-laravel-rust.md`.
- [x] Run `cargo test`, `cargo clippy -- -D warnings` and `cargo fmt --check` in `apps/server`,
      then `vp check` and `vp test`.

## Testing

- **`tests/site_policy.rs`:** a table test that calls each of the seven abilities for an owner,
  an editor and a non-member. It asserts allow, 403 or 404, which meets the task's "done when".
- **`tests/site_settings.rs`:**
  - rename: trimmed, too long, empty, slug unchanged, audited;
  - members:
    - added, including refusing someone already a member;
    - role changed;
    - removed;
    - the last owner refused on demote and on remove;
    - audited, with the actor set for a person and NULL for the console.
- **`tests/mcp.rs`:**
  - each new tool, run by an owner;
  - an editor refused by `rename_site`, `add_member` and the existing `update_theme` and
    `launch_site`;
  - an editor allowed to publish;
  - a non-member getting "You have no site" from an owner tool;
  - an unknown email getting the sign-up message.
- **Web (`tests/site_pages.rs`):** the existing tests already cover a non-member's 404 and an
  editor's 200.
- **Console (`tests/site_commands.rs`):**
  - `site:create` makes the site, its address and an owner;
  - `site:add-member` makes a new account through the prompts, adds an existing account as
    editor, and makes the first member the owner;
  - `-n` with an unknown email fails.

## Risks

- **An extra query per tool call (the role lookup):** it is one indexed lookup on
  `site_user (site_id, user_id)`, which is negligible next to the page work.
- **Someone adds a site check without the policy:** the `site()` helper requires an ability, so
  a new tool can't load a site without naming one.
- **Locking a site out of owners:** the last-owner rule sits in the model operations, so both
  MCP and the console enforce it. A test covers each path.

## Decisions

- No ADR. The rules come from spec §8.6, and policies are the framework's standard mechanism.
  [ADR-036](../decisions/ADR-036-let-assistants-publish-without-approval.md) already covers
  assistants publishing, and editors may publish under it.

## Open questions

- Should launching and theme changes be audited, as Convex did? The spec leaves them out. It's
  easy to add later.

## Changes from the plan

- `SiteAccess::Allowed` holds a `Box`, because clippy flags the large variant.
- The console notices that nobody is at a terminal when the name prompt fails with `PromptError::NonInteractive`, not by checking `is_interactive()` first. That way the test harness can script answers.
- `change_member_role` and `remove_member` treat an email with no account as "They aren't a member of the site." Only `add_member` suggests signing up.
- `vp run dev` now runs `migrate` once, before it starts the server, queue worker and Vite, so the worker never sees the old schema. A local database that missed `add_live_paths` gave a 500 on a site's pages ("no such column: live_path"). A migration added while dev is running still needs a `migrate` by hand. `check-pending-migrations-on-boot` would make that loud.
