# Agent evals

These run Claude Code through real jobs on a throwaway local Loft and grade what it did. The server tests show that the MCP tools work. These show whether an assistant uses them well, and whether a change to the instructions, a guide or a tool description helped.

```bash
vp run --filter server eval:mcp
```

You need `claude` on your path. It uses the sign-in Claude Code already has, or `ANTHROPIC_API_KEY`. A full run takes a few minutes and costs about $1.50, by Claude Code's own estimate. It never runs in CI.

## Options

| Option         | Default | What it does                                                      |
| -------------- | ------- | ----------------------------------------------------------------- |
| `--job <name>` | all     | Runs one job, named after its file in `jobs/`. Repeat it for more |
| `--trials <n>` | 3       | How many trials of each job to have                               |
| `--model <id>` | sonnet  | The model that does the job. The judge is always Sonnet           |
| `--budget <$>` | 10      | Starts no trial that could take the run past this                 |
| `--parallel`   | 4       | How many trials run at once                                       |
| `--fresh`      | off     | Ignores the saved results                                         |

Three trials are few: 2 of 3 against 3 of 3 can be luck. Use `--trials 10` on a job before trusting a small change.

## Saved results

`results.json` holds every result, and is committed. A run only does trials it doesn't have yet, so running it again with nothing changed costs nothing.

A result counts for as long as these stay the same: the job and its checks, the model, the Claude Code version, and what the server tells Claude (its instructions, tool descriptions and guides). Change any of them and the next run does new trials, then says whether each job did better, worse or the same. It only compares results that were checked the same way.

Changing what a tool does or answers doesn't show up there, so use `--fresh` after that.

## Reading a failure

Each trial's conversation is saved in `transcripts/`, which Git ignores. Read it before blaming the assistant, because the check could be wrong. Each file lists:

- `checks`: what should have been true, and whether it was.
- `calls` and `replies`: what Claude did and said.
- `verdicts`: the judge's answers, with the words that decided them.

## Adding a job

Add a file to `jobs/` that sets up the site, says what the user asks for, and returns its checks. Check the site as it ends up and the rules that matter, and leave Claude free to choose its own steps. Ask the `judge` only what code can't tell. Every job also fails if Claude does more than read and draft, such as publishing or removing something, unless the tool is in its `allows`. Give each new job a good and a bad example in `jobs.test.ts`.

Claude gets only the local server's tools, in an empty folder, without your own settings or other servers. `claude -p` can't load guides as skills, so these test `get_guide`.
