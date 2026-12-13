use laravel::auth::Authenticated;
use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::html::ASSETS_PREFIX;
use crate::media;
use crate::models::{Site, SiteAccess, SitePolicy, User};

#[laravel::input]
#[validate(authenticated)]
pub struct NewMedia {
    // `media::add` reads what the file is: the `image` rule refuses AVIF and lets BMP through.
    #[validate(required, max_kilobytes(10240))]
    file: UploadedFile,
}

/// Adds an image to a site's media library from the Loft (ADR-043).
pub async fn store(
    user: Authenticated<User>,
    Params(slug): Params<String>,
    Valid(form): Valid<NewMedia>,
) -> laravel::Result<Redirect> {
    let SiteAccess::Allowed(site) = Site::authorized(&user, &slug, SitePolicy::edit_pages).await? else {
        return Err(laravel::abort(404));
    };
    let bytes = form.file.bytes().await?;
    let name = form.file.client_name();

    if let Err(error) = media::add(&site, Some(&user), &bytes, name).await? {
        let mut errors = InvalidInput::new();
        errors.add("file", error.to_string());
        return Err(errors.into());
    }

    Ok(Redirect::back())
}

/// Deletes an image from a site's media library, unless something could still show it.
pub async fn destroy(
    user: Authenticated<User>,
    Params((slug, file)): Params<(String, String)>,
) -> laravel::Result<Redirect> {
    let site = match Site::authorized(&user, &slug, SitePolicy::delete_media).await? {
        SiteAccess::Allowed(site) => site,
        SiteAccess::Forbidden => return Err(laravel::abort(403)),
        SiteAccess::NotFound => return Err(laravel::abort(404)),
    };

    if let Err(error) = media::delete(&site, &format!("{ASSETS_PREFIX}{file}")).await? {
        let mut errors = InvalidInput::new();
        errors.add("media", error.to_string());
        return Err(errors.into());
    }

    Ok(Redirect::back())
}
