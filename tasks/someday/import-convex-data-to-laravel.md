---
title: Import Convex data into Laravel
created: 2026-12-04
---

Export production Convex and import it with a map from Convex IDs to new keys: `status: coming-soon` to `launched_at = NULL`, domain kinds to `primary_domain_id`, `publishedBy`/`publishedAt` to `releases`, enquiry `source` flattened, Better Auth users to `users` (verified hashes or reset links). Version HTML and CSS come back from R2 into `page_versions` and `stylesheets`. Skip app sites. Then rebuild every site's edge state under the new site IDs while the old keys keep serving.

Done when the parity script shows every live page byte-identical under the new keys. Rehearse on a copy first.

Part of [Replace Convex with Laravel Rust](replace-convex-with-laravel-rust.md) ([plan](../../docs/plans/replace-convex-with-laravel-rust.md)). Depends on: deploy-laravel-to-production, port-auth-and-access-to-laravel, port-page-editor-to-inertia, port-site-settings-to-inertia, port-enquiries-inbox-to-inertia. Read: [spec §9 step 9, §12](../../docs/laravel-rust-spec.md#12-what-changed-from-the-existing-convex-schema).
