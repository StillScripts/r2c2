//! Guides to building sections, themes and shared parts, which assistants load as MCP skills or read with the
//! `get_guide` tool (ADR-049).

use std::sync::LazyLock;

use rmcp::ErrorData;
use rmcp::model::{
    CacheScope, GetSkillResult, ListResourcesResult, ListSkillsResult, ReadResourceResult, Resource, ResourceContents,
    Skill, SkillFrontmatter, SkillResource, SkillResources,
};
use schemars::JsonSchema;
use serde::Serialize;

const SOURCES: [&str; 5] = [
    include_str!("../resources/mcp/skills/faq-section/SKILL.md"),
    include_str!("../resources/mcp/skills/hero-section/SKILL.md"),
    include_str!("../resources/mcp/skills/services-section/SKILL.md"),
    include_str!("../resources/mcp/skills/shared-parts/SKILL.md"),
    include_str!("../resources/mcp/skills/site-theme/SKILL.md"),
];

const MARKDOWN: &str = "text/markdown";

/// How long a client may keep a guide before asking again. They only change with a release.
const TTL_MS: u64 = 60 * 60 * 1000;

static GUIDES: LazyLock<Vec<Guide>> = LazyLock::new(|| {
    SOURCES
        .into_iter()
        .map(|source| Guide::parse(source).expect("a guide starts with its name and description"))
        .collect()
});

pub fn all() -> &'static [Guide] {
    &GUIDES
}

/// A guide, which serialises without its text.
#[derive(Debug, Serialize, JsonSchema)]
pub struct Guide {
    pub name: &'static str,
    /// What it's for and when to load it.
    pub description: &'static str,
    /// The text after the frontmatter.
    #[serde(skip)]
    pub body: &'static str,
    #[serde(skip)]
    source: &'static str,
}

impl Guide {
    /// Reads frontmatter of exactly a `name` and a `description`, each on one line.
    fn parse(source: &'static str) -> Option<Self> {
        let (frontmatter, body) = source.strip_prefix("---\n")?.split_once("\n---\n")?;
        let (name, description) = frontmatter.split_once('\n')?;

        Some(Self {
            name: name.strip_prefix("name: ")?,
            description: description.strip_prefix("description: ")?,
            body: body.trim_start(),
            source,
        })
    }

    fn uri(&self) -> String {
        format!("skill://{}/SKILL.md", self.name)
    }

    fn skill(&self) -> Skill {
        Skill::new(
            self.uri(),
            SkillFrontmatter::new(self.name, self.description),
            SkillResources::Files(vec![SkillResource::from_bytes(self.uri(), self.source.as_bytes())]),
        )
    }
}

fn at(uri: &str) -> Option<&'static Guide> {
    all().iter().find(|guide| guide.uri() == uri)
}

pub fn list_skills() -> ListSkillsResult {
    ListSkillsResult::with_all_items(all().iter().map(Guide::skill).collect())
        .with_ttl_ms(TTL_MS)
        .with_cache_scope(CacheScope::Public)
}

pub fn get_skill(uri: &str) -> Result<GetSkillResult, ErrorData> {
    let guide = at(uri).ok_or_else(|| ErrorData::invalid_params(format!("There's no skill at {uri}."), None))?;

    Ok(GetSkillResult::new(guide.skill())
        .with_ttl_ms(TTL_MS)
        .with_cache_scope(CacheScope::Public))
}

pub fn list_resources() -> ListResourcesResult {
    let resources = all()
        .iter()
        .map(|guide| {
            Resource::new(guide.uri(), guide.name)
                .with_description(guide.description)
                .with_mime_type(MARKDOWN)
        })
        .collect();

    ListResourcesResult::with_all_items(resources)
        .with_ttl_ms(TTL_MS)
        .with_cache_scope(CacheScope::Public)
}

pub fn read_resource(uri: &str) -> Result<ReadResourceResult, ErrorData> {
    let guide = at(uri).ok_or_else(|| ErrorData::resource_not_found(format!("There's nothing at {uri}."), None))?;

    Ok(
        ReadResourceResult::new(vec![ResourceContents::text(guide.source, uri).with_mime_type(MARKDOWN)])
            .with_ttl_ms(TTL_MS)
            .with_cache_scope(CacheScope::Public),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::INSTRUCTIONS;

    #[test]
    fn every_guide_is_served_and_in_the_instructions() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/resources/mcp/skills");
        let mut names: Vec<_> = std::fs::read_dir(folder)
            .expect("the guides")
            .map(|entry| entry.expect("a guide").file_name().into_string().expect("a name"))
            .collect();
        names.sort();

        assert_eq!(names, all().iter().map(|guide| guide.name).collect::<Vec<_>>());
        for name in names {
            assert!(INSTRUCTIONS.contains(&format!("`{name}`")), "{name}");
        }
    }

    /// Claude Code cuts a server's instructions off after this many characters.
    #[test]
    fn the_instructions_fit_in_claude_code() {
        let length = INSTRUCTIONS.chars().count();
        assert!(length <= 4096, "{length} characters");
    }

    #[test]
    fn every_guide_is_a_valid_skill() {
        for guide in all() {
            guide.skill().validate().expect("a valid skill");
            // Plain YAML text, which every client reads the same way.
            assert!(!guide.description.contains(": ") && !guide.description.contains(" #"));
            assert!(guide.source.len() < 16 * 1024, "{} is too long to load", guide.name);
        }
    }
}
