# r2c2 on Laravel Rust: build spec

A spec for rebuilding r2c2 as a Laravel Rust application. Written for a coding agent starting from an empty directory.

> **Amended 2026-12-04.** The review in [the epic plan](plans/replace-convex-with-laravel-rust.md) and ADR-023 to ADR-030 are folded in below. Section 11 holds the spike's answers. SQLite is the only database (ADR-024), and nothing is imported from Convex.

- Visual reference for this design: https://claude.ai/artifact/LRtR6v7cNQ84SFEs1qwudD
- Existing app (Convex + TypeScript), the reference for behaviour: this repo before `remove-convex-backend`, in its git history
- Framework docs: https://laravel.com/rust/docs

## 1. What we are building

A multi-tenant host for websites that are plain HTML and CSS.

- People edit pages in an editor. Each page is an HTML document; each site has one stylesheet.
- HTML and CSS are stored in the database. The database is the source of truth.
- Published pages are copied to Cloudflare (Workers + KV/R2) and served from the edge.
- `<site-form>` elements in published HTML become intake endpoints. Submissions are stored as enquiries.
- Users belong to sites as owners or editors.

Out of scope for this build: "app" sites (deploying a bundle of built files). The existing repo has them (`appBuilds`, `appClaims`, `sites.kind`). Leave them out; if they return they are one builds table and a second pointer on sites.

## 2. Read this first: the framework is a beta

Laravel Rust launched as a beta on 1 December 2026. The code in this spec was written from the public docs and has not been compiled. Treat every snippet as intent, not as verified syntax.

Before writing application code:

1. Create the app with the official installer and read the agent instructions and docs it ships with (AGENTS.md / CLAUDE.md and the local docs). Those win over this spec wherever syntax differs.
2. Resolve the open questions in section 11 with small throwaway tests, and record the answers in this file.
3. Keep the design in sections 3 to 9 even if syntax changes. If the framework cannot express part of the design, stop and ask rather than redesigning.

## 3. The six rules

Every column in the schema is one of these. Keep new work inside them.

1. **HTML is the source.** Title, description and forms are parsed out of the HTML. Wherever they appear in a table they are copies written by the parser, never typed separately.
2. **Drafts are columns.** The thing being edited is a text column on its owner: `pages.draft_html`, `sites.draft_css`.
3. **Snapshots are rows.** What was published is an immutable row named by its content hash: `page_versions`, `themes`. Nothing updates them, except that a page version takes the latest source it was rendered from ([ADR-047](decisions/ADR-047-fill-shared-parts-in-at-publish.md)).
4. **Live is a pointer.** What visitors see is one nullable foreign key: `pages.live_version_id`, `sites.primary_domain_id`. Publish and rollback are the same operation.
5. **History is rows too.** Each move of a page's live pointer appends a `releases` row.
6. **The edge is a copy.** Everything at the edge can be rebuilt from the database. `sites.revision` and `sites.synced_revision` say whether it is up to date.

## 4. Conventions

- Snake case, plural table names; `id` primary keys via `table.id()` (i64).
- `table.timestamps()` on every table.
- Ownership foreign keys: `foreign_id(..).constrained().cascade_on_delete()`. Links to users: nullable with `null_on_delete()`; NULL means "system" or a deleted user.
- Only foreign keys end in `_id`.
- Two-state fields are nullable timestamps (`verified_at`, `launched_at`, `handled_at`), not enums.
- Enums are stored in snake_case. There are two: `Role` and `View`.
- Slugs are filled by a creating model hook when not supplied, and never regenerated on rename.
- sites bind by slug in routes (`route_key = "slug"`); pages bind as `{page:slug}` nested under a site so they are scoped to it.
- A table carries `site_id` only if it is queried directly by site. `page_versions` and `releases` reach the site through pages.

## 5. Tables at a glance

| Table           | Kind     | Purpose                                            |
| --------------- | -------- | -------------------------------------------------- |
| `users`         | who      | Stock Laravel Rust user plus `view`                |
| `site_user`     | who      | Membership pivot with role                         |
| `sites`         | tenant   | Name, slug, draft CSS, launch state, edge revision |
| `domains`       | tenant   | Every hostname that resolves to a site             |
| `themes`        | snapshot | Immutable snapshots of the site's source CSS       |
| `stylesheets`   | snapshot | Immutable compiled CSS, one per page build         |
| `pages`         | draft    | Page identity and working copy                     |
| `page_versions` | snapshot | Immutable HTML snapshots with their outline        |
| `releases`      | history  | Each move of a page's live pointer                 |
| `parts`         | draft    | HTML that a site's pages share, such as its header |
| `part_versions` | snapshot | Immutable HTML of a part                           |
| `part_releases` | history  | Each time a part went live                         |
| `forms`         | intake   | Registry of forms that intake accepts              |
| `form_page`     | intake   | Which live pages declare each form                 |
| `enquiries`     | intake   | Form submissions                                   |
| `audit_logs`    | history  | Settings changes (renames, domains, members)       |

Create migrations in this order (`stylesheets` after `themes`, `form_page` after `forms`), then the follow-up in section 6.13.

## 6. Models and migrations

All model files share these imports (trim per file):

```rust
use std::collections::HashMap;

use laravel::prelude::*;
use laravel::db::Json;
use laravel::model::{
    BelongsTo, BelongsToMany, Draft, HasMany, HasManyThrough, Hooks,
    join_row, model,
};
use laravel::auth::{Authenticatable, RememberToken};
use laravel::hash::PasswordHash;
use laravel::str::Str;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
```

Each migration body below sits inside the standard `pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()>`.

### 6.1 User (`users`)

The stock Laravel Rust user, plus the editor backdrop preference.

```rust
// src/models/user.rs
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum View {
    Harbour,
    Coast,
    Alps,
}

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    #[default]
    pub view: View,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to_many]
    pub sites: BelongsToMany<Site, Membership>,
}
```

```rust
// database/migrations/…_create_users_table.rs
tx.schema().create("users", |table| {
    table.id();
    table.string("name");
    table.string("email").unique();
    table.timestamp("email_verified_at").nullable();
    table.string("password");
    table.remember_token();
    table.enumeration("view", ["harbour", "coast", "alps"]).default("harbour");
    table.timestamps();
}).await
```

### 6.2 Membership (`site_user`)

Role is one of only two enums left in the schema.

```rust
// src/models/membership.rs
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Owner,
    Editor,
}

#[join_row(table = "site_user")]
pub struct Membership {
    pub role: Role,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
```

```rust
// database/migrations/…_create_site_user_table.rs
tx.schema().create("site_user", |table| {
    table.foreign_id("site_id").constrained().cascade_on_delete();
    table.foreign_id("user_id").constrained().cascade_on_delete();
    table.enumeration("role", ["owner", "editor"]);
    table.timestamps();

    table.unique(["site_id", "user_id"]);
}).await
```

### 6.3 Site (`sites`)

- `draft_css` is the working copy of the site's stylesheet, the same idea as a page's `draft_html`.
- `primary_domain_id` is a pointer. A site can only have one primary because there is only one column to hold it. Every other verified domain redirects to it; with no primary, the built-in address serves.
- `launched_at` replaces the live / coming_soon status. NULL means coming soon.
- `revision` goes up whenever anything the edge serves changes. `synced_revision` is the last one the edge confirmed. A site where the two differ is behind, and that is the whole retry queue.

```rust
// src/models/site.rs
#[model(hooks, route_key = "slug")]
pub struct Site {
    pub id: i64,
    pub name: String,
    pub slug: String,
    pub draft_css: String,
    pub primary_domain_id: Option<i64>,
    pub launched_at: Option<Timestamp>,
    #[default]
    pub revision: i64,
    #[default]
    pub synced_revision: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub primary_domain: BelongsTo<Option<Domain>>,
    #[belongs_to_many]
    pub users: BelongsToMany<User, Membership>,
    #[has_many]
    pub domains: HasMany<Domain>,
    #[has_many]
    pub themes: HasMany<Theme>,
    #[has_many]
    pub pages: HasMany<Page>,
    #[has_many_through(Site::pages, Page::releases)]
    pub releases: HasManyThrough<Release>,
    #[has_many]
    pub forms: HasMany<Form>,
    #[has_many]
    pub enquiries: HasMany<Enquiry>,
    #[has_many]
    pub audit_logs: HasMany<AuditLog>,
}

impl Hooks for Site {
    async fn creating(site: &mut Draft<Self>) -> laravel::Result<()> {
        if site.get(Site::slug).is_none() {
            if let Some(slug) = site.get(Site::name).map(|name| name.slug()) {
                site.set(Site::slug, slug);
            }
        }

        Ok(())
    }
}
```

```rust
// database/migrations/…_create_sites_table.rs
tx.schema().create("sites", |table| {
    table.id();
    table.string("name");
    table.string("slug").unique();
    table.long_text("draft_css");
    table.foreign_id("primary_domain_id").nullable();
    table.timestamp("launched_at").nullable();
    table.integer("revision").default(0);
    table.integer("synced_revision").default(0);
    table.timestamps();
}).await
```

### 6.4 Domain (`domains`)

- A hostname and whether it is verified. The kind enum is gone: primary is the site's pointer, and the built-in address is the row whose hostname equals the slug plus your sites domain.
- A client domain also has its Cloudflare for SaaS custom hostname id (`cloudflare_id`), and why Cloudflare can't verify it yet (`problem`, `checked_at`), from `domains::check_pending` every minute ([ADR-044](decisions/ADR-044-serve-client-domains-through-cloudflare-for-saas.md)).
- Every host, built-in or custom, is a row here, so finding a site from a hostname is always one indexed lookup.

```rust
// src/models/domain.rs
#[model]
pub struct Domain {
    pub id: i64,
    pub site_id: i64,
    pub hostname: String,
    pub verified_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub site: BelongsTo<Site>,
}
```

```rust
// database/migrations/…_create_domains_table.rs
tx.schema().create("domains", |table| {
    table.id();
    table.foreign_id("site_id").constrained().cascade_on_delete();
    table.string("hostname").unique();
    table.timestamp("verified_at").nullable();
    table.timestamps();
}).await
```

### 6.5 Theme (`themes`)

- New. An immutable snapshot of the stylesheet, taken from `draft_css` at publish and reused when the hash already exists.
- It turns the `cssHash` string on each page version into a real foreign key, and it means the CSS a rollback needs is always in the database.

```rust
// src/models/theme.rs
#[model]
pub struct Theme {
    pub id: i64,
    pub site_id: i64,
    pub css: String,
    pub hash: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub site: BelongsTo<Site>,
}
```

```rust
// database/migrations/…_create_themes_table.rs
tx.schema().create("themes", |table| {
    table.id();
    table.foreign_id("site_id").constrained().cascade_on_delete();
    table.long_text("css");
    table.string("hash");
    table.timestamps();

    table.unique(["site_id", "hash"]);
}).await
```

### 6.5.1 Stylesheet (`stylesheets`)

- New in the amendments (ADR-027). The CSS a page is served with is compiled by Tailwind from the theme plus the classes on that page, so it differs from page to page. This is that output, content-addressed like a version.
- A rollback needs no compile: the version points at its stylesheet.

```rust
// src/models/stylesheet.rs
#[model]
pub struct Stylesheet {
    pub id: i64,
    pub site_id: i64,
    pub theme_id: i64,
    pub css: String,
    pub hash: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub site: BelongsTo<Site>,
    #[belongs_to]
    pub theme: BelongsTo<Theme>,
}
```

```rust
// database/migrations/…_create_stylesheets_table.rs
tx.schema().create("stylesheets", |table| {
    table.id();
    table.foreign_id("site_id").constrained().cascade_on_delete();
    table.foreign_id("theme_id").constrained().restrict_on_delete();
    table.long_text("css");
    table.string("hash");
    table.timestamps();

    table.unique(["site_id", "hash"]);
}).await
```

### 6.6 PageOutline (no table)

- Everything the app knows about a page beyond its raw HTML, produced by parsing that HTML. Nobody types a title into a separate field.
- It is a plain struct, so saving it, comparing two of them and sending it to the editor all come for free.

```rust
// src/html/outline.rs
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PageOutline {
    pub title: String,
    pub description: Option<String>,
    pub forms: Vec<FormDefinition>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FormDefinition {
    pub name: String,
    pub fields: Vec<FormField>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FormField {
    pub name: String,
    pub kind: String,
    pub required: bool,
    pub max_length: Option<u32>,
}
```

### 6.7 Page (`pages`)

- Works like a git checkout: `draft_html` is the working copy, versions are the commits, `live_version_id` is HEAD.
- `slug` identifies the page in the editor; `path` is where it is served.
- `title` and `description` are copies of the draft's outline, rewritten on every save so page lists never parse HTML.

```rust
// src/models/page.rs
#[model(hooks)]
pub struct Page {
    pub id: i64,
    pub site_id: i64,
    pub title: String,
    pub description: Option<String>,
    pub slug: String,
    pub path: String,
    pub draft_html: String,
    pub live_version_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub site: BelongsTo<Site>,
    #[belongs_to]
    pub live_version: BelongsTo<Option<PageVersion>>,
    #[has_many]
    pub versions: HasMany<PageVersion>,
    #[has_many]
    pub releases: HasMany<Release>,
    #[belongs_to_many]
    pub forms: BelongsToMany<Form>,
    #[has_many]
    pub enquiries: HasMany<Enquiry>,
}

impl Hooks for Page {
    async fn creating(page: &mut Draft<Self>) -> laravel::Result<()> {
        if page.get(Page::slug).is_none() {
            if let Some(slug) = page.get(Page::title).map(|title| title.slug()) {
                page.set(Page::slug, slug);
            }
        }

        Ok(())
    }
}
```

```rust
// database/migrations/…_create_pages_table.rs
tx.schema().create("pages", |table| {
    table.id();
    table.foreign_id("site_id").constrained().cascade_on_delete();
    table.string("title");
    table.text("description").nullable();
    table.string("slug");
    table.string("path");
    table.long_text("draft_html");
    table.foreign_id("live_version_id").nullable();
    table.timestamps();

    table.unique(["site_id", "slug"]);
    table.unique(["site_id", "path"]);
}).await
```

### 6.8 PageVersion (`page_versions`)

- The version now holds the HTML itself. Today the row keeps only a hash and the content lives at the edge; here the database is complete and the edge can be rebuilt from it.
- `title`, `description` and `forms` are this version's outline, frozen with it. Comparing two neighbouring versions tells you the title changed or a form gained a field, without parsing anything again.
- Who published and when moves to `Release`, so republishing no longer overwrites history.
- A version is the page as served: `html` is the release HTML (after the rewrites in section 8.2) and `hash` covers it, stylesheet link included. An unchanged draft and theme reuse the version; a theme change makes a new one.
- `source_html` (nullable, added later) is the draft the version was rendered from, so the Loft can tell whether the draft has changed since, and a changed part can rebuild the page ([ADR-047](decisions/ADR-047-fill-shared-parts-in-at-publish.md)).

```rust
// src/models/page_version.rs
#[model]
pub struct PageVersion {
    pub id: i64,
    pub page_id: i64,
    pub theme_id: i64,
    pub stylesheet_id: i64,
    pub user_id: Option<i64>,
    pub html: String,
    pub hash: String,
    pub title: String,
    pub description: Option<String>,
    pub forms: Json<Vec<FormDefinition>>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub page: BelongsTo<Page>,
    #[belongs_to]
    pub theme: BelongsTo<Theme>,
    #[belongs_to]
    pub stylesheet: BelongsTo<Stylesheet>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
}
```

```rust
// database/migrations/…_create_page_versions_table.rs
tx.schema().create("page_versions", |table| {
    table.id();
    table.foreign_id("page_id").constrained().cascade_on_delete();
    table.foreign_id("theme_id").constrained().restrict_on_delete();
    table.foreign_id("stylesheet_id").constrained().restrict_on_delete();
    table.foreign_id("user_id").nullable().references("users").null_on_delete();
    table.long_text("html");
    table.string("hash");
    table.string("title");
    table.text("description").nullable();
    table.json("forms");
    table.timestamps();

    table.unique(["page_id", "hash"]);
}).await
```

### 6.9 Release (`releases`)

- New. One row each time a page's live pointer moves: publish, republish or rollback. A NULL version records the page being taken offline.
- This is the page's timeline for the editor, and it replaces both claim tables' bookkeeping and the publish entries in the audit log.
- Versions are never deleted, so `page_version_id` restricts deletes rather than cascading, which would erase history. Deleting a page still cascades through `page_id`.
- `part_release_id` (nullable, added later) names the part release that rebuilt the page, if one did.

```rust
// src/models/release.rs
#[model]
pub struct Release {
    pub id: i64,
    pub page_id: i64,
    pub page_version_id: Option<i64>,
    pub user_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub page: BelongsTo<Page>,
    #[belongs_to]
    pub page_version: BelongsTo<Option<PageVersion>>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
}
```

```rust
// database/migrations/…_create_releases_table.rs
tx.schema().create("releases", |table| {
    table.id();
    table.foreign_id("page_id").constrained().cascade_on_delete();
    table.foreign_id("page_version_id").nullable().constrained().restrict_on_delete();
    table.foreign_id("user_id").nullable().references("users").null_on_delete();
    table.timestamps();

    table.index(["page_id", "created_at"]);
}).await
```

### 6.10 Form (`forms`)

- The live registry that intake checks, refreshed from the outline whenever a page goes live. Each version keeps its own frozen copy for history.
- One row per form name in a site (ADR-029). The `form_page` pivot lists the live pages that declare it, so a footer form can sit on every page. A form with no pivot rows is retired: intake refuses it, and its enquiries stay attached.
- Two live pages may declare the same name only with the same fields. Publish refuses a page that declares it differently (section 8.2).

```rust
// src/models/form.rs
#[model]
pub struct Form {
    pub id: i64,
    pub site_id: i64,
    pub name: String,
    pub fields: Json<Vec<FormField>>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub site: BelongsTo<Site>,
    #[belongs_to_many]
    pub pages: BelongsToMany<Page>,
    #[has_many]
    pub enquiries: HasMany<Enquiry>,
}
```

```rust
// database/migrations/…_create_forms_table.rs
tx.schema().create("forms", |table| {
    table.id();
    table.foreign_id("site_id").constrained().cascade_on_delete();
    table.string("name");
    table.json("fields");
    table.timestamps();

    table.unique(["site_id", "name"]);
}).await
```

```rust
// database/migrations/…_create_form_page_table.rs
tx.schema().create("form_page", |table| {
    table.foreign_id("form_id").constrained().cascade_on_delete();
    table.foreign_id("page_id").constrained().cascade_on_delete();
    table.timestamps();

    table.unique(["form_id", "page_id"]);
}).await
```

`Page` declares the other side as `#[belongs_to_many] pub forms: BelongsToMany<Form>`, in place of the `HasMany<Form>` in section 6.7.

### 6.11 Enquiry (`enquiries`)

- `form_id` is required now, because forms are retired and never deleted.
- The source blob is flattened: the page it came from is a foreign key, so enquiries per page is a plain query.
- `handled_at` and `handled_by_id` put the who and when on the row. `fingerprint` is the dedupe hash under a name that says what it is for.
- It keeps `site_id` even though the form implies it, because the inbox query filters by site first.

```rust
// src/models/enquiry.rs
#[model]
pub struct Enquiry {
    pub id: i64,
    pub site_id: i64,
    pub form_id: i64,
    pub page_id: Option<i64>,
    pub data: Json<HashMap<String, String>>,
    pub referrer: Option<String>,
    pub utm: Json<HashMap<String, String>>,
    pub fingerprint: String,
    pub handled_at: Option<Timestamp>,
    pub handled_by_id: Option<i64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub site: BelongsTo<Site>,
    #[belongs_to]
    pub form: BelongsTo<Form>,
    #[belongs_to]
    pub page: BelongsTo<Option<Page>>,
    #[belongs_to]
    pub handled_by: BelongsTo<Option<User>>,
}
```

```rust
// database/migrations/…_create_enquiries_table.rs
tx.schema().create("enquiries", |table| {
    table.id();
    table.foreign_id("site_id").constrained().cascade_on_delete();
    table.foreign_id("form_id").constrained().cascade_on_delete();
    table.foreign_id("page_id").nullable().constrained().null_on_delete();
    table.json("data");
    table.text("referrer").nullable();
    table.json("utm");
    table.string("fingerprint");
    table.timestamp("handled_at").nullable();
    table.foreign_id("handled_by_id").nullable().references("users").null_on_delete();
    table.timestamps();

    table.index(["site_id", "handled_at", "created_at"]);
    table.index(["site_id", "fingerprint", "created_at"]);
}).await
```

### 6.12 AuditLog (`audit_logs`)

Much smaller in practice. Publishing and enquiry handling record themselves, so this only covers settings: renames, domains, members.

```rust
// src/models/audit_log.rs
#[model]
pub struct AuditLog {
    pub id: i64,
    pub site_id: i64,
    pub user_id: Option<i64>,
    pub action: String,
    pub subject: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub site: BelongsTo<Site>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
}
```

```rust
// database/migrations/…_create_audit_logs_table.rs
tx.schema().create("audit_logs", |table| {
    table.id();
    table.foreign_id("site_id").constrained().cascade_on_delete();
    table.foreign_id("user_id").nullable().references("users").null_on_delete();
    table.string("action");
    table.string("subject");
    table.timestamps();

    table.index(["site_id", "created_at"]);
}).await
```

### 6.13 Live pointers (follow-up migration)

`sites.primary_domain_id` and `pages.live_version_id` point at tables that point back, so the columns are created without constraints and the constraints are added last.

```rust
// database/migrations/…_add_live_pointers.rs
tx.schema().alter("sites", |table| {
    table.foreign(["primary_domain_id"]).references("domains", ["id"]).null_on_delete();
}).await?;

tx.schema().alter("pages", |table| {
    table.foreign(["live_version_id"]).references("page_versions", ["id"]).null_on_delete();
}).await
```

### 6.13.1 Foreign key indexes (follow-up migration)

`foreign_id()` adds no index, so a relationship load or an `ON DELETE` action on an unindexed key scans the child table. Index the keys that are not the first column of another index:

```rust
// database/migrations/…_add_foreign_key_indexes.rs
site_user:     index(["user_id"])
domains:       index(["site_id"])
stylesheets:   index(["theme_id"])
page_versions: index(["stylesheet_id"])
form_page:     index(["page_id"])
enquiries:     index(["form_id", "created_at"]), index(["page_id"])
```

### 6.14 Rules the schema cannot hold on its own

- A site's `primary_domain_id` must reference a verified domain of that same site.
- A page's `live_version_id` must reference a version of that same page.
- Enforce those two in one model method each (the only place that sets each pointer), with tests, not with composite foreign keys.
- The built-in address domain (hostname = site slug + the configured sites domain) is created with the site, verified immediately, and cannot be removed.
- Site slugs: lowercase letters, digits and hyphens, at most 63 characters, not a reserved name such as `www`. See `isSiteSlug` in the existing repo.
- Page paths: `/` or kebab-case segments. See `packages/core/src/paths.ts` and `pages.ts` in the existing repo.
- Slug hooks number a clash when the model is made (`bakery-2`, `about-us-2`), and a slug never changes after that, so a page's can drift from its title. The unique index is the backstop: catch `db::is_unique_violation` on a page's path and report it as a validation error.
- Lowercase hostnames and emails before storing them: SQLite compares text case-sensitively.

## 7. Parsing: the centre of the app

Choosing Rust matters most here. Use the ecosystem instead of writing parsers.

| Job                                            | Crate                      | Why                                                                                                    |
| ---------------------------------------------- | -------------------------- | ------------------------------------------------------------------------------------------------------ |
| Read HTML into an outline                      | `scraper` (on `html5ever`) | Browser-grade parser from the Servo project plus CSS selectors; the tree matches what a browser builds |
| Rewrite HTML at publish (IDs, stylesheet link) | `lol_html`                 | Cloudflare's streaming rewriter, the engine behind Workers' HTMLRewriter                               |
| Parse, check and minify CSS                    | `lightningcss`             | Error recovery collects every problem in one pass                                                      |
| Sanitise against the allowlist                 | `ammonia` (on `html5ever`) | The same parser as the outline, so both see one tree                                                   |
| Compile Tailwind, check classes and themes     | `apps/pipeline` Worker     | No Rust compiler exists; `packages/html` called over HTTP (ADR-039)                                    |
| html-validate's structure rules                | `apps/pipeline` Worker     | Accessibility logic with no Rust equivalent; the same Worker (ADR-039)                                 |

### 7.1 The contract

"Valid HTML" is not something a parser can decide, because browsers accept anything. The app enforces its own contract. A page's HTML must have:

- exactly one `<title>` with non-empty text;
- at most one `<meta name="description">` (optional, but if present it has content; `check.ts` requires one, so this differs on purpose);
- for every `<site-form>`: a `name` attribute matching `FORM_NAME` (lowercase letters, numbers and hyphens), unique within the page, and at least one field with a name;
- field names unique within their form;
- no honeypot field written by hand, and a Turnstile site key on the site when the page has a form.

Fields are `input`, `textarea` and `select` elements inside the `<site-form>`. Inputs of type `submit`, `reset`, `button`, `image` and `hidden` don't count. An input's `kind` is its `type` (default `text`); a `textarea` or `select` uses its tag name. `required` is the attribute's presence, and `max_length` is `maxlength` when it's an integer. `packages/html/src/forms.ts` is the reference, and its tests are the fixtures.

The house rules in `packages/html/src/check.ts` also apply: classes must compile to something in the site's theme (through Tailwind, ADR-039), the page must survive the sanitiser unchanged, and some rules give warnings rather than errors (for example `UTILITY_WARNING_THRESHOLD`).

`src/html/check.rs` ports them as `check_page`. Two parts stay in `packages/html`, run by the pipeline Worker behind the `Pipeline` trait: Tailwind's class check and html-validate's four structure rules (`heading-level`, `empty-heading`, `input-missing-label`, `wcag/h30`). `ammonia` runs as a second opinion once the rules pass: a page it would change is refused (rule `sanitiser`). The honeypot field name is refused on save too, where `packages/html` waits for publish; the site key is still checked at publish. `PageOutline::parse` checks only the outline (title, description, forms). Saves go through `check_draft`, which runs `check_page` and then assigns element IDs to a page that passed. `src/html/css.rs` checks the CSS a page brings (rules `css-syntax`, `css-at-rule`, `css-url` and `css-function`), and `build_release` moves it to the page's stylesheet (ADR-048). The editor's check route calls `check_page` alone. Markup `lol_html` can't read only one way, such as a `<title>` inside a `<select>`, is refused (rule `ambiguous-markup`), because it couldn't be rewritten safely.

IDs and release rewrites use `lol_html`, which changes only the tags it touches. `packages/html` re-serialises the whole page, normalising quotes, entities and self-closing tags. So output matches TypeScript byte for byte only on pages already in that form, such as everything `packages/html` has saved. A hand-formatted page keeps its formatting, and its hash differs from the one TypeScript would give. `packages/html/src/parity.test.ts` writes `apps/server/tests/fixtures/html-parity.json`, and `tests/html_parity.rs` replays it to check sanitise decisions, IDs, issues and release HTML.

### 7.2 One function

`PageOutline::parse(html)` returns the outline or every problem found. Sketch:

```rust
// src/html/outline.rs
use scraper::{Html, Selector};

impl PageOutline {
    pub fn parse(html: &str) -> Result<PageOutline, Vec<Problem>> {
        let document = Html::parse_document(html);
        let mut problems = Vec::new();

        let title = document
            .select(&sel("head > title"))
            .next()
            .map(|el| el.text().collect::<String>().trim().to_owned())
            .unwrap_or_default();
        if title.is_empty() {
            problems.push(Problem::MissingTitle);
        }

        let description = document
            .select(&sel("meta[name=description]"))
            .next()
            .and_then(|el| el.value().attr("content"))
            .map(str::to_owned);

        let forms: Vec<FormDefinition> = document
            .select(&sel("site-form[name]"))
            .map(|form| FormDefinition {
                name: form.value().attr("name").unwrap_or_default().to_owned(),
                fields: form
                    .select(&sel("input[name], textarea[name], select[name]"))
                    .map(field)
                    .collect(),
            })
            .collect();
        for form in &forms {
            if form.fields.is_empty() {
                problems.push(Problem::FormWithoutFields(form.name.clone()));
            }
        }

        if problems.is_empty() {
            Ok(PageOutline { title, description, forms })
        } else {
            Err(problems)
        }
    }
}
```

Requirements:

- Pure function: no database, no I/O. Unit-test it heavily with HTML fixtures, including fixtures copied from the existing repo's tests.
- Returns all problems, not just the first.
- `Problem` variants map to user-facing validation messages on the save and publish requests.
- `kind` in `FormField` is the HTML `type` attribute (stored under the name `kind` because `type` is a Rust keyword).
- Problems carry a severity: errors block, warnings don't.
- Problems carry the line their element starts on, shown as `Line N: message` like `formatIssue` in `packages/html`. html5ever reports lines but not columns, so `src/html/document.rs` wraps scraper's tree sink to record them.

### 7.3 Change tracking

Each version stores its outline (title, description, forms). The history view compares neighbouring versions; nothing extra is stored.

```rust
// src/html/changes.rs
pub enum Change {
    TitleChanged { from: String, to: String },
    DescriptionChanged,
    FormAdded { form: String },
    FormRemoved { form: String },
    FieldAdded { form: String, field: String },
    FieldRemoved { form: String, field: String },
}

impl PageOutline {
    pub fn changes_since(&self, previous: &PageOutline) -> Vec<Change>;
}
```

### 7.4 CSS

- `sites.draft_css` is Tailwind input (`@theme` tokens and `@utility` classes on top of Tailwind's defaults, ADR-018), not plain CSS.
- Check it on save with `check_theme` (`src/html/theme.rs`): the size limit (`MAX_THEME_BYTES`, 100 KB), every CSS syntax error `lightningcss` recovers from, with its line (at-rules it doesn't know, such as `@theme` and `@utility`, are left to Tailwind), then, when the syntax is clean, `packages/html`'s `themeProblem` through the pipeline Worker (ADR-039).
- The MCP tools `get_theme` (any member) and `update_theme` (owners only, as the theme is a site setting, 8.6) read and save it. `update_theme` refuses a theme `check_theme` finds problems with; saving one doesn't recheck the site's pages, which are checked against it when next checked or saved. `get_theme` also returns the component classes (`components`) and `@theme` tokens (`theme_tokens`) that pages can use; `update_theme` returns only those two, not the CSS it was sent.
- `PipelineWorker` (`src/html/pipeline.rs`) implements `Pipeline` by POSTing each request as JSON to the `apps/pipeline` Worker at `HTML_PIPELINE_URL`, with `HTML_PIPELINE_SECRET` as a bearer token (`PipelineWorker::configured()`). The Worker answers with `packages/html/src/pipeline.ts`'s `respond()`. A refused, failed or timed-out request is a server error.
- At publish, `Theme::snapshot(site_id, css)` finds or creates the `themes` row by `(site_id, hash)`. `build_release` compiles the page's CSS through the same Worker, and `Stylesheet::snapshot(theme, css)` finds or creates its `stylesheets` row by `(site_id, hash)`, keeping the first theme that produced it. `tests/html_parity.rs` replays `packages/html`'s CSS and release hashes, and `apps/pipeline`'s tests check the Worker compiles that same CSS.
- `lightningcss` is pinned (`=1.0.0-alpha.72`). It parses themes, and checks and prints the CSS a page brings. It may minify the compiled output, but then the hashes no longer match the TypeScript pipeline's, so only turn it on after cutover.
- The server needs no Node: Tailwind and html-validate run in the Worker. If Tailwind can be compiled in Rust one day, replace `PipelineWorker` (ADR-039).

## 8. Behaviour

### 8.1 Saving a draft

1. Check the submitted HTML: the sanitiser must leave it unchanged, then the outline and house rules run.
2. On errors, return validation errors and save nothing. Warnings come back with the saved draft.
3. Give each body element without one a stable `data-r2c2-id` (ADR-005), so the stored draft carries its IDs.
4. Update `pages.draft_html`, and copy title and description from the outline.

A check route runs steps 1 and 2 and returns the issues and preview HTML without saving, for the editor's live checks.

### 8.2 Publishing a page

1. Check `draft_html` as in section 8.1; any error stops the publish.
2. Find or create the `themes` row for the current `sites.draft_css` by `(site_id, hash)`.
3. Compile the page's CSS (ADR-039) and find or create its `stylesheets` row by `(site_id, hash)`.
4. Produce the release HTML with the rewrites in `packages/html/src/release.ts`: the CSS link, the canonical URL from the primary domain, the elements script and Turnstile when the page has a form. Hash it.
5. Upload the version HTML and the CSS to the edge. These writes are safe to repeat.
6. In one database transaction:
   - find or create the `page_versions` row by `(page_id, hash)`, storing the release HTML, its theme and stylesheet, and the outline;
   - append a `releases` row;
   - set `pages.live_version_id`;
   - refresh the forms registry from the outline (ADR-029): if another live page declares one of this page's form names with different fields, fail the publish with a validation error. Otherwise upsert each form by `(site_id, name)`, attach this page in `form_page`, and detach it from forms it no longer declares;
   - increment `sites.revision`.
7. Dispatch a queued job that pushes the site's routes to the edge and then sets `sites.synced_revision` to the revision it pushed. A job holding an older revision than the current one does nothing; it checks this itself (section 11).

There are no lock or claim tables. The transaction and the unique indexes replace them.

### 8.3 Rollback and unpublish

- **Rollback:** steps 6 and 7 with an existing version. No new version row and no compile, because the version holds its HTML and stylesheet. A version whose `source_html` uses shared parts is rendered again instead, with the parts and theme as they are now.
- **Unpublish:** append a release with `page_version_id = NULL`, clear the pointer, detach the page from its forms (retiring forms no other live page declares), increment the revision.

### 8.4 What the edge holds

Keep today's Worker, KV entries and R2 key layout (`packages/core/src/keys.ts`, `routing.ts`, SPEC.md §5), so the Worker doesn't change. Site IDs are `sites.id` (ADR-028).

| At the edge                                                 | Built from                                                         |
| ----------------------------------------------------------- | ------------------------------------------------------------------ |
| KV `host:<hostname>` → `{ site, status }` or `{ redirect }` | `domains.hostname`, `sites.primary_domain_id`, `sites.launched_at` |
| `sites/<id>/live/<path>/index.html`                         | each page's live version                                           |
| `sites/<id>/versions/<hash>.html`                           | `page_versions.html`                                               |
| `sites/<id>/assets/<hash>.css`                              | `stylesheets.css`                                                  |
| `sites/<id>/404.html`                                       | the site's not-found page, as Convex builds it today               |
| `shared/elements/<hash>.js`                                 | the committed `packages/elements` bundle (ADR-012)                 |

The edge holds no form registry: the Worker forwards enquiries to the backend, which checks the form (section 8.5).

Provide a command that rebuilds a site's edge state from the database alone. Sites where `revision != synced_revision` are the retry list.

Domain behaviour: with a primary domain set, every other verified domain redirects to it; with none, the built-in address serves. A site with `launched_at = NULL` serves the coming-soon response.

A routes manifest (path → hash) in place of the live copies can follow later, as its own change to the Worker.

### 8.5 Enquiry intake

The Worker already does Turnstile, its own rate limits and the size check, then signs the request (SPEC.md §5: `x-r2c2-signature` over timestamp, site, method, path and body hash; `x-r2c2-site`; 60-second window; `R2C2_SIGNING_SECRET`). The intake route lives in `routes/api.rs`, outside CSRF.

1. Verify the signature over the raw body (`request.content()`), and refuse missing, invalid or stale signatures. Rate-limit per site (token bucket, 20 a minute with bursts of 40, as today).
2. Resolve the site and the form by name; refuse forms that no live page declares.
3. Validate the submitted data against the form's fields (required, max_length); ignore undeclared fields.
4. Compute `fingerprint` (hash of form name and sorted fields) and drop duplicates for the same site within 10 minutes.
5. Store the enquiry with `page_id` resolved from the source path when it matches a page, plus referrer and utm. Posts without JavaScript carry no source: `page_id` and `referrer` are NULL and `utm` is an empty map.

6. Queue the notification email to the site's members through the `resend` mailer.

Reference behaviour: `enquiries.ts` and `notifications.ts` in the existing repo.

### 8.6 Access

- Use the framework's authentication with the stock User model.
- Authorisation is by membership: owners manage settings, domains and members; editors edit and publish pages and handle enquiries. Implement as policies. Reference: `access.ts` and `staff.ts` in the existing repo.

### 8.7 Routes (shape, not final)

```rust
route.get("/sites/{site}", sites::show);
route.get("/sites/{site}/pages/{page:slug}", pages::edit);
```

## 9. Build order

Each step ends with passing tests.

1. Scaffold the app; resolve section 11; commit the answers.
2. Migrations, models, factories. Tests: every unique index rejects a duplicate; cascades and null-on-delete behave as specified; slug hooks fill slugs.
3. `PageOutline::parse` and `changes_since`, as a module with no framework dependencies. Fixture tests.
4. Theme checks, the Tailwind compile and the `themes` and `stylesheets` snapshots.
5. Save, publish, rollback, unpublish against the database only, with the edge behind a trait and a fake in tests. Tests: republishing identical HTML reuses the version and appends a release; a form declared differently on another live page fails the publish and changes nothing; the same form on two pages publishes.
6. Real edge client and the sync job. Test the stale-revision skip.
7. Intake and the enquiry inbox, including dedupe.
8. Authentication, memberships, policies.
9. Seed the r2c2 site from `sites/r2c2`. There's nothing to import: the app never launched.

## 10. Definition of done for the schema step

- `migrate` runs clean on an empty SQLite database (SQLite is the only database: dev, tests and production).
- Every model in section 6 compiles with its relationships and can be created through a factory.
- Eager loading works for: site → pages → live version; page → releases → version; site → users with `join.role`; form → enquiries.

## 11. Open questions to resolve first

Resolved on 2026-12-04 against `laravel-rust` 0.2.0 with SQLite. The method: a throwaway crate compiled the models and migrations in section 6 exactly as written (they compile unchanged, and all twelve migrations run), plus runtime tests under `#[laravel::test]` with `refresh_database`. "Docs" means the `docs/` folder shipped in the crate.

1. **A `creating` hook and `create!`:** yes. `#[model(hooks)]` turns off `create!`'s compile-time required-column check for the whole model, and a missing column becomes a runtime error raised before the insert. `create!(Site { name, draft_css })` fills `slug` from the hook (tested). The trade-off is that a hooked model loses compile-time checks on every column. The only hooks are `creating`, `updating` and `deleting`; after-write work uses the `Created`, `Updated` and `Deleted` events.
2. **An enum in a `#[join_row]`:** works. `site.users().attach((&user, joined!(Membership { role: Role::Owner })))`, then `site.load(Site::users)` and `site.users[0].join.role` (tested).
3. **`#[default]` on an enum column:** works. `users.view` reads back as `View::Harbour` (tested). `enumeration` compiles to a `varchar` with a `check` constraint on SQLite.
4. **Nullable foreign keys:** `.nullable().constrained().null_on_delete()` and `.nullable().references("users").null_on_delete()` both chain; put modifiers before `constrained`/`references`. `constrained()` infers the table from the column name (strip `_id`, pluralise), so any key whose name isn't its table (`handled_by_id`, `primary_domain_id`) needs `.references(..)`.
5. **Single-column unique:** `table.unique(["col"])` and `.unique()` on the column both work.
6. **`Option<Json<T>>`:** documented as supported ("any of them may be wrapped in `Option<T>`"), not tested. `Json<Vec<T>>` of plain serde structs works without deriving `db::Json` (tested).
7. **Soft deletes:** the schema has `soft_deletes()`, but models have no soft-delete support. Not needed.
8. **"Skip if a newer revision exists":** not built in. Debounced jobs (`#[job(debounce_for = ..)]`) are time-based, so the sync job compares its revision with `sites.revision` itself and returns early. Retries: `#[job(tries, backoff, timeout)]`. The database queue works on SQLite.
9. **Saving with problems:** the current app answers it. Errors refuse the save, and warnings are returned with a saved draft. Publish is strict.

Also found:

- **Adding a foreign key later (6.13) works on SQLite.** The framework rebuilds the table, keeping rows and indexes. Deleting the primary domain nulls `sites.primary_domain_id` (tested). Cascades from `sites` work (tested). Duplicate slugs and theme hashes raise `db::is_unique_violation` (tested).
- **`db::is_foreign_key_violation` misses SQLite.** A delete blocked by `restrict_on_delete` fails with `FOREIGN KEY constraint failed`, but the helper returns `false` for it (0.2.0). Until that's fixed, treat any error from a delete that a restrict can block as the refusal, and check the row is still there in tests.
- **Ids are `u64`.** The scaffold's `User` and the framework's examples use `u64`, so every `id` and foreign key in the built models is `u64` rather than the `i64` written in section 6. Counters (`revision`, `synced_revision`) stay `i64`.
- **`form_page` has a join row.** `Declaration` (timestamps only) fills the pivot's `created_at` and `updated_at` on `attach`; without one they stay NULL. `Page::forms` and `Form::pages` are `BelongsToMany<_, Declaration>`.
- **SQLite settings:** `DATABASE_URL=sqlite://storage/app/database.sqlite?mode=rwc&journal_mode=wal&synchronous=normal`, with the `database-sqlite` Cargo feature. There are no row locks: use `db::transaction_with_attempts` for writes that can contend. Text comparison is case-sensitive, so lowercase hostnames and emails before storing them.
- **Shared state needs the database cache store:** rate limits, debounced jobs, overlap locks and reset tokens use the cache, which defaults to `memory`. Production sets `CACHE_STORE=database`.
- **The starter:** `laravel new` gives Inertia, React, TypeScript, Tailwind and Vite+, with `npm run check`. Production is one release binary with the migrations embedded, plus a `queue:work` process and a cron entry for the scheduler. Laravel Cloud offers only MySQL and PostgreSQL, so SQLite in production needs a host with a persistent disk.
- **Passwords are bcrypt only.** Better Auth's scrypt hashes can't be verified by the framework. Import needs a custom scrypt check that rehashes to bcrypt on first sign-in, or reset links.
- **Auth:** the session guard and `User` ship, and login and registration routes are the app's own. Policies are `#[policy] impl SitePolicy { pub fn update(user: &User, site: &Site) -> bool }`, called with `user.authorize(SitePolicy::update, &site).await?`; there is no registration step.
- **Mail:** a built-in `resend` mailer (`MAIL_MAILER=resend`, `RESEND_API_KEY`) and queued mail.
- **Edge:** R2 through the `s3` feature (`AWS_ENDPOINT`). KV has no driver, so use the HTTP client against the Cloudflare API.
- **Intake:** `request.content()` gives the raw body bytes for the HMAC check, through the `hmac` and `sha2` crates. Routes in `routes/api.rs` skip CSRF. Rate limits use a token bucket keyed by any string (`rate_limit::attempt(&format!("site:{id}"), Limit::per_minute(20))`).
- **Tailwind outside Node:** no Rust compiler exists, but the app needs Node for its frontend build anyway. Running `packages/html`'s `compileCss` as a Node process from `laravel::process::Process` (JSON over stdin and stdout) gives byte-identical CSS for the r2c2 home page against its real theme (23,365 bytes, hash `2b78f6d986065ac6`) in under a second per call (tested). The same route serves `invalidClasses` and `themeProblem`. Since replaced by a Cloudflare Worker running the same code, with no Node on the server (ADR-039).
- **Installer access:** `laravel new` and `laravel.com` were unreachable from the cloud environment, but the framework crate (`laravel-rust` on crates.io) ships the full docs, and a hand-built app (`lib.rs` with `migrations!` and `configure`, `testing.rs`, `build.rs`) compiles and tests. The scaffold task should still use `laravel new` where it's reachable, to get the Inertia starter.

## 12. What changed from the existing Convex schema

For orientation when reading the old code.

| Existing                                                 | Here                                                                                     | Why                                                                   |
| -------------------------------------------------------- | ---------------------------------------------------------------------------------------- | --------------------------------------------------------------------- |
| `pageClaims`, `appClaims`                                | Removed                                                                                  | Hand-made locks; replaced by one transaction and unique indexes       |
| `pageVersions.forms`, `pageClaims.forms`, `forms.fields` | Version outline + forms registry                                                         | One frozen copy per version for history, one live registry for intake |
| `pageVersions.publishedBy` / `publishedAt`               | `releases`                                                                               | Was overwritten on republish                                          |
| `pageVersions.cssHash`                                   | `themes`                                                                                 | CSS now lives in the database                                         |
| `pageVersions` (hash only)                               | `page_versions.html`                                                                     | Database is complete; edge is rebuildable                             |
| `domains.kind`, `domains.status`                         | `sites.primary_domain_id`, `domains.verified_at`                                         | One primary is structural                                             |
| `sites.status`                                           | `sites.launched_at`                                                                      | Nullable timestamp                                                    |
| `sites.routesVersion`                                    | `revision`, `synced_revision`                                                            | Edge lag is visible                                                   |
| `sites.theme`                                            | `sites.draft_css`                                                                        | Working copy, same idea as `draft_html`                               |
| `enquiries.form`, `source`, `status`, `bodyHash`         | `form_id`, `page_id` + `referrer` + `utm`, `handled_at` + `handled_by_id`, `fingerprint` | Real links, flat columns                                              |
| `memberships`, `preferences`                             | `site_user`, `users.view`                                                                | Pivot with role; one column                                           |
| `auditLog.actor`, `target`, `at`                         | `user_id`, `subject`, `created_at`                                                       | Publishing and handling now record themselves                         |
| `appBuilds`, `sites.kind`                                | Left out                                                                                 | HTML-only scope                                                       |
| Better Auth user IDs (strings)                           | `users.id` foreign keys                                                                  | NULL replaces the string `system`                                     |
