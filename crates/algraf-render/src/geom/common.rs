use algraf_data::Table;
use algraf_semantics::{GeometryIr, PropertyKey, SettingValue};

use crate::aes::{bin_index_for_value, ColorSpec};
use crate::scale::{cell_category, cell_f64, cell_micros};
use crate::sink::{Dash, MarkEventInteraction, MarkInteraction, MarkSink, Stroke};
use crate::space::{AxisScale, ScaledSpace};

pub(crate) const DEFAULT_FILL: &str = "#4E79A7";
pub(super) const DEFAULT_STROKE: &str = "#333333";
/// Default output range (px) for a mapped `strokeWidth` scale (spec §16.8).
pub(crate) const DEFAULT_STROKE_WIDTH_RANGE: (f64, f64) = (0.5, 4.0);
/// Default output range (radius px) for a mapped `size` scale (spec §16.8).
pub(crate) const DEFAULT_SIZE_RANGE: (f64, f64) = (2.0, 8.0);

/// Build the inert per-datum interaction metadata for a mark (spec §14.25,
/// §24.6). Returns an empty [`MarkInteraction`] when the geometry declares none,
/// so callers can wrap every datum unconditionally. Tooltip text is a stable,
/// locale-independent sequence of `label: value` lines, one per declared column.
pub(super) fn mark_interaction(geo: &GeometryIr, table: &dyn Table, row: usize) -> MarkInteraction {
    let interaction = &geo.interaction;
    if interaction.is_empty() {
        return MarkInteraction::default();
    }
    let tooltip = (!interaction.tooltip.is_empty()).then(|| {
        interaction
            .tooltip
            .iter()
            .map(|col| {
                let value = cell_category(table, &col.name, row).unwrap_or_default();
                format!("{}: {}", col.name, value)
            })
            .collect::<Vec<_>>()
            .join("\n")
    });
    let highlight = interaction
        .highlight
        .as_ref()
        .and_then(|col| cell_category(table, &col.name, row));
    let event = interaction
        .event
        .as_ref()
        .map(|event| MarkEventInteraction {
            event: event.event.clone(),
            emit_field: event.emit.name.clone(),
            value: cell_category(table, &event.emit.name, row),
        });
    MarkInteraction {
        tooltip,
        highlight,
        event,
    }
}

pub(super) fn row_category(spec: &ColorSpec, table: &dyn Table, row: usize) -> Option<String> {
    match spec {
        ColorSpec::Categorical { col, .. } => crate::scale::cell_category(table, col, row),
        ColorSpec::Binned {
            col,
            breaks,
            labels,
            ..
        } => {
            let value = cell_f64(table, col, row)?;
            let index = bin_index_for_value(value, breaks)?;
            labels.get(index).cloned()
        }
        _ => None,
    }
}

pub(super) fn grouped_rows(
    geo: &GeometryIr,
    stroke: &ColorSpec,
    table: &dyn Table,
    rows: Vec<usize>,
) -> Vec<(String, Vec<usize>)> {
    if geo.traversal.missing != algraf_semantics::ir::MissingIr::Legacy {
        return partitions(geo, table, rows);
    }
    if let Some(mapping) = geo
        .mappings
        .iter()
        .find(|mapping| mapping.aesthetic == PropertyKey::Group)
    {
        return crate::scale::categorical_domain(table, &mapping.column.name)
            .into_iter()
            .map(|cat| {
                let group_rows = rows
                    .iter()
                    .copied()
                    .filter(|&row| {
                        cell_category(table, &mapping.column.name, row).as_deref()
                            == Some(cat.as_str())
                    })
                    .collect();
                (cat, group_rows)
            })
            .collect();
    }
    match stroke {
        ColorSpec::Categorical { categories, .. } => categories
            .iter()
            .map(|cat| {
                let group_rows = rows
                    .iter()
                    .copied()
                    .filter(|&r| {
                        stroke.resolve(table, r).is_some()
                            && row_category(stroke, table, r).as_deref() == Some(cat)
                    })
                    .collect();
                (cat.clone(), group_rows)
            })
            .collect(),
        ColorSpec::Binned { labels, .. } => labels
            .iter()
            .map(|cat| {
                let group_rows = rows
                    .iter()
                    .copied()
                    .filter(|&r| {
                        stroke.resolve(table, r).is_some()
                            && row_category(stroke, table, r).as_deref() == Some(cat)
                    })
                    .collect();
                (cat.clone(), group_rows)
            })
            .collect(),
        _ => vec![(String::new(), rows)],
    }
}

pub(super) fn axis_is_continuousish(axis: &AxisScale) -> bool {
    matches!(
        axis,
        AxisScale::Continuous { .. }
            | AxisScale::Temporal { .. }
            | AxisScale::TemporalNestedBand { .. }
            | AxisScale::Union { .. }
            | AxisScale::TemporalUnion { .. }
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Orientation {
    Vertical,
    Horizontal,
}

pub(super) fn categorical_value_orientation(space: &ScaledSpace) -> Option<Orientation> {
    if space.x.is_band() && space.y.as_ref().is_some_and(axis_is_continuousish) {
        Some(Orientation::Vertical)
    } else if space.y.as_ref().is_some_and(AxisScale::is_band) && axis_is_continuousish(&space.x) {
        Some(Orientation::Horizontal)
    } else {
        None
    }
}

pub(super) fn position_group_key(
    space: &ScaledSpace,
    table: &dyn Table,
    row: usize,
    orientation: Orientation,
) -> Option<String> {
    match orientation {
        Orientation::Vertical => band_group_key(&space.x, table, row),
        Orientation::Horizontal => band_group_key(space.y.as_ref()?, table, row),
    }
}

pub(super) fn position_center(
    space: &ScaledSpace,
    table: &dyn Table,
    row: usize,
    orientation: Orientation,
) -> Option<f64> {
    match orientation {
        Orientation::Vertical => space.resolve_x(table, row),
        Orientation::Horizontal => space.resolve_y(table, row),
    }
}

pub(super) fn position_bandwidth(
    space: &ScaledSpace,
    table: &dyn Table,
    row: usize,
    orientation: Orientation,
) -> Option<f64> {
    match orientation {
        Orientation::Vertical => space.x_bandwidth(table, row),
        Orientation::Horizontal => space.y_bandwidth(table, row),
    }
}

pub(super) fn value_axis_data_column(
    space: &ScaledSpace,
    orientation: Orientation,
) -> Option<&str> {
    match orientation {
        Orientation::Vertical => space.y.as_ref().and_then(AxisScale::data_column),
        Orientation::Horizontal => space.x.data_column(),
    }
}

pub(super) fn value_position(
    space: &ScaledSpace,
    table: &dyn Table,
    row: usize,
    orientation: Orientation,
) -> Option<f64> {
    match orientation {
        Orientation::Vertical => space.resolve_y(table, row),
        Orientation::Horizontal => space.resolve_x(table, row),
    }
}

pub(super) fn map_value_axis(
    space: &ScaledSpace,
    value: f64,
    orientation: Orientation,
) -> Option<f64> {
    match orientation {
        Orientation::Vertical => space.map_y(value),
        Orientation::Horizontal => space.map_x(value),
    }
}

pub(super) fn grouped_rows_by_color(
    spec: &ColorSpec,
    table: &dyn Table,
    rows: Vec<usize>,
) -> Vec<Vec<usize>> {
    match spec {
        ColorSpec::Categorical { categories, .. } => categories
            .iter()
            .map(|cat| {
                rows.iter()
                    .copied()
                    .filter(|&row| row_category(spec, table, row).as_deref() == Some(cat))
                    .collect::<Vec<_>>()
            })
            .filter(|group| !group.is_empty())
            .collect(),
        ColorSpec::Binned { labels, .. } => labels
            .iter()
            .map(|cat| {
                rows.iter()
                    .copied()
                    .filter(|&row| row_category(spec, table, row).as_deref() == Some(cat))
                    .collect::<Vec<_>>()
            })
            .filter(|group| !group.is_empty())
            .collect(),
        _ => vec![rows],
    }
}

fn band_group_key(axis: &AxisScale, table: &dyn Table, row: usize) -> Option<String> {
    match axis {
        AxisScale::Band { col, .. } => cell_category(table, col, row),
        AxisScale::NestedBand {
            outer_col,
            inner_col,
            ..
        } => Some(format!(
            "{}\u{1f}{}",
            cell_category(table, outer_col, row)?,
            cell_category(table, inner_col, row)?
        )),
        _ => None,
    }
}

pub(super) fn quantile_type7(values: &[f64], p: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    if values.len() == 1 {
        return values[0];
    }
    let pos = (values.len() - 1) as f64 * p;
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    if lo == hi {
        values[lo]
    } else {
        values[lo] + (values[hi] - values[lo]) * (pos - lo as f64)
    }
}

pub(super) fn pos(
    geo: &GeometryIr,
    name: PropertyKey,
    table: &dyn Table,
    row: usize,
) -> Option<f64> {
    if let Some(mapping) = geo.mappings.iter().find(|m| m.aesthetic == name) {
        let column = &mapping.column.name;
        if let Some(value) = cell_f64(table, column, row) {
            return Some(value);
        }
        return cell_micros(table, column, row).map(|micros| micros as f64);
    }
    geo.settings
        .iter()
        .find(|s| s.name == name)
        .and_then(|s| match s.value {
            SettingValue::Number(n) => Some(n),
            _ => None,
        })
}

pub(super) fn pos_bound(
    geo: &GeometryIr,
    name: PropertyKey,
    axis: &AxisScale,
    table: &dyn Table,
    row: usize,
) -> Option<f64> {
    if let Some(mapping) = geo.mappings.iter().find(|m| m.aesthetic == name) {
        let column = &mapping.column.name;
        if let Some(value) = cell_f64(table, column, row) {
            return axis.map_value_public(value);
        }
        if let Some(micros) = cell_micros(table, column, row) {
            return axis.map_value_public(micros as f64);
        }
        return categorical_bound(axis, column, table, row, bound_is_upper(name));
    }
    geo.settings
        .iter()
        .find(|s| s.name == name)
        .and_then(|s| match s.value {
            SettingValue::Number(n) => axis.map_value_public(n),
            _ => None,
        })
}

fn bound_is_upper(name: PropertyKey) -> bool {
    matches!(name, PropertyKey::Xmax | PropertyKey::Ymax)
}

/// Resolve a segment endpoint property (`x`/`y`/`xend`/`yend`) to a pixel
/// position on `axis`. A column mapping uses the band center for categorical
/// axes; a literal number maps through a continuous/temporal axis (spec §14.19).
pub(super) fn pos_center(
    geo: &GeometryIr,
    name: PropertyKey,
    axis: &AxisScale,
    table: &dyn Table,
    row: usize,
) -> Option<f64> {
    if let Some(mapping) = geo.mappings.iter().find(|m| m.aesthetic == name) {
        return axis.resolve_column(table, &mapping.column.name, row);
    }
    geo.settings
        .iter()
        .find(|s| s.name == name)
        .and_then(|s| match s.value {
            SettingValue::Number(n) => axis.map_value_public(n),
            _ => None,
        })
}

/// Whether the geometry maps any of the given properties to a data column.
pub(super) fn any_mapped(geo: &GeometryIr, names: &[PropertyKey]) -> bool {
    geo.mappings.iter().any(|m| names.contains(&m.aesthetic))
}

pub(crate) fn adjusted_position(
    geo: &GeometryIr,
    space: &ScaledSpace,
    table: &dyn Table,
    row: usize,
    x: f64,
    y: f64,
    allow_jitter: bool,
) -> (f64, f64) {
    if space.is_polar() || space.is_spatial() {
        return pixel_nudge(geo, x, y);
    }
    let mut dx = 0.0;
    let mut dy = 0.0;
    if allow_jitter {
        if let Some((jx, jy)) = setting_pair(geo, PropertyKey::Jitter) {
            dx += space.x.data_delta_px(table, row, jx).unwrap_or(0.0)
                * deterministic_unit(row, 0x9e37_79b9_7f4a_7c15);
            if let Some(axis) = space.y_axis() {
                dy += axis.data_delta_px(table, row, jy).unwrap_or(0.0)
                    * deterministic_unit(row, 0xbf58_476d_1ce4_e5b9);
            }
        }
    }
    if let Some((nx, ny)) = setting_pair(geo, PropertyKey::NudgeData) {
        dx += space.x.data_delta_px(table, row, nx).unwrap_or(0.0);
        if let Some(axis) = space.y_axis() {
            dy += axis.data_delta_px(table, row, ny).unwrap_or(0.0);
        }
    }
    let (x, y) = pixel_nudge(geo, x + dx, y + dy);
    (x, y)
}

fn pixel_nudge(geo: &GeometryIr, x: f64, y: f64) -> (f64, f64) {
    let (dx, dy) = setting_pair(geo, PropertyKey::Nudge).unwrap_or((0.0, 0.0));
    (x + dx, y + dy)
}

fn setting_pair(geo: &GeometryIr, key: PropertyKey) -> Option<(f64, f64)> {
    geo.settings
        .iter()
        .find(|setting| setting.name == key)
        .and_then(|setting| match &setting.value {
            SettingValue::NumberArray(values) => Some((
                values.first().copied().unwrap_or(0.0),
                values.get(1).copied().unwrap_or(0.0),
            )),
            _ => None,
        })
}

pub(super) fn deterministic_unit(row: usize, salt: u64) -> f64 {
    let mut x = (row as u64).wrapping_add(salt);
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    let bits = (x ^ (x >> 31)) >> 11;
    (bits as f64) / 9_007_199_254_740_992.0 - 0.5
}

fn categorical_bound(
    axis: &AxisScale,
    column: &str,
    table: &dyn Table,
    row: usize,
    upper: bool,
) -> Option<f64> {
    match axis {
        AxisScale::Band { col, scale } if col == column => {
            let category = cell_category(table, col, row)?;
            let (start, width) = scale.band(&category)?;
            Some(if upper { start + width } else { start })
        }
        AxisScale::NestedBand {
            outer_col,
            inner_col,
            scale,
        } if column == outer_col || column == inner_col => {
            let outer = cell_category(table, outer_col, row)?;
            let inner = cell_category(table, inner_col, row)?;
            let (start, width) = scale.band(&outer, &inner)?;
            Some(if upper { start + width } else { start })
        }
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn emit_svg_line(
    sink: &mut dyn MarkSink,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    stroke: &str,
    width: f64,
    alpha: f64,
) {
    emit_svg_line_with_dash(sink, x1, y1, x2, y2, stroke, width, alpha, None);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn emit_svg_line_with_dash(
    sink: &mut dyn MarkSink,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    stroke: &str,
    width: f64,
    alpha: f64,
    dash: Option<&str>,
) {
    let dash = Dash::from_setting(dash);
    sink.line(x1, y1, x2, y2, stroke, width, false, Some(alpha), dash);
}

/// Resolve a geometry's stroke into a [`Stroke`] for paint, matching the SVG
/// backend's optional `stroke`/`stroke-width` attributes (spec §16.8).
pub(super) fn stroke_style(spec: &ColorSpec, width: f64, table: &dyn Table, row: usize) -> Stroke {
    if matches!(spec, ColorSpec::None) {
        return Stroke::Omit;
    }
    let Some(color) = spec.resolve(table, row) else {
        return Stroke::Omit;
    };
    Stroke::Solid {
        color,
        width: width.max(0.0),
    }
}

pub(super) fn constant_or(spec: &ColorSpec, default: &str) -> String {
    match spec {
        ColorSpec::Constant(c) => c.clone(),
        _ => default.to_string(),
    }
}

pub(super) fn render_rows(table: &dyn Table, rows: Option<&[usize]>) -> Vec<usize> {
    rows.map(|rows| rows.to_vec())
        .unwrap_or_else(|| (0..table.row_count()).collect())
}

/// An opacity that is omitted from output when fully opaque (matches the SVG
/// backend's conditional `opacity` attribute).
pub(super) fn opacity_when_translucent(alpha: f64) -> Option<f64> {
    (alpha < 1.0).then_some(alpha)
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Key<'a> {
    Missing,
    Bool(bool),
    Integer(i64),
    Number(u64),
    Time(i64),
    Text(&'a str),
}

pub(crate) fn key<'a>(table: &'a dyn Table, col: &str, row: usize) -> Key<'a> {
    use algraf_data::DataValueRef as V;
    match table.value(col, row) {
        Some(V::Bool(v)) => Key::Bool(v),
        Some(V::Int(v)) => Key::Integer(v),
        Some(V::Float(v)) if v.is_finite() => {
            // The sign bit partitions positive and negative values. Flip
            // negative bit patterns to sort them in numeric order.
            let bits = if v == 0. { 0 } else { v.to_bits() };
            Key::Number(if bits >> 63 == 1 {
                !bits
            } else {
                bits ^ (1 << 63)
            })
        }
        Some(V::Temporal(v)) => Key::Time(v.instant.and_utc().timestamp_micros()),
        Some(V::String(v)) => Key::Text(v),
        _ => Key::Missing,
    }
}

pub(crate) fn partitions(
    geo: &GeometryIr,
    table: &dyn Table,
    rows: Vec<usize>,
) -> Vec<(String, Vec<usize>)> {
    let keys = geo
        .traversal
        .groups
        .iter()
        .chain(
            geo.mappings
                .iter()
                .filter(|m| m.aesthetic == PropertyKey::Group)
                .map(|m| &m.column),
        )
        .collect::<Vec<_>>();
    let mut lookup = std::collections::HashMap::new();
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    for row in rows {
        let tuple = keys
            .iter()
            .map(|c| key(table, &c.name, row))
            .collect::<Vec<_>>();
        let slot = *lookup.entry(tuple).or_insert_with(|| {
            let index = groups.len();
            groups.push((index.to_string(), Vec::new()));
            index
        });
        groups[slot].1.push(row);
    }
    for (_, rows) in &mut groups {
        if !geo.traversal.order.is_empty() {
            rows.sort_by_cached_key(|r| {
                geo.traversal
                    .order
                    .iter()
                    .map(|c| key(table, &c.name, *r))
                    .collect::<Vec<_>>()
            });
        }
    }
    groups
}

pub(crate) fn point_end(
    geo: &GeometryIr,
    space: &ScaledSpace,
    table: &dyn Table,
    row: usize,
) -> Option<(f64, f64)> {
    if geo.kind != algraf_semantics::GeometryKind::Point
        || !geo
            .mappings
            .iter()
            .any(|m| m.aesthetic == PropertyKey::Xend)
    {
        return None;
    }
    endpoint(geo, space, table, row, true)
}

/// Project each endpoint in the host projection, or resolve its physical
/// axes separately (including band centers and temporal scales).
pub(super) fn endpoint(
    geo: &GeometryIr,
    space: &ScaledSpace,
    table: &dyn Table,
    row: usize,
    end: bool,
) -> Option<(f64, f64)> {
    let (x, y) = if end {
        (PropertyKey::Xend, PropertyKey::Yend)
    } else {
        (PropertyKey::X, PropertyKey::Y)
    };
    if let Some(projection) = &space.spatial {
        return projection.project_ll(pos(geo, x, table, row)?, pos(geo, y, table, row)?);
    }
    Some((
        pos_center(geo, x, space.x_axis(), table, row)?,
        pos_center(geo, y, space.y_axis()?, table, row)?,
    ))
}
