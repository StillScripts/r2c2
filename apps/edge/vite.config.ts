import { cloudflareTest } from "@cloudflare/vitest-plugin"
import { defineConfig } from "vite-plus"

export default defineConfig({
  plugins: [
    cloudflareTest({
      wrangler: { configPath: "./wrangler.jsonc" },
      miniflare: {
        bindings: {
          SERVER_URL: "https://server.test",
          R2C2_SIGNING_SECRET: "test-signing-secret",
          TURNSTILE_SECRET: "test-turnstile-secret",
        },
      },
    }),
  ],
})
