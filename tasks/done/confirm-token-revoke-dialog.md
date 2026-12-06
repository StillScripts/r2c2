---
title: Confirm before revoking an access token
created: 2026-12-06
completed: 2026-12-06
---

Clicking the trash icon on a token in "Connect an assistant" revokes it straight away. Open a glass alert dialog first (the shared shadcn `AlertDialog` in `packages/ui`, styled like the cards), and only revoke when the user confirms.
