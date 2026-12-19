//! The 1.0 source adapter. Keep key selection separate from positional
//! dimensionality and allocate synthetic columns only for actual expansion.
use super::context::{ActiveTable, Analyzer};
use crate::ir::*;
use crate::position::{ObservationIr, PositionIr as P, ScalarIr as S};
use algraf_core::{codes, Diagnostic, Span};
use algraf_data::DataType;
use algraf_syntax::ast::{AlgebraExpr, AlgebraOp, SpaceBlock, ValueExpr};
use algraf_syntax::{node_span, unescape_string_literal};

pub(super) struct Structural {
    pub frame: FrameIr,
    pub traversal: TraversalIr,
    pub family: Option<ColumnRef>,
}

fn generated(table: &mut ActiveTable, base: &str, dtype: DataType, span: Span) -> ColumnRef {
    let mut name = base.to_owned();
    if table.get(&name).is_some() {
        name = format!("__{base}");
        let mut i = 1;
        while table.get(&name).is_some() {
            name = format!("__{base}_{i}");
            i += 1;
        }
    }
    table.columns.push((name.clone(), dtype));
    ColumnRef { name, dtype, span }
}

fn combine(a: P, b: P, cross: bool) -> P {
    let mut parts = Vec::new();
    for p in [a, b] {
        match p {
            P::Choice(v) if !cross => parts.extend(v),
            P::Product(v) if cross => parts.extend(v),
            _ => parts.push(p),
        }
    }
    if cross {
        P::Product(parts)
    } else {
        P::Choice(parts)
    }
}

impl Analyzer<'_> {
    fn position_expr(
        &mut self,
        expr: &AlgebraExpr,
        table: &ActiveTable,
        keys: &mut Vec<ColumnRef>,
        family: &mut Vec<ColumnRef>,
        factor: bool,
    ) -> P {
        let span = node_span(expr.syntax());
        match expr {
            AlgebraExpr::Paren(paren) => paren.inner().map_or(P::Invalid, |e| {
                self.position_expr(&e, table, keys, family, factor)
            }),
            AlgebraExpr::Binary(b) => {
                let (Some(l), Some(r), Some(op)) = (b.lhs(), b.rhs(), b.op()) else {
                    return P::Invalid;
                };
                let left =
                    self.position_expr(&l, table, keys, family, factor || op == AlgebraOp::Cross);
                if matches!(op, AlgebraOp::Nest | AlgebraOp::By) {
                    let AlgebraExpr::Name(n) = r else {
                        self.diag(Diagnostic::error(
                            codes::E1308,
                            "a structural key must be one column",
                            node_span(r.syntax()),
                        ));
                        return P::Invalid;
                    };
                    let key = self.resolve_column(&n, table);
                    if op == AlgebraOp::Nest && factor {
                        if let P::Value(S::Column(inner)) = left {
                            return P::Band { outer: key, inner };
                        }
                        self.diag(Diagnostic::error(
                            codes::E1308,
                            "a band needs a scalar inside its outer key",
                            span,
                        ));
                        return P::Invalid;
                    }
                    let target = if op == AlgebraOp::By { keys } else { family };
                    if !target.iter().any(|k| k.name == key.name) {
                        target.push(key);
                    }
                    left
                } else {
                    let right = self.position_expr(
                        &r,
                        table,
                        keys,
                        family,
                        factor || op == AlgebraOp::Cross,
                    );
                    combine(left, right, op == AlgebraOp::Cross)
                }
            }
            _ => self.build_frame(expr, table).position(),
        }
    }

    pub(super) fn structural_frame(
        &mut self,
        space: &SpaceBlock,
        table: &mut ActiveTable,
        data: &mut SpaceDataRef,
    ) -> Structural {
        let span = node_span(space.syntax());
        let mut result = Structural {
            frame: FrameIr::Invalid,
            traversal: TraversalIr {
                missing: MissingIr::Gap,
                ..Default::default()
            },
            family: None,
        };
        let mut family = Vec::new();
        let Some(expr) = space.frame() else {
            return result;
        };
        let pos = self.position_expr(
            &expr,
            table,
            &mut result.traversal.groups,
            &mut family,
            false,
        );
        let Some(domains) = pos.domains() else {
            self.diag(Diagnostic::error(
                codes::E1308,
                "alternatives require compatible axes and domains",
                node_span(expr.syntax()),
            ));
            return result;
        };
        if domains.len() > 2 {
            self.diag(Diagnostic::error(
                codes::E1306,
                "at most two physical axes are supported",
                node_span(expr.syntax()),
            ));
            return result;
        }
        let Some(arms) = pos.alternatives(4096) else {
            self.diag(Diagnostic::error(
                codes::E1308,
                "too many positional choices per row",
                span,
            ));
            return result;
        };
        let mut projection = ObservationIr {
            source: data.clone(),
            name: String::new(),
            arm_major: matches!(pos, P::Choice(_)),
            series: None,
            labels: vec![],
            columns: vec![],
            family: None,
        };
        family.reverse();
        result.family = match family.as_slice() {
            [] => None,
            [key] => Some(key.clone()),
            _ => {
                let key = generated(table, "family", DataType::String, span);
                projection.family = Some((key.clone(), family));
                Some(key)
            }
        };
        let mut axes = Vec::new();
        let mut labels = vec![Vec::new(); arms.len()];
        for i in 0..domains.len() {
            if let Some(P::Band { outer, inner }) = arms.first().and_then(|a| a.factors.get(i)) {
                axes.push(FrameIr::Nested {
                    outer: Box::new(FrameIr::Vector(outer.clone())),
                    inner: Box::new(FrameIr::Vector(inner.clone())),
                });
                continue;
            }
            let mut values = Vec::new();
            for arm in &arms {
                let Some(P::Value(S::Column(c))) = arm.factors.get(i) else {
                    self.diag(Diagnostic::error(
                        codes::E1308,
                        "a position needs a column",
                        span,
                    ));
                    return result;
                };
                values.push(c.clone());
            }
            let Some(first) = values.first() else {
                return result;
            };
            let axis = if values.iter().all(|v| v.name == first.name) {
                first.clone()
            } else {
                for (label, c) in labels.iter_mut().zip(&values) {
                    label.push(c.name.clone());
                }
                let dtype = if values.iter().any(|v| v.dtype == DataType::Float) {
                    DataType::Float
                } else {
                    first.dtype
                };
                let c = generated(
                    table,
                    if i == 0 { "value_x" } else { "value_y" },
                    dtype,
                    span,
                );
                projection
                    .columns
                    .push((c.clone(), values.into_iter().map(S::Column).collect()));
                c
            };
            axes.push(FrameIr::Vector(axis));
        }
        if arms.len() > 1 {
            let series = generated(table, "series", DataType::String, span);
            result.traversal.groups.push(series.clone());
            projection.series = Some(series);
            let mut used = std::collections::HashSet::new();
            for (i, parts) in labels.into_iter().enumerate() {
                let base = if parts.is_empty() {
                    arms[i]
                        .factors
                        .iter()
                        .filter_map(|v| {
                            if let P::Value(S::Column(c)) = v {
                                Some(c.name.as_str())
                            } else {
                                None
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(" × ")
                } else {
                    parts.join(" × ")
                };
                let mut label = base.clone();
                let mut n = 2;
                while !used.insert(label.clone()) {
                    label = format!("{base} ({n})");
                    n += 1;
                }
                projection.labels.push(label);
            }
        }
        if projection.series.is_some()
            || projection.family.is_some()
            || !projection.columns.is_empty()
        {
            projection.name = self.next_synthetic("observations");
            *data = SpaceDataRef::Derived(projection.name.clone());
            self.observations.push(projection);
        }
        result.frame = if axes.len() == 1 {
            axes.remove(0)
        } else {
            FrameIr::Cartesian(axes)
        };
        for arg in space.args() {
            let Some(value) = arg.value() else { continue };
            let here = node_span(value.syntax());
            match arg.key().as_deref() {
                Some("missing") => {
                    let policy = match value {
                        ValueExpr::Literal(lit) => {
                            unescape_string_literal(&lit.text().unwrap_or_default())
                        }
                        _ => String::new(),
                    };
                    result.traversal.missing = match policy.as_str() {
                        "zero" => MissingIr::Zero,
                        "gap" => MissingIr::Gap,
                        "omit" => MissingIr::Omit,
                        _ => {
                            self.diag(Diagnostic::error(
                                codes::E1308,
                                "missing expects gap, omit or zero",
                                here,
                            ));
                            MissingIr::Gap
                        }
                    };
                }
                Some("orderBy") => {
                    let values = match value {
                        ValueExpr::Array(a) => a.values(),
                        other => vec![other],
                    };
                    for v in values {
                        if let ValueExpr::Algebra(AlgebraExpr::Name(n)) = v {
                            result.traversal.order.push(self.resolve_column(&n, table));
                        } else {
                            self.diag(Diagnostic::error(
                                codes::E1308,
                                "orderBy requires column names",
                                here,
                            ));
                        }
                    }
                }
                _ => {}
            }
        }
        result
    }
}
