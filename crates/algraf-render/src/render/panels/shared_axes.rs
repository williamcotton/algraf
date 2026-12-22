//! Shared domains for overlaid Cartesian spaces.

use crate::domains::{train_space_domains, AxisDomainHints};
use crate::helpers::frame_axis;
use crate::render::common::merged_scales;
use crate::render::derived::{active_table, Tables};
use crate::render::spatial::is_spatial_space;
use crate::scale::{numeric_domain, temporal_domain};
use algraf_data::Table;
use algraf_semantics::{AxisSelectorIr, ChartIr, CoordsIr, FrameIr};

/// The unioned numeric/temporal extent of one axis across all non-faceted
/// spaces, used to share position scales across overlaid spaces (spec §17.5).
#[derive(Default)]
pub(super) struct AxisExtent {
    numeric: Option<(f64, f64)>,
    temporal: Option<(i64, i64)>,
    include_zero: bool,
}

impl AxisExtent {
    fn add_numeric(&mut self, min: f64, max: f64) {
        self.numeric = Some(match self.numeric {
            Some((lo, hi)) => (lo.min(min), hi.max(max)),
            None => (min, max),
        });
    }

    fn add_temporal(&mut self, min: i64, max: i64) {
        self.temporal = Some(match self.temporal {
            Some((lo, hi)) => (lo.min(min), hi.max(max)),
            None => (min, max),
        });
    }

    pub(super) fn apply(&self, hints: &mut AxisDomainHints) {
        if let Some((min, max)) = self.numeric {
            hints.merge_numeric_extent(min, max);
        }
        if let Some((min, max)) = self.temporal {
            hints.merge_temporal_extent(min, max);
        }
        // A zero baseline changes domain padding, so it must be shared too or
        // overlaid spaces train domains that differ by the padding amount.
        if self.include_zero {
            hints.merge_include_zero();
        }
    }

    fn add_hints(&mut self, hints: &AxisDomainHints) {
        if let Some((min, max)) = hints.numeric_extent() {
            self.add_numeric(min, max);
        }
        if let Some((min, max)) = hints.temporal_extent() {
            self.add_temporal(min, max);
        }
        self.include_zero |= hints.includes_zero();
    }
}

/// Train each overlaid space once. A single set of hints describes both axes.
pub(super) fn train(
    ir: &ChartIr,
    primary: &dyn Table,
    derived: &Tables,
) -> (AxisExtent, AxisExtent) {
    let (mut x, mut y) = (AxisExtent::default(), AxisExtent::default());
    for space in &ir.spaces {
        // Faceted spaces lay out in their own panels, so they do not share an
        // axis with the main overlaid spaces.
        if space.frame.facet().is_some()
            || matches!(space.coords, CoordsIr::Polar { .. })
            || is_spatial_space(space)
        {
            continue;
        }
        let table = active_table(&space.data, primary, derived);
        for (axis, extent) in [(AxisSelectorIr::X, &mut x), (AxisSelectorIr::Y, &mut y)] {
            if let Some(axis_frame) = frame_axis(&space.frame, axis) {
                accumulate_axis_extent(axis_frame, table, extent);
            }
        }
        let space_scales = merged_scales(&ir.scales, &space.scales);
        let hints = train_space_domains(&space.frame, table, space.geometries(), &space_scales);
        x.add_hints(&hints.x);
        y.add_hints(&hints.y);
    }
    (x, y)
}

/// Accumulate the numeric/temporal extent of an axis frame's backing columns.
fn accumulate_axis_extent(frame: &FrameIr, table: &dyn Table, extent: &mut AxisExtent) {
    match frame {
        FrameIr::Vector(col) => match col.dtype {
            algraf_data::DataType::Integer | algraf_data::DataType::Float => {
                if let Some((min, max)) = numeric_domain(table, &col.name) {
                    extent.add_numeric(min, max);
                }
            }
            algraf_data::DataType::Temporal => {
                if let Some((min, max, _)) = temporal_domain(table, &col.name) {
                    extent.add_temporal(min, max);
                }
            }
            _ => {}
        },
        FrameIr::Union(members) => {
            for member in members {
                accumulate_axis_extent(member, table, extent);
            }
        }
        _ => {}
    }
}
