# Algraf 1.0 work plan 10 — Compatibility and release verification

Status: Implemented in v1.0.10.

[Roadmap](V1_0_0_PLAN.md) · [Previous](V1_0_9_PLAN.md) · [Cases](V1_0_0_PLAN.md#regression-matrix) · [Architecture](V1_ARCHITECTURE_CHANGES.md) · [Spec](ALGRAF_SPEC.md#39-structural-algebra-in-10)

## Purpose

Decide whether 1.0 can be shipped on evidence from the entire pipeline.
Use the same saved fixtures for source compatibility, mathematical
invariants, performance and rendering.

**Entry condition** — Collect evidence from plan 0 onward. Close only when plans 0–9 have test results and outstanding decisions are recorded.

**Affected boundaries** — All workspace crates, browser and editor hosts, templates, examples, README, spec and release metadata. See architecture §§4 and 8.

## Must

Status: Implemented. See the release evidence below and the migration table in §39.

- Keep unversioned and supported 0.x programs on their established meanings
  during migration. Review any correctness-driven output or diagnostic
  differences by fixture. Require explicit opt-in before a valid chart can
  silently change band direction, mark multiplicity or series membership.
- Update CLI AST/IR, diagnostics, LSP, editor services, WASM, editor assets,
  examples, README and split reference templates in the same promotion as
  each implemented surface. Pin byte spans and UTF-16 ranges. Keep browser
  builds independent of native data engines.
- Exit when the migration table, diagnostics, parity tests and visual
  review are complete, all Must statuses cite evidence, and no unimplemented
  syntax is advertised by help, completion or generated references.
- Maintain a table of old input, new form, expected difference and
  migration advice. Retain reproducible failing seeds. Review and
  resolve every provisional rule in §39, including optional features.
- Audit public Rust types, diagnostic codes, JSON outputs and ABI versions
  separately from the source header and npm publication. Confirm
  version stamps only for the actual release.

## Should

Status: Measured on the local native CLI. See the workload table below for scope and limits.

Measure many small partitions, a high-cardinality blend, nested glyphs and
shared-domain planning. Record row visits, plan counts and peak allocation
alongside elapsed time. Add paired tutorial examples for the weather and
city cases once their surfaces ship.

## Acceptance tests

1. Run C1–C12 in the applicable modes plus the algebraic laws and
   counterexamples. Verify the complete earlier example corpus, including
   nested glyphs and native-only formats on supported hosts.
2. Run the workspace checks and standalone WASM build. Exercise the
   browser with virtual files and the native CLI with the same portable
   inputs. Verify unsupported native formats remain diagnosed in WASM.
3. Verify VS Code and Monaco assets, LSP diagnostics and previews,
   generated references, source maps, byte/UTF-16 spans and examples.
4. Compare repeated renders, SVG, metadata, draw-list and raster geometry
   and manually inspect changed PNGs. Report timing, scans and memory
   against plan 0. Review expansion and recursion limits.

## Release evidence

The [migration table](ALGRAF_SPEC.md#398-migration) and the
[implementation map](V1_ARCHITECTURE_CHANGES.md#implementation-map-at-1010)
close the language and architecture decisions. The following are the
repeatable cases used to verify them.

| Plan | Coverage | Evidence |
| --- | --- | --- |
| 0 | C1–C2 | [Analysis tests](../crates/algraf-semantics/tests/analysis.rs) enumerate associations, duplicates, UTF-8 spans and target dimensions. |
| 1 | C3 | [Composition tests](../crates/algraf-render/tests/composition.rs) mutate child and host independently, compare the explicit reduction and cover duplicate hosts, outer references and composite keys. |
| 2 | C4 | The mixed-layer test replaces a high-level range with primitives on both sides of a glyph. The CLI reports the ordered layers. |
| 3 | C5, C7, C12 | The facet placement test checks local slots and coordinate transforms. The old eight-city pie SVG matches `31d97e8` byte for byte. |
| 4 | C6, C9, C11 | The diameter test checks mark and legend units. The Ribbon test checks both domain endpoints and numeric line color. |
| 5 | Position laws | [Position tests](../crates/algraf-semantics/tests/positions.rs) distinguish shape, values, occurrence and order. A distribution that preserves values can still reorder a Path. |
| 6 | C8, C11 | Contradictory facets carry both spans. The missing-cell fixture distinguishes zero, absent values and separate runs. |
| 7 | C10 | The tagged Point fixture emits 16 positions from eight rows, including duplicate measurements. A real `series` column survives. Multi-key histograms, densities and frequency polygons retain their groups. |
| 8 | C9 and connections | [Parser tests](../crates/algraf-syntax/tests/algebra_parser.rs) cover precedence, recovery and spans. Renderer tests cover invalid rows, temporal rectangles, projected connections and zero lengths. |
| 9 | C12 area variant | The grid and projection test measures 24 arcs, 360° totals, Chicago’s 200° middle sector and matching 65+ areas in Seattle and Miami. Separate fixtures check radius, padding, invalid values and keys. |
| 10 | Both source modes | [CLI](../crates/algraf-cli/tests/cli.rs), [LSP](../crates/algraf-lsp/tests/lsp.rs) and [WASM](../crates/algraf-wasm/src/lib.rs) tests pin source selection, IR, byte offsets, UTF-16 diagnostics, previews and pickable endpoints. |

### Compatibility by boundary

- **Source** — Only `"1.0"` and `"1.0.0"` switch the algebra. The release
  number `1.0.10` is not a source version. Legacy glyphs named Arrow or
  Interval keep their old meaning. Explicitly opt in before changing
  nesting direction, expansion or grouping. No formatter migration.
- **Rust** — Downstream struct literals and exhaustive matches need review.
  `ChartIr` adds mode and observation plans, `DeriveIr` carries scope,
  panel and groups, and `GeometryIr` carries traversal. The position module
  defines domains, axis roles and alternatives. Review new algebra, geometry,
  scale and glyph sizing variants. Existing kernels still accept `FrameIr`.
- **JSON and host ABI** — Lossless AST tokens retain byte spans. CLI IR
  adds structural mode, observation labels and sources, layers, physical
  dimension, facet, consumer, traversal and stat scope. Interaction JSON
  stays at version 1. Endpoint Point produces a second entry with an
  `:end` ID suffix. WASM keeps its existing allocation and JSON entry points.
  No new native format dependency enters the browser build.
- **Diagnostics** — E1307 covers conflicting facets, E1308 incompatible
  structural roles or options and E1309 missing opt-in. R0007 summarizes
  dropped endpoints and R0008 covers invalid area inputs or polar totals.
  §26 and the core code registry are checked together. Keep the authored
  span on generated layers.
- **Distribution** — Workspace crates, demo and VS Code are stamped
  1.0.10. Published browser package pins remain `algraf-wasm@0.92.1`
  and `algraf-editor@0.92.0`. Browser verification loads the locally built
  module explicitly. No package publication or downstream updates.

### Validation results

- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace` (1,088 passed), and
  `cargo build -p algraf-cli --locked` passed. Native tests exercise
  Arrow IPC, Parquet and SQLite, including diagnostic paths.
- The release `wasm32-unknown-unknown` library built through
  `npm run build` in `demo/`. Vite reports a chunk-size warning. The
  TypeScript checks in `editors/vscode/`, `editors/monaco/` and
  `packages/wasm/` passed. Both editor grammar copies match the source.
- A Playwright browser loaded the local WASM via the package loader with
  CSV and GeoJSON strings in virtual files. It matched the native CLI’s
  parsed AST JSON, SVG bytes and decoded metadata on all 14 new charts
  plus `scatter` and `nested_insets`. Browser Parquet input returned
  E1020. The embedded language reference reported 1.0.10.
- `algraf check` passed on 190 source files. All 176 earlier programs
  are unchanged. Two consecutive renders of each new program produced
  identical SVG and draw-list bytes. `./examples/generate.sh` covers all
  190 documents, including multi-chart outputs. Both READMEs contain the
  runnable source and SVG for each new chart. The gallery includes all
  190 source listings and all 196 rendered SVGs.
- Visual review covered the new PNGs and the changed legacy output.
  `contour_lines` now draws numeric strokes as colored segments with
  rounded caps. The levels and positions are unchanged. The generator
  now includes `population_point_line` and `event_emitter`, which had
  only SVG snapshots. The refreshed event sidecar already matches the
  plan 0 executable, including positions and legend bounds.

### Workload measurements

Local debug CLI, one warm-up and five measured processes per input.
The table reports median elapsed milliseconds including process startup,
maximum resident memory in MiB from macOS `/usr/bin/time -l`, and
plot and pickable mark counts from `render --metadata`. Resident size
includes runtime overhead. Heap allocation by subsystem remains unmeasured.
All six outputs per workload agreed within each build. These figures are
observations for this machine, without a release performance threshold.

| Input | Plan 0 ms / MiB | Plan 10 ms / MiB | Final plots / marks |
| --- | ---: | ---: | ---: |
| `nested_insets.ag` | 13.6 / 16.6 | 13.7 / 17.0 | 13 / 9 |
| 32 histogram glyphs sharing a bin grid | 16.1 / 16.6 | 34.1 / 17.5 | 33 / 160 |
| 32 small shared-axis facets | 20.5 / 16.4 | 21.0 / 16.4 | 32 / 256 |
| 32 tagged arms on 32 rows | No structural mode | 20.7 / 16.9 | 1 / 1,024 |

To reproduce the generated workloads, number cities `i = 0..31`.
Host positions are `(i % 8, floor(i / 8))` and host n is `1 + i % 5`.
For each city generate eight child rows with `n = 1 + (i + j) % 5`
for `j = 0..7`. Use the plan 0 C3 histogram with width 48, shared scales,
unit bins and boundary zero. Use `Space((n * n) / city) { Point() }`
on the child table with eight facet columns. For choices, use the 1.0
header and a product of x with 32 repeated n arms, mapping Point fill
to series on the host table.

The older histogram is faster because it reuses a single incorrect
host reduction. The corrected result reduces 32 matched selections.
The [bin test](../crates/algraf-render/src/stats/bin.rs)
`shared_bin_domain_visits_the_training_population_once` measures
256 training reads and 256 local value reads. Recomputing that shared
range for every partition would require 8,192 training reads. These
counts cover the bin kernel only. Rendering still incurs matching, layout
and guide work. Projection materialization scales with selected arms and
input width. Limits are 4,096 choices per row, eight nested glyph levels
and a default 100,000 raw marks per layer. The mark budget does not cap
the memory needed to build intermediate tables.

## Stopping point and deferrals

The local sequence runs from `v1.0.0-plan` through `v1.0.10`, with one
version-only commit and lightweight tag per completed plan. No remote
publication is included. The release retains explicit glyph calls.
Place, infix placement, trajectory chains, automated source rewrites
and detailed allocator profiling remain deferred. The [migration table](ALGRAF_SPEC.md#398-migration)
gives the manual decisions for ambiguous cases.
