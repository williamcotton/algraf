use super::{Finding, Status};
use algraf_data::{DataType, DataValueRef as V, Table};
use algraf_semantics::position::{PositionIr as P, ScalarIr as S, SourceSpaceIr};
use algraf_semantics::{ChartIr, ColumnRef, CoordsIr, SpaceDataRef};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    Semantic,
    Points,
    Multiplicity,
}

pub(crate) fn directed(p: &P) -> bool {
    match p {
        P::Connection(..) => true,
        P::Product(parts) => parts.iter().any(directed),
        _ => false,
    }
}

/// Each occurrence is a coordinate tuple guarded by a conjunction of
/// validity predicates. Repeated coordinates remain distinct occurrences.
struct Sample<'a> {
    values: Vec<&'a S>,
    required: Vec<&'a S>,
}
fn flatten<'a>(p: &'a P, end: bool, out: &mut Vec<&'a S>) -> Option<()> {
    match p {
        P::Value(v) => out.push(v),
        P::Product(items) => {
            for item in items {
                flatten(item, end, out)?;
            }
        }
        P::Connection(a, b) => flatten(if end { b } else { a }, end, out)?,
        _ => return None,
    }
    Some(())
}

fn samples(p: &P) -> Option<Vec<Sample<'_>>> {
    if directed(p) {
        let mut start = vec![];
        let mut end = vec![];
        flatten(p, false, &mut start)?;
        flatten(p, true, &mut end)?;
        let required = [start.clone(), end.clone()].concat();
        return Some(vec![
            Sample {
                values: start,
                required: required.clone(),
            },
            Sample {
                values: end,
                required,
            },
        ]);
    }
    fn expand(p: &P) -> Option<Vec<Vec<&S>>> {
        match p {
            P::Choice(parts) => {
                let mut v = vec![];
                for part in parts {
                    v.extend(expand(part)?);
                }
                Some(v)
            }
            P::Product(parts) => {
                let mut out = vec![vec![]];
                for part in parts {
                    let right = expand(part)?;
                    if out.len().checked_mul(right.len())? > 4096 {
                        return None;
                    }
                    out = out
                        .iter()
                        .flat_map(|l| {
                            right
                                .iter()
                                .map(move |r| [l.as_slice(), r.as_slice()].concat())
                        })
                        .collect();
                }
                Some(out)
            }
            P::Value(v) => Some(vec![vec![v]]),
            _ => None,
        }
    }
    Some(
        expand(p)?
            .into_iter()
            .map(|values| Sample {
                required: values.clone(),
                values,
            })
            .collect(),
    )
}
fn valid(s: &S, table: &dyn Table, r: usize) -> bool {
    match s {
        S::Literal(x, _) => x.is_finite(),
        S::Column(c) => match table.value(&c.name, r) {
            None | Some(V::Null) => false,
            Some(V::Float(x)) => x.is_finite(),
            _ => true,
        },
    }
}
fn col(s: &S) -> Option<&ColumnRef> {
    if let S::Column(c) = s {
        Some(c)
    } else {
        None
    }
}

pub(crate) fn inspect(
    s: &SourceSpaceIr,
    table: Option<&dyn Table>,
    findings: &mut Vec<Finding>,
) -> Option<usize> {
    let point_layers = s.calls.iter().filter(|c| c.as_str() == "Point").count();
    let pair = directed(&s.position);
    let items = samples(&s.position)?;
    if items.len() > 1 {
        findings.push(Finding::structural(
            "independent-observations",
            !pair,
            if pair {
                "Both endpoints share a validity guard"
            } else {
                "Each choice arm has its own validity guard"
            },
            json!({"jointGuard":pair}),
        ));
    }
    if pair {
        let property = "complete-pairs";
        let f = match table {
            Some(t) if t.row_count() > 0 => {
                let missing =
                    (0..t.row_count()).find(|r| items[0].required.iter().any(|v| !valid(v, t, *r)));
                if let Some(r) = missing {
                    let invalid = items[0]
                        .required
                        .iter()
                        .filter(|v| !valid(v, t, r))
                        .filter_map(|v| col(v).map(|c| &c.name))
                        .collect::<BTreeSet<_>>();
                    Finding::new(
                        property,
                        Status::Refuted,
                        format!("Row {} has incomplete endpoints", r + 1),
                    )
                    .witness(json!({"row":r+1,"invalid":invalid}))
                } else {
                    Finding::new(
                        property,
                        Status::Checked,
                        format!("All {} pairs are complete", t.row_count()),
                    )
                }
            }
            _ => Finding::new(
                property,
                Status::Unknown,
                "No nonempty independent table selection available",
            ),
        };
        findings.push(f);
    }
    if point_layers == 0 {
        return None;
    }
    let key = "complete-observations";
    let Some(t) = table.filter(|t| t.row_count() > 0) else {
        findings.push(Finding::new(
            key,
            Status::Unknown,
            "No nonempty independent table selection available",
        ));
        return None;
    };
    let mut count = 0usize;
    let mut first = None;
    for row in 0..t.row_count() {
        for (arm, item) in items.iter().enumerate() {
            if item.required.iter().all(|v| valid(v, t, row)) {
                count += 1;
            } else if first.is_none() {
                let invalid = item
                    .required
                    .iter()
                    .filter(|v| !valid(v, t, row))
                    .filter_map(|v| col(v).map(|c| &c.name))
                    .collect::<BTreeSet<_>>();
                first = Some(json!({"row":row+1,"position":arm+1,"invalid":invalid}));
            }
        }
    }
    let n = count.checked_mul(point_layers)?;
    findings.push(match first {
        Some(row) => Finding::new(
            key,
            Status::Refuted,
            "At least one point position is lost to invalid coordinates",
        )
        .witness(row),
        None => Finding::new(
            key,
            Status::Checked,
            format!("All {n} expected point positions are available"),
        ),
    });
    Some(n)
}

/// One point per eligible row. All guard fields must be valid. Retain
/// occurrence order and repetition until a particular relation is chosen.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Clone, serde::Serialize)]
pub struct PointTerm {
    pub guard: BTreeSet<String>,
    pub tuple: Vec<String>,
}
fn model(ir: &ChartIr, types: &mut BTreeMap<String, DataType>) -> Option<Vec<PointTerm>> {
    let [s] = ir.source_spaces.as_slice() else {
        return None;
    };
    let [space] = ir.spaces.as_slice() else {
        return None;
    };
    if s.calls != ["Point"]
        || !s.family.is_empty()
        || s.data != SpaceDataRef::Primary
        || !matches!(space.coords, CoordsIr::Cartesian)
        || space.projection.is_some()
    {
        return None;
    }
    terms(s, types)
}

pub(crate) fn terms(
    s: &SourceSpaceIr,
    types: &mut BTreeMap<String, DataType>,
) -> Option<Vec<PointTerm>> {
    if s.calls.iter().filter(|c| c.as_str() == "Point").count() != 1 {
        return None;
    }
    let mut result = vec![];
    for sample in samples(&s.position)? {
        let mut guard = BTreeSet::new();
        for v in sample.required {
            let c = col(v)?;
            if types
                .insert(c.name.clone(), c.dtype)
                .is_some_and(|old| old != c.dtype)
            {
                return None;
            }
            guard.insert(c.name.clone());
        }
        let tuple = sample
            .values
            .iter()
            .map(|v| Some(col(v)?.name.clone()))
            .collect::<Option<_>>()?;
        result.push(PointTerm { guard, tuple });
    }
    Some(result)
}
fn projected(terms: &[PointTerm], missing: &BTreeSet<&str>) -> Vec<Vec<String>> {
    let mut out: Vec<_> = terms
        .iter()
        .filter(|term| term.guard.iter().all(|s| !missing.contains(s.as_str())))
        .map(|term| term.tuple.clone())
        .collect();
    out.sort();
    out
}

fn value(dtype: DataType, i: usize) -> Option<Value> {
    Some(match dtype {
        DataType::Integer | DataType::Float => json!(i + 1),
        DataType::String => json!(format!("v{}", i + 1)),
        DataType::Boolean => json!(i % 2 == 0),
        DataType::Temporal => json!(format!("2025-01-{:02}", i + 1)),
        _ => return None,
    })
}
fn witness(
    a: &[PointTerm],
    b: &[PointTerm],
    types: &BTreeMap<String, DataType>,
    missing: &BTreeSet<&str>,
    count_only: bool,
) -> Option<Value> {
    let x = projected(a, missing);
    let y = projected(b, missing);
    if x == y || (count_only && x.len() == y.len()) {
        return None;
    }
    let mut row = BTreeMap::new();
    for (i, (name, dtype)) in types.iter().enumerate() {
        row.insert(
            name.clone(),
            if missing.contains(name.as_str()) {
                Value::Null
            } else {
                value(*dtype, i)?
            },
        );
    }
    let positions = |items: Vec<Vec<String>>| {
        let mut tuples = items
            .into_iter()
            .map(|tuple| tuple.iter().map(|key| row[key].clone()).collect::<Vec<_>>())
            .collect::<Vec<_>>();
        tuples.sort_by_cached_key(|t| json!(t).to_string());
        tuples
    };
    let left = positions(x);
    let right = positions(y);
    if left == right {
        return None;
    }
    Some(
        json!({"rows":[row],"leftCount":left.len(),"rightCount":right.len(),"left":left,"right":right,
        "minimality":"One typed row. Empty inputs have zero positions on both sides."}),
    )
}

/// A complete equality certificate is equality of guarded multisets.
/// A distinguishing assignment suffices for refutation. Bounded search
/// failure is never used as proof.
pub fn compare_points(left: &ChartIr, right: &ChartIr, relation: Relation) -> Finding {
    let property = match relation {
        Relation::Semantic => "semantic",
        Relation::Points => "points",
        Relation::Multiplicity => "multiplicity",
    };
    let unknown = |reason: &str| Finding::new(property, Status::Unknown, reason);
    let mut types = BTreeMap::new();
    let (Some(mut a), Some(mut b)) = (model(left, &mut types), model(right, &mut types)) else {
        return unknown("Need one ordinary primary-table Point layer with compatible typed columns on each side");
    };
    let pair_a = directed(&left.source_spaces[0].position);
    let pair_b = directed(&right.source_spaces[0].position);
    let count_only = relation == Relation::Multiplicity;
    let same_complete = projected(&a, &BTreeSet::new()) == projected(&b, &BTreeSet::new());
    a.sort();
    b.sort();
    let equal = if count_only {
        a.iter().map(|t| &t.guard).eq(b.iter().map(|t| &t.guard))
    } else {
        a == b
    };
    if equal {
        return if relation == Relation::Semantic {
            unknown("Point multisets agree for all inputs. This does not prove identical order, styling or interactions.")
        } else {
            Finding::new(
                property,
                Status::Proven,
                "Equal multisets of guarded terms for every typed row, hence for any table",
            )
        };
    }
    let n = types.len();
    if n > 16 || a.len() + b.len() > 1024 {
        return unknown("Search exceeds the bound of 16 fields or 1024 positional terms");
    }
    let keys: Vec<_> = types.keys().map(String::as_str).collect();
    let mut masks = (0usize..(1usize << n)).collect::<Vec<_>>();
    masks.sort_by_key(|x| x.count_ones());
    let max_cases = (1_000_000 / (a.len() + b.len()).max(1)).min(65536);
    for mask in masks.into_iter().take(max_cases) {
        let missing = keys
            .iter()
            .rev()
            .enumerate()
            .filter_map(|(i, k)| (mask & (1 << i) != 0).then_some(*k))
            .collect::<BTreeSet<_>>();
        if let Some(example) = witness(&a, &b, &types, &missing, count_only) {
            let reason = if pair_a != pair_b && same_complete {
                "Independent arms survive separately. A connection requires both endpoints. \
                 Each row with exactly one valid position contributes one extra independent point."
            } else {
                "The typed row distinguishes the positional outputs."
            };
            let mut f = Finding::new(property, Status::Refuted, reason).witness(example);
            if same_complete {
                f.conditions.push(
                    "Point multisets agree when all referenced coordinates are valid.".into(),
                );
            }
            return f;
        }
    }
    unknown("No distinguishing typed row was found within the search budget")
}
