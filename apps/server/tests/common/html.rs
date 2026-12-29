use app::html::{Pipeline, StructureIssue};

/// Stands in for the pipeline Worker, giving fixed answers.
#[derive(Default)]
pub struct Replay {
    /// Classes the theme can't compile.
    pub invalid_classes: Vec<String>,
    pub structure: Vec<StructureIssue>,
    /// When set, the classes the CSS compile must be sent, in order.
    pub classes: Option<Vec<String>>,
    /// What Tailwind compiles, before the page's own CSS.
    pub css: String,
    /// What Tailwind says about the theme.
    pub theme_problem: Option<String>,
}

impl Pipeline for Replay {
    async fn invalid_classes(&self, _theme_css: &str, classes: &[String]) -> laravel::Result<Vec<String>> {
        Ok(classes
            .iter()
            .filter(|class| self.invalid_classes.contains(class))
            .cloned()
            .collect())
    }

    async fn compile_css(&self, _theme_css: &str, classes: &[String], page_css: &str) -> laravel::Result<String> {
        if let Some(expected) = &self.classes {
            assert_eq!(classes, expected, "the classes sent to Tailwind");
        }
        Ok(self.css.clone() + page_css)
    }

    async fn validate_structure(&self, _html: &str) -> laravel::Result<Vec<StructureIssue>> {
        Ok(self.structure.clone())
    }

    async fn theme_problem(&self, _theme_css: &str) -> laravel::Result<Option<String>> {
        Ok(self.theme_problem.clone())
    }
}

/// Element ids `id0`, `id1` and so on, or the given ones in turn.
pub fn counter(ids: Option<Vec<String>>) -> impl FnMut() -> String {
    let mut n = 0;
    move || {
        let id = match &ids {
            Some(ids) => ids[n].clone(),
            None => format!("id{n}"),
        };
        n += 1;
        id
    }
}

pub fn css_url(hash: &str) -> String {
    format!("/assets/{hash}.css")
}
