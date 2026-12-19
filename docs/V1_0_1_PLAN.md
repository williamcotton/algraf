# Algraf 1.0 work plan 1 — Scoped statistics and source identity

Status: Implemented in v1.0.1.

[Roadmap](V1_0_0_PLAN.md) · [Next](V1_0_2_PLAN.md) · [Cases](V1_0_0_PLAN.md#regression-matrix) · [Architecture](V1_ARCHITECTURE_CHANGES.md) · [Spec](ALGRAF_SPEC.md#39-structural-algebra-in-10)

## Purpose

A histogram should count exactly the observations visible in its evaluation
context. Its bins can share axes with other histograms without counting
their rows. Use the [two runnable programs](V1_0_0_PLAN.md#the-child-table-regression)
to drive this change.

**Entry condition** — Plan 0 has pinned frame shape and target diagnostics.

**Affected boundaries** — `analyzer/{context,frames,lowering,stats}.rs`, `ir.rs`, `planning.rs`, `render/{derived,row_table,glyph_plan}.rs` and the stat kernels. See architecture §§2.5, 3.2 and 7.7–7.8.

## Must

Status: Implemented. Generated sources and glyph partitions are resolved during planning. See render tests in composition.rs.

- Pass source, inherited partition, row context, order and scale policy
  through ordinary, grouped and blended histograms, FreqPoly, Bin2D, Density,
  count Bar and interval lowerings. Audit inline stats such as Smooth and
  distribution marks too. Retain source dependencies in generated schemas.
- Separate declared chart-wide derives from context-bound generated work.
  Bind results to the correct instance by key or immutable partition identity.
  Keep explicit `by:`, inferred series, facet and glyph keys distinct. Resolve
  collisions with synthetic columns without replacing authored data.
- Exit on C3, named and derived sources, two calls to one glyph, nested and
  composite keys, unmatched/null keys, repeated host rows, local and shared
  scales and identical results between sugar and explicit primitives.
- Preserve the topological order and chart-wide meaning of explicit
  derives. Distinguish a missing result from an empty result. Diagnose a
  missing dependency instead of substituting the primary table.
- Resolve the shared bin grid independently of the count reducer. Preserve
  an output partition address even if the result omits its key columns.

## Should

Status: Deferred. Performance comparison remains separate from the membership checks. Identical match sets reuse one result.

Measure an indexed row selection and a single grouped evaluation on the
same repeated-key fixture. Compare occupied bins before considering reuse.
Keep existing full-column scans available where the complete input applies.

## Acceptance tests

1. Run C3 with the original CSVs, a mutation to child A and a mutation to
   host A. Assert source identity in the IR, occupied bins per city and
   invariant B counts. A change in a shared domain may move the pixels.
2. Repeat for a named table, a declared derived table and a nested child.
   Distinguish an unrelated explicitly bound table from an inherited one.
3. Add the same city under two parents, duplicate hosts, duplicate child
   rows and composite keys with nulls. Ensure matches preserve child order.
4. Compare grouped and blended kernels with explicit expansions. Check
   that synthetic columns cannot shadow source columns or interaction data.

## Stopping point and deferrals

The existing rendering path can execute context-bound stats. Keep the
mixed glyph restriction until the next plan can preserve layer order.
No new grouping tokens or public stat options are needed.

Apply the [shared promotion and validation steps](V1_0_0_PLAN.md#validation-and-promotion-workflow)
before marking this work complete.
