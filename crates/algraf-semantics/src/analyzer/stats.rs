//! Explicit `Derive` stat analysis (spec §13.4): dependency ordering, stat
//! input arity, setting validation, and derived output schemas.

use std::collections::{HashMap, HashSet};

use algraf_core::{codes, Diagnostic, Span};
use algraf_data::DataType;
use algraf_syntax::ast::{AlgebraExpr, Arg, ChartBlock, ChartItem, DeriveDecl, ValueExpr};
use algraf_syntax::node_span;

use super::args::DupGuard;
use super::context::{ActiveTable, Analyzer, ValueForm};
use crate::ir::*;
use crate::planning::stat_output_schema;

const Z_FIELD_REDUCERS: &[SummaryReducerIr] = &[
    SummaryReducerIr::Count,
    SummaryReducerIr::Mean,
    SummaryReducerIr::Min,
    SummaryReducerIr::Max,
    SummaryReducerIr::Sum,
    SummaryReducerIr::Median,
];
const SUMMARY_REDUCERS: &[SummaryReducerIr] = &[
    SummaryReducerIr::Count,
    SummaryReducerIr::Mean,
    SummaryReducerIr::Min,
    SummaryReducerIr::Max,
    SummaryReducerIr::Sum,
    SummaryReducerIr::Median,
    SummaryReducerIr::MeanSe,
];
const Z_FIELD_REDUCER_HELP: &str =
    "`reducer` expects \"count\", \"mean\", \"min\", \"max\", \"sum\", or \"median\"";
const SUMMARY_REDUCER_HELP: &str =
    "`reducer` expects \"count\", \"mean\", \"min\", \"max\", \"sum\", \"median\", or \"mean_se\"";
const Z_FIELD_REDUCER_CONTEXT: &str = "z-field summary stats";
const SUMMARY_REDUCER_CONTEXT: &str = "summary stats";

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
        let (input_frame, options, output_schema) = match kind {
            StatKind::Bin => {
                let input_frame = self.single_stat_input(&inputs, table, stat_span, "Bin")?;
                if let FrameIr::Vector(col) = &input_frame {
                    match col.dtype {
                        DataType::Temporal
                        | DataType::Integer
                        | DataType::Float
                        | DataType::Unknown => {}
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
                let options = self.collect_bin_options(&stat.args(), stat_span, input_dtype);
                let output_schema = stat_output_schema(kind, &input_frame);
                (input_frame, options, output_schema)
            }
            StatKind::Smooth => {
                let input_frame = self.two_stat_inputs(&inputs, table, stat_span, "Smooth")?;
                if let FrameIr::Cartesian(columns) = &input_frame {
                    for frame in columns {
                        if let FrameIr::Vector(col) = frame {
                            if !matches!(
                                col.dtype,
                                DataType::Integer | DataType::Float | DataType::Unknown
                            ) {
                                self.diag(Diagnostic::error(
                                    codes::E1404,
                                    format!("Smooth input column `{}` is not numeric", col.name),
                                    col.span,
                                ));
                            }
                        }
                    }
                }
                let options = self.collect_smooth_options(&stat.args(), stat_span);
                let se = matches!(&options, StatOptionsIr::Smooth { se: true, .. });
                let output_schema = crate::planning::smooth_output_schema(se);
                (input_frame, options, output_schema)
            }
            StatKind::StepVertices => {
                let input_frame =
                    self.n_stat_inputs(&inputs, table, stat_span, "StepVertices", 2)?;
                if let FrameIr::Cartesian(columns) = &input_frame {
                    for frame in columns {
                        if let FrameIr::Vector(col) = frame {
                            if matches!(col.dtype, DataType::Geometry) {
                                self.diag(Diagnostic::error(
                                    codes::E1404,
                                    format!(
                                        "StepVertices input column `{}` is a geometry column",
                                        col.name
                                    ),
                                    col.span,
                                ));
                            }
                        }
                    }
                }
                let options = self.collect_step_vertices_options(&stat.args());
                let output_schema = stat_output_schema(kind, &input_frame);
                (input_frame, options, output_schema)
            }
            StatKind::JitterPoints => {
                let input_frame =
                    self.n_stat_inputs(&inputs, table, stat_span, "JitterPoints", 2)?;
                self.require_numeric_or_temporal_stat_inputs(&input_frame, "JitterPoints");
                let options = self.collect_jitter_points_options(&stat.args());
                let output_schema = primitive_output_schema(
                    crate::planning::jitter_points_output_schema(),
                    table,
                    &["x", "y"],
                );
                (input_frame, options, output_schema)
            }
            StatKind::VectorEndpoints => {
                let input_frame =
                    self.n_stat_inputs(&inputs, table, stat_span, "VectorEndpoints", 4)?;
                self.require_numeric_stat_inputs(&input_frame, "VectorEndpoints");
                let options = self.collect_vector_endpoints_options(&stat.args());
                let output_schema = primitive_output_schema(
                    crate::planning::vector_endpoints_output_schema(),
                    table,
                    &["x", "y", "xend", "yend"],
                );
                (input_frame, options, output_schema)
            }
            StatKind::CurveSample => {
                let input_frame =
                    self.n_stat_inputs(&inputs, table, stat_span, "CurveSample", 4)?;
                self.require_numeric_stat_inputs(&input_frame, "CurveSample");
                let options = self.collect_curve_sample_options(&stat.args());
                let output_schema = primitive_output_schema(
                    crate::planning::curve_sample_output_schema(),
                    table,
                    &["x", "y", "link_id"],
                );
                (input_frame, options, output_schema)
            }
            StatKind::IntervalSegments => {
                let input_frame =
                    self.n_stat_inputs(&inputs, table, stat_span, "IntervalSegments", 3)?;
                self.reject_geometry_stat_inputs(&input_frame, "IntervalSegments");
                let (orientation, cap_width) =
                    self.collect_interval_segment_options(&stat.args(), stat_span);
                let output_schema = primitive_output_schema(
                    crate::planning::interval_segments_output_schema(&input_frame, orientation),
                    table,
                    &["x", "y", "xend", "yend", "interval_role", "interval_id"],
                );
                (
                    input_frame,
                    StatOptionsIr::IntervalSegments {
                        orientation,
                        cap_width,
                    },
                    output_schema,
                )
            }
            StatKind::IntervalRects => {
                let input_frame =
                    self.n_stat_inputs(&inputs, table, stat_span, "IntervalRects", 3)?;
                self.reject_geometry_stat_inputs(&input_frame, "IntervalRects");
                let (orientation, width) =
                    self.collect_interval_width_options(&stat.args(), stat_span, "IntervalRects");
                let output_schema = primitive_output_schema(
                    crate::planning::interval_rects_output_schema(&input_frame, orientation),
                    table,
                    &[
                        "xmin",
                        "xmax",
                        "ymin",
                        "ymax",
                        "interval_role",
                        "interval_id",
                    ],
                );
                (
                    input_frame,
                    StatOptionsIr::IntervalRects { orientation, width },
                    output_schema,
                )
            }
            StatKind::IntervalMiddles => {
                let input_frame =
                    self.n_stat_inputs(&inputs, table, stat_span, "IntervalMiddles", 2)?;
                self.reject_geometry_stat_inputs(&input_frame, "IntervalMiddles");
                let (orientation, width) =
                    self.collect_interval_width_options(&stat.args(), stat_span, "IntervalMiddles");
                let output_schema = primitive_output_schema(
                    crate::planning::interval_middles_output_schema(&input_frame, orientation),
                    table,
                    &["x", "y", "xend", "yend", "interval_role", "interval_id"],
                );
                (
                    input_frame,
                    StatOptionsIr::IntervalMiddles { orientation, width },
                    output_schema,
                )
            }
            StatKind::Bin2D | StatKind::HexBin => {
                let label = if kind == StatKind::Bin2D {
                    "Bin2D"
                } else {
                    "HexBin"
                };
                let input_frame = self.two_stat_inputs(&inputs, table, stat_span, label)?;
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
                let options = self.collect_bin2d_options(&stat.args(), stat_span, kind);
                let output_schema = stat_output_schema(kind, &input_frame);
                (input_frame, options, output_schema)
            }
            StatKind::Summary2D | StatKind::SummaryHex => {
                let label = kind.display_name();
                let input_frame =
                    self.xyz_stat_inputs(&inputs, &stat.args(), table, stat_span, label)?;
                let options = self.collect_summary2d_options(&stat.args(), stat_span, kind);
                let output_schema = stat_output_schema(kind, &input_frame);
                (input_frame, options, output_schema)
            }
            StatKind::ContourLines | StatKind::ContourBands => {
                let label = kind.display_name();
                let input_frame =
                    self.xyz_stat_inputs(&inputs, &stat.args(), table, stat_span, label)?;
                let bands = kind == StatKind::ContourBands;
                let options = match kind {
                    StatKind::ContourLines => StatOptionsIr::ContourLines {
                        levels: self.collect_level_options(&stat.args(), label, bands),
                    },
                    StatKind::ContourBands => StatOptionsIr::ContourBands {
                        levels: self.collect_level_options(&stat.args(), label, bands),
                    },
                    _ => unreachable!(),
                };
                let output_schema = stat_output_schema(kind, &input_frame);
                (input_frame, options, output_schema)
            }
            StatKind::Density2D | StatKind::Density2DContours | StatKind::Density2DBands => {
                let label = kind.display_name();
                let input_frame = self.two_stat_inputs(&inputs, table, stat_span, label)?;
                self.require_xy_numeric_stat_inputs(&input_frame, label);
                let (bandwidth, grid, levels) =
                    self.collect_density2d_options(&stat.args(), stat_span, kind);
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
                (input_frame, options, output_schema)
            }
            StatKind::Partition => {
                let args = stat.args();
                if !inputs.is_empty()
                    || args.len() != 1
                    || args[0].key().as_deref() != Some("steps")
                {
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
                (
                    FrameIr::Cartesian(inputs),
                    StatOptionsIr::Partition { steps },
                    schema,
                )
            }
            StatKind::Distinct => {
                let input_frame =
                    self.at_least_one_stat_input(&inputs, table, stat_span, "Distinct")?;
                self.reject_stat_args(&stat.args(), "Distinct");
                let output_schema = pass_through_output_schema(table);
                (input_frame, StatOptionsIr::Distinct, output_schema)
            }
            StatKind::Ecdf => {
                let input_frame = self.single_stat_input(&inputs, table, stat_span, "Ecdf")?;
                self.require_single_numeric_stat_input(&input_frame, "Ecdf");
                self.reject_stat_args(&stat.args(), "Ecdf");
                let output_schema = crate::planning::ecdf_output_schema();
                (input_frame, StatOptionsIr::Ecdf, output_schema)
            }
            StatKind::Qq => {
                let input_frame = self.single_stat_input(&inputs, table, stat_span, "Qq")?;
                self.require_single_numeric_stat_input(&input_frame, "Qq");
                let options = self.collect_qq_options(&stat.args());
                let output_schema = crate::planning::qq_output_schema();
                (input_frame, options, output_schema)
            }
            StatKind::Summary => {
                let input_frame = self.single_stat_input(&inputs, table, stat_span, "Summary")?;
                let (by, reducer) = self.collect_summary_options(&stat.args(), table, "Summary");
                if reducer != SummaryReducerIr::Count {
                    self.require_single_numeric_stat_input(&input_frame, "Summary");
                }
                let group_schema = column_defs_from_refs(&by);
                let output_schema = crate::planning::summary_output_schema(
                    &group_schema,
                    reducer == SummaryReducerIr::MeanSe,
                );
                (
                    input_frame,
                    StatOptionsIr::Summary { by, reducer },
                    output_schema,
                )
            }
            StatKind::SummaryBin => {
                let input_frame = self.two_stat_inputs(&inputs, table, stat_span, "SummaryBin")?;
                self.require_xy_numeric_stat_inputs(&input_frame, "SummaryBin");
                let (by, reducer, bins, bin_width, boundary, closed) =
                    self.collect_summarybin_options(&stat.args(), table, stat_span);
                let group_schema = column_defs_from_refs(&by);
                let output_schema = crate::planning::summarybin_output_schema(
                    &group_schema,
                    reducer == SummaryReducerIr::MeanSe,
                );
                (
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
                )
            }
            StatKind::Cut => {
                let input_frame = self.single_stat_input(&inputs, table, stat_span, "Cut")?;
                self.require_single_numeric_stat_input(&input_frame, "Cut");
                let (breaks, labels, output) =
                    self.collect_cut_options(&stat.args(), &input_frame, table, stat_span);
                let output_schema = cut_output_schema(table, &output);
                (
                    input_frame,
                    StatOptionsIr::Cut {
                        breaks,
                        labels,
                        output,
                    },
                    output_schema,
                )
            }
            StatKind::Centroid => {
                let input_frame =
                    self.single_geometry_input(&inputs, table, stat_span, "Centroid")?;
                self.reject_stat_args(&stat.args(), "Centroid");
                let output_schema = geometry_stat_output_schema(table);
                (input_frame, StatOptionsIr::Centroid, output_schema)
            }
            StatKind::Simplify => {
                let input_frame =
                    self.single_geometry_input(&inputs, table, stat_span, "Simplify")?;
                let options = self.collect_simplify_options(&stat.args());
                let output_schema = geometry_stat_output_schema(table);
                (input_frame, options, output_schema)
            }
            StatKind::SpatialJoin => {
                let input_frame =
                    self.single_geometry_input(&inputs, table, stat_span, "SpatialJoin")?;
                let (options, output_schema) =
                    self.spatial_join_options(&stat.args(), table, stat_span)?;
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

        Some(DeriveIr {
            groups: Vec::new(),
            panel: None,
            scope: StatScopeIr::Chart,
            name,
            data,
            stat: StatCallIr {
                kind,
                input: input_frame,
                options,
                span: stat_span,
            },
            output_schema,
            span,
        })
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

    fn single_stat_input(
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
    fn single_geometry_input(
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
    fn reject_stat_args(&mut self, args: &[Arg], stat_name: &str) {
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

    fn two_stat_inputs(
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

    fn at_least_one_stat_input(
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
    fn xyz_stat_inputs(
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

    fn n_stat_inputs(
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

    fn require_numeric_stat_inputs(&mut self, frame: &FrameIr, stat_name: &str) {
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

    fn require_numeric_or_temporal_stat_inputs(&mut self, frame: &FrameIr, stat_name: &str) {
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

    fn require_single_numeric_stat_input(&mut self, frame: &FrameIr, stat_name: &str) {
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

    fn require_xy_numeric_stat_inputs(&mut self, frame: &FrameIr, stat_name: &str) {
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

    fn reject_geometry_stat_inputs(&mut self, frame: &FrameIr, stat_name: &str) {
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

    fn collect_interval_segment_options(
        &mut self,
        args: &[Arg],
        stat_span: Span,
    ) -> (IntervalOrientationIr, Option<f64>) {
        let mut orientation = IntervalOrientationIr::Vertical;
        let mut cap_width = None;
        let mut dup = DupGuard::new(codes::E1404, "IntervalSegments setting");
        for arg in args {
            let Some(name) = arg.key() else { continue };
            let key_span = node_span(arg.syntax());
            if dup.is_duplicate(&mut self.diagnostics, &name, key_span) {
                continue;
            }
            match name.as_str() {
                "orientation" => {
                    orientation = self.interval_orientation(arg, "IntervalSegments");
                }
                "capWidth" => {
                    cap_width = self.non_negative_number_option(arg, "capWidth");
                }
                _ => self.diag(Diagnostic::error(
                    codes::E1404,
                    format!("unknown IntervalSegments setting `{name}`"),
                    key_span,
                )),
            }
        }
        let _ = stat_span;
        (orientation, cap_width)
    }

    fn collect_interval_width_options(
        &mut self,
        args: &[Arg],
        stat_span: Span,
        stat_name: &str,
    ) -> (IntervalOrientationIr, Option<f64>) {
        let mut orientation = IntervalOrientationIr::Vertical;
        let mut width = None;
        let mut dup = DupGuard::new(codes::E1404, "interval setting");
        for arg in args {
            let Some(name) = arg.key() else { continue };
            let key_span = node_span(arg.syntax());
            if dup.is_duplicate(&mut self.diagnostics, &name, key_span) {
                continue;
            }
            match name.as_str() {
                "orientation" => {
                    orientation = self.interval_orientation(arg, stat_name);
                }
                "width" => {
                    width = self.non_negative_number_option(arg, "width");
                }
                _ => self.diag(Diagnostic::error(
                    codes::E1404,
                    format!("unknown {stat_name} setting `{name}`"),
                    key_span,
                )),
            }
        }
        let _ = stat_span;
        (orientation, width)
    }

    fn interval_orientation(&mut self, arg: &Arg, stat_name: &str) -> IntervalOrientationIr {
        let Some(value) = arg.value() else {
            return IntervalOrientationIr::Vertical;
        };
        match ValueForm::of(&value) {
            ValueForm::Str(s) if s == "vertical" => IntervalOrientationIr::Vertical,
            ValueForm::Str(s) if s == "horizontal" => IntervalOrientationIr::Horizontal,
            _ => {
                self.diag(Diagnostic::error(
                    codes::E1404,
                    format!("{stat_name} `orientation` expects \"vertical\" or \"horizontal\""),
                    node_span(value.syntax()),
                ));
                IntervalOrientationIr::Vertical
            }
        }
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

    fn summary_reducer_arg(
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
    pub(super) fn check_bin_conflict(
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

fn column_defs_from_refs(columns: &[ColumnRef]) -> Vec<ColumnDefIr> {
    columns
        .iter()
        .map(|column| ColumnDefIr {
            name: column.name.clone(),
            dtype: column.dtype,
        })
        .collect()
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

pub(super) fn parse_bin_interval(value: &str) -> Option<BinIntervalIr> {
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
