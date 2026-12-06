import { defineConfig } from "vite-plus"

export default defineConfig({
  staged: {
    "*": "vp check --fix",
    // rustfmt reads apps/server/rustfmt.toml; the edition matches its Cargo.toml
    "*.rs": "rustfmt --edition 2024",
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
      "**/convex/_generated/**",
      ".claude/skills/convex*/**",
      "packages/backend/{AGENTS,CLAUDE}.md",
      "docs/design/loft/**",
      "apps/loft/public/views/**",
      // Written by packages/html/src/parity.test.ts, which compares it byte for byte
      "apps/server/tests/fixtures/html-parity.json",
      // The built elements bundle, which apps/server hashes as it is
      "apps/server/resources/elements/**",
    ],
  },
  test: {
    // apps/server is tested by cargo test, and its Laravel Vite plugin refuses to run in CI.
    projects: ["apps/*", "!apps/server", "packages/*"],
  },
})
