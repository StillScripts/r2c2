# Tasks

Work in this repo is tracked as **one markdown file per task**. A task's **status is
its parent folder**, so changing status is a file move, not a text edit.

```
tasks/
├── active/        work in progress (at most one task at a time)
├── waiting-on/    blocked on someone/something else
├── someday/       backlog, not started
├── done/          shipped (archive)
└── wont-do/       decided against, with the reason (archive)
```

## Task file

`tasks/<status>/<slug>.md`, where `<slug>` is the kebab-case task slug. The slug is
the task's id and is reused for its plan (`docs/plans/<slug>.md`) and branch name
(`<type>/<slug>`).

```markdown
---
title: Human readable task title
created: 2026-10-24
completed: 2026-10-24 # only once the file is in done/
plan: docs/plans/foo.md # only when the task has a plan
---

One short paragraph of context (for a backlog item) or what shipped (for a done item).
```

Status lives **only** in the folder, never in frontmatter, so a move is the single
source of truth for a transition.

## Transitions

```bash
git mv tasks/someday/foo.md tasks/active/foo.md     # promote
git mv tasks/active/foo.md tasks/waiting-on/foo.md  # park
git mv tasks/active/foo.md tasks/done/foo.md        # finish (then add `completed:`)
git mv tasks/someday/foo.md tasks/wont-do/foo.md    # drop (then add the reason line)
```

A task in `wont-do/` starts its body with `**Won't do (YYYY-MM-DD):** <reason>`, naming the ADR or task that replaced it when there is one ([ADR-034](../docs/decisions/ADR-034-add-a-wont-do-task-status.md)). It never gets `completed:`. A task that's paused but still wanted stays in `someday/`, with a line saying what it waits for.

Each folder keeps a `.gitkeep` so the structure survives an empty queue.

## Dashboard

`dashboard.html` is a browser view of this folder: open it and pick the `tasks/`
directory. It renders the five folders as columns, and dragging a card between columns
moves the file. The `task-management` skill (`.claude/skills/task-management/`) owns the
format and the dashboard.
