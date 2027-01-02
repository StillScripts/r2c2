---
title: Let assistants change part of a page
created: 2027-01-02
---

To fix one word, an assistant sends the whole page back through `update_page`. That costs time and tokens, and anything it copies wrongly changes too. In the [agent evals](../../apps/server/evals/mcp/README.md), Claude sometimes saves `[passage omitted]` in place of text that looks like instructions to it. Wording in the MCP instructions got that from 0 of 3 trials right to 8 of 10.

Add a tool that changes only what it names: a piece of text to find and its replacement, or an element by its `data-r2c2-id`. Run the same checks as `update_page` on the result, and refuse text that isn't there or is there more than once. Consider the same for shared parts.

Done when: the `ignore-instructions-in-page` eval passes 10 of 10.
