# Algraf v1 architecture changes

This document traces the [1.0 changes](V1_0_0_PLAN.md) from v0.100.0
(`31d97e8`) through v1.0.10 and the [1.1.0 cutover](V1_1_0_SPEC.md). The baseline descriptions and transition
steps explain the original design decisions. [§39 of the spec](ALGRAF_SPEC.md#39-structural-algebra-in-10)
defines the shipped language. [§7](#7-algebraic-data-types) gives a
conceptual type catalogue. The table below maps the distinctions to
the implementation, including cases where one Rust record carries several
roles.

[System](#1-system-boundaries) · [Analysis](#2-from-text-to-a-checked-graphic) ·
[Planning and emission](#3-from-a-checked-graphic-to-a-scene) ·
[Tools](#4-tools-and-hosts) · [Laws](#5-equivalence-and-laws) ·
[Cases](#6-worked-cases) · [ADTs](#7-algebraic-data-types) ·
[Tests](#8-verification-by-boundary)

## Implementation map at 1.1.0

Every host uses the same semantic analysis. Header validation checks feature
gates and optional language pins. It never selects a second lowering or render
path. The CLI inspection field `structural` is always true. The workspace
retains the generated boundaries used by Bin2D. Source choices expand to
tagged observations before scale training.

For a grouped histogram, the analyzer resolves the explicit group or generated
series, validates paint against the available keys and selects a
`HistogramLayout`. One grouped bin reduction supplies stack bounds, adjacent
slots and raw counts. [Lowering](../crates/algraf-semantics/src/analyzer/lowering.rs)
chooses rectangle bounds and exchanges the physical roles for horizontal bins.
Facets and `by` affect the population before that choice.


| Boundary | Implemented representation | Where to follow a row |
| --- | --- | --- |
| Syntax | `AlgebraExpr`, `AlgebraOp` and optional document header | [Pratt parser](../crates/algraf-syntax/src/parser/algebra.rs) → [chart analysis](../crates/algraf-semantics/src/analyzer/chart.rs). The lossless tree preserves the written association. |
| Logical position | `DomainIr`, `ScalarIr`, `PositionIr`, `AlternativeIr`, `AxisIr`, `ConsumerIr` | [Position types](../crates/algraf-semantics/src/position.rs) → [role binding](../crates/algraf-semantics/src/analyzer/structural.rs). Existing kernels still take `FrameIr` with checked axis accessors. |
| Observation and traversal | `ObservationIr`, `TraversalIr`, `MissingIr` | [Expansion](../crates/algraf-render/src/render/observations.rs) tracks original row indices separately from generated values. [Grouping](../crates/algraf-render/src/geom/common.rs) compares typed keys and sorts within groups. |
| Sources and reductions | `SpaceDataRef`, `StatScopeIr`, `DeriveIr`, `RowSubsetTable`, `Partitioned`, `BinGrid` | [Selection](../crates/algraf-render/src/render/derived.rs) evaluates declared derives first. Matched rows address generated outputs. A [bin grid](../crates/algraf-render/src/stats/bin.rs) caches bounds by input column within one training population. |
| Placement and order | `SpaceLayerIr`, `GlyphCallIr`, `GlyphMatchIndex`, `PlannedGlyphInstance`, `PlannedLayer` | [Layer expansion](../crates/algraf-semantics/src/analyzer/frames.rs) preserves the source slot. [Glyph planning](../crates/algraf-render/src/render/glyph_plan.rs) resolves keys, host mapping, viewport and clip. |
| Physical panels | `PanelRequest`, `PanelSlot`, `Panel`, `RenderPlan` | [Physical layout](../crates/algraf-render/src/render/panel_space.rs) takes the selected rows and training hints. [Panel planning](../crates/algraf-render/src/render/panels.rs) retains paint order. |
| Emission and tooling | `MarkSink`, `InteractionMark`, CLI IR JSON, source spans | The [metadata collector](../crates/algraf-render/src/render/metadata.rs) and painter resolve the same endpoints. [CLI inspection](../crates/algraf-cli/src/ir_json.rs) reports source, scope, panel and keys. |

The abstract catalogue deliberately names more roles than the public Rust
API. In particular, provenance uses existing source spans and projection
indices. A family path is compiled into a panel key. A placement edge uses
the existing glyph call. Optional migration actions and a second spelling
for placement remain deferred. See [release verification](V1_0_10_PLAN.md).

## 1. System boundaries

### 1.1 What should be possible

Take a histogram of samples, display one copy for each city, then replace
the grid with a map. The data in each copy stays the same. The panel
rectangle changes. If the author shares the y scale, all copies use the
same count domain. Their counts still belong to individual cities.

This example separates five questions that the present frame tree and
rendering code answer in several different places.

| Question | Owner of the answer | Example |
| --- | --- | --- |
| What positions are possible? | Domain and ordered axes | The possible days crossed with a range of values |
| What was observed? | Row mapping and typed observation shape | Two measurements for one day, or one interval |
| Which observations belong together? | Partition and evaluation context | Bin samples separately for each city |
| Where does a graphic go? | Parent-to-child placement | Overlay, grid cell or projected city center |
| How does it become visible? | Coordinate mapping, trained scales and mark plan | A polar fill stack drawn inside a circular clip |

The first two questions are independent. A day and a city can both exist in
the domain while their pair is absent from the observations. An empty
facet can occupy a rectangle without contributing a data row. A shared
scale can contain both endpoints of an interval without inventing a point
between them.

### 1.2 Pipeline

The arrows below carry information. The dependency table that follows
describes actual Rust crate dependencies.

```text
source + optional invocation variables
  │
  ├─ syntax ── lossless CST / typed AST / recovery ────── formatter, AST JSON
  │                │
  │                ├─ driver ── source plan ── data ──── schemas, tables
  │                │                                   │          │
  │                └────────── semantics ◀──────────────┘          │
  │                              │                                │
  │                 resolved expressions + shape checks            │
  │                              │                                │
  │                 ordered layers + scoped stat plans             │
  │                              │                                │
  ├─ editor services ◀── analysis + origins                         │
  │                              ▼                                ▼
  │                 render ── membership and stat evaluation ◀── Table
  │                              │
  │                  domain contributions and training
  │                              │
  │                  root and child panel planning
  │                              │
  │                        RenderScene ────────── interaction metadata
  │                              │
  │                       shared mark emission
  │                         ┌────┴────┐
  └─ diagnostics            SVG    draw list ── scene raster
```

Keep the AST source-shaped so comments, parentheses, bad input and exact
ranges survive. Use the semantic representation to select meanings. Plan
membership and statistics before physical placement. A renderer can size a
glyph only after the parent is trained, but can determine which samples
belong to it much earlier.

### 1.3 Workspace map

Use the twelve members of [Cargo.toml](../Cargo.toml). Names in the middle
column omit `algraf-` and list direct internal production dependencies.
No additional crates or dependency cycles are required.

| Crate | Depends on | Change or preserve |
| --- | --- | --- |
| [algraf-core](../crates/algraf-core/src) | — | Preserve byte spans, related locations and the stable diagnostic registry. |
| [algraf-syntax](../crates/algraf-syntax/src) | core | Add source forms last. Keep contextual names, recovery and formatting lossless. |
| [algraf-data](../crates/algraf-data/src) | core | Keep schema, typed values, views and scans portable. Retain ownership of loaders. |
| [algraf-semantics](../crates/algraf-semantics/src) | core, syntax, data | Own resolution, spatial typing, capabilities, evaluation context and ordered lowering. |
| [algraf-driver](../crates/algraf-driver/src) | core, syntax, data, semantics | Carry feature gates and schema identity through preparation and diagnostics. |
| [algraf-render](../crates/algraf-render/src) | core, semantics, data, driver | Evaluate scoped plans, train encodings and recursively lay out graphics. Retain sinks. |
| [algraf-editor-services](../crates/algraf-editor-services/src) | core, syntax, semantics, driver, data | Expose checked kinds and partitions during partial edits. Build the offline discovery catalog for native and browser clients. |
| [algraf-lsp](../crates/algraf-lsp/src) | core, syntax, semantics, driver, data, editor-services, render | Transport and cache shared analyses. Use the same planner for previews. |
| [algraf-reason](../crates/algraf-reason/src) | core, data, syntax, semantics, render | Inspect typed source spaces and renderer measurements. Construct findings, witnesses and rewrite certificates under the [1.2 contract](V1_2_0_SPEC.md). |
| [algraf-cli](../crates/algraf-cli/src) | core, syntax, semantics, driver, data, render, reason, lsp, editor-services | Present discovery results, export bundled examples and install the project skill alongside existing workflows. |
| [algraf-wasm](../crates/algraf-wasm/src) | core, syntax, data, semantics, driver, render, editor-services | Carry the same model over in-memory files and portable APIs. |
| [algraf-bench](../crates/algraf-bench/src) | core, data | Supply deterministic input workloads. Measure render planning in render or CLI harnesses. |

Keep native formats behind the existing data and driver interfaces. The
language talks about named sources, columns and tables. The renderer may
use typed views, handles, row subsets and aggregates. It never needs a
storage engine, a producer language or a file-format-specific query.

### 1.4 Transition from the current model

| Current pressure point | First safe change | End state and removal criterion |
| --- | --- | --- |
| `FrameIr` also represents multi-input statistics | Normalize products and unions symmetrically at the space boundary. | Separate stat input from renderable axes. Delete frame-shape tests in stat dispatch once all option variants use typed inputs. |
| Nesting can mean a band or panel | Classify the role of the expression. Histogram dodge is explicit. | Consumers receive `AxisIr`, a partition/placement edge or a bin layout. Remove `facet_frame` and related probes. |
| Synthetic derives default to the primary table | Carry the evaluated source and partition into every lowering. | Declared and scoped work have distinct identities and dependencies. Remove the primary fallback. |
| `SpaceIr.layers` and `geometries` can diverge | Expand layers at their source slots. Expose a read-only geometry projection. | One ordered layer list feeds training, guides, metadata and paint. Retire the stored duplicate after callers migrate. |
| Root and child spaces have different planning paths | Extract one panel request with a bounded viewport. | The same planner handles wrap, grid, Cartesian, polar and supported spatial children. |
| Size legend and viewport train independently | Resolve one domain, range and physical unit per scale scope. | Both read a trained handle. Remove independent domain scans, then add area. |

Use an adapter from the old source semantics to the new model. During each
stage compare both paths on the same small fixtures. Remove an adapter
when its last consumer is switched and compatibility tests pass. Avoid
shipping two permanent renderers.

## 2. From text to a checked graphic

### 2.1 Core values and failure boundaries

#### Locations and identities

Keep `algraf-core/src/span.rs` half-open UTF-8 byte ranges. Preserve the
span of each operand, operator and source call even when an associative
chain becomes one node. Internal identities for bindings, alternatives,
layers and instances are deterministic within a document. Avoid offsets
as semantic equality keys. Comments can move an expression.

#### Diagnostics

Use `diagnostic.rs` values and related spans. Put the primary span on the
offending operand, mark, property or second conflicting declaration. Link
to the inferred shape or original declaration. A generated bin column points
back to the histogram and its source argument. A partial editor tree can
carry unknown types. An invalid parent suppresses dependent errors while
valid siblings still receive analysis.

The phase that first knows a fact owns the diagnostic. Use parse errors for
bad tokens, analysis errors for known shape conflicts and aggregated render
diagnostics for invalid rows. Keep E1302 for incompatible marks and E1306
for unsupported high-dimensional positions. See [§39](ALGRAF_SPEC.md#39-structural-algebra-in-10)
for diagnostic allocation. No backend decides that a valid connection
suddenly means a pair of unrelated points.

### 2.2 Syntax and headers

#### Lexing and CST

In [lexer.rs](../crates/algraf-syntax/src/lexer.rs) and `syntax_kind.rs`,
distinguish `..` from decimals and qualified `outer.name`, and `->` from
signed numbers and the existing map arrow `=>`. Preserve comments and
backticks. Read `by` as an operator only after a complete algebra operand.
It remains usable as a column, quoted name or existing named option.
Leave `@` out of the spatial token grammar.

#### Parsing and recovery

Keep [parser/algebra.rs](../crates/algraf-syntax/src/parser/algebra.rs)
as the sole binding-power table for algebra. The order is
`/ .. * + -> by` from tightest to loosest. See §39 for precedence
and non-associative cases. Do not use the Pratt parser's left
association as a substitute for normalization. Keep map values, stat
arguments and glyph key maps in their existing grammars.

`parser/block.rs` handles layer forms. `parser/value.rs` handles settings,
mappings and arrays. `parser/validator.rs` validates the header. Preserve
the delimiter on a missing right operand and keep the next layer parseable.
For a repeated span or connection operator, report the second operator
without discarding its right operand. Preserve removed-call recovery and
E1912 for `transpose(...)`.

#### AST, formatting and versions

Extend `ast.rs` and `ast_json.rs` together. Keep the original spelling and
tree, including redundant groups and operator spans. `format.rs` can adjust
whitespace. It cannot distribute a product, remove significant groups,
change band direction, add a header or turn an existing blend into an
interval. Test parse → format → parse for stable expression trees.

Standalone analysis and whole-document preparation use identical semantics.
A features-only header is valid. Reject unsupported pins during syntax validation
and report the same diagnostic in multi-chart documents and editor snapshots.

### 2.3 Input and preparation

#### Driver

Retain `resolution.rs` and `ChartDataPlan` for primary, caller-provided and
named source resolution before loading. Keep format selection, sniffing,
reader construction, unsupported-format diagnostics and `DriverIo` here.
`loading.rs` and `cache.rs` produce schemas with dependency fingerprints.
A changed named child table must invalidate its dependent analysis or
render even when the primary source is unchanged.

`prepare.rs` carries schemas, data handles and analysis into
the prepared chart. `report.rs` keeps deterministic phase ordering and
partial results. A missing table or failed load cannot masquerade as
an empty, valid partition. Keep invocation substitution before parsing.
Generated derives never trigger a second source lookup on disk.

#### Data

Retain `schema.rs`, `value.rs` and `frame.rs` as the boundary for data
types, nulls, temporal values, typed scans and `Table`. A selected row is
identified relative to its own table. A subset view maps local indices
back to that table. A generated result has a new row space. Copying a
child row number into the result table is incorrect even if both are small.

Keep absent observations out of storage. The grouping or stacking operation
that knows a domain grid can detect an absent cell. Only a present row can
supply an explicit null. Preserve typed keys until labeling, including
temporal precision, large integers, signed zero and composite components.
Use the same comparison for indexing and final equality, and check
collisions rather than equating display strings.

### 2.4 Semantic analysis

#### Bindings and scope

In `analyzer/chart.rs`, `tables.rs`, `context.rs` and `frames.rs`, resolve
chart tables and declared derives in dependency order. Enter each space
with its active source, lexical bindings, enclosing row chain, inherited
scale policy and partition path. Restore all of them on exit and recovery.
Keep lexical `$name` bindings distinct from data columns, glyph names,
synthetic fields and host references.

Resolve each glyph key against the child table and a specific host depth.
The nearest enclosing binding wins, subject to `outer.`. Validate key
shape and type before planning. A nested graphic over a different source
needs its own explicit link. A same-named column alone is insufficient.

#### Normalize, type, then check support

[frames.rs](../crates/algraf-semantics/src/analyzer/frames.rs) currently
calls `build_frame`, `check_cartesian_arity`, `check_facet_variable`,
coordinate checks and lowering. Split the decisions into these passes.

1. Resolve leaves and constants with their domains. Preserve unknown
   schema information separately from invalid syntax.
2. Flatten like products and like blends on both sides in source order.
   Keep one origin per occurrence. Never flatten through a nest, partition,
   span or connection. Do not expand a product of choices eagerly.
3. Infer positional shape, alternative structure, dimensionality and key
   requirements. Validate compatible leaves recursively. Keep a logical
   three-axis product representable.
4. Classify nested bands, facets,
   partition keys, bin slots, overlay and glyph placement once. Check
   conflicting grid declarations here, with both spans.
5. Validate the realization against the coordinate system, layer and
   target. Reject an unsupported 3D plot during analysis. A three-column
   interval stat input is still legal. Distinguish invalid domain pairs
   from unsupported projection/mark combinations.
6. Produce an ordered, checked space. Any unresolved editor-only nodes stay
   out of executable plans. Retain sufficient typed information for hover
   and for explaining why a layer failed.

#### Geometry registry and property validation

Use `registry.rs` for accepted properties, required shape and coordinate
capabilities. `analyzer/properties.rs` checks the resolved shape and
validates any property supplying a positional role. Reject conflicting
sources of the same endpoint. A required property can become unnecessary
when that role is provided by a typed axis. Preserve the explicit property
requirements when the axis supplies only a domain.

| Family | Required input or explicit construction | Downstream responsibilities |
| --- | --- | --- |
| Point, Text, Label, Image, Rug, Tile | Position of supported arity, optionally lifted over choices | Preserve per-occurrence identity. A point on a connection may explicitly project its two endpoints. |
| Line, Path, Area, Smooth | Ordered or orderable samples and resolved groups | Split runs, fit or stack within the group and carry style-independent identity. |
| Bar, Histogram, FreqPoly, Bin2D, HexBin, Density | Measure, category or typed stat tuple | Make count, bin grid, stack, dodge and overlay roles explicit. |
| Boxplot, Violin, Sina | Distribution samples and category keys | Compute summaries per partition and preserve bandwidth safeguards. |
| Interval, Ribbon, Rect | One ordered extent at a position, or two for a rectangle | Use both bounds. Ribbon interpolation belongs to the ordered layer. |
| ErrorBar, LineRange, PointRange, CrossBar | Bounds and optional middle plus orientation | Produce ordered segment, rectangle and point primitives with shared provenance. |
| Segment, Arrow, endpoint Point | Compatible directed pair or explicit endpoint properties | Retain direction through transforms. Directional styling belongs to the mark. |
| HLine, VLine and annotations | Constant or resolved positional role | Include domain contributions and keep the intended source context. |
| Geo, Graticule, projected positions | Geometry or compatible longitude/latitude roles | Use the projection fitted for the overlay group. |
| Glyph | Graphic family, matching rule and host anchor | Produce an edge to a child graphic with bounded placement and local policies. |

Interval and Arrow require typed positions. Both names are reserved for geometries.

#### Coordinates, scales and guides

Keep `CoordsIr`, projection configuration and `CoordinateViewIr`. A
coordinate transform acts on the underlying positions. Polar theta,
start angle, direction and inner radius survive splitting a space into
panels. Projection fitting is scoped to compatible overlays. Zoom affects
the trained viewport, never the statistical input.

`analyzer/scales.rs`, `guides.rs` and `themes.rs` resolve targets against
the correct source. Separate training scope from legend participation,
and axis training from group membership. Preserve chart defaults,
space overrides, glyph-body scale precedence, guide overrides and the
CLI theme override. A physical layout option cannot change a grouping key.

### 2.5 Lowering and statistics

#### Evaluation context

The critical change in [lowering.rs](../crates/algraf-semantics/src/analyzer/lowering.rs)
is to require the context as an input. `stat_derive` currently injects
`Primary`. Density also constructs primary derives directly, and count
Bar restricts its data source. Audit direct constructors as well as helpers.

| Context part | What enters | What leaves |
| --- | --- | --- |
| Source | Primary, named or derived binding and its schema | Explicit input dependency and a distinct output binding |
| Membership | Ancestor keys, local facets, glyph matches, structural groups and statistic-specific groups | Partition address and any projected key columns |
| Observation mapping | Series choices, occurrence IDs, required values, missingness and order | Typed stat roles, contributing identities and output traversal |
| Scale policy | Per-axis and aesthetic sharing plus explicit settings | Training requests scoped independently of aggregate membership |
| Provenance | Source layer, argument spans, inherited event and tooltip bindings | Origin of each synthetic field, primitive and diagnostic |

A stat can change cardinality. Its output schema states which keys and
fields survive. A generated column with a familiar name never acquires
the identity of a user column by accident. Where aggregating away a
field makes an event or aesthetic ambiguous, diagnose that binding.

#### Declared and generated work

Keep explicit `Derive ... from ...` in dependency order. It evaluates over
its declared source and explicit options even when many glyphs consume
the result. Generated work inherits the requesting space. Represent its
scope in the plan before rows are available. For each call site keep the
source binding, partition address and output schema attached to its result.

`analyzer/stats.rs` and `planning.rs` own typed options and schema
construction for both paths. Supply a common grid for groups that are
compared on the same bin boundaries. Keep per-group reducers independent.
Sharing a count axis alone cannot change bin boundaries or counts.
A shared domain can be calculated over **results** after the reductions.

#### Expand a layer at its original position

Replace the glyph-specific early return in `space_with_default` with one
ordered traversal. Bind `On` to its source geometry before expansion.
Retain histogram annotations, scales, guides, view and theme across all
produced layers. Preserve the host source for adjacent marks even when a
generated primitive draws from a derived table.

```text
source        PointRange           pie glyph        LineRange
                │                     │                │
lowered       Segment → Point      child graphic     Segment
input         bounds    middle     keyed child       bounds
paint order      0         1            2                3
```

A single source layer may require several derived tables. Keep those
dependencies separate from paint order. Never relocate every generated
primitive ahead of the glyphs. Once `layers` is authoritative, domain
collection and legend discovery visit the same ordered expansion as paint.

## 3. From a checked graphic to a scene

### 3.1 Evaluation precedes layout

[render.rs](../crates/algraf-render/src/render.rs) already funnels the
entry points through `render_with_backend`. Preserve `RenderOptions`,
borrowed inputs and the private backend boundary. Split what happens
before the scene into decisions that can be repeated safely.

| Pass | Inputs → outputs | Repeat when |
| --- | --- | --- |
| Bind | Supplied tables and explicit dependency order → available sources | An input or declared dependency changes |
| Select | Parent scope, child key rules and row mapping → ordered memberships | An input, key or membership rule changes |
| Evaluate | Input view, mapping and stat options → scoped results | Membership, options, bin plan or source changes |
| Train | Contributions, sharing groups and overrides → trained domains and aesthetic mappings | Contributions or scale policies change |
| Arrange | Domains, guide measures, anchors and bounds → nested panel rectangles, physical ranges and clips | Available space, theme or guide measurements change |
| Emit | Frozen scene → metadata and backend primitives | Output target or scene changes |

A resize can alter pixel ranges and tick density. Repeating legend
measurement cannot count rows twice, issue duplicate warnings or spend
a recursive mark budget twice. These are evaluation boundaries within
a render. Persistent caching is a separate decision.

### 3.2 Tables, partitions and statistics

#### Source lookup and scoped execution

[render/derived.rs](../crates/algraf-render/src/render/derived.rs) currently
seeds one map with named tables, evaluates derives eagerly and falls back
to the primary table on a missing lookup. Make a missing required binding
a diagnostic. Retain one dependency-ordered execution for explicit derives.
Evaluate generated work against a selected view, or execute once grouped
by the full partition key and index the result. The two strategies must
agree on membership, order, empty groups and diagnostics.

Separate input and output identities when a child space consumes a
generated table. The current `space.data == glyph.data` check loses the
child selection on a derived result. A child explicitly bound to an
unrelated table retains its own scope. A derived result of a selected
child carries its partition address even if the displayed schema has
no `city` field.

#### Indexing and row views

Use the existing `GlyphMatchIndex`, `RowContext` and
`render/row_table.rs` mechanisms as starting points. Index composite keys
in child order and validate candidate matches with typed equality.
A glyph null key never matches. Each matching host row creates a distinct
instance. Duplicate child rows are observations. Pooling training rows
across repeated placements may deduplicate the same input identity, never
distinct rows with equal values.

For partitioning on one table, every admitted row belongs to exactly one
key tuple. Key comparison must be an equivalence relation. For glyphs
the host-child relationship is a join, so neither a bijection nor that
partition guarantee is assumed. Keep parent instance IDs in result addresses
when equal child keys occur under different parents.

#### Typed stat kernels

Keep the algorithms in the existing modules. Extend their input and output
contracts where necessary.

| Module under `algraf-render/src` | Change at its boundary |
| --- | --- |
| `stats/bin.rs` | Accept a selected measure or tagged stream, an explicit bin specification and group keys. Distinguish shared edges, stacking and dodging from counts. |
| `stats/density.rs`, `stats/smooth.rs` | Fit within each partition. Keep sampling grids, bandwidth choice and uncertainty bounds explicit. |
| `stats/summary.rs` | Retain reducer groups and outer keys. Keep an empty partition distinct from an observed zero. |
| `stats/primitive.rs` | Preserve source roles and order for step vertices, jitter, intervals, vector endpoints and sampled curves. |
| `stats/zfield.rs` | Preserve partition identity across grids, contours and bands. Generated path IDs are local to the result. |
| `geo_stats.rs` | Keep spatial source dependencies and projection-independent geometry results separate from screen anchors. |
| `stats/util.rs`, `geom/distribution.rs` | Use consistent finite-value and typed grouping rules, including small or empty groups. |

Keep fast paths for full typed columns. A selected view that cannot supply
a contiguous column can use indexed access. Test both paths. Avoid a
full copy of a large named table per panel or a global Cartesian product
of table rows when selecting alternatives.

### 3.3 Training, transforms and guides

#### Position domains

[domains.rs](../crates/algraf-render/src/domains.rs) already extends domains
for Rect, Segment, stacked Area and other marks. Ribbon currently lacks
that contribution. Ask each checked layer for its physical x/y roles.
Include values, both bounds of each valid interval, both positions of
a connection, generated bin edges, stack extrema and relevant baselines.
Track numeric, temporal, categorical and spatial contributions separately.
Train filled stacks on normalized extrema. Compare the contributed positions
with the positions the layer actually maps.

`space.rs` currently resolves a union axis to no individual row value.
In the target model an observation supplies the value, and an axis maps
it. Both members of a blend use a common mapping. An extent contributes
two values and remains one observation. A Cartesian product of two extents
does not force materialization of all points inside a rectangle.

#### Scale scope and order of operations

1. Select applicable scale declarations and resolve chart, space, glyph
   and per-scale training choices. Put independent axes in separate pools.
2. Gather domain contributions from selected results. A fixed axis spans
   the relevant members. A free axis sees one panel. Keep local and shared
   decisions at each nesting level.
3. Apply existing domain, expansion, transform and explicit-limit rules.
   Constrain the visual view afterward. An intentional crop is compatible
   with complete automatic training.
4. Fit physical ranges to the final plot rectangle. Keep stable trained
   handles for guides, mark resolution, interactions and the legend.
   A guide label is presentation data and cannot re-key the observations.

Preserve temporal precision in `space/temporal.rs` and temporal nested
bucket bands. `space/polar.rs` transforms a panel's axes after membership
is known. `render/spatial.rs` and `projection.rs` fit compatible overlays
together. A local pie is drawn in its own screen coordinates even when the
host is projected.

#### Aesthetics and sizing

Unify `render/glyph_plan.rs`'s `mapped_size_domain`,
`mapped_size_pixel_range`, `glyph_size` and `build_size_legend` behind a
trained encoding. Resolve the mapping column on the host and the scale
declaration in its own scope. Match by resolved binding and declared
target. Preserve body-before-chart precedence for matching glyph scales.
Resolve partial bounds against the selected observations once. Give a
legend the same transform and units used for the marks.

| Mapping | Encoded quantity | Legend |
| --- | --- | --- |
| Point size | Existing point radius convention | Radius in the corresponding scale |
| Fixed glyph width and height | Viewport dimensions | No inferred data legend |
| Mapped glyph size | Linearly interpolated viewport diameter | Radius equals half the mapped diameter |
| Proposed glyph area | Circle area proportional to a nonnegative value | Same square-root radius as the graphic |

In `aes.rs`, `render/legend.rs` and `guide/{plan,emit}.rs`, derive legends
from visible mappings. A group-varying continuous stroke needs an explicit
per-segment realization or a diagnostic. A legend for a gradient paired
with an unrelated solid stroke is a failed capability check. Keep local
legend suppression, fixed-domain sharing, deduplication and `legend: false`.
Check units and transform as well as label and domain before merging.

### 3.4 One recursive panel planner

#### Membership and placement

Today [panels.rs](../crates/algraf-render/src/render/panels.rs) can give
a chart grid precedence over a space facet, and
[glyph_plan.rs](../crates/algraf-render/src/render/glyph_plan.rs) builds
a single child panel directly. Resolve one panel family before layout.
The root and every child issue the same planning request with different
bounds and inherited policies.

| Edge | Select | Arrange |
| --- | --- | --- |
| Overlay | One stream or groups in a shared frame | Same plot rectangle in authored layer order |
| Wrap | One indexed family | Deterministic slots and column count |
| Grid | Declared row and column domains | Row-major cells, including empty combinations |
| Keyed graphic | Child matches for each host context | Position, projected centroid or resolved mark center with offsets |

Translate the two grid columns to key declarations during analysis.
Validate them against each eligible source. Keep `facetColumns` a count.
For a matching duplicate key, coalesce it once. Reject incompatible
declarations with a related location. An independent grouping key may
still subdivide the observations inside every cell.

#### Panel and viewport construction

`render/panel_space.rs`, `layout.rs` and `render/panels.rs` share
responsibility for margins, strip and guide measurement, spacing, aspect
and clipping. Preserve the current provisional legend pass. Reuse
evaluated rows and domains between provisional and final layouts.
Recompute local ranges as the rectangle changes. A child fits inside
the parent-provided rectangle, with its own axes and guides. It does
not reserve a second chart title or outer margin.

The glyph edge resolves matching rows, host anchor, viewport size, padding
and clip shape. The child planner receives those bounds plus ancestry,
available budgets, theme, training scope and guide visibility. It can
return several panels. A projection or polar transform belongs to the
relevant panel. A placement edge carries the relationship between panels.

#### Limits and empty results

Check self-reference, indirect cycles and the existing depth limit of
eight. Evaluate recursive mark costs with checked arithmetic, including
choice multiplicity and repeated placements. Charge the final logical
instances once. Keep E2001, E2209 and E2210 distinct. Reject excessive
expansion before allocating a full product. Summarize unmatched glyphs,
invalid rows and absent anchors deterministically. Keep an empty grid
slot different from an unmatched glyph and a failed panel.

### 3.5 Painting and interaction

Use `geom/common.rs` and `geom/line.rs` to consume resolved groups,
traversal and run breaks. `geom/stack.rs`, `bar.rs` and `polar.rs` consume
resolved group order and totals. `geom/rect_tile.rs` and `annotation.rs`
receive checked bound and endpoint roles. A primitive may interpolate
or decorate its input, but cannot repartition the data based on a color
chosen during emission.

Keep `render/glyph_paint.rs` recursive, source ordered and responsible for
balanced clip scopes. A planned primitive receives its own input view and
the panel's trained mapping. This matters when sibling layers use different
derived tables. `render/metadata.rs` visits the same order and uses the
same plot bounds, clipping flags, identifiers and scale handles. Preserve
tooltip, highlight, event and accessibility data. Distinguish overlapping
alternatives and repeated host placements in internal mark identities.

Retain `RenderScene`, the private `RenderBackend` implementations and
`MarkSink`. SVG and draw-list emission consume the same primitives. The
scene raster path consumes the draw list. Keep the CLI's SVG-to-PNG
conversion distinct. Compare coordinates, clips, paint and order within
backend capabilities. Raster text limitations do not justify changing a
domain or omitting a panel. Future Arrow heads can use existing paths and
polygons. No new executable SVG content is necessary.

## 4. Tools and hosts

### 4.1 CLI and embedding

- Keep `cmd_ast.rs` lossless and data-free. In `cmd_ir.rs` and
  `ir_json.rs`, expose resolved shape, source, partition, training scope,
  placement and synthetic origins without serializing input rows. Provide
  stable labels for generated nodes. Deliberately version a breaking
  JSON change or retain a compatibility projection.
- `cmd_check.rs` and `cmd_render.rs` share target-capability checks.
  Preserve human and machine-readable diagnostics, including source
  coordinates. Check must catch structural failures without rendering.
- Use the existing `render/embed.rs` entry and options path with injected
  I/O. Preserve document selection, invocation variables, asset restrictions
  and deterministic error handling.
- When a feature ships, update `ALGRAF_LANGUAGE.md` or `ALGRAF_TOOLING.md`
  under `crates/algraf-cli/templates`, compose `ALGRAF_LANG.md`, then
  check `algraf init` and browser language-reference responses together.

### 4.2 Editor services and LSP

- `document.rs`, `analysis.rs` and `service.rs` keep parse state,
  schema resolution and partial semantic facts together. Bind hovered
  source nodes to normalized occurrences, including the right-hand arm
  of a blend. Invalidate dependent previews after named-source edits.
- `completion.rs`, `signature.rs`, `hover.rs` and `inlay.rs` read the
  checked shape and registry. Explain whether a space has values, extents
  or endpoints, which keys group it and how many positions one row emits.
  Offer the same operators in every document.
- `navigation.rs`, `symbols.rs`, `semantic_tokens.rs` and
  `code_actions.rs` distinguish synthetic and authored fields. Never
  rename a real column when selecting its generated namesake. Offer
  changes only with unambiguous scope and equivalent meaning.
- `positions.rs` and `diagnostics.rs` convert byte spans at the protocol
  boundary. Test multibyte names and surrogate pairs. `algraf-lsp` owns
  transport, document versions and preview scheduling in `backend.rs`
  and `preview.rs`. Discard stale previews. Keep language logic shared.

### 4.3 Browser and editor assets

Use `algraf-wasm/src/lib.rs` for the portable entry points. Preserve
in-memory `DriverIo`, virtual files, structured diagnostics, unknown-schema
editing, and the versioned interaction and draw-list contracts. Exercise
rendering and editor features with the same fixture set. Do not enable
native filesystem, Arrow, Parquet or SQLite dependencies.

Update the canonical TextMate and configuration files in `editors/assets`
with a syntax promotion. Run `node scripts/sync-editor-assets.mjs` for
VS Code and Monaco. Keep the extension thin. Validate the demo against
the intended runtime and record whether it uses a local WASM artifact or
published packages. Never assume the local Rust version is published.

### 4.4 Performance evidence

Use `algraf-bench` for deterministic fixtures, the render timing harness
for plan work and existing parity tests for correctness. Measure a single
large group, many small groups, repeated keys, a deep child chain and two
independent alternatives. Record counts of source scans, stat evaluations,
domain contributions, planned panels and emitted primitives. A second
layout pass should change only layout-dependent work. Compare typed-column
and row-view output before relying on a new fast path.

## 5. Equivalence and laws

### 5.1 What counts as equal?

Compare the least structure sufficient for the claim. A normalized shape
can be tested with a schema alone. Observations need data. A path needs
an order. A rendering needs layout and paint choices as well.

| Equivalence | Compare | Insufficient evidence |
| --- | --- | --- |
| Shape | Ordered dimensions, structural roles, compatible leaf kinds | A matching axis count |
| Domain | Possible coordinates, bounds, category ordering and transforms | The same number of rows |
| Tagged multiset | Source row, occurrence, key path, values, missing states and multiplicity, up to a declared bijection of tags | Equal minima and maxima |
| Sequence | All multiset information plus within-group traversal, ties and run breaks | Equal counts and group labels |
| Plan | Layer order, scoped results, fitted domains, placement and clips | Equal flattened mark count |
| Presentation | Geometry, visible styling, metadata and backend-specific guarantees | A visually similar PNG |

When a rewrite supplies an occurrence correspondence, use it consistently
for labels, ordering, interaction identities and groups. Comparing tags
modulo renaming is insufficient if their displayed names change. Check
diagnostic spans against each original source separately.

### 5.2 Property tests and counterexamples

Use well-typed expressions over finite fixtures. Keep failing seeds small
enough to show the counterexample alongside its source and canonical form.

| Operation | Law and preconditions | Negative test |
| --- | --- | --- |
| Product | Flattening either association gives the same ordered axes. `dim(A * B) = dim(A) + dim(B)`. Swapping twice restores the pair. | Swapping once changes physical orientation. Crossing columns never cross-joins different source rows. |
| Blend | Compatible arms share dimension. Regrouping preserves occurrence order. A typed empty stream is a multiset identity. | `A + A` has twice the observations even if the bound domain is unchanged. Do not sort or deduplicate arms. |
| Distribution | For independent choices on the same source and membership, both left and right distribution preserve the tagged multiset under the induced correspondence. | Factored and expanded traversals can differ. A path, floating reduction or overpaint can observe that difference. |
| Span | For valid ordered bounds, lower and upper recover the inputs. Reconstructing the span recovers the interval, including equal endpoints. | A reversed bound is invalid. A pair of alternatives does not contain its midpoint. |
| Connection | Start and end project back to their inputs. Reversing twice restores the pair. In a numeric plane, reversing negates displacement. | A reversed arrow usually differs. A net displacement does not preserve a trajectory. |
| Partition | Typed key equality is reflexive, symmetric and transitive on admitted keys. Disjoint classes reconstruct the input multiset. Repeating a key adds no split. | A keyed placement may repeat a child for several hosts. Missing keys need an explicit rule. |
| Nest | For a given eligible stream, grouping and nesting by the same key have the same members. Their physical frames differ. | Nesting is directional. Reassociating a hierarchy can change key dependencies. |
| Overlay | Ordered concatenation is associative with an empty layer list as identity when the frame, training scope and composition boundary stay fixed. | Opaque paint is order-sensitive. Independent retraining or intermediate rasterization breaks the premise. |
| Placement | Matching, followed by local scaling and translation, preserves the anchor of a centered child. Changing grid to map preserves local contents. | Scaling after translation moves the anchor. A product of N families and N positions gives N² candidates. |
| Lowering | Replacing sugar by its checked expansion preserves surrounding layer validity, positions, domains, grouping and order. | Moving a generated layer across a glyph changes occlusion and events. |
| Layout and style | Wrapping, spacing or constant paint changes preserve explicitly resolved membership and statistics. | Legacy implicit color grouping requires an explicit migration. |
| Training | Every eligible position fits its automatic domain and the legend samples the exact encoding used for paint. | Explicit cropping, invalid rows and pixel stroke widths are separate concerns. |

Identities such as the empty stream or zero-axis product can be internal
test values. They need no source spelling. These laws constrain valid
rewrites. They do not require an optimizer.

## 6. Worked cases

Expressions here include mathematical notation for placement. The
[release plan](V1_0_0_PLAN.md#baseline-and-acceptance-cases) contains
executable baseline programs.

### 6.1 Four numbers, four objects

Take one row with `x0 = 1`, `x1 = 4`, `y0 = 2`, `y1 = 5`.

```text
(x0 + x1) * (y0 + y1)    (x0 * y0) + (x1 * y1)
5  •        •             5           •
2  •        •             2  •
   1        4                1        4
four independent choices  two paired alternatives

(x0 .. x1) * (y0 .. y1)  (x0 * y0) -> (x1 * y1)
5  ┌────────┐             5           ↗
   │        │                      ╱
2  └────────┘             2  •───╱
   1        4                1        4
one closed rectangle      one directed connection
```

Each alternative has its own occurrence path. With independent blends,
the path has one choice per factor. With paired alternatives, choosing
the first pair chooses both components together. A rectangle supplies
extents. A connection supplies two ordered positions. Neither consumes
four independent observations.

### 6.2 Weather, order and grouping

For one city, take Monday 50–70 and Tuesday 54–74. The natural traversals
below are valid witnesses to why distributivity needs a qualifier.

| Expression | Traversal of (day, tag, value) |
| --- | --- |
| `day * (low + high)` | Mon low 50 → Mon high 70 → Tue low 54 → Tue high 74 |
| `(day * low) + (day * high)` | Mon low 50 → Tue low 54 → Mon high 70 → Tue high 74 |

An unordered comparison sees the same four tagged positions. A consumer
that joins all four in emission order draws a zigzag in the first case
and two rising runs joined by a return edge in the second. A series-aware
Line draws two separate runs. Use explicit ordering within the intended
partition when sequence matters. Sorting across a partition boundary
does not make crossing it valid.

For three cities and five complete days per city, `(day * high) by city`
yields three groups of five in one plot. `(day * high) / city` yields
the same three groups in three panels. `(day * (low .. high)) / city`
gives five intervals per panel. The value 63 belongs to Tuesday's
[54, 74] interval, although neither observation in Tuesday's blend is 63.
A Ribbon interpolates consecutive valid bounds. The interval contains
no instruction to interpolate over time.

To compare Monday and Friday, reshape to one row per city with two
coordinate pairs. Denver's movement from (43, 71) to (31, 51) has
displacement (−12, −20). Reversal changes the sign. The intermediate
Wednesday position (46, 76) cannot be recovered from either pair of
displacement components. Keep chained connections out of the first
grammar until their intermediate positions have a contract.

### 6.3 A histogram per city

Follow [case C3](V1_0_0_PLAN.md#the-child-table-regression) through the
three independent contexts.

| Stage | Host A | Host B |
| --- | --- | --- |
| Keyed selection | `samples` rows 0, 1, 2 | `samples` rows 3, 4, 5 |
| Stat input | 1, 1, 1 | 2, 3, 4 |
| Occupied bins, width 1, left closed | [1, 2) → 3 | [2, 3) → 1, [3, 4) → 1, [4, 5) → 1 |
| Shared y training | Count domain includes 0 and 3 | Same domain, bars reach count 1 |
| Local y training | Count domain includes 0 and 3 | Count domain need only include 0 and 1 |
| Placement | Viewport at the first host point | Viewport at the second host point |

The generated derivation reads `samples`, groups by child city and produces
a scoped bin table. Each Rect consumes its own bin table or selection.
Changing only the unused host column `n` cannot change any stage.

### 6.4 City pies on a map

Use [the chart](../examples/inset_city_pies.ag),
[host locations](../examples/inset_cities.csv) and
[child counts](../examples/city_population_mix.csv). Its existing size
mapping uses diameter. The proportional-area version is a separate design
case. No primitive Pie mark is needed.

```text
count by age group ── normalize within city ── polar stack ── G[city]
                                                               │
                                      match on city ───────────┤
                                                               ▼
longitude × latitude ── common Albers USA fit ── P[city] ── local viewport
                                                               │
population ── one area scale ── radius ────────────────────────┘
```

There are eight host cities and 24 child rows. Each city matches three
age groups, giving eight pies. A cross of eight whole graphics with eight
anchors would give 64 placements. A grid version keeps the keyed child
results and substitutes a cell for each anchor.

For city c let N be its population in people and n the count of a group
in people. The child CSV uses thousands, so multiply by 1,000 for this
comparison. For nonnegative counts summing to N > 0, the angular sweep
is `2π n / N`. Chicago's middle group has `1500 / 2700` of a turn, or
200 degrees. All sweeps sum to one turn.

For a common positive constant k, choose `r = k √N`. Project the city
center p in the common basemap fit. Place a unit-disk point u at
`p + r u`. The other order would produce `r p + r u` and move the city.
The area of a full pie wedge is `π r² n / N = π k² n`. Seattle and Miami
each have 90,000 people in the oldest group. Their angles differ and the
wedge areas agree.

This guarantee assumes a zero-origin area mapping, common k, no saturation,
a full disk and the actual painted radius. The current example has
`padding: 1` and a nonzero minimum diameter. Keep it as the legacy control.
Use zero padding and no minimum diameter in the quantitative test. If the
child total differs from host population, angles still normalize within
the child, but equal absolute counts need not have equal areas.

## 7. Algebraic data types

This is the proposed vocabulary at the boundaries above. It describes
sums, products and invariants, independent of storage layout. **Retain**
means an existing concept can serve as-is. **Revise** means its shape or
responsibility changes. **Add** means the distinction is new in this model.
Existing records are abbreviated to the fields relevant to composition.
The current Rust declarations remain authoritative for unchanged details.

In the sketches, `|` separates alternatives, braces form a record, commas
pair values, `T?` is optional, `[T]` is ordered, `T+` has at least one
member and `T²⁺` has at least two. `Id<X>` denotes a distinct identity
for X. Ordinary scalar, pixel, color, path, span and index types have their
usual meanings. Recursive references describe finite trees or acyclic
references. No constructors below imply additional public syntax.

| Start here | Type families | Related plans |
| --- | --- | --- |
| [Source](#71-source-diagnostics-and-provenance) and [syntax](#72-syntax) | Locations, recovery, origins, feature gates and operators | [0](V1_0_0_PLAN.md), [7](V1_0_7_PLAN.md) |
| [Data](#73-sources-fields-and-row-identities) and [derivations](#78-derivations-and-lowerings) | Fields, row views, scoped stat inputs and outputs | [1](V1_0_1_PLAN.md) |
| [Graphics](#79-graphics-layers-and-placement) and [marks](#710-geometry-properties-and-interactions) | Ordered expansion, keyed edges, viewports and events | [2](V1_0_2_PLAN.md), [9](V1_0_9_PLAN.md) |
| [Panels](#712-panel-plans-scenes-and-outputs) and [scales](#711-scale-requests-domains-transforms-and-legends) | Ancestry, clips, training pools and units | [3](V1_0_3_PLAN.md), [4](V1_0_4_PLAN.md) |
| [Logical types](#74-logical-domains-spatial-sorts-and-expressions) and [frames](#75-physical-frame-coordinate-system-and-capability) | Products, alternatives, extents, connections, bands and target support | [5](V1_0_5_PLAN.md), [8](V1_0_8_PLAN.md) |
| [Observations](#76-observation-values-provenance-and-order) and [partitions](#77-partition-and-evaluation-context) | Identity, traversal, missing cells, grouping and evaluation scope | [1](V1_0_1_PLAN.md), [6](V1_0_6_PLAN.md) |
| [Host projections](#713-metadata-and-editor-projections) | Metadata, editor facts and migration | [10](V1_0_10_PLAN.md) throughout |

### 7.1 Source, diagnostics and provenance

**Retain** core location and diagnostic values. **Add** occurrence and
generation identity in semantics. Related locations refer to source, even
when several primitives share one origin.

```text
Span              = { startByte, endByte }
Severity          = Error | Warning | Information | Hint
RelatedSpan       = { span, message }
Diagnostic        = { code, severity, message, span, related:[RelatedSpan], help? }
ReportPhase       = Parse | Load | Semantic | Render
Located<T>        = { value:T, span:Span }
Resolution<T>     = Known(T) | PendingSchema(Span) | Invalid(DiagnosticCode, Span)
SourceOccurrence  = { id:Id<Occurrence>, node:Id<Syntax>, span:Span }
Origin            = Authored(SourceOccurrence)
                  | Generated { from:SourceOccurrence, role:GeneratedRole, ordinal }
GeneratedRole     = SeriesTag | GroupKey | StatTable | StatField | BinEdge
                  | StackBound | DodgeBound | IntervalBound | Middle
                  | Endpoint | Vertex | Primitive | Axis | Guide | Child
```

### 7.2 Syntax

**Revise** the lossless syntax views. `By` is contextual. The two punctuation
tokens are additions. `Place` is a candidate layer form. Semantic
invalidity of a recovered call is independent of its syntax shape.

```text
AlgebraToken      = Ident | QuotedIdent | Number | LParen | RParen
                  | Star | Plus | Slash | DotDot | ThinArrow | ContextualBy
AlgebraOp         = Cross | Blend | Nest | Span | Connect | Partition
Name              = Bare(Text) | Quoted(Text) | Qualified(qualifier, field)
AlgebraExpr       = Name(Name) | Constant(NumberLiteral)
                  | Binary { left:AlgebraExpr, op:Located<AlgebraOp>, right:AlgebraExpr }
                  | Paren(AlgebraExpr) | RecoveredCall(Name, AlgebraExpr?)
                  | Error(Span)
ValueExpr         = Algebra(AlgebraExpr) | Literal | Stdin | Variable | Array
                  | Map | Call | Error
LayerSyntax       = MarkCall | GlyphCall | PlaceCall | EventAttachment
SpaceItem         = Layer(LayerSyntax) | Scale | Guide | Theme | Let | Error
ChartItem         = Space | Table | Derive | Glyph | Layout | Scale | Guide
                  | Theme | Let | Error
SourceHeader      = { version:LanguageVersion?, features:[FeatureName]? }
```

### 7.3 Sources, fields and row identities

**Retain** storage-independent data types and source distinctions.
**Add** scope-aware result bindings and typed identities. A field ID
includes its owning source. A generated identity is independent of its
display label.

```text
DataSourceIr      = Path | GeoJson | TopoJson | Shapefile | Parquet
                  | Sqlite | Stdin | Table | Missing
SpaceDataRef      = Primary | Table(Name) | Derived(Name)
DataType          = Boolean | Integer | Float | Temporal | String
                  | Geometry | Mixed | Unknown
ColumnView        = Bool | Int | Float | Temporal | String | Geometry
SourceBinding     = Declared(SpaceDataRef) | Generated(Id<Derivation>)
FieldRef          = Column { source:SourceBinding, column:ColumnRef }
                  | Synthetic { owner:Id<Occurrence>, role:GeneratedRole, ordinal }
ColumnRef         = { name, dtype:DataType, span }
FieldDef          = { field:FieldRef, label, dtype:DataType, nullable, origin:Origin }
Schema            = [FieldDef]
RowId             = { source:SourceBinding, index }
HostRef           = { depth, field:FieldRef, span }
KeyAtom           = Bool | Integer | FiniteFloat | Temporal | Text | NullGroup
KeyTuple          = KeyAtom+
RowSelection      = All | Indices([Index]) | Empty
TableView         = { source:SourceBinding, instance:InstancePath, rows:RowSelection }
RowContext        = { current:RowId, ancestors:[RowId] }
```

`NullGroup` can represent an explicit missing-key class for partitioning.
It cannot participate in a glyph join. `HostRef.depth = 0` selects the
current host. Greater depths preserve the exact resolved ancestor.

### 7.4 Logical domains, spatial sorts and expressions

**Add** a distinction between a possible domain, a value's shape, the
expression producing it and the arrangement of axes. A checked expression
carries a sort. A transform can change physical coordinates without
changing the row mapping.

```text
DomainKind        = Numeric | Temporal | Categorical | Boolean | Spatial | Unknown
ScalarRef         = Field(FieldRef) | Constant(ScalarValue)
ScalarValue       = Integer | FiniteFloat | Temporal | Text | Bool
DomainIr          = Column(FieldRef) | Constant(ScalarValue)
                  | Union(DomainIr²⁺)
                  | Interval { lower:ScalarRef, upper:ScalarRef }
                  | Endpoints { start:ScalarRef, end:ScalarRef }
PositionType      = Scalar(DomainKind) | Product(PositionType²⁺)
SpatialType       = Position(PositionType) | Extent(DomainKind)
                  | Connection(PositionType) | Product(SpatialType²⁺)
                  | Alternatives(SpatialType)
SpaceType         = Plain(SpatialType)
                  | Grouped { key:KeyType, member:SpaceType }
                  | Indexed { key:KeyType, member:SpaceType }
KeyType           = DomainKind+
TypedExpr         = { node:SpatialExpr, shape:SpatialType, origin:Origin }
SpatialExpr       = Value(ScalarRef) | Cross(TypedExpr²⁺) | Blend(BlendArm²⁺)
                  | BandPosition { inner:FieldRef, within:KeyRef+ }
                  | Span { lower:ScalarRef, upper:ScalarRef }
                  | Connect { start:PositionExpr, end:PositionExpr }
PositionExpr      = Scalar(ScalarRef) | Tuple(PositionExpr²⁺)
BlendArm          = { id:Id<Occurrence>, label, value:TypedExpr }
SpaceExpr         = Observations(TypedExpr)
                  | Partition(SpaceExpr, KeyRef+) | Nest(SpaceExpr, KeyRef+)
                  | Transform(CoordinateMap, SpaceExpr)
```

Canonicalize a pure tuple of scalar positions as
`Position(Product(...))`. Use the outer product sort for mixed components,
such as a day and an extent. A connection requires matching endpoint
types. A choice has a common member shape and keeps every occurrence.
`DomainIr.Union` is only the combined range of possible values.

Use the following lifting rules to keep intermediate values composable.

| Construction | Checked result |
| --- | --- |
| Position crossed with extent | Product with one extent role. Preserve which axis owns the bounds. |
| Two extents | Product with two extent roles. No implied drawing order. |
| Alternatives crossed with a compatible factor | One product per choice for the same row. Two choice factors use their ordered choice pairs. |
| Position crossed with a connection | Copy the fixed factor into both endpoints, preserving axis order. Reject a second independent connection. |
| Compatible positions combined by blend | One choice over a common shape. Reject an extent blended with a plain position. |
| Grouped member nested by a key | Family of grouped members. Keep each group's order inside its enclosing family. |
| Product or blend across separate families | Require a common membership context. Never infer a join or produce a cross-table product. |

### 7.5 Physical frame, coordinate system and capability

`FrameIr` exposes `Vector | Cartesian | Nested | Union | Invalid`
to rendering kernels. Union is internal to generated domains. A checked frame contains ordered
axes. Recovery states belong to `Resolution`.

```text
AxisIr            = Domain(DomainIr)
                  | NestedBands { outer:FieldRef, inner:FieldRef+ }
                  | TemporalBands { bucket:FieldRef, cadence, inner:FieldRef+ }
FrameIr           = { axes:AxisIr+, observations:TypedExpr }
AxisRole          = Position | Lower | Upper | Start | End | Baseline
CoordinateMap     = Cartesian | Polar(PolarSpec)
                  | Projected { projection:ProjectionRef, input:SpatialInput }
ProjectionRef     = Default | Alias(Text) | Definition(Text)
SpatialInput      = Geometry(FieldRef) | LonLat(FieldRef, FieldRef)
PolarSpec         = { theta:PolarThetaIr, innerRadius, startAngle, direction }
PolarThetaIr      = X | Y
PolarDirectionIr  = Clockwise | CounterClockwise
CoordinateViewIr  = { zoomX:AxisViewDomainIr?, zoomY:AxisViewDomainIr?, aspect? }
AxisViewDomainIr  = { min?, max? }
GeometryInput     = Position | OrderedSamples | Distribution | BinInput
                  | OneExtent | TwoExtents | DirectedPair | Annotation
                  | GeometryColumn | GeographicPair | GraphicAnchor
Capability        = Supported | NeedsLowering(GeneratedRole)
                  | UnsupportedShape | UnsupportedCoordinateMap | UnsupportedTarget
```

`CoordinateMap` wraps the information in the existing `CoordsIr` and
projection fields. The typed source can have higher dimension than the
supported target. An interval on one axis contributes one dimension.
A connection has its endpoint's arity.

### 7.6 Observation values, provenance and order

**Add** row-level values separate from syntax and domains. Alternatives
produce one observation per selected branch. The choice path records
the left-to-right occurrences, including identical measurements.

```text
Cell<T>           = Present(T) | Null | Absent | Invalid(InvalidValue)
InvalidValue      = NonFinite | ReversedBounds | InvalidKey | OutsideTransform
                  | NegativeArea | NonPositiveTotal
Position          = Scalar(ScalarValue) | Tuple(Position²⁺)
Interval<T>       = { lower:T, upper:T }
Connection<T>     = { start:T, end:T }
SpatialValue      = Position(Position) | Extent(Interval<ScalarValue>)
                  | Directed(Connection<Position>) | Product(SpatialValue²⁺)
Choice            = { blend:Id<Occurrence>, arm:Id<Occurrence>, label }
ChoicePath        = [Choice]
Provenance        = Input(RowId) | Result { result:ResultKey, row:Index }
ObservationId     = { source:Provenance, choices:ChoicePath, ordinal }
Observation       = { id:ObservationId, value:Cell<SpatialValue>, order:OrderKey }
OrderKey          = { sourceOrder, branchOrder, resultOrder }
Traversal         = Source | RowMajor | ArmMajor
OrderPolicy       = Emission(Traversal) | ByX | ByAngle | Explicit(SortKey+)
SortKey           = { field:FieldRef, direction:Ascending | Descending }
MissingAction     = Gap | Omit | Zero | Reject
MissingPolicy     = { absent:MissingAction, null:MissingAction, invalid:MissingAction }
Run               = { group:KeyTuple?, observations:ObservationId+ }
```

The validity constraints on `Interval` and `Connection` belong to the
checked constructors. `Zero` is available only for a declared quantitative
role. It cannot repair an invalid projection or reverse bounds.

### 7.7 Partition and evaluation context

**Add** structural partitions and scoped training. Keep grouping, indexed
families, host matching and scale sharing as distinct types. A sequence
of steps preserves the nesting hierarchy.

```text
KeyRef            = Field(FieldRef) | Series(Id<Occurrence>) | ChoiceTuple
KeyOrigin         = Structural | LayerGroup | StatBy | Facet | GlyphKey | GeneratedSeries
HistogramLayout   = Stack | Overlay | Dodge
GroupIr           = { keys:KeyRef+, origin:KeyOrigin, span }
PartitionStep     = Group(GroupIr) | Family(GroupIr) | Match(GlyphKeyIr+)
PartitionIr       = { steps:[PartitionStep] }
Member            = Group(KeyTuple) | Panel(KeyTuple) | Host(RowId, KeyTuple)
InstancePath      = [Member]
PartitionAddress  = { scope:Id<Scope>, members:InstancePath }
Sharing           = Shared | Local
FacetScaleModeIr  = Fixed | FreeX | FreeY | Free
ScalePolicy       = { x:Sharing, y:Sharing, aesthetics:[(ScaleTarget, Sharing)] }
EvaluationContext = { data:SourceBinding, partition:PartitionIr, hosts:[SourceBinding],
                      order:OrderPolicy, missing:MissingPolicy, scales:ScalePolicy }
EvaluationSlice   = { address:PartitionAddress, view:TableView,
                      host:RowContext?, observations:[ObservationId] }
```

`EvaluationContext` is symbolic during analysis. `EvaluationSlice` is a
runtime selection. A sharing choice cannot change that selection.
`Group` and `Family` use the same classifier and have different placement.

### 7.8 Derivations and lowerings

**Revise** inputs and result identity. **Retain** existing typed stat
options, defaults, reducer restrictions and deterministic schema order.
Stat inputs have named roles independent of the axis count.

```text
StatInput         = Measure(FieldRef) | Measures(FieldRef+)
                  | Alternatives(TypedExpr) | GroupedMeasure(FieldRef, KeyRef+)
                  | XY(x, y) | XYZ(x, y, z) | Bounds(position, low, high)
                  | Endpoints(start, end) | Vector(position, components)
                  | Categories(KeyRef+) | Spatial(FieldRef)
StatCallIr        = { input:StatInput, options:StatOptionsIr, origin:Origin }
DeriveScope       = Declared(name, source:SpaceDataRef)
                  | Scoped(layer:Id<Layer>, context:EvaluationContext)
DeriveIr          = { id:Id<Derivation>, scope:DeriveScope, stat:StatCallIr,
                      dependencies:[SourceBinding], output:Schema, origin:Origin }
ResultKey         = { derivation:Id<Derivation>, address:PartitionAddress }
ResultBinding     = { key:ResultKey, view:TableView, carriedKeys:[FieldRef] }
BinPlan           = { edges, closed:BinClosedIr, interval:BinIntervalIr?, layout:BinLayout }
BinLayout         = Single | Overlay | Stack | Dodge
LoweredLayer      = { source:Id<Layer>, derives:[DeriveIr], layers:[SpaceLayerIr] }
```

The following groups cover the existing stat option families and their
payloads. `StatKind::Boxplot` exists in the baseline enum without a matching
`StatOptionsIr::Boxplot` constructor. Keep distribution planning explicit
until an actual derive contract is promoted.

```text
StatOptionsIr     = Bin(BinSpec) | Bin2D(bins?) | HexBin(bins?)
                  | Summary2D(grid, reducer) | SummaryHex(bins?, reducer)
                  | ContourLines(levels) | ContourBands(levels)
                  | Density2D(bandwidth?, grid)
                  | Density2DContours(bandwidth?, grid, levels)
                  | Density2DBands(bandwidth?, grid, levels)
                  | Distinct | Ecdf | Qq(distribution, reference)
                  | Summary(by, reducer) | SummaryBin(by, bins?, width?, boundary?, closed, reducer)
                  | Cut(breaks, labels?, output) | Count | Smooth(method, span?, se)
                  | StepVertices(direction) | JitterPoints(width, height)
                  | VectorEndpoints(lengthScale?) | CurveSample(curvature, points)
                  | IntervalSegments(orientation, capWidth?)
                  | IntervalRects(orientation, width?) | IntervalMiddles(orientation, width?)
                  | Density(bandwidth?, gridPoints?) | Centroid
                  | Simplify(tolerance?) | SpatialJoin(table, predicate)
BinSpec           = { bins?, width?, boundary?, closed:BinClosedIr, interval:BinIntervalIr? }
BinClosedIr       = Left | Right
BinIntervalIr     = Minute | Hour | Day | Week | Month | Quarter | Year
GridBinsIr        = { x?, y? }
LevelSpecIr       = Count | Values
SummaryReducerIr  = Count | Mean | Min | Max | Sum | Median | MeanSe
QqDistributionIr  = Normal
SmoothMethodIr    = Lm | Loess
StepDirectionIr   = Hv | Vh
IntervalOrientationIr = Vertical | Horizontal
SpatialPredicateIr    = Within
```

### 7.9 Graphics, layers and placement

**Revise** the chart and space boundary around a single ordered layer
sequence. **Add** placement on an edge. A glyph is one way to declare
a reusable family of graphics. Grid cells can hold the same graphic.

```text
ChartIr           = { source:DataSourceIr, tables:[TableDeclIr], derives:[DeriveIr],
                      root:GraphicIr, layout:LayoutIr, presentation:ChartPresentation }
GraphicIr         = { spaces:[SpaceIr], scales:[ScaleIr], guides:GuideIr, theme:ThemeIr? }
SpaceIr           = { context:EvaluationContext, frame:FrameIr, coords:CoordinateMap,
                      view:CoordinateViewIr, layers:[SpaceLayerIr], scales:[ScaleIr],
                      guides:GuideOverridesIr, theme:ThemeIr?, origin:Origin }
SpaceLayerIr      = Geometry(GeometryIr) | Child(GraphicEdge)
GraphicEdge       = { member:GraphicIr, placement:PlacementIr, origin:Origin }
PlacementIr       = Overlay | Wrap(FamilyRef) | Grid(GridIr) | Anchored(GlyphCallIr)
FamilyRef         = { scope:Id<Scope>, keys:KeyRef+ }
GridIr            = Rows(FamilyRef) | Columns(FamilyRef) | Both(rows, columns)
LayoutIr          = { wrapColumns?, spacing?, labelMode, labelMap, facetScales }
GlyphCallIr       = { name, data:SourceBinding, keys:GlyphKeyIr+, anchor:AnchorIr,
                      viewport:ViewportIr, scales:Sharing, bodyScales:[ScaleIr],
                      guides, legend, span }
GlyphKeyIr        = { child:FieldRef, host:HostRef, span }
AnchorIr          = Position | Centroid | MarkCenter
ViewportIr        = { size:GlyphSizeIr, clip:GlyphClipIr, padding, dx, dy }
GlyphSizeIr       = Fixed(width, height) | Diameter(mapping, defaults) | Area(mapping)
GlyphClipIr       = Rect | Circle | None
```

An edge references its member once. The current `SpaceLayerIr::Glyph`
and `GlyphCallIr.child_spaces` together supply that information. The
family reference points to a resolved partition. It cannot supply a
second, unrelated key to the layout pass.

### 7.10 Geometry, properties and interactions

**Retain** the closed geometry and property families. **Add** typed input
requirements, origin and per-layer source. `Interval` and `Arrow` are
candidate geometry names. A lowered primitive retains a link to the
source layer. Existing `PropertyKey::Span` is a smoother option distinct
from algebraic span and diagnostic source ranges.

```text
GeometryIr        = { kind:GeometryKind, input:GeometryInput, source:SourceBinding,
                      mappings:[AestheticMapping], settings:[GeometrySetting],
                      groups:[GroupIr], order:OrderPolicy, missing:MissingPolicy,
                      interaction:InteractionIr, origin:Origin }
GeometryKind      = Point | Line | Path | Bar | Rect | Histogram | FreqPoly
                  | Bin2D | HexBin | Smooth | Boxplot | Violin | Sina | Density
                  | ErrorBar | LineRange | PointRange | CrossBar | Ribbon | Tile
                  | HLine | VLine | Rug | Area | Text | Label | Image | Segment
                  | Geo | Graticule | Interval | Arrow
PropertyKey       = Fill | Stroke | StrokeWidth | Dash | Alpha | Size | Shape | Src
                  | Group | Layout | Stat | Bins | BinWidth | Boundary | Closed
                  | Interval | Method | Span | Se | Bandwidth | N | Quantiles
                  | Outliers | Side | Width | Height | CapWidth | Orientation
                  | Baseline | Label | LabelPosition | LabelShape | LabelFill
                  | LabelStroke | Format | Anchor | At | Dx | Dy | Declutter
                  | Taper | Sides | X | Y | Xmin | Xmax | Ymin | Ymax | Xend
                  | Yend | Step | Radius | TimeFormat | Jitter | Nudge | NudgeData | Legend
AestheticMapping  = { aesthetic:PropertyKey, field:FieldRef, span }
GeometrySetting   = { name:PropertyKey, value:SettingValue, span }
SettingValue      = Number | String | Bool | Null | NumberArray
InteractionIr     = { tooltip:[FieldRef], highlight:FieldRef?, event:EventEmitIr? }
EventEmitIr       = { event, emit:FieldRef, span }
```

Candidate order and missing controls become typed policies. A glyph's
area mapping belongs to `GlyphSizeIr`. It is distinct from the Area
geometry. Preserve separate source value forms for references, settings
and validated enum choices.

### 7.11 Scale requests, domains, transforms and legends

**Retain** declaration vocabulary. **Add** pooling and physical units.
Choose the scope before training. Resolve a trained mapping before
asking a legend to sample it.

```text
ScaleTarget       = Axis(X | Y) | Aesthetic(channel, FieldRef?) | GlyphArea(FieldRef)
ScaleTypeIr       = Linear | Log10 | Sqrt | Categorical | Temporal
ScaleModeIr       = Binned | Identity
ScaleIr           = { target:ScaleTarget, kind:ScaleTypeIr?, mode:ScaleModeIr?,
                      bounds:BoundsSpec, range:RangeSpec, train:Sharing?,
                      expansion?, breaks?, labels?, reverse?, palette?, gradient?, span }
BoundsSpec        = Auto | Numeric(min?, max?) | Temporal(min?, max?) | Categories([KeyAtom])
RangeSpec         = Default | Numeric(min?, max?) | Colors([Color]) | Manual([(KeyAtom, Color)])
GradientIr        = Even([Color]) | Positioned([(Number, Color)])
TrainingPool      = { scale:Id<Scale>, scope:Id<Scope>, path:InstancePath }
DomainContribution = { pool:TrainingPool, role:AxisRole, values:DomainValues, origin:Origin }
DomainValues      = Numeric | Temporal | Categories | Bands | SpatialBounds | Empty
TrainedDomain     = Numeric(low, high) | Temporal(start, end) | Categories([KeyAtom])
                  | Bands([KeyTuple]) | Spatial(bounds, projection)
AxisScale         = Continuous | Temporal | Band | NestedBand | TemporalNestedBand
                  | Union | TemporalUnion
TrainedPosition   = { domain:TrainedDomain, axis:AxisScale, range, ticks, labels }
SizeUnit          = PointRadius | StrokeWidth | GlyphDiameter | DiskArea
SizeTransform     = Linear | SquareRootFromZero
TrainedSize       = { pool:TrainingPool, domain, range, transform:SizeTransform, unit:SizeUnit }
ColorSpec         = None | Constant | Categorical | Gradient | Binned | Identity
TrainedScale      = Position(TrainedPosition) | Size(TrainedSize)
                  | Color(ColorSpec) | Shape | Projection
LegendKind        = Discrete | Image | Continuous | Width | Radius
LegendPolicy      = Suppressed | Local | Shared | FixedDomain
LegendCandidate   = { kind:LegendKind, scale:Id<TrainedScale>, policy:LegendPolicy,
                      title, labels, origin:Origin }
```

`AxisScale.Union` and `TemporalUnion` describe a shared mapping for generated bounds.
Their typed replacements use a common trained position with an explicit
observation value. Disk area pairs only with the zero-origin square-root
radius transform. A radius swatch receives the resulting radius once.

### 7.12 Panel plans, scenes and outputs

**Revise** the common request, ordered input views and child plan.
**Retain** the existing backend and primitive vocabulary. Render-owned
values start after semantic resolution.

```text
PanelRequest      = { graphic:GraphicIr, instance:InstancePath, selection:EvaluationSlice,
                      bounds:Rect, inherited:Presentation, training:[TrainingPool],
                      ancestors:[RowId], limits:RenderLimits }
PanelSlot         = Empty(bounds, label?) | Occupied(bounds, label?, panel:Panel)
Panel             = { id:Id<Plot>, address:PartitionAddress, plot:Rect, clip:PanelClip?,
                      coordinates:ScaledSpace, layers:[PlannedLayer],
                      guides, theme, scales:[Id<TrainedScale>] }
ScaledSpace       = Cartesian(axes) | Polar(axes, PolarSpec) | Spatial(projection, fit)
PlannedLayer      = Primitive(PlannedMark) | Children(PlannedFamily)
PlannedMark       = { layer:Id<Layer>, geometry:GeometryIr, input:TableView,
                      observations:[ObservationId], runs:[Run], origin:Origin }
PlannedFamily     = { placement:PlacementIr, instances:[PlannedInstance] }
PlannedInstance   = { path:InstancePath, host:RowId?, viewport:Rect,
                      clip:GlyphClipIr, panels:[PanelSlot] }
PanelClip         = { edges:ClipEdges, rect:Rect }
ClipEdges         = { left, right, top, bottom }
RenderLimits      = { markBudget? }
RenderPlan        = { layout, legends, panels:[PanelSlot], trained:[TrainedScale] }
RenderScene       = { plan:RenderPlan, chart, theme, assets, limits }
DrawRole          = Background | PlotArea | FacetStrip | FacetLabel | Title
                  | Subtitle | Caption | Source | Mark | Grid | Axis | Legend | PolarLabel
DrawOp            = ClipStart | CircleClipStart | ClipEnd | Rect | Circle
                  | Path | Polygon | Image | Line | Text
RenderOutput      = Svg(Text) | DrawList([DrawOp]) | Raster(RasterImage)
RenderOutcome     = { output:RenderOutput, layout, metadata, diagnostics:[Diagnostic] }
```

A `RenderOutcome` is a conceptual common result. Existing entry points can
keep their specific result records. `PlannedInstance` generalizes the
current `PlannedGlyphInstance` to cover more than one child panel.

### 7.13 Metadata and editor projections

**Retain** wire formats until independently versioned. **Add** internal
identities and source facts for host and editor lookups.

```text
MarkIdentity      = { instance:InstancePath, layer:Id<Layer>, observation:ObservationId, role }
InteractionDomain = Numbers | Integers | Strings
InteractionAxis   = { scale, domain:InteractionDomain, range, format, label, position, padding }
InteractionPlot   = { id, plotRect, clipRect?, axes }
InteractionMark   = { id, plot, xPx, yPx, clipped, groups, interaction?, tooltip }
InteractionMetadata = { version, plotRect, axes, chart, legend?, marks, groups, plots }
SchemaResolution  = Ready | CallerInput | MissingOrInvalid | Unavailable(Diagnostic)
SpatialFacts      = { origin:Origin, shape:Resolution<SpaceType>, data:SourceBinding,
                      partition:PartitionIr, scales:ScalePolicy, capability:Capability }
EditorFeatureRequest = Diagnostics | Hover | Completion | SignatureHelp | Formatting
                     | RangeFormatting | SemanticTokens | CodeActions | Definition
                     | References | DocumentHighlights | PrepareRename | Rename
                     | DocumentSymbols | InlayHints
MigrationAction   = Preserve | Rewrite(sourceRange, replacement, reason)
                  | NeedsDecision(sourceRange, choices)
```

## 8. Verification by boundary

Use the [plan's cases C1–C12](V1_0_0_PLAN.md#regression-matrix) as the
minimum cross-crate suite. The paths below identify current test locations
and where the new assertions belong.

| Boundary | Tests and evidence |
| --- | --- |
| Core and syntax | Diagnostic catalogue agreement, `lexer.rs`, `algebra_parser.rs`, `block_parser.rs`, `formatter.rs` and `resilience.rs` under syntax tests. Cover `a..b`, numeric bounds, `outer.x`, `=>`, `->`, `by:`, quoted names, missing operands, comments and UTF-8 recovery. |
| Semantics | `algraf-semantics/tests/analysis.rs` and focused law tests. Compare canonical shapes and occurrence order, C1–C4, C7–C11, diagnostics, origins and target support. Include a valid >2-field stat input. |
| Driver and data | In-memory I/O, schema fingerprints, unknown primary and named schemas, field identity and type inference. Mutate only a child source, remove a binding and try an unrelated same-named column. |
| Scoped stats | Direct kernel tests plus render fixtures. Compare selected views and grouped results for C3, duplicate rows, empty groups, key collisions, two calls and nested matches. Assert occupied bin edges and counts. |
| Panels and sizing | `render.rs`, `intervals.rs`, `geo.rs`, glyph planner unit tests and C4–C9, C12. Verify hierarchy, scale handles, rows, guides, clips, mark budgets and legend radii. |
| Backend parity | `determinism.rs`, `draw_list.rs`, `parity.rs` and `raster.rs`. Compare primitives, sidecars and clip scopes on repeated runs and alternative backends. Inspect affected example PNGs. |
| Tools | CLI integration tests, editor-service tests, LSP document edits and previews, WASM in-memory tests, demo and VS Code checks. Compare codes, spans, header validation and portable output. |
| Compatibility | Inventory existing examples by nested bands, facets, unions, explicit stats, projection, polar and mixed layers. Exercise old and migrated sources in pairs. Record every intentional difference before snapshot updates. |

Start with C1 and C2 in semantic analysis. Introduce the new context with
C3 before changing the layer representation. Require the C4–C7 comparisons
before removing special cases. The final syntax work should construct
already-tested semantic values.
