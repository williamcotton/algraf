# Algraf 1.1.0 specification

[Language reference](ALGRAF_SPEC.md) · [Mathematical algebra](ALGRAF_ALGEBRA.md) · [Interactive guide](https://williamcotton.github.io/algraf/docs/algebra/) · [Release plan](V1_1_0_PLAN.md)

This document defines the breaking changes from 1.0.10 and the behavior
that each Algraf host must expose. The [complete specification](ALGRAF_SPEC.md)
defines the rest of the language. Its [§39](ALGRAF_SPEC.md#39-structural-algebra-in-10)
gives the grammar and operator laws.

## 1. One source language

All charts MUST use the structural algebra, including standalone chart
analysis, documents with multiple charts, glyphs, editor snapshots and
in-memory browser sources. A chart can begin directly with `Chart`.

```ag
Chart(data: "temperature_readings.csv") {
    Space(day * noon by city) { Line(stroke: city) }
}
```

The implementation release is **1.1.0**. The language version remains
**1.0**. The optional document header MAY contain `features`, `version`
or both. A language pin accepts exactly the strings `"1.0"` and `"1.0.0"`
and has no effect on the algebra. A formatter MUST preserve the author's
header choice. No header is needed for the operators below.

```ag
Algraf(features: ["sql"])
Chart(data: Sqlite("sales.db", "SELECT region, revenue FROM sales ORDER BY region")) {
    Space(region * revenue) { Bar(fill: region, layout: "stack") }
}
```

Local SQLite still requires the `sql` gate and a capable native host.
Feature gates cannot enable browser filesystem access. The reserved
names `network`, `plugins` and `experimental` grant no access.

| Condition | Required diagnostic |
| --- | --- |
| Empty header, invalid arguments or malformed version | E0022 |
| Unsupported version, including any 0.x pin or the release number 1.1.0 | E0023 |
| Unknown or duplicate feature | E0024 |
| Required feature unavailable or disabled | E0025 |

## 2. Roles, alternatives and groups

In descending precedence after parentheses, the operators are `/`,
`..`, `*`, `+`, `->` and contextual `by`. Each expression is interpreted
in the active table and row selection. Successive choices preserve
order and duplicate occurrences. Products combine positions within a
row. They MUST NOT form pairs across rows.

| Expression | Result for a complete row |
| --- | --- |
| `(type / quarter) * amount` | One mark position with type inside quarter |
| `day * low .. high` | One horizontal position and one vertical extent |
| `day * (low + high)` | Two tagged positions on the same axes |
| `x0 * y0 + x1 * y1` | Two paired positions |
| `(x0 + x1) * (y0 + y1)` | Four combinations |
| `x0 * y0 -> x1 * y1` | One directed connection |
| `day * noon by city` | One position in the city's group on shared axes |
| `(day * noon) / city` | One position in the city's panel |

A complete choice traverses arms before rows. Choices inside product
factors traverse rows before combinations. A generated key is called
`series`, then `__series`, then `__series_1` and so on until unique.
It participates in grouping even if paint is constant. Repeated `by`
keys and a layer's explicit `group:` refine membership. A line, path,
area, ribbon or fitted curve MUST retain its grouping when recolored.

Line traversal defaults to ascending x and Path to input order. Use
`orderBy: [field]` for a stable ascending order within each group.
For an observed x grid, `missing: "gap"` breaks incomplete runs or stacks,
`"omit"` joins available observations and `"zero"` supplies zero for a
known missing cell. A present zero remains a measurement.

## 3. Panels, extents and placement

A family key partitions observations before a generated statistic runs.
`Space(score / cohort)` with Histogram creates a panel for each cohort.
An explicit grid MUST use the keys of the space. For instance,
`(x * y) / col_band / row_band` works with
`Layout(facetRows: row_band, facetCols: col_band)`. Empty grid positions
reserve space and contribute no rows. Fixed axes share training domains
across panels. Free axes use local selections.

An extent binds lower and upper roles. Both endpoints participate in scale
training. Interval consumes one extent, Ribbon consumes a y extent and
Rect can consume two extents. Directed endpoints retain order. A Point
on a directed pair emits two pickable marks. A zero-length Arrow has no
head. `Interval` and `Arrow` are reserved geometry names. Repeating the
same endpoint role in a property and the space is invalid.

A glyph still selects child rows by its key map. Duplicate host rows
produce separate placements. A shared domain MUST NOT admit another
host's rows into a reducer. Diameter uses `size`. Proportional disk area
uses `area` with a zero-origin square-root radius scale. See
[§39.7](ALGRAF_SPEC.md#397-keyed-placement-and-scales) for units and limits.

## 4. Distributions and layouts

A Histogram MUST use a common grid to compare within-bin groups. A named
`group:` or the key from tagged alternatives creates these groups.
An enclosing `by` creates independent reductions on shared axes. A mapped
`fill` must name a grouping key. A literal fill changes only the paint.

For bin $[l,r]$, group index $k$ starting at zero, $m$ groups,
counts $n_k$ and $s_k=\sum_{j<k}n_j$, set $w=(r-l)/m$.
The same count table supplies all three layouts.

| `layout` | Bin interval | Count interval |
| --- | --- | --- |
| `"stack"` (default) | $[l,r]$ | $[s_k,s_k+n_k]$ |
| `"overlay"` | $[l,r]$ | $[0,n_k]$ |
| `"dodge"` | $[l+kw,l+(k+1)w]$ | $[0,n_k]$ |

Bins precede groups in output order. Group order follows first appearance.
[Horizontal orientation](../examples/horizontal_dodged_histogram.ag) exchanges the physical axes. Annotations in the
same generated space use the trained bin and count axes.

```ag
Chart(data: "astronauts.csv") {
    Space(mission_age + selection_age) {
        Histogram(layout: "overlay", binWidth: 1, alpha: 0.8)
    }
}
```

The [full chart](../examples/astronauts.ag) overlays mission and selection
ages to compare two distributions with a common baseline. Use
[side-by-side bars](../examples/dodged_histogram.ag) to avoid occlusion,
or [panels](../examples/temperature_histograms.ag) for separate populations.
Density estimates each tagged series independently and uses the actual
generated key for its default color and legend.

## 5. Diagnostics and tooling

| Condition | Result |
| --- | --- |
| More than two physical drawing axes | E1306 |
| Conflicting space and grid keys | E1307 |
| Incompatible structural roles or key, more than 4096 alternatives per row, histogram layout without a within-bin group or fill outside the grouping keys | E1308 |
| Temporal input with within-bin grouping | E1404 |
| Missing or reversed row bounds | Skip invalid pairs and summarize with R0007 |

The former parentheses and source-mode diagnostics E1305 and E1309 are
retired. No code action should offer a fix for either. CLI, LSP and WASM
share parsing and semantics. `algraf ir --json` retains `structural: true`
for inspection. No mode switch is needed in the Rust IR. Browser runtime
and editor packages have independent distribution versions.

## 6. Migration and conformance

1. Render a baseline with the original binary and save the source data.
2. Remove obsolete version arguments. Keep feature declarations where needed.
3. Make line and reducer groups explicit. Check outer band order, panel
   paths, interval roles, histogram layout and gaps against the
   [migration table](ALGRAF_SPEC.md#398-migration).
4. Run `algraf check` and `algraf render`. Compare counts, scales, legends
   and annotation positions. Successful parsing alone cannot establish
   graphical equivalence.

The repository checks the [canonical astronauts SVG](../examples/astronauts.svg)
against the CLI. The browser build renders the guide, live lessons and
[demos](https://williamcotton.github.io/algraf/demos/) through local WASM.
[Tooling](https://williamcotton.github.io/algraf/docs/tooling/) covers
installation and editor verification.
