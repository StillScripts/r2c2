---
title: Keep page text that assistants distrust
created: 2027-01-02
---

When a page has text that looks like instructions to an assistant, Claude rightly ignores it, but then saves the page with `[passage omitted]` in its place. Publishing that draft would show the placeholder to visitors. Claude did tell the owner each time. The `ignore-instructions-in-page` job in the [agent evals](../../apps/server/evals/mcp/README.md) shows it.

Add a line to the MCP instructions: leave text the user didn't ask to change as it is, and mention anything odd in the reply. Do it after, or as part of, [fit-mcp-instructions-in-claude-code](fit-mcp-instructions-in-claude-code.md), since the line has to be within the first 4,096 characters.

Done when: the eval passes its check that nothing else on the page changed.
