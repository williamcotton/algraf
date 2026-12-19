# Algraf v1.0.0 plan

Status: Implemented for plan 0. The regression baseline is v0.100.0 at `31d97e8`.
Target version: 1.0.0
Owner: Algraf maintainers

[Current spec](ALGRAF_SPEC.md) · [Architecture and ADTs](V1_ARCHITECTURE_CHANGES.md) · [Previous release](V0_100_PLAN.md)

## Release thesis

A chart should keep its meaning when an author moves it into a facet or glyph,
replaces a convenience mark with its primitives, changes the color of a
series, or rearranges the panels. Make those claims testable **before adding
operators**. A histogram in a city glyph is the first test of the design.
It should count the samples for that city even when every city shares scales.

Keep the Rust workspace, the lossless syntax tree, schema-aware analysis,
portable table interface and common rendering backends. Change what the
compiler hands to the renderer. Resolve the data, observation structure,
partition, placement and scale scope once. Preserve them through lowering.

This plan starts the release. A workspace version is separate from the
source-language header, feature availability and npm publication. The
[spec's design notes](ALGRAF_SPEC.md#39-v1-design-targets) are provisional.
The [type catalogue](V1_ARCHITECTURE_CHANGES.md#7-algebraic-data-types)
describes the intended model. Neither authorizes using future syntax in
current projects.

## What the review established

The design review in *Review syntax and semantics*, pp. 7–14 and 15–33,
identifies the user-facing problems and proposes operators. Pages 34–73
distinguish kinds of equality, then refine the model to a many-sorted
algebra. Pages 74–81 work through map placement. Pages 82–93 give the
source review and the sequence below. The initial browser observations
and experiments with a v0.92.0 executable are distinct from the local
v0.100.0 reproduction recorded here. The plan requires no external transcript,
interactive widget or downloaded script.

## Work sequence

Each completed plan has a version-only commit and matching lightweight
tag. The planning snapshot is `v1.0.0-plan`. The 1.0.x workspace version
is independent of the opt-in language header and published npm packages.

| Plan | Focus | Exit evidence |
| --- | --- | --- |
| This plan (0) | Canonical frames and target checks | C1–C2 give consistent results under reassociation |
| [V1_0_1_PLAN.md](V1_0_1_PLAN.md) | Scoped statistics and source identity | C3 passes the two source mutations and grouped reference |
| [V1_0_2_PLAN.md](V1_0_2_PLAN.md) | Ordered layer expansion | C4 preserves validity and paint order with glyphs |
| [V1_0_3_PLAN.md](V1_0_3_PLAN.md) | Recursive panels and placement | C5, C7 and C12 use the common panel path |
| [V1_0_4_PLAN.md](V1_0_4_PLAN.md) | Shared training and faithful legends | C6, C9 and the numeric part of C11 agree with the trained mappings |
| [V1_0_5_PLAN.md](V1_0_5_PLAN.md) | Typed spatial expressions and frames | One checked model replaces repeated frame interpretation |
| [V1_0_6_PLAN.md](V1_0_6_PLAN.md) | Partitions, traversal and missing data | C8 and C11 preserve membership under layout and style changes |
| [V1_0_7_PLAN.md](V1_0_7_PLAN.md) | Source mode, grouping and tagged blends | C10 and duplicate blends preserve tags, multiplicity and order |
| [V1_0_8_PLAN.md](V1_0_8_PLAN.md) | Intervals and directed connections | Typed extents and connections lower to checked primitives |
| [V1_0_9_PLAN.md](V1_0_9_PLAN.md) | Glyph area and keyed placement | The C12 variant preserves city contents and quantitative areas |
| [V1_0_10_PLAN.md](V1_0_10_PLAN.md) | Compatibility and release verification | Both language modes pass the compatibility and host matrix |

The first five chunks work against the existing language. Plans 5–6
introduce semantic representations and policies with internal fixtures.
Plans 7–9 expose them to authors. Run the compatibility checks in plan 10
throughout the sequence. Retire each transitional adapter once its last
consumer uses the checked representation and passes the same corpus.

## Must for plan 0

### Canonical shapes and capability checks

Status: Implemented. Generated regrouping tests cover C1 and C2 in `analysis.rs`.

- In `algraf-semantics`, flatten **both** same-operator operands in
  `cartesian_push` and `union_push`. Preserve order, repeated members,
  leaf spans, invalid nodes and boundaries around nests. Keep CST parentheses.
- Separate logical dimension from target support. Check arity on the full
  normalized frame at every space boundary. A stat's input tuple may have
  more fields than a rendered plane. Avoid false rejections there.
- Add generated regrouping tests including four leaves, redundant parentheses,
  non-ASCII identifiers, invalid members and duplicate measurements. Compare
  ordered canonical IR modulo source offsets and check spans separately.
- Exit on C1–C2 plus stable legacy parser, formatter, valid examples and
  diagnostic coverage. No new tokens in this step.

## Should for plan 0

### Baselines for comparison

Status: Baseline recorded using the v0.100.0 tag and its example outputs. Detailed scan instrumentation deferred to the performance review.

Record counts of source scans, grouped outputs, panel instances and
emitted marks for a small chart, many groups and a nested glyph. Keep a
frozen set of valid legacy examples for the migration work.

### Workspace lint baseline

Status: Implemented.

Use `?` to propagate an invalid positioned gradient stop in the scale
analyzer. This satisfies Clippy's `question_mark` lint while preserving
the existing validation and E1601 diagnostics.

## Stopping point for plan 0

Run `cargo test -p algraf-semantics --test analysis` and the existing
syntax and renderer suites. Check both associations using `check` and
`ir` before attempting `render`. Stop at symmetric normalization and
analysis-time diagnostics. The [next plan](V1_0_1_PLAN.md) changes
statistical context. See the shared validation workflow below.

## Baseline and acceptance cases

Build with `cargo build -p algraf-cli --locked` at the baseline. Use that
checkout's `target/debug/algraf` for `check`, `ir`, and `render`. Inspect
diagnostics even on successful exits. Several failures are warnings or
silently wrong drawings. For the small cases, put the CSVs next to the
source. Each heading below names its fixture.

**host.csv**

```csv
city,x,y,v,n,team,zone,lo,hi
A,1,2,10,1,U,E,1,10
B,2,3,40,2,V,E,2,20
```

**samples.csv**

```csv
city,n,z,part
A,1,1,P
A,1,2,Q
A,1,3,P
B,2,4,P
B,3,5,Q
B,4,6,P
```

**weather.csv** deliberately interleaves teams within two zones.

```csv
day,team,zone,lo,hi
1,A,X,1,20
2,A,X,2,30
1,B,X,3,25
2,B,X,4,35
1,A,Y,5,20
2,A,Y,6,30
1,B,Y,7,25
2,B,Y,8,35
```

### The child-table regression

Both programs pass the baseline checker. Render the first, change the first
sample from 1 to 4, and render again. The SVG is unchanged. Restore the
samples, change only the first host `n` from 1 to 5 and the output changes.
The IR binds the generated bin table to `Primary`. Fixing that binding
alone would still allow both cities to see all bins.

```ag
Chart(data: "host.csv") {
    Table samples = "samples.csv"
    Glyph hist(data: samples, key: city) {
        Space(n) { Histogram(binWidth: 1, boundary: 0) }
    }
    Space(x * y) { hist(width: 60) }
}
```

Use the following independent reference for occupied bins, counts and
membership. Compare those values before comparing pixels. Empty bins, labels
and generated identifiers can differ between these surfaces.

```ag
Chart(data: "host.csv") {
    Table samples = "samples.csv"
    Derive bins from samples = SummaryBin(
        n, n, by: [city], reducer: "count", binWidth: 1, boundary: 0
    )
    Glyph hist(data: bins, key: city) {
        Space(bin_start * count) {
            Rect(xmin: bin_start, xmax: bin_end, ymin: 0, ymax: count)
        }
    }
    Space(x * y) { hist(width: 60) }
}
```

Before mutation, A has one occupied bin with count 3. B has three occupied
bins with counts 1, 1, 1. After the sample edit A has counts 2 and 1. B's
counts stay fixed even if a shared axis changes. The host edit has no effect.

### Regression matrix

Use the host columns for C1–C7. For C4–C6 replace the child body with
`Space(n * z) { Point() }` unless the row specifies another body. Use
weather for C8–C11. Fragments in this table identify test inputs, including
intentional errors.

| Case | v0.100.0 observation | Acceptance |
| --- | --- | --- |
| C1 | With Point, `(x * y) * v` gives E1306. `x * (y * v)` passes check then produces R0003. | Both have dimension three. Both fail target validation with E1306 during analysis. |
| C2 | Histogram accepts `((x + y) + v)` and rejects `(x + (y + v))` with E1302. | Same ordered members, common bin grid and counts on either association. |
| C3 | The glyph histogram reads host `n`. | Pass both mutations and the grouped reference above, also with no host `n`. |
| C4 | Add `LineRange(ymin: lo, ymax: hi)` beside the glyph for E2201. The equivalent `Segment(x: x, y: lo, xend: x, yend: hi)` works. | Both work before and after the glyph, in source order, with equal domains and endpoints. |
| C5 | `Space((n * z) / part) { Point() }` inside the glyph checks then warns R0003 for each city. | Two child panels per city with only that city's P and Q rows. |
| C6 | With `Scale(size: v, domain: [0, 40], range: [0, 40])` and `hist(size: v, padding: 0)`, only the 40-pixel instance appears. | Diameters 10 and 40 px, corresponding legend radii 5 and 20 px. |
| C7 | A polar Point space over `(x * y) / team` gives E1904. | Apply the polar transform to each supported panel. Reject genuinely unsupported combinations before painting. |
| C8 | With `Layout(facetCols: zone)`, `(day * lo) / team` and `day * lo` render identical Line SVGs. | Diagnose competing declarations at both spans. Changing wrap count alone preserves team membership. |
| C9 | Ribbon with `ymin: lo, ymax: hi` over `day * lo` draws negative SVG y values. Omitting the properties on a blended axis gives E1205. | Train on both bounds in the legacy form. Infer bounds only from typed intervals in the new form. |
| C10 | Point on `day * (lo + hi)` gives W2002 and no points. | In the new algebra, 16 observations, two tagged positions for each row. |
| C11 | Line with categorical team stroke draws two paths, a constant one path. Continuous `hi` gives a legend and one dark gray path. | Explicit partitions survive restyling. A visible numeric encoding agrees with its key or produces a targeted diagnostic. |
| C12 | [City pies](../examples/inset_city_pies.ag) renders eight glyphs and matches the checked-in SVG. | Keep this as a positive control. Add a separate area variant and grid comparison. |

## Compatibility decisions to close

These are proposed defaults for review. Confirm them before plan 7. The
[design targets](ALGRAF_SPEC.md#39-v1-design-targets) spell out their effects.

| Decision | Proposed default | What settles it |
| --- | --- | --- |
| Source opt-in | Use the existing header mechanism for a future 1.0 mode. Keep unversioned files compatible. | Check parser, per-chart analysis, embedded and editor entry points with identical source. |
| Direction of `/` | In 1.0 the right key indexes the left object. Preserve outer-first band syntax in legacy mode. | Compare grouped bars, temporal bands, whole-plane facets and histogram dodging. |
| Blend and ordering | Keep provenance and multiplicity. Protect authored traversal for order-sensitive consumers. | Test two independent choices versus paired alternatives, duplicate labels and a real column named `series`. |
| Group and gap defaults | Use explicit structural groups in 1.0. Default to gaps for known missing cells, with explicit zero fill. | Compare monochrome series and stacks with known versus indeterminate grids. |
| New spellings | Treat precedence, `orderBy`, `missing`, synthetic references and `Place` as design choices. | Round-trip ambiguous input and inspect diagnostics and migration diffs before freezing syntax. |

## Explicitly deferred

- PDL changes, a relational language inside Algraf, new native engines,
  an optimizer that distributes products automatically and a 3D renderer.
- A general chart-composition language, arbitrary transform calls, simplex
  coordinates, animation, implicit trajectory simplification, chained
  connections and a public infix `@` operator.
- Wholesale replacement of enum strings with dot-prefixed enum literals.
  Evaluate separately against qualified names, decimals and `..`.
- Removing legacy syntax, new rendering backends, publishing browser
  packages or changing downstream pins as part of planning.

## Validation and promotion workflow

1. Start with a failing case from the matrix. Record baseline, expected
   result, phase, spans and compatibility impact. Use [the architecture
   checklist](V1_ARCHITECTURE_CHANGES.md#8-verification-by-boundary) for
   test ownership.
2. Promote only the affected design rule into the relevant normative
   sections. Register any new code in §26 and `algraf-core` together
   before emission. Implement and test the slice. Keep future notes distinct.
3. Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets`
   and `cargo test --workspace`. Check the standalone WASM target, VS Code
   and demo builds when affected. Verify CLI, LSP and browser diagnostics
   against the same fixtures.
4. For new features or fixes add examples and README coverage. Regenerate
   affected outputs and inspect PNGs, legends, guides, bounds, grouping and
   interactions. Compare deterministic plans and backend output.
5. Record status and tests per item. On completion align the release
   stamps and milestone, refresh the generated language reference and
   confirm npm availability independently. At planning time the verified
   consumer pins are `algraf-wasm@0.92.1` and `algraf-editor@0.92.0`.
