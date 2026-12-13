# ADR-043: Store site media in R2 through Laravel Rust's storage disk

## Status

Proposed

## Date

2026-12-13

## Context

Pages could already load `<img src="/assets/<hash>.<ext>">`. The edge Worker serves those files from `sites/<siteId>/assets/` with immutable caching, and the house rules only allow image URLs under `/assets/`. But nothing could put an image there, so the MCP instructions told assistants to leave images out.

Every site needs a media library, and it has to work for three kinds of uploader:

- **People in the Loft.** Until now the Loft only showed things and never changed them ([ADR-036](ADR-036-let-assistants-publish-without-approval.md)).
- **Assistants that can run a shell command**, such as Claude Code, Cursor and Copilot CLI.
- **Chat-only assistants**, which can only send text arguments.

An image can't travel through an MCP tool call cheaply: every byte would pass through the model's output.

The server writes to R2 today through `Edge` in `apps/server/src/edge.rs`, which hand-signs SigV4 PUTs of text bodies ([ADR-038](ADR-038-sync-each-site-whole-from-one-job.md)). Laravel Rust 0.3's `laravel::storage` has an `s3` feature that provides:

- an S3-compatible disk with binary `put` and `get_with_limit`;
- presigned upload URLs (`temporary_upload_url`);
- `storage::fake` for tests.

## Decision

- **Where images live:** in R2 at `sites/<siteId>/assets/<hash>.<ext>`, which the edge already serves.
  - The hash is the first 16 hex characters of the SHA-256 of the image's bytes.
  - The extension is `webp`, `avif`, `png`, `jpg` or `gif`, read from the bytes with the `imagesize` crate. Neither the file name nor any header is trusted.
  - SVG is never accepted, because it can carry scripts.
  - The limit is 10 MB per image.
- **Records:** a `media` table holds each image's site, uploader, hash, extension, size in bytes, width, height and display name. It's unique on (site, hash), so the same image added twice is one row.
- **Writing:** through an `edge` disk on Laravel Rust's `s3` feature: `S3Disk` on `R2_BUCKET` at `R2_ENDPOINT`, region `auto`, path-style. When any `R2_*` setting is blank, `edge` is a local disk at `storage/app/edge`, so a fresh checkout can still upload. Tests swap in `storage::fake("edge")`. The rest of `Edge` stays on the hand-rolled signer for now.
- **Three ways in, all ending in `media::add`:**
  1. **The Loft:** `POST /sites/{site}/media` takes a file from owners and editors. The site page shows a Media grid whose thumbnails load from the site's own host.
  2. **A signed link:**
     - `request_upload` presigns a 15-minute PUT to a staging key, `sites/<siteId>/uploads/<random>`, and records it in `media_uploads`. It returns the link with a ready-made `curl` command.
     - `finish_upload` reads only a key it issued, for the same site and user, before it expires. It adds the image and deletes the staging object.
  3. **URL import:** `import_image` fetches an image from a public URL, with these guards:
     - only `https` URLs;
     - every address the host resolves to must be public, so no private, loopback, link-local, CGNAT, benchmark, multicast or IPv6 unique-local addresses;
     - the request is pinned to the checked address with reqwest's `resolve`, so DNS rebinding can't redirect it afterwards;
     - automatic redirects are off; up to three are followed by hand, and each hop is checked the same way;
     - a 20-second timeout and the 10 MB cap.
- **MCP tools:** `list_media`, `request_upload`, `finish_upload` and `import_image`. Listing needs `view`; the others need `edit_pages`.
- **Publish check:** publish and preview refuse a page whose `<img src>` or `srcset` uses an `/assets/` URL the site's `media` table doesn't hold.
- **Deleting images** is left for later (`tasks/someday/delete-site-media.md`).

## Alternatives Considered

### Base64 image data in an MCP tool argument

- Pros: works in every client, with no second request.
- Cons: every byte passes through the model's output, which is slow, costly and impractical above about 100 KB.
- Rejected.

### Extend the hand-rolled SigV4 signer in `edge.rs`

- Pros: no new crates, so builds stay as fast as they are.
- Cons: binary bodies, presigning, GETs with limits, deletes and a test fake would all have to be written and maintained by hand.
- Rejected: the framework's disk does all of these already. Measured cost: a clean `cargo build --tests` went from 153 s to 205 s, and `aws-sdk-s3` brings 27 crates into the lock file. If that becomes a burden, this is the one to revisit.

### Upload straight to the asset key from the signed link

- Pros: one less copy.
- Cons: the server doesn't know the hash before the upload, and the content would never be checked.
- Rejected: a staging key plus `finish_upload` lets the server sniff, hash and name every file itself.

### Serve thumbnails through the Loft

- Pros: thumbnails would work in local development without the edge.
- Cons: a second public path to the same bytes, duplicating the edge.
- Rejected: thumbnails load from the site's own host.

## Consequences

- **The Loft can now write.** It has its first write action (an upload), so ADR-036's read-only Loft holds for pages, not for media.
- **Rust builds are slower.** The AWS SDK adds about 50 s to a clean build.
- **Abandoned uploads linger.** Staging objects from links that are never finished stay in R2 until the deletion follow-up cleans them up, or an R2 lifecycle rule on `uploads/` does.
- **Publishing reads the media table.** A page can't publish or preview with an image the library doesn't hold, so a mistyped hash can't go live as a broken image.
- **Deleting stays out of scope.** It has to account for live pages and for older versions a rollback could bring back.

## Related

- Plan: [docs/plans/add-site-media-library.md](../plans/add-site-media-library.md)
- [ADR-022](ADR-022-upload-app-builds-with-presigned-urls.md): presigned uploads for app builds, the same claim-then-finish shape
- [ADR-036](ADR-036-let-assistants-publish-without-approval.md), [ADR-038](ADR-038-sync-each-site-whole-from-one-job.md)
