use algraf_data::{Column, ColumnDef, ColumnView, DataFrame, DataType, DateTimeValue, Table};
use chrono::{DateTime, Datelike, Duration, Months, NaiveDate, NaiveDateTime, Timelike};

use crate::scale::{
    categorical_domain, cell_category, cell_f64, cell_micros, numeric_domain, temporal_domain,
};

use super::util::{col_def, deterministic_frame, empty_frame};

/// Only the training population belongs here. A reducer always receives
/// its own rows, even when many panels reuse the same bin boundaries.
pub(crate) struct BinGrid<'a> {
    population: &'a dyn Table,
    numeric: std::collections::HashMap<String, Option<(f64, f64)>>,
    temporal: std::collections::HashMap<String, Option<(i64, i64, algraf_data::TemporalPrecision)>>,
}

impl<'a> BinGrid<'a> {
    pub(crate) fn new(population: &'a dyn Table) -> Self {
        Self {
            population,
            numeric: Default::default(),
            temporal: Default::default(),
        }
    }
    fn numeric(&mut self, column: &str) -> Option<(f64, f64)> {
        *self
            .numeric
            .entry(column.to_owned())
            .or_insert_with(|| numeric_domain(self.population, column))
    }
    fn temporal(&mut self, column: &str) -> Option<(i64, i64, algraf_data::TemporalPrecision)> {
        *self
            .temporal
            .entry(column.to_owned())
            .or_insert_with(|| temporal_domain(self.population, column))
    }
}

fn f64_cell(
    view: Option<ColumnView<'_>>,
    table: &dyn Table,
    column: &str,
    row: usize,
) -> Option<f64> {
    match view {
        Some(view) => view.f64_at(row),
        None => cell_f64(table, column, row),
    }
}

fn micros_cell(
    view: Option<ColumnView<'_>>,
    table: &dyn Table,
    column: &str,
    row: usize,
) -> Option<i64> {
    match view {
        Some(view) => view
            .temporal_at(row)
            .map(|value| value.instant.and_utc().timestamp_micros()),
        None => cell_micros(table, column, row),
    }
}

fn category_cell(
    view: Option<ColumnView<'_>>,
    table: &dyn Table,
    column: &str,
    row: usize,
) -> Option<String> {
    match view {
        Some(view) => view.category_at(row),
        None => cell_category(table, column, row),
    }
}

/// Options for numeric histogram binning.
#[derive(Debug, Clone, Copy)]
pub struct BinOptions {
    pub bins: usize,
    pub bin_width: Option<f64>,
    pub boundary: Option<f64>,
    pub closed: BinClosed,
    pub interval: Option<BinInterval>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinClosed {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinInterval {
    Minute,
    Hour,
    Day,
    Week,
    Month,
    Quarter,
    Year,
}

/// Compute a grouped histogram-bin derived table over a numeric value column,
/// split by a categorical group column (spec §15.6). All groups share the same
/// bin edges (computed over the global value domain) so bars align. Counts are
/// pre-stacked per bin in group order: each emitted row carries `stack_lower`
/// and `stack_upper`, the cumulative y-bounds for a stacked bar. Output columns
/// are `bin_start`, `bin_end`, `bin_center`, `count`, `density`, the group
/// column (preserving its name), `stack_lower`, and `stack_upper` (cumulative
/// y-bounds for a stacked bar), plus `dodge_start`/`dodge_end` (the per-group
/// side-by-side sub-slot within the bin, for a dodged bar). Rows are emitted
/// bin-major, group-minor, for deterministic order (spec §18.12).
#[cfg(test)]
fn bin_grouped(
    table: &dyn Table,
    value_column: &str,
    group_column: &str,
    options: BinOptions,
) -> DataFrame {
    bin_grouped_on(
        &mut BinGrid::new(table),
        table,
        value_column,
        group_column,
        options,
    )
}

pub(crate) fn bin_grouped_on(
    grid: &mut BinGrid<'_>,
    table: &dyn Table,
    value_column: &str,
    group_column: &str,
    options: BinOptions,
) -> DataFrame {
    let bins = options.bins.max(1);
    let (min, max) = grid.numeric(value_column).unwrap_or((0.0, 1.0));
    let (start, width, bin_count) = bin_layout(min, max, bins, options);
    let groups = categorical_domain(table, group_column);

    // counts[bin * groups.len() + group_index]
    let mut counts = vec![0i64; bin_count * groups.len().max(1)];
    let mut total: i64 = 0;
    let value_view = table.column(value_column);
    let group_view = table.column(group_column);
    for row in 0..table.row_count() {
        let (Some(v), Some(g)) = (
            f64_cell(value_view, table, value_column, row),
            category_cell(group_view, table, group_column, row),
        ) else {
            continue;
        };
        let Some(gi) = groups.iter().position(|c| c == &g) else {
            continue;
        };
        let bi = bin_index(v, start, width, bin_count, options.closed);
        counts[bi * groups.len() + gi] += 1;
        total += 1;
    }

    let total_f = total as f64;
    let group_count = groups.len().max(1) as f64;
    let mut bin_starts = Vec::new();
    let mut bin_ends = Vec::new();
    let mut bin_centers = Vec::new();
    let mut row_counts = Vec::new();
    let mut densities = Vec::new();
    let mut group_keys = Vec::new();
    let mut stack_lowers = Vec::new();
    let mut stack_uppers = Vec::new();
    let mut dodge_starts = Vec::new();
    let mut dodge_ends = Vec::new();
    for bi in 0..bin_count {
        let bin_start = start + bi as f64 * width;
        let bin_end = bin_start + width;
        let mut cumulative = 0i64;
        for (gi, group) in groups.iter().enumerate() {
            let count = counts[bi * groups.len() + gi];
            let lower = cumulative;
            cumulative += count;
            bin_starts.push(Some(bin_start));
            bin_ends.push(Some(bin_end));
            bin_centers.push(Some((bin_start + bin_end) / 2.0));
            row_counts.push(Some(count));
            let density = if total_f > 0.0 && width.abs() > f64::EPSILON {
                count as f64 / (total_f * width.abs())
            } else {
                0.0
            };
            densities.push(Some(density));
            group_keys.push(Some(group.clone()));
            stack_lowers.push(Some(lower as f64));
            stack_uppers.push(Some(cumulative as f64));
            // Side-by-side sub-slot: split the bin into one slot per group, in
            // group order, for an algebraically-dodged histogram (spec §15.6).
            dodge_starts.push(Some(bin_start + width * gi as f64 / group_count));
            dodge_ends.push(Some(bin_start + width * (gi as f64 + 1.0) / group_count));
        }
    }

    let schema = vec![
        col_def("bin_start", DataType::Float),
        col_def("bin_end", DataType::Float),
        col_def("bin_center", DataType::Float),
        col_def("count", DataType::Integer),
        col_def("density", DataType::Float),
        col_def(group_column, DataType::String),
        col_def("stack_lower", DataType::Float),
        col_def("stack_upper", DataType::Float),
        col_def("dodge_start", DataType::Float),
        col_def("dodge_end", DataType::Float),
    ];
    deterministic_frame(
        schema,
        vec![
            Column::from_float_options(bin_starts),
            Column::from_float_options(bin_ends),
            Column::from_float_options(bin_centers),
            Column::from_int_options(row_counts),
            Column::from_float_options(densities),
            Column::String(group_keys),
            Column::from_float_options(stack_lowers),
            Column::from_float_options(stack_uppers),
            Column::from_float_options(dodge_starts),
            Column::from_float_options(dodge_ends),
        ],
    )
}

/// Compute a blended histogram-bin derived table over several numeric columns
/// (spec §15.6). All series share bin edges computed from the combined domain,
/// and each output row carries a synthetic `series` value naming the source
/// column. Rows are emitted bin-major, series-minor for deterministic output.
#[cfg(test)]
fn bin_blended(table: &dyn Table, value_columns: &[&str], options: BinOptions) -> DataFrame {
    bin_blended_on(&mut BinGrid::new(table), table, value_columns, options)
}

pub(crate) fn bin_blended_on(
    grid: &mut BinGrid<'_>,
    table: &dyn Table,
    value_columns: &[&str],
    options: BinOptions,
) -> DataFrame {
    let bins = options.bins.max(1);
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    for column in value_columns {
        if let Some((lo, hi)) = grid.numeric(column) {
            min = min.min(lo);
            max = max.max(hi);
        }
    }
    if !min.is_finite() || !max.is_finite() {
        min = 0.0;
        max = 1.0;
    }
    let (start, width, bin_count) = bin_layout(min, max, bins, options);

    let series_count = value_columns.len();
    let mut counts = vec![0i64; bin_count * series_count.max(1)];
    let mut totals = vec![0i64; series_count];
    let value_views: Vec<_> = value_columns
        .iter()
        .map(|column| table.column(column))
        .collect();
    for row in 0..table.row_count() {
        for (si, column) in value_columns.iter().enumerate() {
            if let Some(v) = f64_cell(value_views[si], table, column, row) {
                let bi = bin_index(v, start, width, bin_count, options.closed);
                counts[bi * series_count + si] += 1;
                totals[si] += 1;
            }
        }
    }

    let mut bin_starts = Vec::new();
    let mut bin_ends = Vec::new();
    let mut bin_centers = Vec::new();
    let mut row_counts = Vec::new();
    let mut densities = Vec::new();
    let mut series = Vec::new();
    for bi in 0..bin_count {
        let bin_start = start + bi as f64 * width;
        let bin_end = bin_start + width;
        for (si, column) in value_columns.iter().enumerate() {
            let count = counts[bi * series_count + si];
            bin_starts.push(Some(bin_start));
            bin_ends.push(Some(bin_end));
            bin_centers.push(Some((bin_start + bin_end) / 2.0));
            row_counts.push(Some(count));
            let total = totals[si] as f64;
            let density = if total > 0.0 && width.abs() > f64::EPSILON {
                count as f64 / (total * width.abs())
            } else {
                0.0
            };
            densities.push(Some(density));
            series.push(Some((*column).to_string()));
        }
    }

    let schema = vec![
        col_def("bin_start", DataType::Float),
        col_def("bin_end", DataType::Float),
        col_def("bin_center", DataType::Float),
        col_def("count", DataType::Integer),
        col_def("density", DataType::Float),
        col_def("series", DataType::String),
    ];
    deterministic_frame(
        schema,
        vec![
            Column::from_float_options(bin_starts),
            Column::from_float_options(bin_ends),
            Column::from_float_options(bin_centers),
            Column::from_int_options(row_counts),
            Column::from_float_options(densities),
            Column::String(series),
        ],
    )
}

/// Compute a histogram-bin derived table over a numeric input column.
#[cfg(test)]
fn bin_with_options(table: &dyn Table, input_column: &str, options: BinOptions) -> DataFrame {
    bin_with_options_on(&mut BinGrid::new(table), table, input_column, options)
}

pub(crate) fn bin_with_options_on(
    grid: &mut BinGrid<'_>,
    table: &dyn Table,
    input_column: &str,
    options: BinOptions,
) -> DataFrame {
    if table
        .schema()
        .iter()
        .any(|column| column.name == input_column && column.dtype == DataType::Temporal)
    {
        if let Some(interval) = options.interval {
            return temporal_calendar_bin(grid, table, input_column, options, interval);
        }
        return temporal_bin_with_options(grid, table, input_column, options);
    }

    let bins = options.bins.max(1);
    let (min, max) = grid.numeric(input_column).unwrap_or((0.0, 1.0));
    let (start, width, bin_count) = bin_layout(min, max, bins, options);

    let mut counts = vec![0i64; bin_count];
    let mut total_count: i64 = 0;
    let value_view = table.column(input_column);
    for row in 0..table.row_count() {
        if let Some(v) = f64_cell(value_view, table, input_column, row) {
            let idx = bin_index(v, start, width, bin_count, options.closed);
            counts[idx] += 1;
            total_count += 1;
        }
    }

    let mut starts = Vec::with_capacity(bin_count);
    let mut ends = Vec::with_capacity(bin_count);
    let mut centers = Vec::with_capacity(bin_count);
    let mut densities = Vec::with_capacity(bin_count);
    let total = total_count as f64;
    for (i, &count) in counts.iter().enumerate() {
        let bin_start = start + i as f64 * width;
        let bin_end = bin_start + width;
        starts.push(Some(bin_start));
        ends.push(Some(bin_end));
        centers.push(Some((bin_start + bin_end) / 2.0));
        // Density = count / (total * width), so densities integrate to 1.
        let density = if total > 0.0 && width.abs() > f64::EPSILON {
            count as f64 / (total * width)
        } else {
            0.0
        };
        densities.push(Some(density));
    }

    let schema = vec![
        col_def("bin_start", DataType::Float),
        col_def("bin_end", DataType::Float),
        col_def("bin_center", DataType::Float),
        col_def("count", DataType::Integer),
        col_def("density", DataType::Float),
    ];
    let columns = vec![
        Column::from_float_options(starts),
        Column::from_float_options(ends),
        Column::from_float_options(centers),
        Column::from_int_options(counts.into_iter().map(Some).collect()),
        Column::from_float_options(densities),
    ];
    deterministic_frame(schema, columns)
}

/// Compute a histogram-bin derived table over a temporal input column.
pub fn temporal_bin_with_options(
    grid: &mut BinGrid<'_>,
    table: &dyn Table,
    input_column: &str,
    options: BinOptions,
) -> DataFrame {
    let bins = options.bins.max(1);
    let (min, max, precision) =
        grid.temporal(input_column)
            .unwrap_or((0, 1, algraf_data::TemporalPrecision::Date));
    let numeric_options = BinOptions {
        bins,
        bin_width: options.bin_width,
        boundary: options.boundary,
        closed: options.closed,
        interval: None,
    };
    let (start, width, bin_count) = bin_layout(min as f64, max as f64, bins, numeric_options);

    let mut counts = vec![0i64; bin_count];
    let mut total_count: i64 = 0;
    let value_view = table.column(input_column);
    for row in 0..table.row_count() {
        if let Some(v) = micros_cell(value_view, table, input_column, row) {
            let idx = bin_index(v as f64, start, width, bin_count, options.closed);
            counts[idx] += 1;
            total_count += 1;
        }
    }

    let mut starts = Vec::with_capacity(bin_count);
    let mut ends = Vec::with_capacity(bin_count);
    let mut centers = Vec::with_capacity(bin_count);
    let mut densities = Vec::with_capacity(bin_count);
    let total = total_count as f64;
    for (i, &count) in counts.iter().enumerate() {
        let bin_start = start + i as f64 * width;
        let bin_end = bin_start + width;
        let bin_center = (bin_start + bin_end) / 2.0;
        starts.push(datetime_value(bin_start.round() as i64, precision));
        ends.push(datetime_value(bin_end.round() as i64, precision));
        centers.push(datetime_value(bin_center.round() as i64, precision));
        let density = if total > 0.0 && width.abs() > f64::EPSILON {
            count as f64 / (total * width.abs())
        } else {
            0.0
        };
        densities.push(Some(density));
    }

    let schema = vec![
        col_def("bin_start", DataType::Temporal),
        col_def("bin_end", DataType::Temporal),
        col_def("bin_center", DataType::Temporal),
        col_def("count", DataType::Integer),
        col_def("density", DataType::Float),
    ];
    let columns = vec![
        Column::from_temporal_options(starts),
        Column::from_temporal_options(ends),
        Column::from_temporal_options(centers),
        Column::from_int_options(counts.into_iter().map(Some).collect()),
        Column::from_float_options(densities),
    ];
    deterministic_frame(schema, columns)
}

fn temporal_calendar_bin(
    grid: &mut BinGrid<'_>,
    table: &dyn Table,
    input_column: &str,
    options: BinOptions,
    interval: BinInterval,
) -> DataFrame {
    let Some((min, max, precision)) = grid.temporal(input_column) else {
        return empty_temporal_bin_frame();
    };
    let Some(min_dt) = DateTime::from_timestamp_micros(min).map(|dt| dt.naive_utc()) else {
        return empty_temporal_bin_frame();
    };
    let Some(max_dt) = DateTime::from_timestamp_micros(max).map(|dt| dt.naive_utc()) else {
        return empty_temporal_bin_frame();
    };
    let Some(first_start) = floor_interval(min_dt, interval) else {
        return empty_temporal_bin_frame();
    };
    let mut last_start = floor_interval(max_dt, interval).unwrap_or(first_start);
    if options.closed == BinClosed::Right && max_dt == last_start && max_dt > first_start {
        last_start = previous_interval(last_start, interval).unwrap_or(last_start);
    }

    let mut starts = Vec::new();
    let mut cursor = first_start;
    let mut guard = 0usize;
    while cursor <= last_start && guard < 20_000 {
        starts.push(cursor);
        let Some(next) = add_interval(cursor, interval) else {
            break;
        };
        if next <= cursor {
            break;
        }
        cursor = next;
        guard += 1;
    }
    if starts.is_empty() {
        starts.push(first_start);
    }

    let mut counts = vec![0i64; starts.len()];
    let mut total_count = 0i64;
    let value_view = table.column(input_column);
    for row in 0..table.row_count() {
        let Some(micros) = micros_cell(value_view, table, input_column, row) else {
            continue;
        };
        let Some(dt) = DateTime::from_timestamp_micros(micros).map(|dt| dt.naive_utc()) else {
            continue;
        };
        let mut start = floor_interval(dt, interval).unwrap_or(first_start);
        if options.closed == BinClosed::Right && dt == start && dt > first_start {
            start = previous_interval(start, interval).unwrap_or(start);
        }
        if let Some(index) = starts.iter().position(|candidate| *candidate == start) {
            counts[index] += 1;
            total_count += 1;
        }
    }

    let mut out_starts = Vec::with_capacity(starts.len());
    let mut out_ends = Vec::with_capacity(starts.len());
    let mut centers = Vec::with_capacity(starts.len());
    let mut densities = Vec::with_capacity(starts.len());
    let total = total_count as f64;
    for (index, start) in starts.iter().copied().enumerate() {
        let end = add_interval(start, interval).unwrap_or(start);
        out_starts.push(Some(DateTimeValue::new(start, precision)));
        out_ends.push(Some(DateTimeValue::new(end, precision)));
        centers.push(midpoint_temporal(start, end, precision));
        let width = end
            .and_utc()
            .timestamp_micros()
            .saturating_sub(start.and_utc().timestamp_micros())
            .abs() as f64;
        let density = if total > 0.0 && width > f64::EPSILON {
            counts[index] as f64 / (total * width)
        } else {
            0.0
        };
        densities.push(Some(density));
    }

    let columns = vec![
        Column::from_temporal_options(out_starts),
        Column::from_temporal_options(out_ends),
        Column::from_temporal_options(centers),
        Column::from_int_options(counts.into_iter().map(Some).collect()),
        Column::from_float_options(densities),
    ];
    deterministic_frame(temporal_bin_schema(), columns)
}

fn empty_temporal_bin_frame() -> DataFrame {
    empty_frame(temporal_bin_schema())
}

fn temporal_bin_schema() -> Vec<ColumnDef> {
    vec![
        col_def("bin_start", DataType::Temporal),
        col_def("bin_end", DataType::Temporal),
        col_def("bin_center", DataType::Temporal),
        col_def("count", DataType::Integer),
        col_def("density", DataType::Float),
    ]
}

fn floor_interval(dt: NaiveDateTime, interval: BinInterval) -> Option<NaiveDateTime> {
    let date = dt.date();
    match interval {
        BinInterval::Minute => date.and_hms_opt(dt.hour(), dt.minute(), 0),
        BinInterval::Hour => date.and_hms_opt(dt.hour(), 0, 0),
        BinInterval::Day => date.and_hms_opt(0, 0, 0),
        BinInterval::Week => {
            let days = date.weekday().num_days_from_monday() as i64;
            date.checked_sub_signed(Duration::days(days))?
                .and_hms_opt(0, 0, 0)
        }
        BinInterval::Month => {
            NaiveDate::from_ymd_opt(date.year(), date.month(), 1)?.and_hms_opt(0, 0, 0)
        }
        BinInterval::Quarter => {
            let month = ((date.month() - 1) / 3) * 3 + 1;
            NaiveDate::from_ymd_opt(date.year(), month, 1)?.and_hms_opt(0, 0, 0)
        }
        BinInterval::Year => NaiveDate::from_ymd_opt(date.year(), 1, 1)?.and_hms_opt(0, 0, 0),
    }
}

fn add_interval(dt: NaiveDateTime, interval: BinInterval) -> Option<NaiveDateTime> {
    match interval {
        BinInterval::Minute => dt.checked_add_signed(Duration::minutes(1)),
        BinInterval::Hour => dt.checked_add_signed(Duration::hours(1)),
        BinInterval::Day => dt.checked_add_signed(Duration::days(1)),
        BinInterval::Week => dt.checked_add_signed(Duration::weeks(1)),
        BinInterval::Month => dt.checked_add_months(Months::new(1)),
        BinInterval::Quarter => dt.checked_add_months(Months::new(3)),
        BinInterval::Year => dt.checked_add_months(Months::new(12)),
    }
}

fn previous_interval(dt: NaiveDateTime, interval: BinInterval) -> Option<NaiveDateTime> {
    match interval {
        BinInterval::Minute => dt.checked_sub_signed(Duration::minutes(1)),
        BinInterval::Hour => dt.checked_sub_signed(Duration::hours(1)),
        BinInterval::Day => dt.checked_sub_signed(Duration::days(1)),
        BinInterval::Week => dt.checked_sub_signed(Duration::weeks(1)),
        BinInterval::Month => dt.checked_sub_months(Months::new(1)),
        BinInterval::Quarter => dt.checked_sub_months(Months::new(3)),
        BinInterval::Year => dt.checked_sub_months(Months::new(12)),
    }
}

fn midpoint_temporal(
    start: NaiveDateTime,
    end: NaiveDateTime,
    precision: algraf_data::TemporalPrecision,
) -> Option<DateTimeValue> {
    match precision {
        algraf_data::TemporalPrecision::Date => {
            let days = end
                .date()
                .signed_duration_since(start.date())
                .num_days()
                .max(0);
            let date = start.date().checked_add_signed(Duration::days(days / 2))?;
            Some(DateTimeValue::new(
                date.and_hms_opt(0, 0, 0)?,
                algraf_data::TemporalPrecision::Date,
            ))
        }
        algraf_data::TemporalPrecision::DateTime => {
            let a = start.and_utc().timestamp_micros();
            let b = end.and_utc().timestamp_micros();
            datetime_value(a + (b - a) / 2, precision)
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Bin2DOptions {
    pub bins: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HexBinCell {
    pub x: f64,
    pub y: f64,
    /// Horizontal half-extent of the bin, in x-data units.
    pub radius: f64,
    /// Vertical half-extent of the bin, in y-data units. Carried separately
    /// from `radius` because x and y live on independent scales: reusing the
    /// x-unit `radius` for the y axis collapses every hexagon into a sliver.
    pub y_radius: f64,
    pub count: i64,
    pub density: f64,
}

/// Compute rectangular 2D bins for two numeric columns.
#[cfg(test)]
fn bin2d(table: &dyn Table, x_col: &str, y_col: &str, options: Bin2DOptions) -> DataFrame {
    bin2d_on(&mut BinGrid::new(table), table, x_col, y_col, options)
}

pub(crate) fn bin2d_on(
    grid: &mut BinGrid<'_>,
    table: &dyn Table,
    x_col: &str,
    y_col: &str,
    options: Bin2DOptions,
) -> DataFrame {
    let cells = bin2d_cells(grid, table, x_col, y_col, options);
    let schema = vec![
        col_def("x_start", DataType::Float),
        col_def("x_end", DataType::Float),
        col_def("x_center", DataType::Float),
        col_def("y_start", DataType::Float),
        col_def("y_end", DataType::Float),
        col_def("y_center", DataType::Float),
        col_def("count", DataType::Integer),
        col_def("density", DataType::Float),
    ];
    deterministic_frame(
        schema,
        vec![
            Column::from_float_options(cells.iter().map(|c| Some(c.0)).collect()),
            Column::from_float_options(cells.iter().map(|c| Some(c.1)).collect()),
            Column::from_float_options(cells.iter().map(|c| Some((c.0 + c.1) / 2.0)).collect()),
            Column::from_float_options(cells.iter().map(|c| Some(c.2)).collect()),
            Column::from_float_options(cells.iter().map(|c| Some(c.3)).collect()),
            Column::from_float_options(cells.iter().map(|c| Some((c.2 + c.3) / 2.0)).collect()),
            Column::from_int_options(cells.iter().map(|c| Some(c.4)).collect()),
            Column::from_float_options(cells.iter().map(|c| Some(c.5)).collect()),
        ],
    )
}

fn bin2d_cells(
    grid: &mut BinGrid<'_>,
    table: &dyn Table,
    x_col: &str,
    y_col: &str,
    options: Bin2DOptions,
) -> Vec<(f64, f64, f64, f64, i64, f64)> {
    let bins = options.bins.max(1);
    let (x_min, x_max) = grid.numeric(x_col).unwrap_or((0.0, 1.0));
    let (y_min, y_max) = grid.numeric(y_col).unwrap_or((0.0, 1.0));
    let (x_start, x_width, x_bins) = bin_layout(
        x_min,
        x_max,
        bins,
        BinOptions {
            bins,
            bin_width: None,
            boundary: None,
            closed: BinClosed::Left,
            interval: None,
        },
    );
    let (y_start, y_width, y_bins) = bin_layout(
        y_min,
        y_max,
        bins,
        BinOptions {
            bins,
            bin_width: None,
            boundary: None,
            closed: BinClosed::Left,
            interval: None,
        },
    );
    let mut counts = vec![0i64; x_bins * y_bins];
    let mut total = 0i64;
    let x_view = table.column(x_col);
    let y_view = table.column(y_col);
    for row in 0..table.row_count() {
        let (Some(x), Some(y)) = (
            f64_cell(x_view, table, x_col, row),
            f64_cell(y_view, table, y_col, row),
        ) else {
            continue;
        };
        let xi = bin_index(x, x_start, x_width, x_bins, BinClosed::Left);
        let yi = bin_index(y, y_start, y_width, y_bins, BinClosed::Left);
        counts[yi * x_bins + xi] += 1;
        total += 1;
    }
    let area = (x_width * y_width).abs();
    let denom = total as f64 * area;
    let mut cells = Vec::new();
    for yi in 0..y_bins {
        for xi in 0..x_bins {
            let count = counts[yi * x_bins + xi];
            if count == 0 {
                continue;
            }
            let xs = x_start + xi as f64 * x_width;
            let xe = xs + x_width;
            let ys = y_start + yi as f64 * y_width;
            let ye = ys + y_width;
            let density = if denom > f64::EPSILON {
                count as f64 / denom
            } else {
                0.0
            };
            cells.push((xs, xe, ys, ye, count, density));
        }
    }
    cells
}

/// Compute deterministic hexagonal bins for two numeric columns.
///
/// Binning happens in normalized `[0, 1]` space so that the hexagon lattice
/// tessellates regardless of the x/y data ranges: a regular hexagon honeycomb
/// in normalized coordinates maps, under the (independent, linear) x and y
/// scales, to a gap-free tiling of stretched hexagons in pixel space. Each
/// observation is assigned to its *nearest* lattice center (the standard
/// pointy-top, odd-row-offset scheme), so occupied neighbors share edges.
pub fn hexbin(
    table: &dyn Table,
    x_col: &str,
    y_col: &str,
    options: Bin2DOptions,
) -> Vec<HexBinCell> {
    let bins = options.bins.max(1);
    let (x_min, x_max) = numeric_domain(table, x_col).unwrap_or((0.0, 1.0));
    let (y_min, y_max) = numeric_domain(table, y_col).unwrap_or((0.0, 1.0));
    let x_span = if (x_max - x_min).abs() < f64::EPSILON {
        1.0
    } else {
        x_max - x_min
    };
    let y_span = if (y_max - y_min).abs() < f64::EPSILON {
        1.0
    } else {
        y_max - y_min
    };

    // Hexagon radius (center-to-vertex) in normalized units, sized so roughly
    // `bins` columns span the unit width. For a pointy-top lattice the column
    // spacing is `dx = r*sqrt(3)` and the row spacing is `dy = r*1.5`.
    let r = 1.0 / (bins as f64 * 3.0_f64.sqrt());
    let dx = r * 3.0_f64.sqrt();
    let dy = r * 1.5;

    // Accumulate counts keyed by lattice center. `(2*pi, pj)` is an integer
    // key (pi is a multiple of 0.5), and a BTreeMap keeps emission order
    // deterministic (spec §18.12).
    let mut counts: std::collections::BTreeMap<(i64, i64), i64> = std::collections::BTreeMap::new();
    let mut total = 0i64;
    let x_view = table.column(x_col);
    let y_view = table.column(y_col);
    for row in 0..table.row_count() {
        let (Some(x), Some(y)) = (
            f64_cell(x_view, table, x_col, row),
            f64_cell(y_view, table, y_col, row),
        ) else {
            continue;
        };
        let u = (x - x_min) / x_span;
        let v = (y - y_min) / y_span;
        let (pi, pj) = hex_lattice_index(u, v, dx, dy);
        let key = ((pi * 2.0).round() as i64, pj as i64);
        *counts.entry(key).or_insert(0) += 1;
        total += 1;
    }

    // Hex area in data units, using the (stretched) x and y radii.
    let rx_data = r * x_span.abs();
    let ry_data = r * y_span.abs();
    let hex_area = 3.0 * 3.0_f64.sqrt() * rx_data * ry_data / 2.0;
    let denom = total as f64 * hex_area;

    counts
        .into_iter()
        .map(|((pi2, pj), count)| {
            let pi = pi2 as f64 / 2.0;
            let pj = pj as f64;
            let u = pi * dx;
            let v = pj * dy;
            let x = x_min + u * x_span;
            let y = y_min + v * y_span;
            let density = if denom > f64::EPSILON {
                count as f64 / denom
            } else {
                0.0
            };
            HexBinCell {
                x,
                y,
                radius: rx_data,
                y_radius: ry_data,
                count,
                density,
            }
        })
        .collect()
}

/// Assign a normalized point `(u, v)` to the nearest pointy-top hex-lattice
/// center, returning the center as `(pi, pj)` where the center is at
/// `(pi*dx, pj*dy)`. `pi` is a multiple of `0.5` (odd rows are offset by half a
/// column). Mirrors the d3-hexbin assignment.
pub(crate) fn hex_lattice_index(u: f64, v: f64, dx: f64, dy: f64) -> (f64, f64) {
    let py = v / dy;
    let pj = py.round();
    let px = u / dx
        - if (pj as i64).rem_euclid(2) == 1 {
            0.5
        } else {
            0.0
        };
    let pi = px.round();
    let py1 = py - pj;
    if py1.abs() * 3.0 > 1.0 {
        let px1 = px - pi;
        let pi2 = pi + if px < pi { -0.5 } else { 0.5 };
        let pj2 = pj + if py < pj { -1.0 } else { 1.0 };
        let px2 = px - pi2;
        let py2 = py - pj2;
        if px1 * px1 + py1 * py1 > px2 * px2 + py2 * py2 {
            let pi = pi2
                + if (pj as i64).rem_euclid(2) == 1 {
                    0.5
                } else {
                    -0.5
                };
            return (
                pi + if (pj2 as i64).rem_euclid(2) == 1 {
                    0.5
                } else {
                    0.0
                },
                pj2,
            );
        }
    }
    (
        pi + if (pj as i64).rem_euclid(2) == 1 {
            0.5
        } else {
            0.0
        },
        pj,
    )
}

pub fn hexbin_frame(
    table: &dyn Table,
    x_col: &str,
    y_col: &str,
    options: Bin2DOptions,
) -> DataFrame {
    let cells = hexbin(table, x_col, y_col, options);
    let schema = vec![
        col_def("x", DataType::Float),
        col_def("y", DataType::Float),
        col_def("radius", DataType::Float),
        col_def("count", DataType::Integer),
        col_def("density", DataType::Float),
    ];
    deterministic_frame(
        schema,
        vec![
            Column::from_float_options(cells.iter().map(|c| Some(c.x)).collect()),
            Column::from_float_options(cells.iter().map(|c| Some(c.y)).collect()),
            Column::from_float_options(cells.iter().map(|c| Some(c.radius)).collect()),
            Column::from_int_options(cells.iter().map(|c| Some(c.count)).collect()),
            Column::from_float_options(cells.iter().map(|c| Some(c.density)).collect()),
        ],
    )
}

pub(crate) fn bin_layout(
    min: f64,
    max: f64,
    bins: usize,
    options: BinOptions,
) -> (f64, f64, usize) {
    if let Some(bin_width) = options.bin_width {
        if bin_width.is_finite() && bin_width > f64::EPSILON {
            let boundary = options.boundary.unwrap_or(bin_width / 2.0);
            let min_offset = (min - boundary) / bin_width;
            let max_offset = (max - boundary) / bin_width;
            let start_index = match options.closed {
                BinClosed::Left => min_offset.floor(),
                BinClosed::Right if is_integerish(min_offset) => min_offset.floor() - 1.0,
                BinClosed::Right => min_offset.floor(),
            };
            let mut end_index = max_offset.ceil();
            if options.closed == BinClosed::Left && is_integerish(max_offset) {
                end_index += 1.0;
            }
            let start = boundary + start_index * bin_width;
            let mut end = boundary + end_index * bin_width;
            if end <= start {
                end = start + bin_width;
            }
            let bin_count = ((end - start) / bin_width).round().max(1.0) as usize;
            return (start, bin_width, bin_count);
        }
    }

    let span = if (max - min).abs() < f64::EPSILON {
        1.0
    } else {
        max - min
    };
    let width = span / bins as f64;
    (min, width, bins)
}

pub(crate) fn bin_index(
    value: f64,
    start: f64,
    width: f64,
    bin_count: usize,
    closed: BinClosed,
) -> usize {
    let raw = (value - start) / width;
    let idx = match closed {
        BinClosed::Left => raw.floor(),
        BinClosed::Right => raw.ceil() - 1.0,
    } as isize;
    idx.clamp(0, bin_count as isize - 1) as usize
}

fn is_integerish(value: f64) -> bool {
    (value - value.round()).abs() <= 1e-10
}

fn datetime_value(micros: i64, precision: algraf_data::TemporalPrecision) -> Option<DateTimeValue> {
    DateTime::from_timestamp_micros(micros)
        .map(|instant| DateTimeValue::new(instant.naive_utc(), precision))
}

#[cfg(test)]
mod grouped_bin_tests {
    use super::*;
    use algraf_data::{ColumnView, DataValueRef};

    fn frame(values: &[(f64, &str)]) -> DataFrame {
        DataFrame::new(
            vec![
                col_def("v", DataType::Float),
                col_def("g", DataType::String),
            ],
            vec![
                Column::from_float_options(values.iter().map(|(v, _)| Some(*v)).collect()),
                Column::String(values.iter().map(|(_, g)| Some(g.to_string())).collect()),
            ],
        )
    }

    fn opts() -> BinOptions {
        BinOptions {
            bins: 2,
            bin_width: None,
            boundary: None,
            closed: BinClosed::Left,
            interval: None,
        }
    }

    #[test]
    fn shared_bin_domain_visits_the_training_population_once() {
        struct Counted {
            reads: std::cell::Cell<usize>,
            frame: DataFrame,
        }
        impl Table for Counted {
            fn schema(&self) -> &[ColumnDef] {
                self.frame.schema()
            }
            fn row_count(&self) -> usize {
                self.frame.row_count()
            }
            fn value(&self, name: &str, row: usize) -> Option<DataValueRef<'_>> {
                self.reads.set(self.reads.get() + 1);
                self.frame.value(name, row)
            }
            fn column(&self, _: &str) -> Option<ColumnView<'_>> {
                None
            }
        }
        let shared = Counted {
            reads: Default::default(),
            frame: frame(&[(1., "a"), (9., "b")].repeat(128)),
        };
        let local = Counted {
            reads: Default::default(),
            frame: frame(&[(1., "a")].repeat(8)),
        };
        let mut grid = BinGrid::new(&shared);
        for _ in 0..32 {
            let result = bin_with_options_on(&mut grid, &local, "v", opts());
            assert_eq!(result.value("count", 0), Some(DataValueRef::Int(8)));
        }
        assert_eq!(shared.reads.get(), 256);
        assert_eq!(local.reads.get(), 256);
    }

    struct ColumnOnlyTable {
        frame: DataFrame,
    }

    impl Table for ColumnOnlyTable {
        fn schema(&self) -> &[ColumnDef] {
            self.frame.schema()
        }

        fn row_count(&self) -> usize {
            self.frame.row_count()
        }

        fn value(&self, _column: &str, _row: usize) -> Option<DataValueRef<'_>> {
            panic!("stat execution fell back to scalar value access")
        }

        fn column(&self, column: &str) -> Option<ColumnView<'_>> {
            Table::column(&self.frame, column)
        }
    }

    #[test]
    fn bin_and_bin2d_use_column_views_without_scalar_fallback() {
        let table = ColumnOnlyTable {
            frame: DataFrame::new(
                vec![col_def("x", DataType::Float), col_def("y", DataType::Float)],
                vec![
                    Column::from_float_options(vec![Some(0.0), Some(0.5), None, Some(2.0)]),
                    Column::from_float_options(vec![Some(1.0), Some(1.5), Some(2.0), Some(3.0)]),
                ],
            ),
        };

        assert_eq!(bin_with_options(&table, "x", opts()).row_count(), 2);
        assert_eq!(
            bin2d(&table, "x", "y", Bin2DOptions { bins: 2 }).row_count(),
            2
        );
    }

    #[test]
    fn shares_edges_and_stacks_within_each_bin() {
        // Values 0..4 over two groups; both groups must use identical bin edges,
        // and per-bin stacking must be contiguous (lower of one = upper of prev).
        let df = frame(&[
            (0.0, "a"),
            (0.5, "a"),
            (0.5, "b"),
            (3.0, "a"),
            (3.5, "b"),
            (3.5, "b"),
        ]);
        let out = bin_grouped(&df, "v", "g", opts());
        // 2 bins x 2 groups = 4 rows.
        assert_eq!(out.row_count(), 4);
        // All rows reference one of two shared bin_starts.
        let starts: std::collections::BTreeSet<i64> = (0..out.row_count())
            .filter_map(|r| cell_f64(&out, "bin_start", r))
            .map(|v| (v * 1000.0).round() as i64)
            .collect();
        assert_eq!(starts.len(), 2);
        // Within the first bin, stacking is contiguous from zero.
        let mut bin0: Vec<(f64, f64)> = Vec::new();
        for r in 0..out.row_count() {
            if cell_f64(&out, "bin_start", r)
                == Some(starts.iter().next().copied().unwrap() as f64 / 1000.0)
            {
                bin0.push((
                    cell_f64(&out, "stack_lower", r).unwrap(),
                    cell_f64(&out, "stack_upper", r).unwrap(),
                ));
            }
        }
        // First group starts at 0; the next group's lower equals the previous upper.
        assert_eq!(bin0[0].0, 0.0);
        assert_eq!(bin0[0].1, bin0[1].0);
    }

    #[test]
    fn group_order_follows_categorical_domain() {
        let df = frame(&[(1.0, "z"), (1.0, "a")]);
        let out = bin_grouped(&df, "v", "g", opts());
        let first_group = match out.value("g", 0) {
            Some(algraf_data::DataValueRef::String(s)) => s.to_string(),
            _ => String::new(),
        };
        assert_eq!(first_group, "z");
    }

    #[test]
    fn dodge_subslots_tile_the_bin_without_overlap() {
        // Two groups: within each bin the dodge slots are adjacent halves
        // [bin_start, mid] and [mid, bin_end], in group order.
        let df = frame(&[(0.2, "a"), (0.2, "b")]);
        let out = bin_grouped(&df, "v", "g", opts());
        // First two rows are bin 0, groups a then b.
        let s0 = cell_f64(&out, "dodge_start", 0).unwrap();
        let e0 = cell_f64(&out, "dodge_end", 0).unwrap();
        let s1 = cell_f64(&out, "dodge_start", 1).unwrap();
        let e1 = cell_f64(&out, "dodge_end", 1).unwrap();
        let bin_start = cell_f64(&out, "bin_start", 0).unwrap();
        let bin_end = cell_f64(&out, "bin_end", 0).unwrap();
        assert!((s0 - bin_start).abs() < 1e-9);
        assert!((e1 - bin_end).abs() < 1e-9);
        // Adjacent, non-overlapping, equal halves.
        assert!((e0 - s1).abs() < 1e-9);
        assert!((e0 - (bin_start + bin_end) / 2.0).abs() < 1e-9);
    }
}

#[cfg(test)]
mod blended_bin_tests {
    use super::*;

    fn frame(a: &[Option<f64>], b: &[Option<f64>]) -> DataFrame {
        DataFrame::new(
            vec![col_def("a", DataType::Float), col_def("b", DataType::Float)],
            vec![
                Column::from_float_options(a.to_vec()),
                Column::from_float_options(b.to_vec()),
            ],
        )
    }

    fn opts() -> BinOptions {
        BinOptions {
            bins: 2,
            bin_width: None,
            boundary: None,
            closed: BinClosed::Left,
            interval: None,
        }
    }

    #[test]
    fn shares_edges_across_all_series_and_preserves_order() {
        let df = frame(
            &[Some(0.0), Some(1.0), Some(2.0)],
            &[Some(8.0), Some(9.0), Some(10.0)],
        );
        let out = bin_blended(&df, &["a", "b"], opts());
        assert_eq!(out.row_count(), 4);
        assert_eq!(cell_f64(&out, "bin_start", 0), Some(0.0));
        assert_eq!(cell_f64(&out, "bin_start", 1), Some(0.0));
        assert_eq!(cell_f64(&out, "bin_start", 2), Some(5.0));
        assert_eq!(cell_category(&out, "series", 0).as_deref(), Some("a"));
        assert_eq!(cell_category(&out, "series", 1).as_deref(), Some("b"));
    }

    #[test]
    fn skips_null_cells_per_series() {
        let df = frame(&[Some(0.0), None], &[None, Some(1.0)]);
        let out = bin_blended(&df, &["a", "b"], BinOptions { bins: 1, ..opts() });
        assert_eq!(out.row_count(), 2);
        assert_eq!(
            out.value("count", 0),
            Some(algraf_data::DataValueRef::Int(1))
        );
        assert_eq!(
            out.value("count", 1),
            Some(algraf_data::DataValueRef::Int(1))
        );
    }

    #[test]
    fn bin_width_without_boundary_centers_integer_values() {
        let df = frame(&[Some(34.0)], &[Some(44.0)]);
        let out = bin_blended(
            &df,
            &["a", "b"],
            BinOptions {
                bin_width: Some(1.0),
                ..opts()
            },
        );
        assert_eq!(cell_f64(&out, "bin_start", 0), Some(33.5));
        assert_eq!(cell_f64(&out, "bin_end", 0), Some(34.5));
        assert_eq!(cell_f64(&out, "bin_center", 0), Some(34.0));
        // Explicit `boundary` continues to anchor bin edges exactly as requested.
        let explicit = bin_blended(
            &df,
            &["a", "b"],
            BinOptions {
                bin_width: Some(1.0),
                boundary: Some(0.0),
                ..opts()
            },
        );
        assert_eq!(cell_f64(&explicit, "bin_start", 0), Some(34.0));
    }
}
