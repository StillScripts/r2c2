---
title: Add an app deploy command
created: 2026-11-08
---

Add `app:deploy` / `app:rollback` commands that deploy a `dist` folder into an app site, such as `app:deploy <dist folder> --into <slug>`. It hashes the files, calls start, uploads to the presigned URLs, calls finish, and prints the build ID and URL. Document it in `docs/deploy.md`.

Done when: the `dist` of a fresh Vite app deploys to a local app site, loads at its local address, and `app:rollback` restores the previous build.

Unblocked: [replace-convex-with-laravel-rust](../done/replace-convex-with-laravel-rust.md) is done, but left app sites out. Build this on `apps/server`.
