use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use schemars::JsonSchema;
use serde::Serialize;

use crate::edge::asset_key;
use crate::html::ASSETS_PREFIX;
use crate::models::{Site, User};

/// An image in a site's media library, stored in R2 with the site's assets and named by the hash
/// of its bytes, so the same image added twice is one row (ADR-043).
#[model(table = "media")]
pub struct Media {
    pub id: u64,
    pub site_id: u64,
    pub user_id: Option<u64>,
    pub hash: String,
    pub extension: String,
    pub bytes: u64,
    pub width: u32,
    pub height: u32,
    /// A display name from the file or URL it came from. Never used as a path.
    pub name: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub site: BelongsTo<Site>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
}

impl Media {
    /// Where pages load the image from: `/assets/<hash>.<ext>` on the site's own domain.
    pub fn url(&self) -> String {
        format!("{ASSETS_PREFIX}{}.{}", self.hash, self.extension)
    }

    /// The site's image at `url`, as [`Media::url`] gives it.
    pub async fn find_by_url(site: &Site, url: &str) -> laravel::Result<Option<Media>> {
        let Some((hash, extension)) = url.strip_prefix(ASSETS_PREFIX).and_then(|file| file.split_once('.')) else {
            return Ok(None);
        };
        Media::first_where(Media::site_id.eq(site.id) & Media::hash.eq(hash) & Media::extension.eq(extension)).await
    }

    /// Where R2 keeps it.
    pub fn key(&self) -> String {
        asset_key(self.site_id, &self.hash, &self.extension)
    }

    /// The site's images, newest first.
    pub async fn all_for(site: &Site) -> laravel::Result<Vec<MediaSummary>> {
        Ok(Media::query()
            .filter(Media::site_id.eq(site.id))
            .order_by(Media::id.desc())
            .get()
            .await?
            .iter()
            .map(MediaSummary::from)
            .collect())
    }
}

/// An image as the Loft and `list_media` show it.
#[derive(Serialize, JsonSchema)]
pub struct MediaSummary {
    /// The `src` for an `<img>` on any of the site's pages.
    pub url: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
}

impl From<&Media> for MediaSummary {
    fn from(media: &Media) -> Self {
        Self {
            url: media.url(),
            name: media.name.clone(),
            width: media.width,
            height: media.height,
            bytes: media.bytes,
        }
    }
}

/// A signed R2 link an assistant was given to upload an image to, until it expires.
/// `finish_upload` only reads keys it issued, for the same site and user.
#[model]
pub struct MediaUpload {
    pub id: u64,
    pub site_id: u64,
    pub user_id: u64,
    pub key: String,
    pub name: String,
    pub expires_at: Timestamp,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(Media)]
pub struct MediaFactory;

impl MediaFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Media> {
        create!(Media {
            site: Site::factory(),
            hash: format!("{:016x}", fake.unique().number(0..u64::MAX)),
            extension: "webp",
            bytes: 2048_u64,
            width: 800_u32,
            height: 600_u32,
            name: "photo.webp",
        })
    }
}
