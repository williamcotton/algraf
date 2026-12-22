# Algraf 1.4.19 — Shared axis training

[Refactoring specification](V1_4_X_SPEC.md) · [Language specification](ALGRAF_SPEC.md)

## Must

- Isolate shared extent collection for overlaid Cartesian spaces. Status: Implemented.
- Use both axis hints from a single training pass per eligible space while preserving facet, polar and spatial exclusions. Status: Implemented.

## Should

- Compare with the previous release and run the [shared checks](V1_4_X_SPEC.md#9-how-to-verify-a-patch). Status: Implemented.

## Deferred

Changes to scale options and clipping policy stay independent.

Compared SVG, interaction metadata, draw lists and raster PNGs with 1.4.18
using `algraf render` with `--format svg+json`, `draw-list` and `raster`.
All 28 files matched byte for byte across facet_grid, binned_heatmap_overlay,
stacked_area_capacity_line, spatial_overlay, temporal_grouped_bar,
polar_scatter and tooltips.

## Verification

The [shared checks](V1_4_X_SPEC.md#9-how-to-verify-a-patch) passed, including
1,132 workspace tests. Compared with the preceding release using `algraf ir
--json` and `algraf render` on 200 gallery programs, plus `algraf check --json`
on 15 malformed or invalid inputs. All matched, including the four programs
with multiple charts. Only the new inherited-theme SVG differed from v1.4.0,
as intended in [the first patch](V1_4_1_PLAN.md).
