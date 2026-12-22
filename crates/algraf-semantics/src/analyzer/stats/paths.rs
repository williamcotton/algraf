//! Step, jitter, vector endpoint and curve construction.

use super::*;

impl Analyzer<'_> {
    pub(super) fn analyze_step_vertices(
        &mut self,
        inputs: &[AlgebraExpr],
        args: &[Arg],
        table: &ActiveTable,
        stat_span: Span,
    ) -> Option<CheckedStat> {
        let input_frame = self.n_stat_inputs(inputs, table, stat_span, "StepVertices", 2)?;
        self.reject_geometry_stat_inputs(&input_frame, "StepVertices");
        let options = self.collect_step_vertices_options(args);
        let output_schema = stat_output_schema(StatKind::StepVertices, &input_frame);
        Some((input_frame, options, output_schema))
    }

    pub(super) fn analyze_jitter_points(
        &mut self,
        inputs: &[AlgebraExpr],
        args: &[Arg],
        table: &ActiveTable,
        stat_span: Span,
    ) -> Option<CheckedStat> {
        let input_frame = self.n_stat_inputs(inputs, table, stat_span, "JitterPoints", 2)?;
        self.require_numeric_or_temporal_stat_inputs(&input_frame, "JitterPoints");
        let options = self.collect_jitter_points_options(args);
        let output_schema = primitive_output_schema(
            crate::planning::jitter_points_output_schema(),
            table,
            &["x", "y"],
        );
        Some((input_frame, options, output_schema))
    }

    pub(super) fn analyze_vector_endpoints(
        &mut self,
        inputs: &[AlgebraExpr],
        args: &[Arg],
        table: &ActiveTable,
        stat_span: Span,
    ) -> Option<CheckedStat> {
        let input_frame = self.n_stat_inputs(inputs, table, stat_span, "VectorEndpoints", 4)?;
        self.require_numeric_stat_inputs(&input_frame, "VectorEndpoints");
        let options = self.collect_vector_endpoints_options(args);
        let output_schema = primitive_output_schema(
            crate::planning::vector_endpoints_output_schema(),
            table,
            &["x", "y", "xend", "yend"],
        );
        Some((input_frame, options, output_schema))
    }

    pub(super) fn analyze_curve_sample(
        &mut self,
        inputs: &[AlgebraExpr],
        args: &[Arg],
        table: &ActiveTable,
        stat_span: Span,
    ) -> Option<CheckedStat> {
        let input_frame = self.n_stat_inputs(inputs, table, stat_span, "CurveSample", 4)?;
        self.require_numeric_stat_inputs(&input_frame, "CurveSample");
        let options = self.collect_curve_sample_options(args);
        let output_schema = primitive_output_schema(
            crate::planning::curve_sample_output_schema(),
            table,
            &["x", "y", "link_id"],
        );
        Some((input_frame, options, output_schema))
    }

    fn collect_step_vertices_options(&mut self, args: &[Arg]) -> StatOptionsIr {
        let mut direction = StepDirectionIr::Hv;
        let mut dup = DupGuard::new(codes::E1404, "StepVertices setting");
        for arg in args {
            let Some(name) = arg.key() else { continue };
            let key_span = node_span(arg.syntax());
            if dup.is_duplicate(&mut self.diagnostics, &name, key_span) {
                continue;
            }
            match name.as_str() {
                "direction" => {
                    let Some(value) = arg.value() else { continue };
                    match ValueForm::of(&value) {
                        ValueForm::Str(s) if s == "hv" => direction = StepDirectionIr::Hv,
                        ValueForm::Str(s) if s == "vh" => direction = StepDirectionIr::Vh,
                        _ => self.diag(Diagnostic::error(
                            codes::E1404,
                            "`direction` expects \"hv\" or \"vh\"",
                            node_span(value.syntax()),
                        )),
                    }
                }
                _ => self.diag(Diagnostic::error(
                    codes::E1404,
                    format!("unknown StepVertices setting `{name}`"),
                    key_span,
                )),
            }
        }
        StatOptionsIr::StepVertices { direction }
    }

    fn collect_vector_endpoints_options(&mut self, args: &[Arg]) -> StatOptionsIr {
        let mut length_scale = None;
        let mut dup = DupGuard::new(codes::E1404, "VectorEndpoints setting");
        for arg in args {
            let Some(name) = arg.key() else { continue };
            let key_span = node_span(arg.syntax());
            if dup.is_duplicate(&mut self.diagnostics, &name, key_span) {
                continue;
            }
            match name.as_str() {
                "lengthScale" => {
                    let Some(value) = arg.value() else { continue };
                    match ValueForm::of(&value) {
                        ValueForm::Number(n) if n.is_finite() && n >= 0.0 => length_scale = Some(n),
                        _ => self.diag(Diagnostic::error(
                            codes::E1404,
                            "`lengthScale` expects a non-negative number",
                            node_span(value.syntax()),
                        )),
                    }
                }
                _ => self.diag(Diagnostic::error(
                    codes::E1404,
                    format!("unknown VectorEndpoints setting `{name}`"),
                    key_span,
                )),
            }
        }
        StatOptionsIr::VectorEndpoints { length_scale }
    }

    fn collect_jitter_points_options(&mut self, args: &[Arg]) -> StatOptionsIr {
        let mut width = 0.0;
        let mut height = 0.0;
        let mut dup = DupGuard::new(codes::E1404, "JitterPoints setting");
        for arg in args {
            let Some(name) = arg.key() else { continue };
            let key_span = node_span(arg.syntax());
            if dup.is_duplicate(&mut self.diagnostics, &name, key_span) {
                continue;
            }
            match name.as_str() {
                "width" => {
                    if let Some(value) = self.non_negative_number_option(arg, "width") {
                        width = value;
                    }
                }
                "height" => {
                    if let Some(value) = self.non_negative_number_option(arg, "height") {
                        height = value;
                    }
                }
                _ => self.diag(Diagnostic::error(
                    codes::E1404,
                    format!("unknown JitterPoints setting `{name}`"),
                    key_span,
                )),
            }
        }
        StatOptionsIr::JitterPoints { width, height }
    }

    fn collect_curve_sample_options(&mut self, args: &[Arg]) -> StatOptionsIr {
        let mut curvature = 0.35;
        let mut points = 16usize;
        let mut dup = DupGuard::new(codes::E1404, "CurveSample setting");
        for arg in args {
            let Some(name) = arg.key() else { continue };
            let key_span = node_span(arg.syntax());
            if dup.is_duplicate(&mut self.diagnostics, &name, key_span) {
                continue;
            }
            match name.as_str() {
                "curvature" => {
                    let Some(value) = arg.value() else { continue };
                    match ValueForm::of(&value) {
                        ValueForm::Number(n) if n.is_finite() => curvature = n,
                        _ => self.diag(Diagnostic::error(
                            codes::E1404,
                            "`curvature` expects a finite number",
                            node_span(value.syntax()),
                        )),
                    }
                }
                "points" => {
                    let Some(value) = arg.value() else { continue };
                    match ValueForm::of(&value) {
                        ValueForm::Number(n)
                            if n.is_finite() && n.fract() == 0.0 && (2.0..=1024.0).contains(&n) =>
                        {
                            points = n as usize
                        }
                        _ => self.diag(Diagnostic::error(
                            codes::E1404,
                            "`points` expects an integer from 2 to 1024",
                            node_span(value.syntax()),
                        )),
                    }
                }
                _ => self.diag(Diagnostic::error(
                    codes::E1404,
                    format!("unknown CurveSample setting `{name}`"),
                    key_span,
                )),
            }
        }
        StatOptionsIr::CurveSample { curvature, points }
    }
}
