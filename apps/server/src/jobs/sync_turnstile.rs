use std::collections::BTreeSet;

use laravel::cache;
use laravel::http::client::{self, PendingRequest};
use laravel::prelude::*;
use laravel::queue::{Attempt, Queueable, job};
use serde_json::{Map, Value};

use crate::config::services::{CloudflareEdge, Turnstile};
use crate::domains::registrable_domain;
use crate::models::Domain;

/// The widget settings sent back unchanged when its hostnames change: Cloudflare's update replaces
/// the whole widget, so anything left out would reset.
const KEPT_SETTINGS: &[&str] = &[
    "name",
    "mode",
    "region",
    "bot_fight_mode",
    "clearance_level",
    "ephemeral_id",
    "offlabel",
];

/// Keeps the Turnstile widget's hostnames in step with the client domains, so forms on a client
/// domain pass the bot check. Turnstile counts subdomains under a listed domain, so each domain is
/// listed by its registrable domain, which also lets `example.com` and `www.example.com` share a
/// slot. Hostnames listed by hand, such as the sites domain, stay. `removed` is the registrable
/// domain of a domain just taken off its site, dropped unless another verified domain still uses it.
#[derive(Queueable)]
pub struct SyncTurnstile {
    pub removed: Option<String>,
}

#[job(name = "turnstile.sync", retry_for = 1.hours(), max_errors = 5, backoff = [5.seconds(), 30.seconds(), 2.minutes(), 10.minutes()])]
impl SyncTurnstile {
    async fn handle(self, attempt: &Attempt) -> laravel::Result<()> {
        let Some((api, widget)) = widget() else {
            tracing::info!("skipping Turnstile sync: the Cloudflare settings aren't set");
            return Ok(());
        };
        // One at a time: each update replaces the whole list, so two at once could drop a hostname.
        let synced = cache::lock("turnstile-sync", 5.minutes())?
            .get(async || sync(&api, &widget, self.removed.as_deref()).await)
            .await?;
        if synced.is_none() {
            attempt.release(10.seconds());
        }
        Ok(())
    }
}

/// The site key's widget and its path, or `None` without an account, token or site key.
fn widget() -> Option<(PendingRequest, String)> {
    let app = laravel::config();
    let cloudflare = app.section::<CloudflareEdge>();
    let turnstile = app.section::<Turnstile>();
    let set = |value: &Option<String>| value.as_deref().filter(|value| !value.is_empty()).map(str::to_owned);

    let api = client::base_url(format!(
        "https://api.cloudflare.com/client/v4/accounts/{}/challenges/widgets",
        set(&cloudflare.account_id)?
    ))
    .token(set(&cloudflare.api_token)?)
    .accept_json();

    Some((api, format!("/{}", set(&turnstile.site_key)?)))
}

async fn sync(api: &PendingRequest, widget: &str, removed: Option<&str>) -> laravel::Result<()> {
    let current: Value = api.get(widget).ensure_successful().await?.json()?;
    let current = &current["result"];
    let listed: BTreeSet<String> = current["domains"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|domain| domain.as_str().map(str::to_owned))
        .collect();

    let verified: BTreeSet<String> = Domain::query()
        .filter(Domain::verified_at.is_not_null() & Domain::cloudflare_id.is_not_null())
        .get()
        .await?
        .iter()
        .filter_map(|domain| registrable_domain(&domain.hostname).map(str::to_owned))
        .collect();
    let wanted: BTreeSet<String> = listed
        .iter()
        .filter(|domain| Some(domain.as_str()) != removed)
        .cloned()
        .chain(verified)
        .collect();
    if wanted == listed {
        return Ok(());
    }

    let mut update: Map<String, Value> = KEPT_SETTINGS
        .iter()
        .filter_map(|key| current.get(*key).map(|value| ((*key).to_owned(), value.clone())))
        .collect();
    update.insert("domains".into(), wanted.into_iter().collect());
    api.put(widget).json(update).ensure_successful().await?;

    Ok(())
}
