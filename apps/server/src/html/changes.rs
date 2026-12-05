use super::outline::{FormDefinition, FormField, PageOutline};

/// One difference between neighbouring versions of a page, for the history view.
#[derive(Clone, Debug, PartialEq)]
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
            let Some(before) = find(&previous.forms, &form.name) else {
                changes.push(Change::FormAdded {
                    form: form.name.clone(),
                });
                continue;
            };
            for field in names_missing(&form.fields, &before.fields) {
                changes.push(Change::FieldAdded {
                    form: form.name.clone(),
                    field,
                });
            }
            for field in names_missing(&before.fields, &form.fields) {
                changes.push(Change::FieldRemoved {
                    form: form.name.clone(),
                    field,
                });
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

/// Names of the fields in `fields` that `other` doesn't have.
fn names_missing(fields: &[FormField], other: &[FormField]) -> Vec<String> {
    fields
        .iter()
        .filter(|field| !other.iter().any(|old| old.name == field.name))
        .map(|field| field.name.clone())
        .collect()
}

fn find<'a>(forms: &'a [FormDefinition], name: &str) -> Option<&'a FormDefinition> {
    forms.iter().find(|form| form.name == name)
}
