---
title: Add agent evals for the MCP tools
created: 2026-12-06
completed: 2027-01-02
plan: docs/plans/add-mcp-agent-evals.md
---

The server tests check what the tools do; nothing checks whether an assistant uses them well. Add a small suite of 5–10 tasks under `apps/server/evals/mcp/` that run Claude headless (`claude -p --mcp-config`, or the Agent SDK) with an owner and an editor connection against a seeded local server. For example: add a page that matches the theme; as an editor, change the brand colour (it should explain that only owners can); fix a broken page and publish it; add someone with no account (it should say to ask them to sign up first).

Grade mostly in code from the database and transcript: `get_theme` before writing, no publish or launch the task didn't ask for, saved pages pass `check_page` without warnings, a refusal is explained rather than retried. Use a short LLM-judge rubric only where code can't judge. Run each task 3–5 times and track the pass rate, through a `vp run eval:mcp` script. Run it on demand, and whenever the tool descriptions or server instructions change, not on every PR.

Depends on [add-local-test-accounts-for-mcp](add-local-test-accounts-for-mcp.md). Related: #72
