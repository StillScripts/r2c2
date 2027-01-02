---
title: Show assistants a page's unpublished changes
created: 2027-01-02
completed: 2027-01-02
---

`get_page` and `list_pages` say a page is `live`, and `get_page` returns its draft, but neither says whether the two differ. Assistants take the draft for the live page. In the [agent evals](../../apps/server/evals/mcp/README.md), Claude told the owner that visitors can see a note that was only in an unfinished draft.

Add `unpublished_changes` to a page's summary, as shared parts have, and say in `get_page`'s description that it returns the draft.

Done when: both tools show it, and the `change-header-everywhere` eval passes its check on the unfinished draft.

The eval went from 0 of 3 to 10 of 10. A page without shared parts that was last published before this shows `null` until it's next published, because its version didn't keep the draft it came from.
