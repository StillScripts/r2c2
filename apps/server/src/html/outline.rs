use serde::{Deserialize, Serialize};

/// What the app knows about a page beyond its HTML, parsed out of that HTML.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PageOutline {
    pub title: String,
    pub description: Option<String>,
    pub forms: Vec<FormDefinition>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FormDefinition {
    pub name: String,
    pub fields: Vec<FormField>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FormField {
    pub name: String,
    /// The HTML `type`, or the tag name for `textarea` and `select`.
    pub kind: String,
    pub required: bool,
    pub max_length: Option<u32>,
}
