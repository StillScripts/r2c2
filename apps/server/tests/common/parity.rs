//! `fixtures/html-parity.json`, written by `packages/html/src/parity.test.ts`.

use std::collections::HashMap;
use std::sync::LazyLock;

use app::html::{FormDefinition, FormField, StructureIssue};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Fixtures {
    pub themes: HashMap<String, String>,
    pub sanitise: Vec<SanitiseCase>,
    pub ids: Vec<IdsCase>,
    pub checks: Vec<CheckCase>,
    pub releases: Vec<ReleaseCase>,
}

#[derive(Deserialize)]
pub struct SanitiseCase {
    pub html: String,
    pub refused: bool,
}

#[derive(Deserialize)]
pub struct IdsCase {
    pub html: String,
    pub ids: Option<Vec<String>>,
    pub expected: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckCase {
    pub html: String,
    pub theme: String,
    pub invalid_classes: Vec<String>,
    pub structure: Vec<StructureIssue>,
    pub errors: Vec<Issue>,
    pub warnings: Vec<Issue>,
    pub forms: Vec<Form>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseCase {
    pub draft: String,
    pub theme: String,
    pub canonical_url: Option<String>,
    pub sitekey: Option<String>,
    pub elements_url: String,
    pub invalid_classes: Vec<String>,
    pub structure: Vec<StructureIssue>,
    pub classes: Vec<String>,
    pub css: String,
    pub html: Option<String>,
    pub hash: Option<String>,
    pub css_hash: Option<String>,
    pub uses_elements: Option<bool>,
    #[serde(default)]
    pub errors: Vec<Issue>,
    pub warnings: Vec<Issue>,
}

#[derive(Deserialize)]
pub struct Issue {
    pub line: u64,
    pub rule: String,
    pub message: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Form {
    pub name: String,
    pub fields: Vec<Field>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Field {
    pub name: String,
    pub r#type: String,
    pub required: bool,
    pub max_length: Option<u32>,
}

impl Form {
    pub fn definition(&self) -> FormDefinition {
        FormDefinition {
            name: self.name.clone(),
            fields: self
                .fields
                .iter()
                .map(|field| FormField {
                    name: field.name.clone(),
                    kind: field.r#type.clone(),
                    required: field.required,
                    max_length: field.max_length,
                })
                .collect(),
        }
    }
}

pub static FIXTURES: LazyLock<Fixtures> =
    LazyLock::new(|| serde_json::from_str(include_str!("../fixtures/html-parity.json")).expect("valid fixtures"));
