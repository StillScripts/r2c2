# ADR-049: Guide assistants with MCP skills

## Status

Accepted

## Date

2026-12-29

## Context

SPEC §11 planned a library of sections and starter pages to copy into a site. A copied FAQ is the same FAQ for a dentist and a plumber, and an assistant tends to change the words and keep the rest.

Pages are written by assistants, which can follow instructions as well as copy HTML. MCP now has a [Skills extension](https://modelcontextprotocol.io/seps/2640-skills-extension) that lets a server give out `SKILL.md` files, and Claude loads them. We found nothing that says ChatGPT does.

## Decision

**The MCP server gives assistants guides to building a section, in place of sections to copy.** Each is a `SKILL.md` that says what to ask the owner, what makes the section work, how it changes with the business and how to build it, with two contrasting samples. The first are FAQ, hero and services.

- **They're served twice, from the same text:** as MCP skills, and through the read-only tools `list_guides` and `get_guide` for assistants that can't load skills.
- **They're compiled into the server**, as its instructions are. Changing one takes a deploy.
- **They're the same for every site.** Members can't write their own.
- **Facts come from the owner.** Every guide tells the assistant to ask, and to leave out what it doesn't know.
- **Samples are tested** against the house rules and the example theme, which is in the `site-theme` guide.

To support FAQs, pages may now use `<details>` and `<summary>`, with `open` and `name`.

## Alternatives Considered

### Sections and starter pages to copy

- Pros: predictable, and quick to use.
- Cons: every site gets the same shapes, and they're only right for the business they were written for.
- Rejected.

### Skills only

- Pros: no extra tools.
- Cons: ChatGPT and older clients would get nothing.
- Rejected.

### Tools only

- Pros: works in every client.
- Cons: an assistant has to think to call them. Clients show skills to the assistant and the user from the start.
- Rejected.

### MCP prompts

- Pros: an older part of MCP.
- Cons: a person has to pick one. The assistant can't load it when it's needed.
- Rejected.

### Everything in the server's instructions

- Pros: nothing to load.
- Cons: every conversation would carry every guide.
- Rejected.

### Guides in a folder read at start-up, or in the database

- Pros: they could change without a new build.
- Cons: the release, the smoke run and start-up would have to find the files, and a broken guide would show up in production in place of a test.
- Rejected.

## Consequences

- Since 2027-01-02, guides also hold what the server's instructions can't: `site-theme` and `shared-parts`. Claude Code cuts instructions off at 4,096 characters, so they keep to the workflow and the rules every page needs, and a test holds them to that.
- Two assistants can build quite different sections from one guide. That's the aim, but a poor result is harder to trace than a poor template.
- Clients may take up to a day to show a new or changed guide.
- Claude's Team and Enterprise plans need an owner to turn skills over MCP on. Until then they have the tools.
- Site kits will bundle guides in place of sections and pages.
- Letting owners write guides needs its own decision, because one member's text would steer another member's assistant.

## Related

- Plan: [`docs/plans/add-section-guides-for-assistants.md`](../plans/add-section-guides-for-assistants.md)
- [ADR-032](ADR-032-run-the-loft-through-mcp-not-built-in-ai.md), [ADR-033](ADR-033-serve-mcp-with-rmcp-and-access-tokens.md)
