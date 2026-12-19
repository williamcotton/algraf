# Algraf 1.0 work plan 9 — Glyph area and keyed placement

Status: Implemented in v1.0.9.

[Roadmap](V1_0_0_PLAN.md) · [Previous](V1_0_8_PLAN.md) · [Next](V1_0_10_PLAN.md) · [Cases](V1_0_0_PLAN.md#regression-matrix) · [Architecture](V1_ARCHITECTURE_CHANGES.md) · [Spec](ALGRAF_SPEC.md#39-structural-algebra-in-10)

## Purpose

A city pie can move from a grid to a projected anchor without changing
its composition. An author can choose quantitative disk area separately
from existing linear viewport diameter.

**Entry condition** — Plans 3–4 provide recursive layout and one trained size mapping. Plans 5–8 establish the typed language.

**Affected boundaries** — Glyph key and sizing analysis, `render/{glyph_plan,glyph_paint,legend,spatial}.rs`, `aes.rs`, polar layout and editor/reference surfaces. See architecture §§3.3–3.4, 6.4 and 7.9–7.11.

## Must

Status: Implemented. Mapped area uses one zero-origin square-root size mapping for placement and quantitative swatches. City map and grid fixtures share the same population scale.

- Model placement on a parent-child edge. Keep glyph calls. Provide a
  direct area mapping with an explicit domain, unit and legend contract.
  Project the center first, then scale and translate the local chart.
- Exit on C12 and paired map/grid tests. Keep each city's slice proportions
  fixed, preserve equal wedge areas for equal counts under the stated
  conditions, and verify total angles, zero, negative, null and padding
  behavior. Check that switching to local scales cannot pool child rows.
- Preserve child-to-host key mapping, composite keys, outward lookup
  and distinct instances for duplicate hosts. Keep scale sharing and
  anchor resolution independent of child counts.
- Define exclusive sizing choices, square-root transform, padding,
  explicit bound policy and quantitative swatches. Keep today's fixed
  and diameter modes available.

## Should

Status: Deferred. A Place alias would duplicate the keyed glyph call without adding placement capabilities. The @ symbol remains mathematical notation.

Evaluate `Place` as a readable layer form over the existing keyed glyph
call. Require identical matching, sizing, clipping, order and diagnostics
after lowering. Keep `@` as mathematical notation at the graphic level.
A second spelling can wait if it adds no clarity.

## Acceptance tests

1. Run the original city example unchanged. In a second fixture, compare
   grid and projected placement with zero padding and an unsaturated
   common area scale. Assert eight pies and three child rows per pie.
2. Verify Chicago's 200-degree middle sector and equal 65+ wedge areas
   in Seattle and Miami despite different angles. Compare local centers
   before and after scaling. Test four times the value for twice the radius.
3. Cover zero and negative host values, zero child totals, mismatched
   units, unmatched and duplicate hosts, clipping and guide suppression.
4. Check nested placements and dictionary key maps. A placed sparkline
   or histogram should use the same edge as the pie.

## Stopping point and deferrals

Defer arbitrary composition syntax and an infix placement operator.
Do not silently reinterpret `size` as area. Record a decision on the
optional Place spelling before completing this plan.

Apply the [shared promotion and validation steps](V1_0_0_PLAN.md#validation-and-promotion-workflow)
before marking this work complete.
