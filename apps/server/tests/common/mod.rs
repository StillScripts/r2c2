// Each test binary uses only part of this module.
#![allow(dead_code)]

pub mod html;
pub mod parity;

use app::models::{Page, PageVersion, Site, Stylesheet, Theme};
use laravel::Application;
use laravel::model::create;

/// An app with `RESEND_TEST_MODE` on, so every email goes to Resend's test inbox.
pub fn test_mode_app() -> Application {
    app::testing::configure()
        .with_envs([("RESEND_TEST_MODE", "true")])
        .create()
}

/// A site with one page, and a stylesheet compiled from one of its themes.
pub struct Fixture {
    pub site: Site,
    pub page: Page,
    pub stylesheet: Stylesheet,
}

impl Fixture {
    pub async fn new() -> laravel::Result<Self> {
        let site = Site::factory().create().await?;
        let page = create!(Page::factory() { site: &site }).await?;
        let theme = create!(Theme::factory() { site: &site }).await?;
        let stylesheet = Stylesheet::factory().for_theme(&theme).create().await?;

        Ok(Self { site, page, stylesheet })
    }

    /// A new version of the page.
    pub async fn version(&self) -> laravel::Result<PageVersion> {
        PageVersion::factory()
            .for_page(&self.page, &self.stylesheet)
            .create()
            .await
    }
}
