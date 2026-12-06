---
title: Move the HTML pipeline to Workers
depth: detailed
created: 2026-12-06
decisions:
  - docs/decisions/ADR-039-run-the-html-pipeline-in-a-worker.md
---

# Move the HTML pipeline to Workers

Run the four Node-only parts of the HTML pipeline (the Tailwind compile, the invalid-class check, the theme check and html-validate) in a Cloudflare Worker, `apps/pipeline`. The Laravel server calls that Worker over HTTP instead of spawning `vpx` for each request, so the server, its tests and its CI no longer need Node. This replaces [ADR-027](../decisions/ADR-027-compile-tailwind-through-node.md).

## Context

ADR-027 keeps Tailwind and html-validate in `packages/html`. The server reaches them through the `NodePipeline` trait (`apps/server/src/html/node.rs`). Its one implementation, `NodeProcess`, runs `vpx packages/html/src/pipeline-cli.ts` with a JSON request on stdin. Callers:

- `check_page`, `check_draft` and `check_theme` (`src/html/check.rs`, `src/html/theme.rs`);
- `build_release` (`src/html/release.rs`) and `publishing::publish`;
- `Page::create_draft` and `Page::save_draft`;
- the MCP tools (five `NodeProcess::configured()` calls in `src/mcp.rs`).

Tests use `Replay` (`tests/common/html.rs`), except `tests/html_node.rs`, which runs the real script. Because of that file, server CI installs vp and the node_modules.

The user wants Node fully out of the Rust workflow. Convex (`packages/backend`) still imports the same `loadTheme`, `themeProblem` and `validateStructure` from `@workspace/html` until it's removed, so the Node path in `packages/html` has to keep working.

### Spike (2026-12-06)

I ran a throwaway Worker on local workerd under `wrangler dev`. It used `compile` and `__unstable__loadDesignSystem` from `tailwindcss`, with `tailwindcss/index.css` bundled as text, plus html-validate's browser build.

- **Tailwind runs unchanged.** `index.css` has no `@import`s, so `loadStylesheet` only ever has to return that one file. The CSS was byte-identical to the Node path for the fixture theme and for plain Tailwind (5,157 and 4,843 bytes).
- **html-validate fails on its first request.** It validates config and rule options with ajv, which compiles schemas with `new Function`. workerd forbids that during a request ("Code generation from strings disallowed") but allows it while the module is starting up. One `validateString` at module load, with the same fixed config, compiles every schema it needs; after that, requests pass. A page's own `<!-- [html-validate-…] -->` directives don't trigger a new compile.
- **Speed:** a request with a new theme each time took 15 to 60 ms end to end. The first took 60 ms, and warm ones 15 to 20 ms. Today's Node process takes up to a second.
- **Size:** 1.4 MiB, or 291 KiB gzipped, well inside the Worker limits.

## Approach

**`packages/html` loads stylesheets by runtime.** Move `loadStylesheet` out of `theme.ts` into a module chosen by a package `imports` condition (`#stylesheets`):

- Node, including Convex and `vp test`, keeps today's resolver that reads files from disk.
- The `workerd` condition returns `tailwindcss/index.css` bundled as text.

`theme.ts` loses its `node:` imports, and no call site changes. `validator.ts` already resolves html-validate's browser build under workerd's conditions.

**`apps/pipeline` is a new Worker** (`r2c2-pipeline`). It replaces the spike's files there (`src/spike.ts`, a `wrangler.jsonc` named `r2c2-pipeline-spike`), and nothing of the spike stays.

- It is built and run with `@cloudflare/vite-plugin` (`vp build`, `vp dev`). Vite's `?raw` import then bundles `tailwindcss/index.css` as text, in the build and in the `@cloudflare/vitest-plugin` tests alike. The spike's wrangler `Text` rule doesn't apply in Vite, so it isn't used.
- At module load it runs one `validateStructure` to compile html-validate's schemas.
- It serves `POST /`: a `PipelineRequest` as JSON in, `respond()`'s answer as JSON out.
- It needs `Authorization: Bearer <PIPELINE_SECRET>`, compared in constant time; without it, the answer is a 401. A 400 goes to a body that isn't JSON, or whose `request` tag isn't one of the four, or whose `theme`, `html` or `classes` aren't strings or an array of strings. The check is a hand-written guard, with no schema library, and a thrown error gets a 500 with the message.
- `themeProblem` already turns compile errors into an answer.
- It has no bindings, so `wrangler dev` needs no Cloudflare account.

**In the server, rename the trait and swap the implementation:**

- `NodePipeline` becomes `Pipeline`.
- `PipelineWorker` (in `src/html/pipeline.rs`) POSTs the same tagged JSON `NodeProcess` sends today, through `laravel::http::client`, with the bearer token and a 30-second timeout. It maps a response that isn't 2xx to an error carrying the body.
- `PipelineWorker::configured()` reads a reworked `HtmlPipeline` config section:
  - `HTML_PIPELINE_URL`, defaulting to `http://localhost:8788`, the Worker's dev port;
  - `HTML_PIPELINE_SECRET`.
- The five MCP call sites and the test helpers switch to it.

**Delete the Node path from the server:**

- `NodeProcess`;
- `pipeline-cli.ts`;
- `HTML_PIPELINE_CLI`;
- `tests/html_node.rs`;
- the vp setup steps in `.github/workflows/server.yml`.

`pipeline.ts`'s `respond()` stays, because the Worker uses it.

**Where the real-Tailwind checks go.** `tests/html_node.rs` covers four things, and each moves:

- **Byte parity for the r2c2 pages:** the Rust parity tests already replay each release's CSS from `tests/fixtures/html-parity.json`. The Worker's tests check that the Worker builds that same CSS from each fixture's theme and classes.
- **Theme checks:** the Worker's tests send the r2c2 theme and a broken one through `themeProblem`.
- **The r2c2 home page and the MCP instruction example as drafts:** the Worker's tests run `invalidClasses` and `validateStructure` on them. The Rust `Replay` tests already cover the Rust half.
- **A failed request is an error:** this becomes an `http::client::fake()` test of `PipelineWorker`, covering a 500 and a 401.

The Worker's tests run in workerd (`@cloudflare/vitest-plugin`, as in `apps/edge`) and call it with `SELF.fetch`, so each runs inside a real request. That is what catches the html-validate code-generation failure.

**Development and deployment:**

- `vp run dev` in `apps/pipeline` serves it on 8788. The port is set in the Vite config's `server.port`, with the secret in `.dev.vars`. The server's `.env.example` points there, with a dev secret.
- `vp run deploy` deploys it, and `wrangler secret put PIPELINE_SECRET` sets the production secret. `deploy.yml` gets a "Deploy the pipeline" step before the edge, skipped like the others when the Cloudflare secrets aren't set. `docs/deploy.md` documents the secret.
- Deploying `r2c2-pipeline` to the account is one step of this task; it creates a public `workers.dev` URL that refuses calls without the secret.

## Alternatives considered

- **Keep `NodeProcess` as a fallback chosen by config:** the server would keep a code path, a config switch and the Node install in CI that nothing in production uses. Rejected; the user wants Node out, and the Worker runs locally under `wrangler dev`.
- **Port html-validate's four rules to Rust, and only move Tailwind:** ADR-027 already rejected this, because the rules rest on html-validate's accessibility logic and a port would drift. The workerd startup trick makes it unnecessary.
- **Precompile ajv's schemas at build time:** html-validate builds its validators internally, so this would mean patching the package. Warming up at startup does the same with no patch.
- **Call the pipeline from the edge Worker (`apps/edge`):** that would mix a public request path with an authenticated internal API, and the 291 KiB bundle would sit on every page view. Rejected in favour of a separate Worker.
- **The Tailwind standalone CLI or Lightning CSS:** still rejected, for ADR-027's reasons.

## Scope

- In:
  - the `apps/pipeline` Worker and its tests;
  - the `#stylesheets` split in `packages/html`;
  - the `Pipeline` trait and `PipelineWorker`, with the Node path deleted from the server, its tests and CI;
  - config, docs and the ADR;
  - deploying the Worker and measuring it on Cloudflare.
- Out:
  - having this Worker write R2 and KV through bindings, which would take the Cloudflare keys off the server (a follow-up noted in ADR-038);
  - Convex's own use of `packages/html`, which goes away with `remove-convex-backend`;
  - starting the Worker automatically with the server (`wire-server-into-vite-plus`).

## Action items

- [x] Move `loadStylesheet` into `#stylesheets`, with Node and workerd variants, and keep `vp test` in `packages/html` and `packages/backend` passing.
- [x] Add `apps/pipeline`:
  - [x] the Worker with its startup warm-up, auth, and 400 and 500 answers;
  - [x] `wrangler.jsonc` and the dev and deploy scripts;
  - [x] a README.
- [x] Add the Worker's tests:
  - [x] each request type;
  - [x] 401 and 400;
  - [x] CSS parity with `html-parity.json`;
  - [x] the r2c2 theme and a broken theme;
  - [x] the r2c2 home page and the MCP example passing the checks.
- [x] In the server:
  - [x] rename `NodePipeline` to `Pipeline`;
  - [x] add `PipelineWorker` with its config;
  - [x] switch `mcp.rs` and the tests over;
  - [x] add `http::client::fake()` tests for success, 401 and 500.
- [x] Delete the Node path:
  - [x] `NodeProcess`, `pipeline-cli.ts` and `HTML_PIPELINE_CLI`;
  - [x] `tests/html_node.rs`;
  - [x] the vp steps in `server.yml`.
  - `ci.yml`'s root `vp test` already runs every workspace, so it picks up `apps/pipeline` with no change.
- [x] Update `.env.example` (`HTML_PIPELINE_URL`, `HTML_PIPELINE_SECRET`). In `src/testing.rs`, set `HTML_PIPELINE_URL=http://pipeline.test` and a test secret, so a test that forgets to fake the client fails without touching the network. Then run `cargo test`, `vp check` and `vp test`.
- [x] Add the deploy step to `deploy.yml` and the secret to `docs/deploy.md`.
- [x] Record the ADR (ADR-039) that replaces ADR-027, and mark ADR-027 as replaced.
- [x] Deploy `r2c2-pipeline`, set its secret, and time a compile and a check against it from the server. Record the CPU time from `wrangler tail`.
- [x] Update the epic plan and the edge sync plan's follow-up section.

## Testing

- **Worker** (`vp test` in `apps/pipeline`, in workerd): every request type, through a real request; auth; and parity with the fixture CSS, plus the r2c2 and MCP example pages.
- **Server** (`cargo test`): the existing `Replay` and parity tests, plus `PipelineWorker` against `http::client::fake()`. It needs no Node.
- **`packages/html` and `packages/backend`** (`vp test`): unchanged behaviour on Node, which checks the `#stylesheets` split.
- **By hand:** run the server against `wrangler dev`, and then against the deployed Worker. Save and publish a page over MCP.

## Risks

- **CPU limit.** The Workers Free plan allows 10 ms of CPU per request, and building a new theme can take about that. Mitigation: themes are cached per isolate, and the deploy step measures CPU. If the account is on Free and calls go over, the Worker needs Workers Paid, or a higher `limits.cpu_ms`; flag it to the user before relying on it.
- **html-validate adds a lazily compiled schema in a later version.** A request would then fail with an EvalError. Mitigation: the Worker's tests make every request through `SELF.fetch`, so an upgrade that breaks this fails in CI.
- **A cold isolate pays the warm-up and the Tailwind load.** That was 60 ms locally, which is fine for a save or a publish.
- **The server can't check pages when the Worker is down.** Calls fail with an error, as they would if Node were missing today. Publishing is already all or nothing, so nothing half-publishes.
- **The secret leaks.** Anyone holding it could make the Worker compile CSS, and nothing more: it has no bindings and no data.

## Decisions

- [ADR-039](../decisions/ADR-039-run-the-html-pipeline-in-a-worker.md): Run the HTML pipeline in a Worker. It replaces ADR-027.

## Changes from the plan

- **`vp dev` can't serve the Worker.** The Cloudflare Vite plugin's dev server loads modules inside a request, so the startup warm-up hits the code-generation ban. `vp run dev` builds and then runs `wrangler dev` on the bundle, on port 8788.
- **Vitest empties CSS imports, `?raw` included,** so `vite.config.ts` sets `test.css.include` for Tailwind.
- **The test runner allows code generation, unlike a deployed Worker.** With the warm-up removed, the tests still passed. They now replace `Function` with one that throws, after one request has loaded the module. Without the warm-up, the two validation tests fail.
- **The real-Worker checks from `tests/html_node.rs` stay in Rust** as `tests/pipeline_live.rs`, ignored by default. Run it with `cargo test --test pipeline_live -- --ignored`, against `vp run --filter pipeline dev`, or against a deployed Worker through `LIVE_PIPELINE_URL` and `LIVE_PIPELINE_SECRET`. It passed against both.
- **The r2c2 page and MCP example tests** run in Rust against `Replay` (`tests/pipeline_worker.rs`), and in `apps/pipeline` against Tailwind and html-validate.

## Results (2026-12-06)

- **Deployed:** `https://r2c2-pipeline.stillscripts.workers.dev`, with startup at 229 ms. A call without the secret gets a 401.
- **Round trip from Australia:** about 0.2 s, and 0.4 s cold.
- **CPU, from `wrangler tail`:** 15 to 30 ms to build a new theme, and 6 to 8 ms per validation. That's over Workers Free's 10 ms, and every call succeeded, so the account is on Workers Paid.
- **The secret** was set from a random value that wasn't kept. When the server is deployed, set a new one on both sides (`docs/deploy.md`, step 7).
