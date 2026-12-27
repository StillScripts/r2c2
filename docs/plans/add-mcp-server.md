---
title: Add OAuth to the MCP server
depth: detailed
created: 2026-12-26
decisions:
  - docs/decisions/ADR-046-authorize-assistants-with-our-own-oauth-server.md
---

# Add OAuth to the MCP server

Let people connect claude.ai, ChatGPT and Claude Code to Lofty by pasting `https://lofty.page/api/mcp`, signing in and pressing Allow. The Laravel app becomes a small OAuth 2.1 authorization server for its own MCP endpoint, beside the personal access tokens.

## Context

The MCP server is how people work on their sites ([ADR-032](../decisions/ADR-032-run-the-loft-through-mcp-not-built-in-ai.md)). It takes only personal access tokens today ([ADR-033](../decisions/ADR-033-serve-mcp-with-rmcp-and-access-tokens.md)), sent as a header. claude.ai and ChatGPT need OAuth.

What exists in `apps/server`:

- `src/http/guards.rs`: `AccessTokens`, a `RequestGuard` that turns a bearer token into a `User`. `src/routes/api.rs` puts it in front of `/api/mcp`. A refused request gets a plain 401, with no `WWW-Authenticate`.
- `src/models/access_token.rs`: tokens starting `loft_`, stored as SHA-256 hashes, with `last_used_at` written at most once a minute.
- `src/http/handlers/`: `Authenticate` keeps the address a guest asked for, query included, and `session` and `verification` return to it, so signing in, or signing up and verifying, comes back to it in the same browser session. A password reset goes to Home instead.
- `resources/js/components/connect-assistant.tsx`: the token form and list on Home.
- Laravel for Rust 0.3.0 has social login (as a client) but no authorization server.

What the clients need, checked on 2026-12-26:

- **MCP specification 2026-07-28** (the latest release) requires protected resource metadata, authorization server metadata, PKCE with S256 and rotating refresh tokens. It **deprecates dynamic client registration** in favour of Client ID Metadata Documents (CIMD): the client's `client_id` is an HTTPS URL that serves its name and redirect URIs, so nothing registers with us.
- **claude.ai, Claude Desktop and mobile** use `https://claude.ai/oauth/mcp-oauth-client-metadata`, with the redirect `https://claude.ai/api/mcp/auth_callback`. **Claude Code** uses `https://claude.ai/oauth/claude-code-client-metadata`, with `http://localhost/callback` and `http://127.0.0.1/callback` on any port. Both are public clients. Claude picks CIMD only when our metadata lists both `client_id_metadata_document_supported: true` and the token endpoint auth method `none`.
- **ChatGPT** uses `https://chatgpt.com/oauth/client.json`, with the redirect `https://chatgpt.com/connector_platform_oauth_redirect`, and accepts the auth method `none`. It uses these fixed addresses only when our metadata promises the `iss` parameter (RFC 9207) and every response, errors included, carries it. OpenAI recommends an established identity provider over writing your own; see the alternatives.
- Claude waits 10 seconds for discovery and token requests, and 30 for a refresh.

## Approach

**Discovery.** Two public JSON documents, with no session or cookies, readable from any origin (`src/config/cors.rs`). Every address in them comes from `APP_URL`, not from the request:

- `/.well-known/oauth-protected-resource/api/mcp`, and the same document without the `/api/mcp` suffix. Its `resource` is exactly the MCP URL (`<APP_URL>/api/mcp`), and it names `APP_URL` as the authorization server.
- `/.well-known/oauth-authorization-server`, with the issuer (`APP_URL`, no trailing slash), the two endpoints, S256, `none`, CIMD support, the `authorization_code` and `refresh_token` grants, and `iss` support.

A 401 from `/api/mcp` gains `WWW-Authenticate: Bearer resource_metadata="…", scope="loft"`, plus `error="invalid_token"` when a token was sent. The guard returns it with the 401.

**One scope.** `loft` means "work on your sites as you", which is what a personal access token does. The authorization server's metadata also lists `offline_access`, because clients ask for it to get a refresh token. Protected resource metadata doesn't list it. A refresh token is issued either way. An unknown scope is ignored, and the token response says what was granted.

**Known clients only.** The three `client_id` URLs above are a constant list in code, each with its name and redirect URIs. Any other `client_id` is refused and logged. The specification expects a server to fetch these documents, but with fixed clients there's nothing to look up: no request to an address a stranger chose, no cache, and no lookalike app on our consent page. A new client, or a changed redirect, is a small code change. Every other assistant can still use a personal access token.

**Authorize** (`GET /oauth/authorize`, signed in with a verified email). The client and `redirect_uri` are checked first; if either is wrong, the person sees an error page and is never redirected. The redirect URI must match exactly, except that Claude Code's may have any port. It's compared as a parsed URL, never by prefix, and refused unless it's written exactly as the parser writes it, so the address checked is the one the browser follows. A missing or repeated parameter counts as wrong. Every later problem redirects back with an OAuth error. Every response sent back carries `iss` and the client's `state` exactly as it came, so `state` skips the framework's trimming of input. `response_type=code` and an S256 challenge are required, and `resource`, when sent, must be the MCP URL.

**Consent.** An Inertia page, `auth/Authorize`, says which assistant is asking, which account is signed in, what it will be able to do and which host the browser goes to next. For a localhost redirect it adds a warning to continue only if you just started this from an app on this computer. Allow and Cancel post to `/oauth/authorize`, which checks everything again and never trusts the page. It shows every time, even for an assistant connected before. The page can't be put in a frame. Redirects to the client use `inertia::location`, because Inertia can't follow a redirect to another site.

**Codes.** Allow makes a random code, valid for one minute and used once. An `authorization_codes` row holds its hash, with the user, client, redirect URI and challenge. Redeeming it is a conditional update, so two requests can't both win (the cache's `pull` isn't atomic). A code used a second time disconnects the connection it made.

**Tokens** (`POST /oauth/token`, form-encoded, throttled, no session or CSRF check). It exchanges a code, checking the client, redirect URI and PKCE verifier, or refreshes a token, checking that the client is the one it was issued to. `resource`, when sent, must be the MCP URL. Errors use OAuth's JSON (`invalid_grant` and so on), and responses are `no-store`. The throttle allows 600 requests a minute from one address, because everyone on claude.ai shares Anthropic's. The tokens are too long to guess, so it only protects the database.

Two more tables:

- `connections`: a person's link to one assistant: `user_id`, `client_id`, `client_name`, `last_used_at`. It's made when the code is redeemed, so an abandoned attempt never shows on Home. Connecting again makes a new one, so two Claude accounts don't disconnect each other.
- `connection_tokens`: `connection_id`, `kind` (`access` or `refresh`), `token_hash` (unique), `expires_at`, `used_at`, and `retry_until` for a refresh token that may still be retried. Rows go when their connection does.

Tokens are random, stored only as hashes, and recognisable by prefix (`loft_at_`, `loft_rt_`), as `loft_` is now. Access tokens last an hour. Refresh tokens last 60 days and are replaced on every use, so a connection in regular use never expires. An old access token works until its hour is up, so requests already under way don't fail.

A refresh token used again within 30 seconds of its first use is treated as a retry by a client that lost our response. It gets a new pair, once, and the refresh token it replaces stops working, so a connection only ever has one live refresh token. Once that replacement has been used, the retry is off: the first answer did arrive. Any other reuse is treated as theft and deletes the whole connection. Rotation runs in a transaction with a conditional update.

**Guard.** `AccessTokens` looks the bearer token up in both places and accepts access tokens only, never refresh tokens. The tools don't change: they act as the user, with the same policies.

**Password reset** disconnects every assistant, and any part-way through connecting, since it's what someone does when they think their account is compromised, and then returns to the page the person was heading for, so "Forgot password" doesn't lose the connection being made.

**Home.** "Connect an assistant" leads with the address to paste, with a copy button, and short steps for Claude, ChatGPT and Claude Code. Connected assistants are listed with a Disconnect button. The token form moves below, for tools that need a header.

An hourly task deletes expired codes and tokens, and connections with none left.

## Alternatives considered

- **Dynamic client registration, as the task asked:** deprecated in the MCP specification, and it needs a public endpoint that writes to our database for anyone. All three assistants we want support CIMD. It can be added later if a client needs it.
- **Fetching client documents:** what the specification intends, and new assistants would work without a release. But the server would fetch URLs strangers choose, and a stranger's app could ask for access under any name. Limiting it to `claude.ai` and `chatgpt.com` is safer, but adds a fetch, a cache and failure cases to look up three fixed answers.
- **A hosted identity service (such as WorkOS or Auth0):** what OpenAI recommends, and less security code of our own. But accounts already live here, so it means moving or bridging sign-in, plus a bill and a dependency. This is the option to pick if we'd rather not own this code.
- **An OAuth server crate:** the flow is four endpoints with one client type, and a crate would still need our storage, consent page and CIMD. Checked on 2026-12-27; neither candidate fits, for the reasons in the ADR.
- **Signed JWT access tokens:** no database lookup, but they can't be revoked at once, and Disconnect has to work straight away.
- **Read-only and write scopes:** worth having once someone asks for a read-only assistant. Clients request every scope we advertise, so for now it would add choices without adding safety.

## Scope

- In: discovery, authorize, consent, tokens, refresh, revoking, the guard, Home, the hourly clean-up, tests, docs and an ADR.
- Out: dynamic registration, confidential clients (`private_key_jwt`), more scopes, permissions per tool, OpenID Connect, and listing Lofty in Claude's or ChatGPT's directories.
- Follow-up task: annotate the MCP tools as read-only or destructive, which none are today, so assistants can ask before the risky ones.

## Action items

- [x] Check crates.io for a maintained OAuth 2.1 server crate that fits; note the outcome in the ADR.
- [x] Record the ADR, and point ADR-033's deferred OAuth section at it.
- [x] Add the `authorization_codes`, `connections` and `connection_tokens` migrations and models, with issuing, authenticating, rotating and reuse detection, and their tests.
- [x] Add `src/oauth.rs`: the known clients, matching redirect URIs, and PKCE.
- [x] Add the `oauth_metadata`, `authorizations`, `oauth_tokens` and `connections` handlers, and their routes in `src/routes/web.rs`.
- [x] Extend the guard with the new tokens and the `WWW-Authenticate` error, and open CORS for the metadata in `src/config/cors.rs`.
- [x] Build the consent page and update Home, following `docs/design/loft.md`, with the copy through `copywriting` and `humanizer` and the look through `no-ai-design-slop`.
- [x] Disconnect assistants on password reset, and return to the intended page.
- [x] Add the hourly clean-up to `src/console/mod.rs`.
- [x] Write the tests below and run every check.
- [x] Extend `mcp:smoke` to connect through OAuth on the running server, and to race a code and a refresh token.
- [x] Run `/security-review` on the branch and fix what it finds.
- [x] Update `SPEC.md` §11, `apps/server/docs/mcp-checklist.md` and `docs/deploy.md`, and create the tool annotations task.

## Testing

New feature tests in `apps/server/tests/oauth.rs`:

- The whole flow: 401, both metadata documents, authorize, consent, code, token, an MCP call, refresh, disconnect, and a 401 again.
- Guests return to the consent page after signing in, after signing up and verifying, and after a password reset.
- Refused without a redirect: an unknown client, another client's redirect URI, and lookalikes such as `http://localhost.evil.com/callback` or `http://localhost@evil.com/callback`.
- Refused with an OAuth error: no PKCE, `plain`, the wrong `resource`, Cancel.
- `state` and `iss` come back exactly, on success, errors and Cancel, including from an Inertia visit.
- Codes: used twice (the connection goes), expired, wrong verifier, wrong client, wrong redirect URI.
- Refresh: rotation, one retry inside 30 seconds, a second retry, reuse after it, the wrong client, expiry, and a refresh token sent to `/api/mcp`.
- One person can't disconnect another's assistant.
- Personal access tokens work as before.

Then `vp check`, `vp test`, `vp run --filter server rust:check`, `rust:test` and `mcp:smoke`, and screenshots of the consent page and Home on desktop and mobile.

After merge, by a person with the accounts: connect claude.ai, ChatGPT and Claude Code to production, list the sites, and disconnect each one. If a client can't reach the server, look in Cloudflare's security events for `lofty.page` first, because bot rules can block requests from the assistants' servers.

## Risks

- **A mistake here gives away someone's sites.** The flow stays small, each rule above has a test for its refusal, and the branch gets a security review before the PR is ready.
- **Phishing through Claude Code's localhost redirect:** any program on the person's computer can ask as Claude Code. The consent page names the destination and warns, and always asks.
- **Cloudflare blocks the assistants' servers:** checked after the merge; the fix is a rule that skips the bot checks for `/api/mcp`, `/oauth/token` and `/.well-known/oauth-*`.
- **A client changes its address or redirect:** new connections from it fail until we release an update. The refused address is in the logs, and personal access tokens keep working.

## Decisions

- [ADR-046](../decisions/ADR-046-authorize-assistants-with-our-own-oauth-server.md): authorize assistants with our own OAuth server, for a fixed list of known clients.

## Open questions

- Should a password reset also delete personal access tokens? They survive one today. This plan leaves them, because deleting them breaks setups that weren't compromised.
