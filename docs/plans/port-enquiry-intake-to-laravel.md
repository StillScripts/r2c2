---
title: Port enquiry intake to Laravel
depth: detailed
created: 2026-12-06
---

# Port enquiry intake to Laravel

Add `POST /api/enquiries` to `apps/server`. It takes the edge's existing signed enquiry
request unchanged, stores the enquiry, and queues an email to the site's members. At
cutover the Worker then only needs a new URL. The design follows spec §8.5, and Convex's
`enquiries.ts` and `notifications.ts` set the reference behaviour.

## Context

- **Today:** the edge (`apps/edge/src/forms.ts`) checks Turnstile, the honeypot, its own
  per-IP rate limits and the size. It then posts `{ form, data, source? }` as JSON to
  `<CONVEX_SITE_URL>/api/enquiries`. The request is signed by `packages/core/src/signing.ts`:
  - `x-r2c2-signature: t=<unix>,v1=<hex HMAC-SHA256>` over
    `timestamp\nsiteId\nMETHOD\npath\nsha256hex(body)`, with a 60-second window;
  - `x-r2c2-site: <siteId>`.
- **What the edge does with each status:**
  - 201: success;
  - 400 with `{ ok: false, errors }`: shows the field errors;
  - 404 and 429: shown as they are;
  - anything else: shown as 502.
- **Convex's intake** (`packages/backend/convex/enquiries.ts`) then:
  - checks the body is at most 32 KiB (`MAX_ENQUIRY_BYTES`), else 413;
  - refuses a missing or bad signature with 401, and answers 503 if the secret is unset;
  - parses the body against the zod schema, else 400;
  - answers 404 for an unknown site, and 400 `{ form: ["Unknown form."] }` for an
    unknown form;
  - validates the fields;
  - treats a duplicate as success: same fingerprint, same site, within 10 minutes;
  - rate-limits per site with a token bucket of 20 a minute and bursts of 40, else 429;
  - inserts the enquiry, then schedules the email.
- **Convex's email** goes to the site's owners. Its Reply-To is the form's first email
  field. Test mode sends everything to Resend's test inbox.
- **Laravel side:**
  - The `enquiries`, `forms` and `form_page` tables and their models already exist
    (`add-laravel-rust-schema`). Publishing keeps `form_page` up to date, and a form with
    no pivot rows is retired.
  - `routes/api.rs` is prefixed with `/api`, so a `/enquiries` route there answers
    exactly the path the edge signs.
  - The framework provides:
    - `request.content()` for the raw body;
    - `laravel::rate_limit` with a token bucket, where `Limit::per(40, 2.minutes())` is a
      40-token bucket that refills 20 a minute;
    - `#[derive(Mailable)]` with a `resend` mailer;
    - queued jobs.
- **Constraint:** the app hasn't launched, so no enquiries need to move.

## Approach

**Contract.** Keep the edge's contract byte for byte:

- the same headers, canonical string, window and statuses;
- the same 400 body shape `{ ok: false, errors: { field: [messages] } }`.

The edge keeps pointing at Convex until cutover (Phase 5). This task only proves that
Laravel accepts what the edge sends.

**Signing (`src/signing.rs`).**

- `verify(secret, site, method, path, body, header, now) -> bool`, a port of
  `verify`. It uses the `hmac` and `sha2` crates and compares in constant time.
- A `sign` used by the tests, to make the test fixtures.
- One fixture is made by the real TypeScript `sign` from a fixed secret, timestamp and
  body. A Rust test checks against it, which proves the two implementations agree.

**Config.** Add an `Enquiries` section in `src/config/services.rs`:

- `R2C2_SIGNING_SECRET`, optional. Without it the route answers 503, as Convex does.
- `RESEND_TEST_MODE`, on unless it is exactly `false`, as in Convex. While it's on, mail
  goes to `delivered@resend.dev` and names the real recipients in the body.

The sender is the framework's `MAIL_FROM_ADDRESS`. Convex skipped the email when its
`EMAIL_FROM` was unset, but Laravel always has a sender.

Add both to `.env.example` and `docs/deploy.md`.

**Route.** `route.post("/enquiries", enquiries::store)` in `src/routes/api.rs`, outside auth.
`src/http/handlers/enquiries.rs` runs these steps in order:

1. **Body:** if it's over 32 KiB, answer 413. An empty body goes through as empty and
   fails at step 4.
2. **Secret:** if it isn't set, answer 503.
3. **Signature:** take the site from `x-r2c2-site`, the path from the request URI, and
   the raw body. A missing, bad or stale signature gets 401.
4. **Parse:** read the body as JSON into `{ form, data: map<string,string>, source?: {
   page, referrer?, utm } }`. The form name must match `^[a-z0-9-]+$`. A bad body gets
   400 with `{ body: ["Invalid enquiry."] }`.
5. **Site and form:**
   - a site id that doesn't parse, or no such site: 404;
   - no such form, or the form is retired (no `form_page` rows): 400 with
     `{ form: ["Unknown form."] }`.
6. **Fields:** port Convex's `fieldErrors`: the same email regex, and the same messages
   (`Required.`, `Too long (max N).`, `Enter a valid email.`).
   - Undeclared fields are dropped, as spec §8.5 says, where Convex refused them.
   - A failure gets 400 with the errors.
7. **Fingerprint:** the hex SHA-256 of `serde_json` `[form, [[name, value], …]]`, built
   from the kept fields after the undeclared ones are dropped. The fields are sorted by
   name in byte order (Convex used `localeCompare`, but no enquiries move). If the same
   site has the same fingerprint within 10 minutes, answer 201 and store nothing.
8. **Rate limit:** `rate_limit::attempt("enquiries:<site>", Limit::per(40, 2.minutes()))`.
   If it's spent, answer 429. This comes after dedupe, so a duplicate costs nothing, as
   in Convex.
9. **Store** the enquiry:
   - `page_id` is the site's page whose `live_path` equals `source.page`, or NULL. Only
     live pages have a `live_path`. `unpublish` already clears `form_page` through
     `go_live`, so retired forms stay retired;
   - `referrer` and `utm` come from `source`; with no source, they are NULL and `{}`.
10. **Email:** in the same transaction, `mail::to(members).queue(NewEnquiry { .. })`,
    then answer 201 `{ ok: true }`. A queued email keeps its ID across retries, and the
    `resend` transport sends that ID as `Idempotency-Key`. So a retry never sends the email
    twice, which matches Convex's "at most once". The queue waits for the commit, so a
    rollback sends nothing.

All of this is one `Enquiry::receive(site, intake)` on the model, which returns a
`Receipt`. The handler only maps HTTP to the receipt and back.

**Email (`src/mail.rs`).** `NewEnquiry` is a plain-text mailable, built from the stored
enquiry, its site and its form:

- **Subject:** `New enquiry on <site>: <form>`.
- **Body:** the same lines as `enquiryEmailText`. The link is
  `<APP_URL>/sites/<slug>`, because the Laravel app has no enquiry page yet.
- **Reply-To:** the form's first non-empty email field.
- **Recipients:** every member of the site, owners and editors alike, as spec §8.5 says.
  Editors handle enquiries (§8.6). Convex sent only to owners.

A mail outage never loses the enquiry: it's already stored, and the queue retries the
send.

## Alternatives considered

- **Signature check as route middleware:** it would separate the concerns more cleanly,
  but the signature covers the raw body and the site, which the handler needs anyway.
  It stays a plain function the handler calls, which is simpler.
- **`Throttle` middleware for the rate limit:** it keys by IP or user, and runs before
  the dedupe check. A per-site key after dedupe needs the in-code
  `rate_limit::attempt`.
- **Refusing undeclared fields (Convex's rule):** the spec chose to ignore them, which is
  kinder to a page whose markup gained a field before the form was republished.

## Scope

- **In:**
  - the route, signature, validation, dedupe, rate limit, storage, the queued email,
    config and docs;
  - tests, including one cross-language signature test.
- **Out:**
  - pointing the edge at Laravel, which is cutover (Phase 5);
  - an enquiry inbox in the Laravel UI;
  - handling enquiries and its audit trail, which belong to `port-auth-and-access-to-laravel`
    or a later task.

## Action items

- [x] Add the `hmac` crate and `src/signing.rs` with `verify` and `sign`, plus unit tests:
  - good, tampered body, wrong site, wrong path, stale and future timestamps, malformed
    header;
  - a fixture made by `packages/core`'s `sign`.
- [x] Add the `Enquiries` config section, `.env.example` entries and `testing.rs` values.
- [x] Add `Enquiry::receive` with the intake input, field checks, fingerprint, dedupe,
      rate limit, page lookup and insert. It returns a `Receipt`.
- [x] Add `src/http/handlers/enquiries.rs` and the `POST /enquiries` api route, mapping the
      receipt to the edge's statuses and bodies.
- [x] Add the `NewEnquiry` mailable, queued to the site's members, with test-mode
      redirection and Reply-To. Add `From<&User> for Address` if it's missing.
- [x] Add `tests/enquiry_intake.rs`, covering:
  - stored with page, referrer and utm;
  - no source;
  - 401 for missing, bad and stale signatures;
  - 413, 503 and 404;
  - 400 for an unknown form, a retired form, a required field, too long, and a bad email;
  - an undeclared field dropped;
  - a duplicate dropped, then accepted again after 10 minutes (time travel);
  - 429 after 40, and recovery;
  - the email queued, its recipients and Reply-To, and test mode.
- [x] Update `docs/deploy.md` (the server's secrets) and tick the task in
      `docs/plans/replace-convex-with-laravel-rust.md`.
- [x] Run `cargo test`, `cargo clippy` and `cargo fmt --check` in `apps/server`, then
      `vp check`.

## Testing

`tests/enquiry_intake.rs` drives the real route with requests signed by the Rust `sign`.
`src/signing.rs` checks against a fixture from the TypeScript `sign`, so the edge's
requests are proven to verify. Mail is checked with the framework's mail and queue fakes.
Time travel covers the dedupe window and the rate-limit refill.

## Risks

- **The signed path differs behind a proxy** (for example, a prefix added by Caddy on the
  VM): the signature is over `/api/enquiries`, and the handler verifies against the
  request's own path, as Convex does. The deploy has no path rewrite, and a mismatch
  shows up as 401 in the first live test at cutover.
- **The rate limiter needs a shared cache in production:** the docs warn that the memory
  store is per process. The VM runs one process with the database cache store, so this
  is fine. It's noted in `docs/deploy.md`.

## Changes from the plan

- The framework parses a JSON body before the handler runs, so a body that isn't JSON at all gets the framework's own 400, not `{ body: ["Invalid enquiry."] }`. The edge only sends JSON it built, and still shows a 400 as a 400.
- The signing secret has its own config section, `Enquiries`, with `RESEND_TEST_MODE`. The mailable lives in `src/mail.rs` and lists the fields in the form's order.

- Size: a `LimitBody` of 32 KiB on the route answers 413 before the body is read, so the handler doesn't check the size itself.
- `RESEND_TEST_MODE` is a plain bool that defaults to on, so `false` (or `0`) turns it off.
- The members are loaded before the transaction, so the write lock is held only for the insert and the queued email.

## Left open

- The page lookup filters on `live_path`, which has no index. It scans only the site's own pages, so an index can wait for a later alter migration.

## Settled

- Who gets the email: every member, as the spec says, not only owners as Convex did.
- Undeclared fields: dropped silently, as the spec says, not refused with 400 as Convex
  did.
