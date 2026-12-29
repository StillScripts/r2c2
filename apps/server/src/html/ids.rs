use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

use lol_html::{RewriteStrSettings, element, end_tag};

use super::allowlist::STYLE_TAG;
use super::{has_tag, rewrite, rewrite_failed};

pub const ID_ATTRIBUTE: &str = "data-r2c2-id";

const ALPHABET: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";

/// An 8-character base36 id, as `packages/html` makes them.
fn random_id() -> String {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).expect("the system's random source");
    bytes
        .iter()
        .map(|byte| ALPHABET[usize::from(*byte) % ALPHABET.len()] as char)
        .collect()
}

/// Gives every body element without one a stable `data-r2c2-id` (ADR-005), re-iding later copies
/// of a duplicated id. Without a `<body>`, every element counts as body content.
///
/// Only the tags that get an id change; the rest of the page keeps the author's bytes.
pub fn assign_element_ids(html: &str) -> laravel::Result<String> {
    assign_element_ids_with(html, random_id)
}

pub fn assign_element_ids_with(html: &str, mut new_id: impl FnMut() -> String) -> laravel::Result<String> {
    let in_body = Rc::new(Cell::new(!has_tag(html, "body").map_err(rewrite_failed)?));
    let mut seen = HashSet::new();

    let body = {
        let in_body = in_body.clone();
        element!("body", move |el| {
            in_body.set(true);
            let in_body = in_body.clone();
            el.on_end_tag(end_tag!(move |_| {
                in_body.set(false);
                Ok(())
            }))
        })
    };
    let ids = element!("*", move |el| {
        if !in_body.get() || ["body", STYLE_TAG].contains(&el.tag_name().as_str()) {
            return Ok(());
        }
        let current = el.get_attribute(ID_ATTRIBUTE);
        let mut id = current.as_deref().unwrap_or_default().to_owned();
        while id.is_empty() || seen.contains(&id) {
            id = new_id();
        }
        if current.as_deref() != Some(id.as_str()) {
            el.set_attribute(ID_ATTRIBUTE, &id)?;
        }
        seen.insert(id);
        Ok(())
    });

    rewrite(
        html,
        RewriteStrSettings::new()
            .append_element_content_handler(body)
            .append_element_content_handler(ids),
    )
    .map_err(rewrite_failed)
}
