# Algraf 1.0 work plan 7 — Source mode, grouping and tagged blends

Status: Implemented in v1.0.7.

[Roadmap](V1_0_0_PLAN.md) · [Previous](V1_0_6_PLAN.md) · [Next](V1_0_8_PLAN.md) · [Cases](V1_0_0_PLAN.md#regression-matrix) · [Architecture](V1_ARCHITECTURE_CHANGES.md) · [Spec](ALGRAF_SPEC.md#39-structural-algebra-in-10)

## Purpose

Give authors access to the checked product, blend, nest and partition
semantics. A legacy chart should never change direction or duplicate
observations merely because a new CLI was installed.

**Entry condition** — Resolve the [compatibility decisions](V1_0_0_PLAN.md#compatibility-decisions-to-close) after plans 5–6.

**Affected boundaries** — `algraf-syntax`, semantic analysis, driver preparation, editor services, CLI, WASM, static editor assets and reference templates. See architecture §§2.2, 4 and 6.2.

## Must

Status: Implemented. The header selects typed positions, ordered structural groups and tagged observation projection across hosts. See composition.rs and the 1.0 examples.

- Introduce an explicit, document-wide opt-in via the existing source
  header. Carry it through individual chart analysis, editing and rendering.
  Keep legacy header diagnostics, feature gates and unversioned behavior.
- Add contextual `by`, consistent right-key nesting in the new mode and
  top-level blend without an extra pair of parentheses. Preserve legacy
  E1305 and the current physical band order in compatibility mode.
- Make tagged alternatives available to points, independent series and
  statistics. Define generated series lookup, collisions, tuple choices,
  tag order, duplicate labels and metadata. Keep existing `by:` stat keys.
- Expose the chosen order and missing controls and provide migration
  guidance for implicit group, interval-union and dodged histogram cases.
  Include grammar, diagnostics, formatter, examples and tooling together.

## Should

Status: Partly implemented. Debug IR exposes membership and projections. Automatic migration edits remain deferred because style and ordering intent can be ambiguous.

Offer mechanical editor actions for proven band swaps, redundant facet keys,
explicit group insertion and matching ribbon bounds. Preview the typed shape,
series, source and scale scope in hover or IR output. Require manual choices
for ambiguous legacy uses. Formatting alone never migrates a document.

## Acceptance tests

1. C10 yields 16 positions from eight rows. Two identical measurements
   contribute twice, including to Histogram. Test a column named `series`.
2. Check grouped and faceted weather charts, nested families, temporal
   buckets, order ties and missing-value controls. Compare old and new
   grouped bars with the intended operand reversal.
3. Check nested parentheses, bare and quoted `by`, map keys, incomplete
   expressions and multi-chart headers. Verify AST/IR, formatter
   idempotence, completion, hover, actions and UTF-16 diagnostics.
4. Run the legacy corpus without edits and inspect intended migrations.
   Ensure all hosts choose the same mode and preserve source order.

## Stopping point and deferrals

Leave spans and connections for plan 8. Keep unknown syntax recoverable
and undocumented in the current reference until it is accepted. No
automatic migration during formatting.

Apply the [shared promotion and validation steps](V1_0_0_PLAN.md#validation-and-promotion-workflow)
before marking this work complete.
