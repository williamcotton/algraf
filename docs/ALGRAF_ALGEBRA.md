# The algebra of Algraf

[Interactive edition](https://williamcotton.github.io/algraf/docs/algebra/) · [Language specification, §39](ALGRAF_SPEC.md#39-structural-algebra) · [Example gallery](../examples/README.md)

A `Space` expression determines how many observations each row contributes,
which positions belong together and how marks connect them. This guide
develops those rules through small experiments. Save each CSV under the
name used in its chart and run one program at a time, or edit the examples
in the interactive edition with the data already loaded.

## Four readings of one row

Take the first row of `moves.csv`. It gives two x coordinates, 1 and 4,
and two y coordinates, 2 and 5. Do they specify two points, four corners,
a rectangle, or a movement? Keep the numbers fixed and change the expression.

```csv moves.csv
item,x0,y0,x1,y1
A,1,2,4,5
B,5,1,8,3
C,2,6,6,8
```

```ag
// Paired points
Chart(data: "moves.csv", width: 480, height: 310) {
    Theme(name: "minimal")
    Space(x0 * y0 + x1 * y1) {
        Point(fill: item, size: 7, tooltip: [item, series])
    }
}
```

```ag
// All combinations
Chart(data: "moves.csv", width: 480, height: 310) {
    Theme(name: "minimal")
    Space((x0 + x1) * (y0 + y1)) {
        Point(fill: item, size: 7, tooltip: [item, series])
    }
}
```

```ag
// Rectangles
Chart(data: "moves.csv", width: 480, height: 310) {
    Theme(name: "minimal")
    Space((x0 .. x1) * (y0 .. y1)) {
        Rect(fill: item, alpha: 0.75)
    }
}
```

```ag
// Arrows
Chart(data: "moves.csv", width: 480, height: 310) {
    Theme(name: "minimal")
    Space(x0 * y0 -> x1 * y1) {
        Arrow(stroke: item, strokeWidth: 3)
    }
}
```

| Construction | Value for row A | Observations over three rows |
| --- | --- | ---: |
| Choice of products | $(1,2), (4,5)$ | 6 |
| Product of choices | $(1,2), (1,5), (4,2), (4,5)$ | 12 |
| Product of extents | $[1,4]\times[2,5]$ | 3 |
| Directed connection | $(1,2)\to(4,5)$ | 3 |

All four descriptions have **two physical axes**. The first two differ in
which coordinates may vary independently. The third includes every point
inside the bounds as part of one region. The fourth distinguishes the start
from the end. Swapping the two endpoints reverses the arrow.

Try setting A's `x1` to 0. Its rectangle disappears because the x bounds
are now reversed. Its arrow still has a well-defined direction.

## Domains and observations

A table is a finite sequence of row occurrences $R=(r_1,\ldots,r_n)$.
Equal records at different indices still count twice. A column $c$ with
domain $D_c$ is a partial function on indices. Write $\bot$ for a missing
value. A numeric endpoint literal is a constant function.

$$
c:\{1,\ldots,n\}\longrightarrow D_c\cup\{\bot\}
$$

For each expression $E$ distinguish four objects.

1. **Signature** $\sigma(E)$ is the ordered list of axis roles and their
   domains. Its length $d(E)$ is the physical dimension.
2. **Value space** $V(E)$ is the set of possible structured positions,
   including bounds or orientation where appropriate.
3. **Observations** $O(E)$ retain the source index, the branch path and
   the realized value, in traversal order.
4. **Marks** are the output of a consumer of observations after selection,
   partitioning, statistical reduction and scale training.

For ordinary axes $x$ and $y$, $V(x*y)=D_x\times D_y$. The realized
support is the image of a single row index under both columns.

$$
S=\{(x(i),y(i))\mid i\in I,\ x(i)\ne\bot,\ y(i)\ne\bot\}
\subseteq D_x\times D_y
$$

Here $I$ is the current selection. Three rows $(1,4),(2,5),(1,4)$
give three observations, two occupied positions, and four possible pairs
from the observed axis values. A point layer can paint twice at the same
pixel. A count there is two. The unoccupied pairs have no implicit rows.

### Reading the grammar

From tightest to loosest, precedence is parentheses, `/`, `..`, `*`,
`+`, `->`, `by`. This grammar describes expressions inside `Space`.
A parser can recognize expressions that no geometry accepts.

```ebnf
Space      = Connection { "by" Key }
Connection = Choice [ "->" Choice ]
Choice     = Product { "+" Product }
Product    = Extent { "*" Extent }
Extent     = Nest [ ".." Nest ]
Nest       = Atom { "/" Key }
Atom       = QualifiedName | Number | "(" Space ")"
Key        = Ident | QuotedIdent
```

Thus `day * low .. high` binds the two bounds first. In
`x0 * y0 -> x1 * y1 by team`, both products form before the connection
and `by` partitions the whole result. Keys are single column names.
A repeated `by` refines the grouping tuple. Bare extent chains and
connection chains are errors. Arithmetic belongs in the input data.

### Type rules

Write $\Gamma\vdash E:\sigma$ when the active schema gives $E$ an
ordered signature $\sigma$. Let $\Vert$ concatenate signatures and
$\sim$ mean compatible corresponding roles and types. A signature
checks axes first. The consumer must also accept the resulting shape.

| Expression | Condition | Physical signature | Alternatives per complete row |
| --- | --- | --- | ---: |
| `c` | Resolved column | One scalar axis | 1 |
| `A * B` | Both operands valid | $\sigma_A\Vert\sigma_B$ | $m_A m_B$ |
| `A + B` | $\sigma_A\sim\sigma_B$ and matching hierarchy | Common signature | $m_A+m_B$ |
| `S by k` | Resolved key | $\sigma_S$ | $m_S$ |
| `S / k` | Family or inner band, according to position | Same dimension as S | $m_S$ |
| `a .. b` | Compatible ordered scalars | One bounded axis | 1 |
| `p -> q` | Compatible endpoints | Axes of one endpoint | 1 |

Integers and floats can share a numeric axis. Temporal values require
temporal counterparts. Text and Boolean choices cannot silently coerce.
A band choice must preserve both inner and outer columns. A geometry
column has a spatial role. An unknown type during editing can defer a
check until data arrives. Numeric literals such as 0 in `0 .. sales`
supply endpoints. An ordinary position needs a column.

The renderer supports one or two physical axes. A statistic may consume
more input fields. For example a third measurement used in a reduction
does not introduce a third screen axis. A categorical band still occupies
one axis even though its address contains two keys.

## Products and choices

Read `day * (low + high)` as two observations from each row. Replace
`high` by `low` to see why counting visible dots can undercount the
observations. Use `readings.csv` for both forms and their expansion.

```csv readings.csv
day,low,high
1,12,18
2,15,24
3,14,20
4,18,27
```

```ag
// Row first
Chart(data: "readings.csv", width: 480, height: 300) {
    Theme(name: "minimal")
    Space(day * (low + high)) {
        Point(fill: series, size: 7, tooltip: [day, series])
    }
}
```

```ag
// Arm first
Chart(data: "readings.csv", width: 480, height: 300) {
    Theme(name: "minimal")
    Space(day * low + day * high) {
        Point(fill: series, size: 7, tooltip: [day, series])
    }
}
```

```ag
// Duplicate low
Chart(data: "readings.csv", width: 480, height: 300) {
    Theme(name: "minimal")
    Space(day * (low + low)) {
        Point(fill: series, size: 7, tooltip: [day, series])
    }
}
```

### The per-row expansion

Let $L_i(E)$ be an ordered list of pairs $(p,v)$, with branch path $p$
and value tuple $v$. The empty path is $\epsilon$. Write $\Vert$ for
concatenation. A scalar contributes one item, even if evaluation later
finds a missing cell.

$$
L_i(c)=[(\epsilon,(c(i)))]
$$

Flatten adjacent choices into arms $A_0,\ldots,A_{k-1}$, retaining order.
Prefix each path with its arm ordinal, then concatenate the lists.

$$
L_i\left(\sum_j A_j\right)
=\mathop{\Vert}_{j=0}^{k-1}
[( (j)\Vert p,v )\mid(p,v)\in L_i(A_j)]
$$

A product pairs alternatives of the **same row**. The left loop is
outermost. Concatenation preserves the physical order of the factors.

$$
L_i(A*B)=[(p\Vert q,u\Vert v)\mid
(p,u)\in L_i(A),\ (q,v)\in L_i(B)]
$$

Consequently $m(c)=1$, $m(A+B)=m(A)+m(B)$ and
$m(A*B)=m(A)m(B)$. For a complete selection of $n$ rows there are
$n\,m(E)$ candidate observations. For a point layer with missing cells
the usable count sums an indicator over the required coordinates.

$$
N=\sum_{i\in I}\sum_{(p,v)\in L_i(E)}
\mathbf{1}\{\text{all required coordinates of }v\text{ exist}\}
$$

Delete the second row's high. Seven points remain in the first example.
A blank high cannot erase a valid low. Duplicate lows yield eight candidates
at four locations. Distinct branch occurrences survive even when the
column names and values agree.

### Traversal and identity

A top-level choice traverses arms before rows. A product of choices
traverses rows before arms, varying the rightmost choice fastest.
Here are the first two rows under the first two programs.

| Traversal | First | Second | Third | Fourth |
| --- | --- | --- | --- | --- |
| Row first | 1 low | 1 high | 2 low | 2 high |
| Arm first | 1 low | 2 low | 1 high | 2 high |

The second line restricts the input to two rows. With all four rows,
all four lows precede the first high. A path identifies a branch within
the normalized expression. A generated display column gives it a label.
Names are allocated as `series`, `__series`, `__series_1` and so on to
avoid real columns. Varying coordinate names join with ` × `. Repeated
labels receive suffixes such as ` (2)`. This generated key automatically
separates traces even when their colors agree.

## Bands, panels and groups

The key on the right answers a different question in each of these
expressions. In `sales.csv`, each team gives one measurement per quarter.
Watch which marks share axes, which share a line and which share a band.

```csv sales.csv
quarter,team,sales
Q1,East,15
Q2,East,22
Q3,East,18
Q4,East,30
Q1,West,20
Q2,West,16
Q3,West,26
Q4,West,24
```

```ag
// Grouped lines
Chart(data: "sales.csv", width: 480, height: 300) {
    Theme(name: "minimal")
    Space(quarter * sales by team) {
        Line(stroke: team, strokeWidth: 3)
        Point(fill: team, legend: false, size: 5)
    }
}
```

```ag
// Separate panels
Chart(data: "sales.csv", width: 480, height: 300) {
    Theme(name: "minimal")
    Space((quarter * sales) / team) {
        Line(stroke: "#216e65", strokeWidth: 3)
        Point(fill: "#216e65", size: 5)
    }
}
```

```ag
// Nested bands
Chart(data: "sales.csv", width: 480, height: 300) {
    Theme(name: "minimal")
    Space((team / quarter) * sales) {
        Bar(fill: team)
    }
}
```

### Partitioning a frame

A key tuple $K$ induces an equivalence relation. In a panel with selection
$I$, its classes are the nonempty fibers of $K$.

$$
i\sim_K j \iff K(i)=K(j),\qquad
I_k=\{i\in I\mid K(i)=k\},\qquad
I=\bigsqcup_{k\in K(I)} I_k
$$

With choices, replace row indices by observation occurrences. Compare
typed values componentwise. Missing components share a missing class
in grouping. A group with a missing first key still distinguishes its
second key. Keyed glyph matching has a different null rule.

`S by team` keeps both fibers in one plot. The generated choice tag and
a layer's `group:` further refine the partition. For two keys $K,H$,
the class for $(k,h)$ is the intersection $I_k\cap I_h$. A key repeated
in a grouping tuple adds no information. Recoloring both lines gray
leaves two traces because color does not enter this equivalence relation.

### A family of plots

`S / team` outside a product factor denotes an indexed family
$(S|_{I_k})_{k\in K(I)}$. Each panel owns a selection and a viewport.
`(x * y) / col / row` forms outer-first paths $(row,col)$.
A wrap lists observed paths. A grid with `facetRows: row` and
`facetCols: col` arranges the product of the two key domains. An empty
combination reserves space without creating an observation. A conflicting
grid key is an error. `facetColumns` controls wrapping alone.

Fixed axes share training across panels. `"free-x"` and `"free-y"`
localize one axis, `"free"` both. Under a free scale equal pixel heights
can stand for different amounts. Statistics still reduce each selection
separately.

### A single banded axis

In `(team / quarter) * sales` the first factor is one axis with address
$(quarter,team)$. Suppose an outer slot has left edge $a_q$, usable
width $w_q$ and $m$ equally spaced subslots. Ignoring padding, the
center of subslot $j$, numbered from zero, is

$$
x(q,j)=a_q+\frac{j+1/2}{m}w_q.
$$

Two team slots put their centers at a quarter and three quarters of the
outer width. Swap the operands to group quarters inside teams. A temporal
outer axis with an explicit tick interval can divide elapsed-time buckets
the same way, leaving gaps for missing dates.

## Extents and connections

In `ranges.csv` each row contains two readings. The alternatives show
two samples. A closed interval shows the range they span. A directed
pair shows movement from one reading to the other.

```csv ranges.csv
day,low,high
1,10,18
2,13,22
3,11,19
4,16,24
5,14,21
```

```ag
// Two samples
Chart(data: "ranges.csv", width: 480, height: 300) {
    Theme(name: "minimal")
    Space(day * (low + high)) {
        Point(fill: series, size: 6)
    }
}
```

```ag
// Bounded ribbon
Chart(data: "ranges.csv", width: 480, height: 300) {
    Theme(name: "minimal")
    Space(day * low .. high) {
        Ribbon(fill: "#23887b", alpha: 0.2)
        Interval(stroke: "#176e61", strokeWidth: 4)
    }
}
```

```ag
// Directed change
Chart(data: "ranges.csv", width: 480, height: 300) {
    Theme(name: "minimal")
    Space(day * (high -> low)) {
        Arrow(stroke: "#176e61", strokeWidth: 3)
    }
}
```

For a numeric or temporal ordered domain $D$, an extent belongs to
$\mathcal I(D)=\{(a,b)\in D^2\mid a\le b\}$. Its support is
$[a,b]=\{x\mid a\le x\le b\}$. There is one extent per valid row,
including when $a=b$. Both endpoints participate in domain training.

For a position space $P$, a connection belongs to the ordered product
$P\times P$. Reversal sends $(p,q)$ to $(q,p)$ and is its own inverse.
The endpoint dimension stays $d(P)$. A scalar connection can be lifted
across a constant factor. For instance

$$
x*(a\to b)\quad\longmapsto\quad ((x,a),(x,b)).
$$

| Consumer | Required input in a two-axis space | Per group or row |
| --- | --- | --- |
| `Interval` | Exactly one extent | A range segment per valid row |
| `Ribbon` | Scalar x and y extent | A band between the two boundary traces |
| `Rect` | Extent or categorical band on each axis, with at least one extent for implicit bindings | A rectangle per row |
| `Segment` or `Arrow` | One connection | One connector, with a head for a nonzero arrow |
| `Point` on a connection | One connection | Two marks, with distinct pick IDs even at coincidence |

An absent endpoint invalidates the entire pair. A reversed interval read
from data is omitted with a summarized R0007 warning. Known reversed
literal bounds fail analysis. Reversed directed pairs are valid.
On a projection both longitude–latitude pairs use the same fit.
Polar endpoint forms, independent connections on both axes, mixed extents
and connections, choices of endpoint shapes, and redundant explicit
endpoint properties are unsupported.

## Order and missing values

In `weeks.csv` East has no week 3. West has a measured zero at week 4.
Try each policy. The measured zero stays in place throughout.

```csv weeks.csv
week,team,sales
1,East,6
2,East,9
4,East,12
5,East,10
1,West,4
2,West,3
3,West,5
4,West,0
5,West,4
```

```ag
// Gap
Chart(data: "weeks.csv", width: 480, height: 300) {
    Theme(name: "minimal")
    Space(week * sales by team, missing: "gap") {
        Line(stroke: team, strokeWidth: 3)
        Point(fill: team, legend: false, size: 4)
    }
}
```

```ag
// Omit
Chart(data: "weeks.csv", width: 480, height: 300) {
    Theme(name: "minimal")
    Space(week * sales by team, missing: "omit") {
        Line(stroke: team, strokeWidth: 3)
        Point(fill: team, legend: false, size: 4)
    }
}
```

```ag
// Zero
Chart(data: "weeks.csv", width: 480, height: 300) {
    Theme(name: "minimal")
    Space(week * sales by team, missing: "zero") {
        Line(stroke: team, strokeWidth: 3)
        Point(fill: team, legend: false, size: 4)
    }
}
```

For the default Cartesian `Line` let $X$ be the sorted distinct observed
x positions in the current panel. Align each group to $X$, retaining
multiple observations at one x. For East the aligned values are
$(6,9,\bot,12,10)$. Three interpretations give three paths.

- **Gap** splits at each missing entry. Here the runs are $(6,9)$ and
  $(12,10)$. This is the default.
- **Omit** filters missing entries first. The path connects 9 directly to 12.
- **Zero** substitutes a zero contribution on the grid. The line goes
  through $(3,0)$. The point layer still has no source row there.

If every team skips week 3, that week is absent from $X$. No calendar
is inferred. `Path` traverses the input sequence and `orderBy: [a,b]`
selects a stable ascending lexicographic order within each group.
Neither supplies an implicit calendar. An incomplete stack breaks at the
missing x under the gap policy. None of these policies repairs an invalid
endpoint pair.

## Statistics and scales

In `ages.csv` each person contributes two ages. For the first bin from
20 to 30, three people were selected and one flew. Both counts are
meaningful. Their sum of four counts events across stages. Only three
distinct people contributed to that bin.

```csv ages.csv
person,selected,flew
A,22,26
B,25,32
C,28,35
D,31,39
E,35,43
F,40,51
```

```ag
// Overlay
Chart(data: "ages.csv", width: 480, height: 310) {
    Theme(name: "minimal")
    Space(selected + flew) {
        Histogram(layout: "overlay",
            binWidth: 10, boundary: 20, alpha: 0.55)
    }
}
```

```ag
// Dodge
Chart(data: "ages.csv", width: 480, height: 310) {
    Theme(name: "minimal")
    Space(selected + flew) {
        Histogram(layout: "dodge",
            binWidth: 10, boundary: 20, alpha: 0.85)
    }
}
```

```ag
// Stack
Chart(data: "ages.csv", width: 480, height: 310) {
    Theme(name: "minimal")
    Space(selected + flew) {
        Histogram(layout: "stack",
            binWidth: 10, boundary: 20, alpha: 0.85)
    }
}
```

### Selection, reduction and training

A generated statistic consumes the active table after any host match,
panel selection and group partition. Write $I_{hpk}$ for the selected
occurrences in host $h$, panel $p$, group $k$. Let $B_j$ be the bins
trained for the frame. The histogram count is

$$
n_{hpkj}=\sum_{i\in I_{hpk}}\mathbf{1}\{v_i\in B_j\}.
$$

Sharing bins across cities means determining $B_j$ once and evaluating
the sum separately for each city. Pooling the rows inside the sum would
give every city the same histogram. A declared `Derive` instead runs on
its declared source with its own keys. A later panel selection cannot
retroactively split an already computed mean.

For a regular numeric grid, let $b$ be the first edge, $w>0$ the bin
width and $m$ the number of bins. For left closure the index is
$\lfloor(v-b)/w\rfloor$. For right closure it is $\lceil(v-b)/w\rceil-1$.
Clamp to $[0,m-1]$ at the trained limits. Calendar bins use calendar
boundaries. With exactly one bin per valid observation, summing the counts
recovers the sample size, including repeated alternatives.

### Subdividing a rectangle

`Partition` can turn those same occurrences into bounds before `Space`
uses them. Each `Split` groups the rows inside one parent. If a child
gets a fraction $p$ of the width or height, its area is $p$ times the
parent area. Along a path the fractions multiply. Changing x to y
preserves this product. Changing the weights can change it.

In the compiler treemap the Parser box occupies $0.6 \times (2/3) = 0.4$
of the square. Give the two subsystems equal widths and its share drops
to $0.5 \times (2/3) = 1/3$. The denominator for the second step stays local
to the front end. Use `algraf explain examples/treemap.ag --cell cells:2`
to inspect both decisions.

### Three placements of the same counts

Fix one bin with edges $l,r$, width $w=r-l$, and $g$ groups in order.
Let $n_k$ be the count for group $k$, indexed from zero. Put
$C_k=\sum_{t<k} n_t$. The table gives the vertical rectangle bounds.

| Layout | Horizontal extent | Vertical extent |
| --- | --- | --- |
| `"stack"` | $[l,r]$ | $[C_k,C_k+n_k]$ |
| `"overlay"` | $[l,r]$ | $[0,n_k]$ |
| `"dodge"` | $[l+kw/g,l+(k+1)w/g]$ | $[0,n_k]$ |

Horizontal histograms exchange the axes. A choice supplies the group
automatically. A long table can name it with `Histogram(group: team)`.
The default within-bin placement is stack. Overlay preserves each
baseline but later bars can obscure earlier ones. Dodge gives each group
a separate slot. Changing placement can also change the trained count
axis. A mapped fill must identify a grouping key.

Keep these separate from `Space(score by team)`, which computes independent
distributions in one frame, and `Space(score / team)`, which gives the
distributions separate panels. A kernel density instead estimates a
continuous density, with a separate normalization per selected sample.
For bandwidth $h>0$ and Gaussian kernel $K$ the estimate is

$$
\hat f(t)=\frac{1}{nh}\sum_{i=1}^n K\left(\frac{t-v_i}{h}\right).
$$

### Mapping to a viewport

The data domain is trained before the final mapping to pixels. For a
nondegenerate numeric domain $[a,b]$, monotone transform $f$, and target
endpoints $u_0,u_1$, the continuous map on its valid domain is

$$
s(v)=u_0+(u_1-u_0)\frac{f(v)-f(a)}{f(b)-f(a)}.
$$

A linear scale uses $f(v)=v$. A reversed range exchanges the two target
endpoints. An SVG y range commonly descends as the data value increases.
Training can also include geometry bounds, stacked totals or a baseline.
Explicit scale bounds, padding, clipping and categorical slot allocation
are separate operations. A projected pair uses a joint map of longitude
and latitude. It generally cannot be decomposed into two independent
one-dimensional scales.

## Glyphs and composition

A glyph attaches a local chart to each eligible host. In `hosts.csv`
the values are 25 and 100. Compare a fourfold difference in area with a
fourfold difference in diameter. The slice weights in `parts.csv` stay fixed.

```csv hosts.csv
city,x,y,total
Bay,1,1,25
Hill,2,1,100
```

```csv parts.csv
city,kind,n
Bay,A,10
Bay,B,15
Hill,A,10
Hill,B,90
```

```ag
// Area
Chart(data: "hosts.csv", width: 480, height: 300) {
    Theme(name: "void")
    Table parts = "parts.csv"
    Glyph pie(data: parts, key: city) {
        Space(n, coords: "polar", theta: "y") {
            Bar(fill: kind, layout: "fill")
        }
    }
    Scale(area: total, domain: [0, 100], range: [0, 60])
    Space(x * y) {
        Scale(axis: x, domain: [0, 3])
        Scale(axis: y, domain: [0, 2])
        pie(area: total, padding: 0, clip: "circle")
        Text(label: city, dy: 82, anchor: "middle")
    }
}
```

```ag
// Diameter
Chart(data: "hosts.csv", width: 480, height: 300) {
    Theme(name: "void")
    Table parts = "parts.csv"
    Glyph pie(data: parts, key: city) {
        Space(n, coords: "polar", theta: "y") {
            Bar(fill: kind, layout: "fill")
        }
    }
    Scale(size: total, domain: [0, 100], range: [0, 120])
    Space(x * y) {
        Scale(axis: x, domain: [0, 3])
        Scale(axis: y, domain: [0, 2])
        pie(size: total, padding: 0, clip: "circle")
        Text(label: city, dy: 82, anchor: "middle")
    }
}
```

### Matching and placement

Let $H$ and $C$ be host and child row occurrences. A glyph key map is a
list of pairs of typed expressions $(a_j,b_j)$. The selection attached to
a host $h$ is

$$
C_h=\{c\in C\mid \forall j,\ a_j(h)=b_j(c)\ne\bot\}.
$$

The host expressions can also refer to the surrounding row context.
Missing keys never match. A duplicated host produces a second placement,
even if the selected rows are identical. Nested calls repeat the rule
under the current context. The shared part of a scale concerns training.
The selection for a local statistic remains $C_h$.

Let $P(h)$ be the projected host anchor, $\delta$ a screen displacement,
and $L_h$ the child's map to coordinates relative to its center. A local
value $q$ lands at

$$
p(h,q)=P(h)+\delta+L_h(q).
$$

Apply the child clip in its own viewport. Projecting the host first keeps
the local dimensions in pixels even on a map. The layer sequence is
ordered. Concatenating layers is associative for a fixed frame, but
reversing the sequence can change occlusion. Changing the set of layers
can retrain the frame, so compositing two separately rendered images need
not equal rendering their layers together.

### The area invariant

For a nonnegative host value $v$, domain maximum $M>0$ and maximum
painted radius $R$, the disk radius and area are

$$
r(v)=R\sqrt{\min(v/M,1)},\qquad
A(v)=\pi R^2\min(v/M,1).
$$

Padding lies outside the painted disk. A full normalized disk with
positive total $T=\sum_j n_j$ allocates angle $2\pi n_j/T$ and slice
area $A(v)n_j/T$. On an unsaturated common scale, if $v=cT$ for a fixed
unit conversion $c$, this simplifies to

$$
A_j=\frac{\pi R^2 c}{M}n_j.
$$

Here both A slices have area $360\pi$ square pixels under the area scale.
Their angles are 144° and 36°. The diameter scale instead gives Bay a
radius of 15 and Hill a radius of 60. Their A areas are $90\pi$ and
$360\pi$. Saturation, different units, inner holes and partial circles
can invalidate the full-disk argument.

## Laws and counterexamples

An equality needs a declared observation level. Equal dimensions are a
weak test. Two programs may agree on occupied pixels while disagreeing
on tooltips, counts or path order.

| Claim | What survives | Counterexample or qualification |
| --- | --- | --- |
| Reassociate adjacent products | Ordered factors and branch expansion | A three-axis result still exceeds the two-axis renderer |
| Reassociate adjacent choices | Arm order and duplicates after flattening | Reordering arms can change labels, paint and traversal |
| Swap product factors | A coordinate permutation | The horizontal and vertical roles exchange |
| Delete a repeated choice | The support of equal values | `low + low` doubles the sample size |
| Distribute a product over a choice | Per-row values with multiplicity, under the natural correspondence | The row-first and arm-first streams differ |
| Exchange two grouping keys | Membership of each class up to tuple permutation | Labels, order and family placement need separate checks |
| Replace `by` with `/` | The corresponding subsets for a simple key | One frame becomes several viewports |
| Reverse an extent | Only equality of endpoints makes both orders valid | Reversing a connection is always meaningful for compatible endpoints |
| Share training | Eligible bounds or bin edges | Local counts do not become pooled counts |

For a concrete proof of distribution at the value level, fix a row.
Partition the left-major expansion of $A*(B+C)$ by the tag of the second
factor. Send $(a,(0,b))$ to $(0,(a,b))$ and $(a,(1,c))$ to $(1,(a,c))$.
Moving the tag back gives the inverse. The bijection preserves coordinates
and occurrences. It need not preserve enumeration order. A compiler that
uses the bijection as an unconditional rewrite could change an ordered
path or a last-painted mark.

### Finite limits and diagnostics

- At most 4,096 alternatives can be expanded per row. Seven independent
  binary choices would give 128 candidates mathematically. An expression
  must also satisfy the independent physical-axis limit.
- E1306 rejects an unsupported physical dimension. E1307 reports a
  conflicting facet arrangement. E1308 covers incompatible roles,
  excessive expansion and invalid structural options.
- R0007 summarizes invalid endpoint rows. R0008 covers invalid glyph
  area inputs or polar totals. The default raw mark budget is 100,000
  per layer and the glyph nesting limit is eight. A mark budget does
  not bound the size of every intermediate selection.

For an older file, verify the order of band operands, then count
observations per row, check groups and missing cells, and compare
the two endpoints of each interval. Recheck the intended placement
of each histogram. A chart that looks plausible can still be counting
the wrong thing.


## Does a vote keep its area?

Suppose A wins 54 of 100 votes. Lake contributes 28 of 30 and Hill 26 of 70.
Switch between the two programs. The **only** change is the argument that
sizes the host disk. Within each county the angle representing A is unchanged.

```csv election_counties.csv
county,x,y,total
Lake,1,1,30
Hill,3,1,70
```

```csv election_votes.csv
county,candidate,votes
Lake,A,28
Lake,B,2
Hill,A,26
Hill,B,44
```

```ag
// Area per voter
Chart(data: "election_counties.csv", width: 650, height: 320,
      title: "One election, two counties", subtitle: "Candidate A in teal, B in orange · Lake has 30 voters and Hill has 70") {
    Theme(name: "void")
    Table ballots = "election_votes.csv"
    Glyph pie(data: ballots, key: county, scales: "shared") {
        Space(votes, coords: "polar", theta: "y") {
            Scale(fill: candidate, range: ["A" => "#126a67", "B" => "#e99842"], label: "Candidate")
            Bar(layout: "fill", fill: candidate)
        }
    }
    Scale(area: total, domain: [0, 100], range: [0, 90])
    Scale(size: total, domain: [0, 100], range: [0, 180])
    Space(x * y) {
        Scale(axis: x, domain: [0, 4])
        Scale(axis: y, domain: [0, 2])
        pie(area: total, padding: 0, clip: "circle", legend: false)
        Text(label: county, dy: 98, size: 14, anchor: "middle")
    }
}
```

```ag
// Diameter per voter
Chart(data: "election_counties.csv", width: 650, height: 320,
      title: "One election, two counties", subtitle: "Candidate A in teal, B in orange · Lake has 30 voters and Hill has 70") {
    Theme(name: "void")
    Table ballots = "election_votes.csv"
    Glyph pie(data: ballots, key: county, scales: "shared") {
        Space(votes, coords: "polar", theta: "y") {
            Scale(fill: candidate, range: ["A" => "#126a67", "B" => "#e99842"], label: "Candidate")
            Bar(layout: "fill", fill: candidate)
        }
    }
    Scale(area: total, domain: [0, 100], range: [0, 90])
    Scale(size: total, domain: [0, 100], range: [0, 180])
    Space(x * y) {
        Scale(axis: x, domain: [0, 4])
        Scale(axis: y, domain: [0, 2])
        pie(size: total, padding: 0, clip: "circle", legend: false)
        Text(label: county, dy: 98, size: 14, anchor: "middle")
    }
}
```

### Derive the scale from a requirement

Merging two counties should leave their total area unchanged. For a common
calibration write $A(x+y)=A(x)+A(y)$ whenever the merged count fits.
Then $A(0)=0$. Let $k=A(1)>0$. Induction on the number of votes forces

$$
A(n)=kn,\qquad r(n)=\sqrt{kn/\pi}.
$$

This is the unique additive map on natural counts for that value of $k$.
A full pie for a positive total $n$ assigns $a$ votes the area
$kn(a/n)=ka$. Sum over counties and A occupies 54% of the ideal area.
With diameter proportional to count, area is quadratic. The same votes give

$$
\frac{30\cdot28+70\cdot26}{30^2+70^2}=\frac{133}{290}\approx 45.86\%.
$$

Try combining the counties into a single row with 100 votes. Replace both
sets of child rows with 54 and 46 and use the same county key throughout.
Only the area encoding preserves the total area and each category's area.
Keep the scale fixed, use consistent units and ensure every child is assigned
once. The visible-area interpretation also needs unobscured sectors.

## When identical charts disagree

The three complete rows give six points either way. Both charts use the
same fixed scales, so the remaining measurements stay in place when you
remove a value. Clear the first `after` cell, leaving the comma. Which
observations should remain visible for an unmatched patient?

```csv paired_measurements.csv
day,before,after
1,15,12
2,9,13
3,18,11
```

```ag
// Independent observations
Chart(data: "paired_measurements.csv", width: 540, height: 270) {
    Theme(name: "void")
    Space(day * (before + after)) {
        Scale(axis: x, domain: [0.75, 3.25])
        Scale(axis: y, domain: [8, 20])
        Point(fill: "#176e61", size: 5)
    }
}
```

```ag
// Complete pairs
Chart(data: "paired_measurements.csv", width: 540, height: 270) {
    Theme(name: "void")
    Space(day * (before -> after)) {
        Scale(axis: x, domain: [0.75, 3.25])
        Scale(axis: y, domain: [8, 20])
        Point(fill: "#176e61", size: 5)
    }
}
```

Assume each day is valid. Let $b_i,a_i$ be the validity indicators of the
before and after measurements. The independent count is $\sum_i(b_i+a_i)$.
The paired count is $2\sum_i b_i a_i$. Their difference is

$$
\sum_i(b_i+a_i-2b_i a_i)=\sum_i |b_i-a_i|.
$$

Each unmatched row accounts for exactly one extra independent point. A row
missing its day contributes zero to both sides and should be excluded from
this sum. With just one unmatched endpoint a one-row witness is minimal.

### Check the two claims

Run these checks with the native CLI from the repository root.

```sh
algraf compare examples/independent_measurements.ag examples/connected_measurements.ag --relation svg
algraf counterexample examples/independent_measurements.ag examples/connected_measurements.ag --relation points
algraf explain examples/election_area.ag
algraf verify examples/election_area.ag --require category-area
algraf counterexample examples/election_diameter.ag --require additive-area
```

SVG equality is a measurement on these inputs. A generated typed row
refutes an all-input equality. The area law remains conditional on how the
data are regrouped and how the sectors are displayed. A verification exits
with an unmet requirement until you explicitly accept those conditions.
The [reasoning specification](https://github.com/williamcotton/algraf/blob/main/docs/V1_2_0_SPEC.md)
lists the supported proofs and limits.
