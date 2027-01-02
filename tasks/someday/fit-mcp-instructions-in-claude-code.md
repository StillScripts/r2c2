---
title: Fit the MCP instructions in Claude Code's limit
created: 2027-01-02
---

Claude Code shows an assistant only the first 4,096 characters of a server's instructions. `apps/server/resources/mcp/instructions.md` has about 13,400, so Claude Code never sees the rules on shared parts, images and the theme, or the example. We measured it with Claude Code 2.1.358 and a test server, and its docs give the same limit. We don't know whether claude.ai or ChatGPT cut them too.

Keep the workflow and the rules every page needs in the instructions, and move the rest to where an assistant reads it when it needs it: the tool descriptions, or guides such as `theme` and `shared-parts` ([ADR-049](../../docs/decisions/ADR-049-guide-assistants-with-mcp-skills.md)). Add a test that the instructions stay within 4,096 characters.

Done when: the instructions fit, nothing in them is lost, and the [agent evals](../active/add-mcp-agent-evals.md) do at least as well as before.
