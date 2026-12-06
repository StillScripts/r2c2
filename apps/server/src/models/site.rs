use laravel::db;
use laravel::model::{
    BelongsTo, BelongsToMany, Draft, Faker, HasMany, HasManyThrough, Hooks, IntoCreate, Joined, create, factory,
    joined, model, update,
};
use laravel::str::Str;
use laravel::time::Timestamp;
use schemars::JsonSchema;
use serde::Serialize;

use crate::config::services::Sites;
use crate::jobs::SyncEdge;
use crate::models::{AuditLog, Domain, Enquiry, Form, Membership, Page, Release, Role, Theme, User};

/// Slugs a site can't have, because its address (`<slug>.<SITES_DOMAIN>`, ADR-015) would clash
/// with a hostname of our own. Kept in step with `RESERVED_SLUGS` in `packages/core/src/sites.ts`.
const RESERVED_SLUGS: &[&str] = &[
    "www", "app", "api", "loft", "docs", "admin", "mail", "status", "help", "blog", "cdn", "assets",
];

/// A slug is one DNS label, so at most 63 characters; `free_slug` leaves room for a number.
const MAX_SLUG_LENGTH: usize = 63;

#[model(hooks, route_key = "slug")]
pub struct Site {
    pub id: u64,
    pub name: String,
    pub slug: String,
    pub draft_css: String,
    pub primary_domain_id: Option<u64>,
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
        if site.get(Site::slug).is_none()
            && let Some(name) = site.get(Site::name).cloned()
        {
            site.set(Site::slug, Self::free_slug(&name).await?);
        }

        Ok(())
    }
}

impl Site {
    /// Makes a site called `name`, with `owner` as its owner, at its own address.
    pub async fn create_for(owner: &User, name: &str) -> laravel::Result<Self> {
        db::transaction(async |_| {
            let site = create!(Site {
                name: name,
                draft_css: "",
            })
            .await?;
            owner
                .sites()
                .attach((&site, joined!(Membership { role: Role::Owner })))
                .await?;
            site.ensure_address().await?;
            Site::touch(site.id).await?;

            Ok(site)
        })
        .await
    }

    /// `<slug>.<SITES_DOMAIN>`: the hostname that serves the site until it has a primary domain
    /// (ADR-015). Slugs never change, so this is always the same row.
    pub fn address_hostname(&self) -> String {
        format!("{}.{}", self.slug, laravel::config().section::<Sites>().domain)
    }

    /// Creates the site's address domain, verified, if it has none: sites made before addresses
    /// existed lack one, so every sync calls this.
    pub async fn ensure_address(&self) -> laravel::Result<Domain> {
        Domain::first_or_create(
            Domain::hostname.eq(self.address_hostname()),
            create!(Domain {
                site_id: self.id,
                verified_at: laravel::now(),
                ..
            }),
        )
        .await
    }

    /// Marks that what the edge serves for the site changed, and queues the sync that pushes it
    /// (ADR-038). Inside a transaction, the sync is queued when it commits.
    pub async fn touch(site_id: u64) -> laravel::Result<()> {
        let revision = Site::bump_revision(site_id).await?;
        SyncEdge { site_id, revision }.dispatch().await?;
        Ok(())
    }

    /// Marks the site changed and syncs it to the edge now, in this process; returns the revision.
    pub async fn sync_now(site_id: u64) -> laravel::Result<i64> {
        let revision = Site::bump_revision(site_id).await?;
        SyncEdge { site_id, revision }.dispatch_sync().await?;
        Ok(revision)
    }

    /// Increments the site's revision without queuing a sync, and returns the new one.
    pub async fn bump_revision(site_id: u64) -> laravel::Result<i64> {
        Site::query()
            .filter(Site::id.eq(site_id))
            .increment(Site::revision, 1)
            .await?;
        Ok(Site::find_or_fail(site_id).await?.revision)
    }

    /// Takes the site out of coming soon, or puts it back.
    pub async fn launch(&mut self, launched: bool) -> laravel::Result<()> {
        if launched == self.launched_at.is_some() {
            return Ok(());
        }
        update!(self {
            launched_at: launched.then(Timestamp::now)
        })
        .await?;
        Site::touch(self.id).await?;
        Ok(())
    }

    /// The site with `slug` and `user`'s membership of it, if they're one of its members. Owners
    /// and editors both work on pages; only owners change settings such as the theme (spec 8.6).
    pub async fn for_member(user: &User, slug: &str) -> laravel::Result<Option<Joined<Self, Membership>>> {
        user.sites()
            .joined()
            .query(|sites| sites.filter(Site::slug.eq(slug)))
            .first()
            .await
    }

    /// The slug for `name`: a DNS label, numbered (`bakery-2`) when another site, or one of our
    /// own hostnames, already has it.
    async fn free_slug(name: &str) -> laravel::Result<String> {
        let mut base: String = name.ascii().slug().chars().take(MAX_SLUG_LENGTH - 4).collect();
        base.truncate(base.trim_end_matches('-').len());
        if base.is_empty() {
            base = "site".into();
        }

        let mut slug = base.clone();
        for number in 2.. {
            let taken =
                RESERVED_SLUGS.contains(&slug.as_str()) || Site::query().filter(Site::slug.eq(&slug)).exists().await?;
            if !taken {
                break;
            }
            slug = format!("{base}-{number}");
        }

        Ok(slug)
    }

    /// The only place that sets `primary_domain_id`: refuses a domain that is unverified or on another site.
    pub async fn set_primary_domain(&mut self, domain: Option<&Domain>) -> laravel::Result<()> {
        if let Some(domain) = domain {
            if domain.site_id != self.id {
                return Err(laravel::Error::msg("the primary domain must belong to the site"));
            }
            if domain.verified_at.is_none() {
                return Err(laravel::Error::msg("the primary domain must be verified"));
            }
        }

        update!(self {
            primary_domain_id: domain.map(|domain| domain.id)
        })
        .await?;
        Site::touch(self.id).await
    }
}

/// A site someone belongs to, with their role on it: what Home and the MCP server list.
#[derive(Serialize, JsonSchema)]
pub struct SiteSummary {
    pub name: String,
    pub slug: String,
    #[schemars(with = "String")]
    pub role: Role,
}

impl SiteSummary {
    /// Every site `user` belongs to, by name.
    pub async fn all_for(user: &User) -> laravel::Result<Vec<Self>> {
        let sites = user
            .sites()
            .joined()
            .query(|sites| sites.order_by(Site::name))
            .get()
            .await?;

        Ok(sites.iter().map(Self::from).collect())
    }
}

impl From<&Joined<Site, Membership>> for SiteSummary {
    fn from(site: &Joined<Site, Membership>) -> Self {
        Self {
            name: site.name.clone(),
            slug: site.slug.clone(),
            role: site.join.role,
        }
    }
}

#[factory(Site)]
pub struct SiteFactory;

impl SiteFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Site> {
        create!(Site {
            name: fake.unique().company(),
            draft_css: "",
        })
    }
}
