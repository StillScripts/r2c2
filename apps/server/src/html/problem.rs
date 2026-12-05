use std::fmt;

use serde::Serialize;

/// Something wrong with a page's HTML, at the line where it starts.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Problem {
    pub line: u64,
    pub kind: ProblemKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// Blocks the save or publish.
    Error,
    /// Reported, but doesn't block.
    Warning,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "rule", rename_all = "kebab-case")]
pub enum ProblemKind {
    PageTitle,
    PageDescription,
    FormWithoutName,
    FormName,
    DuplicateForm { form: String },
    FieldWithoutName,
    DuplicateField { field: String },
}

impl Problem {
    pub fn severity(&self) -> Severity {
        Severity::Error
    }

    pub fn message(&self) -> String {
        match &self.kind {
            ProblemKind::PageTitle => "The page needs one non-empty <title>.".to_owned(),
            ProblemKind::PageDescription => {
                r#"The page can have one <meta name="description">, and it needs content."#.to_owned()
            }
            ProblemKind::FormWithoutName => "<site-form> needs a name attribute.".to_owned(),
            ProblemKind::FormName => {
                r#"Form names use lowercase letters, numbers and hyphens, like "contact-us"."#.to_owned()
            }
            ProblemKind::DuplicateForm { form } => format!(r#"There's already a form named "{form}" on this page."#),
            ProblemKind::FieldWithoutName => "Fields in a form need a name attribute.".to_owned(),
            ProblemKind::DuplicateField { field } => format!(r#"The form already has a field named "{field}"."#),
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Line {}: {}", self.line, self.message())
    }
}
