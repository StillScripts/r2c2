# Edge

The Cloudflare Worker that serves published sites: it looks up the request's hostname in
the `ROUTES` KV namespace, then serves the page from the `SITES` R2 bucket, and passes
`<site-form>` posts on, signed, to the Laravel server at `SERVER_URL`.

## Running it

Sign in to Cloudflare once, then copy `.env.example` to `.env` and fill it in
([SPEC §8](../../SPEC.md#8-environments-and-secrets)):

```bash
vp exec wrangler login
vp run dev                # from the repo root, with the server and the pipeline Worker
vp run --filter edge dev  # the edge alone, on http://localhost:8787
```

The edge runs `wrangler dev --env dev` with remote bindings: `SITES` is the
`r2c2-laravel-dev` bucket and `ROUTES` is `R2C2_ROUTES_LARAVEL_DEV`, which `apps/server` syncs
to ([ADR-037](../../docs/decisions/ADR-037-give-laravel-its-own-dev-edge.md)). Publish and
launch a site over MCP, keep `queue:work` running in `apps/server` (its `dev` script does),
then open `http://<slug>.localhost:8787`, or:

```bash
curl -H "Host: r2c2.localhost" http://localhost:8787/
```

Forms post to `SERVER_URL`, so set it to `http://localhost:8000` and give both sides the same
`R2C2_SIGNING_SECRET`.

Redirects (a domain added with `domains:add` as `redirect`) point at `https://` on the
default port, which nothing listens on locally; check them with `curl -i`.

The Worker caches pages under the site's revision from KV
([ADR-043](../../docs/decisions/ADR-043-key-the-edge-cache-on-the-site-revision.md)), and KV
is eventually consistent, so a domain change or a publish can take about 60 seconds to show.

## Tests

`vp test` runs the Worker in workerd with the top-level bindings in `wrangler.jsonc`,
which are local and empty, so tests never touch Cloudflare.
