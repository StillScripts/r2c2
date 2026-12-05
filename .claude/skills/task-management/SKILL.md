---
name: task-management
description: File-per-task tracking in a tasks/ folder where status is the parent folder. Reference this when the user asks about their tasks, wants to add/complete tasks, or needs help tracking commitments.
---

# Task Management

Tasks are tracked as **one markdown file per task** under a `tasks/` folder at the repo
root. A task's **status is its parent folder**, so changing status is a file move, not a
text edit.

> **Source:** adapted from [`anthropics/knowledge-work-plugins` › `productivity/skills/task-management`](https://github.com/anthropics/knowledge-work-plugins/tree/main/productivity/skills/task-management), copied 2026-10-24 (Apache-2.0, see `LICENSE.txt`). **Changes:** one file per task in status folders instead of a single `TASKS.md`; `plan:` links; dashboard reworked for the folder layout, and its slugs follow the shared slug rule. Arrived by way of [`StillScripts/now`](https://github.com/StillScripts/now).

## Layout

```
tasks/
├── active/        work in progress (at most one task at a time)
├── waiting-on/    blocked on someone/something else
├── someday/       backlog, not started
├── done/          shipped (archive)
└── wont-do/       decided against, with the reason (archive)
```

- Always use the `tasks/` folder at the repo root.
- If it doesn't exist, create the five subfolders (each with a `.gitkeep` so the
  structure survives an empty queue) and a `tasks/README.md` describing the model.
- See `tasks/README.md` for the on-disk contract.

## Task file

`tasks/<status>/<slug>.md`, where `<slug>` is the task's canonical id: kebab-case, ASCII,
3–6 words, no leading articles (e.g. `add-dark-mode-toggle`). The same slug names its plan
(`docs/plans/<slug>.md`) and branch (`<type>/<slug>`), so it must read cleanly as a branch
name. If the slug is taken, pick a more specific one rather than overwriting.

```markdown
---
title: Human readable task title
created: YYYY-MM-DD
completed: YYYY-MM-DD # present ONLY when the file is in done/
plan: docs/plans/<slug>.md # present ONLY when the task has a plan
---

One short paragraph of context (for a backlog item) or what shipped (for a done item).
Sub-points as a bullet list if useful.
```

Status is **never** stored in frontmatter; the folder is the single source of truth.
`completed:` is stamped only when a task lands in `done/`.

## Plans

A task that needs more than its own body to explain the work gets a plan at
`docs/plans/<slug>.md`, written by the `create-plan` skill with the **same slug** as the
task. The task links to it with `plan: docs/plans/<slug>.md`; the plan's path never
changes, so the link survives every status move. Small tasks ("change the button
colour") need no plan: the body is enough. Decisions a plan settles are recorded as ADRs
in `docs/decisions/` and linked from the plan, not from the task.

## Transitions

Move the file between folders (prefer `git mv` so history follows; use plain `mv` for a
file that isn't tracked yet):

```bash
git mv tasks/someday/foo.md tasks/active/foo.md      # promote to active
git mv tasks/active/foo.md tasks/waiting-on/foo.md   # park
git mv tasks/active/foo.md tasks/done/foo.md         # finish, then add `completed: YYYY-MM-DD`
git mv tasks/someday/foo.md tasks/wont-do/foo.md     # drop, then add the reason line
```

**Won't do.** A task that was decided against moves to `wont-do/`, and its body starts
with `**Won't do (YYYY-MM-DD):** <reason>`, naming the ADR or task that replaced it when
there is one. Leave the rest of the body as it was, and never add `completed:`. A task
that's only paused stays in `someday/` with a line saying what it waits for. Moving a
task back out of `wont-do/` drops the reason line. See ADR-034.

**One Active task at a time.** Before promoting a task into `active/`, check that
`active/` holds no other task file (ignoring `.gitkeep`). If it does, ask the user
whether to park or finish the current one first.

## Dashboard

A visual dashboard is available. **On first interaction with tasks:**

1. Check if `dashboard.html` exists at the repo root.
2. If not, copy it from this skill's directory: `.claude/skills/task-management/dashboard.html`.
3. Tell the user: "I've added the dashboard. Open `dashboard.html` in your browser and
   pick the `tasks/` folder to use the drag-and-drop task board."

The task board:

- Reads the `tasks/` folder (one card per file; columns are the five subfolders).
- Dragging a card to another column moves the file between subfolders.
- Adding a task creates a file; clicking a card edits its body.

## How to Interact

**"what's on my plate" / "my tasks":**

- List the files in `tasks/active/` and `tasks/waiting-on/`; read their titles.
- Highlight anything overdue or urgent.

**"add a task" / "remind me to":**

- Use the `create-task` skill. It picks the status, applies the one-active check, and
  links any plan or decision.

**"done with X" / "finished X":**

- Move the file to `tasks/done/` and add `completed: YYYY-MM-DD` to its frontmatter.

**"drop X" / "we won't do X":**

- Move the file to `tasks/wont-do/` and start its body with the reason line above.

**"what am I waiting on":**

- List `tasks/waiting-on/`; note how long each has been waiting (from `created:`).

## Conventions

- One file per task; the **folder** is the status. Never duplicate status into frontmatter.
- `title` is the human-readable line; the **filename slug** is the canonical id, shared
  by the task, its plan, and its branch.
- Use "for [person]" in the body for commitments; "due [date]" for deadlines.
- Keep `done/` and `wont-do/` as the archive. They are the historical log, so there's no need to prune them.

## Extracting Tasks

When summarizing meetings or conversations, offer to add extracted tasks (commitments,
action items, follow-ups) with `create-task`. Ask before adding; don't auto-add.
