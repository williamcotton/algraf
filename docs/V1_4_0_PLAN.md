# Algraf 1.4.0 — Spatial subdivision

Turn grouped observations into ordinary rows of bounds and midpoints. Authors
can change how a dimension is allocated independently of the marks consuming
it. See [layout algebra](LAYOUT_ALGEBRA.md) and [§15.3.1](ALGRAF_SPEC.md#1531-partition).

## Must

- Resolve ordered, typed splits and infer leaf schemas. Status: Implemented.
- Materialize equal or weighted splits with local denominators and preserve
  observation membership across rounding. Status: Implemented.
- Trace leaf allocations and input rows in `explain` and `--cell TABLE:ROW`. Status: Implemented.
- Cover the precision counterexample, allocation laws, errors, derived input,
  discovery and a runnable chart. Status: Implemented.

## Deferred

Node emission, variable paths, checked constant reduction, public regions,
polar extents and automated proofs remain separate work. Promote each through
the spec, tests, examples and discovery before advertising support.
