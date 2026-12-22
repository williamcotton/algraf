# Algraf 1.4.x refactoring specification

[Language specification](ALGRAF_SPEC.md) · [Architecture](V1_ARCHITECTURE_CHANGES.md) · [Baseline plan](V1_4_0_PLAN.md)

**Status** — Stages A–D and the selected maintenance work are complete.
See [the release index](RELEASE_PLANS.md) and [series results](#10-series-results).
The baseline is v1.4.0 (`e0f49f9`). The examples and observations below
describe that baseline unless a later patch is named. See the
[release table](ALGRAF_SPEC.md#304-release-planning) for individual plans.

## 1. What should get easier?

Three failures give this work a concrete starting point. A partial theme
override can make a hidden title reappear. Passing `--theme` can erase an
explicit style. An editor can present a valid geometry signature in the
middle of a statistical transform. Each deserves a small, testable fix.

The longer-term test is the cost of adding an operation like `Partition`.
Once the compiler knows where `Split` is legal and which arguments it takes,
an author should find the same answer in the terminal, in an editor and in
the browser. Once analysis has resolved a chart, rendering and reasoning
should agree on its layers, statistics and observations.

| Stage | Patches | Deliverable | Decision at the end |
| --- | --- | --- | --- |
| [A. Fixes](#4-stage-a--three-independently-reproducible-fixes) | 1.4.1–1.4.3 | Fix three observed behaviors separately | Do the user-facing examples and controls pass? |
| [B. Discovery](#5-stage-b--share-the-language-facts) | 1.4.4–1.4.8 | Share public transform definitions across discovery and editing | Can an omitted entry still ship silently? |
| [C. IR](#6-stage-c--protect-the-checked-ir) | 1.4.9–1.4.11 | Check three invariants of the intermediate representation (IR) | Can producers and consumers disagree? |
| [D. Analysis](#7-stage-d--extract-analyzer-responsibilities) | 1.4.12–1.4.15 | Separate statistical analysis by responsibility | Does an ordinary transform change stay within its family? |
| [Review](#8-work-to-select-at-a-checkpoint) | 1.4.x if justified | Select the next independent item | Which real edit or failure justifies the work? |

**Checkpoint after 1.4.15.** One definition per public transform supplies
the editor and discovery projections. Validation, output planning and
evaluation remain separate. For example, the move of `IntervalRects`
required one dispatch arm and its interval helpers. No bin, summary or
grid validation had to change. `StepVertices` and `Smooth` could reuse
the common type checks with identical E1404 messages and spans.

The ordered layer work touched frame analysis and panel training.
Count resolution touched derived evaluation. The theme fixes settled the
ownership of nested overrides and their regression tests. These are the
reasons to take the corresponding small extractions from §8 in separate
patches. Keep the other items conditional.

## 2. Release discipline

- Start one `docs/V1_4_N_PLAN.md` when implementation begins. Give each
  Must and Should item a status, list deferrals, link the concrete checks
  below and follow the [repository release rules](../AGENTS.md). Keep
  completed plans intact. Check published npm versions separately.
- Give each patch one observable fix or one change of ownership. Keep tests
  with the behavior they protect. Where possible, commit characterization
  tests, moves and deletions separately so a reviewer can follow the diff.
- If a patch needs another subsystem rewritten to land, keep the old entry
  point as an adapter, split the patch and renumber later slots. Record
  who calls the adapter and the condition for deleting it. A consumer
  switches in one change. Never maintain two independently edited catalogs.
- Compare with the preceding tag and the v1.4.0 baseline. Record intentional
  differences in the active plan and update the normative section alongside
  the implementation. Treat any other difference as a reason to stop that
  migration. Restore the previous consumer path before releasing. Retain
  the failing case as a test.
- Every stopping point must build, ship and work on its own. No chart
  migrations, feature flags, new crates or cross-release lockstep upgrades.

## 3. What belongs where?

The arrows below show how information moves. Existing crate dependencies
and public entry points stay in place.

```text
  source -> syntax -> semantics -> checked IR -> render -> output
               |          |            |           |
               |          |            +-----------+-> reason
               |          |
               +----------+-> editor services -> LSP / WASM / CLI describe

  data -> driver -> source bindings, schemas and tables for analysis and render
```

| Owner | Responsibility to preserve |
| --- | --- |
| `algraf-core`, `algraf-syntax` | Diagnostics, half-open UTF-8 spans, lossless syntax, recovery while typing, formatting and source constructors |
| `algraf-data`, `algraf-driver` | Loaders, caller I/O, capability checks, source selection, table identity and schema preparation |
| `algraf-semantics` | Public call definitions, name resolution, validity rules, typed lowering and output schema planning |
| `algraf-editor-services` | Resolve cursor context, present signatures, completions, hover and tokens, assemble searchable offline topics |
| `algraf-render` | Compute tables, train scales, lay out marks and emit deterministic geometry using the table abstraction |
| `algraf-reason` | Interpret checked structure and evaluation evidence, apply proof conditions and construct witnesses |
| `algraf-cli`, `algraf-lsp`, `algraf-wasm` | Transport, command or request handling, capability-specific adapters and stable output formats |
| `algraf-bench` | Reproducible workloads and measurements |

Keep native data engines out of the parser, editor, renderer and browser.
Editor queries must remain usable with incomplete input and unavailable data.
They must never render a chart to learn a signature. Discovery may link to
a verification requirement. Only the reasoning engine decides its status.

## 4. Stage A — three independently reproducible fixes

Use this `sample.csv` for all three patches.

```csv
day,weight,team,part
1,1,A,a
2,3,B,b
3,4,B,c
4,7,C,d
```

### 1.4.1 — preserve inherited theme fields

[Theme resolution](../crates/algraf-semantics/src/analyzer/themes.rs)
flattens document-bound bases using
[`ThemeOverrides::merge_from`](../crates/algraf-semantics/src/ir/theme.rs).
Every supplied element replaces its entire predecessor. In contrast,
[space-local inheritance](../crates/algraf-render/src/render/common.rs)
already applies individual fields to a resolved chart theme when the space
has no base. Exercise both paths.

```ag
let house = Theme(
    plotTitle: Text(size: 31, weight: "bold"),
    gridMajor: Line(dash: "dashed"),
    panelBackground: Rect(stroke: "#112233", strokeWidth: 4)
)
Chart(data: "sample.csv", title: "Compiler") {
    Theme(
        base: $house,
        plotTitle: Text(fill: "#cc2255"),
        gridMajor: Line(stroke: "#cceeff"),
        panelBackground: Rect(fill: "#ededed")
    )
    Space(day * weight) { Point() }
}
```

| Output | Observed in v1.4.0 | Required after the fix |
| --- | --- | --- |
| Title | Size 18, weight 600, new fill | Size 31, bold, new fill |
| Major grid | New stroke, solid | New stroke, inherited dashes |
| Panel | New fill, no border | New fill, inherited 4 px border |

1. Start in [analysis tests](../crates/algraf-semantics/tests/analysis/themes.rs)
   and [render tests](../crates/algraf-render/tests/render/themes.rs). Compare
   the result with a chart that spells out every inherited field. Confirm
   the failures on v1.4.0 before changing the merge.
2. Preserve each unspecified field of `ThemeTextIr`, `ThemeLineIr` and
   `ThemeRectIr` through a binding chain and through a use of `base: $house`.
   Scalars keep their current override rules. Explicit `false`, zero where
   valid and `dash: "solid"` must still clear earlier choices.
3. Exercise aliases such as `axisText` and `fontSize`, `gridMajor` and
   `gridColor`, and `panelBackground` and `plotBackground`. Some nested
   fields also populate scalar fields today. Preserve within-layer precedence
   and check the effect of applying successive layers in order. A generic
   merge helper alone does not settle conflicts between shorthands.
4. Cover hidden titles remaining hidden on a fill-only override, explicit
   unhiding, a sibling space, a fresh built-in base and an invalid cycle.
   Keep the existing diagnostics. Clarify §20.8 in the patch.

**Exit** — the IR retains inherited fields, the SVG matches the explicit
control, and unrelated charts remain byte-identical. Stop here for the
first release. Leave CLI precedence and IR reorganization untouched.

### 1.4.2 — keep explicit styles when the CLI selects a base

There are two reset points. [CLI preparation](../crates/algraf-cli/src/cmd_render.rs)
selects a named theme in place of the chart theme. The renderer then
selects it again after applying local overrides. On v1.4.0 an explicitly
styled 31 px bold title reverts to 18 px with weight 600 under
`--theme minimal`, even when the chart already uses the minimal base.

- Apply [§22.3](ALGRAF_SPEC.md#223-render-command) consistently. The CLI
  selects the built-in base. Retain the explicit document, chart and local
  fields applicable to that space. Preserve the scope boundary of a space
  with its own explicit base. Give base replacement one owner.
- Compare a chart with explicit styles against itself with the same base
  passed on the CLI. Then change the base and check an unspecified field
  actually changes. Include ordinary spaces, panels, glyphs, chart titles,
  local axis text and sibling isolation. Exercise SVG and a second backend.
- Keep the no-flag and embedded rendering paths stable. Reconcile the
  conflicting comments on render options and test the public options path.

**Exit** — passing the same base leaves the SVG unchanged. With a different base,
explicit fields survive and unspecified defaults follow the selected base.

### 1.4.3 — resolve the call under the cursor

The current [signature implementation](../crates/algraf-editor-services/src/signature.rs)
looks up geometry names before statistic names and uses the comma count
as the parameter index. Both shortcuts can give an answer that looks valid.

Substitute each complete transform in the table for the right-hand side
of `Derive` when testing a different call.

```ag
Chart(data: "sample.csv") {
    Derive output = Partition(steps: [
        Split(x: team, weight: weight),
        Split(y: part, weight: weight)
    ])
    Space(day * weight) { Point() }
}
```

| Expression or cursor location | v1.4.0 behavior | Acceptance criterion |
| --- | --- | --- |
| First `Split`, inside the value of `weight` | Highlights `y` | Highlights `weight`. Explain that the axis keys are alternatives. |
| `Smooth(day, weight, method: "lm")`, at the method value | Shows geometry options and highlights `se` | Shows two positional inputs and selects the transform's `method` |
| `Bin(weight, bins: 3)`, just after the opening parenthesis | Starts at `bins` | Starts at the required input column |
| `Smooth` used as a mark in a space | Geometry properties | Retain geometry properties and applicable interactions |

Resolve the innermost call and its role in shared editor services. Prefer
a known named key over ordinal position. Count positional inputs at the
current depth only. Test reordered keys, commas in arrays and strings,
parentheses, trailing commas, unclosed calls, unknown keys and Unicode
before the cursor. Avoid fabricating a signature for unknown calls. Preserve
existing declaration and geometry behavior outside the stated fixes.

**Exit** — the same cursor fixtures pass through the shared service, native
LSP and browser adapter. Compare labels, UTF-16 label offsets and active
parameters. Update §21.15 and editor help in the implementing patch. No
grammar, analyzer or rendering changes are needed.

## 5. Stage B — share the language facts

### 1.4.4 — pilot the shared definitions

Start with `Bin`, `Smooth`, `Partition` and the nested `Split`. Together
they exercise positional inputs, overlapping names, ordered arrays and
mutually exclusive keys. Reuse [registry.rs](../crates/algraf-semantics/src/registry.rs)
and [discovery.rs](../crates/algraf-semantics/src/discovery.rs). Keep public
helpers usable through projections of the same definitions.

The following are internal concepts. Existing Rust types can implement
several of them.

| Concept | Minimum information | Owner |
| --- | --- | --- |
| Call identity | Role plus spelling. Distinguish geometry, public transform, declaration and nested call. | Semantics |
| Argument | Positional slot or named key, accepted form, requiredness, repetition, documented default and help | Semantics |
| Constraint | Exactly one axis key for a split, legal parent for a nested call, allowed value forms | Semantics |
| Output | Fixed columns where known or a link to an existing schema planner using resolved inputs and options | Semantics |
| Call site | Role, nesting, cursor slot, supplied keys, selected table and recoverable source spans | Editor services |
| Topic | Stable identifier, aliases, intent words, examples and related topics that refer back to call identities | Editor services |

Keep `GeometryDef`, `PropSpec` and `ArgDoc` where they already describe
the facts. Use the registry for simple shape checks where diagnostic
behavior is identical. Keep column resolution, type checks, contextual
defaults, schema construction and arithmetic in their existing owners.
Where a rule must stay handwritten, exercise it against the definition.

**Exit** — a fixture changing one pilot argument description reaches
signature help, hover and `describe` without editing three strings. A
fixture omitting a required argument or advertising `Split` as a top-level
stat fails a coverage check. The pilot must be small enough to discard
without undoing 1.4.3.

### 1.4.5–1.4.7 — migrate by argument shape

The baseline has 28 entries in `DERIVE_STATS`. Three are in the pilot.
Each row below is a separate patch. Move only the shared descriptions in
this stage. Leave the numerical algorithms and analyzer module layout alone.

| Patch | Transforms | Extra cases to prove |
| --- | --- | --- |
| 1.4.5 | `Distinct`, `Ecdf`, `Qq`, `Summary`, `SummaryBin`, `Cut`, `Centroid`, `Simplify`, `SpatialJoin` | Variadic columns, zero-option signatures, grouped columns, named inputs, geometry columns and schema-dependent results. `Centroid` currently falls through the signature list. |
| 1.4.6 | `StepVertices`, `JitterPoints`, `VectorEndpoints`, `CurveSample`, `IntervalSegments`, `IntervalRects`, `IntervalMiddles` | Multiple positional slots, retained columns, orientation and default options |
| 1.4.7 | `Bin2D`, `HexBin`, `Summary2D`, `SummaryHex`, `ContourLines`, `ContourBands`, `Density2D`, `Density2DContours`, `Density2DBands` | Positional or named `z` where supported, rejection of both together, array forms, reducer restrictions and roles shared with geometries |

For **each** row, switch the corresponding branches of completion, hover,
signature help, semantic tokens and [topic construction](../crates/algraf-editor-services/src/describe/registry.rs)
together. Delete covered manual lists as that row lands. Keep the old path
only for unmigrated families. Keep role lookup separate from formatting
items. Resolve columns against the selected source, including
`Derive … from …`, even when the chart has a different primary table.

**Exit per row** — check every listed transform with a valid call, an
invalid call and a partially typed call. Verify the inferred output
schema, diagnostic code and span, completion keys, signature and topic.
Keep existing topic IDs, aliases and useful search rankings. Split a row
if it needs a new model of arguments.

### 1.4.8 — close the gap between documentation and tooling

- Test equality between the public transform set and the editor/discovery
  projections. Check the set independently with parsed positive and
  negative fixtures. Two consumers reading the same wrong list can agree.
  Private lowering steps stay private. Nested helpers keep their parent.
- Extend the [discovery tests](../crates/algraf-cli/tests/describe.rs).
  Exercise direct lookup, natural-language search, links, diagnostic
  repairs and every executable bundled example. Prove the checks detect
  a missing definition, a bad example and a dangling topic link.
- Keep §26 as the input to the [diagnostic index](../crates/algraf-editor-services/build.rs).
  Preserve the existing [template composition test](../crates/algraf-cli/tests/cli.rs).
  `ALGRAF_LANG.md` is the combined language and tooling reference used by
  consumers. The two component templates remain the editing surface.
- Finish deleting fallback transform lists. Record where a contributor
  edits a signature, its validation, schema, search vocabulary and example.
  Link that checklist from both contributor guides. Track wider guide
  consolidation independently in §8.2.

**Exit** — one factual edit in a test fixture updates all applicable
consumers. Adding a new spelling no longer requires editing independent
transform allowlists. Review the number of definitions and adapters that
remain before starting IR work.

## 6. Stage C — protect the checked IR

These are representation risks. No mismatched statistic or divergent
geometry list was demonstrated for a source chart in the review. The case
for acting is that different consumers read different fields, so the
compiler currently relies on every producer keeping them synchronized.

**Compatibility boundary.** The Rust types are public through
[algraf-semantics](../crates/algraf-semantics/src/lib.rs) and documented
in §§13.3–13.4. Re-exports preserve paths, but removing a field, changing
its type or deleting an enum variant can break callers. In 1.4.x introduce
additive accessors, constructors, checked views and producer tests. Preserve
existing struct literals, public functions, debug JSON and wire formats.
If complete enforcement requires a breaking change, explicitly record the
remaining representable state for the next breaking release. Do not claim
that an adapter prevents arbitrary external construction.

### 1.4.9 — one interpretation of a statistical call

- Today the [evaluator](../crates/algraf-render/src/render/derived.rs)
  switches on `StatOptionsIr`. [Reasoning](../crates/algraf-reason/src/lib.rs)
  and [IR JSON](../crates/algraf-cli/src/ir_json.rs) read `StatCallIr.kind`.
  Derive the effective kind exhaustively from the typed options. Have
  explicit analysis and geometry lowering construct calls through the same
  path. Keep the compatibility field synchronized at construction.
- Test every options variant and both public and internal producers,
  including lowered `Count` and `Density`. Deliberately mismatch a bin tag
  with smoothing options in a unit fixture and require the consistency
  check to catch it before comparison or reporting.
- `Boxplot` renders directly through
  [geometry dispatch](../crates/algraf-render/src/geom/mod.rs). The
  [schema planner](../crates/algraf-semantics/src/planning.rs) has an empty
  `StatKind::Boxplot` arm. No producer of that statistical call was found.
  Keep boxplots working as marks. A new options variant or a public
  `Derive` transform would need separate semantics and justification.

**Exit** — all compiler-produced calls agree on kind, options and schema.
Rendering, reporting and explanation read the same effective operation.

### 1.4.10 — one ordering of geometries and glyphs

- `SpaceIr.layers` includes both kinds of marks in paint order. Treat that
  sequence as authoritative. Derive the ordinary geometry view from it
  without descending into a glyph. Do edits on the ordered representation.
- [Frame analysis](../crates/algraf-semantics/src/analyzer/frames.rs)
  currently updates two copies for interactions and grouped lowering.
  Materialize the compatibility projection at one finalization point.
  Check equality for every emitted space, recursively including glyph
  children. Migrate internal readers to borrowed iteration.
- [Domain training](../crates/algraf-render/src/domains.rs) currently
  accepts a slice. Preserve the public slice entry point while giving
  internal users a borrowing path. Avoid collecting a fresh vector per
  panel. Keep both JSON views available.

**Exit** — an interleaved geometry, glyph and geometry retain order, source
spans and interactions. Grouped histograms, density, nested glyphs and
facets give identical training inputs, legends, SVG and reasoning evidence.
Inject a stale projection in a test to prove the check detects it. Report
remaining copies honestly while the public field exists.

### 1.4.11 — resolve counts consistently

`Bin(value, bins: 2.49)` and `Bin(value, bins: 2.5)` both pass v1.4.0
analysis. Substituting those settings into the
[histogram](../examples/histogram.ag) produced byte-identical SVG to
2 and 3 bins respectively. The IR also exposes requested values in JSON.
A cast that truncates or a validator that rejects fractions changes behavior.

- Inventory conversions for 1D, 2D and hex bins, binned summaries,
  `GridBinsIr`, `LevelSpecIr::Count` and density grid points. Record each
  minimum, default, rounding rule and any cap before moving a conversion.
- Give execution a shared checked integer representation. Retain the
  authored value, absence and source span where currently observable.
  Keep real widths, bandwidths, boundaries and explicit level arrays real.
- Compare explicit and lowered calls. Cover defaults, thresholds, fractions,
  invalid values and oversized requests on native and WASM. Test range
  conversion in isolation without allocating a huge grid. Any new rejection
  rule needs its own compatibility decision and diagnostic specification.

**Exit** — the same valid inputs yield the same effective counts and data.
No scattered rounding remains for migrated counts. Split off grid and
level conversion if their policies require independent work.

## 7. Stage D — extract analyzer responsibilities

Use the existing [statistics analyzer](../crates/algraf-semantics/src/analyzer/stats.rs)
as a façade. Preserve `resolve_chart_derives` as the owner of dependency
order, visibility and cycle diagnostics. The dispatcher selects a family.
Each family validates its options and delegates schema calculations to
planning. The renderer still owns evaluation. Use private modules under
`analyzer/stats/` and keep call sites stable.

| Patch | Move together | Stop when these tests pass unchanged |
| --- | --- | --- |
| 1.4.12 | Input resolution, arity and common type checks, then one pilot family for `Partition` | Forward references and cycles, selected-table schemas, key order, invalid steps and duplicate keys |
| 1.4.13 | Single-axis bins, cuts and summaries, sharing existing bin and reducer rules | Temporal bins, boundary closure, grouped schemas, reducer-specific diagnostics and equivalent lowered histograms |
| 1.4.14 | Two-dimensional grids, density and contour option families | Scalar and array grids, contour levels, incompatible reducers and complete schema comparisons |
| 1.4.15 | Interval and path transforms | Orientation, pass-through columns, required inputs, duplicate settings and equivalent lowered interval marks |

Do one mechanical extraction before reorganizing a function. Keep diagnostic
order, recovery and the exact span of the offending argument. Avoid a new
generic validation framework. For remaining families, use the same method
only when an edit crosses responsibilities or a review exposes duplication.
At the checkpoint, inspect one real transform change and count how many
unrelated branches it had to touch.

## 8. Work to select at a checkpoint

These items originally had no reserved patch numbers. Promote one row when its
trigger occurs. A discovered correctness regression takes priority over
the next mechanical move. Carry the same compatibility and test rules into
any promoted item.

### 8.1 Representation and type safety

| Review finding | Decision and trigger | Evidence required before promotion is complete |
| --- | --- | --- |
| `ScaleIr` mixes targets | When changing target rules, extract checked axis, color and magnitude views. Start with a matrix of legal options per target in [scale analysis](../crates/algraf-semantics/src/analyzer/scales.rs). | Preserve `area` zero-origin and radius rules, `strokeWidth`, categorical order, temporal ticks, partial domains, manual mappings, gradients, shared/local training and rejection spans. Training scope can apply across targets. |
| Aesthetic strings | Use a narrow `ScaleAestheticIr` enum internally when that matrix exists. The registry accepts `fill`, `stroke`, `size`, `area` and `strokeWidth`. `PropertyKey` lacks `area`. | Round-trip every accepted spelling, reject unrelated geometry keys and keep serialized spellings stable. |
| Numeric intervals | Introduce a `NumericBoundsIr` min/max view when sharing bounds logic between scales and coordinate views. | Distinguish absent settings, inferred endpoints and explicit zero. Keep post-stat zoom separate from scale training. |
| Guides and axis positions | When changing a guide, group the axis-specific fields behind `AxisGuideIr` and `AxisGuideOverridesIr` views. Restrict horizontal positions to top/bottom and vertical positions to left/right. Keep explicit overrides separate from resolved values. | Compare both axes across defaults, themes, chart and space overrides. Include explicit `false`, shared grid fallback, tick formatting and wrong-axis diagnostics. |
| Click events | At the next interaction change, give the checked event a closed type such as `EventKindIr::Click`. Validation already accepts only `click`. | Preserve the accepted spelling, invalid-event diagnostics, emitted metadata and browser behavior. |
| Font weights | Preserve lexical SVG distinctions. `Normal` can omit the attribute, `Bold` emits `bold`, and numeric 400 and 700 can emit numbers. Only introduce visual equality for a consumer that needs it. | Check all valid weights, inheritance, equality needs and exact SVG. Consider borrowed strings only after measuring allocations and covering public `Numeric(u16)` inputs. |
| Geometry settings | When repetitive lookups cause a defect, pilot a typed reader for one geometry family. Existing `GeometrySetting` carries a `PropertyKey`, a tagged value and a span. [Property analysis](../crates/algraf-semantics/src/analyzer/properties.rs) already rejects duplicate explicit keys with E1203. | Retain style precedence, source spans, allowed value forms, position channels and output. Assess the pilot before splitting key namespaces or adding per-geometry structs. |
| Geometry and property names | On the next registry change, consider one declaration for variants, stable enumeration, names, CSS classes and reverse lookup. Existing [registry tests](../crates/algraf-semantics/src/registry.rs) already check spelling and uniqueness. | Keep names, CSS selectors and iteration order stable. Demonstrate detection of an omitted variant. Require a benchmark for any speed claim about replacing linear scans. |

### 8.2 Module and repository maintenance

| Candidate | Smallest useful step | Stop condition |
| --- | --- | --- |
| [Frame analysis](../crates/algraf-semantics/src/analyzer/frames.rs) | After 1.4.10, extract glyph host/key resolution and placement. In a separate patch isolate coordinate, projection and view validation. | Preserve lexical scope, nested host references, key diagnostics, layer order and polar restrictions. |
| Renderer | When [derived evaluation](../crates/algraf-render/src/render/derived.rs) changes, separate table scheduling from per-family evaluation. Keep [partition arithmetic](../crates/algraf-render/src/render/partition.rs) shared with explanations. | Primary, named and dependent tables resolve in the same order. Glyph subsets and shared bins agree. Render and trace use one evaluation path. |
| Panels and spaces | Extract one domain-training or coordinate responsibility when touched. Retain the existing polar and temporal modules. | Compare facets, axes, legends, clipping, paint order and interaction metadata. |
| [IR module](../crates/algraf-semantics/src/ir.rs) | Move one cohesive family at a time only after ownership settles. Preserve module paths with re-exports. Correct stale CSV-only comments and the nonexistent `ColumnDefIr` span. | Compile downstream imports. Check external compatibility before removing the apparently unused public `Setting`. Consider `Eq` for `FrameIr`, `GlyphKeyIr`, `GlyphHostRefIr`, `TraversalIr` and `StatScopeIr` when a caller needs it. Group margins only with a real layout change. |
| Driver, WASM and benchmarks | The driver already delegates to focused modules and much of its root is tests. Isolate browser request translation from ABI handling, or benchmark workloads from reporting, only when those boundaries change. | No new native engine dependencies in WASM. Preserve transport payloads, error behavior and reproducible benchmark results. |
| Large tests | Move one domain under its current integration-test target. Retain common fixtures, assertions and test filters where possible. | Compare discovered tests and run times. Measure build and link costs before introducing more integration binaries. |
| Contributor guides | The ten-crate inventory in [CLAUDE.md](../CLAUDE.md) is stale. Share the workspace and discovery rules from [AGENTS.md](../AGENTS.md). | Check for drift and preserve client-specific guidance. |
| Release history | Index the 124 baseline plans by era before considering a physical archive. Protect [the standing deferrals](V0_3_PLAN.md), §30.4 and historical links. | A link inventory and a compatibility strategy precede any move. Preserve released decisions. |
| Root [algraf.rs](../algraf.rs) and gallery | Establish ownership of the WebPipe integration outside the Cargo workspace. Measure tracked assets separately from build artifacts. | Confirm consumers and reproduction paths before deleting files, changing storage or moving example assets. |

## 9. How to verify a patch

Use the repository's existing tests first. Add a small regression case
where a claim is currently untested. Capture the baseline with the same
inputs, flags, platform, fonts and toolchain. Record the command and result
in the release plan. Keep generated comparisons outside the source tree.

### Shared checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p algraf-cli --test describe
git diff --check
```

For editor, catalog or browser work, run `npm run build` from `demo/`
and exercise the affected requests in the built runtime. Check both cold
and already-loaded documents. Build the VS Code client when its wiring,
grammar or packaging changes. Host-only tests cannot establish WASM parity.

### Comparison matrix

| Changed surface | Compare against the previous release and the baseline |
| --- | --- |
| Syntax and analysis | Parse and format results, checked IR, table schemas and identity, diagnostic order, codes, spans, related ranges and repairs. Include invalid and incomplete programs. |
| User-facing tools | CLI exit codes and JSON, hover, signature offsets, completion, semantic tokens, direct topic lookup, search and bundled examples |
| Rendering | SVG bytes, draw order, metadata and backend parity on identical inputs. Check raster output under the same font environment. Review intended changes individually. |
| Reasoning | [Status, premises and witnesses](V1_2_0_SPEC.md), missing-value handling for choice versus connection, local versus shared normalization and cell traces |
| Performance | Record a comparable benchmark only for a claim about time, allocations or size. Separate cold build, incremental build and execution measurements. |

Version metadata and machine-specific paths may be normalized explicitly.
Keep numerical values, source locations, row order and SVG attributes in
the comparison. Never refresh a gallery or a golden file to hide a diff.

### End-to-end control for IR and evaluation work

Use the [treemap](../examples/treemap.ag) and its
[source data](../examples/compiler_hierarchy.csv) across the series.

```sh
cargo build -p algraf-cli
target/debug/algraf check examples/treemap.ag
target/debug/algraf explain examples/treemap.ag --cell cells:2 --json
target/debug/algraf describe Split
target/debug/algraf describe --search "treemap with proportional area"
cargo test -p algraf-cli --test cli partition_
```

- With both steps weighted, Parser occupies `0.6 × (4/6) = 0.4`.
  Compare to 0.4 within floating-point tolerance. Equal subsystem widths
  change that fraction to `0.5 × (4/6) = 1/3`.
  Changing the axes preserves the fractions for fixed allocation rules.
  Recovering headings with `Distinct(subsystem, midx)` depends on retaining
  each parent's horizontal midpoint.
- Retain the 16 allocation/axis combinations and all eight axis orders in
  the [precision tests](../crates/algraf-cli/tests/cli.rs). A positive
  `1e-18` allocation still has descendants when its endpoints coincide.
  Even fraction underflow cannot establish semantic collapse. Preserve
  true zero handling, one-based input membership, local denominators and
  E1401/E1404 failures. See [layout algebra](LAYOUT_ALGEBRA.md).
- Render representative older charts too, including the
  [astronauts histogram](../examples/astronauts.ag),
  [reusable theme](../examples/theme_reuse.ag) and
  [derived chain](../examples/derived_chain.ag). Include a keyed glyph
  with shared and local scale training when changing frames or evaluation.

**Series exit** — record what became simpler, any remaining compatibility
copies, every intentional output change and the evidence for continuing
or stopping. Leave unpromoted items here. The next contributor should be
able to trace a transform from its definition through validation, discovery,
execution and explanation without consulting an unreleased plan.

## 10. Series results

### What changed for authors

- [1.4.1](V1_4_1_PLAN.md) preserves unspecified nested theme fields.
  [1.4.2](V1_4_2_PLAN.md) makes CLI theme selection preserve explicit
  chart settings. See [inheritance](../examples/inherited_theme.ag)
  and [base selection](../examples/theme_base.ag).
- [1.4.3](V1_4_3_PLAN.md) through [1.4.8](V1_4_8_PLAN.md) resolve the
  active call in incomplete editor input and share the description of
  each public transform, including the separate role of nested `Split`.
  The editor can distinguish `Smooth` as a mark and as a transform.
  The [regression example](../examples/smooth_inputs.ag) uses the transform.
- [1.4.11](V1_4_11_PLAN.md) retains fractional counts in source and IR.
  The [execution conversion](../crates/algraf-render/src/stats/counts.rs)
  keeps the existing rounding rule. An unrepresentable count falls back
  to its default. A resource budget for large representable counts remains
  an independent decision.

### Where to change a transform

Follow `Partition` from its [declaration](../crates/algraf-semantics/src/registry/transforms.rs)
through [step analysis](../crates/algraf-semantics/src/analyzer/stats/partition.rs),
[table scheduling](../crates/algraf-render/src/render/derived.rs),
[stat dispatch](../crates/algraf-render/src/render/derived/evaluation.rs)
and [allocation and traces](../crates/algraf-render/src/render/partition.rs).
One signature declaration feeds completion, signature help, hover and
discovery. The independent fixtures, analyzer, schemas, evaluator and
search vocabulary still require deliberate edits when semantics change.
Use the [contributor checklist](../AGENTS.md).

### What remains representable

- [1.4.9](V1_4_9_PLAN.md) keeps the public `StatCallIr.kind` field.
  Construct with `new` and read `kind()` from the payload. External struct
  literals can still disagree. Check them with `is_consistent()`.
  `Boxplot` renders as a mark and has no explicit stat options.
- [1.4.10](V1_4_10_PLAN.md) makes layers authoritative. The public
  `SpaceIr.geometries` vector still holds a compatibility copy. Read
  `geometries()` to borrow marks in order. After editing layers refresh
  the affected space and check `has_consistent_geometries()` recursively.
  Consider removing these fields only in a breaking Rust API revision.

### Maintenance selected at the checkpoint

| Patch | Ownership |
| --- | --- |
| [1.4.16](V1_4_16_PLAN.md) | [Glyph hosts, keys and placement](../crates/algraf-semantics/src/analyzer/frames/glyph.rs) |
| [1.4.17](V1_4_17_PLAN.md) | [Coordinates, projections and view bounds](../crates/algraf-semantics/src/analyzer/frames/coordinates.rs) |
| [1.4.18](V1_4_18_PLAN.md) | One evaluation path for rendering and allocation evidence |
| [1.4.19](V1_4_19_PLAN.md) | [Shared axis ranges](../crates/algraf-render/src/render/panels/shared_axes.rs) use both hints from one pass over each eligible space |
| [1.4.20](V1_4_20_PLAN.md) | [Theme IR](../crates/algraf-semantics/src/ir/theme.rs) with the same public import paths |
| [1.4.21](V1_4_21_PLAN.md) | Theme regressions grouped under the existing integration binaries and a [plan index](RELEASE_PLANS.md) |

All 200 gallery programs were checked against the baseline with matching
IR JSON and 206 rendered charts. The only SVG difference on the default
command line was the new inheritance regression example. The explicit
`--theme` case is covered separately. See the patch plans for diagnostics,
additional backends and WASM checks.

### Scope left open

The changes did not require new scale or guide rules, event kinds, font
equality, key namespaces, margins, driver protocols or benchmark formats.
Keep the §8 triggers for those changes. The public `Setting` type remains
available. No registry performance claim or blanket module split follows
from file size alone.

At the checkpoint the tracked [gallery](../examples/README.md) contained
206 PNGs and 206 SVGs, approximately 63 MB together. The
[generator](../examples/generate.sh) reproduces them. Build caches and
the demo WASM are ignored. The standalone [WebPipe adapter](../algraf.rs)
calls `render_embedded` and has no caller in this workspace. External
ownership remains unconfirmed. Keep its path and the gallery assets intact.
All 124 baseline plans retain their original paths and links.
