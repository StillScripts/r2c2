//! The Cloudflare side of the edge (spec 8.4, ADR-038): R2 objects through the S3 API, signed with
//! SigV4, and KV host entries through Cloudflare's API. Keys follow `packages/core/src/keys.ts`.

use std::sync::LazyLock;
use std::time::SystemTime;

use aws_credential_types::Credentials;
use aws_sigv4::http_request::{
    PayloadChecksumKind, PercentEncodingMode, SignableBody, SignableRequest, SigningSettings, UriPathNormalizationMode,
    sign,
};
use aws_sigv4::sign::v4;
use futures::future;
use laravel::http::client::{self, PendingRequest};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::json;

use crate::config::services::CloudflareEdge;
use crate::html::hash_content;

/// The shared custom elements published pages load (`packages/elements`, ADR-012).
pub const ELEMENTS_JS: &str = include_str!("../resources/elements/site-elements.js");
pub static ELEMENTS_HASH: LazyLock<String> = LazyLock::new(|| hash_content(ELEMENTS_JS));
/// Where a page loads the elements script from: `ELEMENTS_PREFIX` in `packages/core`.
pub const ELEMENTS_PREFIX: &str = "/_elements/";

pub const HTML: &str = "text/html; charset=utf-8";
pub const CSS: &str = "text/css; charset=utf-8";
pub const JS: &str = "text/javascript; charset=utf-8";

/// Where the edge keeps the copy of the page served at `path`.
pub fn live_key(site_id: u64, path: &str) -> String {
    match path.strip_prefix('/').unwrap_or(path) {
        "" => format!("sites/{site_id}/live/index.html"),
        path => format!("sites/{site_id}/live/{path}/index.html"),
    }
}

/// Where the edge keeps a version's HTML.
pub fn version_key(site_id: u64, hash: &str) -> String {
    format!("sites/{site_id}/versions/{hash}.html")
}

/// Where the edge keeps a rendered draft of the page with `slug`, for its preview link.
pub fn draft_key(site_id: u64, slug: &str, hash: &str) -> String {
    format!("sites/{site_id}/drafts/{slug}/{hash}.html")
}

/// Where a site serves draft previews: `DRAFTS_PREFIX` in `packages/core`.
pub const DRAFTS_PREFIX: &str = "/_drafts/";

/// Where the edge keeps a site's asset, such as a page's CSS.
pub fn asset_key(site_id: u64, hash: &str, extension: &str) -> String {
    format!("sites/{site_id}/assets/{hash}.{extension}")
}

/// Where the edge keeps the shared elements script.
pub fn elements_key() -> String {
    format!("shared/elements/{}.js", *ELEMENTS_HASH)
}

/// The KV key that routes `hostname`.
pub fn route_key(hostname: &str) -> String {
    format!("host:{hostname}")
}

/// A connection to the bucket and namespace the edge Worker reads.
#[derive(Clone, Debug)]
pub struct Edge {
    bucket_url: String,
    credentials: Credentials,
    kv: PendingRequest,
}

impl Edge {
    /// The edge from config, or `None` when any setting is missing, as in tests and fresh checkouts.
    pub fn configured() -> Option<Self> {
        let app = laravel::config();
        let config = app.section::<CloudflareEdge>();

        let endpoint = setting(&config.r2_endpoint)?;
        let bucket = setting(&config.r2_bucket)?;
        let credentials = Credentials::new(
            setting(&config.r2_access_key_id)?,
            setting(&config.r2_secret_access_key)?,
            None,
            None,
            "r2c2",
        );
        let account = setting(&config.account_id)?;
        let namespace = setting(&config.kv_namespace_id)?;
        let kv = cloudflare_api(&format!("/accounts/{account}/storage/kv/namespaces/{namespace}"))?;

        Some(Self {
            bucket_url: format!("{}/{bucket}", endpoint.trim_end_matches('/')),
            credentials,
            kv,
        })
    }

    /// Writes `body` at `key`, replacing what's there, with `metadata` as R2 custom metadata.
    pub async fn put(
        &self,
        key: &str,
        body: &str,
        content_type: &str,
        metadata: &[(&str, &str)],
    ) -> laravel::Result<()> {
        let url = self.object_url(key);
        let meta: Vec<(String, &str)> = metadata
            .iter()
            .map(|(name, value)| (format!("x-amz-meta-{name}"), *value))
            .collect();
        let meta = meta.iter().map(|(name, value)| (name.as_str(), *value));
        let signed_headers: Vec<_> = std::iter::once(("content-type", content_type))
            .chain(meta.clone())
            .collect();

        let signature = self.sign("PUT", &url, &signed_headers, body.as_bytes())?;
        let mut request = client::put(&url).body(body.to_owned(), content_type);
        for (name, value) in meta.chain(signature.iter().map(|(n, v)| (n.as_str(), v.as_str()))) {
            request = request.header(name, value);
        }
        request.ensure_successful().await?;

        Ok(())
    }

    /// Removes `key`. Removing a key that isn't there succeeds.
    pub async fn delete(&self, key: &str) -> laravel::Result<()> {
        let url = self.object_url(key);
        let signed = self.sign("DELETE", &url, &[], b"")?;
        let mut request = client::delete(&url);
        for (name, value) in &signed {
            request = request.header(name, value);
        }
        request.ensure_successful().await?;

        Ok(())
    }

    /// Writes each `(key, value)` to KV in one request.
    pub async fn put_routes(&self, entries: &[(String, String)]) -> laravel::Result<()> {
        if entries.is_empty() {
            return Ok(());
        }
        let body: Vec<_> = entries
            .iter()
            .map(|(key, value)| json!({ "key": key, "value": value }))
            .collect();
        cloudflare_result::<serde::de::IgnoredAny>(self.kv.put("/bulk").json(body).await?, "KV write").map(drop)
    }

    /// Removes each key from KV in one request.
    pub async fn delete_routes(&self, keys: &[String]) -> laravel::Result<()> {
        if keys.is_empty() {
            return Ok(());
        }
        cloudflare_result::<serde::de::IgnoredAny>(self.kv.post("/bulk/delete").json(keys).await?, "KV delete")
            .map(drop)
    }

    fn sign(
        &self,
        method: &str,
        url: &str,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> laravel::Result<Vec<(String, String)>> {
        // R2 takes any region as `auto`.
        sign_s3(method, url, "auto", headers, body, &self.credentials, SystemTime::now())
    }

    fn object_url(&self, key: &str) -> String {
        debug_assert!(
            key.bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"/-_.".contains(&byte)),
            "edge keys need no escaping: {key}"
        );
        format!("{}/{key}", self.bucket_url)
    }
}

/// How many R2 writes run at once.
pub const CONCURRENT_PUTS: usize = 8;

/// One object to write.
pub struct Put<'a> {
    pub key: String,
    pub body: &'a str,
    pub content_type: &'static str,
    pub metadata: Vec<(&'static str, String)>,
}

impl<'a> Put<'a> {
    pub fn file(key: String, body: &'a str, content_type: &'static str) -> Self {
        Self {
            key,
            body,
            content_type,
            metadata: Vec::new(),
        }
    }

    async fn send(&self, edge: &Edge) -> laravel::Result<()> {
        let metadata: Vec<(&str, &str)> = self
            .metadata
            .iter()
            .map(|(name, value)| (*name, value.as_str()))
            .collect();
        edge.put(&self.key, self.body, self.content_type, &metadata).await
    }
}

/// Writes `puts`, `CONCURRENT_PUTS` at a time.
pub async fn put_all(edge: &Edge, puts: &[Put<'_>]) -> laravel::Result<()> {
    for batch in puts.chunks(CONCURRENT_PUTS) {
        future::try_join_all(batch.iter().map(|put| put.send(edge))).await?;
    }
    Ok(())
}

/// A setting that counts as set: there and not blank.
pub fn setting(value: &Option<String>) -> Option<String> {
    value.as_deref().filter(|value| !value.is_empty()).map(str::to_owned)
}

/// Cloudflare's API under `path`, with the server's token, or `None` without one.
pub fn cloudflare_api(path: &str) -> Option<PendingRequest> {
    let token = setting(&laravel::config().section::<CloudflareEdge>().api_token)?;
    Some(
        client::base_url(format!("https://api.cloudflare.com/client/v4{path}"))
            .token(token)
            .accept_json(),
    )
}

/// The envelope every Cloudflare API reply comes in.
#[derive(Debug, Deserialize)]
pub struct CloudflareReply<T> {
    #[serde(default)]
    pub success: bool,
    pub result: Option<T>,
    #[serde(default)]
    pub errors: Vec<CloudflareMessage>,
}

#[derive(Debug, Deserialize)]
pub struct CloudflareMessage {
    pub message: String,
}

impl<T> CloudflareReply<T> {
    /// The reply's error messages, as one line.
    pub fn messages(&self) -> String {
        let messages: Vec<&str> = self.errors.iter().map(|error| error.message.as_str()).collect();
        messages.join(" ")
    }
}

/// The `result` of a Cloudflare reply, which some calls leave empty. Cloudflare answers 200 with
/// `success: false` for some failures, so both are checked; `what` names the call in the error.
pub fn cloudflare_result<T: DeserializeOwned>(response: client::Response, what: &str) -> laravel::Result<Option<T>> {
    let status = response.status();
    match response.json::<CloudflareReply<T>>() {
        Ok(reply) if status.is_success() && reply.success => Ok(reply.result),
        Ok(reply) => Err(laravel::Error::msg(format!(
            "Cloudflare {what} failed with {status}: {}",
            reply.messages()
        ))),
        Err(_) => Err(laravel::Error::msg(format!("Cloudflare {what} failed with {status}"))),
    }
}

/// The lock a site's edge writes hold, so two never interleave.
pub fn sync_lock(site_id: u64) -> String {
    format!("edge-sync:{site_id}")
}

/// The headers that sign an S3 request to `url` with `headers` and `body`: `x-amz-date`,
/// `x-amz-content-sha256` and `authorization`.
fn sign_s3(
    method: &str,
    url: &str,
    region: &str,
    headers: &[(&str, &str)],
    body: &[u8],
    credentials: &Credentials,
    time: SystemTime,
) -> laravel::Result<Vec<(String, String)>> {
    let mut settings = SigningSettings::default();
    settings.payload_checksum_kind = PayloadChecksumKind::XAmzSha256;
    settings.percent_encoding_mode = PercentEncodingMode::Single;
    settings.uri_path_normalization_mode = UriPathNormalizationMode::Disabled;

    let identity = credentials.clone().into();
    let params = v4::SigningParams::builder()
        .identity(&identity)
        .region(region)
        .name("s3")
        .time(time)
        .settings(settings)
        .build()?
        .into();
    let request = SignableRequest::new(method, url, headers.iter().copied(), SignableBody::Bytes(body))?;
    let (instructions, _) = sign(request, &params)?.into_parts();

    Ok(instructions
        .headers()
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect())
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    use super::*;

    /// AWS's "GET Object" example from "Signature Calculations for the Authorization Header"
    /// in the S3 API reference.
    #[test]
    fn signs_the_aws_s3_example() {
        let credentials = Credentials::new(
            "AKIAIOSFODNN7EXAMPLE",
            "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
            None,
            None,
            "test",
        );
        let time = UNIX_EPOCH + Duration::from_secs(1_369_353_600); // 2013-05-24T00:00:00Z

        let signed = sign_s3(
            "GET",
            "https://examplebucket.s3.amazonaws.com/test.txt",
            "us-east-1",
            &[("range", "bytes=0-9")],
            b"",
            &credentials,
            time,
        )
        .unwrap();

        let header = |name: &str| signed.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str());
        assert_eq!(header("x-amz-date"), Some("20130524T000000Z"));
        assert_eq!(
            header("x-amz-content-sha256"),
            Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
        );
        assert_eq!(
            header("authorization"),
            Some(
                "AWS4-HMAC-SHA256 Credential=AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request, \
                 SignedHeaders=host;range;x-amz-content-sha256;x-amz-date, \
                 Signature=f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41"
            )
        );
    }

    #[test]
    fn keys_match_packages_core() {
        assert_eq!(live_key(7, "/"), "sites/7/live/index.html");
        assert_eq!(
            live_key(7, "/services/roofing"),
            "sites/7/live/services/roofing/index.html"
        );
        assert_eq!(version_key(7, "abc"), "sites/7/versions/abc.html");
        assert_eq!(asset_key(7, "abc", "css"), "sites/7/assets/abc.css");
        assert_eq!(draft_key(7, "about-us", "abc"), "sites/7/drafts/about-us/abc.html");
        assert_eq!(route_key("bakery.localhost"), "host:bakery.localhost");
        assert!(elements_key().starts_with("shared/elements/"));
    }
}
