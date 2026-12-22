#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "$script_dir/.." && pwd)"
algraf="$repo_root/target/debug/algraf"

charts=(
    scatter
    named_primary
    line
    population_point_line
    sparkline
    image_marks
    inset_sparklines
    grouped_bar
    stacked_bar
    treemap
    horizontal_bar
    horizontal_grouped_bar
    horizontal_stacked_bar
    horizontal_fill_bar
    horizontal_diverging_bar
    upside_down_bar
    horizontal_reversed_bar
    horizontal_lollipop
    heatmap
    annotated_heatmap
    histogram
    histogram_direct
    horizontal_histogram
    grouped_histogram
    dodged_histogram
    horizontal_dodged_histogram
    astronauts
    temperature_histograms
    city_histograms
    city_ranges
    city_area_map
    election_area
    election_map
    election_diameter
    independent_measurements
    connected_measurements
    city_area_grid
    weekly_band
    weekly_facets
    weekly_groups
    tagged_temperatures
    temperature_intervals
    project_timeline
    temperature_arrows
    paired_temperatures
    polar_week
    facet
    connected_scatter
    barcode
    floating
    gantt
    fill_bar
    smooth
    smooth_inputs
    loess_smooth
    grouped_loess
    boxplot
    boxplot_outliers
    ribbon
    tapered_flow
    reference
    bar_count
    area
    stacked_area
    stacked_area_capacity_line
    stacked_legend_cohorts
    fill_area
    labels
    text
    segment
    guide_labels
    clean_canvas
    log_scale
    sqrt_scale
    scale_domain
    domain_floor_clip
    categorical_domain_order
    numeric_categorical_axis
    temporal_categorical_axis
    temporal_bar
    temporal_grouped_bar
    coordinate_zoom
    fixed_aspect
    facet_grid
    free_scales
    jitter
    nudge
    reversed_axis
    temporal_formats_auto
    temporal_parse_custom
    temporal_legend_format
    temporal_histogram
    timeseries_gaps
    temporal_tick_interval
    temporal_weekly_ticks
    temporal_year_ticks
    temporal_subsecond_ticks
    space_theme
    presentation_theme
    density
    multiple_density
    violin
    ridgeline_temperatures
    horizontal_boxplot
    horizontal_violin
    horizontal_violin_boxplot
    horizontal_faceted_violin_boxplot
    freqpoly
    ecdf
    qq
    summary_intervals
    summary_bin
    derived_chain
    gradient
    breaks_labels_expansion
    binned_scale
    identity_color
    group_line
    shapes
    penguin_channels
    bin2d
    hexbin
    zfield_raster
    contour_lines
    contour_bands
    density2d_contours
    summary2d_z
    summaryhex_z
    legend_merge
    tall_legend_viewport
    scale_label
    satisfaction_slope
    station_throughput
    formatted_text
    terminal_labels
    dumbbell
    uncertainty_intervals
    horizontal_intervals
    labeled_points
    flight_dumbbell
    violin_boxplot
    faceted_sales_performance
    binned_heatmap_overlay
    faceted_violin_boxplot
    annotated_intervals
    binned_regression_chain
    top_down_icicle
    variables
    custom_theme
    theme_reuse
    inherited_theme
    theme_base
    strategic_reserves
    text_chrome
    path
    step_vertices
    primitive_links
    manual_colors
    minard
    sales_tsv
    sqlite_sales
    temperatures_json
    events_ndjson
    choropleth
    choropleth_shapefile
    choropleth_graticule
    county_centroids
    topojson_grid
    spatial_join
    spatial_overlay
    weather_forecast
    candlestick
    lollipop
    bubble
    diverging_bar
    pie
    donut
    coxcomb
    wind_rose
    circular_histogram
    polar_scatter
    annular_heatmap
    radar
    radial_bar
    polar_start_angle
    nested_insets
    temporal_literal
    off_axis_time
    time_only_anchor
    us_city_bubbles
    inset_city_pies
    flight_routes_map
    tooltips
    highlight
    event_emitter
    baseball
)

cd "$repo_root"
cargo build -p algraf-cli

for chart in "${charts[@]}"; do
    "$algraf" render "examples/$chart.ag" --output "examples/$chart.svg"
    "$algraf" render "examples/$chart.ag" --output "examples/$chart.png"
done

for chart in highlight event_emitter; do
    "$algraf" render "examples/$chart.ag" \
        --output "examples/$chart.svg" \
        --metadata "examples/$chart.meta.json"
done

# Multi-chart documents render one file per chart, with a 1-based suffix
# inserted before the extension (multi_chart-1.svg, multi_chart-2.svg, ...).
for chart in multi_chart map_simplification us_urban_population projection_comparison; do
    "$algraf" render "examples/$chart.ag" --output "examples/$chart.svg"
    "$algraf" render "examples/$chart.ag" --output "examples/$chart.png"
done
