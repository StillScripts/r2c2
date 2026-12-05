---
title: Make the Loft conversation-first
created: 2026-10-24
---

**Won't do (2026-12-05):** the Loft has no AI of its own ([ADR-032](../../docs/decisions/ADR-032-run-the-loft-through-mcp-not-built-in-ai.md)). People work through their own assistant over MCP; a built-in assistant could come back later as another MCP client, as a new task.

A typed conversation that creates new pages and updates existing ones as drafts. Replies say in plain words what changed ("What I did") and end with a result card holding a preview and a Publish button. Drafts pass the house rules before you see them, missing facts become placeholders like `[PRICE]`, and multi-step requests show a plan first. The AI never publishes: Publish uses the existing publish action. Write the AI's tools as plain backend functions with zod inputs. Each conversation gets its own route so it can be resumed.

- Build it on Laravel Rust: conversations and messages as tables, the AI's tools as Rust functions over the same services the Loft uses (save draft, check, preview, publish stays a button), so the MCP server can reuse them. Start with an ADR choosing how the app calls the model (the Claude API through the HTTP client or an SDK crate) and how replies stream to the page (broadcasting or server-sent events).

Done when you can ask for a new page and for a change to an existing one, preview both, and publish them from the conversation.

Part of [Replace Convex with Laravel Rust](../someday/replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Depends on: build-loft-home-screen, build-loft-html-escape-hatch.

Related: [Loft design spec §7](../../docs/design/loft.md#7-components), [§9](../../docs/design/loft.md#9-behaviour), [SPEC §11](../../SPEC.md#11-later-specs-outlines), [add-loft-ai-editing](add-loft-ai-editing.md), [build-loft-home-screen](build-loft-home-screen.md)
