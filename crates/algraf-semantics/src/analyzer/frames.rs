//! Space and algebraic-frame analysis (spec §8, §13.3, §13.5, §13.17 phases
//! 8–12): space data binding, projection, frame construction, column
//! resolution, and structural frame checks.

mod coordinates;
mod glyph;

use algraf_core::{codes, Diagnostic, Span};
use algraf_data::{parse_temporal_literal, DataType};
use algraf_syntax::ast::{
    AlgebraCall, AlgebraExpr, AlgebraName, AlgebraOp, Arg, GeometryCall, GlyphItem, LetDecl,
    LiteralKind, SpaceBlock, SpaceItem, ValueExpr,
};
use algraf_syntax::{node_span, unescape_string_literal as string_value};

use super::context::{ActiveTable, Analyzer};
use crate::ir::*;
use algraf_core::closest;

#[derive(Default)]
pub(super) struct SpaceAnalysis {
    pub(super) derived: Vec<DeriveIr>,
    pub(super) spaces: Vec<SpaceIr>,
}

impl Analyzer<'_> {
    // --- Space (spec §13.3, §13.17 phases 8–12) ---

    pub(super) fn space_with_chart_scales(
        &mut self,
        space: &SpaceBlock,
        chart_scales: &[ScaleIr],
    ) -> SpaceAnalysis {
        self.space_with_default(space, None, chart_scales)
    }

    fn space_with_default(
        &mut self,
        space: &SpaceBlock,
        default_data: Option<(SpaceDataRef, ActiveTable)>,
        inherited_scales: &[ScaleIr],
    ) -> SpaceAnalysis {
        let span = node_span(space.syntax());
        let (mut data_ref, mut table) = self.space_data(space, default_data);

        let previous_row_context = self.row_context_tables.clone();
        let previous_space_vars = self.space_vars.clone();
        let mut row_context = Vec::with_capacity(previous_row_context.len() + 1);
        row_context.push(table.clone());
        row_context.extend(previous_row_context.iter().cloned());
        self.row_context_tables = row_context;

        // Collect space-scope `let` bindings; these shadow chart-scope bindings
        // of the same name for the duration of this space (spec §9.6).
        let space_lets: Vec<LetDecl> = space
            .items()
            .into_iter()
            .filter_map(|item| match item {
                SpaceItem::Let(decl) => Some(decl),
                _ => None,
            })
            .collect();
        let mut scope_vars = previous_space_vars.clone();
        scope_vars.extend(self.collect_let_decls(&space_lets));
        self.space_vars = scope_vars;

        let super::structural::Structural {
            roles,
            traversal,
            family,
            frame,
        } = self.structural_frame(space, &mut table, &mut data_ref);
        self.row_context_tables[0] = table.clone();
        let projection = self.space_projection(space);
        let coords = self.space_coords(space, &frame, projection.is_some());
        let view = self.space_view(space, &coords, projection.is_some());

        let mut source_layers = Vec::new();
        let mut glyph_derived = Vec::new();
        let mut theme: Option<ThemeIr> = None;
        let mut guides = GuideOverridesIr::default();
        let mut scales = Vec::new();
        let mut saw_layer = false;
        let mut last_geometry: Option<usize> = None;
        for item in space.items() {
            match item {
                SpaceItem::Geometry(call) => {
                    if call.name().as_deref() == Some("On") {
                        match last_geometry.and_then(|idx|source_layers.get_mut(idx)) {
                            Some(SpaceLayerIr::Geometry(mark))=>self.lower_event_emitter(&call,mark,&table),
                            _ => self.diag(Diagnostic::error(
                                codes::E1913,
                                "`On(...)` must directly follow a geometry mark in the same `Space`",
                                node_span(call.syntax()),
                            )),
                        }
                        continue;
                    }
                    saw_layer = true;
                    // A call head that is not a built-in geometry but matches a
                    // chart-scoped glyph declaration renders as a glyph mark
                    // (spec §13.8 precedence, §14.27).
                    let name = call.name().unwrap_or_default();
                    if !self.builtin_geometry(&name) && self.glyphs.contains_key(&name) {
                        last_geometry = None;
                        if let Some(glyph) = self.glyph_call(&call, &table, &mut glyph_derived) {
                            source_layers.push(SpaceLayerIr::Glyph(glyph));
                        }
                        continue;
                    }
                    if let Some(mut geo) =
                        self.geometry(&call, &frame, &coords, &table, roles.as_ref())
                    {
                        geo.traversal = traversal.clone();
                        // The choice key already exists in the projected table,
                        // including when an authored column owns the name "series".
                        let role = match geo.kind {
                            GeometryKind::Histogram => Some(PropertyKey::Group),
                            GeometryKind::Density => Some(PropertyKey::Fill),
                            _ => None,
                        };
                        if let Some(aesthetic) = role.filter(|&k| {
                            !geo.mappings.iter().any(|m| m.aesthetic == k)
                                && !geo.settings.iter().any(|s| s.name == k)
                        }) {
                            if let Some(key) = self.observations.iter()
                                .find(|o| matches!(&data_ref, SpaceDataRef::Derived(n) if *n == o.name))
                                .and_then(|o| o.series.as_ref()) {
                                geo.mappings.push(AestheticMapping { aesthetic, column: key.clone(), span: key.span });
                            }
                        }
                        last_geometry = Some(source_layers.len());
                        source_layers.push(SpaceLayerIr::Geometry(geo));
                    } else {
                        last_geometry = None;
                    }
                }
                SpaceItem::Theme(decl) => {
                    last_geometry = None;
                    if let Some(t) = self.theme_decl(&decl) {
                        theme = Some(t);
                    }
                }
                SpaceItem::Scale(decl) => {
                    last_geometry = None;
                    if let Some(scale) = self.scale_decl(&decl, &table) {
                        scales.push(scale);
                    }
                }
                SpaceItem::Guide(decl) => {
                    last_geometry = None;
                    self.guide_decl(&decl, &mut guides);
                }
                SpaceItem::Let(_) => last_geometry = None,
                SpaceItem::Error(_) => last_geometry = None,
            }
        }
        if !saw_layer {
            self.diag(Diagnostic::warning(codes::W2001, "empty Space block", span));
        }

        let geometries = || source_layers.iter().filter_map(SpaceLayerIr::geometry);
        let primitives = || geometries().filter(|geo| !is_lowered_geometry(geo));
        let temporal_bucket_bar = primitives().any(|geo| geo.kind == GeometryKind::Bar)
            && inherited_scales.iter().chain(scales.iter()).any(|scale| {
                matches!(scale.target, ScaleTargetIr::Axis(_)) && scale.tick_interval.is_some()
            });
        self.check_temporal_nesting(&frame, temporal_bucket_bar);
        self.check_spatial_geometries(primitives(), &frame, projection.is_some());

        let histogram_count = geometries()
            .filter(|geo| geo.kind == GeometryKind::Histogram)
            .count();
        let histogram_annotation_mode = histogram_count == 1
            && geometries()
                .all(|geo| geo.kind == GeometryKind::Histogram || is_histogram_annotation(geo));
        let histogram_annotations = if histogram_annotation_mode {
            geometries()
                .filter(|geo| geo.kind != GeometryKind::Histogram)
                .cloned()
                .collect()
        } else {
            Vec::new()
        };

        let mut analysis = SpaceAnalysis::default();
        analysis.derived.extend(glyph_derived);

        let mut pending = Vec::new();
        for layer in source_layers {
            let SpaceLayerIr::Geometry(geo) = layer else {
                pending.push(layer);
                continue;
            };
            if histogram_annotation_mode && geo.kind != GeometryKind::Histogram {
                continue;
            }
            match geo.kind {
                GeometryKind::Histogram => {
                    push_pending_space(
                        &mut analysis,
                        &mut pending,
                        &data_ref,
                        &frame,
                        theme.clone(),
                        guides.clone(),
                        scales.clone(),
                        projection.clone(),
                        view,
                        span,
                    );
                    if let Some((derive, histogram_space)) = self.desugar_histogram(
                        &geo,
                        &frame,
                        theme.clone(),
                        guides.clone(),
                        scales.clone(),
                        histogram_annotations.clone(),
                    ) {
                        analysis.derived.push(DeriveIr {
                            data: data_ref.clone(),
                            ..derive
                        });
                        analysis.spaces.push(histogram_space);
                    }
                }
                GeometryKind::FreqPoly => {
                    push_pending_space(
                        &mut analysis,
                        &mut pending,
                        &data_ref,
                        &frame,
                        theme.clone(),
                        guides.clone(),
                        scales.clone(),
                        projection.clone(),
                        view,
                        span,
                    );
                    if let Some((derive, freq_space)) = self.desugar_freq_poly(
                        &geo,
                        &frame,
                        theme.clone(),
                        guides.clone(),
                        scales.clone(),
                    ) {
                        analysis.derived.push(DeriveIr {
                            data: data_ref.clone(),
                            ..derive
                        });
                        analysis.spaces.push(freq_space);
                    }
                }
                GeometryKind::Bin2D => {
                    push_pending_space(
                        &mut analysis,
                        &mut pending,
                        &data_ref,
                        &frame,
                        theme.clone(),
                        guides.clone(),
                        scales.clone(),
                        projection.clone(),
                        view,
                        span,
                    );
                    if let Some((derive, bin2d_space)) = self.desugar_bin2d(
                        &geo,
                        &frame,
                        theme.clone(),
                        guides.clone(),
                        scales.clone(),
                    ) {
                        analysis.derived.push(DeriveIr {
                            data: data_ref.clone(),
                            ..derive
                        });
                        analysis.spaces.push(bin2d_space);
                    }
                }
                GeometryKind::Density => {
                    push_pending_space(
                        &mut analysis,
                        &mut pending,
                        &data_ref,
                        &frame,
                        theme.clone(),
                        guides.clone(),
                        scales.clone(),
                        projection.clone(),
                        view,
                        span,
                    );
                    if let Some((derive, density_space)) = self.desugar_density(
                        &geo,
                        &frame,
                        theme.clone(),
                        guides.clone(),
                        scales.clone(),
                    ) {
                        analysis.derived.push(DeriveIr {
                            data: data_ref.clone(),
                            ..derive
                        });
                        analysis.spaces.push(density_space);
                    }
                }
                GeometryKind::Bar if has_count_stat(&geo) => {
                    push_pending_space(
                        &mut analysis,
                        &mut pending,
                        &data_ref,
                        &frame,
                        theme.clone(),
                        guides.clone(),
                        scales.clone(),
                        projection.clone(),
                        view,
                        span,
                    );
                    if let Some((derive, count_space)) = self.desugar_count_bar(
                        &geo,
                        &frame,
                        &data_ref,
                        theme.clone(),
                        guides.clone(),
                        scales.clone(),
                    ) {
                        analysis.derived.push(DeriveIr {
                            data: data_ref.clone(),
                            ..derive
                        });
                        analysis.spaces.push(count_space);
                    }
                }
                _ if is_interval_sugar(&geo) => {
                    push_pending_space(
                        &mut analysis,
                        &mut pending,
                        &data_ref,
                        &frame,
                        theme.clone(),
                        guides.clone(),
                        scales.clone(),
                        projection.clone(),
                        view,
                        span,
                    );
                    if let Some((derives, spaces)) = self.desugar_interval_sugar(
                        &geo,
                        &frame,
                        &data_ref,
                        theme.clone(),
                        guides.clone(),
                        scales.clone(),
                    ) {
                        analysis.derived.extend(derives);
                        analysis.spaces.extend(spaces);
                    }
                }
                _ => pending.push(SpaceLayerIr::Geometry(geo)),
            }
        }
        push_pending_space(
            &mut analysis,
            &mut pending,
            &data_ref,
            &frame,
            theme.clone(),
            guides.clone(),
            scales.clone(),
            projection.clone(),
            view,
            span,
        );
        if analysis.spaces.is_empty() {
            analysis.spaces.push(SpaceIr {
                data: data_ref,
                frame,
                layers: Vec::new(),
                geometries: Vec::new(),
                guides,
                scales,
                theme,
                projection: projection.clone(),
                coords,
                view,
                span,
            });
        }
        // Desugared spaces (histogram/freq-poly/bin2d/density/count-bar) inherit
        // the parent space's coordinate system, so a polar `Histogram` yields a
        // circular histogram (spec §16.16).
        for produced in &mut analysis.spaces {
            produced.projection.clone_from(&projection);
            if let SpaceDataRef::Derived(name) = &produced.data {
                if let Some(d) = analysis.derived.iter_mut().find(|d| d.name == *name) {
                    d.groups = traversal.groups.clone();
                    // Grouped bins already carry one stack key in their output.
                    if d.stat.kind() == StatKind::Bin {
                        if let FrameIr::Cartesian(fields) = &d.stat.input {
                            if let Some(FrameIr::Vector(stack)) = fields.get(1) {
                                d.groups.retain(|key| key.name != stack.name);
                            }
                        }
                    }
                    if !d.groups.is_empty() {
                        for mark in produced.geometries_mut() {
                            mark.traversal.groups.clone_from(&d.groups);
                            // Adjacent bins and density samples have their own x grid.
                            mark.traversal.missing = MissingIr::Omit;
                        }
                    }
                }
            }
            if let Some(key) = &family {
                if let SpaceDataRef::Derived(name) = &produced.data {
                    if let Some(d) = analysis.derived.iter_mut().find(|d| d.name == *name) {
                        d.panel = Some(key.clone());
                    }
                }
                produced.frame = FrameIr::Nested {
                    outer: Box::new(produced.frame.clone()),
                    inner: Box::new(FrameIr::Vector(key.clone())),
                };
            }
            produced.coords = coords;
            produced.view = view;
            produced.refresh_geometries();
        }
        // Space-scope bindings do not leak into sibling spaces (spec §9.6).
        self.space_vars = previous_space_vars;
        self.row_context_tables = previous_row_context;
        analysis
    }

    fn space_data(
        &mut self,
        space: &SpaceBlock,
        default_data: Option<(SpaceDataRef, ActiveTable)>,
    ) -> (SpaceDataRef, ActiveTable) {
        let data_arg = space
            .args()
            .into_iter()
            .find(|a| a.key().as_deref() == Some("data"));

        if let Some(arg) = data_arg {
            if let Some(ValueExpr::Algebra(AlgebraExpr::Name(name))) = arg.value() {
                let table_name = name.name().unwrap_or_default();
                if let Some(schema) = self.derived.get(&table_name) {
                    return (
                        SpaceDataRef::Derived(table_name),
                        ActiveTable::from_ir(schema),
                    );
                }
                if self.table_names.contains(&table_name) {
                    let table = self.table_active(&table_name);
                    return (SpaceDataRef::Table(table_name), table);
                }
                self.diag(Diagnostic::error(
                    codes::E1103,
                    format!("unknown table `{table_name}`"),
                    node_span(name.syntax()),
                ));
            } else if let Some(value) = arg.value() {
                self.diag(Diagnostic::error(
                    codes::E1103,
                    "space `data` must name a derived or declared table",
                    node_span(value.syntax()),
                ));
            }
        }

        default_data.unwrap_or_else(|| (SpaceDataRef::Primary, self.primary_table()))
    }

    // --- Algebra frame (spec §8, §13.5) ---

    pub(super) fn build_frame_call(&mut self, call: &AlgebraCall) -> FrameIr {
        let name = call.name().unwrap_or_default();
        let name_span = call.name_span().unwrap_or_else(|| node_span(call.syntax()));
        if name == "transpose" {
            let mut diagnostic = Diagnostic::error(
                codes::E1912,
                "`transpose(...)` was removed; write physical x/y frame order directly",
                name_span,
            );
            if let Some(replacement) = call.inner().and_then(|inner| transpose_replacement(&inner))
            {
                diagnostic = diagnostic.with_help(format!(
                    "frame order is physical; write `{replacement}` instead"
                ));
            }
            self.diag(diagnostic);
            return FrameIr::Invalid;
        }

        self.diag(Diagnostic::error(
            codes::E1912,
            format!("unsupported frame operator `{name}`"),
            name_span,
        ));
        FrameIr::Invalid
    }

    pub(super) fn resolve_column(&mut self, name: &AlgebraName, table: &ActiveTable) -> ColumnRef {
        let col_name = name.name().unwrap_or_default();
        let span = name
            .ident_span()
            .unwrap_or_else(|| node_span(name.syntax()));
        if let Some(qualifier) = name.qualifier() {
            self.diag(
                Diagnostic::error(
                    codes::E1101,
                    format!("qualified row reference `{qualifier}.{col_name}` is only valid in a glyph `key:`"),
                    node_span(name.syntax()),
                )
                .with_help("use `outer.column` only on the right side of a glyph key map entry"),
            );
            return ColumnRef {
                name: col_name,
                dtype: DataType::Unknown,
                span,
            };
        }
        match table.get(&col_name) {
            Some(dtype) => ColumnRef {
                name: col_name,
                dtype,
                span,
            },
            None => {
                if table.has_unknown_columns() {
                    return ColumnRef {
                        name: col_name,
                        dtype: DataType::Unknown,
                        span,
                    };
                }
                let mut diag =
                    Diagnostic::error(codes::E1101, format!("unknown column `{col_name}`"), span);
                if let Some(suggestion) = closest(&col_name, table.names()) {
                    diag = diag.with_help(format!("did you mean `{suggestion}`?"));
                }
                self.diag(diag);
                ColumnRef {
                    name: col_name,
                    dtype: DataType::Unknown,
                    span,
                }
            }
        }
    }

    fn check_temporal_nesting(&mut self, frame: &FrameIr, temporal_bucket_bar: bool) {
        match frame {
            FrameIr::Nested { outer, inner } => {
                if !temporal_bucket_bar
                    && (direct_temporal_vector(outer) || direct_temporal_vector(inner))
                {
                    self.diag(
                        Diagnostic::warning(
                            codes::W2008,
                            "high-cardinality temporal nesting may create excessive bands or panels",
                            temporal_nesting_span(outer)
                                .or_else(|| temporal_nesting_span(inner))
                                .unwrap_or(Span::new(0, 0)),
                        )
                        .with_help(
                            "precompute a coarser period column such as day, week, month, or year",
                        ),
                    );
                }
                self.check_temporal_nesting(outer, temporal_bucket_bar);
                self.check_temporal_nesting(inner, temporal_bucket_bar);
            }
            FrameIr::Cartesian(axes) | FrameIr::Union(axes) => {
                for axis in axes {
                    self.check_temporal_nesting(axis, temporal_bucket_bar);
                }
            }
            FrameIr::Vector(_) | FrameIr::Invalid => {}
        }
    }
}

fn transpose_replacement(expr: &AlgebraExpr) -> Option<String> {
    match expr {
        AlgebraExpr::Paren(paren) => {
            let inner = paren.inner()?;
            transpose_replacement(&inner)
        }
        AlgebraExpr::Binary(binary) if binary.op() == Some(AlgebraOp::Cross) => {
            let lhs = binary.lhs()?;
            let rhs = binary.rhs()?;
            Some(format!(
                "{} * {}",
                algebra_text_wrapped(&rhs),
                algebra_text_wrapped(&lhs)
            ))
        }
        AlgebraExpr::Binary(binary) if binary.op() == Some(AlgebraOp::Nest) => {
            let outer = binary.lhs()?;
            let inner = binary.rhs()?;
            let swapped = transpose_replacement(&outer)?;
            Some(format!("({swapped}) / {}", algebra_text_wrapped(&inner)))
        }
        _ => None,
    }
}

fn algebra_text_wrapped(expr: &AlgebraExpr) -> String {
    let text = expr.syntax().text().to_string().trim().to_string();
    match expr {
        AlgebraExpr::Binary(_) => format!("({text})"),
        _ => text,
    }
}

fn has_count_stat(geo: &GeometryIr) -> bool {
    geo.settings.iter().any(|setting| {
        setting.name == PropertyKey::Stat
            && matches!(&setting.value, SettingValue::String(v) if v == "count")
    })
}

fn is_histogram_annotation(geo: &GeometryIr) -> bool {
    matches!(
        geo.kind,
        GeometryKind::HLine | GeometryKind::VLine | GeometryKind::Text | GeometryKind::Segment
    )
}

fn is_interval_sugar(geo: &GeometryIr) -> bool {
    matches!(
        geo.kind,
        GeometryKind::ErrorBar
            | GeometryKind::LineRange
            | GeometryKind::PointRange
            | GeometryKind::CrossBar
    )
}

fn is_lowered_geometry(geo: &GeometryIr) -> bool {
    matches!(
        geo.kind,
        GeometryKind::Histogram
            | GeometryKind::FreqPoly
            | GeometryKind::Bin2D
            | GeometryKind::Density
    ) || has_count_stat(geo)
        || is_interval_sugar(geo)
}

#[allow(clippy::too_many_arguments)]
fn push_pending_space(
    analysis: &mut SpaceAnalysis,
    pending: &mut Vec<SpaceLayerIr>,
    data_ref: &SpaceDataRef,
    frame: &FrameIr,
    theme: Option<ThemeIr>,
    guides: GuideOverridesIr,
    scales: Vec<ScaleIr>,
    projection: Option<String>,
    view: CoordinateViewIr,
    span: Span,
) {
    if pending.is_empty() {
        return;
    }
    let layers = std::mem::take(pending);
    analysis.spaces.push(SpaceIr {
        data: data_ref.clone(),
        frame: frame.clone(),
        layers,
        geometries: Vec::new(),
        guides,
        scales,
        theme,
        projection,
        coords: CoordsIr::Cartesian,
        view,
        span,
    });
}

pub(super) fn contains_nested(frame: &FrameIr) -> bool {
    match frame {
        FrameIr::Nested { .. } => true,
        FrameIr::Cartesian(members) | FrameIr::Union(members) => {
            members.iter().any(contains_nested)
        }
        FrameIr::Vector(_) | FrameIr::Invalid => false,
    }
}

fn direct_temporal_vector(frame: &FrameIr) -> bool {
    matches!(frame, FrameIr::Vector(column) if column.dtype == DataType::Temporal)
}

fn temporal_nesting_span(frame: &FrameIr) -> Option<Span> {
    match frame {
        FrameIr::Vector(column) if column.dtype == DataType::Temporal => Some(column.span),
        _ => None,
    }
}
