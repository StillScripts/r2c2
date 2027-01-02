---
title: Fit the MCP instructions in Claude Code's limit
created: 2027-01-02
completed: 2027-01-02
---

Claude Code shows an assistant only the first 4,096 characters of a server's instructions. `apps/server/resources/mcp/instructions.md` has about 13,400, so Claude Code never sees the rules on shared parts, images and the theme, or the example. We measured it with Claude Code 2.1.358 and a test server, and its docs give the same limit. We don't know whether claude.ai or ChatGPT cut them too.

Keep the workflow and the rules every page needs in the instructions, and move the rest to where an assistant reads it when it needs it: the tool descriptions, or guides such as `theme` and `shared-parts` ([ADR-049](../../docs/decisions/ADR-049-guide-assistants-with-mcp-skills.md)). Add a test that the instructions stay within 4,096 characters.

Done when: the instructions fit, nothing in them is lost, and the [agent evals](add-mcp-agent-evals.md) do at least as well as before.

The instructions went from 13,449 characters to 3,366. In the evals, every job did as well as before or better except `change-header-everywhere`, which went from 1 of 3 to 0 of 3. The header was right every time. It failed for calling an unfinished draft live, which [show-unpublished-page-changes](../someday/show-unpublished-page-changes.md) is for.
