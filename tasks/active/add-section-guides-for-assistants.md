---
title: Add section guides for assistants
created: 2026-10-24
plan: docs/plans/add-section-guides-for-assistants.md
---

Give the assistants that build Lofty sites a guide for each kind of section, written like a `SKILL.md` and served by the MCP server. A guide says what makes a good FAQ, hero or services section, what to ask the owner, and how it should differ between a dentist and a plumber. It includes sample outputs, but nothing to copy.

This replaces the earlier idea of a library of copyable sections and page starters, which would make every site look alike. Start with FAQ, hero and services; team, testimonials and contact come later.

Done when: Claude can load the guides as MCP skills, other assistants can read the same guides through tools, and pages built with them for a dentist and a plumber are clearly different and better than pages built without them. The [comparison](../../docs/plans/add-section-guides-for-assistants.md#what-the-comparison-found) showed clearly different pages, but only a slight win for the dentist and a slight loss for the plumber.

Related: [SPEC §11](../../SPEC.md#11-later-specs-outlines), [ADR-032](../../docs/decisions/ADR-032-run-the-loft-through-mcp-not-built-in-ai.md), [ADR-033](../../docs/decisions/ADR-033-serve-mcp-with-rmcp-and-access-tokens.md)

After merge:

- [ ] In claude.ai or Claude Code, check that the three guides show as skills from Lofty. It can take up to a day.
- [ ] Ask Claude for an FAQ on a real site, and check that it loads the guide and asks for the facts first.
- [ ] Ask ChatGPT the same, and check that it calls `get_guide`.
