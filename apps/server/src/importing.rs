//! Loads a site's source folder, such as the repo's `sites/r2c2`, into a site: its theme and
//! every page as drafts, published too when asked. In place of Convex's `seed:importSite`.

use std::fmt;
use std::path::Path;

use crate::html::{Pipeline, ThemeProblem};
use crate::models::{DraftError, Page, Site, User};
use crate::publishing::{self, PublishError};

/// A site's source folder: `theme.css`, and one `<name>.html` per page.
pub struct SiteFiles {
    pub theme: Option<String>,
    /// Each page's path and HTML. `index.html` is `/`; `about.html` is `/about`.
    pub pages: Vec<(String, String)>,
}

impl SiteFiles {
    pub fn read(dir: &Path) -> std::io::Result<Self> {
        let theme = match std::fs::read_to_string(dir.join("theme.css")) {
            Ok(css) => Some(css),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        };

        let mut pages = Vec::new();
        for entry in std::fs::read_dir(dir)? {
            let file = entry?.path();
            let Some(name) = file.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            let Some(stem) = name.strip_suffix(".html") else {
                continue;
            };
            let path = if stem == "index" {
                "/".into()
            } else {
                format!("/{stem}")
            };
            pages.push((path, std::fs::read_to_string(&file)?));
        }
        pages.sort();

        Ok(Self { theme, pages })
    }
}

/// Why an import stopped. What came before it was saved, so fix the file and import again.
#[derive(Debug)]
pub enum ImportError {
    Theme(Vec<ThemeProblem>),
    Draft { path: String, error: DraftError },
    Publish { path: String, error: PublishError },
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Theme(problems) => {
                f.write_str("theme.css wasn't saved:")?;
                problems.iter().try_for_each(|problem| write!(f, "\n  {problem}"))
            }
            Self::Draft { path, error } => write!(f, "{path} wasn't saved: {error}"),
            Self::Publish { path, error } => write!(f, "{path} wasn't published: {error}"),
        }
    }
}

/// Saves `files` as `site`'s theme and page drafts, creating pages that don't exist yet, then
/// publishes every page as `publisher` when one is given. Importing again overwrites the drafts.
pub async fn import(
    site: &mut Site,
    files: &SiteFiles,
    publisher: Option<&User>,
    pipeline: &impl Pipeline,
) -> laravel::Result<Result<(), ImportError>> {
    if let Some(css) = &files.theme
        && let Err(problems) = site.save_theme(css, pipeline).await?
    {
        return Ok(Err(ImportError::Theme(problems)));
    }

    let mut pages = Vec::new();
    for (path, html) in &files.pages {
        let saved = match Page::at(site.id, path).await? {
            Some(mut page) => page
                .save_draft(&site.draft_css, Some(html), None, pipeline)
                .await?
                .map(|_| page),
            None => Page::create_draft(site, path, html, pipeline)
                .await?
                .map(|(page, _)| page),
        };
        match saved {
            Ok(page) => pages.push(page),
            Err(error) => {
                return Ok(Err(ImportError::Draft {
                    path: path.clone(),
                    error,
                }));
            }
        }
    }

    if let Some(user) = publisher {
        for page in &mut pages {
            if let Err(error) = publishing::publish(site, page, user, pipeline).await? {
                return Ok(Err(ImportError::Publish {
                    path: page.path.clone(),
                    error,
                }));
            }
        }
    }

    Ok(Ok(()))
}
