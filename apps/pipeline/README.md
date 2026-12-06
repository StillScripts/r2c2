# Pipeline

The Cloudflare Worker that runs the parts of the HTML pipeline the Laravel server
(`apps/server`) can't do in Rust: the Tailwind compile, the invalid-class check, the theme
check and html-validate's structure rules
([ADR-039](../../docs/decisions/ADR-039-run-the-html-pipeline-in-a-worker.md)). It answers with
`packages/html`'s `respond()`.

## Running it

```bash
cp .dev.vars.example .dev.vars    # once: the dev secret
vp run --filter pipeline dev      # on http://localhost:8788
```

`dev` builds the Worker and runs the bundle with `wrangler dev`, because the Vite dev server loads modules inside a request, where the html-validate warm-up below can't run. Rerun it after a change. It has no bindings, so it needs no Cloudflare account locally. The server's
`HTML_PIPELINE_URL` defaults to this address, and `HTML_PIPELINE_SECRET` in its
`.env.example` matches `.dev.vars.example`.

## The API

`POST /` with `Authorization: Bearer <PIPELINE_SECRET>` and one request as JSON:

| `request`           | Fields             | Answer                                      |
| ------------------- | ------------------ | ------------------------------------------- |
| `compileCss`        | `theme`, `classes` | the page's CSS, as a string                 |
| `invalidClasses`    | `theme`, `classes` | the classes that compile to nothing         |
| `themeProblem`      | `theme`            | why the theme can't be used, or `null`      |
| `validateStructure` | `html`             | html-validate's issues: line, rule, message |

A missing or wrong secret gets a 401, a body that isn't one of these a 400, and an error a
500 with its message.

## html-validate in a Worker

html-validate compiles its option schemas with `new Function`, which workerd refuses during
a request. The Worker runs one validation when its module loads, where code generation is
allowed, and that compiles every schema it needs. The tests forbid code generation once the
module has loaded, so a version of html-validate that compiles later fails them.

## Deploying

`deploy.yml` runs `vp run --filter pipeline deploy` on master. Set the secret once with
`wrangler secret put PIPELINE_SECRET` ([docs/deploy.md](../../docs/deploy.md)).
