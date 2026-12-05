---
title: Run long Loft jobs in the background
created: 2026-10-28
---

**Won't do (2026-12-05):** long work happens in the assistant, and the Loft has no conversation to report back to ([ADR-032](../../docs/decisions/ADR-032-run-the-loft-through-mcp-not-built-in-ai.md)). Background work on the server, such as edge sync, uses the queue in the tasks that need it.

Work that takes more than about 10 seconds, like translating a page or checking every link, becomes a job. That means a table of the Loft's jobs with progress, run on Laravel Rust's queue or workflows, with progress pushed to the page. Jobs show in the header pill and the "In the background" panel, and report back in their conversation when done.

Done when a long request moves to the background, shows live progress, can be stopped, and posts its result when it finishes.

Part of [Replace Convex with Laravel Rust](../someday/replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Depends on: build-conversation-first-loft.

Related: [Loft design spec §7](../../docs/design/loft.md#7-components), [§9](../../docs/design/loft.md#9-behaviour), [build-conversation-first-loft](build-conversation-first-loft.md)
