---
title: Return only the theme's classes and tokens from update_theme
created: 2026-12-06
completed: 2026-12-13
---

`update_theme` echoes back the whole CSS the assistant just sent, up to 100 KB, which costs it context for nothing. Return only `components` and `tokens` (`get_theme` keeps returning the CSS), and update the tool description and `tests/mcp.rs`.

Related: #72
