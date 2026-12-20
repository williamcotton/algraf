# Algraf 1.2.0 specification — Reasoning about graphical correctness

[Language](ALGRAF_SPEC.md) · [Mathematical reference](ALGRAF_ALGEBRA.md) · [Implementation plan](V1_2_0_PLAN.md)

**Which properties of the data survive the transformation into a picture?**
A claim must name the property, the observations it concerns, and its
assumptions. This release adds five native commands without changing chart
syntax. Reports describe a compiler's evidence. A human or another program
still chooses which requirements express the analytical question.

## 1. Interface and evidence

```sh
algraf explain chart.ag
algraf compare first.ag second.ag --relation semantic
algraf verify chart.ag --require dimensions=2 --require grouped-by=team
algraf counterexample first.ag second.ag
algraf counterexample chart.ag --require additive-area
algraf optimize chart.ag --json
```

Use `--unit-factor 1000` when the host measure is in people and child
counts are in thousands of people. The default multiplier is one. Require
a positive finite multiplier and never infer a conversion from a sample.

All commands MUST accept `--json` and use ordinary parsing, data loading,
name resolution and type checks. Select a chart in a multi-chart document
with a one-based `--chart N`. An ambiguous selection is a usage error.
For optimization, give a single chart without `--var` substitutions.
Comparisons accept a shared data path. A stream cannot be read twice.
No command overwrites input. JSON results identify the operation, status,
evidence and any witness. A source range is a half-open UTF-8 byte span.
Data row numbers start at one after the header.

| Status | Meaning |
| --- | --- |
| `proven` | Follows from checked structure in the named model |
| `conditional` | A law holds subject to listed premises that remain external |
| `checked` | Observed on these inputs only |
| `refuted` | A contradiction or distinguishing input was found |
| `unknown` | Missing evidence, an unsupported case or a search bound |

Explanation and successful optimization exit 0. Verification accepts proven
and checked requirements. Conditional results require explicit
`--accept-conditions`. Comparison succeeds on equivalence in the selected
relation. Counterexample succeeds only on a witness. Unmet requests exit
1, including unknown results. Usage, I/O and internal failures retain
§22.10 exit codes. Unknown properties MUST be rejected.

## 2. Explain

Retain the typed position, original expression span, source table, panel
path, traversal keys, ordering, missing policy and authored calls for each
analyzed space before statistical lowering. Distinguish source dimensions
from generated axes. Describe generated and explicit statistics with
their input, grouping and evaluation scope. Follow glyph layers recursively
and report host, key mapping, child coordinates, scale policy and size role.
Report the actual occurrence count for complete rows and missing-value
conditions. Point counts refer to valid positional samples before scale
mapping, clipping, mark budgets, styling and occlusion. For a single
column-based Point layer in the supported fragment, `pointTerms` lists
each `tuple` with its `guard` of required field names. Preserve duplicates.
For an area calibration with a conditional additive law, `areaPerHostUnit`
gives the common $k$ in square pixels per host unit.

## 3. Comparison and counterexamples

The default `semantic` relation asks for the same ordered computation given
identical source bindings. Ignore trivia and the certified equivalences of
§5. A difference in physical arity, coordinates, grouping, panels, order,
missing policy, occurrence count or glyph sizing is a structural witness.
For differing glyph encodings, report category shares measured on each
supplied input separately. Distinct programs outside the proof rules MUST NOT be pronounced
equivalent merely because one rendering agrees.

`points` compares multisets of valid positional samples, retaining duplicate
coordinates but ignoring order, group labels and appearance.
`multiplicity` compares only their counts. For one ordinary Cartesian
primary-table Point layer, express each output sample as a coordinate
tuple with a conjunction of required valid columns. Each alternative has
its own guard. Both endpoint markers have the joint guard. Equal formal
multisets prove equality for all rows, and summation extends this to tables.
Support at most 16 distinct fields and 1,024 combined positional terms
for refutation search. Visit at most 65,536 assignments and one million
term evaluations. Search one-row validity patterns, preferring complete rows then fewer
missing values. Use distinct valid numeric values to expose coordinate
differences. The search MUST be bounded and return unknown on exhaustion
without a proof. A witness includes its typed logical input and both results.
A single distinguishing row is minimal in row count since both plans give
zero samples for empty input. These are typed rows, independent of a CSV
reader's inference on a one-row file of nulls.

For valid day and endpoint indicators $b,a$ the independent positions
contribute $b+a$ and the paired positions contribute $2ba$. Their
difference $b+a-2ba$ is one exactly when one endpoint is missing.
On complete pairs the two point multisets agree. This does not establish
identical series, order, pick identities or SVG.

`svg` compares actual deterministic SVG bytes on the given data only.
A mismatch identifies the first differing byte. This relation cannot prove
an all-input law. A concrete mismatch on supplied data is an observed
witness, with no general claim of minimality. Single-program
`counterexample` uses the same checks as `verify` and returns evidence of
a failed requirement. A structural contradiction can be a witness without
a generated table.

## 4. Verification

Each repeated `--require` is a conjunction. The optional `--space N`
selects a one-based authored space in the explanation. With no selector,
check every applicable site. An empty selection never proves a property.
The default audit reports available point and pie checks. Property names
are external to the chart language.

| Requirement | Claim |
| --- | --- |
| `dimensions=N` | Physical arity before lowering |
| `multiplicity=N` | Positional observations per complete row before layer expansion |
| `grouped-by=field`, `faceted-by=field` | Explicit membership in the resolved traversal or family |
| `point-count=N` | Eligible positional samples over the supplied table |
| `complete-observations` | No Point positions are lost to invalid coordinates |
| `complete-pairs` | Every directed pair has both endpoints on the supplied table |
| `independent-observations` | A choice admits each arm independently |
| `matching-totals` | Valid host totals agree with matched child sums, with unique coverage |
| `unsaturated-scale` | Every supplied total lies within the trained scale |
| `local-normalization` | A full polar filled bar normalizes positive mass per host |
| `additive-area` | The glyph disk assigns a common area per unit |
| `category-area` | Local shares composed with disk area preserve category mass |

### The area law

Require $A(x+y)=A(x)+A(y)$ for admissible counts at a **fixed** scale.
Then $A(0)=0$, and induction gives $A(n)=nA(1)=kn$ on the natural
numbers. With $k>0$ a disk needs $r(n)=\sqrt{kn/\pi}$. An area scale
with maximum $M$ and radius bound $R$ gives $k=\pi R^2/M$ up to
saturation. A linear diameter does not implement this law. For a
zero-origin proportional diameter doubling population quadruples area.

For matched nonnegative votes with total $n>0$, a category of mass $a$
has share $a/n$. Its ideal geometric sector area is $kn(a/n)=ka$.
This is a homomorphism from additive counts to additive area. Regrouping
preserves the category sum as long as **both** groupings use the same
unsaturated scale, the same units, and valid disjoint assignments.
Recomputing an inferred maximum after merging can change $k$.

Check actual key matches, totals, nonnegative finite values and trained
limits. Compare integer-valued totals exactly. For fractional totals and
area rates, use a relative tolerance of $10^{-10}$ against the larger
magnitude. Withhold the result if a host's child sum reaches $2^{53}$. A category-area claim about the displayed picture MUST state its
remaining premises, including consistent units, unobscured sectors and
fixed unsaturated calibration across regroupings. Geometry reports use
ideal disk and sector areas before rasterization, clipping, stroke or
occlusion. Unsupported shapes, nested selections or unavailable derived
tables MUST NOT receive an unconditional pass.

## 5. Optimization

Only semantics-preserving source transformations are allowed. Remove
redundant parentheses when the same checked operator structure survives.
Collapse repeated identical partition keys using the idempotence of
partition refinement. Lift a fixed column shared by two directed
two-dimensional endpoints into a product with one scalar connection.
Preserve both endpoint guards. Preserve authored occurrence order,
comments and all unrelated source. Never sort arms, remove duplicates,
distribute a product over choices or replace `+` with `->` by looking at
a sample image. Reparse, reanalyze against the original schemas and check
the equivalence certificate before returning the proposed source.
Plain output is source. JSON includes source and the applied laws.
An already optimal program is returned unchanged. No global minimum is
claimed.

## 6. Reproduction

Use the files under [examples](../examples/README.md) from the repository root.

```sh
algraf explain examples/election_area.ag
algraf verify examples/election_area.ag --require category-area --json
algraf counterexample examples/election_diameter.ag --require additive-area
algraf compare examples/independent_measurements.ag examples/connected_measurements.ag --relation svg
algraf counterexample examples/independent_measurements.ag examples/connected_measurements.ag --relation points --json
algraf optimize examples/astronauts.ag --json
```

The first verification exits 1 pending acceptance of its premises. Lake
contributes 28 votes for A out of 30 and Hill contributes 26 out of 70.
At a fixed calibration the two area-scaled disks give A 54% of sector area.
With proportional diameter, A occupies $(30·28+70·26)/(30^2+70^2)$,
about 45.86%. Every local proportion is unchanged. The regression that
merges both counties into one host checks both sector areas separately.
With `area` and the fixed maximum of 100, the report gives
$k=81\pi$ square pixels per vote before and after the merge.

The complete measurement tables give identical SVG. A single row with a
valid day, one measured endpoint and one null produces one independent
position and zero paired positions. The emitted witness contains both
multisets. The [CLI regression suite](../crates/algraf-cli/tests/reasoning.rs)
checks the counts against rendered marks and measures the actual SVG arcs.
