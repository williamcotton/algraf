//! Small inverted vocabulary per page. Search has no external input, random
//! weights, or network dependence. Rank direct names ahead of concept matches.
use super::{Catalog, Item, Topic};
use std::collections::BTreeMap;

fn tokens(text: &str) -> Vec<String> {
    let lower = text.to_lowercase();
    lower
        .split(|c: char| !c.is_alphanumeric())
        .filter_map(|s| {
            let word = match s {
                "" | "a" | "an" | "the" | "of" | "to" | "on" | "in" | "i" | "how" | "do"
                | "and" | "for" | "with" | "as" | "my" | "show" | "draw" | "create" | "make"
                | "using" | "plot" | "plots" | "chart" | "charts" | "graph" | "graphs"
                | "algraf" => return None,
                "pies" | "pizza" => "pie",
                "donuts" | "doughnut" | "doughnuts" => "donut",
                "geo" | "maps" | "geographic" | "geographical" | "mapping" | "geography" => "map",
                "paired" | "pairs" | "pairing" => "pair",
                "observations" | "measurements" | "readings" | "measurement" => "observation",
                "facet" | "facets" | "faceted" | "faceting" | "panels" => "panel",
                "groups" | "grouping" | "grouped" => "group",
                "colour" | "colours" | "colors" => "color",
                "missing" | "nulls" | "na" | "nan" => "null",
                "series" | "axis" | "statistics" | "analysis" | "class" | "values" => s,
                _ if s.len() > 3 && s.ends_with('s') => &s[..s.len() - 1],
                _ => s,
            };
            Some(word.into())
        })
        .collect()
}

pub(super) struct Entry {
    terms: BTreeMap<String, usize>,
    names: Vec<String>,
    phrases: String,
}
impl Entry {
    pub(super) fn new(t: &Topic) -> Self {
        let mut terms = BTreeMap::new();
        let mut add = |text: &str, weight: usize| {
            for word in tokens(text) {
                let score = terms.entry(word).or_insert(0);
                *score = (*score).max(weight);
            }
        };
        let mut names = vec![t.item.id.to_lowercase(), t.item.title.to_lowercase()];
        names.extend(t.aliases.iter().map(|s| s.to_lowercase()));
        for name in names.iter().take(2) {
            add(name, 12);
        }
        add(&t.keywords, 11);
        add(&t.item.summary, 6);
        for (key, value) in &t.sections {
            add(key, 3);
            add(value, 2);
        }
        // Use the same normalization for phrases as for individual terms.
        // Keep field boundaries so the end of a title cannot join its summary.
        let phrases = [&t.item.title, &t.item.summary, &t.keywords]
            .map(|text| format!(" {} ", tokens(text).join(" ")))
            .join("\n");
        Self {
            terms,
            names,
            phrases,
        }
    }
    fn score(&self, query: &str, words: &[String], phrase: Option<&str>) -> usize {
        if self.names.iter().any(|n| n == query) {
            return 100_000;
        }
        let mut hits = 0;
        let mut sum = if phrase.is_some_and(|p| self.phrases.contains(p)) {
            5
        } else {
            0
        };
        for word in words {
            if let Some(weight) = self.terms.get(word) {
                sum += weight;
                hits += 1;
            } else if word.len() >= 4 && self.terms.keys().any(|t| t.starts_with(word)) {
                sum += 1;
            }
        }
        // Prefer broad coverage of a multi-word intent to repetitions of
        // a single word. Keep rare partial matches for exploratory queries.
        sum + 4 * hits * hits
    }
}

pub(super) fn rank(catalog: &Catalog, query: &str) -> Vec<Item> {
    let query = query.to_lowercase();
    let mut words = tokens(&query);
    let phrase = (words.len() > 1).then(|| format!(" {} ", words.join(" ")));
    words.sort();
    words.dedup();
    let mut scores: Vec<_> = catalog
        .index
        .iter()
        .enumerate()
        .filter_map(|(i, e)| {
            let score = e.score(&query, &words, phrase.as_deref());
            (score > 0).then_some((std::cmp::Reverse(score), i))
        })
        .collect();
    scores.sort_unstable();
    scores
        .into_iter()
        .map(|(_, i)| catalog.topics[i].item.clone())
        .collect()
}
