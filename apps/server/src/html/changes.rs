use serde::Serialize;

use super::outline::{FormDefinition, PageOutline};

/// One difference between neighbouring versions of a page, for the history view.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "change", rename_all = "snake_case")]
pub enum Change {
    TitleChanged { from: String, to: String },
    DescriptionChanged,
    FormAdded { form: String },
    FormRemoved { form: String },
    FieldAdded { form: String, field: String },
    FieldRemoved { form: String, field: String },
}

impl PageOutline {
    /// What changed from `previous` to this outline. Forms and fields are matched by name.
    pub fn changes_since(&self, previous: &PageOutline) -> Vec<Change> {
        let mut changes = Vec::new();

        if self.title != previous.title {
            changes.push(Change::TitleChanged {
                from: previous.title.clone(),
                to: self.title.clone(),
            });
        }
        if self.description != previous.description {
            changes.push(Change::DescriptionChanged);
        }

        for form in &self.forms {
            let form_name = form.name.clone();
            let Some(before) = find(&previous.forms, &form.name) else {
                changes.push(Change::FormAdded { form: form_name });
                continue;
            };
            for field in &form.fields {
                if !before.fields.iter().any(|old| old.name == field.name) {
                    changes.push(Change::FieldAdded {
                        form: form_name.clone(),
                        field: field.name.clone(),
                    });
                }
            }
            for field in &before.fields {
                if !form.fields.iter().any(|new| new.name == field.name) {
                    changes.push(Change::FieldRemoved {
                        form: form_name.clone(),
                        field: field.name.clone(),
                    });
                }
            }
        }
        for form in &previous.forms {
            if find(&self.forms, &form.name).is_none() {
                changes.push(Change::FormRemoved {
                    form: form.name.clone(),
                });
            }
        }

        changes
    }
}

fn find<'a>(forms: &'a [FormDefinition], name: &str) -> Option<&'a FormDefinition> {
    forms.iter().find(|form| form.name == name)
}
