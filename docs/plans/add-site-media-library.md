---
title: Add a media library to each site
depth: detailed
created: 2026-12-13
decisions:
  - docs/decisions/ADR-043-store-site-media-in-r2-through-the-storage-disk.md
---

# Add a media library to each site

Give every site a library of images, stored in R2 under the site's assets and recorded in a new `media` table, so pages can use `<img src="/assets/<hash>.<ext>">`. People upload and browse in the Loft. Assistants list the library over MCP, upload through a signed R2 link, or import a public image URL. Laravel Rust's S3 storage disk talks to R2.

## Context

- The edge already serves `/assets/<hash>.<ext>` from `sites/<siteId>/assets/`, with immutable caching, for webp, avif, png, jpg, gif and ico, and refuses SVG (`ASSET_CONTENT_TYPES` and `parseAssetName` in `packages/core/src/urls.ts`). It also lets `/assets/` through on coming-soon sites, for previews.
- The page rules already allow `<img>` and `<source>`, but only with `src` and `srcset` under `/assets/` (`apps/server/src/html/allowlist.rs`). The page CSP allows `img-src 'self' data:`. So the serving side works; the only missing piece is getting files into R2.
- The server writes to R2 today through `Edge` (`apps/server/src/edge.rs`): hand-signed SigV4 PUTs of text bodies, configured from `R2_*`. Laravel Rust 0.3 ships `laravel::storage`, whose `s3` Cargo feature gives an S3-compatible disk with `put`, `get`, `delete`, `temporary_upload_url` (presigned PUT) and `storage::fake` for tests (`docs/filesystem.md` in the crate).
- Uploads arrive as `UploadedFile` (`docs/requests.md`). The `image` rule sniffs the file's bytes (JPEG, PNG, GIF, BMP, WebP, never SVG), and `LimitUploads` caps the body.
- The Loft has only shown things so far, never changed them ([ADR-036](../decisions/ADR-036-let-assistants-publish-without-approval.md)). The owner chose to add uploads to it: it's the easiest path for people whose assistant can't send files.
- An assistant can't cheaply put a photo's bytes in a tool call, because every byte would pass through the model. So MCP uploads go around the model: the assistant sends the file to a signed R2 link with a shell command, or the server fetches a public URL.

## Approach

**Storage.** Turn on `laravel-rust`'s `s3` feature and register an `edge` disk in `src/config/filesystems.rs`: an `S3Disk` on `R2_BUCKET` at `R2_ENDPOINT`, with the `R2_ACCESS_KEY_ID` and `R2_SECRET_ACCESS_KEY` credentials, region `auto`, and `.path_style()` (`Edge` already builds `endpoint/bucket` URLs). When any of those is blank, `edge` is a local disk at `storage/app/edge` instead, so a fresh checkout can still upload and `storage::fake("edge")` can replace it in tests. Keys reuse `asset_key` from `edge.rs`, which matches `assetKey` in `packages/core`. Media writes use this disk; moving the rest of `Edge` onto it is out of scope.

**Data.** A new `media` table:

- `id`, `site_id` (cascade), `user_id` (nullable, who added it), and `hash` (16 hex of the SHA-256 of the bytes);
- `extension` (`webp`, `avif`, `png`, `jpg` or `gif`), `bytes`, and `width` and `height`;
- `name` (a display name from the file name or URL, never used as a path) and timestamps;
- unique on (`site_id`, `hash`), so the same image added twice is one row.

The `Media` model gets `url()`, which returns `/assets/<hash>.<ext>`, and `key()`, which returns `sites/<siteId>/assets/<hash>.<ext>`.

**Adding an image (one function, `media::add(site, user, bytes, name)`).** It works the same way for every route in:

1. Refuse anything over 10 MB.
2. Sniff the type and dimensions from the bytes with the `imagesize` crate. Only webp, avif, png, jpeg (stored as `jpg`) and gif pass; SVG never does.
3. Hash the bytes, write them to the edge disk at the asset key, then `first_or_create` the row.
4. Return the row, which is the existing one if the image was already there.

**Loft.**

- **Upload:** `POST /sites/{site}/media`, for members who can edit pages. It takes one `UploadedFile` with `required, max_kilobytes(10240)`, then calls `media::add`, which does the sniffing, and redirects back. The framework's `image` rule isn't used: it refuses AVIF and accepts BMP. `LimitUploads` already defaults to 16 MB, so no extra middleware is needed.
- **Browse:** the site page (`resources/js/pages/Site.tsx`) gains a glass **Media** section with an upload button and a grid of thumbnails. Each thumbnail shows its name, its size in pixels and a copy button for its `/assets/` URL.
- **Thumbnails:** they load from the site's own host (`https://<served host>/assets/…`), so the Loft serves no image bytes itself. `Site.tsx` gets the host as a new `host` prop from `Site::served_hostname()`. In local development, without the edge running, thumbnails don't load, though the names and URLs still show.

**MCP.**

- **`list_media`** (`site`): every image with its `url`, `width`, `height`, `bytes` and `name`, newest first.
- **`request_upload`** (`site`, `name`): presigns a PUT to a staging key, `sites/<siteId>/uploads/<random>`, for 15 minutes with the edge disk's `temporary_upload_url`. It returns the URL, the method, the exact headers to send, a ready-made `curl` command that sends them, and an `upload` id.
- **`finish_upload`** (`site`, `upload`): reads the staging object, runs it through `media::add` and deletes the staging object. Uploads are tracked in a small `media_uploads` table (site, user, key, name, expires_at), so finish only trusts keys it issued, to the same site and user, before they expire.
- **`import_image`** (`site`, `url`, optional `name`): the server fetches an `https` URL and runs it through `media::add`.
  - The fetch has a timeout and a 10 MB cap. Automatic redirects are off (`configure_transport` with `Policy::none()`); up to three are followed by hand, and each hop is checked the same way.
  - It refuses hosts that resolve to private, loopback or link-local addresses, so the server can't be pointed at its own network.
- **Who can use them:** owners and editors (`SitePolicy::edit_pages`) for every media tool; `list_media` needs only `view`.
- **Guidance:** the MCP instructions now say images "can't be uploaded yet"; rewrite that to explain the three routes, and to use `list_media` URLs in `<img>` with `width`, `height` and real alt text.

**Publish check.** `render()` in `publishing.rs` refuses a page whose `<img src>` or `srcset` (on `<img>` or `<source>`) uses an `/assets/` URL that isn't in the site's `media` table, with a problem that names the URL. That way a mistyped hash can't publish or preview a broken image. Only those attributes are checked, so the page's own stylesheet `<link>`, which publish adds, isn't affected.

## Alternatives considered

- **Base64 image data in an MCP tool call:** every byte passes through the model's output, which is slow and costly, and impractical over about 100 KB.
- **Keep hand-signing R2 requests in `Edge`:** it would need binary bodies and presigning added by hand. The framework's S3 disk already does both and has a test fake.
- **Uploading straight to the asset key from the signed link:** the server doesn't know the hash in advance, and the content would never be checked. A staging key plus finish lets the server sniff, hash and name every file itself.
- **Serving thumbnails through the Loft:** that duplicates the edge and would add a second public path to the bytes.

## Scope

- **In:**
  - the `s3` disk config;
  - the `media` and `media_uploads` migrations and models;
  - `media::add`;
  - the Loft upload route and the Media section;
  - `list_media`, `request_upload`, `finish_upload` and `import_image`;
  - the publish check;
  - instructions and house-rules text, SPEC §5, §6 and §8, an ADR, and tests.
- **Out:**
  - deleting images and cleaning up abandoned staging objects (`delete-site-media`);
  - resizing or format conversion (Cloudflare Images or the like);
  - SVG;
  - moving `Edge` onto the storage disk.

## Action items

- [x] Enable `laravel-rust`'s `s3` feature, add `imagesize`, and register the `edge` disk from the `R2_*` settings.
- [x] Add the `media` and `media_uploads` migrations, and the `Media` and `MediaUpload` models with factories.
- [x] Add `media::add` (size cap, sniff, dimensions, hash, put, row), with tests against `storage::fake`.
- [x] Add `POST /sites/{site}/media` and the Media section in `Site.tsx` (grid, upload, copy URL), with feature tests for upload, refusal (SVG, too large, a stranger) and listing.
- [x] Add the `list_media`, `request_upload`, `finish_upload` and `import_image` MCP tools, with tests: the policy, an expired or foreign upload, private-address refusal, non-images and duplicates.
- [x] Refuse unknown `/assets/` images in `render()`, with a publish test.
- [x] Update the MCP instructions, SPEC §5, §6 and §8, and `.env.example` if anything new is needed.
- [x] Record the ADR with `document-decisions`.
- [x] Run `vp check`, `vp test`, `vp run --filter server rust:check` and `vp run --filter server rust:test`.

## Testing

- Rust feature tests with `storage::fake("edge")` and `client::fake()` for `import_image`. They cover each upload route's happy path and its refusals:
  - SVG, and a text file renamed `.png`;
  - over 10 MB;
  - a stranger or a foreign site;
  - an expired upload;
  - a private-address URL.
- A publish test where a page uses an image the library doesn't hold.
- A React type check and build for the Media section.
- Manual check after deploy: upload a photo in the Loft, `import_image` one over MCP, use it on the r2c2 page and preview it.

## Risks

- **SSRF through `import_image`:** only `https`, a private-address check on the resolved host, no redirects to other schemes, a timeout and a size cap. The request is pinned to the checked address with reqwest's `resolve`, which closes DNS rebinding.
- **Abandoned staging objects:** they're small and keyed per site; cleanup comes with `delete-site-media`. An R2 lifecycle rule on `uploads/` could also expire them.
- **The `s3` feature's weight:** it pulls in the AWS SDK, which means longer builds. The alternative is extending the hand-rolled signer in `edge.rs`, which the ADR covers.
- **Large uploads on a 1 GB VM:** the 10 MB cap and reading only one file at a time keep memory bounded.

## Decisions

- [ADR-043](../decisions/ADR-043-store-site-media-in-r2-through-the-storage-disk.md): keep site media in R2 under `assets/<hash>.<ext>`, recorded in `media`, written through Laravel Rust's S3 disk, and uploaded by Loft form, signed staging link or URL import.
