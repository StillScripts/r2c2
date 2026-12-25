---
title: Smoke test the MCP endpoint on a real server
created: 2026-12-06
completed: 2026-12-25
---

`tests/mcp.rs` calls the tools in process, against a database the test sets up, so it can't catch what PR #72's manual pass caught: a missing migration that gave every tool a 500. Add a script, run with `vpx`, that starts from a fresh SQLite file, migrates, starts the server, makes users A and B with tokens, and runs the owner, editor and non-member steps over real HTTP with the official MCP client SDK, holding both tokens in one process. It exits non-zero on any mismatch. Run it in CI for changes under `apps/server`, or nightly.

Depends on [add-local-test-accounts-for-mcp](add-local-test-accounts-for-mcp.md) for minting tokens from the command line. Related: #72, [add-mcp-access-scenario-test](add-mcp-access-scenario-test.md)
