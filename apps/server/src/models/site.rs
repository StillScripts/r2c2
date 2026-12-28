use laravel::auth::{Ability, Access, policy};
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
use crate::html::{Pipeline, ThemeProblem, check_theme};
use crate::jobs::SyncEdge;
use crate::models::{AuditLog, Domain, Enquiry, Form, Membership, Page, Release, Role, Theme, User};

/// Slugs a site can't have, because its address (`<slug>.<SITES_DOMAIN>`, ADR-015) would clash
/// with a hostname of our own. Kept in step with `RESERVED_SLUGS` in `packages/core/src/sites.ts`.
const RESERVED_SLUGS: &[&str] = &[
    "www", "app", "api", "loft", "docs", "admin", "mail", "status", "help", "blog", "cdn", "assets", "domains",
];

/// A slug is one DNS label, so at most 63 characters; `free_slug` leaves room for a number.
const MAX_SLUG_LENGTH: usize = 63;

/// The longest a site's name may be, in characters.
pub const MAX_NAME_LENGTH: usize = 255;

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
    /// Makes a site called `name`, with `owner` as its owner, at its own address. `actor` is who
    /// made it, for the audit log: the owner, or `None` for a console command.
    pub async fn create_for(owner: &User, name: &str, actor: Option<&User>) -> laravel::Result<Self> {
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
            AuditLog::record(site.id, actor, "site.created", name).await?;
            site.ensure_address().await?;
            Site::touch(site.id).await?;

            Ok(site)
        })
        .await
    }

    /// Renames the site, keeping its slug (spec 6.14). Check the name with `valid_name` first.
    pub async fn rename(&mut self, name: &str, actor: Option<&User>) -> laravel::Result<()> {
        let name = Self::valid_name(name).ok_or_else(|| laravel::Error::msg("not a site name"))?;
        if name == self.name {
            return Ok(());
        }
        let subject = format!("{} → {name}", self.name);
        db::transaction(async |_| {
            update!(self { name: name }).await?;
            AuditLog::record(self.id, actor, "site.renamed", subject).await?;
            Ok(())
        })
        .await
    }

    /// `name` trimmed, if it's a site name: 1 to `MAX_NAME_LENGTH` characters.
    pub fn valid_name(name: &str) -> Option<&str> {
        let name = name.trim();
        (!name.is_empty() && name.chars().count() <= MAX_NAME_LENGTH).then_some(name)
    }

    /// `<slug>.<SITES_DOMAIN>`: the hostname that serves the site until it has a primary domain
    /// (ADR-015). Slugs never change, so this is always the same row.
    pub fn address_hostname(&self) -> String {
        format!("{}.{}", self.slug, laravel::config().section::<Sites>().domain)
    }

    /// The hostname of the site's primary domain, which is always verified, if it has one.
    pub async fn primary_hostname(&self) -> laravel::Result<Option<String>> {
        Ok(match self.primary_domain_id {
            Some(id) => Domain::find(id).await?.map(|domain| domain.hostname),
            None => None,
        })
    }

    /// The hostname that serves the site now: its primary domain, or else its address.
    pub async fn served_hostname(&self) -> laravel::Result<String> {
        Ok(self
            .primary_hostname()
            .await?
            .unwrap_or_else(|| self.address_hostname()))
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

    /// `touch`, unless something else went live on the site since `revision`: then nothing happens
    /// and it returns false. Call it before other writes, inside a transaction.
    pub async fn touch_since(site_id: u64, revision: i64) -> laravel::Result<bool> {
        let bumped = Site::query()
            .filter(Site::id.eq(site_id) & Site::revision.eq(revision))
            .increment(Site::revision, 1)
            .await?;
        if bumped == 0 {
            return Ok(false);
        }
        SyncEdge {
            site_id,
            revision: revision + 1,
        }
        .dispatch()
        .await?;
        Ok(true)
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

    /// Makes `css` the site's draft theme, or gives the problems that stop it.
    pub async fn save_theme(
        &mut self,
        css: &str,
        pipeline: &impl Pipeline,
    ) -> laravel::Result<Result<(), Vec<ThemeProblem>>> {
        let problems = check_theme(css, pipeline).await?;
        if !problems.is_empty() {
            return Ok(Err(problems));
        }
        self.update().draft_css(css).await?;
        Ok(Ok(()))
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

    /// The site with `slug` and `user`'s membership of it, if they're one of its members. What
    /// each role may do is `SitePolicy`'s call: use `Site::authorized` to check an ability too.
    pub async fn for_member(user: &User, slug: &str) -> laravel::Result<Option<Joined<Self, Membership>>> {
        user.sites()
            .joined()
            .query(|sites| sites.filter(Site::slug.eq(slug)))
            .first()
            .await
    }

    /// `user`'s role on the site, if they're a member.
    pub async fn role_of(&self, user: &User) -> laravel::Result<Option<Role>> {
        Ok(self
            .users()
            .joined()
            .find(user.id)
            .await?
            .map(|member| member.join.role))
    }

    /// The site with `slug`, if `user` is a member and `ability` allows them.
    pub async fn authorized<M>(
        user: &User,
        slug: &str,
        ability: impl for<'a> Ability<User, &'a Site, M>,
    ) -> laravel::Result<SiteAccess> {
        let Some(site) = Site::for_member(user, slug).await? else {
            return Ok(SiteAccess::NotFound);
        };
        Ok(if ability.check(Some(user), &site.model).await?.allowed() {
            SiteAccess::Allowed(Box::new(site))
        } else {
            SiteAccess::Forbidden
        })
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

/// What each member of a site may do on it (spec 8.6): owners manage settings, domains and
/// members; editors edit and publish pages and handle enquiries. Anyone else is told the site
/// doesn't exist, so a slug never gives away that it does.
pub struct SitePolicy;

#[policy]
impl SitePolicy {
    pub async fn view(user: &User, site: &Site) -> laravel::Result<Access> {
        Self::member(user, site).await
    }

    pub async fn edit_pages(user: &User, site: &Site) -> laravel::Result<Access> {
        Self::member(user, site).await
    }

    pub async fn publish(user: &User, site: &Site) -> laravel::Result<Access> {
        Self::member(user, site).await
    }

    pub async fn handle_enquiries(user: &User, site: &Site) -> laravel::Result<Access> {
        Self::member(user, site).await
    }

    /// Settings: the name, the theme and whether the site is launched.
    pub async fn update(user: &User, site: &Site) -> laravel::Result<Access> {
        Self::owner(user, site).await
    }

    pub async fn manage_members(user: &User, site: &Site) -> laravel::Result<Access> {
        Self::owner(user, site).await
    }

    pub async fn manage_domains(user: &User, site: &Site) -> laravel::Result<Access> {
        Self::owner(user, site).await
    }

    pub async fn delete_media(user: &User, site: &Site) -> laravel::Result<Access> {
        Self::owner(user, site).await
    }
}

impl SitePolicy {
    async fn member(user: &User, site: &Site) -> laravel::Result<Access> {
        Ok(match site.role_of(user).await? {
            Some(_) => Access::allow(),
            None => Access::deny_as_not_found(),
        })
    }

    async fn owner(user: &User, site: &Site) -> laravel::Result<Access> {
        Ok(match site.role_of(user).await? {
            Some(Role::Owner) => Access::allow(),
            Some(Role::Editor) => Access::deny("Only the site's owners can do that."),
            None => Access::deny_as_not_found(),
        })
    }
}

/// A site looked up for a user and checked against one of `SitePolicy`'s abilities.
pub enum SiteAccess {
    /// The site, with the user's membership of it.
    Allowed(Box<Joined<Site, Membership>>),
    /// They aren't a member, or there's no such site: the two look the same.
    NotFound,
    /// They're a member, but their role doesn't allow it.
    Forbidden,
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
