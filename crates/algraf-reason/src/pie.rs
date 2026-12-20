use crate::{coordinate_system, Finding, Inputs, Status};
use algraf_data::{DataValueRef as V, Table};
use algraf_semantics::{
    position::SourceSpaceIr, CoordsIr, FrameIr, GeometryKind, GlyphCallIr, GlyphSizeIr,
    PolarThetaIr, PropertyKey, SettingValue, SpaceIr, SpaceLayerIr,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::{collections::BTreeMap, f64::consts::PI};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GlyphReport {
    pub name: String,
    pub parent: String,
    pub children: Vec<String>,
    pub keys: Vec<(String, String)>,
    pub scales: String,
    pub encoding: String,
    pub measure: Option<String>,
    pub angular_measure: Option<String>,
    pub category: Option<String>,
    pub domain: Option<(f64, f64)>,
    pub inferred_maximum: bool,
    pub unit_factor: f64,
    pub host_count: usize,
    pub area_per_host_unit: Option<f64>,
    pub shares: Vec<Share>,
    pub properties: Vec<Finding>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Share {
    pub category: String,
    pub mass: f64,
    pub area: f64,
    pub mass_fraction: f64,
    pub area_fraction: f64,
}
const CHECKS: [&str; 5] = [
    "matching-totals",
    "unsaturated-scale",
    "local-normalization",
    "additive-area",
    "category-area",
];

impl GlyphReport {
    fn unknown(mut self, why: &str) -> Self {
        self.properties = CHECKS
            .iter()
            .map(|k| Finding::new(k, Status::Unknown, why))
            .collect();
        self
    }
}

fn number(t: &dyn Table, field: &str, row: usize) -> Option<f64> {
    match t.value(field, row)? {
        V::Float(f) if f.is_finite() && f >= 0. => Some(f),
        V::Int(i) if (0..=9_007_199_254_740_992).contains(&i) => Some(i as f64),
        _ => None,
    }
}
fn label(t: &dyn Table, c: &str, r: usize) -> Option<String> {
    match t.value(c, r)? {
        V::String(v) => Some(v.into()),
        V::Bool(v) => Some(v.to_string()),
        V::Int(v) => Some(v.to_string()),
        V::Float(v) if v.is_finite() => Some(v.to_string()),
        _ => None,
    }
}
fn checked(prop: &str, reason: &str, violation: Option<Value>) -> Finding {
    match violation {
        None => Finding::new(prop, Status::Checked, reason),
        Some(v) => Finding::new(
            prop,
            Status::Refuted,
            v["reason"]
                .as_str()
                .unwrap_or("Violation on supplied input"),
        )
        .witness(v),
    }
}
fn close(a: f64, b: f64) -> bool {
    a.is_finite() && b.is_finite() && (a - b).abs() <= 1e-10 * a.abs().max(b.abs())
}

// A one-vote discrepancy is significant even in a very large population.
fn same_total(host: f64, child: f64) -> bool {
    if host.fract() == 0. && child.fract() == 0. {
        host == child
    } else {
        close(host, child)
    }
}

pub(crate) fn inspect(
    input: &Inputs<'_>,
    s: &SourceSpaceIr,
    host: &SpaceIr,
    g: &GlyphCallIr,
) -> GlyphReport {
    let (encoding, measure) = match &g.size {
        GlyphSizeIr::Area { column } => ("area", Some(column.name.clone())),
        GlyphSizeIr::Mapped { column, .. } => ("diameter", Some(column.name.clone())),
        GlyphSizeIr::Fixed { .. } => ("fixed", None),
    };
    let mut report = GlyphReport {
        name: g.glyph_name.clone(),
        parent: coordinate_system(host).into(),
        children: g
            .child_spaces
            .iter()
            .map(|c| coordinate_system(c).into())
            .collect(),
        keys: g
            .key
            .iter()
            .map(|k| (k.host.column().name.clone(), k.child.name.clone()))
            .collect(),
        scales: format!("{:?}", g.scale_policy),
        encoding: encoding.into(),
        measure: measure.clone(),
        angular_measure: None,
        category: None,
        domain: None,
        inferred_maximum: false,
        unit_factor: input.unit_factor,
        host_count: 0,
        area_per_host_unit: None,
        shares: vec![],
        properties: vec![],
    };
    let [child] = g.child_spaces.as_slice() else {
        return report.unknown("Need one polar child space");
    };
    let [SpaceLayerIr::Geometry(bar)] = child.layers.as_slice() else {
        return report.unknown("Need one filled Bar layer");
    };
    let FrameIr::Vector(angle) = &child.frame else {
        return report.unknown("Need a single angular measure");
    };
    let Some(category) = bar
        .mappings
        .iter()
        .find(|m| m.aesthetic == PropertyKey::Fill)
    else {
        return report.unknown("Need a categorical fill mapping");
    };
    report.angular_measure = Some(angle.name.clone());
    report.category = Some(category.column.name.clone());
    if !matches!(
        child.coords,
        CoordsIr::Polar {
            theta: PolarThetaIr::Y,
            inner_radius: 0.,
            ..
        }
    ) || bar.kind != GeometryKind::Bar
        || child.data != g.data
        || !bar.settings.iter().any(|x| {
            x.name == PropertyKey::Layout && matches!(&x.value,SettingValue::String(v) if v=="fill")
        })
        || !bar.traversal.groups.is_empty()
        || !s.family.is_empty()
        || s.nested
        || host.data != s.data
    {
        return report.unknown("Need an unfaceted top-level host and one full polar Bar with layout fill on its matched rows");
    }
    let (Some(hosts), Some(parts)) = (input.table(&s.data), input.table(&g.data)) else {
        return report.unknown("Derived selections need a materialized population");
    };
    let Some(field) = measure else {
        return report.unknown("A fixed viewport has no host measure");
    };
    if hosts.row_count() == 0 {
        return report.unknown("No hosts to check");
    }
    let Some(metrics) = algraf_render::glyph_measurements(g, &input.ir.scales, hosts, parts) else {
        return report.unknown("Ancestor key or more than one million matches");
    };
    report.host_count = hosts.row_count();
    report.domain = metrics.domain;
    report.inferred_maximum = metrics.inferred_maximum;
    let mut seen = vec![0usize; parts.row_count()];
    let mut totals = None;
    let mut saturation = None;
    let mut normalization = None;
    let mut first_rate = None;
    let mut unequal_rate = None;
    let mut amounts = BTreeMap::<String, (f64, f64)>::new();
    for (r, rows) in metrics.children.iter().enumerate() {
        let n = number(hosts, &field, r);
        let disk = PI * metrics.radii[r].powi(2);
        if !disk.is_finite() {
            return report.unknown("Non-finite disk area");
        }
        if let (Some(value), Some((lo, hi))) = (n, metrics.domain) {
            if value < lo || value > hi {
                saturation.get_or_insert_with(|| {
                    json!({
                        "reason": "Host value lies outside the trained domain",
                        "row": r+1,
                        "value": value,
                        "domain": [lo,hi]
                    })
                });
            }
        } else if n.is_none() {
            saturation.get_or_insert_with(|| json!({"reason":"Invalid host total","row":r+1}));
        }
        let mut weights = vec![];
        let mut sum = 0.;
        for &child_row in rows {
            seen[child_row] += 1;
            let weight = number(parts, &angle.name, child_row);
            let name = label(parts, &category.column.name, child_row);
            if let (Some(w), Some(key)) = (weight, name) {
                sum += w;
                if sum >= 9_007_199_254_740_992. {
                    return report.unknown("Child mass exceeds safe integer precision");
                }
                weights.push((key, w));
            } else {
                normalization.get_or_insert_with(|| {
                    json!({
                        "reason": "Missing category or invalid nonnegative child mass",
                        "row": r+1,
                        "childRow": child_row+1
                    })
                });
            }
        }
        if !sum.is_finite() || sum <= 0. {
            normalization.get_or_insert_with(
                || json!({"reason":"No positive finite matched mass","row":r+1}),
            );
        }
        if !n.is_some_and(|value| same_total(value, sum * input.unit_factor))
            || weights.len() != rows.len()
            || rows.is_empty()
        {
            totals.get_or_insert_with(|| {
                json!({
                    "reason": "Host total differs from valid matched mass",
                    "row": r+1,
                    "host": n,
                    "childSum": sum,
                    "factor": input.unit_factor,
                    "matchedRows": rows.len()
                })
            });
        }
        if let Some(value) = n.filter(|x| *x > 0.) {
            let rate = disk / value;
            let (first, first_n, base) = *first_rate.get_or_insert((r + 1, value, rate));
            if !close(base, rate) {
                unequal_rate.get_or_insert_with(|| {
                    json!({
                        "rows": [first,r+1],
                        "totals": [first_n,value],
                        "areaPerUnit": [base,rate]
                    })
                });
            }
        }
        if sum > 0. && sum.is_finite() {
            for (key, w) in weights {
                let entry = amounts.entry(key).or_default();
                entry.0 += w;
                entry.1 += disk * (w / sum);
            }
        }
    }
    if let Some((r, count)) = seen.iter().enumerate().find(|(_, n)| **n != 1) {
        totals.get_or_insert_with(|| {
            json!({
                "reason": "A child row must belong to exactly one host",
                "childRow": r+1,
                "assignments": count
            })
        });
    }
    let mass: f64 = amounts.values().map(|v| v.0).sum();
    let area: f64 = amounts.values().map(|v| v.1).sum();
    if mass > 0. && area > 0. && mass.is_finite() && area.is_finite() && normalization.is_none() {
        report.shares = amounts
            .into_iter()
            .map(|(category, (m, a))| Share {
                category,
                mass: m,
                area: a,
                mass_fraction: m / mass,
                area_fraction: a / area,
            })
            .collect();
    }
    let matched = checked(
        CHECKS[0],
        "Every child is assigned once and each host total matches its converted child sum",
        totals,
    );
    let scale = if metrics.domain.is_none() && saturation.is_none() {
        Finding::new(CHECKS[1], Status::Unknown, "No usable scale domain")
    } else {
        checked(
            CHECKS[1],
            "All host values lie in the trained domain",
            saturation,
        )
    };
    let local = checked(
        CHECKS[2],
        "Every host has nonnegative weights with a positive local sum",
        normalization,
    );
    let mut law = if encoding != "area" {
        let witness = unequal_rate.unwrap_or_else(|| json!({
            "encoding": "diameter",
            "law": "pi * (a*n + b)^2 cannot equal k*n for every n on a nondegenerate interval with k > 0"
        }));
        Finding::new(
            CHECKS[3],
            Status::Refuted,
            "A mapped diameter is affine before squaring. It does not implement the positive additive area law.",
        ).witness(witness)
    } else if scale.status == Status::Refuted {
        Finding::new(
            CHECKS[3],
            Status::Refuted,
            "The scale cannot represent every host proportionally",
        )
        .witness(scale.witness.clone().unwrap_or_default())
    } else if let Some(v) = unequal_rate {
        Finding::new(
            CHECKS[3],
            Status::Refuted,
            "The measured area per unit varies",
        )
        .witness(v)
    } else if !matches!(metrics.domain,Some((0.,m)) if m>=f64::EPSILON)
        || !first_rate.is_some_and(|(_, _, k)| k > 0. && k.is_finite())
    {
        Finding::new(
            CHECKS[3],
            Status::Unknown,
            "Need a positive finite calibration",
        )
    } else {
        Finding::new(
            CHECKS[3],
            Status::Conditional,
            "A(n) = pi * R^2 * n / M. The disk area is additive within this calibration.",
        )
    };
    if law.status == Status::Conditional {
        report.area_per_host_unit = first_rate.map(|(_, _, k)| k);
        law.conditions.push("Keep the same radius range and domain across regroupings, including merged totals within the domain.".into());
        if metrics.inferred_maximum {
            law.conditions.push(
                "The maximum is inferred. Pin it before changing the host population.".into(),
            );
        }
    }
    let category_law = if let Some(f) = [&matched, &local, &law]
        .into_iter()
        .find(|f| f.status == Status::Refuted)
    {
        Finding::new(
            CHECKS[4],
            Status::Refuted,
            format!("Required premise failed: {}", f.property),
        )
        .witness(f.witness.clone().unwrap_or_default())
    } else if law.status != Status::Conditional || report.shares.is_empty() {
        Finding::new(
            CHECKS[4],
            Status::Unknown,
            "Cannot establish the disk and share premises",
        )
    } else {
        let mut f = Finding::new(
            CHECKS[4],
            Status::Conditional,
            "Sector area = k * n * (a / n) = k * a in common units",
        );
        f.conditions = law.conditions.clone();
        f.conditions.push(
            "Preserve disjoint matches, category meanings and common mass units. \
                           All hosts must be placed with full, unobscured sectors."
                .into(),
        );
        f
    };
    report.properties = vec![matched, scale, local, law, category_law];
    report
}
