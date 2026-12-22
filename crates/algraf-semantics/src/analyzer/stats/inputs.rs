//! Shared checks for transform arity, table columns and input types.

use super::*;

impl Analyzer<'_> {
    pub(super) fn single_stat_input(
        &mut self,
        inputs: &[AlgebraExpr],
        table: &ActiveTable,
        stat_span: Span,
        stat_name: &str,
    ) -> Option<FrameIr> {
        if inputs.len() != 1 {
            self.diag(Diagnostic::error(
                codes::E1404,
                format!("{stat_name} requires exactly one input column"),
                stat_span,
            ));
            return None;
        }
        match &inputs[0] {
            AlgebraExpr::Name(n) => Some(FrameIr::Vector(self.resolve_column(n, table))),
            _ => {
                self.diag(Diagnostic::error(
                    codes::E1404,
                    format!("{stat_name} requires a column input"),
                    stat_span,
                ));
                Some(FrameIr::Invalid)
            }
        }
    }

    /// A single geometry-column stat input (`Centroid`/`Simplify`). Reports a
    /// non-geometry input as `E1404`.
    pub(super) fn single_geometry_input(
        &mut self,
        inputs: &[AlgebraExpr],
        table: &ActiveTable,
        stat_span: Span,
        stat_name: &str,
    ) -> Option<FrameIr> {
        let frame = self.single_stat_input(inputs, table, stat_span, stat_name)?;
        if let FrameIr::Vector(col) = &frame {
            if !matches!(col.dtype, DataType::Geometry | DataType::Unknown) {
                self.diag(Diagnostic::error(
                    codes::E1404,
                    format!(
                        "{stat_name} input column `{}` is not a geometry column",
                        col.name
                    ),
                    col.span,
                ));
            }
        }
        Some(frame)
    }

    /// Reject any arguments on a stat that takes none (e.g. `Centroid`).
    pub(super) fn reject_stat_args(&mut self, args: &[Arg], stat_name: &str) {
        for arg in args {
            if let Some(name) = arg.key() {
                self.diag(Diagnostic::error(
                    codes::E1404,
                    format!("{stat_name} takes no settings; unknown setting `{name}`"),
                    node_span(arg.syntax()),
                ));
            }
        }
    }

    pub(super) fn two_stat_inputs(
        &mut self,
        inputs: &[AlgebraExpr],
        table: &ActiveTable,
        stat_span: Span,
        stat_name: &str,
    ) -> Option<FrameIr> {
        if inputs.len() != 2 {
            self.diag(Diagnostic::error(
                codes::E1404,
                format!("{stat_name} requires exactly two input columns"),
                stat_span,
            ));
            return None;
        }
        let mut frames = Vec::new();
        for input in inputs {
            match input {
                AlgebraExpr::Name(n) => frames.push(FrameIr::Vector(self.resolve_column(n, table))),
                _ => {
                    self.diag(Diagnostic::error(
                        codes::E1404,
                        format!("{stat_name} requires column inputs"),
                        stat_span,
                    ));
                    frames.push(FrameIr::Invalid);
                }
            }
        }
        Some(FrameIr::Cartesian(frames))
    }

    pub(super) fn at_least_one_stat_input(
        &mut self,
        inputs: &[AlgebraExpr],
        table: &ActiveTable,
        stat_span: Span,
        stat_name: &str,
    ) -> Option<FrameIr> {
        if inputs.is_empty() {
            self.diag(Diagnostic::error(
                codes::E1404,
                format!("{stat_name} requires at least one input column"),
                stat_span,
            ));
            return None;
        }
        let mut frames = Vec::with_capacity(inputs.len());
        for input in inputs {
            match input {
                AlgebraExpr::Name(n) => frames.push(FrameIr::Vector(self.resolve_column(n, table))),
                _ => {
                    self.diag(Diagnostic::error(
                        codes::E1404,
                        format!("{stat_name} requires column inputs"),
                        stat_span,
                    ));
                    frames.push(FrameIr::Invalid);
                }
            }
        }
        if frames.len() == 1 {
            frames.into_iter().next()
        } else {
            Some(FrameIr::Cartesian(frames))
        }
    }

    /// Resolve z-field stat inputs. `x` and `y` are positional inherited-frame
    /// columns; `z` may be a third positional input or a named `z:` argument.
    pub(super) fn xyz_stat_inputs(
        &mut self,
        inputs: &[AlgebraExpr],
        args: &[Arg],
        table: &ActiveTable,
        stat_span: Span,
        stat_name: &str,
    ) -> Option<FrameIr> {
        if !(inputs.len() == 2 || inputs.len() == 3) {
            self.diag(Diagnostic::error(
                codes::E1408,
                format!("{stat_name} requires x and y positional columns plus a z column"),
                stat_span,
            ));
            return None;
        }

        let z_arg = args.iter().find(|arg| arg.key().as_deref() == Some("z"));
        if inputs.len() == 3 && z_arg.is_some() {
            self.diag(Diagnostic::error(
                codes::E1404,
                format!("{stat_name} must not specify z both positionally and with `z:`"),
                stat_span,
            ));
        }

        let mut frames = Vec::with_capacity(3);
        for input in inputs.iter().take(2) {
            match input {
                AlgebraExpr::Name(n) => frames.push(FrameIr::Vector(self.resolve_column(n, table))),
                _ => {
                    self.diag(Diagnostic::error(
                        codes::E1408,
                        format!("{stat_name} x/y inputs must be column names"),
                        node_span(input.syntax()),
                    ));
                    frames.push(FrameIr::Invalid);
                }
            }
        }

        let z_expr = if inputs.len() == 3 {
            inputs.get(2).cloned()
        } else {
            z_arg.and_then(|arg| match arg.value() {
                Some(ValueExpr::Algebra(expr)) => Some(expr),
                Some(value) => {
                    self.diag(Diagnostic::error(
                        codes::E1406,
                        format!("{stat_name} `z:` expects a column name"),
                        node_span(value.syntax()),
                    ));
                    None
                }
                None => None,
            })
        };
        let Some(z_expr) = z_expr else {
            self.diag(Diagnostic::error(
                codes::E1406,
                format!(
                    "{stat_name} requires a z column (`z: column` or a third positional input)"
                ),
                stat_span,
            ));
            return Some(FrameIr::Cartesian(frames));
        };
        match &z_expr {
            AlgebraExpr::Name(n) => frames.push(FrameIr::Vector(self.resolve_column(n, table))),
            _ => {
                self.diag(Diagnostic::error(
                    codes::E1406,
                    format!("{stat_name} z input must be a column name"),
                    node_span(z_expr.syntax()),
                ));
                frames.push(FrameIr::Invalid);
            }
        }

        let frame = FrameIr::Cartesian(frames);
        self.require_xy_numeric_stat_inputs(&frame, stat_name);
        self.require_z_numeric_stat_input(&frame, stat_name);
        Some(frame)
    }

    pub(super) fn n_stat_inputs(
        &mut self,
        inputs: &[AlgebraExpr],
        table: &ActiveTable,
        stat_span: Span,
        stat_name: &str,
        count: usize,
    ) -> Option<FrameIr> {
        if inputs.len() != count {
            self.diag(Diagnostic::error(
                codes::E1404,
                format!("{stat_name} requires exactly {count} input columns"),
                stat_span,
            ));
            return None;
        }
        let mut frames = Vec::with_capacity(count);
        for input in inputs {
            match input {
                AlgebraExpr::Name(n) => frames.push(FrameIr::Vector(self.resolve_column(n, table))),
                _ => {
                    self.diag(Diagnostic::error(
                        codes::E1404,
                        format!("{stat_name} requires column inputs"),
                        stat_span,
                    ));
                    frames.push(FrameIr::Invalid);
                }
            }
        }
        Some(FrameIr::Cartesian(frames))
    }

    pub(super) fn require_numeric_stat_inputs(&mut self, frame: &FrameIr, stat_name: &str) {
        if let FrameIr::Cartesian(columns) = frame {
            for frame in columns {
                if let FrameIr::Vector(col) = frame {
                    if !matches!(
                        col.dtype,
                        DataType::Integer | DataType::Float | DataType::Unknown
                    ) {
                        self.diag(Diagnostic::error(
                            codes::E1404,
                            format!("{stat_name} input column `{}` is not numeric", col.name),
                            col.span,
                        ));
                    }
                }
            }
        }
    }

    pub(super) fn require_numeric_or_temporal_stat_inputs(
        &mut self,
        frame: &FrameIr,
        stat_name: &str,
    ) {
        if let FrameIr::Cartesian(columns) = frame {
            for frame in columns {
                if let FrameIr::Vector(col) = frame {
                    if !matches!(
                        col.dtype,
                        DataType::Integer
                            | DataType::Float
                            | DataType::Temporal
                            | DataType::Unknown
                    ) {
                        self.diag(Diagnostic::error(
                            codes::E1404,
                            format!(
                                "{stat_name} input column `{}` is not numeric or temporal",
                                col.name
                            ),
                            col.span,
                        ));
                    }
                }
            }
        }
    }

    pub(super) fn require_single_numeric_stat_input(&mut self, frame: &FrameIr, stat_name: &str) {
        if let FrameIr::Vector(col) = frame {
            if !matches!(
                col.dtype,
                DataType::Integer | DataType::Float | DataType::Unknown
            ) {
                self.diag(Diagnostic::error(
                    codes::E1404,
                    format!("{stat_name} input column `{}` is not numeric", col.name),
                    col.span,
                ));
            }
        }
    }

    pub(super) fn require_xy_numeric_stat_inputs(&mut self, frame: &FrameIr, stat_name: &str) {
        if let FrameIr::Cartesian(columns) = frame {
            for frame in columns.iter().take(2) {
                if let FrameIr::Vector(col) = frame {
                    if !matches!(
                        col.dtype,
                        DataType::Integer | DataType::Float | DataType::Unknown
                    ) {
                        self.diag(Diagnostic::error(
                            codes::E1408,
                            format!("{stat_name} x/y column `{}` is not numeric", col.name),
                            col.span,
                        ));
                    }
                }
            }
        }
    }

    fn require_z_numeric_stat_input(&mut self, frame: &FrameIr, stat_name: &str) {
        if let FrameIr::Cartesian(columns) = frame {
            if let Some(FrameIr::Vector(col)) = columns.get(2) {
                if !matches!(
                    col.dtype,
                    DataType::Integer | DataType::Float | DataType::Unknown
                ) {
                    self.diag(Diagnostic::error(
                        codes::E1407,
                        format!("{stat_name} z column `{}` is not numeric", col.name),
                        col.span,
                    ));
                }
            }
        }
    }

    pub(super) fn reject_geometry_stat_inputs(&mut self, frame: &FrameIr, stat_name: &str) {
        if let FrameIr::Cartesian(columns) = frame {
            for frame in columns {
                if let FrameIr::Vector(col) = frame {
                    if matches!(col.dtype, DataType::Geometry) {
                        self.diag(Diagnostic::error(
                            codes::E1404,
                            format!(
                                "{stat_name} input column `{}` is a geometry column",
                                col.name
                            ),
                            col.span,
                        ));
                    }
                }
            }
        }
    }
}
