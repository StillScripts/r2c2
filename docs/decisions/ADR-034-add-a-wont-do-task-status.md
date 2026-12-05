# ADR-034: Add a won't do task status

## Status

Accepted

## Date

2026-12-05

## Context

Tasks live in `tasks/<status>/<slug>.md`, and the folder is the status: `active`, `waiting-on`, `someday` or `done`. Nothing says a task was dropped. [ADR-032](ADR-032-run-the-loft-through-mcp-not-built-in-ai.md) took the Loft's own AI off the path, and the Convex replacement made several Loft and app-site tasks moot, so the backlog holds tasks nobody means to do. Leaving them in `someday/` makes the roadmap overstate what's planned. Deleting them loses the record of why they were dropped, and the plans and ADRs that link them break.

## Decision

Add a fifth status folder, `tasks/wont-do/`, for tasks that were decided against.

- **Same rule as the rest:** the folder is the status. Moving a task there is a `git mv`, and its frontmatter doesn't change.
- **A reason:** the body starts with one line, `**Won't do (<date>):** <reason>`, naming the ADR or task that replaced it when there is one. The rest of the body stays as it was.
- **Not done:** `completed:` stays for `done/`. A won't do task never gets it.
- **Coming back:** a task moved back to `someday/` or `active/` keeps its history; drop the reason line.
- **Where it shows:** the docs site lists these tasks on their own page, `/roadmap/wont-do/`, so the roadmap shows only planned work. The local dashboard gets a Won't do column.

On hold isn't a status. A task that's paused but still wanted stays in `someday/`, with a line saying what it waits for.

## Alternatives Considered

### Delete dropped tasks

- Pros: nothing new to support.
- Cons: the reason a task was dropped is lost, and links from plans and ADRs break.
- Rejected: the record is the point.

### Leave them in `someday/` with an "On hold" line

- Pros: what the repo did so far, with no tooling change.
- Cons: the roadmap still lists them as planned, and nothing tells paused from dropped.
- Rejected for dropped work. Still the way to mark paused work.

### A `status` or `wontfix` field in the frontmatter

- Pros: no new folder.
- Cons: breaks the rule that status lives only in the folder, and every reader would need to check two places.
- Rejected.

## Consequences

- `tasks/README.md`, the `task-management` and `create-task` skills, the local dashboard and the docs site know the new folder.
- Triage is a move with a reason, which is cheap enough to do often.

## Related

- Plan: [Replace Convex with Laravel Rust](../plans/replace-convex-with-laravel-rust.md)
- Task: `triage-backlog-for-mcp-mvp`
