---
title: Make second-user MCP testing easy locally
created: 2026-12-06
completed: 2026-12-25
---

Testing the editor and non-member paths over MCP means signing up a second account in a private window and making a token there (PR #72 review). Add a local-only way to do it in one step, such as a `token:create <email>` console command that prints a token for an existing account, or a seeder that makes an editor and a stranger with tokens. Then document a repeatable manual MCP checklist (owner, editor, non-member) in `apps/server`.

Related: #72

For the checklist, run the last-owner check as the sole owner acting on themself. When an editor tries it, the owner-only refusal comes first, so the last-owner rule is never reached (#72's manual pass).
