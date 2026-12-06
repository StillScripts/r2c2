---
title: Add an MCP access scenario test
created: 2026-12-06
completed: 2026-12-06
---

PR #72's manual MCP pass needed two Claude Code sessions, one per account, to check owners, editors and non-members. Turn that script (steps 1–8) into one test in `apps/server/tests/mcp.rs` that holds a token for A and for B and runs the steps in order, checking each reply. Snapshot every refusal with `insta`, so a change to the wording an assistant sees shows up as a diff in review.

Related: #72, [add-local-test-accounts-for-mcp](../someday/add-local-test-accounts-for-mcp.md)
