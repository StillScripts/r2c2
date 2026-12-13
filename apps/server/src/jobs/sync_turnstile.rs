use std::collections::BTreeSet;

use laravel::cache;
use laravel::prelude::*;
use laravel::queue::{Attempt, Queueable, job};
use serde_json::{Map, Value};

use crate::config::services::{CloudflareEdge, Sites, Turnstile};
use crate::domains::{is_sites_domain, registrable_domain};
use crate::edge::{cloudflare_api, cloudflare_result, setting};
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

/// Sets the Turnstile widget's hostnames to the sites domain plus every verified client domain, so
/// forms on a client domain pass the bot check. Turnstile counts subdomains under a listed domain,
/// so each client domain is listed by its registrable domain, which also lets `example.com` and
/// `www.example.com` share a slot.
#[derive(Queueable)]
pub struct SyncTurnstile;

#[job(name = "turnstile.sync", retry_for = 1.hours(), max_errors = 5, backoff = [5.seconds(), 30.seconds(), 2.minutes(), 10.minutes()])]
impl SyncTurnstile {
    async fn handle(self, attempt: &Attempt) -> laravel::Result<()> {
        let app = laravel::config();
        let (Some(account), Some(site_key)) = (
            setting(&app.section::<CloudflareEdge>().account_id),
            setting(&app.section::<Turnstile>().site_key),
        ) else {
            return Ok(());
        };
        let Some(api) = cloudflare_api(&format!("/accounts/{account}/challenges/widgets")) else {
            return Ok(());
        };
        let widget = format!("/{site_key}");

        // One at a time: each update replaces the whole list, so two at once could drop a hostname.
        let synced = cache::lock("turnstile-sync", 5.minutes())?
            .get(async || {
                let current: Value = cloudflare_result(api.get(&widget).await?, "Turnstile read")?.unwrap_or_default();
                let wanted = wanted_hostnames().await?;
                if listed(&current) == wanted {
                    return Ok(());
                }
                let mut update: Map<String, Value> = KEPT_SETTINGS
                    .iter()
                    .filter_map(|key| current.get(*key).map(|value| ((*key).to_owned(), value.clone())))
                    .collect();
                update.insert("domains".into(), wanted.into_iter().collect());
                cloudflare_result::<Value>(api.put(&widget).json(update).await?, "Turnstile update")?;
                Ok(())
            })
            .await?;
        if synced.is_none() {
            attempt.release(10.seconds());
        }
        Ok(())
    }
}

fn listed(widget: &Value) -> BTreeSet<String> {
    widget["domains"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|domain| domain.as_str().map(str::to_owned))
        .collect()
}

async fn wanted_hostnames() -> laravel::Result<BTreeSet<String>> {
    let clients = Domain::query()
        .filter(Domain::verified_at.is_not_null())
        .get()
        .await?
        .into_iter()
        .filter(|domain| !is_sites_domain(&domain.hostname))
        .filter_map(|domain| registrable_domain(&domain.hostname).map(str::to_owned));

    Ok(std::iter::once(laravel::config().section::<Sites>().domain.clone())
        .chain(clients)
        .collect())
}
