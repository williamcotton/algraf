use std::collections::HashMap;

use algraf_core::{codes, Diagnostic};
use algraf_data::{DataValueRef, DateTimeValue, Table};
use algraf_semantics::{
    ChartIr, GlyphCallIr, GlyphClipIr, GlyphHostRefIr, GlyphPlacementIr, GlyphScalePolicyIr,
    GlyphSizeIr, ScaleIr, ScaleTargetIr, SpaceIr,
};

use crate::aes::{Legend, LegendKind, NumberSpec};
use crate::domains::train_space_domains;
use crate::geo_stats::centroid_point;
use crate::layout::Rect;
use crate::scale::{cell_f64, numeric_domain};
use crate::space::ScaledSpace;
use crate::svg::display_label;
use crate::theme::Theme;

use super::common::{merged_scales, resolve_space_theme, validate_scale_configs};
use super::derived::active_table;
use super::panels::{planned_panel, resolve_panel_clips_in_bounds, Panel};
use super::row_table::RowSubsetTable;
use super::RenderLimits;

pub(super) const MAX_GLYPH_DEPTH: usize = 8;

#[derive(Clone, Copy)]
pub(super) struct RowContext<'a> {
    pub(super) table: &'a dyn Table,
    pub(super) row: usize,
}

pub(super) struct PlannedGlyph<'t> {
    pub(super) clip: GlyphClipIr,
    pub(super) scale_policy: GlyphScalePolicyIr,
    pub(super) legend: bool,
    /// Pre-computed size-legend swatch for the glyph call's `size:` aesthetic
    /// when a `Scale(size: col, range:, label:)` matches — declared either in
    /// the glyph body (spec §14.27, preferred) or at chart scope. `None` for
    /// unmapped or unscaled sizes (spec §16.13).
    pub(super) size_legend: Option<Legend>,
    pub(super) instances: Vec<PlannedGlyphInstance<'t>>,
}

pub(super) struct PlannedGlyphInstance<'t> {
    pub(super) host_row: usize,
    pub(super) viewport: Rect,
    pub(super) child_panels: Vec<Panel<'t>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum MatchValue {
    Bool(bool),
    Number(u64),
    Temporal(DateTimeValue),
    String(String),
}

#[derive(Default)]
pub(super) struct GlyphMatchIndex {
    buckets: HashMap<Vec<MatchValue>, Vec<usize>>,
}

impl GlyphMatchIndex {
    pub(super) fn build(glyph: &GlyphCallIr, child_table: &dyn Table) -> GlyphMatchIndex {
        let mut buckets: HashMap<Vec<MatchValue>, Vec<usize>> = HashMap::new();
        for row in 0..child_table.row_count() {
            if let Some(key) = child_match_key(glyph, child_table, row) {
                buckets.entry(key).or_default().push(row);
            }
        }
        GlyphMatchIndex { buckets }
    }

    pub(super) fn matched_rows(
        &self,
        glyph: &GlyphCallIr,
        child_table: &dyn Table,
        host_table: &dyn Table,
        host_row: usize,
        ancestors: &[RowContext<'_>],
    ) -> Vec<usize> {
        let Some(key) = host_match_key(glyph, host_table, host_row, ancestors) else {
            return Vec::new();
        };
        self.buckets.get(&key).map_or_else(Vec::new, |rows| {
            rows.iter()
                .copied()
                .filter(|&child_row| {
                    glyph.key.iter().all(|rule| {
                        let Some(child_value) = child_table.value(&rule.child.name, child_row)
                        else {
                            return false;
                        };
                        let host_value = match &rule.host {
                            GlyphHostRefIr::Current(column) => {
                                host_table.value(&column.name, host_row)
                            }
                            GlyphHostRefIr::Outer(column) => ancestors
                                .first()
                                .and_then(|ctx| ctx.table.value(&column.name, ctx.row)),
                        };
                        host_value.is_some_and(|value| data_values_match(child_value, value))
                    })
                })
                .collect()
        })
    }
}

fn child_match_key(
    glyph: &GlyphCallIr,
    child_table: &dyn Table,
    row: usize,
) -> Option<Vec<MatchValue>> {
    let mut key = Vec::with_capacity(glyph.key.len());
    for rule in &glyph.key {
        key.push(match_value(child_table.value(&rule.child.name, row)?)?);
    }
    Some(key)
}

fn host_match_key(
    glyph: &GlyphCallIr,
    host_table: &dyn Table,
    host_row: usize,
    ancestors: &[RowContext<'_>],
) -> Option<Vec<MatchValue>> {
    let mut key = Vec::with_capacity(glyph.key.len());
    for rule in &glyph.key {
        let value = match &rule.host {
            GlyphHostRefIr::Current(column) => host_table.value(&column.name, host_row),
            GlyphHostRefIr::Outer(column) => ancestors
                .first()
                .and_then(|ctx| ctx.table.value(&column.name, ctx.row)),
        };
        key.push(match_value(value?)?);
    }
    Some(key)
}

fn match_value(value: DataValueRef<'_>) -> Option<MatchValue> {
    match value {
        DataValueRef::Null | DataValueRef::Geometry(_) => None,
        DataValueRef::Bool(value) => Some(MatchValue::Bool(value)),
        DataValueRef::Int(value) => number_match_value(value as f64),
        DataValueRef::Float(value) => number_match_value(value),
        DataValueRef::Temporal(value) => Some(MatchValue::Temporal(value)),
        DataValueRef::String(value) => Some(MatchValue::String(value.to_string())),
    }
}

fn number_match_value(value: f64) -> Option<MatchValue> {
    if value.is_nan() {
        return None;
    }
    let normalized = if value == 0.0 { 0.0 } else { value };
    Some(MatchValue::Number(normalized.to_bits()))
}

fn data_values_match(left: DataValueRef<'_>, right: DataValueRef<'_>) -> bool {
    match (left, right) {
        (DataValueRef::Null, _) | (_, DataValueRef::Null) => false,
        (DataValueRef::Int(a), DataValueRef::Int(b)) => a == b,
        (DataValueRef::Float(a), DataValueRef::Float(b)) => a == b,
        (DataValueRef::Int(a), DataValueRef::Float(b)) => (a as f64) == b,
        (DataValueRef::Float(a), DataValueRef::Int(b)) => a == (b as f64),
        (DataValueRef::Bool(a), DataValueRef::Bool(b)) => a == b,
        (DataValueRef::Temporal(a), DataValueRef::Temporal(b)) => a == b,
        (DataValueRef::String(a), DataValueRef::String(b)) => a == b,
        _ => false,
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn plan_glyph<'t>(
    ir: &'t ChartIr,
    primary: &'t dyn Table,
    derived: &'t super::derived::Tables,
    theme: &Theme,
    cli_theme_override: Option<&str>,
    limits: &RenderLimits,
    glyph: &'t GlyphCallIr,
    host_table: &'t dyn Table,
    host_scaled: &ScaledSpace,
    host_rows: Option<&[usize]>,
    ancestors: &[RowContext<'t>],
    depth: usize,
    diagnostics: &mut Vec<Diagnostic>,
) -> PlannedGlyph<'t> {
    if depth >= MAX_GLYPH_DEPTH {
        diagnostics.push(Diagnostic::error(
            codes::E2209,
            format!("nested glyph depth exceeds the limit of {MAX_GLYPH_DEPTH}"),
            glyph.span,
        ));
        return empty_glyph(glyph);
    }

    let host_row_list = render_rows(host_table, host_rows);
    let child_table = active_table(&glyph.data, primary, derived);
    let index = GlyphMatchIndex::build(glyph, child_table);
    let matches = host_row_list
        .iter()
        .map(|&row| index.matched_rows(glyph, child_table, host_table, row, ancestors))
        .collect::<Vec<_>>();
    let shared_rows = union_rows(&matches);

    if let Some(diagnostic) = glyph_budget_diagnostic(
        glyph,
        host_row_list.len(),
        &matches,
        child_table,
        limits.mark_budget,
    ) {
        diagnostics.push(diagnostic);
        return empty_glyph(glyph);
    }

    let unmatched_count = matches.iter().filter(|rows| rows.is_empty()).count();
    let summarize_unmatched = unmatched_count > 1;
    if summarize_unmatched {
        diagnostics.push(Diagnostic::warning(
            codes::W2002,
            format!(
                "glyph `{}` matched no child rows for {unmatched_count} of {} host rows",
                glyph.glyph_name,
                host_row_list.len()
            ),
            glyph.span,
        ));
    }

    if let GlyphSizeIr::Area { column } = &glyph.size {
        let invalid = host_row_list
            .iter()
            .filter_map(|&r| cell_f64(host_table, &column.name, r))
            .filter(|v| !v.is_finite() || *v < 0.)
            .count();
        if invalid > 0 {
            diagnostics.push(Diagnostic::warning(
                codes::R0008,
                format!("skipped {invalid} invalid glyph areas"),
                column.span,
            ));
        }
    }
    let size = train_glyph_size(glyph, &ir.scales, host_table, &host_row_list);
    let mut instances = Vec::new();
    for (instance_index, host_row) in host_row_list.iter().copied().enumerate() {
        let child_rows = &matches[instance_index];
        if child_rows.is_empty() {
            if !summarize_unmatched {
                diagnostics.push(Diagnostic::warning(
                    codes::W2002,
                    format!("glyph `{}` matched no child rows", glyph.glyph_name),
                    glyph.span,
                ));
            }
            continue;
        }
        let Some((x, y)) = glyph_anchor(glyph, host_scaled, host_table, host_row, host_rows) else {
            diagnostics.push(Diagnostic::warning(
                codes::W2002,
                format!("glyph `{}` anchor could not be resolved", glyph.glyph_name),
                glyph.span,
            ));
            continue;
        };
        let (width, height) = glyph_size(glyph, host_table, host_row, size.as_ref());
        if width <= 0.0 || height <= 0.0 {
            continue;
        }
        let viewport = Rect {
            x: x + glyph.dx - width / 2.0,
            y: y + glyph.dy - height / 2.0,
            width,
            height,
        };
        let mut plot = glyph_plot(viewport, glyph.padding);
        if matches!(glyph.size, GlyphSizeIr::Area { .. }) {
            plot.width = viewport.width - 2. * glyph.padding;
            plot.height = viewport.height - 2. * glyph.padding;
        }
        let mut contexts = Vec::with_capacity(ancestors.len() + 1);
        contexts.push(RowContext {
            table: host_table,
            row: host_row,
        });
        contexts.extend_from_slice(ancestors);

        let mut child_panels = glyph
            .child_spaces
            .iter()
            .flat_map(|child_space| {
                plan_child_panels(
                    ir,
                    primary,
                    derived,
                    theme,
                    cli_theme_override,
                    limits,
                    glyph,
                    child_space,
                    child_table,
                    child_rows,
                    &shared_rows,
                    plot,
                    &contexts,
                    depth + 1,
                    diagnostics,
                )
            })
            .collect::<Vec<_>>();
        let blockers = child_panels
            .iter()
            .map(|panel| panel.plot)
            .collect::<Vec<_>>();
        resolve_panel_clips_in_bounds(&mut child_panels, viewport, &blockers);
        instances.push(PlannedGlyphInstance {
            host_row,
            viewport,
            child_panels,
        });
    }

    let size_legend = size.and_then(|s| s.legend());

    PlannedGlyph {
        clip: glyph.clip,
        scale_policy: glyph.scale_policy,
        legend: glyph.legend,
        size_legend,
        instances,
    }
}

#[allow(clippy::too_many_arguments)]
fn plan_child_panels<'t>(
    ir: &'t ChartIr,
    primary: &'t dyn Table,
    derived: &'t super::derived::Tables,
    theme: &Theme,
    cli_theme_override: Option<&str>,
    limits: &RenderLimits,
    glyph: &GlyphCallIr,
    space: &'t SpaceIr,
    glyph_table: &'t dyn Table,
    child_rows: &[usize],
    shared_rows: &[usize],
    plot: Rect,
    ancestors: &[RowContext<'t>],
    depth: usize,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<Panel<'t>> {
    let table = active_table(&space.data, primary, derived);
    let scoped_shared = derived.selection(&space.data, shared_rows);
    let rows = if let Some(selected) = derived.selection(&space.data, child_rows) {
        selected
    } else if space.data == glyph.data {
        child_rows.to_vec()
    } else {
        render_rows(table, None)
    };
    let training_rows = match glyph.scale_policy {
        GlyphScalePolicyIr::Shared if space.data == glyph.data => shared_rows,
        GlyphScalePolicyIr::Shared => scoped_shared.as_deref().unwrap_or(&rows),
        _ => &rows,
    };
    let legend_rows =
        (glyph.scale_policy == GlyphScalePolicyIr::Shared).then(|| training_rows.to_vec());
    let training_table_ref = if space.data == glyph.data {
        glyph_table
    } else {
        table
    };
    let training = RowSubsetTable::new(training_table_ref, training_rows);
    let panel_theme = resolve_space_theme(theme, space.theme.as_ref(), cli_theme_override);
    let space_guides = ir.guides.with_overrides(&space.guides);
    let space_scales = merged_scales(&ir.scales, &space.scales);
    use super::panel_space::PanelRequest;
    use super::panels::{facet_categories, facet_rows, facet_training};
    let (frame, facet) = space
        .frame
        .facet()
        .map_or((&space.frame, None), |(plane, col)| (plane, Some(col)));
    let fixed = train_space_domains(frame, &training, &space.geometries, &space_scales);
    validate_scale_configs(frame, &training, &space_scales, space.span, diagnostics);
    let categories = facet.map_or_else(
        || vec![String::new()],
        |col| facet_categories(&training, &col.name),
    );
    let count = categories.len();
    let columns = ir
        .layout
        .facet_columns
        .unwrap_or_else(|| (count as f64).sqrt().ceil() as usize)
        .clamp(1, count);
    let bands = count.div_ceil(columns);
    let w = plot.width / columns as f64;
    let h = plot.height / bands as f64;
    let gap_x = if columns > 1 {
        ir.layout.panel_spacing.map_or(4., |s| s.x).min(w / 2.)
    } else {
        0.
    };
    let gap_y = if bands > 1 {
        ir.layout.panel_spacing.map_or(4., |s| s.y).min(h / 2.)
    } else {
        0.
    };
    let mut panels = Vec::new();
    for (i, category) in categories.iter().enumerate() {
        let bounds = Rect {
            x: plot.x + (i % columns) as f64 * w + gap_x / 2.,
            y: plot.y + (i / columns) as f64 * h + gap_y / 2.,
            width: w - gap_x,
            height: h - gap_y,
        };
        let select = |indices: &[usize]| match facet {
            None => indices.to_vec(),
            Some(col) => facet_rows(&RowSubsetTable::new(table, indices), &col.name, category)
                .into_iter()
                .map(|r| indices[r])
                .collect(),
        };
        let selected = select(&rows);
        let pool = select(training_rows);
        let filtered = RowSubsetTable::new(table, &pool);
        let free = if facet.is_some() {
            train_space_domains(frame, &filtered, &space.geometries, &space_scales)
        } else {
            fixed.clone()
        };
        let (x, y, hints) = facet_training(
            ir.layout.facet_scales,
            &training,
            &filtered,
            fixed.clone(),
            free,
        );
        let request = PanelRequest {
            frame,
            x,
            y,
            plot: bounds,
            hints: &hints,
            scales: &space_scales,
            space,
            font_size: panel_theme.font_size,
        };
        let Some((scaled, plot)) = request.resolve() else {
            diagnostics.push(Diagnostic::warning(
                codes::R0003,
                "glyph child space could not be laid out",
                space.span,
            ));
            continue;
        };
        panels.push(planned_panel(
            ir,
            primary,
            derived,
            theme,
            cli_theme_override,
            limits,
            space,
            table,
            scaled,
            plot,
            Some(selected),
            legend_rows.clone(),
            facet.map(|_| category.clone()),
            facet.map(|_| i),
            panel_theme.clone(),
            space_guides.clone(),
            space_scales.clone(),
            glyph.guides,
            ancestors,
            depth,
            diagnostics,
        ));
    }
    panels
}

fn empty_glyph(glyph: &GlyphCallIr) -> PlannedGlyph<'_> {
    PlannedGlyph {
        clip: glyph.clip,
        scale_policy: glyph.scale_policy,
        legend: glyph.legend,
        size_legend: None,
        instances: Vec::new(),
    }
}

struct GlyphMapping {
    area_radius: Option<f64>,
    diameter: NumberSpec,
    title: String,
}

impl GlyphMapping {
    fn legend(&self) -> Option<Legend> {
        let mut legend = self.diameter.legend(&self.title, LegendKind::Radius)?;
        for size in &mut legend.sizes {
            *size = match self.area_radius {
                Some(radius) => radius * size.clamp(0., 1.).sqrt(),
                None => *size * 0.5,
            };
        }
        Some(legend)
    }
}

fn size_scale<'a>(
    glyph: &GlyphCallIr,
    body: &'a [ScaleIr],
    chart: &'a [ScaleIr],
) -> Option<&'a ScaleIr> {
    let (column, target) = match &glyph.size {
        GlyphSizeIr::Mapped { column, .. } => (column, "size"),
        GlyphSizeIr::Area { column } => (column, "area"),
        _ => return None,
    };
    body.iter().chain(chart).find(|s|matches!(&s.target,ScaleTargetIr::Aesthetic{aesthetic,column:Some(c)} if aesthetic==target && column.name==c.name))
}

fn train_glyph_size(
    glyph: &GlyphCallIr,
    chart: &[ScaleIr],
    host: &dyn Table,
    rows: &[usize],
) -> Option<GlyphMapping> {
    let (column, defaults, area) = match &glyph.size {
        GlyphSizeIr::Mapped { column, min, max } => (column, (*min, *max), false),
        GlyphSizeIr::Area { column } => (column, (0., 24.), true),
        _ => return None,
    };
    let scale = size_scale(glyph, &glyph.body_scales, chart);
    let [lo, hi] = scale.and_then(|s| s.domain).unwrap_or_default();
    let [small, large] = scale.and_then(|s| s.range).unwrap_or_default();
    let (domain, range, area_radius) = if area {
        let maximum = hi.unwrap_or_else(|| {
            rows.iter()
                .filter_map(|&r| cell_f64(host, &column.name, r))
                .filter(|v| v.is_finite())
                .fold(0., f64::max)
        });
        if maximum <= 0. {
            return None;
        }
        ((0., maximum), (0., 1.), Some(large.unwrap_or(defaults.1)))
    } else {
        let observed = numeric_domain(&RowSubsetTable::new(host, rows), &column.name)?;
        (
            (lo.unwrap_or(observed.0), hi.unwrap_or(observed.1)),
            (small.unwrap_or(defaults.0), large.unwrap_or(defaults.1)),
            None,
        )
    };
    Some(GlyphMapping {
        area_radius,
        diameter: NumberSpec::Scaled {
            col: column.name.clone(),
            domain,
            range,
            breaks: scale.and_then(|s| s.breaks.clone()),
            labels: scale.and_then(|s| s.break_labels.clone()),
        },
        title: scale
            .and_then(|s| s.label.clone())
            .unwrap_or_else(|| display_label(&column.name)),
    })
}

/// Pre-occlusion disk radii and child membership for a single, unfaceted
/// host population. Uses the exact matching, training and padding of planning.
pub struct GlyphMeasurements {
    pub domain: Option<(f64, f64)>,
    pub inferred_maximum: bool,
    pub radii: Vec<f64>,
    pub children: Vec<Vec<usize>>,
}

/// Returns None for ancestor references or an excessive number of matches.
pub fn glyph_measurements(
    glyph: &GlyphCallIr,
    scales: &[ScaleIr],
    hosts: &dyn Table,
    children: &dyn Table,
) -> Option<GlyphMeasurements> {
    if glyph
        .key
        .iter()
        .any(|k| matches!(k.host, GlyphHostRefIr::Outer(_)))
    {
        return None;
    }
    let rows = render_rows(hosts, None);
    let index = GlyphMatchIndex::build(glyph, children);
    let mapping = train_glyph_size(glyph, scales, hosts, &rows);
    let domain = match mapping.as_ref().map(|m| &m.diameter) {
        Some(NumberSpec::Scaled { domain, .. }) => Some(*domain),
        _ => None,
    };
    let inferred_maximum = size_scale(glyph, &glyph.body_scales, scales)
        .and_then(|s| s.domain)
        .and_then(|d| d[1])
        .is_none();
    let mut result = GlyphMeasurements {
        domain,
        inferred_maximum,
        radii: Vec::new(),
        children: Vec::new(),
    };
    let mut remaining = 1_000_000usize;
    for row in rows {
        let matched = index.matched_rows(glyph, children, hosts, row, &[]);
        remaining = remaining.checked_sub(matched.len())?;
        result.children.push(matched);
        let (width, height) = glyph_size(glyph, hosts, row, mapping.as_ref());
        let radius = if width <= 0. || height <= 0. {
            0.
        } else if matches!(glyph.size, GlyphSizeIr::Area { .. }) {
            width / 2. - glyph.padding
        } else {
            let plot = glyph_plot(
                Rect {
                    x: 0.,
                    y: 0.,
                    width,
                    height,
                },
                glyph.padding,
            );
            plot.width.min(plot.height) / 2.
        };
        result.radii.push(radius);
    }
    Some(result)
}

pub(super) fn glyph_anchor(
    glyph: &GlyphCallIr,
    scaled: &ScaledSpace,
    table: &dyn Table,
    row: usize,
    rows: Option<&[usize]>,
) -> Option<(f64, f64)> {
    if matches!(glyph.placement, GlyphPlacementIr::Centroid) {
        if let Some(spatial) = &scaled.spatial {
            if let Some(geom_col) = spatial.geom_col.as_deref() {
                if let Some(DataValueRef::Geometry(geometry)) = table.value(geom_col, row) {
                    let centroid = centroid_point(geometry)?;
                    return spatial.project_ll(centroid.x(), centroid.y());
                }
            }
        }
    }
    if matches!(glyph.placement, GlyphPlacementIr::MarkCenter) {
        if let Some(anchor) = mark_center_anchor(scaled, table, row, rows) {
            return Some(anchor);
        }
    }
    Some((scaled.resolve_x(table, row)?, scaled.resolve_y(table, row)?))
}

fn mark_center_anchor(
    scaled: &ScaledSpace,
    table: &dyn Table,
    row: usize,
    rows: Option<&[usize]>,
) -> Option<(f64, f64)> {
    let polar = scaled.polar()?;
    if !scaled.polar_theta_is_band() {
        let value_col = scaled.polar_theta_column()?.to_string();
        let row_list = render_rows(table, rows);
        let total: f64 = row_list
            .iter()
            .filter_map(|&row| cell_f64(table, &value_col, row))
            .filter(|value| *value > 0.0)
            .sum();
        if total <= f64::EPSILON {
            return None;
        }
        let span = polar.theta_end - polar.theta_start;
        let mut acc = 0.0;
        for current in row_list {
            let Some(value) = cell_f64(table, &value_col, current) else {
                continue;
            };
            if value <= 0.0 {
                continue;
            }
            let a0 = polar.theta_start + (acc / total) * span;
            acc += value;
            let a1 = polar.theta_start + (acc / total) * span;
            if current == row {
                let (r0, r1) = scaled
                    .polar_radius_band(table, row)
                    .map(|(start, width)| (start, start + width))
                    .unwrap_or((polar.r_inner, polar.r_outer));
                return Some(polar.point((a0 + a1) / 2.0, (r0 + r1) / 2.0));
            }
        }
        return None;
    }

    let (theta, _) = scaled.polar_angle_band(table, row)?;
    let (r0, r1) = scaled
        .polar_radius_band(table, row)
        .map(|(start, width)| (start, start + width))
        .unwrap_or((polar.r_inner, polar.r_outer));
    Some(polar.point(theta, (r0 + r1) / 2.0))
}

fn glyph_size(
    glyph: &GlyphCallIr,
    table: &dyn Table,
    row: usize,
    mapping: Option<&GlyphMapping>,
) -> (f64, f64) {
    match &glyph.size {
        GlyphSizeIr::Fixed { width, height } => (*width, *height),
        GlyphSizeIr::Area { column } => {
            if !cell_f64(table, &column.name, row).is_some_and(|v| v.is_finite() && v > 0.) {
                return (0., 0.);
            }
            let d = mapping.map_or(0., |m| {
                2. * m.area_radius.unwrap_or_default() * m.diameter.at(table, row, 0.).sqrt()
            });
            if d <= 0. {
                return (0., 0.);
            }
            let side = d + 2. * glyph.padding;
            (side, side)
        }
        GlyphSizeIr::Mapped { .. } => {
            let d = mapping.map_or(0., |m| m.diameter.at(table, row, 0.));
            (d, d)
        }
    }
}

pub(super) fn glyph_plot(viewport: Rect, padding: f64) -> Rect {
    let pad = padding
        .max(0.0)
        .min(viewport.width.min(viewport.height) / 2.0);
    Rect {
        x: viewport.x + pad,
        y: viewport.y + pad,
        width: (viewport.width - pad * 2.0).max(1.0),
        height: (viewport.height - pad * 2.0).max(1.0),
    }
}

pub(super) fn render_rows(table: &dyn Table, rows: Option<&[usize]>) -> Vec<usize> {
    rows.map_or_else(|| (0..table.row_count()).collect(), <[usize]>::to_vec)
}

pub(super) fn union_rows(matches: &[Vec<usize>]) -> Vec<usize> {
    let mut rows = matches
        .iter()
        .flat_map(|rows| rows.iter().copied())
        .collect::<Vec<_>>();
    rows.sort_unstable();
    rows.dedup();
    rows
}

pub(super) fn glyph_budget_diagnostic(
    glyph: &GlyphCallIr,
    host_count: usize,
    matches: &[Vec<usize>],
    child_table: &dyn Table,
    mark_budget: Option<usize>,
) -> Option<Diagnostic> {
    let budget = mark_budget?;
    let child_layers = glyph
        .child_spaces
        .iter()
        .map(|space| space.layers.len().max(space.geometries.len()).max(1))
        .sum::<usize>()
        .max(1);
    let matched_count = matches.iter().map(Vec::len).sum::<usize>();
    let estimated = matched_count.saturating_mul(child_layers);
    if estimated <= budget {
        return None;
    }
    Some(
        Diagnostic::error(
            codes::E2210,
            format!(
                "glyph `{}` would render about {estimated} child mark(s) from {host_count} host row(s) and {} child row(s), above the mark budget of {budget}",
                glyph.glyph_name,
                child_table.row_count()
            ),
            glyph.span,
        )
        .with_help("filter, aggregate, reduce nested glyph depth, or raise --mark-budget"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use algraf_core::Span;
    use algraf_data::{Column, ColumnDef, DataFrame, DataType, DateTimeValue};
    use algraf_semantics::{ColumnRef, GlyphClipIr, GlyphKeyIr, GlyphScalePolicyIr, SpaceDataRef};

    fn col(name: &str, dtype: DataType) -> ColumnDef {
        ColumnDef {
            name: name.to_string(),
            dtype,
            nullable: false,
            examples: Vec::new(),
        }
    }

    fn col_ref(name: &str, dtype: DataType) -> ColumnRef {
        ColumnRef {
            name: name.to_string(),
            dtype,
            span: Span::empty(0),
        }
    }

    fn frame(columns: Vec<(&str, DataType, Column)>) -> DataFrame {
        let schema = columns
            .iter()
            .map(|(name, dtype, _)| col(name, *dtype))
            .collect();
        let columns = columns.into_iter().map(|(_, _, column)| column).collect();
        DataFrame::new(schema, columns)
    }

    fn match_glyph(rules: Vec<(&str, DataType, &str, DataType)>) -> GlyphCallIr {
        GlyphCallIr {
            glyph_name: "test".to_string(),
            data: SpaceDataRef::Primary,
            key: rules
                .into_iter()
                .map(|(child, child_dtype, host, host_dtype)| GlyphKeyIr {
                    child: col_ref(child, child_dtype),
                    host: GlyphHostRefIr::Current(col_ref(host, host_dtype)),
                    span: Span::empty(0),
                })
                .collect(),
            size: GlyphSizeIr::Fixed {
                width: 10.0,
                height: 10.0,
            },
            scale_policy: GlyphScalePolicyIr::Shared,
            guides: false,
            clip: GlyphClipIr::Rect,
            padding: 0.0,
            placement: GlyphPlacementIr::Position,
            dx: 0.0,
            dy: 0.0,
            legend: true,
            body_scales: Vec::new(),
            child_spaces: Vec::new(),
            span: Span::empty(0),
        }
    }

    fn size_scale_for(column: &ColumnRef, lo: f64, hi: f64) -> ScaleIr {
        ScaleIr {
            target: ScaleTargetIr::Aesthetic {
                aesthetic: "size".into(),
                column: Some(column.clone()),
            },
            scale_type: None,
            mode: None,
            domain: None,
            categorical_domain: None,
            breaks: None,
            tick_interval: None,
            break_labels: None,
            expansion: None,
            range: Some([Some(lo), Some(hi)]),
            color_range: None,
            reverse: None,
            integer: None,
            palette: None,
            gradient: None,
            color_map: None,
            label_map: None,
            time_format: None,
            label: None,
            train: None,
            span: Span::empty(0),
        }
    }

    fn glyph_with_mapped_size(column: ColumnRef) -> GlyphCallIr {
        GlyphCallIr {
            glyph_name: "test".into(),
            data: SpaceDataRef::Primary,
            key: Vec::new(),
            size: GlyphSizeIr::Mapped {
                column,
                min: 0.0,
                max: 1.0,
            },
            scale_policy: GlyphScalePolicyIr::Shared,
            guides: false,
            clip: GlyphClipIr::Rect,
            padding: 0.0,
            placement: GlyphPlacementIr::Position,
            dx: 0.0,
            dy: 0.0,
            legend: true,
            body_scales: Vec::new(),
            child_spaces: Vec::new(),
            span: Span::empty(0),
        }
    }

    #[test]
    fn body_scale_takes_precedence_over_chart_scale_in_pixel_range() {
        let column = col_ref("weight", DataType::Float);
        let glyph = glyph_with_mapped_size(column.clone());
        let mapped_size_pixel_range = |g: &GlyphCallIr, b: &[ScaleIr], c: &[ScaleIr]| {
            let [Some(lo), Some(hi)] = size_scale(g, b, c)?.range? else {
                return None;
            };
            Some((lo, hi))
        };
        let body = vec![size_scale_for(&column, 10.0, 20.0)];
        let chart = vec![size_scale_for(&column, 100.0, 200.0)];

        assert_eq!(
            mapped_size_pixel_range(&glyph, &body, &[]),
            Some((10.0, 20.0))
        );
        assert_eq!(
            mapped_size_pixel_range(&glyph, &[], &chart),
            Some((100.0, 200.0))
        );
        assert_eq!(
            mapped_size_pixel_range(&glyph, &body, &chart),
            Some((10.0, 20.0)),
            "body wins over chart"
        );
    }

    fn matched_rows(
        glyph: &GlyphCallIr,
        child: &DataFrame,
        host: &DataFrame,
        host_row: usize,
    ) -> Vec<usize> {
        GlyphMatchIndex::build(glyph, child).matched_rows(glyph, child, host, host_row, &[])
    }

    #[test]
    fn match_index_excludes_nan_keys() {
        let glyph = match_glyph(vec![("k", DataType::Float, "k", DataType::Float)]);
        let child = frame(vec![(
            "k",
            DataType::Float,
            Column::from_float_options(vec![Some(f64::NAN), Some(1.0)]),
        )]);
        let host = frame(vec![(
            "k",
            DataType::Float,
            Column::from_float_options(vec![Some(f64::NAN), Some(1.0)]),
        )]);

        assert!(matched_rows(&glyph, &child, &host, 0).is_empty());
        assert_eq!(matched_rows(&glyph, &child, &host, 1), vec![1]);
    }

    #[test]
    fn match_index_normalizes_positive_and_negative_zero() {
        let glyph = match_glyph(vec![("k", DataType::Float, "k", DataType::Float)]);
        let child = frame(vec![(
            "k",
            DataType::Float,
            Column::from_float_options(vec![Some(-0.0)]),
        )]);
        let host = frame(vec![(
            "k",
            DataType::Float,
            Column::from_float_options(vec![Some(0.0)]),
        )]);

        assert_eq!(matched_rows(&glyph, &child, &host, 0), vec![0]);
    }

    #[test]
    fn match_index_filters_large_i64_bucket_collisions() {
        let glyph = match_glyph(vec![("k", DataType::Integer, "k", DataType::Integer)]);
        let child = frame(vec![(
            "k",
            DataType::Integer,
            Column::from_int_options(vec![
                Some(9_007_199_254_740_992),
                Some(9_007_199_254_740_993),
            ]),
        )]);
        let host = frame(vec![(
            "k",
            DataType::Integer,
            Column::from_int_options(vec![Some(9_007_199_254_740_993)]),
        )]);

        assert_eq!(matched_rows(&glyph, &child, &host, 0), vec![1]);
    }

    #[test]
    fn match_index_preserves_int_float_comparison_semantics() {
        let int_child = match_glyph(vec![("k", DataType::Integer, "k", DataType::Float)]);
        let child = frame(vec![(
            "k",
            DataType::Integer,
            Column::from_int_options(vec![Some(2), Some(3)]),
        )]);
        let host = frame(vec![(
            "k",
            DataType::Float,
            Column::from_float_options(vec![Some(2.0), Some(2.5)]),
        )]);
        assert_eq!(matched_rows(&int_child, &child, &host, 0), vec![0]);
        assert!(matched_rows(&int_child, &child, &host, 1).is_empty());

        let float_child = match_glyph(vec![("k", DataType::Float, "k", DataType::Integer)]);
        let child = frame(vec![(
            "k",
            DataType::Float,
            Column::from_float_options(vec![Some(3.0)]),
        )]);
        let host = frame(vec![(
            "k",
            DataType::Integer,
            Column::from_int_options(vec![Some(3)]),
        )]);
        assert_eq!(matched_rows(&float_child, &child, &host, 0), vec![0]);
    }

    #[test]
    fn match_index_handles_temporal_and_string_composite_keys() {
        let glyph = match_glyph(vec![
            ("t", DataType::Temporal, "t", DataType::Temporal),
            ("name", DataType::String, "name", DataType::String),
        ]);
        let epoch = DateTimeValue::unix_epoch();
        let child = frame(vec![
            (
                "t",
                DataType::Temporal,
                Column::from_temporal_options(vec![Some(epoch), Some(epoch)]),
            ),
            (
                "name",
                DataType::String,
                Column::String(vec![Some("a".to_string()), Some("b".to_string())]),
            ),
        ]);
        let host = frame(vec![
            (
                "t",
                DataType::Temporal,
                Column::from_temporal_options(vec![Some(epoch)]),
            ),
            (
                "name",
                DataType::String,
                Column::String(vec![Some("b".to_string())]),
            ),
        ]);

        assert_eq!(matched_rows(&glyph, &child, &host, 0), vec![1]);
    }

    #[test]
    fn match_index_requires_all_composite_components() {
        let glyph = match_glyph(vec![
            ("city", DataType::String, "city", DataType::String),
            ("category", DataType::String, "category", DataType::String),
        ]);
        let child = frame(vec![
            (
                "city",
                DataType::String,
                Column::String(vec![Some("A".to_string()), Some("A".to_string())]),
            ),
            (
                "category",
                DataType::String,
                Column::String(vec![Some("x".to_string()), Some("y".to_string())]),
            ),
        ]);
        let host = frame(vec![
            (
                "city",
                DataType::String,
                Column::String(vec![Some("A".to_string())]),
            ),
            (
                "category",
                DataType::String,
                Column::String(vec![Some("y".to_string())]),
            ),
        ]);

        assert_eq!(matched_rows(&glyph, &child, &host, 0), vec![1]);
    }

    #[test]
    fn match_index_handles_empty_inputs() {
        let glyph = match_glyph(vec![("k", DataType::String, "k", DataType::String)]);
        let child = frame(vec![("k", DataType::String, Column::String(Vec::new()))]);
        let host = frame(vec![(
            "k",
            DataType::String,
            Column::String(vec![Some("a".to_string())]),
        )]);
        assert!(matched_rows(&glyph, &child, &host, 0).is_empty());

        let host_rows = render_rows(&host, Some(&[]));
        let matches = host_rows
            .iter()
            .map(|&row| matched_rows(&glyph, &child, &host, row))
            .collect::<Vec<_>>();
        assert!(matches.is_empty());
        assert!(union_rows(&matches).is_empty());
    }
}
