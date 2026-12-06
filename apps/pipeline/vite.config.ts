import { cloudflare } from "@cloudflare/vite-plugin"
import { cloudflareTest } from "@cloudflare/vitest-plugin"
import { defineConfig } from "vite-plus"

export default defineConfig({
  // Vitest empties CSS imports by default, the ?raw Tailwind stylesheet included
  test: { css: { include: [/tailwindcss/] } },
  plugins: [
    process.env.VITEST
      ? cloudflareTest({
          wrangler: { configPath: "./wrangler.jsonc" },
          miniflare: { bindings: { PIPELINE_SECRET: "test-secret" } },
        })
      : cloudflare(),
  ],
})
