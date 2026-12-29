import { pageBytes } from "@workspace/core"
import { __unstable__loadDesignSystem, compile } from "tailwindcss"
import { stylesheets } from "#stylesheets"

// A site's theme sits on top of Tailwind's defaults, so an empty theme is plain Tailwind.
// A theme that wants only its own tokens starts with `--color-*: initial;` and friends.
async function buildTheme(themeCss: string) {
  const css = `@import "tailwindcss";\n${themeCss}`
  const [designSystem] = await Promise.all([
    __unstable__loadDesignSystem(css, stylesheets),
    compile(css, stylesheets),
  ])
  return {
    components: new Set(
      [...themeCss.matchAll(/@utility\s+([\w-]+)/g)].map((match) => match[1]!)
    ),
    invalidClasses: (classes: string[]) => {
      const results = designSystem.candidatesToCss(classes)
      return classes.filter((_, i) => results[i] === null)
    },
    // A compiler remembers every class it has built, so each page gets its own. Compiling the
    // page's CSS with the theme keeps the theme variables only that CSS uses.
    build: async (classes: string[], pageCss = "") => {
      const compiler = await compile(`${css}\n${pageCss}`, stylesheets)
      return compiler.build(classes)
    },
  }
}

export type Theme = Awaited<ReturnType<typeof buildTheme>>

// Each theme holds a compiled Tailwind design system, and a theme editor sends a new one
// per pause in typing, so only the most recently used are kept
const MAX_CACHED_THEMES = 16
const themes = new Map<string, Promise<Theme>>()

export function loadTheme(themeCss: string): Promise<Theme> {
  let theme = themes.get(themeCss)
  themes.delete(themeCss)
  if (!theme) {
    theme = buildTheme(themeCss)
    // A failed build isn't cached, so the next call tries again
    theme.catch(() => themes.delete(themeCss))
  }
  themes.set(themeCss, theme)
  if (themes.size > MAX_CACHED_THEMES) {
    themes.delete(themes.keys().next().value!)
  }
  return theme
}

/** The largest theme a site can save, in bytes. */
export const MAX_THEME_BYTES = 100 * 1024

/** Why a theme can't be saved, or undefined if it's within the size limit and compiles. */
export async function themeProblem(themeCss: string) {
  if (pageBytes(themeCss) > MAX_THEME_BYTES) {
    return `The theme is over ${MAX_THEME_BYTES / 1024} KB.`
  }
  try {
    await loadTheme(themeCss)
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error)
    return `The theme doesn't compile: ${message}`
  }
}
