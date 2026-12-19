# Algraf 1.0 work plan 5 — Typed spatial expressions and frames

Status: Implemented in v1.0.5.

[Roadmap](V1_0_0_PLAN.md) · [Previous](V1_0_4_PLAN.md) · [Next](V1_0_6_PLAN.md) · [Cases](V1_0_0_PLAN.md#regression-matrix) · [Architecture](V1_ARCHITECTURE_CHANGES.md) · [Spec](ALGRAF_SPEC.md#39-structural-algebra-in-10)

## Purpose

A frame should specify positions and domains. A consumer should not have
to guess whether a nested source expression means dodging, band layout
or faceting. Establish the types before extending the grammar.

**Entry condition** — The regression suite for the existing lowering and render path passes through plan 4.

**Affected boundaries** — `ir.rs`, `planning.rs`, `analyzer/{frames,properties,stats}.rs`, `registry.rs`, scale and panel consumers, and CLI IR serialization. See architecture §§2.4, 5 and 7.4–7.6.

## Must

Status: Implemented. The semantic frame exposes ordered axes, panel membership and domain roles. PositionIr retains typed choices, extents and connections. GeometryKind::consumer is exhaustive.

- Lower the existing AST into typed positions, domains, ordered axes,
  observations, partitions, placement edges and coordinate transforms.
  Distinguish domain union from tagged observations and from interval
  bounds. Move legacy band, facet and histogram dodge decisions into
  analysis. Remove shape matching from panel selection and scale training.
- Specify how each geometry consumes a shape. Report an incompatible sort,
  an unavailable target and invalid row data at the correct phase.
- Exit when the compatibility corpus uses one representation, all geometry
  families have a capability or explicit rejection, and the [algebraic
  laws](V1_ARCHITECTURE_CHANGES.md#5-equivalence-and-laws) run against the
  typed representation, including negative examples for invalid rewrites.
- Separate possible positions from observed values. Give each choice a
  source occurrence, each extent two ordered bounds and each connection
  compatible endpoints. Distinguish a physical axis from a stat role.
- Provide a path from old source conventions to the checked representation.
  Describe the transitional public IR and debug JSON behavior explicitly.

## Should

Status: Implemented. Legacy FrameIr stays public as the adapter for existing kernels. Choice enumeration is bounded and tested independently of rendering.

Keep both paths available in tests long enough to compare canonical
observations and ordering. Prefer compact choice trees over eager
distribution. Expose inferred kinds on partial, recoverable nodes.

## Acceptance tests

1. Generate both associations of products and blends. Compare dimensions,
   domains, ordered leaves, duplicate tags and source diagnostics.
2. Compare the four [spatial objects](V1_ARCHITECTURE_CHANGES.md#61-four-numbers-four-objects)
   with typed internal fixtures. Verify 4, 2, 1 and 1 observations.
3. Check both distributive laws on compatible same-row alternatives as
   tagged multisets. Assert a sequence counterexample. Verify that reversed
   axes and endpoints differ.
4. Audit categorical and temporal bands, complete-plane facets, the
   grouped histogram, polar and spatial inputs. Verify every current
   geometry kind has a declared capability.

## Stopping point and deferrals

No new source spelling is needed here. Remove legacy shape probes after
all consumers agree. Keep the legacy source adapter for old programs.

Apply the [shared promotion and validation steps](V1_0_0_PLAN.md#validation-and-promotion-workflow)
before marking this work complete.
