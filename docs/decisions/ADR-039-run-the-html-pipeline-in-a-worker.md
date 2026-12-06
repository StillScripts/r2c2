# ADR-039: Run the HTML pipeline in a Worker

## Status

Accepted

## Date

2026-12-06

## Context

The Laravel server builds and checks pages in Rust. Four calls need JavaScript:

- the Tailwind compile;
- the invalid-class check;
- the theme check;
- html-validate's structure rules.

[ADR-027](ADR-027-compile-tailwind-through-node.md) ran them by spawning `vpx packages/html/src/pipeline-cli.ts` once per request. That put Node on the production VM, in the server's tests and in its CI, and started a process for every save and publish, at up to a second each. We want Node out of the Rust workflow altogether.

A spike on workerd (2026-12-06) settled three questions:

- **Tailwind:** its compiler runs unchanged once `tailwindcss/index.css` is bundled as text. It has no `@import`s, so it's the only file Tailwind ever loads. The CSS was byte-identical to Node's.
- **html-validate:** it checks its config and rule options with ajv, which compiles schemas with `new Function`. workerd refuses that during a request but allows it while the module loads. The config is fixed, so one validation at load compiles every schema a request will need.
- **Size and speed:** the bundle is 279 KiB gzipped. A call took 15 to 60 ms, including building a new theme.

## Decision

Run `packages/html`'s `respond()` in its own Worker, `apps/pipeline` (`r2c2-pipeline`):

- **The Worker:**
  - takes the same JSON requests at `POST /`, with `Authorization: Bearer <PIPELINE_SECRET>`;
  - warms html-validate up at module load;
  - has no bindings.
- **The server:** calls it through `PipelineWorker` (`src/html/pipeline.rs`), which implements the `Pipeline` trait (formerly `NodePipeline`). It finds the Worker through `HTML_PIPELINE_URL` and `HTML_PIPELINE_SECRET`.
- **Removed:** `NodeProcess`, `pipeline-cli.ts`, `HTML_PIPELINE_CLI` and the server's Node tests, with no fallback.
- **`packages/html`:** it picks how Tailwind's stylesheet loads by runtime, through the `#stylesheets` import. Node reads it from disk, so Convex is unaffected; workerd bundles it.
- **Tests:** real Tailwind and html-validate are checked in `apps/pipeline`'s tests, in workerd:
  - CSS and structure parity with `apps/server/tests/fixtures/html-parity.json`;
  - the r2c2 theme;
  - the MCP instructions' example.

  Those tests replace `Function` with one that throws, as workerd does during a request, so a change that compiles schemas lazily fails in CI. Rust tests replay the Worker's answers.

## Alternatives Considered

### Keep the Node process as a fallback, chosen by config

- Pros: works offline with no Worker running
- Cons: a code path, a setting and Node in CI that production never uses
- Rejected: the Worker runs locally under `vp dev` with no Cloudflare account

### Port html-validate's four rules to Rust, and move only Tailwind

- Rejected for ADR-027's reason, which still holds: the rules rest on html-validate's accessibility logic, and a port would drift. The startup warm-up makes it unnecessary.

### Precompile ajv's schemas at build time

- Cons: html-validate builds its validators internally, so this means patching it
- Rejected: the warm-up does the same with no patch

### Serve the pipeline from the edge Worker

- Cons: it mixes an authenticated internal API into the public request path, and adds the bundle to every page view
- Rejected in favour of a separate Worker

## Consequences

- **No Node on the server:** the production VM, the server's tests and its CI don't need it. The frontend build still uses Vite+, but on the build machine.
- **The Worker must be running for saves and publishes:**
  - In development, `vp run --filter pipeline dev` serves it on port 8788, which is `HTML_PIPELINE_URL`'s default.
  - In production, `deploy.yml` deploys it, and its secret is set once (`docs/deploy.md`).
  - If it's down, the call fails as a missing Node did. A publish is all or nothing, so nothing half-publishes.
- **CPU needs Workers Paid:** deployed, building a new theme took 15 to 30 ms of CPU and a validation 6 to 8 ms (2026-12-06, from `wrangler tail`). Workers Free allows 10 ms. All of those calls succeeded on the account. Each isolate caches 16 themes, so repeat calls with a site's theme skip the build.
- **Speed:** a call takes about 0.2 s round trip from Australia, and 0.4 s cold. That's well inside the time a save or publish can take.
- **The secret:** anyone holding it can only make the Worker compile CSS. It has no data and no bindings.
- **Upgrades:** an html-validate upgrade that compiles schemas lazily would fail requests. The workerd tests catch it.
- **Later:** the same Worker could take over the R2 and KV writes through bindings, which would take the Cloudflare keys off the server ([ADR-038](ADR-038-sync-each-site-whole-from-one-job.md), alternatives).

## Related

- Plan: [Move the HTML pipeline to Workers](../plans/move-html-pipeline-to-workers.md)
- Supersedes: [ADR-027](ADR-027-compile-tailwind-through-node.md)
