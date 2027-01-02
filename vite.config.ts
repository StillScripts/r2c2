import { fileURLToPath } from "node:url"

import { defineConfig } from "vite-plus"

export default defineConfig({
  staged: {
    "*": "vp check --fix",
    "*.rs": "rustfmt",
  },
  lint: {
    jsPlugins: [{ name: "vite-plus", specifier: "vite-plus/oxlint-plugin" }],
    rules: { "vite-plus/prefer-vite-plus-imports": "error" },
    options: { typeAware: true, typeCheck: true },
  },
  fmt: {
    endOfLine: "lf",
    semi: false,
    singleQuote: false,
    tabWidth: 2,
    trailingComma: "es5",
    printWidth: 80,
    sortPackageJson: false,
    sortTailwindcss: {
      stylesheet: "packages/ui/src/styles/globals.css",
      functions: ["cn", "cva"],
    },
    ignorePatterns: [
      "pnpm-lock.yaml",
      "**/*.gen.ts",
      "docs/design/loft/**",
      // Written by packages/html/src/parity.test.ts, which compares it byte for byte
      "apps/server/tests/fixtures/html-parity.json",
      // The built elements bundle, which apps/server hashes as it is
      "apps/server/resources/elements/**",
      // Jinja email templates: formatting them as HTML reflows their {% block %} tags and copy
      "apps/server/resources/views/mail/**",
      // Unmodified skills from skills.sh: formatting them would change their skills-lock.json hash
      ".claude/skills/{copywriting,humanizer,no-ai-design-slop}/**",
    ],
  },
  test: {
    // apps/server is tested by cargo test, and its Laravel Vite plugin refuses to run in CI.
    projects: [
      "apps/*",
      "!apps/server",
      "packages/*",
      {
        // The server pins older TypeScript and Node types, which gives it a second copy of
        // vite-plus, whose tests this run wouldn't find.
        resolve: {
          alias: {
            "vite-plus/test": fileURLToPath(
              import.meta.resolve("vite-plus/test")
            ),
          },
        },
        test: { name: "evals", root: "apps/server/evals" },
      },
    ],
  },
})
