//! Offline discovery shared by the native CLI and browser editor service.
//! The index holds metadata and references to bundled inputs. Only a resolved
//! example returns source and data, so ordinary queries stay small.
mod catalog;
mod examples;
mod registry;
mod search;

use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;

#[derive(Clone, Debug, Serialize)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub summary: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub symbol: Option<&'static str>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Bundle {
    pub filename: &'static str,
    pub source: &'static str,
    pub files: BTreeMap<&'static str, &'static str>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Topic {
    #[serde(flatten)]
    pub item: Item,
    pub sections: Vec<(String, String)>,
    pub related: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub example: Option<Bundle>,
    #[serde(skip)]
    aliases: Vec<String>,
    #[serde(skip)]
    keywords: String,
    #[serde(skip)]
    parent: String,
}

impl Topic {
    fn new(id: &str, title: &str, summary: &str) -> Self {
        Self {
            item: Item {
                id: id.into(),
                title: title.into(),
                summary: summary.into(),
                symbol: None,
            },
            parent: id.rsplit_once('.').map_or("", |(p, _)| p).into(),
            sections: vec![],
            related: vec![],
            aliases: vec![],
            keywords: String::new(),
            example: None,
        }
    }
    fn section(mut self, name: &str, value: impl Into<String>) -> Self {
        self.sections.push((name.into(), value.into()));
        self
    }
    fn links(mut self, ids: &str) -> Self {
        self.related
            .extend(ids.split_whitespace().map(String::from));
        self
    }
    fn aliases(mut self, names: &[&str]) -> Self {
        self.aliases.extend(names.iter().map(|s| s.to_string()));
        self
    }
    fn words(mut self, words: &str) -> Self {
        self.keywords = words.into();
        self
    }
}

#[derive(Debug, Serialize)]
pub struct Response {
    pub version: &'static str,
    pub kind: &'static str,
    pub items: Vec<Item>,
    pub total: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub topic: Option<Topic>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl Response {
    fn new(kind: &'static str, items: Vec<Item>) -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION"),
            kind,
            total: items.len(),
            items,
            topic: None,
            error: None,
        }
    }
    fn error(message: &str) -> Self {
        Self {
            error: Some(message.into()),
            ..Self::new("error", vec![])
        }
    }
}

struct Catalog {
    topics: Vec<Topic>,
    index: Vec<search::Entry>,
}

fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let mut topics = catalog::topics();
        registry::add_topics(&mut topics);
        examples::add_examples(&mut topics);
        let index = topics.iter().map(search::Entry::new).collect();
        Catalog { topics, index }
    })
}

/// Return a topic, the top-level index, or a bounded list of matches.
pub fn describe(topic: Option<&str>, search: Option<&str>, limit: Option<usize>) -> Response {
    if topic.is_some() && search.is_some() {
        return Response::error("Choose a topic or a search query.");
    }
    if limit.is_some() && search.is_none() {
        return Response::error("--limit requires --search.");
    }
    let limit = limit.unwrap_or(10);
    if !(1..=50).contains(&limit) {
        return Response::error("Choose a search limit between 1 and 50.");
    }
    let query = topic.or(search).map(str::trim);
    if query.is_some_and(|q| q.is_empty() || q.len() > 512) {
        return Response::error("Supply a nonempty topic or search query of at most 512 bytes.");
    }
    let catalog = catalog();
    if let Some(text) = search {
        let mut results = search::rank(catalog, text.trim());
        let total = results.len();
        results.truncate(limit);
        return Response {
            total,
            ..Response::new("search", results)
        };
    }
    let children = |id: &str| {
        catalog
            .topics
            .iter()
            .filter(|t| t.parent == id)
            .map(|t| t.item.clone())
            .collect()
    };
    let Some(id) = query else {
        return Response::new("index", children(""));
    };
    if let Some(page) = catalog
        .topics
        .iter()
        .find(|t| t.item.id.eq_ignore_ascii_case(id))
        .or_else(|| {
            catalog
                .topics
                .iter()
                .find(|t| t.aliases.iter().any(|a| a.eq_ignore_ascii_case(id)))
        })
    {
        return Response {
            topic: Some(page.clone()),
            ..Response::new("topic", children(&page.item.id))
        };
    }
    let mut response = Response::error(&format!(
        "Unknown topic {id:?}. Try algraf describe --search {id:?}."
    ));
    if let Some(suggestion) =
        algraf_core::closest(id, catalog.topics.iter().map(|t| t.item.id.as_str()))
    {
        response.items = catalog
            .topics
            .iter()
            .filter(|t| t.item.id == suggestion)
            .map(|t| t.item.clone())
            .collect();
    } else {
        response.items = search::rank(catalog, id);
        response.items.truncate(4);
    }
    response.total = response.items.len();
    response
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn catalog_is_reachable_and_links_are_valid() {
        let mut ids = HashSet::new();
        for t in &catalog().topics {
            for key in std::iter::once(&t.item.id).chain(&t.aliases) {
                assert!(
                    ids.insert(key.to_ascii_lowercase()),
                    "duplicate lookup key {key}"
                );
            }
            assert!(!t.item.summary.is_empty(), "{}", t.item.id);
            for other in t
                .related
                .iter()
                .chain(std::iter::once(&t.parent))
                .filter(|s| !s.is_empty())
            {
                assert!(
                    catalog().topics.iter().any(|p| p.item.id == *other),
                    "{} references {other}",
                    t.item.id
                );
            }
        }
        for code in algraf_core::all_codes() {
            let page = describe(Some(code.as_str()), None, None).topic.unwrap();
            assert_eq!(page.item.title, code.as_str());
            assert_ne!(page.item.summary, "Uncatalogued diagnostic", "{code}");
        }
    }

    // Independent list of accepted source programs. This deliberately does
    // not traverse the registry to construct the expected set.
    const PUBLIC: &str = "Bin Smooth StepVertices JitterPoints VectorEndpoints CurveSample
        IntervalSegments IntervalRects IntervalMiddles Bin2D HexBin Summary2D SummaryHex
        ContourLines ContourBands Density2D Density2DContours Density2DBands Distinct
        Partition Ecdf Qq Summary SummaryBin Cut Centroid Simplify SpatialJoin";

    fn missing_reference(topics: &[Topic]) -> Option<&str> {
        let ids: HashSet<_> = topics.iter().map(|t| t.item.id.as_str()).collect();
        topics
            .iter()
            .flat_map(|t| t.related.iter())
            .find(|id| !ids.contains(id.as_str()))
            .map(String::as_str)
    }

    #[test]
    fn every_public_transform_reaches_the_editor_and_catalog() {
        use algraf_semantics::{discovery::DERIVE_STATS, registry};
        let actual = DERIVE_STATS
            .iter()
            .map(|k| k.display_name())
            .collect::<Vec<_>>();
        assert_eq!(actual, PUBLIC.split_whitespace().collect::<Vec<_>>());
        let expected = PUBLIC
            .split_whitespace()
            .map(|n| format!("statistics.{}", n.to_lowercase()))
            .collect::<HashSet<_>>();
        let pages = catalog()
            .topics
            .iter()
            .filter(|t| t.item.id.starts_with("statistics."))
            .map(|t| t.item.id.clone())
            .collect::<HashSet<_>>();
        assert_eq!(expected, pages);
        let mut broken = pages.clone();
        broken.remove("statistics.smooth");
        assert_ne!(expected, broken);
        for name in actual {
            let prefix = format!("Derive t = {name}(");
            let sig = crate::signature::signature_help_at(&prefix, prefix.len()).unwrap();
            let def = registry::transform(name).unwrap();
            let info = &sig.signatures[0];
            assert_eq!(
                info.label,
                format!(
                    "{name}({})",
                    def.parameters().collect::<Vec<_>>().join(", ")
                )
            );
            let topic = describe(
                Some(&format!("statistics.{}", name.to_lowercase())),
                None,
                None,
            )
            .topic
            .unwrap();
            assert!(
                topic
                    .sections
                    .iter()
                    .any(|(k, v)| k == "Syntax" && v == def.example),
                "{name}"
            );
            for arg in def.args {
                assert!(
                    topic
                        .sections
                        .iter()
                        .any(|(k, v)| k == arg.name && v.contains(arg.doc)),
                    "{name}.{}",
                    arg.name
                );
            }
        }
        for name in ["Split", "Count", "Density", "Boxplot"] {
            let prefix = format!("Derive t = {name}(");
            assert!(crate::signature::signature_help_at(&prefix, prefix.len()).is_none());
        }
        assert!(missing_reference(&catalog().topics).is_none());
        let broken = Topic::new("test", "broken", "fixture").links("missing.topic");
        assert_eq!(missing_reference(&[broken]), Some("missing.topic"));
    }
}
