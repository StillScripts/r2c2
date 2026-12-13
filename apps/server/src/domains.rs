//! Client domains (docs/plans/support-client-custom-domains.md): a site's own hostnames beside its
//! address (ADR-015), each a Cloudflare for SaaS custom hostname on the sites domain's zone. The
//! owner points a CNAME at `domains.<SITES_DOMAIN>`, `check_pending` verifies the domain once
//! Cloudflare has issued its certificate, and the owner chooses when it becomes primary.

use laravel::db;
use laravel::http::client::{self, PendingRequest};
use laravel::model::create;
use laravel::prelude::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::config::services::{CloudflareEdge, Sites};
use crate::jobs::{ForgetHostname, SyncTurnstile};
use crate::models::{AuditLog, Domain, Site, User};

/// A pending domain is checked every minute for its first week, then hourly.
const CHECK_HOURLY_AFTER_DAYS: i64 = 7;

/// Why a domain wasn't added, removed or made primary: a message for the owner.
#[derive(Debug, thiserror::Error)]
pub enum DomainError {
    #[error("That isn't a domain name. Give one like www.example.com, without https:// or a path.")]
    NotAHostname,
    #[error("Domains under {0} are Lofty's own. Give a domain you own, like www.example.com.")]
    SitesDomain(String),
    #[error("The site already has that domain.")]
    AlreadyAdded,
    #[error("Another site already has that domain.")]
    Taken,
    #[error("Cloudflare wouldn't take the domain: {0}")]
    Refused(String),
    #[error("The site has no domain {0}.")]
    NoSuchDomain(String),
    #[error("{0} isn't verified yet. It can become the primary domain once its DNS record works.")]
    NotVerified(String),
    #[error("A site's own address can't be removed.")]
    Address,
}

/// What a domain does for its site.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum DomainState {
    /// Serves the site.
    Primary,
    /// Verified, and sends visitors to the primary domain.
    Redirect,
    /// Waiting for its DNS record and certificate.
    Pending,
}

/// The DNS record a client domain needs.
#[derive(Debug, Serialize, JsonSchema)]
pub struct DnsRecord {
    /// Always CNAME.
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub name: String,
    pub target: String,
}

/// A site's domain, as the Loft and MCP show it.
#[derive(Debug, Serialize, JsonSchema)]
pub struct DomainSummary {
    pub hostname: String,
    pub state: DomainState,
    /// Whether this is the site's own address, which it keeps for life.
    pub address: bool,
    /// The record that points the domain at Lofty: none for the address.
    pub dns: Option<DnsRecord>,
    /// Why it's still pending, in Cloudflare's words.
    pub problem: Option<String>,
}

impl DomainSummary {
    pub fn of(domain: &Domain, site: &Site) -> Self {
        let address = domain.hostname == site.address_hostname();
        let state = if domain.verified_at.is_none() {
            DomainState::Pending
        } else if Some(domain.id) == site.primary_domain_id || (address && site.primary_domain_id.is_none()) {
            DomainState::Primary
        } else {
            DomainState::Redirect
        };

        Self {
            hostname: domain.hostname.clone(),
            state,
            address,
            dns: (!address).then(|| DnsRecord {
                kind: "CNAME",
                name: domain.hostname.clone(),
                target: dns_target(),
            }),
            problem: domain.problem.clone(),
        }
    }
}

/// Where client domains point their CNAME: the zone's fallback origin.
pub fn dns_target() -> String {
    format!("domains.{}", sites_domain())
}

fn sites_domain() -> String {
    laravel::config().section::<Sites>().domain.clone()
}

/// `input` as a lowercase ASCII hostname, if it names one a client could own: no scheme, path,
/// port or trailing dot, Unicode names in punycode, and not an IP address or a bare public suffix
/// like `co.uk`.
pub fn parse_hostname(input: &str) -> Option<String> {
    let input = input.trim();
    let input = input.split_once("://").map_or(input, |(_, rest)| rest);
    let host = input.split(['/', '?', '#']).next()?;
    if host.contains(['@', ':']) {
        return None;
    }
    let host = host.strip_suffix('.').unwrap_or(host);
    let ascii = idna::domain_to_ascii(host).ok()?;

    let labels: Vec<&str> = ascii.split('.').collect();
    let valid = ascii.len() <= 253
        && labels.len() >= 2
        && labels.iter().all(|label| is_label(label))
        && !labels.last()?.bytes().all(|byte| byte.is_ascii_digit());
    (valid && psl::domain_str(&ascii).is_some()).then_some(ascii)
}

fn is_label(label: &str) -> bool {
    (1..=63).contains(&label.len())
        && label.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        && !label.starts_with('-')
        && !label.ends_with('-')
}

/// The part of `hostname` someone registers, such as `example.co.uk` for `www.example.co.uk`.
pub fn registrable_domain(hostname: &str) -> Option<&str> {
    psl::domain_str(hostname)
}

/// Whether `hostname` is the sites domain or under it, so belongs to Lofty (ADR-015).
fn is_sites_domain(hostname: &str) -> bool {
    let sites = sites_domain();
    hostname == sites || hostname.strip_suffix(&sites).is_some_and(|rest| rest.ends_with('.'))
}

impl Site {
    /// Adds `input` as one of the site's domains, unverified, and registers it with Cloudflare.
    pub async fn add_domain(&self, input: &str, actor: Option<&User>) -> laravel::Result<Result<Domain, DomainError>> {
        let Some(hostname) = parse_hostname(input) else {
            return Ok(Err(DomainError::NotAHostname));
        };
        if is_sites_domain(&hostname) {
            return Ok(Err(DomainError::SitesDomain(sites_domain())));
        }
        if let Some(domain) = Domain::first_where(Domain::hostname.eq(&hostname)).await? {
            return Ok(Err(if domain.site_id == self.id {
                DomainError::AlreadyAdded
            } else {
                DomainError::Taken
            }));
        }

        let cloudflare = CustomHostnames::configured();
        let custom = match &cloudflare {
            Some(cloudflare) => match cloudflare.create(&hostname).await? {
                Ok(custom) => Some(custom),
                Err(reason) => return Ok(Err(DomainError::Refused(reason))),
            },
            None => None,
        };

        let added = db::transaction(async |_| {
            let domain = create!(Domain {
                site_id: self.id,
                hostname: &hostname,
                cloudflare_id: custom.as_ref().map(|custom| custom.id.clone()),
                status: custom.as_ref().map(CustomHostname::status),
                problem: custom.as_ref().and_then(CustomHostname::problem),
                ..
            })
            .await?;
            AuditLog::record(self.id, actor, "domain.added", &hostname).await?;
            Ok(domain)
        })
        .await;

        match added {
            Ok(domain) => Ok(Ok(domain)),
            Err(error) => {
                if let (Some(cloudflare), Some(custom)) = (&cloudflare, &custom) {
                    cloudflare.delete(&custom.id).await?;
                }
                if db::is_unique_violation(&error) {
                    Ok(Err(DomainError::Taken))
                } else {
                    Err(error)
                }
            }
        }
    }

    /// Takes `input` off the site. Removing the primary domain puts the site back on its address.
    pub async fn remove_domain(&self, input: &str, actor: Option<&User>) -> laravel::Result<Result<(), DomainError>> {
        let domain = match self.domain(input).await? {
            Ok(domain) => domain,
            Err(error) => return Ok(Err(error)),
        };
        if domain.hostname == self.address_hostname() {
            return Ok(Err(DomainError::Address));
        }

        // Cloudflare first, so a failure leaves the domain listed and the owner can try again.
        if let (Some(cloudflare), Some(id)) = (CustomHostnames::configured(), &domain.cloudflare_id) {
            cloudflare.delete(id).await?;
        }

        let verified = domain.verified_at.is_some();
        let hostname = domain.hostname.clone();
        db::transaction(async |_| {
            // `primary_domain_id` is nulled on delete, so a removed primary falls back to the address.
            domain.delete().await?;
            AuditLog::record(self.id, actor, "domain.removed", &hostname).await?;
            // The sync only rewrites the hostnames the site still has, so this one's route goes by hand.
            ForgetHostname {
                site_id: self.id,
                hostname: hostname.clone(),
            }
            .dispatch()
            .await?;
            if verified {
                SyncTurnstile {
                    removed: registrable_domain(&hostname).map(str::to_owned),
                }
                .dispatch()
                .await?;
            }
            Site::touch(self.id).await
        })
        .await?;

        Ok(Ok(()))
    }

    /// Serves the site from `input`, one of its verified domains; its address puts it back there.
    pub async fn make_primary(
        &mut self,
        input: &str,
        actor: Option<&User>,
    ) -> laravel::Result<Result<(), DomainError>> {
        let domain = match self.domain(input).await? {
            Ok(domain) => domain,
            Err(error) => return Ok(Err(error)),
        };
        if domain.verified_at.is_none() {
            return Ok(Err(DomainError::NotVerified(domain.hostname)));
        }

        let primary = (domain.hostname != self.address_hostname()).then_some(&domain);
        db::transaction(async |_| {
            self.set_primary_domain(primary).await?;
            AuditLog::record(self.id, actor, "domain.primary", &domain.hostname).await?;
            Ok(())
        })
        .await?;

        Ok(Ok(()))
    }

    /// The site's domains, address first, then by hostname.
    pub async fn domain_summaries(&self) -> laravel::Result<Vec<DomainSummary>> {
        let address = self.address_hostname();
        let mut domains = self.domains().get().await?;
        domains.sort_by_key(|domain| (domain.hostname != address, domain.hostname.clone()));
        Ok(domains.iter().map(|domain| DomainSummary::of(domain, self)).collect())
    }

    async fn domain(&self, input: &str) -> laravel::Result<Result<Domain, DomainError>> {
        let hostname = parse_hostname(input).unwrap_or_else(|| input.trim().to_owned());
        Ok(
            Domain::first_where(Domain::site_id.eq(self.id) & Domain::hostname.eq(&hostname))
                .await?
                .ok_or(DomainError::NoSuchDomain(hostname)),
        )
    }
}

impl Domain {
    /// Marks the domain verified, if it's still pending, and pushes the change to the edge and to
    /// Turnstile. False if it was already verified or is gone.
    pub async fn verify(&self) -> laravel::Result<bool> {
        let verified = db::transaction(async |_| {
            let pending = Domain::query()
                .filter(Domain::id.eq(self.id) & Domain::verified_at.is_null())
                .exists()
                .await?;
            if !pending {
                return Ok(false);
            }
            Domain::query()
                .filter(Domain::id.eq(self.id))
                .update()
                .verified_at(laravel::now())
                .problem(None::<String>)
                .await?;
            SyncTurnstile { removed: None }.dispatch().await?;
            Site::touch(self.site_id).await?;
            Ok(true)
        })
        .await?;

        Ok(verified)
    }
}

/// Asks Cloudflare about each pending client domain, and verifies the ones whose hostname and
/// certificate are active. Scheduled every minute.
pub async fn check_pending() -> laravel::Result<()> {
    let Some(cloudflare) = CustomHostnames::configured() else {
        return Ok(());
    };
    let pending = Domain::query()
        .filter(Domain::verified_at.is_null() & Domain::cloudflare_id.is_not_null())
        .get()
        .await?;

    for domain in pending.iter().filter(|domain| is_due(domain)) {
        if let Err(error) = check(&cloudflare, domain).await {
            tracing::warn!(%error, hostname = domain.hostname, "couldn't check a client domain");
        }
    }

    Ok(())
}

fn is_due(domain: &Domain) -> bool {
    let young = !domain.created_at.plus(CHECK_HOURLY_AFTER_DAYS.days()).is_past();
    young
        || domain
            .checked_at
            .is_none_or(|checked| checked.plus(1.hours()).is_past())
}

async fn check(cloudflare: &CustomHostnames, domain: &Domain) -> laravel::Result<()> {
    let Some(id) = &domain.cloudflare_id else {
        return Ok(());
    };
    let custom = cloudflare.get(id).await?;
    Domain::query()
        .filter(Domain::id.eq(domain.id) & Domain::verified_at.is_null())
        .update()
        .status(custom.status())
        .problem(custom.problem())
        .checked_at(laravel::now())
        .await?;
    if custom.is_active() {
        domain.verify().await?;
    }
    Ok(())
}

/// Cloudflare for SaaS custom hostnames on the sites domain's zone.
struct CustomHostnames {
    api: PendingRequest,
}

/// A custom hostname, as Cloudflare describes it.
#[derive(Debug, Deserialize)]
struct CustomHostname {
    id: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    ssl: Certificate,
    #[serde(default)]
    verification_errors: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
struct Certificate {
    #[serde(default)]
    status: String,
    #[serde(default)]
    validation_errors: Vec<Message>,
}

#[derive(Debug, Deserialize)]
struct Message {
    message: String,
}

/// Cloudflare's API envelope.
#[derive(Debug, Deserialize)]
struct Reply<T> {
    #[serde(default)]
    success: bool,
    result: Option<T>,
    #[serde(default)]
    errors: Vec<Message>,
}

impl CustomHostname {
    fn is_active(&self) -> bool {
        self.status == "active" && self.ssl.status == "active"
    }

    fn status(&self) -> String {
        format!("{}, certificate {}", self.status, self.ssl.status)
    }

    fn problem(&self) -> Option<String> {
        let problems: Vec<&str> = self
            .verification_errors
            .iter()
            .map(String::as_str)
            .chain(self.ssl.validation_errors.iter().map(|error| error.message.as_str()))
            .collect();
        (!problems.is_empty()).then(|| problems.join(" "))
    }
}

impl CustomHostnames {
    /// The API, or `None` without a zone or token, as in development and tests.
    fn configured() -> Option<Self> {
        let app = laravel::config();
        let config = app.section::<CloudflareEdge>();
        let set = |value: &Option<String>| value.as_deref().filter(|value| !value.is_empty()).map(str::to_owned);
        let zone = set(&config.zone_id)?;
        let api = client::base_url(format!("https://api.cloudflare.com/client/v4/zones/{zone}"))
            .token(set(&config.api_token)?)
            .accept_json();

        Some(Self { api })
    }

    /// Registers `hostname`, validated over HTTP once its CNAME reaches us. `Err` holds Cloudflare's
    /// reason when it refuses the hostname itself.
    async fn create(&self, hostname: &str) -> laravel::Result<Result<CustomHostname, String>> {
        let response = self
            .api
            .post("/custom_hostnames")
            .json(json!({ "hostname": hostname, "ssl": { "method": "http", "type": "dv" } }))
            .await?;
        let status = response.status();
        let reply: Reply<CustomHostname> = response.json()?;
        match reply.result {
            Some(custom) if status.is_success() && reply.success => Ok(Ok(custom)),
            _ if status.is_client_error() => Ok(Err(messages(&reply.errors))),
            _ => Err(laravel::Error::msg(format!(
                "Cloudflare custom hostname create failed with {status}: {}",
                messages(&reply.errors)
            ))),
        }
    }

    async fn get(&self, id: &str) -> laravel::Result<CustomHostname> {
        let response = self.api.get(format!("/custom_hostnames/{id}")).await?;
        let status = response.status();
        let reply: Reply<CustomHostname> = response.json()?;
        match reply.result {
            Some(custom) if status.is_success() && reply.success => Ok(custom),
            _ => Err(laravel::Error::msg(format!(
                "Cloudflare custom hostname read failed with {status}: {}",
                messages(&reply.errors)
            ))),
        }
    }

    /// Deletes the custom hostname. One that's already gone counts as deleted.
    async fn delete(&self, id: &str) -> laravel::Result<()> {
        let response = self.api.delete(format!("/custom_hostnames/{id}")).await?;
        if response.status() == 404 {
            return Ok(());
        }
        response.ensure_successful()?;
        Ok(())
    }
}

fn messages(errors: &[Message]) -> String {
    let messages: Vec<&str> = errors.iter().map(|error| error.message.as_str()).collect();
    messages.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_what_owners_type() {
        for (input, hostname) in [
            ("www.example.com", "www.example.com"),
            ("  WWW.Example.COM. ", "www.example.com"),
            ("https://example.com/about?x=1", "example.com"),
            ("shop.example.co.uk", "shop.example.co.uk"),
            ("café.example", "xn--caf-dma.example"),
            ("shop.r2c2.test", "shop.r2c2.test"),
        ] {
            assert_eq!(parse_hostname(input).as_deref(), Some(hostname), "{input}");
        }
    }

    #[test]
    fn refuses_what_isnt_a_client_hostname() {
        for input in [
            "",
            "localhost",
            "co.uk",
            "com",
            "192.168.0.1",
            "example.com:8080",
            "user@example.com",
            "-bad.example.com",
            "under_score.example.com",
            "a..example.com",
        ] {
            assert_eq!(parse_hostname(input), None, "{input}");
        }
    }

    #[test]
    fn finds_the_registrable_domain() {
        assert_eq!(registrable_domain("www.r2c2.site"), Some("r2c2.site"));
        assert_eq!(registrable_domain("r2c2.site"), Some("r2c2.site"));
        assert_eq!(registrable_domain("shop.example.co.uk"), Some("example.co.uk"));
    }
}
