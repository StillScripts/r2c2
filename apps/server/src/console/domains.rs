use laravel::console::{Console, command};

use crate::domains::parse_hostname;
use crate::models::Domain;

/// Verify a client domain without Cloudflare, as in development, where nothing checks it.
#[command("domain:verify")]
pub async fn domain_verify(
    /// The domain's hostname, as its site lists it.
    hostname: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    let hostname = parse_hostname(&hostname).unwrap_or(hostname);
    let Some(domain) = Domain::first_where(Domain::hostname.eq(&hostname)).await? else {
        console.error(format!("No site has the domain `{hostname}`."));
        return Ok(1);
    };

    if domain.verify().await? {
        console.success(format!(
            "Verified `{hostname}`. Its site can make it the primary domain now."
        ));
    } else {
        console.line(format!("`{hostname}` was already verified."));
    }
    Ok(0)
}
