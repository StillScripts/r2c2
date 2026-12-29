//! Each site's media library (ADR-043). Every way in (a Loft upload, a signed upload link, a public
//! URL) ends in [`add`], which reads what the bytes are rather than trusting a name or a header.
//! [`delete`] removes an image nothing could still show.

use std::net::{IpAddr, SocketAddr};

use imagesize::{Compression, ImageType};
use laravel::http::client::{self, reqwest};
use laravel::model::create;
use laravel::prelude::*;
use laravel::storage::{self, NotFound, SignedRequest, TooLarge};
use laravel::str;
use laravel::stream::TryStreamExt;

use crate::config::EDGE_DISK;
use crate::edge::asset_key;
use crate::html::hash_bytes;
use crate::models::{Media, MediaUpload, Page, PageVersion, Part, PartVersion, Site, Stylesheet, Theme, User};

/// The largest image a site can hold.
pub const MAX_MEDIA_BYTES: usize = 10 * 1024 * 1024;

/// How long a signed upload link works.
const UPLOAD_MINUTES: i64 = 15;

/// Redirects `import` follows, each checked like the first URL.
const MAX_REDIRECTS: usize = 3;

/// Why an image wasn't added: a message for the person or assistant who sent it.
#[derive(Debug, thiserror::Error)]
pub enum MediaError {
    #[error("The image is over 10 MB. Make it smaller and try again.")]
    TooLarge,
    #[error("That isn't a WebP, AVIF, PNG, JPEG or GIF image. SVG isn't allowed, because it can carry scripts.")]
    NotAnImage,
    #[error("There's no such upload, or its link expired. Ask for a new one with request_upload.")]
    NoUpload,
    #[error("Nothing has been uploaded to that link yet. Send the file with the curl command first.")]
    NothingUploaded,
    #[error("The image couldn't be fetched: {0}")]
    Unfetchable(String),
    #[error("There's no such image in the site's library. list_media lists them.")]
    NoSuchImage,
    #[error(
        "The image can't be deleted while a page or the theme could still show it, including an earlier version \
         a rollback could bring back. Used by: {}.",
        .0.join(", ")
    )]
    InUse(Vec<String>),
}

/// Adds `bytes` to `site`'s library, or returns the image already there with the same bytes.
pub async fn add(
    site: &Site,
    user: Option<&User>,
    bytes: &[u8],
    name: &str,
) -> laravel::Result<Result<Media, MediaError>> {
    if bytes.len() > MAX_MEDIA_BYTES {
        return Ok(Err(MediaError::TooLarge));
    }
    let Some((extension, width, height)) = sniff(bytes) else {
        return Ok(Err(MediaError::NotAnImage));
    };
    let hash = hash_bytes(bytes);

    if let Some(media) = Media::first_where(Media::site_id.eq(site.id) & Media::hash.eq(&hash)).await? {
        return Ok(Ok(media));
    }
    storage::disk(EDGE_DISK)?
        .put(&asset_key(site.id, &hash, extension), bytes.to_vec())
        .await?;

    let media = Media::first_or_create(
        Media::site_id.eq(site.id) & Media::hash.eq(&hash),
        create!(Media {
            site_id: site.id,
            user_id: user.map(|user| user.id),
            hash: &hash,
            extension,
            bytes: bytes.len() as u64,
            width,
            height,
            name: display_name(name),
        }),
    )
    .await?;

    Ok(Ok(media))
}

/// The image's extension and size in pixels, when it's one the edge serves.
fn sniff(bytes: &[u8]) -> Option<(&'static str, u32, u32)> {
    let extension = match imagesize::image_type(bytes).ok()? {
        ImageType::Webp => "webp",
        ImageType::Heif(Compression::Av1) => "avif",
        ImageType::Png => "png",
        ImageType::Jpeg => "jpg",
        ImageType::Gif => "gif",
        _ => return None,
    };
    let size = imagesize::blob_size(bytes).ok()?;
    let width = u32::try_from(size.width).ok().filter(|width| *width > 0)?;
    let height = u32::try_from(size.height).ok().filter(|height| *height > 0)?;

    Some((extension, width, height))
}

/// The last part of a file name or URL path, for people to recognise an image by.
fn display_name(name: &str) -> String {
    let name = name.rsplit(['/', '\\']).next().unwrap_or_default().trim();
    let name: String = name.chars().filter(|c| !c.is_control()).take(200).collect();
    if name.is_empty() { "image".into() } else { name }
}

/// A signed link an assistant can `PUT` an image to, before [`finish_upload`] adds it.
pub async fn request_upload(site: &Site, user: &User, name: &str) -> laravel::Result<(MediaUpload, SignedRequest)> {
    let key = format!("sites/{}/uploads/{}", site.id, str::random(32));
    let request = storage::disk(EDGE_DISK)?
        .temporary_upload_url(&key, UPLOAD_MINUTES.minutes())
        .await?;
    let upload = create!(MediaUpload {
        site_id: site.id,
        user_id: user.id,
        key,
        name: display_name(name),
        expires_at: laravel::now().plus(UPLOAD_MINUTES.minutes()),
    })
    .await?;

    Ok((upload, request))
}

/// Adds what was sent to an upload link, once, then forgets the link.
pub async fn finish_upload(site: &Site, user: &User, id: u64) -> laravel::Result<Result<Media, MediaError>> {
    let Some(upload) = MediaUpload::first_where(
        MediaUpload::id.eq(id) & MediaUpload::site_id.eq(site.id) & MediaUpload::user_id.eq(user.id),
    )
    .await?
    else {
        return Ok(Err(MediaError::NoUpload));
    };
    let disk = storage::disk(EDGE_DISK)?;

    if upload.expires_at.is_past() {
        discard(upload).await?;
        return Ok(Err(MediaError::NoUpload));
    }
    let bytes = match disk.get_with_limit(&upload.key, MAX_MEDIA_BYTES as u64).await {
        Ok(bytes) => bytes,
        Err(error) if error.is::<NotFound>() => return Ok(Err(MediaError::NothingUploaded)),
        Err(error) if error.is::<TooLarge>() => {
            discard(upload).await?;
            return Ok(Err(MediaError::TooLarge));
        }
        Err(error) => return Err(error),
    };

    let added = add(site, Some(user), &bytes, &upload.name).await?;
    discard(upload).await?;

    Ok(added)
}

/// Removes a staged upload: its object and its row.
async fn discard(upload: MediaUpload) -> laravel::Result<()> {
    storage::disk(EDGE_DISK)?.delete(&upload.key).await?;
    upload.delete().await?;
    Ok(())
}

/// Removes expired upload links and anything sent to them. Runs hourly (`console::schedule`).
pub async fn sweep_uploads() -> laravel::Result<()> {
    let expired = MediaUpload::query()
        .filter(MediaUpload::expires_at.lt(laravel::now()))
        .get()
        .await?;
    for upload in expired {
        discard(upload).await?;
    }
    Ok(())
}

/// Deletes the image at `url` (`/assets/<hash>.<ext>`) from `site`'s library, unless a draft, a
/// version a rollback could bring back or the theme uses it, since a deleted image can't come back.
pub async fn delete(site: &Site, url: &str) -> laravel::Result<Result<(), MediaError>> {
    let Some(media) = Media::find_by_url(site, url).await? else {
        return Ok(Err(MediaError::NoSuchImage));
    };

    let users = users_of(site, &media.url()).await?;
    if !users.is_empty() {
        return Ok(Err(MediaError::InUse(users)));
    }

    // The row goes first: a failed R2 delete leaves an unused object, never a row for a lost file.
    let key = media.key();
    media.delete().await?;
    storage::disk(EDGE_DISK)?.delete(&key).await?;

    Ok(Ok(()))
}

/// Whatever on `site` mentions `url`: the paths of pages whose draft or any version does, then
/// shared parts, then the theme. Matching text, not just `src`, errs towards keeping an image.
async fn users_of(site: &Site, url: &str) -> laravel::Result<Vec<String>> {
    let pages = Page::query()
        .filter(
            Page::site_id.eq(site.id)
                & (Page::draft_html.contains(url)
                    | Page::versions.exists_where(
                        PageVersion::html.contains(url)
                            | PageVersion::stylesheet.exists_where(Stylesheet::css.contains(url)),
                    )),
        )
        .order_by(Page::path.asc())
        .get()
        .await?;
    let mut users: Vec<String> = pages.into_iter().map(|page| page.path).collect();

    let parts = Part::query()
        .filter(
            Part::site_id.eq(site.id)
                & (Part::draft_html.contains(url) | Part::versions.exists_where(PartVersion::html.contains(url))),
        )
        .order_by(Part::name.asc())
        .get()
        .await?;
    users.extend(parts.into_iter().map(|part| format!("the part {}", part.name)));

    let in_theme = site.draft_css.contains(url)
        || Theme::query()
            .filter(Theme::site_id.eq(site.id) & Theme::css.contains(url))
            .count()
            .await?
            > 0;
    if in_theme {
        users.push("the theme".into());
    }
    Ok(users)
}

/// Fetches a public `https` image and adds it. Every address the host resolves to must be public,
/// and the request goes to the address that was checked, so DNS can't point it inward afterwards.
pub async fn import(
    site: &Site,
    user: &User,
    url: &str,
    name: Option<&str>,
) -> laravel::Result<Result<Media, MediaError>> {
    let mut url = match reqwest::Url::parse(url) {
        Ok(url) => url,
        Err(_) => return Ok(Err(MediaError::Unfetchable("that isn't a URL.".into()))),
    };

    for _ in 0..=MAX_REDIRECTS {
        let address = match public_address(&url).await {
            Ok(address) => address,
            Err(error) => return Ok(Err(error)),
        };
        let host = url.host_str().unwrap_or_default().to_owned();

        let response = client::get(url.as_str())
            .configure_transport(move |transport| {
                transport
                    .redirect(reqwest::redirect::Policy::none())
                    .resolve(&host, address)
            })
            .timeout(20.seconds())
            .stream()
            .await;
        let response = match response {
            Ok(response) => response,
            Err(_) => return Ok(Err(MediaError::Unfetchable("the server didn't answer.".into()))),
        };

        if response.status().is_redirection() {
            let next = response.header("location").and_then(|location| url.join(location).ok());
            match next {
                Some(next) => {
                    url = next;
                    continue;
                }
                None => return Ok(Err(MediaError::Unfetchable("it redirects nowhere.".into()))),
            }
        }
        if !response.status().is_success() {
            return Ok(Err(MediaError::Unfetchable(format!(
                "the server answered {}.",
                response.status().as_u16()
            ))));
        }

        let mut bytes = Vec::new();
        let mut chunks = response.chunks();
        while let Some(chunk) = chunks.try_next().await? {
            if bytes.len() + chunk.len() > MAX_MEDIA_BYTES {
                return Ok(Err(MediaError::TooLarge));
            }
            bytes.extend_from_slice(&chunk);
        }

        let name = name.unwrap_or(url.path());
        return add(site, Some(user), &bytes, name).await;
    }

    Ok(Err(MediaError::Unfetchable("it redirects too many times.".into())))
}

/// The address to fetch `url` from, when it's `https` and every address its host has is public.
async fn public_address(url: &reqwest::Url) -> Result<SocketAddr, MediaError> {
    if url.scheme() != "https" {
        return Err(MediaError::Unfetchable("only https URLs can be imported.".into()));
    }
    let host = url
        .host_str()
        .ok_or_else(|| MediaError::Unfetchable("the URL has no host.".into()))?
        .trim_start_matches('[')
        .trim_end_matches(']');
    let port = url.port_or_known_default().unwrap_or(443);

    let addresses: Vec<SocketAddr> = tokio::net::lookup_host((host, port))
        .await
        .map_err(|_| MediaError::Unfetchable("its host doesn't exist.".into()))?
        .collect();

    match addresses.first() {
        Some(first) if addresses.iter().all(|address| is_public(address.ip())) => Ok(*first),
        Some(_) => Err(MediaError::Unfetchable("its host is on a private network.".into())),
        None => Err(MediaError::Unfetchable("its host doesn't exist.".into())),
    }
}

fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, ..] = ip.octets();
            !(ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_unspecified()
                || ip.is_broadcast()
                || ip.is_documentation()
                || a == 0
                || (a == 100 && (64..128).contains(&b))
                || (a == 198 && (b == 18 || b == 19))
                || a >= 224)
        }
        IpAddr::V6(ip) => match ip.to_ipv4_mapped() {
            Some(ip) => is_public(IpAddr::V4(ip)),
            None => {
                let first = ip.segments()[0];
                !(ip.is_loopback()
                    || ip.is_unspecified()
                    || ip.is_multicast()
                    || (first & 0xfe00) == 0xfc00
                    || (first & 0xffc0) == 0xfe80)
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_and_reserved_addresses_are_not_public() {
        for address in [
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "::1",
            "fd00::1",
            "fe80::1",
            "::ffff:127.0.0.1",
        ] {
            assert!(!is_public(address.parse().unwrap()), "{address}");
        }
        assert!(is_public("93.184.216.34".parse().unwrap()));
        assert!(is_public("2606:4700::1111".parse().unwrap()));
    }

    #[test]
    fn display_names_are_the_last_part_of_a_path() {
        assert_eq!(display_name("/photos/2026/harbour.webp"), "harbour.webp");
        assert_eq!(display_name("C:\\Users\\me\\logo.png"), "logo.png");
        assert_eq!(display_name("  "), "image");
    }
}
