# An algebra of layouts

[Space algebra](ALGRAF_ALGEBRA.md) · [Language specification](ALGRAF_SPEC.md) · [Reasoning and evidence](V1_2_0_SPEC.md)

> **Design exploration.** The six programs below
> use proposed syntax. They describe experiments for language design.
> Only the example explicitly marked **Runs today** uses the released
> language throughout.

How much of a treemap should an author have to compute before calling
Algraf? For a compiler with 10,000 lines, we know that 4,000 belong to
the parser. We would like to specify which groups divide the page and
let the language work out where the parser belongs.

Consider these two steps inside a partition.

```algraf
Split(x: subsystem, weight: lines)
Split(y: component, weight: lines)
```

The first divides the width by subsystem. The second divides the height
**inside each subsystem** by component. Change the second `y` to `x` and
the boxes become a single strip. Keep the intermediate intervals and
place them at different depths and the strip becomes an icicle.

The question running through this document is **what information has to
survive each split?** There are three increasingly strong answers.
We can keep the final boxes, keep the whole subdivision tree, or let
authors name a region and do further work on its members. The examples
help decide how much of that distinction belongs in the language.

| Experiment | What the author changes | What to look for |
| --- | --- | --- |
| [Normalized stacked bars](#1-normalized-stacked-bars) | Omit one weight | 2/3 of a group can mean 1/3 of the page |
| [Treemap](#2-treemap) | Weight both axes by the same measure | The parser gets 40% of the page |
| [Marimekko](#3-marimekko) | Supply group shares and conditional shares | A repeated measurement can be counted twice |
| [Icicle](#4-icicle) | Split twice on x and show ancestors | Four leaves become seven nodes |
| [Flame graph](#5-flame-graph) | Split a path of unknown depth | Some samples end at an internal node |
| [Sunburst](#6-sunburst) | Change the coordinate system | 40% of a turn occupies 2/9 of the disk |

[Mathematical model](#mathematical-model) · [Competing syntaxes](#competing-syntaxes) · [What could the compiler verify?](#what-could-the-compiler-verify) · [Decisions to test](#decisions-to-test)

## The working vocabulary

Use one tentative spelling throughout the experiments so that a small
change in meaning is easy to spot.

- `Partition(steps: […])` reads the table selected by
  [`Derive`](ALGRAF_SPEC.md#74-derive-declaration). Start with all its
  rows in the unit square. Each successive step acts separately on the
  children of the preceding step.
- `Split(x: key)` divides each current region horizontally into adjacent
  x intervals, one per distinct key in that region. `Split(y: key)`
  divides its y interval. The first key encountered gets the low end of
  the interval. Scale reversal controls where that end appears.
- With no weight, each sibling key gets the same length. With
  `weight: lines`, add the lines of all rows in each child and give the
  child that fraction of its parent's length on the chosen axis.
- The default result is an ordinary table with one row per complete
  key path. It contains the grouping keys, four bounds `x0, x1, y0, y1`
  and two midpoints `midx, midy`. The source rows stay available
  **during** subdivision. Materializing a table ends that access.

These are the only new ideas needed for the first two experiments.
Later sections identify each extra assumption as it first appears.

## 1. Normalized stacked bars

Four observations in `compiler-hierarchy.csv` supply experiments 1, 2,
4 and 6. No column contains a position.

```csv compiler-hierarchy.csv
subsystem,component,lines
Front end,Lexer,2000
Front end,Parser,4000
Back end,Emitter,2500
Back end,Linker,1500
```

**Runs today.** For a comparison of the composition of two subsystems,
the existing bar layer is enough.

```ag
Chart(data: "compiler-hierarchy.csv") {
    Space(subsystem * lines) {
        Bar(fill: component, layout: "fill")
    }
}
```

**Proposed experiment.** Make the two allocation decisions explicit.
Here and in the treemap, the reversed y scale draws the first component
at the top. The normalized coordinates themselves increase from 0 to 1.

```algraf
Chart(data: "compiler-hierarchy.csv") {
    Theme(name: "void")
    Derive cells = Partition(steps: [
        Split(x: subsystem),
        Split(y: component, weight: lines)
    ])

    Scale(axis: x, domain: [0, 1], expand: 0)
    Scale(axis: y, domain: [0, 1], expand: 0, reverse: true)
    Space((x0 .. x1) * (y0 .. y1), data: cells) {
        Rect(fill: component, legend: false)
    }
    Space(midx * midy, data: cells) {
        Text(label: component, size: 16)
    }
}
```

The first split puts rows 1 and 2 in the left half and rows 3 and 4 in
the right half. The second has **two denominators**, 6,000 and 4,000.

| Component | x interval | y interval | Area of unit square |
| --- | --- | --- | ---: |
| Lexer | [0, 1/2] | [0, 1/3] | 1/6 |
| Parser | [0, 1/2] | [1/3, 1] | 1/3 |
| Emitter | [1/2, 1] | [0, 5/8] | 5/16 |
| Linker | [1/2, 1] | [5/8, 1] | 3/16 |

Parser takes two thirds of Front end. Both programs express that
within-group fraction on these four rows. The bar layer has its own
spacing, ordering and stacking rules. The proposed table also lets
another layer use the centers of the cells.

**Test the default.** Replace the Parser row by two rows of 1,500 and
2,500 lines. Equal widths still means half the width per **key**,
even though the row counts are now three and two. The weighted second
split still produces one Parser box.

## 2. Treemap

Change only the first split. Both levels now allocate space by lines.

```algraf
Chart(data: "compiler-hierarchy.csv") {
    Theme(name: "void")
    Derive cells = Partition(steps: [
        Split(x: subsystem, weight: lines),
        Split(y: component, weight: lines)
    ])

    Scale(axis: x, domain: [0, 1], expand: 0)
    Scale(axis: y, domain: [0, 1], expand: 0, reverse: true)
    Space((x0 .. x1) * (y0 .. y1), data: cells) {
        Rect(fill: component, legend: false)
    }
    Space(midx * midy, data: cells) {
        Text(label: component, size: 16)
    }
}
```

The intermediate regions show why it matters that a parent retains its
members. Row numbers below start at one after the header.

| Parent | Member rows | Lines | x interval | Children available to the next step |
| --- | --- | ---: | --- | --- |
| Front end | 1, 2 | 6,000 | [0, 3/5] | Lexer, Parser |
| Back end | 3, 4 | 4,000 | [3/5, 1] | Emitter, Linker |

After both steps the public table could look like this, with exact
fractions shown for readability.

| subsystem | component | x0 | x1 | y0 | y1 | midx | midy |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Front end | Lexer | 0 | 3/5 | 0 | 1/3 | 3/10 | 1/6 |
| Front end | Parser | 0 | 3/5 | 1/3 | 1 | 3/10 | 2/3 |
| Back end | Emitter | 3/5 | 1 | 0 | 5/8 | 4/5 | 5/16 |
| Back end | Linker | 3/5 | 1 | 5/8 | 1 | 4/5 | 13/16 |

The parent total cancels.

$$
A(\mathrm{Parser})
= \frac{6000}{10000}\,\frac{4000}{6000}
= \frac{4000}{10000}.
$$

That cancellation is the reason for the first weight. Omitting it in
experiment 1 was equally deliberate. The two programs answer different
questions about the same data.

This is a **slice-and-dice** treemap. Alternating axes imposes no bound
on aspect ratio. Optimizing for nearly square boxes would introduce a
different objective and potentially a dependency on the viewport.

**Test the output.** To put one heading above each subsystem we need
two parent centers. The component table has four rows. Drawing the
subsystem label on every row duplicates both headings. A one-step
partition would give the right two centers. Can we reuse that first
step? This is the first case for naming part of a layout.

## 3. Marimekko

The market example supplies the share of each region and the mix of
plans within it. Here are those measurements in long form. In
`markets.csv` the 42 on each North row is **the same measurement**.

```csv markets.csv
region,plan,region_pct,plan_pct
North,Basic,42,57
North,Pro,42,26
North,Plus,42,17
South,Basic,28,35
South,Pro,28,28
South,Plus,28,37
West,Basic,18,24
West,Pro,18,42
West,Plus,18,34
East,Basic,12,45
East,Pro,12,35
East,Plus,12,20
```

**Extra proposal under test.** The optional `reducer: "constant"`
requires every member of a child to agree on its weight and takes
that value once. A conflict such as 42 and 43 for North would be an
error. This reducer would apply only to the split that requests it.

```algraf
Chart(data: "markets.csv") {
    Theme(name: "void")
    Derive cells = Partition(steps: [
        Split(x: region, weight: region_pct, reducer: "constant"),
        Split(y: plan, weight: plan_pct)
    ])

    Scale(axis: x, domain: [0, 1], expand: 0)
    Scale(axis: y, domain: [0, 1], expand: 0)
    Space((x0 .. x1) * (y0 .. y1), data: cells) {
        Rect(fill: plan, stroke: "#ffffff", strokeWidth: 1,
             tooltip: [region, plan])
    }
}
```

The x intervals are [0, .42], [.42, .70], [.70, .88] and [.88, 1].
North Basic has y interval [0, .57]. South Basic starts at the same
height and ends at .35. Their identities are (North, Basic) and
(South, Basic). Combining all rows named Basic before the second split
would destroy that distinction. The white strokes separate same-colored
neighbors. Area calculations use the unpainted bounds.

$$
P(\mathrm{North},\mathrm{Basic})
= P(\mathrm{North})\,P(\mathrm{Basic}\mid\mathrm{North})
= 0.42 \times 0.57 = 0.2394.
$$

**A misleading success.** Summing `region_pct` gives the correct widths
on this input by accident. Every region has three rows, so the common
factor of three cancels. Merge East's Pro and Plus rows into Other with
55% of East. Now a sum gives East a width of
$24/(126+84+54+24)=1/12$, although its market share is still 12%.
This is a useful counterexample for a future verifier.

**A smaller language is possible.** If the input instead gives the
number of subscribers for each region and plan, both splits can simply
use `weight: subscribers`. For a population of 10,000 that would be
2,394 subscribers in North Basic. No reducer is necessary. The design
choice is whether Algraf should accept both representations directly.
Even with a constant reducer, normalization alone cannot establish
that values advertised as percentages originally added up to 100.

## 4. Icicle

Two weighted x splits put all four components in a single strip.
Try drawing the strip, then the same intervals at every depth.

```text
0                   0.2                                     0.6                      0.85           1
|                                            Compiler                                               |
|                         Front end                         |               Back end                |
|       Lexer       |                Parser                 |         Emitter        |    Linker     |
```

**Extra proposal under test.** `emit: "nodes"` exposes the hierarchy in
a single table. `root: "Compiler"` includes a named row for the initial
square at depth zero. Without a named root, the first groups begin at
depth zero. Every node has an interval from `depth` to `depth_end`, where
`depth_end` is the next integer. Use that interval as the y position
and its midpoint `mid_depth` for labels.

```algraf
Chart(data: "compiler-hierarchy.csv") {
    Theme(name: "void")
    Derive nodes = Partition(steps: [
        Split(x: subsystem, weight: lines),
        Split(x: component, weight: lines)
    ], emit: "nodes", root: "Compiler")

    Scale(axis: x, domain: [0, 1], expand: 0)
    Scale(axis: y, domain: [0, 3], expand: 0, reverse: true)
    Space((x0 .. x1) * (depth .. depth_end), data: nodes) {
        Rect(fill: name, legend: false, tooltip: name)
    }
    Space(midx * mid_depth, data: nodes) {
        Text(label: name, size: 16)
    }
}
```

Here are the seven rows in parent-before-children traversal order.
Short IDs stand for distinct key paths. The source rows column is
included to explain membership and need not be materialized.

| ID | Parent | name | Source rows | x interval | Depth interval |
| --- | --- | --- | --- | --- | --- |
| 0 | — | Compiler | 1–4 | [0, 1] | [0, 1] |
| 1 | 0 | Front end | 1, 2 | [0, .6] | [1, 2] |
| 2 | 1 | Lexer | 1 | [0, .2] | [2, 3] |
| 3 | 1 | Parser | 2 | [.2, .6] | [2, 3] |
| 4 | 0 | Back end | 3, 4 | [.6, 1] | [1, 2] |
| 5 | 4 | Emitter | 3 | [.6, .85] | [2, 3] |
| 6 | 4 | Linker | 4 | [.85, 1] | [2, 3] |

The true y interval of **each** of these regions is [0, 1]. Drawing
those bounds for all seven rows would overpaint the ancestors.
The depth interval is a separate view. In it, Parser spans 40% of its
row and occupies $0.4/3$ of the plot.

The construction works because all refinements were along x. Try
changing the second split to y while continuing to draw depth on y.
Lexer and Parser would now share the same x interval and depth.
That overlap is a counterexample to the idea that *any* subdivision
can be shown as an icicle by selecting a different pair of columns.

## 5. Flame graph

Here are the nine original records in `sampled-stacks.csv`. Each count
belongs to an entire observed stack. A sample contributes once to
every prefix of its stack. Source order determines the order of
siblings, and proximity along x says nothing about elapsed time.

```csv sampled-stacks.csv
call_stack,samples
main;compile;parse;scan;read,18
main;compile;parse;scan;token,11
main;compile;parse;build AST,10
main;compile;check;types;unify,13
main;compile;check;resolve,9
main;compile;emit;lower,10
main;compile;emit;write,7
main;load;open,8
main;load;decode;UTF-8,14
```

**Extra proposal under test.** Give the final weighted split a
`separator`. Decode each key as a sequence of components, refine by the
next component while one exists, and identify nodes by the complete
prefix. Here `main` is already present, so omit the synthetic root.
Leave the y scale increasing upward to put callers below their callees.

```algraf
Chart(data: "sampled-stacks.csv") {
    Theme(name: "void")
    Derive frames = Partition(steps: [
        Split(x: call_stack, weight: samples, separator: ";")
    ], emit: "nodes")

    Scale(axis: x, domain: [0, 1], expand: 0)
    Scale(axis: y, domain: [0, 5], expand: 0)
    Space((x0 .. x1) * (depth .. depth_end), data: frames) {
        Rect(fill: name, legend: false, tooltip: [name, allocation])
    }
    Space(midx * mid_depth, data: frames) {
        Text(label: name, size: 11)
    }
}
```

Nine source rows yield 18 distinct prefixes and 100 samples at `main`.
Follow one branch.

| Prefix ending in | Member rows | Inclusive samples | x interval | Depth |
| --- | --- | ---: | --- | ---: |
| main | 1–9 | 100 | [0, 1] | 0 |
| compile | 1–7 | 78 | [0, .78] | 1 |
| parse | 1–3 | 39 | [0, .39] | 2 |
| scan | 1, 2 | 29 | [0, .29] | 3 |
| read | 1 | 18 | [0, .18] | 4 |
| token | 2 | 11 | [.18, .29] | 4 |

**The difficult case is a stack that ends early.** Consider just
`main;parse` with 3 samples and `main;parse;scan` with 7. Parse covers
10 samples. Scan is its only child. A rule that normalizes the
continuing rows alone would incorrectly give scan all 10 samples.

For a prefix $p$, distinguish the weight $W(p)$ of rows beginning with
$p$ from the terminal weight $T(p)$ of rows ending exactly there.

$$
W(p)=T(p)+\sum_{q\ \mathrm{child\ of}\ p} W(q).
$$

Divide by $W(p)$ when placing the children. Reserve the terminal share
at the high end of the parent interval. In the two-row example scan
gets [0, .7]. Nothing is drawn above [.7, 1]. Conservation now includes
the terminal remainder. The sum of *visible child widths alone* may be
smaller than the parent width.

The sequence `main;parse;parse` is valid. Its two parse frames have
different identities. A literal separator in a frame name is ambiguous
under this shorthand. A dedicated path constructor could make decoding,
escaping and invalid components explicit. The same prefix semantics
would apply to a hierarchy stored as slash-separated file paths.

## 6. Sunburst

Reuse the icicle's subdivision exactly. Map x to angle and increasing
depth to radius. The root moves to the center. Drop the reversal of
the radial scale and leave out the labels to isolate the sectors.

```algraf
Chart(data: "compiler-hierarchy.csv") {
    Theme(name: "void")
    Derive nodes = Partition(steps: [
        Split(x: subsystem, weight: lines),
        Split(x: component, weight: lines)
    ], emit: "nodes", root: "Compiler")

    Scale(axis: x, domain: [0, 1], expand: 0)
    Scale(axis: y, domain: [0, 3], expand: 0)
    Space((x0 .. x1) * (depth .. depth_end),
          data: nodes, coords: "polar", theta: "x") {
        Rect(fill: name, legend: false, tooltip: name)
    }
}
```

**Extra proposal under test.** A polar rectangle with two extents
would cover an annular sector. The current compiler rejects this use of
[extent endpoints](ALGRAF_SPEC.md#395-extents-and-connections) with
E1308, even if given the seven rows in a CSV. Supporting a full-turn
root, coincident angular endpoints at the seam and a zero inner radius
would be a separate change to the coordinate and mark contract.

For a unit disk, Parser occupies the angular interval from 72° to 216°
clockwise from the top and the radial interval $[2/3,1]$. Its angular
share is .4. Its share of the whole disk is

$$
\frac{\tfrac12(1^2-(2/3)^2)(0.4\cdot 2\pi)}{\pi}
= 0.4\left(1-\frac49\right)=\frac29.
$$

Parser still covers 40% of its **ring**. Equal radial increments give
different areas to different rings. This is a useful place for the
compiler to ask which quantity a correctness claim refers to.

| View of Parser | Within Front end | Of a whole level | Of the full drawing area |
| --- | ---: | ---: | ---: |
| Normalized columns | 2/3 of height | 1/3 of the tiled plane | 1/3 |
| Treemap | 2/3 of height | 2/5 of the tiled plane | 2/5 |
| Icicle | 2/3 of parent width | 2/5 of a row | 2/15 |
| Sunburst | 2/3 of parent sweep | 2/5 of a ring | 2/9 |

These are ideal geometric fractions. The denominator in the last
column is the tiled rectangle, the three-band rectangle or the disk
as appropriate. It excludes margins and legends.

## Mathematical model

### Regions and membership

Use the [space algebra's row occurrences](ALGRAF_ALGEBRA.md#domains-and-observations).
A table $D$ is a finite ordered sequence. Two identical records at
different positions are two observations. Start with the region

$$
R_0=([0,1],[0,1],(),(1,\ldots,n)).
$$

A region $R=(X,Y,p,I)$ has ordered closed intervals $X,Y$, a path
$p$ of typed keys, and an ordered subsequence $I$ of input row indices.
A row can belong to several ancestors. At one fixed split it belongs
to exactly one child. A shared geometric boundary never duplicates a
row. Data membership comes from keys.

One possible model for fixed keys separates building the tree from
choosing a table view. These are mathematical types. A partial arrow
means that some inputs can fail validation.

```text
Axis         = X | Y
Allocation   = Equal | Sum(NumericColumn) | Constant(NumericColumn)
Step         = Split(Axis, KeyColumn, Allocation)
Region       = { x, y, path, members }
Node         = { region, allocation, terminalMembers, children: List<Node> }
Build        = Table × NonEmptyList<Step> ⇀ Node
Leaves       = Node → Table
Nodes        = Node × Optional<RootLabel> → Table
```

`Constant` is the experiment in §3. The path form in §5 generalizes
a fixed list of steps to a final sequence of dynamically many keys.
`Build` returns the root of the tree. Each `Derive` binds **one
table** by composing `Build` with either `Leaves` or `Nodes`. Hiding
the root in the node view leaves the first groups as siblings with
no displayed parent. This model leaves the execution strategy open.

### One step

For a valid nonempty region, group $I$ by the current key. Let
$I_1,\ldots,I_k$ be the resulting nonempty subsequences in order of
first appearance. Inside each group preserve source order. Child $j$
extends $p$ by its key. Its allocation $m_j$ is one for equal groups,
the sum of the weight column over $I_j$ for additive groups, or the
common value for the constant reducer.

If the selected interval is $[a,b]$, put $M=\sum_j m_j$ and define

$$
t_0=a,\qquad
t_j=a+(b-a)\frac{\sum_{i=1}^{j}m_i}{M},\qquad
t_k=b.
$$

Child $j$ gets $[t_{j-1},t_j]$ along this axis and the parent's
interval along the other. The formula assumes finite nonnegative
allocations and $M>0$. At a path node with a terminal remainder,
use $k+1$ allocations in this formula. The last equals $T(p)$ and
reserves an interval without a child node.

### Composition

On a nonempty input with positive allocations, a fixed-key step
sends **one** region to an ordered sequence of regions.
A second step needs a region as input. Lift each step $s$ to a
function on a sequence by concatenating its results in order.

$$
\widehat{s}([R_1,\ldots,R_k])
= \operatorname{concat}\big(s(R_1),\ldots,s(R_k)\big).
$$

In programming terms this is `flatMap`. For a sequence of steps
$s_1,\ldots,s_d$, the final regions are

$$
(\widehat{s_d}\circ\cdots\circ\widehat{s_1})([R_0]).
$$

Keep the parent links from each application to recover the tree.
The empty sequence acts as the identity on the current regions, even
if the author-facing form requires at least one step. Composition is
associative on valid inputs. A separate `Repeat` instruction would add
nothing to a fixed list of steps applied uniformly to all children.

**Order matters.** Take three equal rows (A, red), (A, blue), (B, red).
Split x equally by letter, then y equally by color. A-red gets 1/4
and B-red gets 1/2. Split y equally by color first and x equally by
letter second. A-red still gets 1/4, but B-red gets 1/4. Reversing
the steps changes which groups provide the denominators.

Even where two weighted x splits give the same leaf lengths as one
split on compound keys, position can differ. For rows A₁, B₁, A₂,
nested grouping visits A₁, A₂, B₁. A flat first-occurrence traversal
visits A₁, B₁, A₂. A rewrite that preserves weights can change both
positions and ancestry.

### What comes out of a partition?

The schema should be knowable from the input schema and the recipe,
even if the number of groups or the maximum stack depth is unknown.

| Projection | One row per | Candidate columns |
| --- | --- | --- |
| Default leaves, fixed keys | Complete key path reached by refinement | Original key names and types, `x0`, `x1`, `y0`, `y1`, `midx`, `midy` |
| Nodes | Observed prefix, plus an optional named root | Same geometric columns, `node_id`, `parent_id`, `name`, `depth`, `depth_end`, `mid_depth`, `allocation` |
| Explanation | Region under inspection | Source row identities, step, sibling order, numerator, denominator and terminal remainder |

Bounds and midpoints are numeric. A node's `name` is a display label.
Its identity is the full typed path, independent of the label. The
topmost nodes have null parent IDs. A synthetic root has no incoming
allocation. The allocation of other nodes is the numerator used to
place each one in its parent. For equal allocation it is 1, regardless
of how many observations belong to the node. A path split in this
experiment always uses additive weights and emits nodes.

A source column such as `lines` may have several values in a leaf.
Carrying it through unchanged would pick an arbitrary value. The
smallest projection exposes just the keys and positions. A request
for totals, local shares or member counts should state which reduction
or denominator is intended.

### Boundary cases worth deciding explicitly

These are proposed policies for testing the model. They are more
restrictive than some existing statistics.

| Case | Candidate behavior and reason |
| --- | --- |
| Empty input with known schema | Return no rows, including no synthetic root. |
| Unobserved combination of keys | Allocate no child. A complete grid would need a separate domain rule. |
| Missing key, missing weight, negative or non-finite weight | Reject with a row and field before dividing. If omission is offered later, select valid rows once for all levels. |
| Zero allocation among positive siblings | Keep membership and the zero-length interval. Stop a collapsed branch before dividing again. In a leaves table, emit it only if its key path is complete. |
| All allocations zero in a positive-area parent | Report the parent path and the undefined denominator. Silently switching to equal widths invents a distribution. |
| Conflicting constant values | Report the child path and two disagreeing rows. |
| Both axes or neither in one step | Ask for exactly one axis. Splitting both needs an order. |
| Colliding output names, such as a key named `x0` | Diagnose the collision. An explicit naming policy would be needed to admit it. |
| Empty path component or ambiguous delimiter | Reject empty components. Restrict the shorthand to data where the delimiter is reserved. |

A zero-width cell still has a midpoint. A text layer can draw a label
there. Geometry, label visibility and the presence of a table row are
three different questions.

## Competing syntaxes

The same four compiler rows let us compare surface designs without
also changing the underlying mathematics.

### A. Parallel lists

```algraf
Derive cells = Partition(lines, by: [subsystem, component], axes: [x, y])
```

This is short for a shared measure. The association of a key with its
axis depends on matching indices. Expressing the normalized columns
would require another convention for a mixture of equal and weighted
allocation. The Marimekko adds a per-level choice of reducer.

### B. Ordered instructions

```algraf
Derive cells = Partition(steps: [
    Split(x: subsystem, weight: lines),
    Split(y: component, weight: lines)
])
```

The key, axis and allocation policy travel together. Repeating an axis
is natural. Every column is bound against the same input schema,
including a table selected with `Derive cells from measurements = …`.
The row subset changes at each step. Ordinary `from cells` consumers
see only the materialized columns.

The original sketch used `Partition(Split(subsystem, axis: x, …), …)`.
The parser expects a space expression in that position and reports
E0006 for the nested call. The named list above already
round-trips through the formatter. Checking it reports E1403 for
unknown statistic `Partition`. B lets us explore the semantics
using the existing grammar.

### C. Name a recipe

```algraf
let groups = Split(x: subsystem, weight: lines)
Derive headings = Partition(steps: [$groups])
Derive cells = Partition(steps: [$groups, Split(y: component, weight: lines)])
```

This solves the heading problem without duplicating the first decision.
A reusable instruction describes work. Each use would resolve its
column references in the receiving table and validate their types.
The existing `let` rejects this value with E1701. Extending `let`
would require deciding whether recipes can cross table and chart
boundaries. It would imply no guarantee about sharing execution.

### D. Name an intermediate result

```algraf
Derive groups = Split(x: subsystem, weight: lines)
Derive cells from groups = Split(y: component, weight: lines)
```

Now `groups` must retain access to `component` and `lines`. Consider
what an ordinary `Space(midx * midy, data: groups)` should see. There
are two positions for headings and four source observations. Returning
four rows duplicates the headings. Returning two plain rows loses the
component values.

A public region type could expose a table view for drawing and a
member view for further refinement. The language would have to
distinguish the views when resolving columns for any downstream
operation, including an ordinary `Summary`. The motivating experiment
for D would be two different computations on **the members of a named
region**. Merely drawing the same computed rectangles and labels twice
already works with B.

### Keep the boundary with space algebra explicit

`Space(bounds)` and `Space(center)` would require a single identifier
to stand for a product of extents or a pair of coordinates. Those
names can already be data columns. The explicit expressions in the
six programs avoid that ambiguity and allow a node's x interval to
be combined with its depth.

The existing `by` still groups observations on shared axes. The
existing `/` still forms nested bands or panels, and `Layout` still
arranges panels. These constructs can operate on a partition's output.
They do not retroactively change which rows supplied its denominators.
For example, faceting the finished boxes by subsystem would leave
their computed widths intact. Running the recipe independently for
each subsystem would give each subsystem a fresh unit square.

## What could the compiler verify?

### Laws of subdivision

For a valid positive-area parent $R$, let $A(R)$ be the product of its
interval lengths in layout coordinates. In an ordinary fixed-key split,

$$
A(R_j)=A(R)\frac{m_j}{M},\qquad
\sum_j A(R_j)=A(R).
$$

One interval is multiplied by the local fraction. The other is
unchanged. The boundary sequence is nondecreasing, starts at the
parent's lower bound and ends at its upper bound. This proves
containment, coverage and disjoint interiors. At a path node include
the terminal remainder for coverage. Shared edges have zero area.

Three useful consequences follow.

1. **Unit invariance.** Multiplying every sibling allocation by the
   same positive constant leaves each boundary unchanged in exact
   arithmetic. Converting lines to thousands of lines preserves the
   layout.
2. **Global proportionality.** Suppose every step sums the same
   nonnegative additive measure $W$ over the same eligible rows.
   For a positive branch $R_0,\ldots,R_d$, complete child membership
   makes each sibling total equal to the parent's weight. Hence

   $$
   \frac{A(R_d)}{A(R_0)}
   =\prod_{i=1}^{d}\frac{W(R_i)}{W(R_{i-1})}
   =\frac{W(R_d)}{W(R_0)}.
   $$

   This proof is independent of the axis choices. An equal split can
   satisfy the same law on a particular input with equal child totals.
   The rule alone gives no such guarantee.
3. **Refining a record.** Replace a row by adjacent rows with the same
   key path and weights summing to the original. For additive splits,
   every affected sum and each first occurrence order stays the same.
   Leaf geometry survives. Member counts and observation identities
   change. This is why an equivalence check needs a declared observable.

These are statements about ideal layout geometry. A numerical check
would need a tolerance. A common nonsingular affine transform scales
all areas by the same factor, so it preserves the ratios. A claim about
visible ink also needs the effects of clipping, strokes, padding,
overlap and coordinate transformations. Adding the areas of nodes at
several depths counts the same observations multiple times.

### Example evidence

A future explanation for the treemap could show where a single box
came from. The following is illustrative output.

```text
Front end / Parser                       source row 2
  x    Front end    6,000 / 10,000       [0, 3/5]
  y    Parser       4,000 /  6,000       [1/3, 1]
  area              2/5 of the unit square
  center            (3/10, 2/3)
```

The [existing evidence vocabulary](V1_2_0_SPEC.md#1-interface-and-evidence)
could distinguish several claims. No new CLI requirement names are
assumed here.

| Claim | Candidate evidence |
| --- | --- |
| The children of a valid ordinary split tile the parent | **Proven** by monotone boundaries in the model |
| Every split in this file has a positive denominator | **Checked** by inspecting the supplied rows |
| Area represents the intended population | **Conditional** on the measure having the intended units and population, as well as the geometric premises |
| The equal-width example gives Parser its global share of lines | **Refuted** by 1/3 versus 2/5 |
| Visible label ink is proportional to lines | **Unknown** from subdivision alone |

A small counterexample to a universal claim about equal widths needs
only two keys with weights 1 and 2. The rule gives halves. The measure
requires thirds. One positive key could never distinguish the rules.

## Decisions to test

**Start the discussion with B, an ordered list of splits returning an
ordinary table.** This isolates the most important semantic choice,
whether each step refines the members of its parent. It preserves the
option of exposing named regions later.

| If we want to… | Next decision to test |
| --- | --- |
| Reuse the subsystem division for headings and boxes | Compare repeating one step with naming the recipe in C. |
| Consume precomputed regional shares | Decide whether checked constant reduction belongs here or in a separate aggregation stage. |
| Draw ancestors | Try the node projection with both synthetic and observed roots. |
| Accept folded stacks | Compare a separator option with an explicit path constructor using the terminal-sample counterexample. |
| Draw the sunburst | Define polar extents on a seven-row table independently of how those rows were obtained. |
| Run a second analysis inside each already named region | Revisit D and require an explicit rule for accessing members. |

Signed accumulation, centering, insets, graph routing and flow layouts
can be explored separately. None is required to resolve the six
experiments. The smallest useful test of this algebra is still the
difference between normalized columns and the treemap. Can an author
change the meaning of the area with one weight argument, and can the
compiler explain exactly why?
