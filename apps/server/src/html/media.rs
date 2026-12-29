use std::sync::LazyLock;

use scraper::Selector;

use super::allowlist::{ASSETS_PREFIX, STYLE_TAG, srcset_urls};
use super::css::{read_style_attribute, read_style_block};
use super::document::Document;

static IMAGES: LazyLock<Selector> =
    LazyLock::new(|| Selector::parse("img, source, style, [style]").expect("a valid selector"));

/// Every `/assets/` file a page's `<img>` and `<source>` elements and its own CSS load, with the line each is on,
/// so publish can check that the site's media library holds them (ADR-043).
pub fn media_urls(html: &str) -> Vec<(u64, String)> {
    let document = Document::parse(html);
    let mut urls = Vec::new();

    let mut add = |line: u64, url: &str| {
        if url.starts_with(ASSETS_PREFIX) && !urls.iter().any(|(_, seen)| seen == url) {
            urls.push((line, url.to_owned()));
        }
    };

    for element in document.html.select(&IMAGES) {
        let line = document.line(element);
        if element.value().name() == STYLE_TAG {
            for (css_line, url) in read_style_block(&element.text().collect::<String>()).images {
                add(line + css_line - 1, &url);
            }
            continue;
        }
        for (_, url) in element
            .attr("style")
            .map(read_style_attribute)
            .unwrap_or_default()
            .images
        {
            add(line, &url);
        }
        let src = element.attr("src").into_iter();
        let srcset = element.attr("srcset").into_iter().flat_map(srcset_urls);
        for url in src.chain(srcset).map(str::trim) {
            add(line, url);
        }
    }
    urls
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_pages_css() {
        let html = "<!doctype html><html><head><style>\np { background: url(/assets/a.png) }\n</style></head><body>\n<p style=\"background: url(&quot;/assets/b.png&quot;)\">x</p></body></html>";

        assert_eq!(
            media_urls(html),
            vec![(2, "/assets/a.png".to_owned()), (4, "/assets/b.png".to_owned())]
        );
    }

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
