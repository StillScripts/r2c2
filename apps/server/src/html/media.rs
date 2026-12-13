use std::sync::LazyLock;

use scraper::Selector;

use super::allowlist::ASSETS_PREFIX;
use super::document::Document;

static IMAGES: LazyLock<Selector> = LazyLock::new(|| Selector::parse("img, source").expect("a valid selector"));

/// Every `/assets/` file a page's `<img>` and `<source>` elements load, with the line each is on,
/// so publish can check that the site's media library holds them (ADR-043).
pub fn media_urls(html: &str) -> Vec<(u64, String)> {
    let document = Document::parse(html);
    let mut urls = Vec::new();

    for element in document.html.select(&IMAGES) {
        let line = document.line(element);
        let src = element.attr("src").into_iter();
        let srcset = element
            .attr("srcset")
            .into_iter()
            .flat_map(|srcset| srcset.split(','))
            .filter_map(|candidate| candidate.split_whitespace().next());
        for url in src.chain(srcset).map(str::trim) {
            if url.starts_with(ASSETS_PREFIX) && !urls.iter().any(|(_, seen)| seen == url) {
                urls.push((line, url.to_owned()));
            }
        }
    }
    urls
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_src_and_every_srcset_candidate_once() {
        let html = "<!doctype html><html><body>\n<picture><source srcset=\"/assets/aaaaaaaaaaaaaaaa.avif 1x, /assets/bbbbbbbbbbbbbbbb.webp 2x\">\n<img src=\"/assets/aaaaaaaaaaaaaaaa.avif\" alt=\"A\"></picture></body></html>";

        assert_eq!(
            media_urls(html),
            vec![
                (2, "/assets/aaaaaaaaaaaaaaaa.avif".to_owned()),
                (2, "/assets/bbbbbbbbbbbbbbbb.webp".to_owned()),
            ]
        );
    }
}
