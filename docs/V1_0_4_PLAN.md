# Algraf 1.0 work plan 4 — Shared training and faithful legends

Status: Implemented in v1.0.4.

[Roadmap](V1_0_0_PLAN.md) · [Previous](V1_0_3_PLAN.md) · [Next](V1_0_5_PLAN.md) · [Cases](V1_0_0_PLAN.md#regression-matrix) · [Architecture](V1_ARCHITECTURE_CHANGES.md) · [Spec](ALGRAF_SPEC.md#39-structural-algebra-in-10)

## Purpose

A position bound used for drawing belongs in automatic training. A legend
swatch and its corresponding mark should agree on the physical size or
color for the same input.

**Entry condition** — Plans 1–3 expose scoped rows, ordered primitives and panel bounds.

**Affected boundaries** — `domains.rs`, `scale.rs`, `space.rs`, `aes.rs`, `geom/line.rs`, `render/{glyph_plan,legend,metadata}.rs` and `guide/`. See architecture §§3.3 and 7.11.

## Must

Status: Implemented. Host size mappings supply both viewport and legend. Ribbon bounds train position domains and continuous strokes are drawn per segment.

- Gather all relevant positions, including explicit legacy bounds, both
  endpoints, stack totals, bins and baselines, before fitting automatic
  domains. Respect explicit domains and post-stat zoom. Share the trained
  mapping across viewport calculation, marks, legends and interaction data.
- Preserve glyph-body scale precedence, chart fallbacks and separate
  point-radius and glyph-diameter units. Suppress misleading legends.
- Exit on C6, C9 and the numeric stroke case of C11. Cover partial domains,
  singleton data, outliers, local scales, zero and invalid input.
- Resolve training pools independently for each position or aesthetic
  target. Keep statistical membership fixed. Apply visual zoom after
  training. A deliberately clipped viewport is a separate case.
- Keep diameter interpolation for existing mapped glyph sizes. Replace
  the independent host range scan and legend domain with one mapping.

## Should

Status: Deferred. Profiling repeat training across passes remains separate from correctness checks.

Count repeated training work across layout passes. Preserve the shared
domain while allowing the final viewport to change pixel ranges and ticks.

## Acceptance tests

1. C6 with sizes 10 and 40, explicit domain and range [0, 40]. Verify both
   glyphs and swatches. Repeat with one inferred bound, all values equal,
   a matching glyph-body declaration and a chart fallback.
2. C9 with the upper bound far outside the lower column. Check all
   eligible positions against automatic scales, then repeat with zoom.
   Test temporal bounds and controlled failures on unsupported scales.
3. C11 with a varying numeric stroke. Require supported per-segment
   encoding or a diagnostic and no misleading gradient legend.
4. Check normalized stacks, grouped bin edges, nested local legends,
   reverse scales, `legend: false` and explicit categorical domains.

## Stopping point and deferrals

Leave the shared mapping ready for a future area transform. Keep existing
size units. Defer new syntax and structural grouping rules.

Apply the [shared promotion and validation steps](V1_0_0_PLAN.md#validation-and-promotion-workflow)
before marking this work complete.
