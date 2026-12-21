//! Fixed-key layout in the unit square (§15.3.1). A region owns the input
//! occurrences it can subdivide. Its rounded bounds never control traversal.
use std::collections::BTreeMap;

use algraf_core::{codes, Diagnostic};
use algraf_data::{Column, DataFrame, DataType, DataValueRef as V, Table};
use algraf_semantics::{ColumnRef, SplitAxis, SplitIr, PARTITION_BOUNDS};
use serde::Serialize;
use serde_json::{json, Value};

use super::observations::gather;
use crate::stats::util::{col_def, deterministic_frame};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Allocation {
    pub axis: &'static str,
    pub key: String,
    pub value: Value,
    pub weight: Option<String>,
    pub interval: [f64; 2],
    pub allocation: f64,
    pub denominator: f64,
    pub area_fraction: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CellTrace {
    pub row: usize,
    pub collapsed: bool,
    pub input_rows: Vec<usize>,
    pub steps: Vec<Allocation>,
    pub area_fraction: f64,
    pub x0: f64,
    pub x1: f64,
    pub y0: f64,
    pub y1: f64,
    pub midx: f64,
    pub midy: f64,
}

// Keep only numeric decisions until we know the requested leaf. The
// representative row identifies all keys along its path.
#[derive(Clone, Copy)]
struct Decision {
    interval: [f64; 2],
    allocation: f64,
    denominator: f64,
    area_fraction: f64,
}

struct Region {
    rows: Vec<usize>,
    bounds: [[f64; 2]; 2],
    area: f64,
    path: Vec<Decision>,
}

#[derive(Default)]
struct Group {
    rows: Vec<usize>,
    mass: f64,
}

fn number(value: Option<V<'_>>) -> Option<f64> {
    match value? {
        V::Int(n) => Some(n as f64),
        V::Float(n) if n.is_finite() => Some(n),
        _ => None,
    }
}

fn key_value(table: &dyn Table, key: &ColumnRef, row: usize) -> Value {
    match table.value(&key.name, row) {
        Some(V::Bool(b)) => json!(b),
        Some(V::Int(n)) => json!(n),
        Some(V::Float(n)) => json!(n),
        Some(V::String(s)) => json!(s),
        Some(V::Temporal(t)) => json!(t.instant.to_string()),
        _ => Value::Null,
    }
}

fn validate(table: &dyn Table, steps: &[SplitIr]) -> Result<(), Diagnostic> {
    // Validate every field even on paths that will receive zero weight.
    for row in 0..table.row_count() {
        for step in steps {
            let key = &step.key;
            let value = table.value(&key.name, row);
            if matches!(value, None | Some(V::Null | V::Geometry(_)))
                || matches!(value, Some(V::Float(n)) if !n.is_finite())
            {
                return Err(Diagnostic::error(
                    codes::E1401,
                    format!(
                        "Partition requires a finite, present key `{}` at input row {}",
                        key.name,
                        row + 1
                    ),
                    key.span,
                ));
            }
            if let Some(w) = &step.weight {
                if !matches!(number(table.value(&w.name, row)), Some(n) if n >= 0.) {
                    return Err(Diagnostic::error(
                        codes::E1401,
                        format!(
                            "Partition requires a finite nonnegative weight `{}` at input row {}",
                            w.name,
                            row + 1
                        ),
                        w.span,
                    ));
                }
            }
        }
    }
    Ok(())
}

fn groups(table: &dyn Table, step: &SplitIr, rows: &[usize]) -> Vec<Group> {
    let mut by_key = BTreeMap::new();
    let mut groups = Vec::new();
    for &row in rows {
        let key = table
            .value(&step.key.name, row)
            .expect("validated key")
            .to_owned();
        let index = *by_key.entry(key).or_insert_with(|| {
            groups.push(Group::default());
            groups.len() - 1
        });
        let group = &mut groups[index];
        group.rows.push(row);
        if let Some(w) = &step.weight {
            group.mass += number(table.value(&w.name, row)).expect("validated weight");
        } else {
            group.mass = 1.;
        }
    }
    groups
}

fn refine(table: &dyn Table, steps: &[SplitIr], trace: bool) -> Result<Vec<Region>, Diagnostic> {
    validate(table, steps)?;
    if table.row_count() == 0 {
        return Ok(Vec::new());
    }
    let mut regions = vec![Region {
        rows: (0..table.row_count()).collect(),
        bounds: [[0., 1.]; 2],
        area: 1.,
        path: Vec::new(),
    }];
    for (depth, step) in steps.iter().enumerate() {
        let axis = match step.axis {
            SplitAxis::X => 0,
            SplitAxis::Y => 1,
        };
        let mut children = Vec::new();
        for parent in regions {
            let groups = groups(table, step, &parent.rows);
            let total = groups.iter().map(|g| g.mass).sum::<f64>();
            if total == 0. || !total.is_finite() {
                let mut path = String::from("root");
                for ancestor in &steps[..depth] {
                    path.push_str(&format!(
                        " / {}={}",
                        ancestor.key.name,
                        key_value(table, &ancestor.key, parent.rows[0])
                    ));
                }
                let weight = step
                    .weight
                    .as_ref()
                    .expect("equal splits have positive finite counts");
                return Err(Diagnostic::error(
                    codes::E1401,
                    format!(
                        "Partition at {path} has a zero or non-finite denominator for weight `{}`",
                        weight.name
                    ),
                    weight.span,
                ));
            }
            let [lo, hi] = parent.bounds[axis];
            let mut start = lo;
            let mut prefix = 0.;
            for group in groups {
                // Positive mass can produce coincident endpoints or even
                // underflow on division. Only the mass decides membership.
                if group.mass == 0. && depth + 1 < steps.len() {
                    continue;
                }
                prefix += group.mass;
                let end = if prefix == total {
                    hi
                } else {
                    (lo + (hi - lo) * (prefix / total)).min(hi)
                };
                let mut bounds = parent.bounds;
                bounds[axis] = [start, end];
                start = end;
                let area = parent.area * (group.mass / total);
                let mut path = parent.path.clone();
                if trace {
                    path.push(Decision {
                        interval: bounds[axis],
                        allocation: group.mass,
                        denominator: total,
                        area_fraction: area,
                    });
                }
                children.push(Region {
                    rows: group.rows,
                    bounds,
                    area,
                    path,
                });
            }
        }
        regions = children;
    }
    Ok(regions)
}

pub(super) fn partition(
    table: &dyn Table,
    steps: &[SplitIr],
    mut trace: Option<&mut Vec<CellTrace>>,
    selected_row: Option<usize>,
    diagnostics: &mut Vec<Diagnostic>,
) -> DataFrame {
    let leaves = refine(table, steps, trace.is_some()).unwrap_or_else(|error| {
        diagnostics.push(error);
        Vec::new()
    });
    let mut schema = Vec::new();
    let mut columns = Vec::new();
    for step in steps {
        let key = &step.key;
        schema.push(col_def(&key.name, key.dtype));
        columns.push(gather(
            key.dtype,
            leaves
                .iter()
                .map(|leaf| table.value(&key.name, leaf.rows[0])),
        ));
    }
    let mut coordinates = PARTITION_BOUNDS.map(|_| Vec::with_capacity(leaves.len()));
    for (index, leaf) in leaves.into_iter().enumerate() {
        let [[x0, x1], [y0, y1]] = leaf.bounds;
        let (midx, midy) = ((x0 + x1) * 0.5, (y0 + y1) * 0.5);
        for (col, value) in coordinates.iter_mut().zip([x0, x1, y0, y1, midx, midy]) {
            col.push(Some(value));
        }
        if selected_row.is_some_and(|row| row != index + 1) {
            continue;
        }
        if let Some(cells) = &mut trace {
            let collapsed = leaf.path.last().is_some_and(|d| d.allocation == 0.);
            let path = steps
                .iter()
                .zip(leaf.path)
                .map(|(step, decision)| Allocation {
                    axis: step.axis.name(),
                    key: step.key.name.clone(),
                    value: key_value(table, &step.key, leaf.rows[0]),
                    weight: step.weight.as_ref().map(|w| w.name.clone()),
                    interval: decision.interval,
                    allocation: decision.allocation,
                    denominator: decision.denominator,
                    area_fraction: decision.area_fraction,
                })
                .collect();
            cells.push(CellTrace {
                row: index + 1,
                collapsed,
                input_rows: leaf.rows.into_iter().map(|row| row + 1).collect(),
                steps: path,
                area_fraction: leaf.area,
                x0,
                x1,
                y0,
                y1,
                midx,
                midy,
            });
        }
    }
    for (name, values) in PARTITION_BOUNDS.into_iter().zip(coordinates) {
        schema.push(col_def(name, DataType::Float));
        columns.push(Column::from_float_options(values));
    }
    deterministic_frame(schema, columns)
}
