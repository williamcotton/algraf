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

mod evaluation;

use std::collections::HashMap;

use algraf_data::{DataFrame, Table};
use algraf_semantics::{ChartIr, SpaceDataRef, StatOptionsIr};
use evaluation::evaluate;

use super::glyph_plan::{render_rows, GlyphMatchIndex, RowContext};
use super::partition::CellTrace;
use super::row_table::RowSubsetTable;
use crate::stats::bin::BinGrid;
use algraf_core::{codes, Diagnostic};
use algraf_semantics::{GlyphScalePolicyIr, SpaceIr, SpaceLayerIr, StatScopeIr};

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
