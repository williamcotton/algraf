//! Derived-table execution: the data side of the render planning boundary
//! (spec §15, §24.6).
//!
//! This is where statistical transforms consume loaded data. [`compute_derived`]
//! runs each `Derive`/named-table stat once, eagerly, against an input resolved
//! through the [`Table`] trait, and materializes the result into an owned
//! [`DataFrame`]. Those frames are keyed by name and later resolved by
//! [`active_table`] when a space references them. All execution happens during
//! planning; nothing here writes output, and stats read only through [`Table`],
//! never through concrete dataframe internals.

use std::collections::HashMap;

use algraf_data::{DataFrame, Table};
use algraf_semantics::{
    BinClosedIr, BinIntervalIr, ChartIr, FrameIr, GridBinsIr, IntervalOrientationIr, LevelSpecIr,
    SmoothMethodIr, SpaceDataRef, StatOptionsIr, StepDirectionIr, SummaryReducerIr,
};

use super::glyph_plan::{render_rows, GlyphMatchIndex, RowContext};
use super::partition::{partition, CellTrace};
use super::row_table::RowSubsetTable;
use crate::stats;
use crate::stats::bin::BinGrid;
use algraf_core::{codes, Diagnostic};
use algraf_semantics::{DeriveIr, GlyphScalePolicyIr, SpaceIr, SpaceLayerIr, StatScopeIr};

/// Translate IR smooth options into renderer [`stats::SmoothOptions`], applying
/// the loess-span default (spec §15.x).
pub(super) fn smooth_options(
    method: SmoothMethodIr,
    span: Option<f64>,
    se: bool,
) -> stats::SmoothOptions {
    let defaults = stats::SmoothOptions::default();
    stats::SmoothOptions {
        method: match method {
            SmoothMethodIr::Lm => stats::SmoothMethod::Lm,
            SmoothMethodIr::Loess => stats::SmoothMethod::Loess,
        },
        span: span.unwrap_or(defaults.span),
        se,
        ..defaults
    }
}

/// Results retain an address in the input partition without exposing extra
/// columns to a mark (a child key may itself be called `count`).
#[derive(Default)]
struct Partitioned {
    frames: Vec<DataFrame>,
    facet: Option<String>,
    labels: Vec<String>,
    membership: Option<DataFrame>,
    addresses: Vec<(usize, usize)>,
    outputs: HashMap<usize, std::ops::Range<usize>>,
}

impl Table for Partitioned {
    fn schema(&self) -> &[algraf_data::ColumnDef] {
        self.frames.first().map_or(&[], |f| f.schema())
    }
    fn row_count(&self) -> usize {
        self.addresses.len()
    }
    fn value(&self, name: &str, row: usize) -> Option<algraf_data::DataValueRef<'_>> {
        let &(partition, offset) = self.addresses.get(row)?;
        if self.facet.as_deref() == Some(name) {
            return Some(algraf_data::DataValueRef::String(&self.labels[partition]));
        }
        // A stat output can reuse a source name. The computed column
        // has precedence for positional mappings such as count.
        self.frames[partition]
            .value(name, offset)
            .or_else(|| self.membership.as_ref()?.value(name, partition))
    }
    fn column(&self, _: &str) -> Option<algraf_data::ColumnView<'_>> {
        None
    }
}

pub(super) struct Tables {
    frames: HashMap<String, DataFrame>,
    scoped: HashMap<String, Partitioned>,
    origins: HashMap<String, Vec<usize>>,
    empty: DataFrame,
}

impl Tables {
    pub(super) fn selection(&self, data: &SpaceDataRef, input: &[usize]) -> Option<Vec<usize>> {
        let SpaceDataRef::Derived(name) = data else {
            return None;
        };
        if let Some(origins) = self.origins.get(name) {
            let selected = input
                .iter()
                .copied()
                .collect::<std::collections::HashSet<_>>();
            return Some(
                origins
                    .iter()
                    .enumerate()
                    .filter_map(|(i, row)| selected.contains(row).then_some(i))
                    .collect(),
            );
        }
        let table = self.scoped.get(name)?;
        if table.outputs.is_empty() {
            return None;
        }
        // Each disjoint match set stores its range against its first source
        // row. Both an individual match and the sorted union contain it.
        Some(
            input
                .iter()
                .filter_map(|r| table.outputs.get(r).cloned())
                .flatten()
                .collect(),
        )
    }
}

pub(super) fn active_table<'t>(
    data: &SpaceDataRef,
    primary: &'t dyn Table,
    derived: &'t Tables,
) -> &'t dyn Table {
    match data {
        SpaceDataRef::Primary => primary,
        SpaceDataRef::Derived(name) | SpaceDataRef::Table(name) => {
            if let Some(table) = derived.scoped.get(name) {
                table
            } else {
                derived.frames.get(name).unwrap_or(&derived.empty)
            }
        }
    }
}

type Partitions = HashMap<String, std::collections::BTreeMap<usize, Vec<usize>>>;

/// Resolve exactly the same matches as layout, including outer references.
/// A repeated host does not weight a sample twice in a shared grid.
fn discover<'a>(
    space: &'a SpaceIr,
    primary: &'a dyn Table,
    tables: &'a Tables,
    rows: Option<&[usize]>,
    ancestors: &[RowContext<'a>],
    work: &mut Partitions,
) {
    let host = active_table(&space.data, primary, tables);
    for layer in &space.layers {
        let SpaceLayerIr::Glyph(glyph) = layer else {
            continue;
        };
        let child = active_table(&glyph.data, primary, tables);
        let index = GlyphMatchIndex::build(glyph, child);
        for row in render_rows(host, rows) {
            let matched = index.matched_rows(glyph, child, host, row, ancestors);
            let Some(&first) = matched.first() else {
                continue;
            };
            let mut context = vec![RowContext { table: host, row }];
            context.extend_from_slice(ancestors);
            for sub in &glyph.child_spaces {
                if let SpaceDataRef::Derived(name) = &sub.data {
                    if let Some(groups) = work.get_mut(name) {
                        groups.entry(first).or_insert_with(|| matched.clone());
                    }
                }
                if sub
                    .layers
                    .iter()
                    .any(|l| matches!(l, SpaceLayerIr::Glyph(_)))
                {
                    discover(
                        sub,
                        primary,
                        tables,
                        (sub.data == glyph.data).then_some(&matched),
                        &context,
                        work,
                    );
                }
            }
        }
    }
}

pub(super) fn compute_derived(
    ir: &ChartIr,
    primary: &dyn Table,
    named_tables: &HashMap<String, DataFrame>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Tables {
    compute_tables(ir, primary, named_tables, diagnostics, None)
}

struct TraceRequest<'a> {
    cell: Option<(&'a str, usize)>,
    output: std::collections::BTreeMap<String, Vec<CellTrace>>,
}

/// Evaluate chart-scoped derives with allocation evidence enabled. This
/// follows the same dependency order and data bindings as rendering.
pub fn partition_traces(
    ir: &ChartIr,
    primary: &dyn Table,
    named_tables: &HashMap<String, DataFrame>,
    cell: Option<(&str, usize)>,
    diagnostics: &mut Vec<Diagnostic>,
) -> std::collections::BTreeMap<String, Vec<CellTrace>> {
    let mut traces = TraceRequest {
        cell,
        output: Default::default(),
    };
    if ir
        .derived_tables
        .iter()
        .any(|d| matches!(d.stat.options, StatOptionsIr::Partition { .. }))
    {
        compute_tables(ir, primary, named_tables, diagnostics, Some(&mut traces));
    }
    traces.output
}

fn compute_tables(
    ir: &ChartIr,
    primary: &dyn Table,
    named_tables: &HashMap<String, DataFrame>,
    diagnostics: &mut Vec<Diagnostic>,
    mut traces: Option<&mut TraceRequest<'_>>,
) -> Tables {
    let mut tables = Tables {
        origins: HashMap::new(),
        frames: named_tables.clone(),
        scoped: HashMap::new(),
        empty: DataFrame::new(vec![], vec![]),
    };
    for decl in &ir.tables {
        if !named_tables.contains_key(&decl.name) {
            diagnostics.push(Diagnostic::error(
                codes::R0006,
                format!("missing table `{}`", decl.name),
                decl.span,
            ));
        }
    }
    let mut work = Partitions::new();
    for chart_phase in [true, false] {
        if !chart_phase && traces.is_some() {
            return tables;
        }
        if !chart_phase {
            for plan in &ir.observations {
                let source = active_table(&plan.source, primary, &tables);
                let (frame, origins) = super::observations::expand(plan, source, diagnostics);
                tables.origins.insert(plan.name.clone(), origins);
                tables.frames.insert(plan.name.clone(), frame);
            }
        }
        for d in ir
            .derived_tables
            .iter()
            .filter(|d| (d.scope == StatScopeIr::Chart) == chart_phase)
        {
            if matches!(d.scope, StatScopeIr::Glyph { .. }) {
                work.entry(d.name.clone()).or_default();
                continue;
            }
            if d.panel.is_some() || !d.groups.is_empty() {
                continue;
            }
            let source = active_table(&d.data, primary, &tables);
            if let Some(frame) = evaluate(
                d,
                source,
                &mut BinGrid::new(source),
                &tables.frames,
                diagnostics,
                traces.as_deref_mut(),
            ) {
                tables.frames.insert(d.name.clone(), frame);
            } else {
                diagnostics.push(Diagnostic::error(
                    codes::R0006,
                    format!("missing result for `{}`", d.name),
                    d.span,
                ));
            }
        }
    }
    if !work.is_empty() {
        for space in &ir.spaces {
            discover(space, primary, &tables, None, &[], &mut work);
        }
    }
    for d in &ir.derived_tables {
        let source = active_table(&d.data, primary, &tables);
        let (shared_scale, projected) = match &d.scope {
            StatScopeIr::Glyph { scales, .. } => (
                *scales == GlyphScalePolicyIr::Shared,
                work[&d.name]
                    .iter()
                    .map(|(&key, rows)| {
                        (
                            Some(key),
                            tables
                                .selection(&d.data, rows)
                                .unwrap_or_else(|| rows.clone()),
                        )
                    })
                    .collect::<Vec<_>>(),
            ),
            _ if d.panel.is_some() || !d.groups.is_empty() => {
                (true, vec![(None, (0..source.row_count()).collect())])
            }
            _ => continue,
        };
        let groups = &projected;
        let pooled = groups
            .iter()
            .flat_map(|(_, v)| v)
            .copied()
            .collect::<Vec<_>>();
        let shared = RowSubsetTable::new(source, &pooled);
        let mut shared_grid = BinGrid::new(&shared);
        let mut result = Partitioned::default();
        let mut representatives = Vec::new();
        result.facet = d.panel.as_ref().map(|c| c.name.clone());
        for (first, rows) in groups {
            let start = result.row_count();
            let mut parts = Vec::<Vec<usize>>::new();
            if d.panel.is_none() && d.groups.is_empty() {
                parts.push(rows.clone());
            } else {
                let mut lookup = HashMap::new();
                for &r in rows {
                    let tuple = d
                        .panel
                        .iter()
                        .chain(&d.groups)
                        .map(|c| crate::geom::partition_key(source, &c.name, r))
                        .collect::<Vec<_>>();
                    let slot = *lookup.entry(tuple).or_insert_with(|| {
                        parts.push(vec![]);
                        parts.len() - 1
                    });
                    parts[slot].push(r);
                }
            }
            for selection in parts {
                let label = d
                    .panel
                    .as_ref()
                    .and_then(|key| crate::scale::cell_category(source, &key.name, selection[0]))
                    .unwrap_or_else(|| "∅".into());
                let local = RowSubsetTable::new(source, &selection);
                let output = if shared_scale {
                    evaluate(
                        d,
                        &local,
                        &mut shared_grid,
                        &tables.frames,
                        diagnostics,
                        None,
                    )
                } else {
                    evaluate(
                        d,
                        &local,
                        &mut BinGrid::new(&local),
                        &tables.frames,
                        diagnostics,
                        None,
                    )
                };
                if let Some(frame) = output {
                    result
                        .addresses
                        .extend((0..frame.row_count()).map(|i| (result.frames.len(), i)));
                    if !d.groups.is_empty() {
                        representatives.push(selection[0]);
                    }
                    result.labels.push(label);
                    result.frames.push(frame);
                } else {
                    diagnostics.push(Diagnostic::error(
                        codes::R0006,
                        format!("missing result for `{}`", d.name),
                        d.span,
                    ));
                }
            }
            if let Some(first) = first {
                result.outputs.insert(*first, start..result.row_count());
            }
        }
        if !d.groups.is_empty() {
            let schema = d
                .groups
                .iter()
                .map(|g| algraf_data::ColumnDef {
                    name: g.name.clone(),
                    dtype: g.dtype,
                    nullable: true,
                    examples: vec![],
                })
                .collect();
            let columns = d
                .groups
                .iter()
                .map(|g| {
                    super::observations::gather(
                        g.dtype,
                        representatives
                            .iter()
                            .map(|&row| source.value(&g.name, row)),
                    )
                })
                .collect();
            result.membership = Some(DataFrame::new(schema, columns));
        }
        tables.scoped.insert(d.name.clone(), result);
    }
    tables
}

fn evaluate(
    d: &DeriveIr,
    source: &dyn Table,
    grid: &mut BinGrid<'_>,
    derived: &HashMap<String, DataFrame>,
    diagnostics: &mut Vec<Diagnostic>,
    traces: Option<&mut TraceRequest<'_>>,
) -> Option<DataFrame> {
    match &d.stat.options {
        StatOptionsIr::Bin {
            bins,
            bin_width,
            boundary,
            closed,
            interval,
        } => {
            let options = stats::BinOptions {
                bins: bins_or_default(*bins),
                bin_width: bin_width.filter(|n| *n > 0.0),
                boundary: *boundary,
                closed: match closed {
                    BinClosedIr::Left => stats::BinClosed::Left,
                    BinClosedIr::Right => stats::BinClosed::Right,
                },
                interval: interval.map(render_bin_interval),
            };
            match &d.stat.input {
                FrameIr::Vector(col) => Some(stats::bin::bin_with_options_on(
                    grid, source, &col.name, options,
                )),
                // A grouped histogram desugars to a two-column Bin input
                // `(value, group)`, producing pre-stacked per-group bins
                // (spec §15.6).
                FrameIr::Cartesian(cols) => {
                    if let (Some(FrameIr::Vector(value)), Some(FrameIr::Vector(group))) =
                        (cols.first(), cols.get(1))
                    {
                        Some(stats::bin::bin_grouped_on(
                            grid,
                            source,
                            &value.name,
                            &group.name,
                            options,
                        ))
                    } else {
                        None
                    }
                }
                _ => None,
            }
        }
        StatOptionsIr::Bin2D { bins } => {
            if let FrameIr::Cartesian(cols) = &d.stat.input {
                if let (Some(FrameIr::Vector(x)), Some(FrameIr::Vector(y))) =
                    (cols.first(), cols.get(1))
                {
                    Some(stats::bin::bin2d_on(
                        grid,
                        source,
                        &x.name,
                        &y.name,
                        stats::Bin2DOptions {
                            bins: bins_or_default(*bins),
                        },
                    ))
                } else {
                    None
                }
            } else {
                None
            }
        }
        StatOptionsIr::HexBin { bins } => {
            if let FrameIr::Cartesian(cols) = &d.stat.input {
                if let (Some(FrameIr::Vector(x)), Some(FrameIr::Vector(y))) =
                    (cols.first(), cols.get(1))
                {
                    Some(stats::hexbin_frame(
                        source,
                        &x.name,
                        &y.name,
                        stats::Bin2DOptions {
                            bins: bins_or_default(*bins),
                        },
                    ))
                } else {
                    None
                }
            } else {
                None
            }
        }
        StatOptionsIr::Summary2D { bins, reducer } => {
            if let FrameIr::Cartesian(cols) = &d.stat.input {
                if let (
                    Some(FrameIr::Vector(x)),
                    Some(FrameIr::Vector(y)),
                    Some(FrameIr::Vector(z)),
                ) = (cols.first(), cols.get(1), cols.get(2))
                {
                    Some(stats::summary2d(
                        source,
                        &x.name,
                        &y.name,
                        &z.name,
                        stats::Summary2DOptions {
                            bins: render_grid_size(*bins, 30),
                            reducer: render_summary_reducer(*reducer),
                        },
                    ))
                } else {
                    None
                }
            } else {
                None
            }
        }
        StatOptionsIr::SummaryHex { bins, reducer } => {
            if let FrameIr::Cartesian(cols) = &d.stat.input {
                if let (
                    Some(FrameIr::Vector(x)),
                    Some(FrameIr::Vector(y)),
                    Some(FrameIr::Vector(z)),
                ) = (cols.first(), cols.get(1), cols.get(2))
                {
                    Some(stats::summaryhex(
                        source,
                        &x.name,
                        &y.name,
                        &z.name,
                        stats::Summary2DOptions {
                            bins: stats::GridSize::square(bins_or_default(*bins)),
                            reducer: render_summary_reducer(*reducer),
                        },
                    ))
                } else {
                    None
                }
            } else {
                None
            }
        }
        StatOptionsIr::ContourLines { levels } => {
            if let FrameIr::Cartesian(cols) = &d.stat.input {
                if let (
                    Some(FrameIr::Vector(x)),
                    Some(FrameIr::Vector(y)),
                    Some(FrameIr::Vector(z)),
                ) = (cols.first(), cols.get(1), cols.get(2))
                {
                    Some(stats::contour_lines(
                        source,
                        &x.name,
                        &y.name,
                        &z.name,
                        stats::ContourOptions {
                            levels: render_level_spec(levels),
                        },
                    ))
                } else {
                    None
                }
            } else {
                None
            }
        }
        StatOptionsIr::ContourBands { levels } => {
            if let FrameIr::Cartesian(cols) = &d.stat.input {
                if let (
                    Some(FrameIr::Vector(x)),
                    Some(FrameIr::Vector(y)),
                    Some(FrameIr::Vector(z)),
                ) = (cols.first(), cols.get(1), cols.get(2))
                {
                    Some(stats::contour_bands(
                        source,
                        &x.name,
                        &y.name,
                        &z.name,
                        stats::ContourOptions {
                            levels: render_level_spec(levels),
                        },
                    ))
                } else {
                    None
                }
            } else {
                None
            }
        }
        StatOptionsIr::Density2D { bandwidth, grid } => {
            if let FrameIr::Cartesian(cols) = &d.stat.input {
                if let (Some(FrameIr::Vector(x)), Some(FrameIr::Vector(y))) =
                    (cols.first(), cols.get(1))
                {
                    Some(stats::density2d(
                        source,
                        &x.name,
                        &y.name,
                        stats::Density2DOptions {
                            bandwidth: *bandwidth,
                            grid: render_grid_size(*grid, 64),
                        },
                    ))
                } else {
                    None
                }
            } else {
                None
            }
        }
        StatOptionsIr::Density2DContours {
            bandwidth,
            grid,
            levels,
        } => {
            if let FrameIr::Cartesian(cols) = &d.stat.input {
                if let (Some(FrameIr::Vector(x)), Some(FrameIr::Vector(y))) =
                    (cols.first(), cols.get(1))
                {
                    Some(stats::density2d_contours(
                        source,
                        &x.name,
                        &y.name,
                        stats::Density2DOptions {
                            bandwidth: *bandwidth,
                            grid: render_grid_size(*grid, 64),
                        },
                        stats::ContourOptions {
                            levels: render_level_spec(levels),
                        },
                    ))
                } else {
                    None
                }
            } else {
                None
            }
        }
        StatOptionsIr::Density2DBands {
            bandwidth,
            grid,
            levels,
        } => {
            if let FrameIr::Cartesian(cols) = &d.stat.input {
                if let (Some(FrameIr::Vector(x)), Some(FrameIr::Vector(y))) =
                    (cols.first(), cols.get(1))
                {
                    Some(stats::density2d_bands(
                        source,
                        &x.name,
                        &y.name,
                        stats::Density2DOptions {
                            bandwidth: *bandwidth,
                            grid: render_grid_size(*grid, 64),
                        },
                        stats::ContourOptions {
                            levels: render_level_spec(levels),
                        },
                    ))
                } else {
                    None
                }
            } else {
                None
            }
        }
        StatOptionsIr::Partition { steps } => {
            let selected = traces.filter(|t| t.cell.map_or(true, |(name, _)| name == d.name));
            let row = selected.as_ref().and_then(|t| t.cell.map(|(_, row)| row));
            let trace = selected.map(|t| t.output.entry(d.name.clone()).or_default());
            Some(partition(source, steps, trace, row, diagnostics))
        }
        StatOptionsIr::Distinct => {
            let columns = frame_columns(&d.stat.input);
            if columns.is_empty() {
                None
            } else {
                Some(stats::distinct(source, &columns))
            }
        }
        StatOptionsIr::Ecdf => {
            if let FrameIr::Vector(col) = &d.stat.input {
                Some(stats::ecdf(source, &col.name))
            } else {
                None
            }
        }
        StatOptionsIr::Qq { reference, .. } => {
            if let FrameIr::Vector(col) = &d.stat.input {
                Some(stats::qq(
                    source,
                    &col.name,
                    stats::QqOptions {
                        reference: *reference,
                    },
                ))
            } else {
                None
            }
        }
        StatOptionsIr::Summary { by, reducer } => {
            if let FrameIr::Vector(value) = &d.stat.input {
                let by: Vec<&str> = by.iter().map(|column| column.name.as_str()).collect();
                Some(stats::summary(
                    source,
                    &value.name,
                    &by,
                    render_summary_reducer(*reducer),
                ))
            } else {
                None
            }
        }
        StatOptionsIr::SummaryBin {
            by,
            bins,
            bin_width,
            boundary,
            closed,
            reducer,
        } => {
            if let FrameIr::Cartesian(cols) = &d.stat.input {
                if let (Some(FrameIr::Vector(x)), Some(FrameIr::Vector(value))) =
                    (cols.first(), cols.get(1))
                {
                    let by: Vec<&str> = by.iter().map(|column| column.name.as_str()).collect();
                    Some(stats::summary_bin(
                        source,
                        &x.name,
                        &value.name,
                        &by,
                        stats::BinOptions {
                            bins: bins_or_default(*bins),
                            bin_width: bin_width.filter(|n| *n > 0.0),
                            boundary: *boundary,
                            closed: match closed {
                                BinClosedIr::Left => stats::BinClosed::Left,
                                BinClosedIr::Right => stats::BinClosed::Right,
                            },
                            interval: None,
                        },
                        render_summary_reducer(*reducer),
                    ))
                } else {
                    None
                }
            } else {
                None
            }
        }
        StatOptionsIr::Cut {
            breaks,
            labels,
            output,
        } => {
            if let FrameIr::Vector(col) = &d.stat.input {
                Some(stats::cut(
                    source,
                    &col.name,
                    breaks,
                    labels.as_deref(),
                    output,
                ))
            } else {
                None
            }
        }
        StatOptionsIr::Count => {
            let mut group_cols: Vec<&str> = Vec::new();
            match &d.stat.input {
                FrameIr::Vector(col) => group_cols.push(&col.name),
                FrameIr::Nested { outer, inner } => {
                    if let (FrameIr::Vector(o), FrameIr::Vector(i)) =
                        (outer.as_ref(), inner.as_ref())
                    {
                        group_cols.push(&o.name);
                        group_cols.push(&i.name);
                    }
                }
                _ => {}
            }
            if group_cols.is_empty() {
                None
            } else {
                Some(stats::count_by(source, &group_cols))
            }
        }
        StatOptionsIr::Density {
            bandwidth,
            grid_points,
        } => {
            let options = stats::DensityOptions {
                bandwidth: bandwidth.filter(|n| *n > 0.0),
                grid_points: grid_points
                    .filter(|n| *n >= 2.0)
                    .map(|n| n.round() as usize)
                    .unwrap_or(256),
            };
            match &d.stat.input {
                FrameIr::Vector(col) => Some(stats::density(source, &col.name, options)),
                _ => None,
            }
        }
        StatOptionsIr::Smooth { method, span, se } => {
            if let FrameIr::Cartesian(cols) = &d.stat.input {
                if let (Some(FrameIr::Vector(x)), Some(FrameIr::Vector(y))) =
                    (cols.first(), cols.get(1))
                {
                    let options = smooth_options(*method, *span, *se);
                    Some(stats::smooth(source, &x.name, &y.name, options))
                } else {
                    None
                }
            } else {
                None
            }
        }
        StatOptionsIr::StepVertices { direction } => {
            if let FrameIr::Cartesian(cols) = &d.stat.input {
                if let (Some(FrameIr::Vector(x)), Some(FrameIr::Vector(y))) =
                    (cols.first(), cols.get(1))
                {
                    Some(stats::step_vertices(
                        source,
                        &x.name,
                        &y.name,
                        stats::StepVerticesOptions {
                            direction: match direction {
                                StepDirectionIr::Hv => stats::StepDirection::Hv,
                                StepDirectionIr::Vh => stats::StepDirection::Vh,
                            },
                        },
                    ))
                } else {
                    None
                }
            } else {
                None
            }
        }
        StatOptionsIr::VectorEndpoints { length_scale } => {
            if let FrameIr::Cartesian(cols) = &d.stat.input {
                if let (
                    Some(FrameIr::Vector(x)),
                    Some(FrameIr::Vector(y)),
                    Some(FrameIr::Vector(angle)),
                    Some(FrameIr::Vector(length)),
                ) = (cols.first(), cols.get(1), cols.get(2), cols.get(3))
                {
                    Some(stats::vector_endpoints(
                        source,
                        &x.name,
                        &y.name,
                        &angle.name,
                        &length.name,
                        stats::VectorEndpointsOptions {
                            length_scale: length_scale.unwrap_or(1.0),
                        },
                    ))
                } else {
                    None
                }
            } else {
                None
            }
        }
        StatOptionsIr::JitterPoints { width, height } => {
            if let FrameIr::Cartesian(cols) = &d.stat.input {
                if let (Some(FrameIr::Vector(x)), Some(FrameIr::Vector(y))) =
                    (cols.first(), cols.get(1))
                {
                    Some(stats::jitter_points(
                        source,
                        &x.name,
                        &y.name,
                        stats::JitterPointsOptions {
                            width: *width,
                            height: *height,
                        },
                    ))
                } else {
                    None
                }
            } else {
                None
            }
        }
        StatOptionsIr::CurveSample { curvature, points } => {
            if let FrameIr::Cartesian(cols) = &d.stat.input {
                if let (
                    Some(FrameIr::Vector(x0)),
                    Some(FrameIr::Vector(y0)),
                    Some(FrameIr::Vector(x1)),
                    Some(FrameIr::Vector(y1)),
                ) = (cols.first(), cols.get(1), cols.get(2), cols.get(3))
                {
                    Some(stats::curve_sample(
                        source,
                        &x0.name,
                        &y0.name,
                        &x1.name,
                        &y1.name,
                        stats::CurveSampleOptions {
                            curvature: *curvature,
                            points: *points,
                        },
                    ))
                } else {
                    None
                }
            } else {
                None
            }
        }
        StatOptionsIr::IntervalSegments {
            orientation,
            cap_width,
        } => {
            if let FrameIr::Cartesian(cols) = &d.stat.input {
                if let (
                    Some(FrameIr::Vector(position)),
                    Some(FrameIr::Vector(lower)),
                    Some(FrameIr::Vector(upper)),
                ) = (cols.first(), cols.get(1), cols.get(2))
                {
                    Some(stats::interval_segments(
                        source,
                        &position.name,
                        &lower.name,
                        &upper.name,
                        stats::IntervalSegmentsOptions {
                            orientation: render_interval_orientation(*orientation),
                            cap_width: *cap_width,
                        },
                    ))
                } else {
                    None
                }
            } else {
                None
            }
        }
        StatOptionsIr::IntervalRects { orientation, width } => {
            if let FrameIr::Cartesian(cols) = &d.stat.input {
                if let (
                    Some(FrameIr::Vector(position)),
                    Some(FrameIr::Vector(lower)),
                    Some(FrameIr::Vector(upper)),
                ) = (cols.first(), cols.get(1), cols.get(2))
                {
                    Some(stats::interval_rects(
                        source,
                        &position.name,
                        &lower.name,
                        &upper.name,
                        stats::IntervalWidthOptions {
                            orientation: render_interval_orientation(*orientation),
                            width: *width,
                        },
                    ))
                } else {
                    None
                }
            } else {
                None
            }
        }
        StatOptionsIr::IntervalMiddles { orientation, width } => {
            if let FrameIr::Cartesian(cols) = &d.stat.input {
                if let (Some(FrameIr::Vector(position)), Some(FrameIr::Vector(middle))) =
                    (cols.first(), cols.get(1))
                {
                    Some(stats::interval_middles(
                        source,
                        &position.name,
                        &middle.name,
                        stats::IntervalWidthOptions {
                            orientation: render_interval_orientation(*orientation),
                            width: *width,
                        },
                    ))
                } else {
                    None
                }
            } else {
                None
            }
        }
        StatOptionsIr::Centroid => {
            if let FrameIr::Vector(col) = &d.stat.input {
                Some(crate::geo_stats::centroid(source, &col.name))
            } else {
                None
            }
        }
        StatOptionsIr::Simplify { tolerance } => {
            if let FrameIr::Vector(col) = &d.stat.input {
                // Default tolerance: a small fraction of a degree, fine
                // enough to keep shapes recognizable (spec §15.13).
                let tol = tolerance.filter(|t| *t >= 0.0).unwrap_or(0.01);
                Some(crate::geo_stats::simplify(source, &col.name, tol))
            } else {
                None
            }
        }
        StatOptionsIr::SpatialJoin { table, .. } => {
            if let FrameIr::Vector(col) = &d.stat.input {
                // The polygon table is a chart-scoped named table, so it
                // is already materialized in `derived` (spec §15.14).
                derived.get(table).map(|polygon| {
                    crate::geo_stats::spatial_join_within(source, &col.name, polygon)
                })
            } else {
                None
            }
        }
    }
}

fn render_interval_orientation(orientation: IntervalOrientationIr) -> stats::IntervalOrientation {
    match orientation {
        IntervalOrientationIr::Vertical => stats::IntervalOrientation::Vertical,
        IntervalOrientationIr::Horizontal => stats::IntervalOrientation::Horizontal,
    }
}

fn render_bin_interval(interval: BinIntervalIr) -> stats::BinInterval {
    match interval {
        BinIntervalIr::Minute => stats::BinInterval::Minute,
        BinIntervalIr::Hour => stats::BinInterval::Hour,
        BinIntervalIr::Day => stats::BinInterval::Day,
        BinIntervalIr::Week => stats::BinInterval::Week,
        BinIntervalIr::Month => stats::BinInterval::Month,
        BinIntervalIr::Quarter => stats::BinInterval::Quarter,
        BinIntervalIr::Year => stats::BinInterval::Year,
    }
}

fn render_grid_size(grid: GridBinsIr, default: usize) -> stats::GridSize {
    let x = grid
        .x
        .filter(|n| *n >= 1.0)
        .map(|n| n.round() as usize)
        .unwrap_or(default);
    let y = grid
        .y
        .filter(|n| *n >= 1.0)
        .map(|n| n.round() as usize)
        .unwrap_or(default);
    stats::GridSize { x, y }
}

fn render_level_spec(levels: &LevelSpecIr) -> stats::LevelSpec {
    match levels {
        LevelSpecIr::Count(count) => {
            stats::LevelSpec::Count(count.filter(|n| *n >= 1.0).map(|n| n.round() as usize))
        }
        LevelSpecIr::Values(values) => stats::LevelSpec::Values(values.clone()),
    }
}

fn render_summary_reducer(reducer: SummaryReducerIr) -> stats::SummaryReducer {
    match reducer {
        SummaryReducerIr::Count => stats::SummaryReducer::Count,
        SummaryReducerIr::Mean => stats::SummaryReducer::Mean,
        SummaryReducerIr::Min => stats::SummaryReducer::Min,
        SummaryReducerIr::Max => stats::SummaryReducer::Max,
        SummaryReducerIr::Sum => stats::SummaryReducer::Sum,
        SummaryReducerIr::Median => stats::SummaryReducer::Median,
        SummaryReducerIr::MeanSe => stats::SummaryReducer::MeanSe,
    }
}

fn frame_columns(frame: &FrameIr) -> Vec<&str> {
    match frame {
        FrameIr::Vector(column) => vec![column.name.as_str()],
        FrameIr::Cartesian(parts) | FrameIr::Union(parts) => parts
            .iter()
            .filter_map(|part| match part {
                FrameIr::Vector(column) => Some(column.name.as_str()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// Resolve a `bins` option to a positive integer, falling back to the default
/// of 30 when unset or out of range (spec §15.x).
fn bins_or_default(bins: Option<f64>) -> usize {
    bins.filter(|n| *n >= 1.0)
        .map(|n| n.round() as usize)
        .unwrap_or(30)
}
