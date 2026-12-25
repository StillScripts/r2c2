//! Client domains (docs/plans/support-client-custom-domains.md): a site's own hostnames beside its
//! address (ADR-015), each a Cloudflare for SaaS custom hostname on the sites domain's zone. The
//! owner points a CNAME at `domains.<SITES_DOMAIN>`, `check_pending` verifies the domain once
//! Cloudflare has issued its certificate, and the owner chooses when it becomes primary.
//!
//! A root domain such as `example.com` can't have a CNAME, and Cloudflare only gives fixed IPs to
//! custom hostnames on Enterprise, so a root domain is never a custom hostname (ADR-045). Its owner
//! points an A record at `ROOT_DOMAIN_IP`, the VM, where Caddy gets it a certificate and Lofty
//! redirects it to the site's primary domain. A root domain is only ever a redirect.

use laravel::db;
use laravel::http::client::{self, PendingRequest};
use laravel::model::create;
use laravel::prelude::*;
use schemars::JsonSchema;
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::config::services::{CloudflareEdge, Sites};
use crate::edge::{CloudflareMessage, CloudflareReply, cloudflare_api, cloudflare_result, setting};
use crate::jobs::{ForgetHostname, SyncTurnstile};
use crate::models::{AuditLog, Domain, Site, User};

const CHECK_HOURLY_AFTER_DAYS: i64 = 7;

/// The path Lofty answers on a root domain with the domain's own name, so a check can tell the
/// request reached this server through a working certificate.
pub const PROBE_PATH: &str = "/.well-known/lofty-domain";

/// After a root domain's HTTPS check fails, the next waits this long, so a broken domain can't
/// exhaust Let's Encrypt's failed-validation limit.
const PROBE_BACKOFF_MINUTES: i64 = 10;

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
    #[error(
        "{0} is a root domain, which Lofty can only redirect to the site's primary domain. To use it, add \
         www.{0} too and make that the primary domain."
    )]
    RootRedirectOnly(String),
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
    /// Waiting for its DNS record and certificate. A pending root domain already redirects.
    Pending,
}

/// A DNS record a client domain needs.
#[derive(Debug, Serialize, JsonSchema)]
pub struct DnsRecord {
    /// CNAME, or A for a root domain.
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
    /// Whether it's a root domain like example.com, which only ever redirects (ADR-045).
    pub root: bool,
    /// The records that point the domain at Lofty: none for the address.
    pub dns: Vec<DnsRecord>,
    /// Where visitors to it go, as a URL: the primary domain, until `set_primary_domain` makes this one
    /// primary. None while it serves the site, or while it can't be reached yet.
    pub redirects_to: Option<String>,
    /// Why it's still pending.
    pub problem: Option<String>,
}

impl DomainSummary {
    /// `domain`'s summary, where `primary` is the hostname the site is served from.
    pub fn of(domain: &Domain, site: &Site, primary: &str) -> Self {
        let address = domain.hostname == site.address_hostname();
        let state = if domain.verified_at.is_none() {
            DomainState::Pending
        } else if Some(domain.id) == site.primary_domain_id || (address && site.primary_domain_id.is_none()) {
            DomainState::Primary
        } else {
            DomainState::Redirect
        };

        let root = !address && is_root_domain(&domain.hostname);
        let redirects = state == DomainState::Redirect || (state == DomainState::Pending && root);

        Self {
            hostname: domain.hostname.clone(),
            state,
            address,
            root,
            dns: if address {
                Vec::new()
            } else {
                dns_records(&domain.hostname)
            },
            redirects_to: redirects.then(|| format!("https://{primary}")),
            problem: domain.problem.clone(),
        }
    }
}

/// The records an owner adds for `hostname`: an A record to the VM for a root domain (none when
/// `ROOT_DOMAIN_IP` is unset), a CNAME to the fallback origin for any other.
pub fn dns_records(hostname: &str) -> Vec<DnsRecord> {
    let (kind, target) = if is_root_domain(hostname) {
        match root_ip() {
            Some(ip) => ("A", ip),
            None => return Vec::new(),
        }
    } else {
        ("CNAME", dns_target())
    };
    vec![DnsRecord {
        kind,
        name: hostname.to_owned(),
        target,
    }]
}

/// The VM's IPv4 address that root domains point at, if this server has one.
pub fn root_ip() -> Option<String> {
    setting(&laravel::config().section::<Sites>().root_ip)
}

/// Whether `hostname` is a root domain, the part someone registers, such as `example.com` or
/// `example.co.uk`.
pub fn is_root_domain(hostname: &str) -> bool {
    registrable_domain(hostname) == Some(hostname)
}

/// The root domain a site has at `host`, pending or verified: the hosts that reach this server
/// through Caddy rather than the edge.
pub async fn root_domain(host: &str) -> laravel::Result<Option<Domain>> {
    let host = host.to_ascii_lowercase();
    if !is_root_domain(&host) || is_sites_domain(&host) {
        return Ok(None);
    }
    Domain::first_where(Domain::hostname.eq(&host)).await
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
pub fn is_sites_domain(hostname: &str) -> bool {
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

        let cloudflare = if is_root_domain(&hostname) {
            None
        } else {
            CustomHostnames::configured()
        };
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
                SyncTurnstile.dispatch().await?;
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
        if is_root_domain(&domain.hostname) {
            return Ok(Err(DomainError::RootRedirectOnly(domain.hostname)));
        }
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

    /// The site's domains, address first, then by hostname, where `primary` is the hostname it's
    /// served from.
    pub async fn domain_summaries(&self, primary: &str) -> laravel::Result<Vec<DomainSummary>> {
        let address = self.address_hostname();
        let mut domains = self.domains().get().await?;
        domains.sort_by_key(|domain| (domain.hostname != address, domain.hostname.clone()));
        Ok(domains
            .iter()
            .map(|domain| DomainSummary::of(domain, self, primary))
            .collect())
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
    /// Saves what a check found, while the domain is still pending.
    async fn record_check(&self, problem: Option<String>) -> laravel::Result<()> {
        Domain::query()
            .filter(Domain::id.eq(self.id) & Domain::verified_at.is_null())
            .update()
            .problem(problem)
            .checked_at(laravel::now())
            .await?;
        Ok(())
    }

    /// Marks the domain verified, if it's still pending, and pushes the change to the edge and to
    /// Turnstile. False if it was already verified or is gone.
    pub async fn verify(&self) -> laravel::Result<bool> {
        db::transaction(async |_| {
            let verified = Domain::query()
                .filter(Domain::id.eq(self.id) & Domain::verified_at.is_null())
                .update()
                .verified_at(laravel::now())
                .problem(None::<String>)
                .await?
                > 0;
            if verified {
                SyncTurnstile.dispatch().await?;
                Site::touch(self.site_id).await?;
            }
            Ok(verified)
        })
        .await
    }
}

/// Checks each pending client domain that's due: asks Cloudflare about a custom hostname, and
/// checks a root domain's DNS and HTTPS directly. Verifies the ones that work. Scheduled every
/// minute: a domain is checked every minute for its first week, then hourly.
pub async fn check_pending() -> laravel::Result<()> {
    let cloudflare = CustomHostnames::configured();
    let root_ip = root_ip();
    if cloudflare.is_none() && root_ip.is_none() {
        return Ok(());
    }
    let now = laravel::now();
    let due = Domain::created_at.gt(now.minus(CHECK_HOURLY_AFTER_DAYS.days()))
        | Domain::checked_at.is_null()
        | Domain::checked_at.lt(now.minus(1.hours()));
    let pending = Domain::query()
        .filter(Domain::verified_at.is_null() & due)
        .get()
        .await?;

    for domain in &pending {
        let checked = if is_root_domain(&domain.hostname) {
            match &root_ip {
                Some(ip) => check_root(domain, ip).await,
                None => continue,
            }
        } else {
            match (&cloudflare, &domain.cloudflare_id) {
                (Some(cloudflare), Some(id)) => check(cloudflare, domain, id).await,
                _ => continue,
            }
        };
        if let Err(error) = checked {
            tracing::warn!(%error, hostname = domain.hostname, "couldn't check a client domain");
        }
    }

    Ok(())
}

async fn check(cloudflare: &CustomHostnames, domain: &Domain, id: &str) -> laravel::Result<()> {
    let custom = cloudflare.get(id).await?;
    domain.record_check(custom.problem()).await?;
    if custom.is_active() {
        domain.verify().await?;
    }
    Ok(())
}

/// Checks a root domain: its DNS has to hold exactly one A record, `ip`, and no AAAA record, and
/// then `https://<domain>` has to reach this server. The first HTTPS request makes Caddy get the
/// certificate, so it waits up to 30 seconds.
async fn check_root(domain: &Domain, ip: &str) -> laravel::Result<()> {
    let hostname = &domain.hostname;
    let (ipv4, ipv6) = futures::try_join!(addresses(hostname, "A"), addresses(hostname, "AAAA"))?;

    let problem = if ipv4 != [ip] || !ipv6.is_empty() {
        dns_problem(hostname, ip, &ipv4, &ipv6)
    } else if probe_backing_off(domain) {
        return Ok(());
    } else if reaches_us(hostname).await {
        domain.verify().await?;
        return Ok(());
    } else {
        certificate_problem(hostname)
    };
    domain.record_check(Some(problem)).await
}

/// What a root domain with the right DNS but no working HTTPS yet tells its owner. The check
/// recognises it to back off.
fn certificate_problem(hostname: &str) -> String {
    format!(
        "The certificate for {hostname} isn't ready yet. Its DNS record is right, so this usually clears within \
         minutes. If it doesn't, check the domain's CAA records: they have to allow letsencrypt.org."
    )
}

fn dns_problem(hostname: &str, ip: &str, ipv4: &[String], ipv6: &[String]) -> String {
    let mut sentences = Vec::new();
    match ipv4 {
        [] => sentences.push(format!("{hostname} has no A record yet. Add one pointing to {ip}.")),
        [only] if only == ip => {}
        _ => sentences.push(format!(
            "{hostname} points to {}. Remove those records and add one A record pointing to {ip}.",
            ipv4.join(", ")
        )),
    }
    if !ipv6.is_empty() {
        sentences.push(format!(
            "Also remove its AAAA records ({}): Lofty answers root domains over IPv4 only.",
            ipv6.join(", ")
        ));
    }
    sentences.push("DNS changes can take a few minutes to show here.".to_owned());
    sentences.join(" ")
}

/// Whether the last HTTPS check failed less than `PROBE_BACKOFF_MINUTES` ago.
fn probe_backing_off(domain: &Domain) -> bool {
    let failed = domain.problem.as_deref() == Some(certificate_problem(&domain.hostname).as_str());
    failed
        && domain
            .checked_at
            .is_some_and(|checked| checked > laravel::now().minus(PROBE_BACKOFF_MINUTES.minutes()).into())
}

async fn reaches_us(hostname: &str) -> bool {
    match client::get(format!("https://{hostname}{PROBE_PATH}"))
        .timeout(30.seconds())
        .await
    {
        Ok(response) => response.status() == 200 && response.text().trim() == hostname,
        Err(_) => false,
    }
}

/// The addresses `hostname`'s A or AAAA records hold, from Cloudflare's DNS over HTTPS. An ALIAS
/// can add CNAME answers, which are left out.
async fn addresses(hostname: &str, kind: &str) -> laravel::Result<Vec<String>> {
    #[derive(Deserialize)]
    struct Reply {
        #[serde(rename = "Answer", default)]
        answer: Vec<Answer>,
    }
    #[derive(Deserialize)]
    struct Answer {
        #[serde(rename = "type")]
        code: u16,
        data: String,
    }

    let code = if kind == "AAAA" { 28 } else { 1 };
    let reply: Reply = client::get("https://cloudflare-dns.com/dns-query")
        .query([("name", hostname), ("type", kind)])
        .header("accept", "application/dns-json")
        .ensure_successful()
        .await?
        .json()?;
    Ok(reply
        .answer
        .into_iter()
        .filter(|answer| answer.code == code)
        .map(|answer| answer.data)
        .collect())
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
    validation_errors: Vec<CloudflareMessage>,
}

impl CustomHostname {
    fn is_active(&self) -> bool {
        self.status == "active" && self.ssl.status == "active"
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
        let zone = setting(&laravel::config().section::<CloudflareEdge>().zone_id)?;
        let api = cloudflare_api(&format!("/zones/{zone}"))?;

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
        if response.status().is_client_error() {
            let reply: CloudflareReply<IgnoredAny> = response.json()?;
            return Ok(Err(reply.messages()));
        }
        Ok(Ok(found(cloudflare_result(response, "custom hostname create")?)?))
    }

    async fn get(&self, id: &str) -> laravel::Result<CustomHostname> {
        found(cloudflare_result(
            self.api.get(format!("/custom_hostnames/{id}")).await?,
            "custom hostname read",
        )?)
    }

    /// Deletes the custom hostname. One that's already gone counts as deleted.
    async fn delete(&self, id: &str) -> laravel::Result<()> {
        let response = self.api.delete(format!("/custom_hostnames/{id}")).await?;
        if response.status() == 404 {
            return Ok(());
        }
        cloudflare_result::<IgnoredAny>(response, "custom hostname delete")?;
        Ok(())
    }
}

fn found(custom: Option<CustomHostname>) -> laravel::Result<CustomHostname> {
    custom.ok_or_else(|| laravel::Error::msg("Cloudflare sent no custom hostname"))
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
    fn tells_root_domains_apart() {
        assert!(is_root_domain("r2c2.site"));
        assert!(is_root_domain("example.co.uk"));
        assert!(!is_root_domain("www.r2c2.site"));
        assert!(!is_root_domain("co.uk"));
    }

    #[test]
    fn explains_what_dns_has_to_change() {
        let ip = "192.0.2.10";
        let none = dns_problem("r2c2.site", ip, &[], &[]);
        assert!(none.starts_with("r2c2.site has no A record yet. Add one pointing to 192.0.2.10."));

        let vercel = dns_problem(
            "r2c2.site",
            ip,
            &["216.198.79.1".into(), "64.29.17.1".into()],
            &["2606:4700::1".into()],
        );
        assert!(vercel.contains("r2c2.site points to 216.198.79.1, 64.29.17.1. Remove those records"));
        assert!(vercel.contains("Also remove its AAAA records (2606:4700::1)"));

        let only_ipv6 = dns_problem("r2c2.site", ip, &[ip.into()], &["2606:4700::1".into()]);
        assert!(only_ipv6.starts_with("Also remove its AAAA records"));
    }

    #[test]
    fn finds_the_registrable_domain() {
        assert_eq!(registrable_domain("www.r2c2.site"), Some("r2c2.site"));
        assert_eq!(registrable_domain("r2c2.site"), Some("r2c2.site"));
        assert_eq!(registrable_domain("shop.example.co.uk"), Some("example.co.uk"));
    }
}
