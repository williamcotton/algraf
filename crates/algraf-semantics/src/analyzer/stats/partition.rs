//! Ordered split validation, key and weight dependencies, and output bounds.

use super::*;

impl Analyzer<'_> {
    pub(super) fn analyze_partition(
        &mut self,
        inputs: &[AlgebraExpr],
        args: &[Arg],
        table: &ActiveTable,
        stat_span: Span,
    ) -> Option<CheckedStat> {
        if !inputs.is_empty() || args.len() != 1 || args[0].key().as_deref() != Some("steps") {
            self.diag(Diagnostic::error(
                codes::E1404,
                "Partition expects only steps: [Split(...), ...]",
                stat_span,
            ));
            return None;
        }
        let steps = self.partition_steps(&args[0], table)?;
        let mut schema: Vec<_> = steps
            .iter()
            .map(|s| ColumnDefIr {
                name: s.key.name.clone(),
                dtype: s.key.dtype,
            })
            .collect();
        schema.extend(PARTITION_BOUNDS.map(|name| ColumnDefIr {
            name: name.to_string(),
            dtype: DataType::Float,
        }));
        let mut seen = HashSet::new();
        let inputs = steps
            .iter()
            .flat_map(|s| std::iter::once(&s.key).chain(s.weight.as_ref()))
            .filter(|col| seen.insert(&col.name))
            .cloned()
            .map(FrameIr::Vector)
            .collect();
        Some((
            FrameIr::Cartesian(inputs),
            StatOptionsIr::Partition { steps },
            schema,
        ))
    }

    fn partition_steps(&mut self, arg: &Arg, table: &ActiveTable) -> Option<Vec<SplitIr>> {
        let values = match arg.value() {
            Some(ValueExpr::Array(array)) => array.values(),
            _ => Vec::new(),
        };
        if values.is_empty() {
            self.diag(Diagnostic::error(
                codes::E1404,
                "Partition steps must be a nonempty list of Split calls",
                node_span(arg.syntax()),
            ));
            return None;
        }
        let mut keys = HashSet::new();
        let mut steps = Vec::with_capacity(values.len());
        for value in values {
            let span = node_span(value.syntax());
            let call = match value {
                ValueExpr::Call(call) if call.name().as_deref() == Some("Split") => call,
                _ => {
                    self.diag(Diagnostic::error(
                        codes::E1404,
                        "expected Split(x: key) or Split(y: key) in steps",
                        span,
                    ));
                    return None;
                }
            };
            let mut split = None;
            let mut weight = None;
            for field in call.args() {
                let Some(ValueExpr::Algebra(AlgebraExpr::Name(name))) = field.value() else {
                    self.diag(Diagnostic::error(
                        codes::E1404,
                        "Split settings require column names",
                        node_span(field.syntax()),
                    ));
                    return None;
                };
                match field.key().as_deref() {
                    Some(axis @ ("x" | "y")) if split.is_none() => {
                        let key = self.resolve_column(&name, table);
                        let conflict = if key.dtype == DataType::Geometry {
                            Some("is geometry, but a split requires a scalar key")
                        } else if PARTITION_BOUNDS.contains(&key.name.as_str()) {
                            Some("conflicts with a generated bounds or midpoint column")
                        } else if !keys.insert(key.name.clone()) {
                            Some("is already used by an earlier split")
                        } else {
                            None
                        };
                        if let Some(reason) = conflict {
                            self.diag(Diagnostic::error(
                                codes::E1404,
                                format!("Partition key `{}` {reason}", key.name),
                                key.span,
                            ));
                            return None;
                        }
                        split = Some((
                            if axis == "x" {
                                SplitAxis::X
                            } else {
                                SplitAxis::Y
                            },
                            key,
                        ));
                    }
                    Some("weight") if weight.is_none() => {
                        let column = self.resolve_column(&name, table);
                        if !matches!(
                            column.dtype,
                            DataType::Integer | DataType::Float | DataType::Unknown
                        ) {
                            self.diag(Diagnostic::error(
                                codes::E1404,
                                format!("Split weight `{}` must be numeric", column.name),
                                column.span,
                            ));
                            return None;
                        }
                        weight = Some(column);
                    }
                    _ => {
                        self.diag(Diagnostic::error(
                            codes::E1404,
                            "Split expects exactly one axis (x or y) and at most one weight",
                            node_span(field.syntax()),
                        ));
                        return None;
                    }
                }
            }
            let Some((axis, key)) = split else {
                self.diag(Diagnostic::error(
                    codes::E1404,
                    "Split requires one axis (x or y)",
                    span,
                ));
                return None;
            };
            steps.push(SplitIr { axis, key, weight });
        }
        Some(steps)
    }
}
