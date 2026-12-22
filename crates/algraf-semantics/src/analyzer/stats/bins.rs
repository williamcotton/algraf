//! Bin intervals and closure, shared histogram conflicts, and cut boundaries.

use super::*;

impl Analyzer<'_> {
    pub(super) fn analyze_bin(
        &mut self,
        inputs: &[AlgebraExpr],
        args: &[Arg],
        table: &ActiveTable,
        stat_span: Span,
    ) -> Option<CheckedStat> {
        let input_frame = self.single_stat_input(inputs, table, stat_span, "Bin")?;
        if let FrameIr::Vector(col) = &input_frame {
            match col.dtype {
                DataType::Temporal | DataType::Integer | DataType::Float | DataType::Unknown => {}
                _ => self.diag(Diagnostic::error(
                    codes::E1404,
                    format!("Bin input column `{}` is not numeric or temporal", col.name),
                    col.span,
                )),
            }
        }
        let input_dtype = match &input_frame {
            FrameIr::Vector(col) => Some(col.dtype),
            _ => None,
        };
        let options = self.collect_bin_options(args, stat_span, input_dtype);
        let output_schema = stat_output_schema(StatKind::Bin, &input_frame);
        Some((input_frame, options, output_schema))
    }

    pub(super) fn analyze_cut(
        &mut self,
        inputs: &[AlgebraExpr],
        args: &[Arg],
        table: &ActiveTable,
        stat_span: Span,
    ) -> Option<CheckedStat> {
        let input_frame = self.single_stat_input(inputs, table, stat_span, "Cut")?;
        self.require_single_numeric_stat_input(&input_frame, "Cut");
        let (breaks, labels, output) =
            self.collect_cut_options(args, &input_frame, table, stat_span);
        let output_schema = cut_output_schema(table, &output);
        Some((
            input_frame,
            StatOptionsIr::Cut {
                breaks,
                labels,
                output,
            },
            output_schema,
        ))
    }

    fn collect_bin_options(
        &mut self,
        args: &[Arg],
        stat_span: Span,
        input_dtype: Option<DataType>,
    ) -> StatOptionsIr {
        let mut bins = None;
        let mut bin_width = None;
        let mut boundary = None;
        let mut closed = BinClosedIr::Left;
        let mut interval = None;
        let mut dup = DupGuard::new(codes::E1404, "Bin setting");
        for arg in args {
            let Some(name) = arg.key() else { continue };
            let key_span = node_span(arg.syntax());

            if dup.is_duplicate(&mut self.diagnostics, &name, key_span) {
                continue;
            }

            match name.as_str() {
                "bins" | "binWidth" | "boundary" => {
                    let Some(value) = arg.value() else {
                        continue;
                    };
                    match ValueForm::of(&value) {
                        ValueForm::Number(n) if n.is_finite() => {
                            if name == "bins" && n < 1.0 {
                                self.diag(Diagnostic::error(
                                    codes::E1404,
                                    "`bins` must be at least 1",
                                    node_span(value.syntax()),
                                ));
                            } else if name == "binWidth" && n <= 0.0 {
                                self.diag(Diagnostic::error(
                                    codes::E1404,
                                    "`binWidth` must be greater than 0",
                                    node_span(value.syntax()),
                                ));
                            } else {
                                match name.as_str() {
                                    "bins" => bins = Some(n),
                                    "binWidth" => bin_width = Some(n),
                                    _ => boundary = Some(n),
                                }
                            }
                        }
                        form => self.diag(Diagnostic::error(
                            codes::E1404,
                            format!(
                                "`{name}` expects a finite number, found {}",
                                form.describe()
                            ),
                            node_span(value.syntax()),
                        )),
                    }
                }
                "closed" => {
                    let Some(value) = arg.value() else {
                        continue;
                    };
                    match ValueForm::of(&value) {
                        ValueForm::Str(s) if s == "left" => closed = BinClosedIr::Left,
                        ValueForm::Str(s) if s == "right" => closed = BinClosedIr::Right,
                        ValueForm::Column(column) => {
                            let written = column.name().unwrap_or_else(|| "left".to_string());
                            self.diag(
                                Diagnostic::error(
                                    codes::E1404,
                                    "`closed` expects a quoted string value",
                                    node_span(value.syntax()),
                                )
                                .with_help(format!("write it as a string, e.g. {written:?}")),
                            );
                        }
                        form => self.diag(Diagnostic::error(
                            codes::E1404,
                            format!(
                                "`closed` expects one of [\"left\", \"right\"], found {}",
                                form.describe()
                            ),
                            node_span(value.syntax()),
                        )),
                    }
                }
                "interval" => {
                    let Some(value) = arg.value() else {
                        continue;
                    };
                    match ValueForm::of(&value) {
                        ValueForm::Str(s) => match parse_bin_interval(&s) {
                            Some(unit) => interval = Some(unit),
                            None => self.diag(Diagnostic::error(
                                codes::E1404,
                                format!("unknown temporal interval `{s}`"),
                                node_span(value.syntax()),
                            )),
                        },
                        ValueForm::Column(column) => {
                            let written = column.name().unwrap_or_else(|| "month".to_string());
                            self.diag(
                                Diagnostic::error(
                                    codes::E1404,
                                    "`interval` expects a quoted string value",
                                    node_span(value.syntax()),
                                )
                                .with_help(format!("write it as a string, e.g. {written:?}")),
                            );
                        }
                        form => self.diag(Diagnostic::error(
                            codes::E1404,
                            format!(
                                "`interval` expects a temporal interval string, found {}",
                                form.describe()
                            ),
                            node_span(value.syntax()),
                        )),
                    }
                }
                _ => self.diag(Diagnostic::error(
                    codes::E1404,
                    format!("unknown Bin setting `{name}`"),
                    key_span,
                )),
            }
        }
        if interval.is_some()
            && !matches!(
                input_dtype,
                Some(DataType::Temporal) | Some(DataType::Unknown) | None
            )
        {
            self.diag(Diagnostic::error(
                codes::E1404,
                "`interval` applies only to temporal `Bin` inputs",
                stat_span,
            ));
        }
        self.check_bin_conflict(
            bins.is_some(),
            bin_width.is_some(),
            boundary.is_some(),
            interval.is_some(),
            stat_span,
        );
        StatOptionsIr::Bin {
            bins,
            bin_width,
            boundary,
            closed,
            interval,
        }
    }

    /// `bins` and `binWidth` are mutually exclusive (spec §15.x). Shared by the
    /// explicit `Bin` derive and `Histogram`/`FreqPoly` lowering.
    pub(in crate::analyzer) fn check_bin_conflict(
        &mut self,
        has_bins: bool,
        has_bin_width: bool,
        has_boundary: bool,
        has_interval: bool,
        span: Span,
    ) {
        if has_bins && has_bin_width {
            self.diag(Diagnostic::error(
                codes::E1404,
                "`bins` and `binWidth` must not both be provided",
                span,
            ));
        }
        if has_interval && (has_bins || has_bin_width || has_boundary) {
            self.diag(Diagnostic::error(
                codes::E1404,
                "`interval` must not be combined with `bins`, `binWidth`, or `boundary`",
                span,
            ));
        }
    }

    fn collect_cut_options(
        &mut self,
        args: &[Arg],
        input_frame: &FrameIr,
        table: &ActiveTable,
        stat_span: Span,
    ) -> (Vec<f64>, Option<Vec<String>>, String) {
        let mut breaks = None;
        let mut labels = None;
        let mut output = match input_frame {
            FrameIr::Vector(column) => format!("{}_class", column.name),
            _ => "class".to_string(),
        };
        let mut dup = DupGuard::new(codes::E1404, "Cut setting");
        for arg in args {
            let Some(name) = arg.key() else { continue };
            let key_span = node_span(arg.syntax());
            if dup.is_duplicate(&mut self.diagnostics, &name, key_span) {
                continue;
            }
            match name.as_str() {
                "breaks" => {
                    if let Some(value) = arg.value() {
                        breaks = self.strict_number_array(&value, "`breaks`");
                    }
                }
                "labels" => {
                    if let Some(value) = arg.value() {
                        labels = self.string_array(&value, "`labels`");
                    }
                }
                "output" => {
                    let Some(value) = arg.value() else { continue };
                    match ValueForm::of(&value) {
                        ValueForm::Str(s) if !s.is_empty() => output = s,
                        _ => self.diag(Diagnostic::error(
                            codes::E1404,
                            "`output` expects a non-empty string",
                            node_span(value.syntax()),
                        )),
                    }
                }
                _ => self.diag(Diagnostic::error(
                    codes::E1404,
                    format!("unknown Cut setting `{name}`"),
                    key_span,
                )),
            }
        }
        let breaks = match breaks {
            Some(values) if !values.is_empty() => values,
            _ => {
                self.diag(Diagnostic::error(
                    codes::E1404,
                    "Cut requires `breaks:` with at least one finite number",
                    stat_span,
                ));
                vec![0.0]
            }
        };
        if let Some(labels) = &labels {
            if labels.len() != breaks.len() {
                self.diag(Diagnostic::error(
                    codes::E1404,
                    "`labels` length must match `breaks` length for Cut",
                    stat_span,
                ));
            }
        }
        if !table.has_unknown_columns() && table.get(&output).is_some() {
            self.diag(Diagnostic::error(
                codes::E1404,
                format!("Cut output column `{output}` already exists"),
                stat_span,
            ));
        }
        (breaks, labels, output)
    }

    fn strict_number_array(&mut self, value: &ValueExpr, label: &str) -> Option<Vec<f64>> {
        let ValueForm::Array(Some(values)) = ValueForm::of(value) else {
            self.diag(Diagnostic::error(
                codes::E1404,
                format!("{label} expects an array of finite numbers"),
                node_span(value.syntax()),
            ));
            return None;
        };
        if values.iter().any(|n| !n.is_finite()) || !values.windows(2).all(|w| w[0] < w[1]) {
            self.diag(Diagnostic::error(
                codes::E1404,
                format!("{label} values must be strictly increasing finite numbers"),
                node_span(value.syntax()),
            ));
            return None;
        }
        Some(values)
    }

    fn string_array(&mut self, value: &ValueExpr, label: &str) -> Option<Vec<String>> {
        match ValueForm::of(value) {
            ValueForm::StringArray(Some(values)) => Some(values),
            _ => {
                self.diag(Diagnostic::error(
                    codes::E1404,
                    format!("{label} expects an array of strings"),
                    node_span(value.syntax()),
                ));
                None
            }
        }
    }
}

pub(in crate::analyzer) fn parse_bin_interval(value: &str) -> Option<BinIntervalIr> {
    match value {
        "minute" => Some(BinIntervalIr::Minute),
        "hour" => Some(BinIntervalIr::Hour),
        "day" => Some(BinIntervalIr::Day),
        "week" => Some(BinIntervalIr::Week),
        "month" => Some(BinIntervalIr::Month),
        "quarter" => Some(BinIntervalIr::Quarter),
        "year" => Some(BinIntervalIr::Year),
        _ => None,
    }
}

fn cut_output_schema(table: &ActiveTable, output: &str) -> Vec<ColumnDefIr> {
    let mut schema = pass_through_output_schema(table);
    if !schema.iter().any(|column| column.name == output) {
        schema.push(ColumnDefIr {
            name: output.to_string(),
            dtype: DataType::String,
        });
    }
    schema
}
