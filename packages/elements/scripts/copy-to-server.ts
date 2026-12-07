import { copyFile } from "node:fs/promises"

// The Laravel server compiles the bundle in (apps/server/src/edge.rs), so it's committed
// there; CI fails if the copy is stale.
await copyFile(
  new URL("../dist/site-elements.js", import.meta.url),
  new URL(
    "../../../apps/server/resources/elements/site-elements.js",
    import.meta.url
  )
)
