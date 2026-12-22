//! Evaluate one transform against tables already resolved by the scheduler.
//! Both rendering and partition explanations enter through this dispatch.

use super::TraceRequest;
use crate::render::partition::partition;
use crate::stats;
use crate::stats::bin::BinGrid;
use algraf_core::Diagnostic;
use algraf_data::{DataFrame, Table};
use algraf_semantics::DeriveIr;
use algraf_semantics::{
    BinClosedIr, BinIntervalIr, FrameIr, IntervalOrientationIr, LevelSpecIr, SmoothMethodIr,
    StatOptionsIr, StepDirectionIr, SummaryReducerIr,
};
use std::collections::HashMap;

/// Translate IR smooth options into renderer [`stats::SmoothOptions`], applying
/// the loess-span default (spec §15.x).
fn smooth_options(method: SmoothMethodIr, span: Option<f64>, se: bool) -> stats::SmoothOptions {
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

pub(super) fn evaluate(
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
                bins: stats::counts::bins(*bins),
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
                            bins: stats::counts::bins(*bins),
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
                            bins: stats::counts::bins(*bins),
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
                            bins: stats::counts::summary_grid(*bins),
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
                            bins: stats::GridSize::square(stats::counts::bins(*bins)),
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
                            grid: stats::counts::density_grid(*grid),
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
                            grid: stats::counts::density_grid(*grid),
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
                            grid: stats::counts::density_grid(*grid),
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
                            bins: stats::counts::bins(*bins),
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
                grid_points: stats::counts::density_samples(*grid_points),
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

fn render_level_spec(levels: &LevelSpecIr) -> stats::LevelSpec {
    match levels {
        LevelSpecIr::Count(count) => stats::LevelSpec::Count(stats::counts::levels(*count)),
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
