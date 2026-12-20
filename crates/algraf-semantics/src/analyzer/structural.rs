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
    pub roles: Option<Roles>,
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
                    match op {
                        AlgebraOp::Extent => {
                            if let (P::Value(a), P::Value(b)) = (left, right) {
                                P::Extent(a, b)
                            } else {
                                P::Invalid
                            }
                        }
                        AlgebraOp::Connect => P::Connection(Box::new(left), Box::new(right)),
                        _ => combine(left, right, op == AlgebraOp::Cross),
                    }
                }
            }
            AlgebraExpr::Number(n) => n
                .text()
                .and_then(|s| s.parse::<f64>().ok())
                .filter(|v| v.is_finite())
                .map_or(P::Invalid, |v| P::Value(S::Literal(v, span))),
            AlgebraExpr::Name(name) => P::Value(S::Column(self.resolve_column(name, table))),
            AlgebraExpr::Call(call) => {
                self.build_frame_call(call);
                P::Invalid
            }
            AlgebraExpr::Error(_) => P::Invalid,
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
            roles: None,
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
            self.diag(
                Diagnostic::error(
                    codes::E1306,
                    "at most two physical axes are supported",
                    node_span(expr.syntax()),
                )
                .with_help("use (x * y) / z for panels or x * y by z for series"),
            );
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
        let source = data.clone();
        let mut projection = ObservationIr {
            checks: Vec::new(),
            span,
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
                projection.family = Some((key.clone(), family.clone()));
                Some(key)
            }
        };
        let mut axes = Vec::new();
        let mut labels = vec![Vec::new(); arms.len()];
        if arms
            .iter()
            .flat_map(|a| &a.factors)
            .any(|f| matches!(f, P::Extent(..) | P::Connection(..)))
        {
            let Some(roles) = endpoint_roles(&pos, table, &mut projection) else {
                self.diag(Diagnostic::error(
                    codes::E1308,
                    "expected ordered bounds or one connection between compatible plane positions",
                    node_span(expr.syntax()),
                ));
                return result;
            };
            for (start, _) in &roles.pairs {
                axes.push(FrameIr::Vector(start.clone()));
            }
            result.roles = Some(roles);
        } else {
            for i in 0..domains.len() {
                if let Some(P::Band { outer, inner }) = arms.first().and_then(|a| a.factors.get(i))
                {
                    if arms.iter().any(|arm| !matches!(arm.factors.get(i), Some(P::Band {outer: o, inner: n}) if o.name == outer.name && n.name == inner.name)) {
                        self.diag(Diagnostic::error(codes::E1308, "choices require the same band hierarchy", node_span(expr.syntax())));
                        return result;
                    }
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
                if values.iter().any(|v| v.dtype == DataType::Boolean)
                    && values.iter().any(|v| v.dtype == DataType::String)
                {
                    self.diag(Diagnostic::error(
                        codes::E1308,
                        "boolean and text alternatives require a common type",
                        node_span(expr.syntax()),
                    ));
                    return result;
                }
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
        if !projection.checks.is_empty()
            || projection.series.is_some()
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
        self.source_spaces.push(crate::position::SourceSpaceIr {
            span,
            expression: node_span(expr.syntax()),
            position: pos,
            data: source,
            traversal: result.traversal.clone(),
            family,
            calls: space
                .items()
                .into_iter()
                .filter_map(|item| match item {
                    algraf_syntax::ast::SpaceItem::Geometry(call) => call.name(),
                    _ => None,
                })
                .collect(),
            nested: self.row_context_tables.len() > 1,
        });
        result
    }
}

/// Paired endpoints have distinct roles even when their values coincide.
#[derive(Debug)]
pub(super) struct Roles {
    pub pairs: [(ColumnRef, ColumnRef); 2],
    pub extent: [bool; 2],
    pub directed: bool,
}

impl Roles {
    pub fn bindings(&self, kind: GeometryKind) -> Option<Vec<AestheticMapping>> {
        use GeometryKind::*;
        use PropertyKey::*;
        let [(x, x1), (y, y1)] = &self.pairs;
        let keys = match kind {
            Ribbon if self.extent == [false, true] => vec![(Ymin, y), (Ymax, y1)],
            Rect if !self.directed
                && (self.extent[0] || x.dtype.is_categorical())
                && (self.extent[1] || y.dtype.is_categorical()) =>
            {
                vec![(Xmin, x), (Xmax, x1), (Ymin, y), (Ymax, y1)]
            }
            Segment | Arrow | Point if self.directed => {
                vec![(X, x), (Y, y), (Xend, x1), (Yend, y1)]
            }
            GeometryKind::Interval if self.extent[0] ^ self.extent[1] => {
                vec![(X, x), (Y, y), (Xend, x1), (Yend, y1)]
            }
            _ => return None,
        };
        Some(
            keys.into_iter()
                .map(|(aesthetic, c)| AestheticMapping {
                    aesthetic,
                    column: c.clone(),
                    span: c.span,
                })
                .collect(),
        )
    }
}

fn scalar_column(s: &S, table: &mut ActiveTable, projection: &mut ObservationIr) -> ColumnRef {
    match s {
        S::Column(c) => c.clone(),
        S::Literal(_, span) => {
            let col = generated(table, "bound", DataType::Float, *span);
            projection.columns.push((col.clone(), vec![s.clone()]));
            col
        }
    }
}

fn endpoint_roles(
    pos: &P,
    table: &mut ActiveTable,
    projection: &mut ObservationIr,
) -> Option<Roles> {
    let mut directed = false;
    let mut extent = [false; 2];
    let mut pairs = Vec::new();
    match pos {
        P::Connection(a, b) => {
            directed = true;
            let (P::Product(l), P::Product(r)) = (a.as_ref(), b.as_ref()) else {
                return None;
            };
            for (x, y) in l.iter().zip(r) {
                let (P::Value(x), P::Value(y)) = (x, y) else {
                    return None;
                };
                pairs.push((x.clone(), y.clone()));
            }
        }
        P::Product(v) if v.len() == 2 => {
            for (i, axis) in v.iter().enumerate() {
                match axis {
                    P::Value(a) => pairs.push((a.clone(), a.clone())),
                    P::Extent(a, b) => {
                        extent[i] = true;
                        pairs.push((a.clone(), b.clone()));
                    }
                    P::Connection(a, b) if !directed => {
                        let (P::Value(x), P::Value(y)) = (a.as_ref(), b.as_ref()) else {
                            return None;
                        };
                        directed = true;
                        pairs.push((x.clone(), y.clone()));
                    }
                    _ => return None,
                }
            }
        }
        _ => return None,
    }
    if pairs.len() != 2 || directed && extent.contains(&true) {
        return None;
    }
    let mut columns = vec![];
    for (i, (start, end)) in pairs.into_iter().enumerate() {
        if extent[i] && matches!((&start,&end),(S::Literal(a,_),S::Literal(b,_)) if a>b) {
            return None;
        }
        let a = scalar_column(&start, table, projection);
        let b = scalar_column(&end, table, projection);
        projection.checks.push((start, end, extent[i]));
        columns.push((a, b));
    }
    Some(Roles {
        pairs: columns.try_into().ok()?,
        extent,
        directed,
    })
}
