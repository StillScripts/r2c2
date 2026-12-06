# ADR-038: Sync each site whole from one job

## Status

Accepted

## Date

2026-12-06

## Context

The edge serves files from R2 and host entries from KV (spec 8.4). In Convex, publish uploads the page's files and its live copy itself, and a separate scheduled action syncs KV. That makes two writers. A file that failed to upload has no retry beyond the publish itself, and there is no way to rebuild a site's edge state from the database.

Spec 8.4 asks for a command that rebuilds a site's edge state from the database alone. It also says sites where `revision != synced_revision` are the retry list.

The Worker reads custom metadata on live copies (`page` and `hash`). The framework's S3 storage disk can't set it.

## Decision

**One queued job writes everything.**

- `SyncEdge { site_id, revision }` writes a site's whole edge state, built from the database: version HTML, CSS, the elements script, live copies, deletes of copies no longer served, then KV host entries.
- Anything that changes what the edge serves calls `Site::touch`. It bumps `revision` and dispatches the job, which a transaction holds until commit.
- The job skips itself when a newer revision exists or the site is already synced. It records `synced_revision` when it finishes.
- Publish, rollback and unpublish write only to the database.
- `edge:sync` runs the same job for one site, every site, or the sites that are behind.

**Requests go through the framework's HTTP client.**

- R2 is reached through its S3 API, with requests signed by `aws-sigv4`. It is already a dependency of the framework's `sqs` feature.
- KV is reached through Cloudflare's REST API, as Convex does.
- Tests fake both with `client::fake()`.

## Alternatives Considered

### Upload at publish, sync only live copies and KV

- Pros: a sync writes less.
- Cons: two writers, and the rebuild needs its own upload path anyway.
- Rejected: small sites make a whole-site sync cheap. Content-addressed files can later be skipped when R2 already has them.

### `aws-sdk-s3`, or the framework's `s3` disk

- Pros: no signing code of ours.
- Cons: the disk can't set object metadata. Both bypass `client::fake()`, so tests would need a real or local S3.
- Rejected.

### Laravel calls a Worker endpoint that writes through its bindings

- Pros: no Cloudflare keys on the server.
- Cons: it changes the Worker, which spec 8.4 keeps fixed until cutover.
- Deferred: worth revisiting with `move-html-pipeline-to-workers`, which adds a Worker that Laravel calls.

## Consequences

- A publish is visible at the edge once the queue runs the job, so production needs a queue worker. That is already planned in `deploy-laravel-to-production`.
- An unconfigured edge, as in tests or a fresh checkout, skips the sync and leaves the site behind. Nothing fails.
- Every sync re-uploads every live page of the site.
- A sync can only write the current elements script. A live version built against an older bundle relies on R2 still holding it.

## Related

- [Plan: Port edge sync to Laravel](../plans/port-edge-sync-to-laravel.md)
- [ADR-011](ADR-011-workers-cache-without-purge.md): Workers cache without purge
- [ADR-012](ADR-012-ship-elements-bundle-as-generated-module.md): ship the elements bundle as a generated module
- [ADR-037](ADR-037-give-laravel-its-own-dev-edge.md): give Laravel its own dev edge
