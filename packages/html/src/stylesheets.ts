// Finds the stylesheets Tailwind's compiler imports, on disk (Node, including Convex). Under
// workerd, the package's `#stylesheets` import resolves to `stylesheets.worker.ts` instead.
import { readFile } from "node:fs/promises"
import { createRequire } from "node:module"
import path from "node:path"
import { fileURLToPath } from "node:url"

const require = createRequire(import.meta.url)

const isTailwind = (id: string) =>
  id === "tailwindcss" || id.startsWith("tailwindcss/")

async function loadStylesheet(id: string, base: string) {
  const file = isTailwind(id)
    ? // Convex installs external packages outside the module tree, where only
      // the ESM resolver can find them
      fileURLToPath(
        import.meta.resolve(id === "tailwindcss" ? "tailwindcss/index.css" : id)
      )
    : require.resolve(id, { paths: [base] })
  return {
    path: file,
    base: path.dirname(file),
    content: await readFile(file, "utf8"),
  }
}

/** Tailwind's `compile` options for finding stylesheets. */
export const stylesheets = { base: process.cwd(), loadStylesheet }
