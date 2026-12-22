//! Explicit `Derive` stat analysis (spec §13.4): dependency ordering, stat
//! input arity, setting validation, and derived output schemas.

mod bins;
mod grids;
mod inputs;
mod intervals;
mod partition;
mod paths;
mod summaries;

use std::collections::{HashMap, HashSet};

use algraf_core::{codes, Diagnostic, Span};
use algraf_data::DataType;
use algraf_syntax::ast::{AlgebraExpr, Arg, ChartBlock, ChartItem, DeriveDecl, ValueExpr};
use algraf_syntax::node_span;

use super::args::DupGuard;
use super::context::{ActiveTable, Analyzer, ValueForm};
use crate::ir::*;
use crate::planning::stat_output_schema;
pub(super) use bins::parse_bin_interval;

type CheckedStat = (FrameIr, StatOptionsIr, Vec<ColumnDefIr>);

impl Analyzer<'_> {
    // --- Derive (spec §13.4) ---

    pub(super) fn resolve_chart_derives(&mut self, chart: &ChartBlock) -> Vec<DeriveIr> {
        let mut decls = Vec::new();
        let mut seen_names: HashMap<String, Span> = HashMap::new();

        for item in chart.items() {
            let ChartItem::Derive(derive) = item else {
                continue;
            };
            let span = node_span(derive.syntax());
            let Some(name) = derive.name() else { continue };
            if let Some(&first) = seen_names.get(&name) {
                self.diag(
                    Diagnostic::error(
                        codes::E1104,
                        format!("duplicate derived table `{name}`"),
                        span,
                    )
                    .with_related(first, "first defined here"),
                );
                continue;
            }
            seen_names.insert(name.clone(), span);
            decls.push((name, derive));
        }

        let name_to_index: HashMap<String, usize> = decls
            .iter()
            .enumerate()
            .map(|(index, (name, _))| (name.clone(), index))
            .collect();
        let mut deps: Vec<HashSet<usize>> = vec![HashSet::new(); decls.len()];
        for (index, (_, derive)) in decls.iter().enumerate() {
            let Some(source) = derive.source_name() else {
                continue;
            };
            if self.table_names.contains(&source) {
                continue;
            }
            if let Some(&producer) = name_to_index.get(&source) {
                deps[index].insert(producer);
            }
        }

        let mut resolved = HashSet::new();
        let mut pending: HashSet<usize> = (0..decls.len()).collect();
        let mut out = Vec::new();
        let mut schemas: HashMap<usize, Vec<ColumnDefIr>> = HashMap::new();

        while !pending.is_empty() {
            let mut ready: Vec<usize> = pending
                .iter()
                .copied()
                .filter(|index| deps[*index].iter().all(|dep| resolved.contains(dep)))
                .collect();
            ready.sort_unstable();

            if ready.is_empty() {
                for index in pending.iter().copied() {
                    let (_, derive) = &decls[index];
                    self.diag(Diagnostic::error(
                        codes::E1501,
                        "cycle between derived table declarations",
                        node_span(derive.syntax()),
                    ));
                }
                break;
            }

            for index in ready {
                pending.remove(&index);
                let Some((data, table)) =
                    self.derive_input_table(&decls[index].1, &name_to_index, &schemas)
                else {
                    resolved.insert(index);
                    continue;
                };
                if let Some(ir) = self.derive(&decls[index].1, &table, data) {
                    schemas.insert(index, ir.output_schema.clone());
                    out.push(ir);
                }
                resolved.insert(index);
            }
        }

        out
    }

    fn derive_input_table(
        &mut self,
        derive: &DeriveDecl,
        name_to_index: &HashMap<String, usize>,
        schemas: &HashMap<usize, Vec<ColumnDefIr>>,
    ) -> Option<(SpaceDataRef, ActiveTable)> {
        let Some(source) = derive.source_name() else {
            return Some((SpaceDataRef::Primary, self.primary_table()));
        };

        if self.table_names.contains(&source) {
            let table = self.table_active(&source);
            return Some((SpaceDataRef::Table(source), table));
        }

        if let Some(index) = name_to_index.get(&source) {
            let schema = schemas.get(index)?;
            return Some((SpaceDataRef::Derived(source), ActiveTable::from_ir(schema)));
        }

        let span = derive
            .source_name_span()
            .unwrap_or_else(|| node_span(derive.syntax()));
        self.diag(Diagnostic::error(
            codes::E1103,
            format!("unknown table `{source}`"),
            span,
        ));
        None
    }

    fn derive(
        &mut self,
        derive: &DeriveDecl,
        table: &ActiveTable,
        data: SpaceDataRef,
    ) -> Option<DeriveIr> {
        let span = node_span(derive.syntax());
        let name = derive.name()?;

        let stat = derive.stat()?;
        let stat_name = stat.name().unwrap_or_default();
        let stat_span = node_span(stat.syntax());
        let Some(kind) = crate::discovery::derive_stat(&stat_name) else {
            let supported = crate::discovery::DERIVE_STATS
                .iter()
                .map(|s| format!("`{}`", s.display_name()))
                .collect::<Vec<_>>()
                .join(", ");
            self.diag(Diagnostic::error(
                codes::E1403,
                format!("unknown stat `{stat_name}`; supported stats are {supported}"),
                stat_span,
            ));
            return None;
        };

        let inputs = stat.inputs();
        let args = stat.args();
        let (input_frame, options, output_schema) = match kind {
            StatKind::Bin => self.analyze_bin(&inputs, &args, table, stat_span)?,
            StatKind::Smooth => {
                let input_frame = self.two_stat_inputs(&inputs, table, stat_span, "Smooth")?;
                self.require_numeric_stat_inputs(&input_frame, "Smooth");
                let options = self.collect_smooth_options(&args, stat_span);
                let se = matches!(&options, StatOptionsIr::Smooth { se: true, .. });
                let output_schema = crate::planning::smooth_output_schema(se);
                (input_frame, options, output_schema)
            }
            StatKind::StepVertices => {
                self.analyze_step_vertices(&inputs, &args, table, stat_span)?
            }
            StatKind::JitterPoints => {
                self.analyze_jitter_points(&inputs, &args, table, stat_span)?
            }
            StatKind::VectorEndpoints => {
                self.analyze_vector_endpoints(&inputs, &args, table, stat_span)?
            }
            StatKind::CurveSample => self.analyze_curve_sample(&inputs, &args, table, stat_span)?,
            StatKind::IntervalSegments => {
                self.analyze_interval_segments(&inputs, &args, table, stat_span)?
            }
            StatKind::IntervalRects => {
                self.analyze_interval_rects(&inputs, &args, table, stat_span)?
            }
            StatKind::IntervalMiddles => {
                self.analyze_interval_middles(&inputs, &args, table, stat_span)?
            }
            StatKind::Bin2D | StatKind::HexBin => {
                self.analyze_bin2d(kind, &inputs, &args, table, stat_span)?
            }
            StatKind::Summary2D | StatKind::SummaryHex => {
                self.analyze_summary2d(kind, &inputs, &args, table, stat_span)?
            }
            StatKind::ContourLines | StatKind::ContourBands => {
                self.analyze_contours(kind, &inputs, &args, table, stat_span)?
            }
            StatKind::Density2D | StatKind::Density2DContours | StatKind::Density2DBands => {
                self.analyze_density2d(kind, &inputs, &args, table, stat_span)?
            }
            StatKind::Partition => self.analyze_partition(&inputs, &args, table, stat_span)?,
            StatKind::Distinct => {
                let input_frame =
                    self.at_least_one_stat_input(&inputs, table, stat_span, "Distinct")?;
                self.reject_stat_args(&args, "Distinct");
                let output_schema = pass_through_output_schema(table);
                (input_frame, StatOptionsIr::Distinct, output_schema)
            }
            StatKind::Ecdf => {
                let input_frame = self.single_stat_input(&inputs, table, stat_span, "Ecdf")?;
                self.require_single_numeric_stat_input(&input_frame, "Ecdf");
                self.reject_stat_args(&args, "Ecdf");
                let output_schema = crate::planning::ecdf_output_schema();
                (input_frame, StatOptionsIr::Ecdf, output_schema)
            }
            StatKind::Qq => {
                let input_frame = self.single_stat_input(&inputs, table, stat_span, "Qq")?;
                self.require_single_numeric_stat_input(&input_frame, "Qq");
                let options = self.collect_qq_options(&args);
                let output_schema = crate::planning::qq_output_schema();
                (input_frame, options, output_schema)
            }
            StatKind::Summary => self.analyze_summary(&inputs, &args, table, stat_span)?,
            StatKind::SummaryBin => self.analyze_summary_bin(&inputs, &args, table, stat_span)?,
            StatKind::Cut => self.analyze_cut(&inputs, &args, table, stat_span)?,
            StatKind::Centroid => {
                let input_frame =
                    self.single_geometry_input(&inputs, table, stat_span, "Centroid")?;
                self.reject_stat_args(&args, "Centroid");
                let output_schema = geometry_stat_output_schema(table);
                (input_frame, StatOptionsIr::Centroid, output_schema)
            }
            StatKind::Simplify => {
                let input_frame =
                    self.single_geometry_input(&inputs, table, stat_span, "Simplify")?;
                let options = self.collect_simplify_options(&args);
                let output_schema = geometry_stat_output_schema(table);
                (input_frame, options, output_schema)
            }
            StatKind::SpatialJoin => {
                let input_frame =
                    self.single_geometry_input(&inputs, table, stat_span, "SpatialJoin")?;
                let (options, output_schema) =
                    self.spatial_join_options(&args, table, stat_span)?;
                (input_frame, options, output_schema)
            }
            _ => {
                self.diag(Diagnostic::error(
                    codes::E1403,
                    format!("unsupported stat `{stat_name}`"),
                    stat_span,
                ));
                return None;
            }
        };

        debug_assert_eq!(kind, options.kind());
        Some(DeriveIr {
            groups: Vec::new(),
            panel: None,
            scope: StatScopeIr::Chart,
            name,
            data,
            stat: StatCallIr::new(input_frame, options, stat_span),
            output_schema,
            span,
        })
    }

    /// Parse `Simplify(geom, tolerance: n)` settings. `tolerance` must be a
    /// non-negative finite number.
    fn collect_simplify_options(&mut self, args: &[Arg]) -> StatOptionsIr {
        let mut tolerance = None;
        let mut dup = DupGuard::new(codes::E1404, "Simplify setting");
        for arg in args {
            let Some(name) = arg.key() else { continue };
            let key_span = node_span(arg.syntax());
            if dup.is_duplicate(&mut self.diagnostics, &name, key_span) {
                continue;
            }
            match name.as_str() {
                "tolerance" => {
                    let Some(value) = arg.value() else { continue };
                    match ValueForm::of(&value) {
                        ValueForm::Number(n) if n.is_finite() && n >= 0.0 => tolerance = Some(n),
                        _ => self.diag(Diagnostic::error(
                            codes::E1404,
                            "`tolerance` expects a non-negative number",
                            node_span(value.syntax()),
                        )),
                    }
                }
                _ => self.diag(Diagnostic::error(
                    codes::E1404,
                    format!("unknown Simplify setting `{name}`"),
                    key_span,
                )),
            }
        }
        StatOptionsIr::Simplify { tolerance }
    }

    /// Parse and validate `SpatialJoin(geom, table: "name", predicate: "within")`
    /// (spec §15.14), returning its options and the joined output schema. The
    /// `table:` argument MUST name a chart-scoped `Table` with a geometry column.
    fn spatial_join_options(
        &mut self,
        args: &[Arg],
        point_table: &ActiveTable,
        stat_span: Span,
    ) -> Option<(StatOptionsIr, Vec<ColumnDefIr>)> {
        let mut table_name = None;
        let mut predicate = SpatialPredicateIr::Within;
        let mut dup = DupGuard::new(codes::E1404, "SpatialJoin setting");
        for arg in args {
            let Some(name) = arg.key() else { continue };
            let key_span = node_span(arg.syntax());
            if dup.is_duplicate(&mut self.diagnostics, &name, key_span) {
                continue;
            }
            match name.as_str() {
                "table" => {
                    let Some(value) = arg.value() else { continue };
                    match ValueForm::of(&value) {
                        // The polygon table is named by a bare identifier, like a
                        // `Space(data: name)` reference.
                        ValueForm::Column(column) => table_name = column.name(),
                        ValueForm::Str(s) => table_name = Some(s),
                        _ => self.diag(Diagnostic::error(
                            codes::E1404,
                            "`table` expects a chart-scoped table name",
                            node_span(value.syntax()),
                        )),
                    }
                }
                "predicate" => {
                    let Some(value) = arg.value() else { continue };
                    match ValueForm::of(&value) {
                        ValueForm::Str(s) if s == "within" => {
                            predicate = SpatialPredicateIr::Within
                        }
                        _ => self.diag(Diagnostic::error(
                            codes::E1404,
                            "`predicate` expects \"within\" (the only supported predicate)",
                            node_span(value.syntax()),
                        )),
                    }
                }
                _ => self.diag(Diagnostic::error(
                    codes::E1404,
                    format!("unknown SpatialJoin setting `{name}`"),
                    key_span,
                )),
            }
        }

        let Some(table_name) = table_name else {
            self.diag(Diagnostic::error(
                codes::E1404,
                "SpatialJoin requires a `table:` naming the polygon table to join against",
                stat_span,
            ));
            return None;
        };
        if !self.table_names.contains(&table_name) {
            self.diag(Diagnostic::error(
                codes::E1404,
                format!("SpatialJoin `table` `{table_name}` is not a chart-scoped `Table`"),
                stat_span,
            ));
            return None;
        }
        let polygon = self.table_active(&table_name);
        let polygon_pairs: Vec<(String, DataType)> = polygon.columns.clone();
        if !polygon_pairs.iter().any(|(_, d)| *d == DataType::Geometry) {
            self.diag(Diagnostic::error(
                codes::E1404,
                format!("SpatialJoin target table `{table_name}` has no geometry column"),
                stat_span,
            ));
            return None;
        }

        // Output = point-side columns, then appended polygon scalar columns.
        let mut output = geometry_stat_output_schema(point_table);
        let point_names: Vec<&str> = point_table.names().collect();
        let appended = crate::planning::spatial_join_appended_columns(
            point_names,
            polygon_pairs.iter().map(|(n, d)| (n.as_str(), *d)),
        );
        output.extend(appended);

        Some((
            StatOptionsIr::SpatialJoin {
                table: table_name,
                predicate,
            },
            output,
        ))
    }

    fn non_negative_number_option(&mut self, arg: &Arg, name: &str) -> Option<f64> {
        let value = arg.value()?;
        match ValueForm::of(&value) {
            ValueForm::Number(n) if n.is_finite() && n >= 0.0 => Some(n),
            _ => {
                self.diag(Diagnostic::error(
                    codes::E1404,
                    format!("`{name}` expects a non-negative finite number"),
                    node_span(value.syntax()),
                ));
                None
            }
        }
    }

    fn collect_smooth_options(&mut self, args: &[Arg], stat_span: Span) -> StatOptionsIr {
        let mut method = SmoothMethodIr::Lm;
        let mut span = None;
        let mut span_span = None;
        let mut se = false;
        let mut dup = DupGuard::new(codes::E1404, "Smooth setting");
        for arg in args {
            let Some(name) = arg.key() else { continue };
            let key_span = node_span(arg.syntax());
            if dup.is_duplicate(&mut self.diagnostics, &name, key_span) {
                continue;
            }
            match name.as_str() {
                "method" => {
                    let Some(value) = arg.value() else { continue };
                    match ValueForm::of(&value) {
                        ValueForm::Str(s) if s == "lm" => method = SmoothMethodIr::Lm,
                        ValueForm::Str(s) if s == "loess" => method = SmoothMethodIr::Loess,
                        _ => self.diag(Diagnostic::error(
                            codes::E1404,
                            "`method` expects \"lm\" or \"loess\"",
                            node_span(value.syntax()),
                        )),
                    }
                }
                "span" => {
                    let Some(value) = arg.value() else { continue };
                    span_span = Some(node_span(value.syntax()));
                    match ValueForm::of(&value) {
                        ValueForm::Number(n) if n.is_finite() && n > 0.0 && n <= 1.0 => {
                            span = Some(n)
                        }
                        _ => self.diag(Diagnostic::error(
                            codes::E1404,
                            "`span` expects a number in (0, 1]",
                            node_span(value.syntax()),
                        )),
                    }
                }
                "se" => {
                    let Some(value) = arg.value() else { continue };
                    match ValueForm::of(&value) {
                        ValueForm::Bool(b) => se = b,
                        _ => self.diag(Diagnostic::error(
                            codes::E1404,
                            "`se` expects a boolean",
                            node_span(value.syntax()),
                        )),
                    }
                }
                _ => self.diag(Diagnostic::error(
                    codes::E1404,
                    format!("unknown Smooth setting `{name}`"),
                    key_span,
                )),
            }
        }
        // `span` only governs the loess neighborhood; reject it for `lm`.
        if span.is_some() && method != SmoothMethodIr::Loess {
            self.diag(Diagnostic::error(
                codes::E1404,
                "`span` applies only to `method: \"loess\"`",
                span_span.unwrap_or(stat_span),
            ));
        }
        StatOptionsIr::Smooth { method, span, se }
    }

    fn collect_qq_options(&mut self, args: &[Arg]) -> StatOptionsIr {
        let mut distribution = QqDistributionIr::Normal;
        let mut reference = true;
        let mut dup = DupGuard::new(codes::E1404, "Qq setting");
        for arg in args {
            let Some(name) = arg.key() else { continue };
            let key_span = node_span(arg.syntax());
            if dup.is_duplicate(&mut self.diagnostics, &name, key_span) {
                continue;
            }
            match name.as_str() {
                "distribution" => {
                    let Some(value) = arg.value() else { continue };
                    match ValueForm::of(&value) {
                        ValueForm::Str(s) if s == "normal" => {
                            distribution = QqDistributionIr::Normal
                        }
                        _ => self.diag(Diagnostic::error(
                            codes::E1404,
                            "`distribution` expects \"normal\"",
                            node_span(value.syntax()),
                        )),
                    }
                }
                "reference" => {
                    if let Some(value) = arg.value() {
                        match ValueForm::of(&value) {
                            ValueForm::Bool(b) => reference = b,
                            _ => self.diag(Diagnostic::error(
                                codes::E1404,
                                "`reference` expects a boolean",
                                node_span(value.syntax()),
                            )),
                        }
                    }
                }
                _ => self.diag(Diagnostic::error(
                    codes::E1404,
                    format!("unknown Qq setting `{name}`"),
                    key_span,
                )),
            }
        }
        StatOptionsIr::Qq {
            distribution,
            reference,
        }
    }
}

/// Output schema for a geometry-producing stat (`Centroid`/`Simplify`): every
/// upstream column passes through (the geometry column carries the computed
/// geometry, scalar columns are unchanged) (spec §15.13).
fn geometry_stat_output_schema(table: &ActiveTable) -> Vec<ColumnDefIr> {
    table
        .names()
        .map(|name| ColumnDefIr {
            name: name.to_string(),
            dtype: table.get(name).unwrap_or(DataType::Unknown),
        })
        .collect()
}

fn pass_through_output_schema(table: &ActiveTable) -> Vec<ColumnDefIr> {
    table
        .names()
        .map(|name| ColumnDefIr {
            name: name.to_string(),
            dtype: table.get(name).unwrap_or(DataType::Unknown),
        })
        .collect()
}

/// Output schema for primitive-construction stats: fixed primitive columns
/// first, followed by non-conflicting source columns so aesthetics such as
/// `stroke: cohort` remain available in the derived table (spec §15.15).
fn primitive_output_schema(
    mut fixed: Vec<ColumnDefIr>,
    table: &ActiveTable,
    reserved: &[&str],
) -> Vec<ColumnDefIr> {
    for name in table.names() {
        if reserved.contains(&name) || fixed.iter().any(|column| column.name == name) {
            continue;
        }
        fixed.push(ColumnDefIr {
            name: name.to_string(),
            dtype: table.get(name).unwrap_or(DataType::Unknown),
        });
    }
    fixed
}
