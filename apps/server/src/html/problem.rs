use std::fmt;

/// Something wrong with a page's HTML, at the line where it starts.
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub line: u64,
    pub kind: ProblemKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    /// Blocks the save or publish.
    Error,
    /// Reported, but doesn't block.
    Warning,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ProblemKind {
    PageTitle,
    PageDescription,
    FormWithoutName,
    FormName,
    DuplicateForm { form: String },
    FieldWithoutName,
    DuplicateField { field: String },
}

impl ProblemKind {
    /// The rule id `packages/html` reports the same problem under.
    pub fn rule(&self) -> &'static str {
        match self {
            Self::PageTitle => "page-title",
            Self::PageDescription => "page-description",
            _ => "site-form",
        }
    }

    pub fn severity(&self) -> Severity {
        Severity::Error
    }
}

impl fmt::Display for ProblemKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PageTitle => f.write_str("The page needs one non-empty <title>."),
            Self::PageDescription => {
                f.write_str(r#"The page can have one <meta name="description">, and it needs content."#)
            }
            Self::FormWithoutName => f.write_str("<site-form> needs a name attribute."),
            Self::FormName => {
                f.write_str(r#"Form names use lowercase letters, numbers and hyphens, like "contact-us"."#)
            }
            Self::DuplicateForm { form } => write!(f, r#"There's already a form named "{form}" on this page."#),
            Self::FieldWithoutName => f.write_str("Fields in a form need a name attribute."),
            Self::DuplicateField { field } => write!(f, r#"The form already has a field named "{field}"."#),
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Line {}: {}", self.line, self.kind)
    }
}
