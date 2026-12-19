# Algraf 1.0 work plan 6 — Partitions, traversal and missing data

Status: Implemented in v1.0.6.

[Roadmap](V1_0_0_PLAN.md) · [Previous](V1_0_5_PLAN.md) · [Next](V1_0_7_PLAN.md) · [Cases](V1_0_0_PLAN.md#regression-matrix) · [Architecture](V1_ARCHITECTURE_CHANGES.md) · [Spec](ALGRAF_SPEC.md#39-structural-algebra-in-10)

## Purpose

Distinguish observations grouped in a common frame from members of a
family drawn in separate frames. Treat missingness and order as part of
the analytical claim, independent of how the result is styled.

**Entry condition** — Plan 5 supplies checked shapes and explicit domain and placement roles.

**Affected boundaries** — Semantic partition, ordering and scale policies, `geom/{common,line,stack,bar,polar}.rs`, glyph matching, panel layout and renderer stats. See architecture §§3.2, 3.4, 5 and 7.6–7.7.

## Must

Status: Implemented. TraversalIr differentiates compatibility behavior from typed grouping, stable ordering and gap, omit or zero policies. Grid conflicts carry both spans.

- Preserve explicit groups and distinguish shared-frame grouping from
  separate panels. Translate legacy grid declarations exactly once. Reject
  contradictory sources of membership. Preserve empty grid slots without
  manufacturing observations.
- Distinguish absent combinations, present nulls, invalid values and zero.
  Resolve policy before aggregation, paths, domain training and legend
  collection. Establish deterministic traversal, sorting and tie rules.
- Exit on C8 and C11 plus absent/null/zero fixtures for lines and stacked
  areas, interleaved cities, duplicated rows, ordering ties, and independent
  changes to wrapping, theme, stroke and scale sharing.
- Preserve legacy grouping and stacking defaults in the compatibility
  adapter. Implement proposed defaults against internal typed fixtures.
  Resolve how an explicit layer group refines an inherited group.
- Preserve typed key equality and child-row order. Distinguish the null
  partition class from nonmatching null glyph keys. Specify when an
  expected x-position exists before declaring a row absent.

## Should

Status: Implemented. E1307 points to both declarations and suggests facetColumns for wrap count.

Add an explanation to diagnostics for competing grid and space keys,
including the physical wrap count option. Keep first-appearance category
order independent of display labels.

## Missing-cell baseline

At v0.100.0, take `x * y` with group A equal to 4 on days 1–3 and
group B equal to 3 on days 1 and 3. Vary B's middle observation.
Use `Line(group: g, stroke: g)` and `Area(fill: g, layout: "stack")`
in separate renders. The following results were reproduced locally.

| B on day 2 | Line for B | Stack for B on day 2 |
| --- | --- | --- |
| No row | One segment from day 1 to day 3 | Zero height |
| Row with empty y | Two disconnected runs | Zero height |
| Row with y = 0 | Two segments through the zero position | Zero height |

These inputs produce the same stack outline. Keep the three input states
distinct even when the selected policy produces equal coordinates.

## Acceptance tests

1. C8 under two wrap counts, grid with the same key, conflicting grid
   key, empty grid cell and named-table space. Prove that one group
   never connects to a different group after a resize.
2. C11 with an explicit group and three different strokes. Check the
   selected rows and run boundaries before checking stroke colors.
3. Use two series over days 1, 2 and 3. Keep the first complete. In the
   second, omit day 2, supply a null, then supply zero. Compare line
   runs and stacked areas under each supported policy. Remove day 2 from
   both series to test the absence of a known grid position.
4. Include duplicate x values, equal sort keys, composite keys and stable
   source-order paths. Preserve membership under local training.

## Stopping point and deferrals

Finish with tested internal policies and explicit diagnostics for
conflicts. Expose new policy spellings only with a versioned grammar.

Apply the [shared promotion and validation steps](V1_0_0_PLAN.md#validation-and-promotion-workflow)
before marking this work complete.
