//! Row expansion at the Table boundary. Source identity remains external to
//! the projected schema, including for a column literally named "series".
use algraf_data::{Column, ColumnDef, DataFrame, DataType, DataValueRef as V, Table};
use algraf_semantics::{
    position::{ObservationIr, ScalarIr},
    ColumnRef,
};

fn gather<'a>(dtype: DataType, values: impl Iterator<Item = Option<V<'a>>>) -> Column {
    match dtype {
        DataType::Integer => Column::from_int_options(
            values
                .map(|v| {
                    if let Some(V::Int(n)) = v {
                        Some(n)
                    } else {
                        None
                    }
                })
                .collect(),
        ),
        DataType::Float => Column::from_float_options(
            values
                .map(|v| match v {
                    Some(V::Int(n)) => Some(n as f64),
                    Some(V::Float(n)) => Some(n),
                    _ => None,
                })
                .collect(),
        ),
        DataType::Boolean => Column::from_bool_options(
            values
                .map(|v| {
                    if let Some(V::Bool(n)) = v {
                        Some(n)
                    } else {
                        None
                    }
                })
                .collect(),
        ),
        DataType::Temporal => Column::from_temporal_options(
            values
                .map(|v| {
                    if let Some(V::Temporal(n)) = v {
                        Some(n)
                    } else {
                        None
                    }
                })
                .collect(),
        ),
        DataType::Geometry => Column::Geometry(
            values
                .map(|v| {
                    if let Some(V::Geometry(n)) = v {
                        Some(n.clone())
                    } else {
                        None
                    }
                })
                .collect(),
        ),
        _ => Column::String(
            values
                .map(|v| {
                    if let Some(V::String(n)) = v {
                        Some(n.to_owned())
                    } else {
                        None
                    }
                })
                .collect(),
        ),
    }
}
fn def(c: &ColumnRef) -> ColumnDef {
    ColumnDef {
        name: c.name.clone(),
        dtype: c.dtype,
        nullable: true,
        examples: vec![],
    }
}

pub(super) fn expand(plan: &ObservationIr, source: &dyn Table) -> (DataFrame, Vec<usize>) {
    let arms = plan.labels.len().max(1);
    let n = source.row_count();
    let index = (0..n.saturating_mul(arms))
        .map(|i| {
            if plan.arm_major {
                (i % n, i / n)
            } else {
                (i / arms, i % arms)
            }
        })
        .collect::<Vec<_>>();
    let mut schema = source.schema().to_vec();
    let mut columns = schema
        .iter()
        .map(|c| {
            gather(
                c.dtype,
                index.iter().map(|&(r, _)| source.value(&c.name, r)),
            )
        })
        .collect::<Vec<_>>();
    for (column, values) in &plan.columns {
        schema.push(def(column));
        columns.push(gather(
            column.dtype,
            index.iter().map(|&(r, a)| match &values[a] {
                ScalarIr::Column(c) => source.value(&c.name, r),
                ScalarIr::Literal(n, _) => Some(V::Float(*n)),
            }),
        ));
    }
    if let Some(c) = &plan.series {
        schema.push(def(c));
        columns.push(Column::String(
            index
                .iter()
                .map(|&(_, a)| Some(plan.labels[a].clone()))
                .collect(),
        ));
    }
    if let Some((c, keys)) = &plan.family {
        schema.push(def(c));
        columns.push(Column::String(
            index
                .iter()
                .map(|&(r, _)| {
                    Some(
                        keys.iter()
                            .map(|k| {
                                crate::scale::cell_category(source, &k.name, r).map_or_else(
                                    || "∅".into(),
                                    |s| {
                                        s.replace('\\', "\\\\")
                                            .replace('/', "\\/")
                                            .replace('∅', "\\∅")
                                    },
                                )
                            })
                            .collect::<Vec<_>>()
                            .join(" / "),
                    )
                })
                .collect(),
        ));
    }
    (
        DataFrame::new(schema, columns),
        index.into_iter().map(|(r, _)| r).collect(),
    )
}
