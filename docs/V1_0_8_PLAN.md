# Algraf 1.0 work plan 8 — Intervals and directed connections

Status: Implemented in v1.0.8.

[Roadmap](V1_0_0_PLAN.md) · [Previous](V1_0_7_PLAN.md) · [Next](V1_0_9_PLAN.md) · [Cases](V1_0_0_PLAN.md#regression-matrix) · [Architecture](V1_ARCHITECTURE_CHANGES.md) · [Spec](ALGRAF_SPEC.md#39-structural-algebra-in-10)

## Purpose

A pair of readings can be two observations, a continuous interval, or a
directed change. Encode that choice in a value consumed by a geometry.
Both endpoints must participate in training.

**Entry condition** — Plan 7 establishes the opt-in mode, precedence framework, groups and traversal.

**Affected boundaries** — Lexer, Pratt parser, AST and format, shape checks, geometry registry, interval and segment lowering, domains, guides, editor surfaces and examples. See architecture §§2.4, 6.1–6.2 and 7.4–7.6.

## Must

Status: Implemented. Typed extents and connections bind bounds and directed endpoints during analysis. Rendering validates data rows before expansion.

- Add the span and connection operators with explicit precedence,
  non-chainability, byte spans, recovery and formatting. Disambiguate
  numeric bounds, qualified names, negative literals and map arrows.
- Require compatible ordered numeric or temporal bounds for an extent.
  Retain direction for equal-shape positions. Define lifting of a single
  connection across a fixed factor and distinguish paired alternatives.
- Bind Interval, Ribbon, Rect, Segment, endpoint Point and Arrow roles.
  Reuse existing segment, rectangle, path and interval-stat machinery.
  Keep directed geometry separate from vector arithmetic.
- Handle invalid bounds, missing endpoints, zero width or length, role
  conflicts and unsupported combinations with precise diagnostics.

## Should

Status: Deferred. Rewriting legacy unions automatically would require proof that every other consuming layer agrees.

Provide safe rewrites for a legacy Ribbon whose explicit endpoints match
the entire domain union. Avoid an automatic edit when additional layers
consume that axis differently.

## Acceptance tests

1. Check C9 in both modes, then a horizontal time interval, two crossed
   extents, a zero-width extent and an invalid reversed pair.
2. Use the four-number and Denver fixtures. Assert both endpoint domains,
   swap direction, preserve zero-length identity and reject mismatched
   endpoint arity. Test a projected origin/destination pair.
3. Compare a faceted ribbon with explicit primitives, and a dumbbell
   with the segment and both endpoint markers. Inspect SVG and PNG,
   draw-list roles, interaction values and clipping.
4. Test chained arrows and spans, each precedence boundary, broken
   punctuation and completion after an incomplete endpoint.

## Stopping point and deferrals

Retain binary directed pairs. Defer trajectory composition, automatic
signed interval reversal, new transform syntax and a separate backend.

Apply the [shared promotion and validation steps](V1_0_0_PLAN.md#validation-and-promotion-workflow)
before marking this work complete.
