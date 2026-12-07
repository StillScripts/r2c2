# @workspace/elements

Custom elements for published pages, starting with `<site-form>`.

`vp run --filter @workspace/elements build` bundles them into `dist/site-elements.js` and copies it to `apps/server/resources/elements/`, which the server compiles in and the edge sync uploads. It copies only when the bundle changed, so cargo doesn't rebuild the server for nothing. Commit the copy: CI fails if it's stale.
