//! Grouped and binned summaries, including reducer checks shared with z fields.

use super::*;

const SUMMARY_REDUCERS: &[SummaryReducerIr] = &[
    SummaryReducerIr::Count,
    SummaryReducerIr::Mean,
    SummaryReducerIr::Min,
    SummaryReducerIr::Max,
    SummaryReducerIr::Sum,
    SummaryReducerIr::Median,
    SummaryReducerIr::MeanSe,
];
const SUMMARY_REDUCER_HELP: &str =
    "`reducer` expects \"count\", \"mean\", \"min\", \"max\", \"sum\", \"median\", or \"mean_se\"";
const SUMMARY_REDUCER_CONTEXT: &str = "summary stats";

impl Analyzer<'_> {
    pub(super) fn analyze_summary(
        &mut self,
        inputs: &[AlgebraExpr],
        args: &[Arg],
        table: &ActiveTable,
        stat_span: Span,
    ) -> Option<CheckedStat> {
        let input_frame = self.single_stat_input(inputs, table, stat_span, "Summary")?;
        let (by, reducer) = self.collect_summary_options(args, table, "Summary");
        if reducer != SummaryReducerIr::Count {
            self.require_single_numeric_stat_input(&input_frame, "Summary");
        }
        let group_schema = column_defs_from_refs(&by);
        let output_schema = crate::planning::summary_output_schema(
            &group_schema,
            reducer == SummaryReducerIr::MeanSe,
        );
        Some((
            input_frame,
            StatOptionsIr::Summary { by, reducer },
            output_schema,
        ))
    }

    pub(super) fn analyze_summary_bin(
        &mut self,
        inputs: &[AlgebraExpr],
        args: &[Arg],
        table: &ActiveTable,
        stat_span: Span,
    ) -> Option<CheckedStat> {
        let input_frame = self.two_stat_inputs(inputs, table, stat_span, "SummaryBin")?;
        self.require_xy_numeric_stat_inputs(&input_frame, "SummaryBin");
        let (by, reducer, bins, bin_width, boundary, closed) =
            self.collect_summarybin_options(args, table, stat_span);
        let group_schema = column_defs_from_refs(&by);
        let output_schema = crate::planning::summarybin_output_schema(
            &group_schema,
            reducer == SummaryReducerIr::MeanSe,
        );
        Some((
            input_frame,
            StatOptionsIr::SummaryBin {
                by,
                bins,
                bin_width,
                boundary,
                closed,
                reducer,
            },
            output_schema,
        ))
    }

    fn collect_summary_options(
        &mut self,
        args: &[Arg],
        table: &ActiveTable,
        stat_name: &str,
    ) -> (Vec<ColumnRef>, SummaryReducerIr) {
        let mut by = Vec::new();
        let mut reducer = SummaryReducerIr::Mean;
        let mut dup = DupGuard::new(codes::E1404, "Summary setting");
        for arg in args {
            let Some(name) = arg.key() else { continue };
            let key_span = node_span(arg.syntax());
            if dup.is_duplicate(&mut self.diagnostics, &name, key_span) {
                continue;
            }
            match name.as_str() {
                "by" => by = self.column_array_arg(arg, table, "`by`"),
                "reducer" => {
                    let Some(value) = arg.value() else { continue };
                    if let Some(parsed) = self.summary_reducer_arg(
                        &value,
                        SUMMARY_REDUCERS,
                        SUMMARY_REDUCER_HELP,
                        SUMMARY_REDUCER_CONTEXT,
                    ) {
                        reducer = parsed;
                    }
                }
                _ => self.diag(Diagnostic::error(
                    codes::E1404,
                    format!("unknown {stat_name} setting `{name}`"),
                    key_span,
                )),
            }
        }
        (by, reducer)
    }

    fn collect_summarybin_options(
        &mut self,
        args: &[Arg],
        table: &ActiveTable,
        stat_span: Span,
    ) -> (
        Vec<ColumnRef>,
        SummaryReducerIr,
        Option<f64>,
        Option<f64>,
        Option<f64>,
        BinClosedIr,
    ) {
        let mut by = Vec::new();
        let mut reducer = SummaryReducerIr::Mean;
        let mut bins = None;
        let mut bin_width = None;
        let mut boundary = None;
        let mut closed = BinClosedIr::Left;
        let mut dup = DupGuard::new(codes::E1404, "SummaryBin setting");
        for arg in args {
            let Some(name) = arg.key() else { continue };
            let key_span = node_span(arg.syntax());
            if dup.is_duplicate(&mut self.diagnostics, &name, key_span) {
                continue;
            }
            match name.as_str() {
                "by" => by = self.column_array_arg(arg, table, "`by`"),
                "reducer" => {
                    let Some(value) = arg.value() else { continue };
                    if let Some(parsed) = self.summary_reducer_arg(
                        &value,
                        SUMMARY_REDUCERS,
                        SUMMARY_REDUCER_HELP,
                        SUMMARY_REDUCER_CONTEXT,
                    ) {
                        reducer = parsed;
                    }
                }
                "bins" | "binWidth" | "boundary" => {
                    let Some(value) = arg.value() else { continue };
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
                        _ => self.diag(Diagnostic::error(
                            codes::E1404,
                            format!("`{name}` expects a finite number"),
                            node_span(value.syntax()),
                        )),
                    }
                }
                "closed" => {
                    let Some(value) = arg.value() else { continue };
                    match ValueForm::of(&value) {
                        ValueForm::Str(s) if s == "left" => closed = BinClosedIr::Left,
                        ValueForm::Str(s) if s == "right" => closed = BinClosedIr::Right,
                        _ => self.diag(Diagnostic::error(
                            codes::E1404,
                            "`closed` expects \"left\" or \"right\"",
                            node_span(value.syntax()),
                        )),
                    }
                }
                _ => self.diag(Diagnostic::error(
                    codes::E1404,
                    format!("unknown SummaryBin setting `{name}`"),
                    key_span,
                )),
            }
        }
        self.check_bin_conflict(
            bins.is_some(),
            bin_width.is_some(),
            boundary.is_some(),
            false,
            stat_span,
        );
        (by, reducer, bins, bin_width, boundary, closed)
    }

    fn column_array_arg(&mut self, arg: &Arg, table: &ActiveTable, label: &str) -> Vec<ColumnRef> {
        let Some(value) = arg.value() else {
            return Vec::new();
        };
        match value {
            ValueExpr::Array(array) => array
                .values()
                .into_iter()
                .filter_map(|item| match item {
                    ValueExpr::Algebra(AlgebraExpr::Name(name)) => {
                        Some(self.resolve_column(&name, table))
                    }
                    _ => {
                        self.diag(Diagnostic::error(
                            codes::E1404,
                            format!("{label} expects an array of column names"),
                            node_span(item.syntax()),
                        ));
                        None
                    }
                })
                .collect(),
            ValueExpr::Algebra(AlgebraExpr::Name(name)) => vec![self.resolve_column(&name, table)],
            other => {
                self.diag(Diagnostic::error(
                    codes::E1404,
                    format!("{label} expects a column name or array of column names"),
                    node_span(other.syntax()),
                ));
                Vec::new()
            }
        }
    }

    pub(super) fn summary_reducer_arg(
        &mut self,
        value: &ValueExpr,
        allowed: &[SummaryReducerIr],
        expected: &'static str,
        context: &'static str,
    ) -> Option<SummaryReducerIr> {
        match ValueForm::of(value) {
            ValueForm::Str(s) => match parse_summary_reducer(&s) {
                Some(parsed) if allowed.contains(&parsed) => Some(parsed),
                Some(_) => {
                    self.diag(Diagnostic::error(
                        codes::E1404,
                        format!("reducer `{s}` is not supported for {context}; {expected}"),
                        node_span(value.syntax()),
                    ));
                    None
                }
                None => {
                    self.diag(Diagnostic::error(
                        codes::E1404,
                        format!("unknown reducer `{s}`"),
                        node_span(value.syntax()),
                    ));
                    None
                }
            },
            _ => {
                self.diag(Diagnostic::error(
                    codes::E1404,
                    expected,
                    node_span(value.syntax()),
                ));
                None
            }
        }
    }
}

fn column_defs_from_refs(columns: &[ColumnRef]) -> Vec<ColumnDefIr> {
    columns
        .iter()
        .map(|column| ColumnDefIr {
            name: column.name.clone(),
            dtype: column.dtype,
        })
        .collect()
}

fn parse_summary_reducer(value: &str) -> Option<SummaryReducerIr> {
    match value {
        "count" => Some(SummaryReducerIr::Count),
        "mean" => Some(SummaryReducerIr::Mean),
        "min" => Some(SummaryReducerIr::Min),
        "max" => Some(SummaryReducerIr::Max),
        "sum" => Some(SummaryReducerIr::Sum),
        "median" => Some(SummaryReducerIr::Median),
        "mean_se" | "se" => Some(SummaryReducerIr::MeanSe),
        _ => None,
    }
}
