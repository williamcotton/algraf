//! Bivariate bins and summaries, density grids and contour levels.

use super::*;

const Z_FIELD_REDUCERS: &[SummaryReducerIr] = &[
    SummaryReducerIr::Count,
    SummaryReducerIr::Mean,
    SummaryReducerIr::Min,
    SummaryReducerIr::Max,
    SummaryReducerIr::Sum,
    SummaryReducerIr::Median,
];
const Z_FIELD_REDUCER_HELP: &str =
    "`reducer` expects \"count\", \"mean\", \"min\", \"max\", \"sum\", or \"median\"";
const Z_FIELD_REDUCER_CONTEXT: &str = "z-field summary stats";

impl Analyzer<'_> {
    pub(super) fn analyze_bin2d(
        &mut self,
        kind: StatKind,
        inputs: &[AlgebraExpr],
        args: &[Arg],
        table: &ActiveTable,
        stat_span: Span,
    ) -> Option<CheckedStat> {
        let label = if kind == StatKind::Bin2D {
            "Bin2D"
        } else {
            "HexBin"
        };
        let input_frame = self.two_stat_inputs(inputs, table, stat_span, label)?;
        if let FrameIr::Cartesian(columns) = &input_frame {
            for frame in columns {
                if let FrameIr::Vector(col) = frame {
                    if !matches!(
                        col.dtype,
                        DataType::Integer | DataType::Float | DataType::Unknown
                    ) {
                        self.diag(Diagnostic::error(
                            codes::E1404,
                            format!("{label} input column `{}` is not numeric", col.name),
                            col.span,
                        ));
                    }
                }
            }
        }
        let options = self.collect_bin2d_options(args, stat_span, kind);
        let output_schema = stat_output_schema(kind, &input_frame);
        Some((input_frame, options, output_schema))
    }

    pub(super) fn analyze_summary2d(
        &mut self,
        kind: StatKind,
        inputs: &[AlgebraExpr],
        args: &[Arg],
        table: &ActiveTable,
        stat_span: Span,
    ) -> Option<CheckedStat> {
        let label = kind.display_name();
        let input_frame = self.xyz_stat_inputs(inputs, args, table, stat_span, label)?;
        let options = self.collect_summary2d_options(args, stat_span, kind);
        let output_schema = stat_output_schema(kind, &input_frame);
        Some((input_frame, options, output_schema))
    }

    pub(super) fn analyze_contours(
        &mut self,
        kind: StatKind,
        inputs: &[AlgebraExpr],
        args: &[Arg],
        table: &ActiveTable,
        stat_span: Span,
    ) -> Option<CheckedStat> {
        let label = kind.display_name();
        let input_frame = self.xyz_stat_inputs(inputs, args, table, stat_span, label)?;
        let bands = kind == StatKind::ContourBands;
        let options = match kind {
            StatKind::ContourLines => StatOptionsIr::ContourLines {
                levels: self.collect_level_options(args, label, bands),
            },
            StatKind::ContourBands => StatOptionsIr::ContourBands {
                levels: self.collect_level_options(args, label, bands),
            },
            _ => unreachable!(),
        };
        let output_schema = stat_output_schema(kind, &input_frame);
        Some((input_frame, options, output_schema))
    }

    pub(super) fn analyze_density2d(
        &mut self,
        kind: StatKind,
        inputs: &[AlgebraExpr],
        args: &[Arg],
        table: &ActiveTable,
        stat_span: Span,
    ) -> Option<CheckedStat> {
        let label = kind.display_name();
        let input_frame = self.two_stat_inputs(inputs, table, stat_span, label)?;
        self.require_xy_numeric_stat_inputs(&input_frame, label);
        let (bandwidth, grid, levels) = self.collect_density2d_options(args, stat_span, kind);
        let options = match kind {
            StatKind::Density2D => StatOptionsIr::Density2D { bandwidth, grid },
            StatKind::Density2DContours => StatOptionsIr::Density2DContours {
                bandwidth,
                grid,
                levels,
            },
            StatKind::Density2DBands => StatOptionsIr::Density2DBands {
                bandwidth,
                grid,
                levels,
            },
            _ => unreachable!(),
        };
        let output_schema = stat_output_schema(kind, &input_frame);
        Some((input_frame, options, output_schema))
    }

    fn collect_bin2d_options(
        &mut self,
        args: &[Arg],
        stat_span: Span,
        kind: StatKind,
    ) -> StatOptionsIr {
        let (noun, label) = if kind == StatKind::Bin2D {
            ("Bin2D setting", "Bin2D")
        } else {
            ("HexBin setting", "HexBin")
        };
        let mut bins = None;
        let mut dup = DupGuard::new(codes::E1404, noun);
        for arg in args {
            let Some(name) = arg.key() else { continue };
            let key_span = node_span(arg.syntax());
            if dup.is_duplicate(&mut self.diagnostics, &name, key_span) {
                continue;
            }
            match name.as_str() {
                "bins" => {
                    let Some(value) = arg.value() else { continue };
                    match ValueForm::of(&value) {
                        ValueForm::Number(n) if n.is_finite() && n >= 1.0 => bins = Some(n),
                        _ => self.diag(Diagnostic::error(
                            codes::E1404,
                            "`bins` must be at least 1",
                            node_span(value.syntax()),
                        )),
                    }
                }
                _ => self.diag(Diagnostic::error(
                    codes::E1404,
                    format!("unknown {label} setting `{name}`"),
                    key_span,
                )),
            }
        }
        let _ = stat_span;
        if kind == StatKind::Bin2D {
            StatOptionsIr::Bin2D { bins }
        } else {
            StatOptionsIr::HexBin { bins }
        }
    }

    fn collect_summary2d_options(
        &mut self,
        args: &[Arg],
        _stat_span: Span,
        kind: StatKind,
    ) -> StatOptionsIr {
        let label = kind.display_name();
        let mut bins = GridBinsIr::default();
        let mut reducer = SummaryReducerIr::Mean;
        let mut dup = DupGuard::new(codes::E1404, "summary setting");
        for arg in args {
            let Some(name) = arg.key() else { continue };
            let key_span = node_span(arg.syntax());
            if name == "z" {
                continue;
            }
            if dup.is_duplicate(&mut self.diagnostics, &name, key_span) {
                continue;
            }
            match name.as_str() {
                "bins" => bins = self.grid_bins_arg(arg, "bins", 1.0),
                "reducer" => {
                    let Some(value) = arg.value() else { continue };
                    if let Some(parsed) = self.summary_reducer_arg(
                        &value,
                        Z_FIELD_REDUCERS,
                        Z_FIELD_REDUCER_HELP,
                        Z_FIELD_REDUCER_CONTEXT,
                    ) {
                        reducer = parsed;
                    }
                }
                _ => self.diag(Diagnostic::error(
                    codes::E1404,
                    format!("unknown {label} setting `{name}`"),
                    key_span,
                )),
            }
        }
        if kind == StatKind::Summary2D {
            StatOptionsIr::Summary2D { bins, reducer }
        } else {
            StatOptionsIr::SummaryHex {
                bins: bins.x.or(bins.y),
                reducer,
            }
        }
    }

    fn collect_level_options(&mut self, args: &[Arg], stat_name: &str, bands: bool) -> LevelSpecIr {
        let mut levels = LevelSpecIr::default();
        let mut dup = DupGuard::new(codes::E1404, "contour setting");
        for arg in args {
            let Some(name) = arg.key() else { continue };
            let key_span = node_span(arg.syntax());
            if name == "z" {
                continue;
            }
            if dup.is_duplicate(&mut self.diagnostics, &name, key_span) {
                continue;
            }
            match name.as_str() {
                "levels" => {
                    let Some(value) = arg.value() else { continue };
                    match ValueForm::of(&value) {
                        ValueForm::Number(n) if n.is_finite() && n >= 1.0 => {
                            levels = LevelSpecIr::Count(Some(n))
                        }
                        ValueForm::Array(Some(values)) => {
                            let min_len = if bands { 2 } else { 1 };
                            if values.len() < min_len
                                || !values.iter().all(|n| n.is_finite())
                                || !values.windows(2).all(|w| w[0] < w[1])
                            {
                                self.diag(Diagnostic::error(
                                    codes::E1404,
                                    if bands {
                                        "`levels` expects at least two strictly increasing finite numbers"
                                    } else {
                                        "`levels` expects strictly increasing finite numbers"
                                    },
                                    node_span(value.syntax()),
                                ));
                            } else {
                                levels = LevelSpecIr::Values(values);
                            }
                        }
                        _ => self.diag(Diagnostic::error(
                            codes::E1404,
                            "`levels` expects a count or an array of finite numbers",
                            node_span(value.syntax()),
                        )),
                    }
                }
                _ => self.diag(Diagnostic::error(
                    codes::E1404,
                    format!("unknown {stat_name} setting `{name}`"),
                    key_span,
                )),
            }
        }
        levels
    }

    fn collect_density2d_options(
        &mut self,
        args: &[Arg],
        _stat_span: Span,
        kind: StatKind,
    ) -> (Option<f64>, GridBinsIr, LevelSpecIr) {
        let label = kind.display_name();
        let mut bandwidth = None;
        let mut grid = GridBinsIr::default();
        let mut levels = LevelSpecIr::default();
        let mut dup = DupGuard::new(codes::E1404, "Density2D setting");
        for arg in args {
            let Some(name) = arg.key() else { continue };
            let key_span = node_span(arg.syntax());
            if dup.is_duplicate(&mut self.diagnostics, &name, key_span) {
                continue;
            }
            match name.as_str() {
                "bandwidth" => {
                    let Some(value) = arg.value() else { continue };
                    match ValueForm::of(&value) {
                        ValueForm::Number(n) if n.is_finite() && n > 0.0 => bandwidth = Some(n),
                        _ => self.diag(Diagnostic::error(
                            codes::E1404,
                            "`bandwidth` expects a positive finite number",
                            node_span(value.syntax()),
                        )),
                    }
                }
                "grid" => grid = self.grid_bins_arg(arg, "grid", 2.0),
                "levels" if kind != StatKind::Density2D => {
                    levels = self.collect_level_options(
                        std::slice::from_ref(arg),
                        label,
                        kind == StatKind::Density2DBands,
                    );
                }
                "levels" => self.diag(Diagnostic::error(
                    codes::E1404,
                    "`levels` applies only to Density2DContours and Density2DBands",
                    key_span,
                )),
                _ => self.diag(Diagnostic::error(
                    codes::E1404,
                    format!("unknown {label} setting `{name}`"),
                    key_span,
                )),
            }
        }
        (bandwidth, grid, levels)
    }

    fn grid_bins_arg(&mut self, arg: &Arg, name: &str, min: f64) -> GridBinsIr {
        let Some(value) = arg.value() else {
            return GridBinsIr::default();
        };
        match ValueForm::of(&value) {
            ValueForm::Number(n) if n.is_finite() && n >= min => GridBinsIr::uniform(Some(n)),
            ValueForm::Array(Some(values))
                if values.len() == 2 && values.iter().all(|n| n.is_finite() && *n >= min) =>
            {
                GridBinsIr {
                    x: Some(values[0]),
                    y: Some(values[1]),
                }
            }
            _ => {
                self.diag(Diagnostic::error(
                    codes::E1404,
                    format!("`{name}` expects a number >= {min} or a two-number array"),
                    node_span(value.syntax()),
                ));
                GridBinsIr::default()
            }
        }
    }
}
