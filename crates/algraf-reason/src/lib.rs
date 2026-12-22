//! Reasoning over checked graphics. All facts are about a named relation.
//! Data-dependent checks are deliberately distinct from algebraic proofs.
mod pie;
mod points;
mod rewrite;

use algraf_data::{DataFrame, Table};
use algraf_semantics::position::{PositionIr, SourceSpaceIr};
use algraf_semantics::{
    ChartIr, ColumnRef, CoordsIr, SpaceDataRef, SpaceIr, SpaceLayerIr, StatScopeIr,
};
pub use points::{compare_points, PointTerm, Relation};
pub use rewrite::{certified_equal, optimize, Optimization};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Proven,
    Conditional,
    Checked,
    Refuted,
    Unknown,
}

#[derive(Debug, Clone, Serialize)]
pub struct Finding {
    pub property: String,
    pub status: Status,
    pub reason: String,
    pub conditions: Vec<String>,
    pub witness: Option<Value>,
}
impl Finding {
    pub fn new(property: &str, status: Status, reason: impl Into<String>) -> Self {
        Self {
            property: property.into(),
            status,
            reason: reason.into(),
            conditions: vec![],
            witness: None,
        }
    }
    pub fn witness(mut self, example: Value) -> Self {
        self.witness = Some(example);
        self
    }
    fn structural(name: &str, valid: bool, detail: impl Into<String>, actual: Value) -> Self {
        let result = Self::new(
            name,
            if valid {
                Status::Proven
            } else {
                Status::Refuted
            },
            detail,
        );
        if valid {
            result
        } else {
            result.witness(json!({"actual":actual}))
        }
    }
}

pub struct Inputs<'a> {
    pub ir: &'a ChartIr,
    pub primary: &'a dyn Table,
    pub tables: &'a HashMap<String, DataFrame>,
    pub source: &'a str,
    /// Host units per unit of child mass, explicitly supplied by the caller.
    pub unit_factor: f64,
}
impl Inputs<'_> {
    fn table(&self, data: &SpaceDataRef) -> Option<&dyn Table> {
        match data {
            SpaceDataRef::Primary => Some(self.primary),
            SpaceDataRef::Table(n) => self.tables.get(n).map(|x| x as &dyn Table),
            SpaceDataRef::Derived(_) => None,
        }
    }
}

fn table_name(d: &SpaceDataRef) -> String {
    match d {
        SpaceDataRef::Primary => "primary".into(),
        SpaceDataRef::Table(t) => format!("table {t}"),
        SpaceDataRef::Derived(t) => format!("derived {t}"),
    }
}
fn names(cols: &[ColumnRef]) -> Vec<String> {
    cols.iter().map(|c| c.name.clone()).collect()
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceReport {
    pub coordinates: String,
    pub projection: Option<String>,
    pub layer_groups: Vec<String>,
    pub index: usize,
    pub span: algraf_core::Span,
    pub expression: String,
    pub table: String,
    pub nested: bool,
    pub calls: Vec<String>,
    pub dimensions: usize,
    pub domains: Vec<String>,
    pub multiplicity: usize,
    pub groups: Vec<String>,
    pub panels: Vec<String>,
    pub order_by: Vec<String>,
    pub missing: String,
    pub observation_rule: String,
    pub point_count: Option<usize>,
    pub point_terms: Option<Vec<PointTerm>>,
    pub properties: Vec<Finding>,
    pub glyphs: Vec<pie::GlyphReport>,
}

#[derive(Debug, Serialize)]
pub struct Explanation {
    pub spaces: Vec<SpaceReport>,
    pub statistics: Vec<Value>,
}

fn rule(space: &SourceSpaceIr) -> String {
    if points::directed(&space.position) {
        "A connection requires both endpoints. Point emits two positions for each complete pair."
            .into()
    } else if matches!(&space.position, PositionIr::Product(v) if v.iter().any(|p|matches!(p,PositionIr::Extent(..))))
    {
        "Ordered bounds form one extent. Incomplete or reversed bounds omit the observation.".into()
    } else if matches!(space.position, PositionIr::Choice(_)) {
        "Tagged alternatives are independently valid. Traverse arms before rows.".into()
    } else if space
        .position
        .alternatives(4096)
        .is_some_and(|a| a.len() > 1)
    {
        "Expand independent alternatives within each row. An invalid cell removes only positions that use it.".into()
    } else {
        "One position per complete row in the selected population.".into()
    }
}

fn frame_fields(frame: &algraf_semantics::FrameIr, fields: &mut Vec<String>) {
    use algraf_semantics::FrameIr::*;
    match frame {
        Vector(c) => fields.push(c.name.clone()),
        Cartesian(parts) | Union(parts) => {
            for p in parts {
                frame_fields(p, fields);
            }
        }
        Nested { outer, inner } => {
            frame_fields(outer, fields);
            frame_fields(inner, fields);
        }
        Invalid => {}
    }
}

fn collect<'a>(spaces: &'a [SpaceIr], out: &mut Vec<&'a SpaceIr>) {
    for space in spaces {
        out.push(space);
        for layer in &space.layers {
            if let SpaceLayerIr::Glyph(g) = layer {
                collect(&g.child_spaces, out);
            }
        }
    }
}

pub fn explain(input: &Inputs<'_>) -> Explanation {
    let mut lowered = vec![];
    collect(&input.ir.spaces, &mut lowered);
    let mut spaces = vec![];
    for (i, s) in input.ir.source_spaces.iter().enumerate() {
        let mut glyphs = vec![];
        // Ordinary layers inherit the space span. A lowered statistic
        // instead carries its geometry call's narrower span inside it.
        let rendered = lowered
            .iter()
            .filter(|p| s.span.start <= p.span.start && p.span.end <= s.span.end);
        let mut coordinates = "unavailable".to_string();
        let mut projection = None;
        let mut layer_groups = vec![];
        for host in rendered {
            coordinates = coordinate_system(host).into();
            projection.clone_from(&host.projection);
            for layer in host.geometries() {
                for m in &layer.mappings {
                    if m.aesthetic == algraf_semantics::PropertyKey::Group
                        && !layer_groups.contains(&m.column.name)
                    {
                        layer_groups.push(m.column.name.clone());
                    }
                }
            }
            for layer in &host.layers {
                if let SpaceLayerIr::Glyph(g) = layer {
                    glyphs.push(pie::inspect(input, s, host, g));
                }
            }
        }
        let domains = s.position.domains().unwrap_or_default();
        let mut properties = vec![];
        let table = (!s.nested).then(|| input.table(&s.data)).flatten();
        let point_count = points::inspect(s, table, &mut properties);
        spaces.push(SpaceReport {
            index: i + 1,
            coordinates,
            projection,
            layer_groups,
            span: s.expression,
            expression: input
                .source
                .get(s.expression.start..s.expression.end)
                .unwrap_or_default()
                .trim()
                .to_string(),
            table: table_name(&s.data),
            nested: s.nested,
            calls: s.calls.clone(),
            dimensions: domains.len(),
            domains: domains.iter().map(|d| format!("{d:?}")).collect(),
            multiplicity: s.position.alternatives(4096).map_or(0, |v| v.len()),
            groups: names(&s.traversal.groups),
            panels: names(&s.family),
            order_by: names(&s.traversal.order),
            missing: format!("{:?}", s.traversal.missing).to_lowercase(),
            observation_rule: rule(s),
            point_count,
            point_terms: points::terms(s, &mut Default::default()),
            properties,
            glyphs,
        });
    }
    let statistics = input
        .ir
        .derived_tables
        .iter()
        .map(|d| {
            let scope = match &d.scope {
                StatScopeIr::Chart => "chart",
                StatScopeIr::Space => "space",
                StatScopeIr::Glyph { .. } => "glyph",
            };
            let mut fields = vec![];
            frame_fields(&d.stat.input, &mut fields);
            let mut groups = names(&d.groups);
            if let algraf_semantics::StatOptionsIr::Summary { by, .. } = &d.stat.options {
                groups.extend(names(by));
            }
            if d.stat.kind() == algraf_semantics::StatKind::Bin
                && fields.len() == 2
                && !groups.contains(&fields[1])
            {
                groups.push(fields[1].clone());
            }
            let mut stat = json!({
                "statistic":d.stat.kind().display_name(), "output":d.name,
                "input":table_name(&d.data), "fields":fields, "scope":scope, "groups":groups,
                "panel":d.panel.as_ref().map(|p| &p.name)
            });
            if let algraf_semantics::StatOptionsIr::Partition { steps } = &d.stat.options {
                stat["steps"] = Value::Array(steps.iter().map(|step| json!({
                    "axis":step.axis.name(), "key":step.key.name, "weight":step.weight.as_ref().map(|w| &w.name)
                })).collect());
            }
            stat
        })
        .collect();
    Explanation { spaces, statistics }
}

pub(crate) fn coordinate_system(space: &SpaceIr) -> &'static str {
    match space.coords {
        CoordsIr::Polar { .. } => "polar",
        _ if space.projection.is_some() => "geographic",
        _ => "cartesian",
    }
}

#[derive(Debug, Clone)]
pub enum Requirement {
    Dimensions(usize),
    Multiplicity(usize),
    Count(usize),
    Group(String),
    Panel(String),
    Named(String),
}

impl std::str::FromStr for Requirement {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let invalid =
            || format!("unknown or malformed requirement `{s}` (see algraf verify --help)");
        match s.split_once('=') {
            Some(("dimensions", n)) => Ok(Self::Dimensions(n.parse().map_err(|_| invalid())?)),
            Some(("multiplicity", n)) => Ok(Self::Multiplicity(n.parse().map_err(|_| invalid())?)),
            Some(("point-count", n)) => Ok(Self::Count(n.parse().map_err(|_| invalid())?)),
            Some(("grouped-by", n)) if !n.is_empty() => Ok(Self::Group(n.into())),
            Some(("faceted-by", n)) if !n.is_empty() => Ok(Self::Panel(n.into())),
            None if algraf_semantics::discovery::REQUIREMENTS
                .iter()
                .any(|(name, arg, _)| *name == s && arg.is_empty()) =>
            {
                Ok(Self::Named(s.into()))
            }
            _ => Err(invalid()),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Check {
    pub space: Option<usize>,
    pub glyph: Option<String>,
    #[serde(flatten)]
    pub finding: Finding,
}

impl Explanation {
    pub fn verify(&self, only: Option<usize>, requested: &[Requirement]) -> Vec<Check> {
        let mut out = vec![];
        let selected = || {
            self.spaces
                .iter()
                .filter(|s| only.is_none() || only == Some(s.index))
        };
        if requested.is_empty() {
            for s in selected() {
                for finding in &s.properties {
                    if finding.property != "independent-observations" {
                        out.push(Check {
                            space: Some(s.index),
                            glyph: None,
                            finding: finding.clone(),
                        });
                    }
                }
                for g in &s.glyphs {
                    for finding in &g.properties {
                        out.push(Check {
                            space: Some(s.index),
                            glyph: Some(g.name.clone()),
                            finding: finding.clone(),
                        });
                    }
                }
            }
        }
        for req in requested {
            let before = out.len();
            for s in selected() {
                let mut add = |finding| {
                    out.push(Check {
                        space: Some(s.index),
                        glyph: None,
                        finding,
                    })
                };
                match req {
                    Requirement::Dimensions(n) => add(Finding::structural(
                        &format!("dimensions={n}"),
                        s.dimensions == *n,
                        format!("{} physical axes", s.dimensions),
                        json!(s.dimensions),
                    )),
                    Requirement::Multiplicity(n) => add(Finding::structural(
                        &format!("multiplicity={n}"),
                        s.multiplicity == *n,
                        format!("{} observations per complete row", s.multiplicity),
                        json!(s.multiplicity),
                    )),
                    Requirement::Group(key) => add(Finding::structural(
                        &format!("grouped-by={key}"),
                        s.groups.contains(key),
                        format!("Groups {:?}", s.groups),
                        json!(s.groups),
                    )),
                    Requirement::Panel(key) => add(Finding::structural(
                        &format!("faceted-by={key}"),
                        s.panels.contains(key),
                        format!("Panels {:?}", s.panels),
                        json!(s.panels),
                    )),
                    Requirement::Count(n) if s.calls.iter().any(|c| c == "Point") => {
                        let prop = format!("point-count={n}");
                        add(match s.point_count {
                            Some(actual) if actual == *n => Finding::new(
                                &prop,
                                Status::Checked,
                                format!("{actual} valid positions on this input"),
                            ),
                            Some(actual) => Finding::new(
                                &prop,
                                Status::Refuted,
                                format!("{actual} valid positions on this input"),
                            )
                            .witness(json!({"expected":n,"actual":actual})),
                            None => Finding::new(
                                &prop,
                                Status::Unknown,
                                "Point selection or position shape is unsupported",
                            ),
                        });
                    }
                    Requirement::Count(_) => {}
                    Requirement::Named(name) => {
                        for f in s.properties.iter().filter(|f| f.property == *name) {
                            add(f.clone());
                        }
                        for g in &s.glyphs {
                            for f in g.properties.iter().filter(|f| f.property == *name) {
                                out.push(Check {
                                    space: Some(s.index),
                                    glyph: Some(g.name.clone()),
                                    finding: f.clone(),
                                });
                            }
                        }
                    }
                }
            }
            if before == out.len() {
                let property = match req {
                    Requirement::Named(n) => n.clone(),
                    Requirement::Count(n) => format!("point-count={n}"),
                    _ => format!("{req:?}"),
                };
                out.push(Check {
                    space: only,
                    glyph: None,
                    finding: Finding::new(
                        &property,
                        Status::Unknown,
                        "No applicable site in the selection",
                    ),
                });
            }
        }
        if out.is_empty() {
            out.push(Check {
                space: only,
                glyph: None,
                finding: Finding::new(
                    "audit",
                    Status::Unknown,
                    "No automatic checks apply. Supply --require.",
                ),
            });
        }
        out
    }
}

/// Compare the ordered, typed computation under common input bindings.
/// Prefer a concrete data witness to a structural one. Differences outside
/// this vocabulary remain unknown, even when source text differs.
pub fn compare_semantics(left: &Inputs<'_>, right: &Inputs<'_>) -> Finding {
    if certified_equal(left.source, right.source) {
        return Finding::new(
            "semantic",
            Status::Proven,
            "Same normalized program under identical input bindings",
        );
    }
    let points = compare_points(left.ir, right.ir, Relation::Semantic);
    if points.status == Status::Refuted {
        return points;
    }
    let a = explain(left);
    let b = explain(right);
    let difference = |role: &str, x: Value, y: Value| {
        Finding::new(
            "semantic",
            Status::Refuted,
            format!("Different {role} in the ordered computation"),
        )
        .witness(json!({"role":role,"left":x,"right":y}))
    };
    if a.spaces.len() != b.spaces.len() {
        return difference("space count", json!(a.spaces.len()), json!(b.spaces.len()));
    }
    for (l, r) in a.spaces.iter().zip(&b.spaces) {
        for (x, y) in l.glyphs.iter().zip(&r.glyphs) {
            if x.encoding != y.encoding {
                let shape = |g: &pie::GlyphReport| json!({"encoding":g.encoding,"field":g.measure,"sharesOnSuppliedData":g.shares});
                return difference("glyph size roles", shape(x), shape(y));
            }
        }
        for (role, x, y) in [
            (
                "physical dimensions",
                json!(l.dimensions),
                json!(r.dimensions),
            ),
            (
                "coordinate systems",
                json!(l.coordinates),
                json!(r.coordinates),
            ),
            ("projections", json!(l.projection), json!(r.projection)),
            ("layer groups", json!(l.layer_groups), json!(r.layer_groups)),
            ("panel keys", json!(l.panels), json!(r.panels)),
            ("traversal groups", json!(l.groups), json!(r.groups)),
            ("ordering keys", json!(l.order_by), json!(r.order_by)),
            ("missing-value policies", json!(l.missing), json!(r.missing)),
            (
                "occurrences per row",
                json!(l.multiplicity),
                json!(r.multiplicity),
            ),
        ] {
            if x != y {
                return difference(role, x, y);
            }
        }
    }
    Finding::new(
        "semantic",
        Status::Unknown,
        "No certified identity or distinguishing structural or positional witness. \
         Try --relation points or --relation svg for a narrower question.",
    )
}
