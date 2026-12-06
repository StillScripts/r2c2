# R2C2

**Rust + React, Cloudflare + Claude.** An open-source architecture for running many websites from one Cloudflare Worker. Your AI writes the pages, the Loft freezes them to plain HTML, and Cloudflare serves them from the edge, so a visit almost never runs any code.

| Letter | Part           | What it does                                                                                                                               |
| ------ | -------------- | ------------------------------------------------------------------------------------------------------------------------------------------ |
| **R**  | **Rust**       | The Loft's server (`apps/server`, Laravel for Rust): sites, drafts, versions, publishing, enquiries and the MCP server                     |
| **R**  | **React**      | The Loft's front end, rendered through Inertia                                                                                             |
| **C**  | **Cloudflare** | The edge: domains, R2 storage, KV routing, the cache and the Worker that serves every site                                                 |
| **C**  | **Claude**     | The way in: connect Claude (or Copilot, ChatGPT, Cursor or any MCP client) to the Loft's MCP server and run your sites from a conversation |

The Loft runs at [lofty.page](https://lofty.page). See `SPEC.md` for what we're building, `docs/deploy.md` for production and `tasks/` for the work.

> Convex is still in the repo (`packages/backend` and the TanStack Loft in `apps/loft`) until the edge cuts over to the Rust server. Then it's removed: see `tasks/someday/remove-convex-backend.md`.

## The repo

| Path                | What it is                                                                  |
| ------------------- | --------------------------------------------------------------------------- |
| `apps/server`       | The Loft: Rust server, React front end, MCP at `/api/mcp`                   |
| `apps/edge`         | The Worker that serves every site from R2 and takes their form posts        |
| `apps/pipeline`     | The Worker the server calls to compile Tailwind and validate page structure |
| `apps/docs`         | The docs site                                                               |
| `packages/html`     | The page checks and Tailwind compile the pipeline Worker runs               |
| `packages/core`     | Contracts shared by the edge, the pipeline and the server                   |
| `packages/elements` | The custom elements sites use, such as `<site-form>`                        |
| `packages/ui`       | Shared React components                                                     |
| `sites/r2c2`        | The R2C2 marketing site, the first site on R2C2                             |

## Getting started

Needs Node 24, [Vite+](https://viteplus.dev/guide/) (`vp`), which manages pnpm for you, and a Rust toolchain for `apps/server`.

```bash
vp install                        # install every workspace package
vp run --filter server dev        # the Loft: server, queue worker and Vite
vp run --filter pipeline dev      # the pipeline Worker (:8788), which saving a page needs
vp run --filter edge dev          # the edge Worker (:8787)
vp run --filter docs dev          # the docs site
vp check                          # format, lint and type check the whole repo
vp test                           # run every package's tests
vp run --filter server rust:check # cargo fmt and clippy
vp run --filter server rust:test  # the server's tests
```

To load the marketing site locally, seed the database (it makes `test@example.com` and the `r2c2` site), then import `sites/r2c2` with the pipeline Worker running:

```bash
cd apps/server
cargo run -- db:seed
cargo run -- site:import r2c2 ../../sites/r2c2 --publish
```

Versions are pinned once, in the `catalog` in `pnpm-workspace.yaml`; packages depend on `catalog:`. Internal packages ship as source and are used with `workspace:*`.

## License

[MIT](LICENSE)
