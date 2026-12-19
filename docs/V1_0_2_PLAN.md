# Algraf 1.0 work plan 2 — Ordered layer expansion

Status: Implemented in v1.0.2.

[Roadmap](V1_0_0_PLAN.md) · [Previous](V1_0_1_PLAN.md) · [Next](V1_0_3_PLAN.md) · [Cases](V1_0_0_PLAN.md#regression-matrix) · [Architecture](V1_ARCHITECTURE_CHANGES.md) · [Spec](ALGRAF_SPEC.md#39-structural-algebra-in-10)

## Purpose

Replacing a mark with its equivalent primitives should preserve the
validity of surrounding layers. One list must specify the order even
when neighboring layers use different input tables.

**Entry condition** — Plan 1 supplies scoped result bindings to lowerings.

**Affected boundaries** — `analyzer/frames.rs`, `analyzer/lowering.rs`, `SpaceIr`, `SpaceLayerIr`, `render/panels.rs`, `glyph_paint.rs`, `metadata.rs` and CLI IR output. See architecture §§2.5 and 7.9–7.10.

## Must

Status: Implemented. One ordered traversal expands high-level marks and retains the source binding for each following glyph.

- Replace the early glyph branch in `space_with_default` with one
  traversal of source layers. A geometry can lower to several operators
  with separate inputs. Insert its primitives in order at its original slot.
- Attach `On` before expansion. Preserve source spans, annotation context,
  theme, guides, scales, coordinates, projection and view. Keep dependency
  order separate from paint order.
- Make the geometry subset a projection of the authoritative layers.
  Account for scale training, legend discovery, budgets and interactions
  before removing the duplicate stored list.
- Remove the blanket mixed-layer E2201. Preserve E2201 for actual invalid
  glyph arguments and name conflicts.

## Should

Status: Implemented. CLI JSON adds ordered layers with original spans, recursive children and primitive roles.

Expose the originating layer and generated roles in debug IR while
preserving the existing JSON contract or versioning a deliberate change.

## Acceptance tests

1. C4 with LineRange before, after and between glyphs. Compare with the
   equivalent Segment for occupied rows, endpoints, bounds and order.
2. PointRange followed by a glyph followed by LineRange produces a
   segment, a point, the child scene and the final segment in that order.
3. Include histogram annotations, an explicit derive, a lowered layer
   with invalid bindings and valid later siblings. Inspect semantic spans,
   final mark IDs and single-emission diagnostics.
4. Check that a generated table never changes the following glyph's host
   row context, even when both contain a column with the same name.

## Stopping point and deferrals

A mixed stack works in an existing panel. Leave changes to the number,
placement and coordinate systems of child panels to plan 3.

Apply the [shared promotion and validation steps](V1_0_0_PLAN.md#validation-and-promotion-workflow)
before marking this work complete.
