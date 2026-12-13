---
title: Give internal MCP errors an id
created: 2026-12-06
completed: 2026-12-13
---

`ToolError::Failed` logs the real error, but the assistant only gets "Something went wrong on our side. Try again.", so a report can't be matched to its log line. Generate an error id, put it in both the log entry and the message ("… Error id: abc123."), and test that the two match.

The id is the request's own (`X-Request-Id`), which Laravel already puts on every log line of the request, so no second id was needed.

Related: #72
