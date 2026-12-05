use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

use lol_html::{RewriteStrSettings, element, end_tag};

use super::rewrite;

pub const ID_ATTRIBUTE: &str = "data-r2c2-id";

const ALPHABET: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";

/// An 8-character base36 id, as `packages/html` makes them.
pub fn random_id() -> String {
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

pub fn assign_element_ids_with(html: &str, new_id: impl FnMut() -> String) -> laravel::Result<String> {
    let in_body = Rc::new(Cell::new(!has_body(html)?));
    let seen = RefCell::new(HashSet::new());
    let new_id = RefCell::new(new_id);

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
    let ids = element!("*", |el| {
        if !in_body.get() || el.tag_name() == "body" {
            return Ok(());
        }
        let mut seen = seen.borrow_mut();
        let current = el.get_attribute(ID_ATTRIBUTE);
        let mut id = current.clone().unwrap_or_default();
        while id.is_empty() || seen.contains(&id) {
            id = (new_id.borrow_mut())();
        }
        if current.as_ref() != Some(&id) {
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
}

fn has_body(html: &str) -> laravel::Result<bool> {
    let found = Cell::new(false);
    rewrite(
        html,
        RewriteStrSettings::new().append_element_content_handler(element!("body", |_| {
            found.set(true);
            Ok(())
        })),
    )?;
    Ok(found.get())
}
