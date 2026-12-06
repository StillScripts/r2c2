// The Worker's stylesheets (apps/pipeline): there's no disk, so Tailwind's one stylesheet is
// bundled as text. A theme can only import Tailwind itself.
import tailwind from "tailwindcss/index.css?raw"

async function loadStylesheet(id: string, base: string) {
  if (id !== "tailwindcss" && id !== "tailwindcss/index.css") {
    throw new Error(`Can't import "${id}": a theme can only import Tailwind.`)
  }
  return { path: "tailwindcss/index.css", base, content: tailwind }
}

/** Tailwind's `compile` options for finding stylesheets. */
export const stylesheets = { base: "/", loadStylesheet }
