---
title: Add section guides for assistants
depth: detailed
created: 2026-12-29
decisions:
  - docs/decisions/ADR-049-guide-assistants-with-mcp-skills.md
---

# Add section guides for assistants

Give assistants a guide for building each kind of section, written as a `SKILL.md` file. A guide teaches judgement (what to ask, what makes the section work, how it changes with the business), with sample outputs to learn from. The MCP server serves the guides in two ways: as MCP skills, which Claude loads natively, and through two read-only tools for assistants that can't load skills. The first three are FAQ, hero and services.

## Context

SPEC §11 planned copyable sections and page starters. Copied sections make sites look alike, and an assistant can already write HTML. What it lacks is what a good designer would ask and decide for this business.

What shapes the work (paths are under `apps/server` unless they start elsewhere):

- **MCP has a Skills extension** (SEP-2640, `io.modelcontextprotocol/skills`) for exactly this: a server lists its `SKILL.md` files, and the client loads one when it's needed.
- **Claude supports it.** According to Anthropic's docs, it's generally available since 18 December 2026 in Claude chats and Claude Code. It's on by default for Pro, Max and Ultra. For Team and Enterprise it's off until an owner turns it on. `claude -p`, the Agent SDK and some other set-ups can't load skills.
- **ChatGPT isn't known to support it.** No source was found either way. It does support tools. Anthropic's docs also advise keeping a tool that does the same job, for clients without skills.
- **`rmcp` 3.12, already in use, implements it.** It routes `skills/list`, `skills/get` and `resources/read`, answers `server/discover`, and has the types to build a skill entry with its digest and check it (`src/model/skill.rs`).
- **The server** (`src/mcp.rs`) declares only tools today. Its instructions (`resources/mcp/instructions.md`) are compiled into the binary with `include_str!`.
- **The house rules refuse `<details>` and `<summary>`** (`ALLOWED_TAGS` in `src/html/allowlist.rs`), so an FAQ whose answers open and close can't be built. The native elements need no script.

## Approach

### The guides

Each guide is a folder in `resources/mcp/skills/`: `faq-section/SKILL.md`, `hero-section/SKILL.md` and `services-section/SKILL.md`. The frontmatter has `name` (the folder's name) and `description`, which says what the guide is for and when to load it. One file holds everything, samples included, so both ways of reading it give the same text. Each has the same parts, and is kept to about 200 lines:

1. **When to use it**, and when something else is better.
2. **Find out first.** What to look for in the site's existing pages, then what to ask the owner. Facts such as prices, opening hours, qualifications, insurance and reviews come from the owner. If they aren't known, the assistant asks or leaves them out, and never makes them up.
3. **What makes it work**, as specific guidance on content, order and length.
4. **How it changes with the business.** The questions behind the differences (urgent or planned? anxious or practical? who's choosing, and what do they compare?), worked through for a dentist and a plumber.
5. **How to build it**: the HTML elements, accessibility, the site's own theme classes, when a theme component class or a shared part fits, and what plain CSS is for.
6. **Two samples** with different layouts and content, for different trades. They're introduced as examples of the thinking, with invented businesses whose facts must not be reused.
7. **Check before saving**: a short list, ending with a test of whether the section would still make sense with a competitor's name on it.

The guides say what to decide, not one layout to use. They don't repeat the house rules, which the server's instructions already give.

The samples are `html` code blocks: whole sections that pass the house rules without warnings, built with the example theme in the server's instructions and Tailwind's own utilities. The text goes through the `copywriting` and `humanizer` skills, and the markup through `no-ai-design-slop`.

### Serving them

- **The guides are compiled into the binary**, as the instructions are, so there's nothing to deploy and nothing to load. A new `src/guides.rs` holds them, reads each one's name and description, and builds its skill entry with `rmcp`'s types. A test catches a broken guide.
- **As skills:** `get_info` also declares resources and the skills extension, with `enable_skills()`. `list_skills`, `get_skill`, `list_resources` and `read_resource` answer from `src/guides.rs`. The resource methods serve nothing but the guides. These handlers run outside Laravel's context, which only `call_tool` restores, so they mustn't use config or the database.
- **As tools:** `list_guides` gives each guide's name and description, and `get_guide` takes a name and gives its text without the frontmatter, as plain text rather than JSON so the Markdown stays readable. An unknown name gives an error that lists the real ones. Both are read-only and need no site.
- **Every signed-in user gets the same guides.** They hold nothing private. The endpoint still needs a token.
- The server's instructions gain one step: before writing a section that has a guide, read the guide, as a skill if it's offered and otherwise with `get_guide`.

### Collapsible answers

Allow `<details>` and `<summary>`, with `open` on `<details>` and `name` for groups where one closes another. They're added in `src/html/allowlist.rs` and in `packages/html/src/allowlist.ts`. Shared parts still can't be placed inside a `<details>`. The checks don't notice a missing `<summary>`, so the guide does. Tailwind's `group` class gets an `unknown-class` warning because it makes no CSS of its own, so the samples use `open:` and plain CSS instead. The FAQ guide covers when to use them (a long list that people scan) and when to leave answers open (a few, or ones that matter to everyone).

### Do they help?

Before the PR, compare pages built with and without the guides. Four fresh agents get the same instructions, theme and short brief: a dentist and a plumber, each with and without the three guides. Each writes one page. They get the guides as text, so this tests what the guides say and not whether an assistant finds them. The pages are checked against the house rules and viewed at desktop and phone sizes. Another fresh agent judges them without knowing which had guides, and I look too, on three questions:

- Do the two businesses' pages differ in what they say and how they're laid out?
- Did any page invent a fact the brief didn't give?
- Is each page with guides better than its pair without?

If the answers are weak, the guides change and the comparison runs once more. The findings go in the PR. This compares a few pages by eye, so it's a sense check. A repeatable measure belongs to `add-mcp-agent-evals`.

## Alternatives considered

- **Copyable sections and page starters**, as SPEC §11 had it: every site ends up looking alike, and each one needs upkeep as themes change.
- **Skills only:** the cleanest, but ChatGPT and Claude set-ups without skills would get nothing.
- **Tools only:** works everywhere, but misses how Claude finds and loads skills by itself, and typing `/` to pick one.
- **MCP prompts:** made for a person to pick from a menu. An assistant can't fetch one itself.
- **Everything in the server's instructions:** each connection would carry every guide, whether it's needed or not.
- **Guides stored in the database, editable by owners:** useful later, such as "how we write about our clinic". It needs its own checks, since text written by one member would direct another's assistant.
- **Read the guides from a folder** with `rmcp`'s `SkillCatalog`: less code for the skill methods, but the release, the smoke run and start-up would all need to find the folder, and a broken guide would show up at deploy instead of in a test.

## Scope

- In: three guides, skills and tools, `<details>`, the instructions, the comparison, SPEC §11, an ADR.
- Out: guides for team, testimonials, contact and whole pages (new tasks once these three prove useful), guides written by owners, site kits, screens in the Loft, and a repeatable eval.

## Action items

- [x] Allow `<details>` and `<summary>` in `src/html/allowlist.rs` and `packages/html`, with tests in both, and add them to the parity fixture.
- [x] Add `src/guides.rs` with a first draft of the FAQ guide, and its tests.
- [x] Declare skills in `get_info`, and serve them in `src/mcp.rs`.
- [x] Add `list_guides` and `get_guide`, with their hints in `tests/mcp.rs`.
- [x] Finish the FAQ guide and try it on both businesses. Then write hero and services.
- [x] Run the guides through `copywriting`, `humanizer` and `no-ai-design-slop`.
- [x] Test every sample against the house rules with the example theme, in Rust and in `apps/pipeline`'s tests.
- [x] Update `resources/mcp/instructions.md`, `scripts/mcp-smoke.ts` (its client needs `versionNegotiation` to use the new protocol version), `apps/server/docs/mcp-checklist.md` and the facts in `.claude/product-marketing.md` (it says 20 tools; there will be 37).
- [x] Run the comparison, and change the guides if it calls for it.
- [x] Record the ADR. Update SPEC §11 (sections, starters and the kits lines), and point `add-site-kits-dental-clinic` at guides instead of sections and starters.
- [x] Run `vp check`, `vp test`, and `rust:check`, `rust:test` and `mcp:smoke` through `vp run --filter server`.

## Testing

- **Protocol:** `server/discover` and `initialize` declare skills. `skills/list`, `skills/get` and `resources/read` answer over the real endpoint. These use the 2026-07-28 headers and `_meta`, which the current test helper doesn't send. The digest matches the bytes. Each entry passes `rmcp`'s `Skill::validate`. A URI outside the guides is refused, and so is a request without a token.
- **Older clients:** everything that works today over earlier protocol versions still does.
- **Tools:** the text matches the skill's body. An unknown name lists the real ones.
- **Content:** every guide has a name that matches its folder and a description, and each `html` block passes the checks with no warnings, inside a page that supplies an `<h1>` when the sample has none.
- **In production, by a person:** Claude shows the guides and loads one when asked for an FAQ. ChatGPT calls `get_guide`.

### What the comparison found

Two rounds, each judged by a fresh agent that didn't know which pages had guides. The guides were revised between rounds. The pages without guides were the same in both.

| Round | Dentist               | Plumber                  |
| ----- | --------------------- | ------------------------ |
| 1     | With guides, slightly | Without guides, slightly |
| 2     | With guides, slightly | Without guides, slightly |

- **More specific to the business:** in both rounds, the two pages without guides were more alike than the two with them. The judges called them template-like, with most answers hidden and the FAQ repeating the prices.
- **Fewer invented facts by round 2:** the plumber page without guides won by adding its own advice about gas and renting. The one with guides left both for the owner, who couldn't be asked in this test.
- **Changed after round 1:** keep a question people often ask even when its answer is missing, get safety advice from the owner, and don't repeat the page in the FAQ.
- **Changed after round 2, and not compared again:** don't publish a page that names something dangerous until it says what to do.

This is four guided pages, so it shows a direction and not a measured gain. It doesn't show that the guides make every page better.

## Risks

- **An assistant ignores the guides.** The instructions name the step, and each description says when to load it. The production check shows whether it happens.
- **Samples get copied.** There are two unlike ones in each guide, and the closing check asks about it. The comparison looks for it.
- **Claude may be slow to notice.** Anthropic's docs say a connector's new skills can take up to a day to show. The tools work at once, though a client may need to reconnect to see them.
- **Loading twice.** Claude could load the skill and also call `get_guide`. That wastes some context and does no harm. The instructions say to use one.

## Decisions

- [ADR-049](../decisions/ADR-049-guide-assistants-with-mcp-skills.md): guide assistants with MCP skills.
