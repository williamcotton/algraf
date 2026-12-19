# Algraf 1.0 work plan 3 — Recursive panels and placement

Status: Implemented in v1.0.3.

[Roadmap](V1_0_0_PLAN.md) · [Previous](V1_0_2_PLAN.md) · [Next](V1_0_4_PLAN.md) · [Cases](V1_0_0_PLAN.md#regression-matrix) · [Architecture](V1_ARCHITECTURE_CHANGES.md) · [Spec](ALGRAF_SPEC.md#39-structural-algebra-in-10)

## Purpose

A root space and a glyph child should differ only in the context and
bounds they receive. A child can request a family of panels. A polar
transform can apply inside each member of a family.

**Entry condition** — Ordered mixed layers and scoped stat outputs are available from plans 1–2.

**Affected boundaries** — `render/{panels,panel_space,glyph_plan,glyph_paint,spatial,metadata}.rs`, `layout.rs`, `space/polar.rs` and the analyzer coordinate checks. See architecture §§3.4 and 7.12.

## Must

Status: Implemented. Root and child panels share coordinate planning and fixed/free domain selection. Child slots keep global row indices, clips and unique plot IDs.

- Replace separate root and single-child construction with a shared
  request carrying viewport, membership, ancestry, defaults, scale scope
  and limits. Let a child return ordered panel slots, including empty cells.
- Plan facet membership before the local coordinate transform. Apply
  polar settings per panel. Preserve common projection fitting for
  compatible host layers. Keep projected child anchors in screen space.
- Preserve the bounded viewport, padding, guide visibility, scope-specific
  clips and host offsets. Respect depth, cycle and recursive output limits.
- Admit supported faceted polar and child shapes in analysis. Keep an
  analysis-time rejection for unsupported combinations. Reserve R0003
  for failures that actually depend on available data or space.

## Should

Status: Implemented for derived results. Both passes reuse the same result store. Row selection profiling remains future work.

Share row selections and computed stat results between provisional and
final layouts. Measure the number of distinct evaluations and ensure
that the second pass does not repeat warnings or charge marks again.

## Acceptance tests

1. C5 yields two child panels for A and two for B. Validate membership,
   clip containment and plot IDs. Test fixed and free axes independently.
2. C7 creates a polar panel for each team. Check theta direction, origin,
   angular range and consistent axis transforms.
3. C12 keeps the basemap and eight child circles aligned. Test position,
   centroid and mark-center anchoring under nested clipping.
4. Compare root and child output after translation to common local bounds.
   Exercise empty matches, depth eight and over-limit expansion, then
   compare SVG and draw-list clip order and raster masks.

## Stopping point and deferrals

Stop when existing supported root constructions have a shared child path
or an explicit capability diagnostic. Keep proportional area and a new
placement spelling out of this chunk.

Apply the [shared promotion and validation steps](V1_0_0_PLAN.md#validation-and-promotion-workflow)
before marking this work complete.
