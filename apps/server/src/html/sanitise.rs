use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use ammonia::Builder;
use scraper::Html;

use super::allowlist::{
    ALLOWED_SCHEMES, ALLOWED_TAGS, GLOBAL_ATTRIBUTE_PREFIX, GLOBAL_ATTRIBUTES, TAG_ATTRIBUTES, attribute_problem,
};

static SANITISER: LazyLock<Builder<'static>> = LazyLock::new(|| {
    let mut builder = Builder::empty();
    builder
        // ammonia drops what's in these; `<style>` stays, checked by `css`.
        .clean_content_tags(HashSet::from(["script"]))
        .tags(ALLOWED_TAGS.iter().copied().collect())
        .generic_attributes(GLOBAL_ATTRIBUTES.iter().copied().collect())
        .generic_attribute_prefixes(HashSet::from([GLOBAL_ATTRIBUTE_PREFIX]))
        .tag_attributes(
            TAG_ATTRIBUTES
                .iter()
                .map(|(tag, attributes)| (*tag, attributes.iter().copied().collect()))
                .collect::<HashMap<_, _>>(),
        )
        .url_schemes(ALLOWED_SCHEMES.iter().copied().collect())
        .link_rel(None)
        .attribute_filter(|tag, name, value| {
            attribute_problem(tag, name, value)
                .is_none()
                .then_some(Cow::Borrowed(value))
        });
    builder
});

/// The document shell, which ammonia's fragment parse drops. The house rules check its attributes.
const SHELL: [&str; 3] = ["html", "head", "body"];

/// Whether `ammonia`, applying the same allowlist as the house rules, keeps every element and
/// attribute of `html`. Like `packages/html`'s `sanitise`, the app refuses a page the sanitiser
/// would change rather than publishing a silently different one.
pub fn survives_sanitiser(html: &str) -> bool {
    survives(html, &Html::parse_document(html))
}

/// `survives_sanitiser`, given the page already parsed.
pub(super) fn survives(html: &str, document: &Html) -> bool {
    let clean = SANITISER.clean(html).to_string();
    structure(document) == structure(&Html::parse_fragment(&clean))
}

type Structure = Vec<(String, Vec<(String, String)>)>;

fn structure(html: &Html) -> Structure {
    html.root_element()
        .descendent_elements()
        .filter(|element| !SHELL.contains(&element.value().name()))
        .map(|element| {
            let mut attributes: Vec<(String, String)> = element
                .value()
                .attrs()
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .collect();
            attributes.sort();
            (element.value().name().to_owned(), attributes)
        })
        .collect()
}
