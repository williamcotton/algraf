## CLI Commands

Select another built-in base with `algraf render chart.ag --theme dark`.
Explicit chart and space styles still apply.

Editor signature help distinguishes `Derive` inputs from mark options and
tracks the current named key through nested calls such as `Split`.

### Discover the installed language

Use `algraf describe` for a short offline index. Follow a dotted topic,
look up an operator or diagnostic code, or search by the intended result.
The compiler bundles the catalog, examples and input files.

```sh
algraf describe
algraf describe algebra.choice
algraf describe geometries.point
algraf describe E1101
algraf describe --search "before and after measurements" --limit 5 --json
algraf describe examples.election --write election-demo
algraf check election-demo/election_map.ag
```

Use `--json` on any lookup for the compiler version, topic details, links
and summaries. A runnable topic's `topic.example` contains `filename`,
`source` and a `files` map with its complete inputs. Use `--write` only on
an example and choose a new directory. No match exits 1. Invalid topics or
flag combinations exit 2. Try a suggested topic or fewer search words.

Hosts using the workspace WASM can pass `{ kind: "describe", search: "pie" }`
or `{ kind: "describe", topic: "coordinates.polar" }` to the editor service.
The read-only response is in `result`. No source document or files are required.

### Work with a chart

```bash
algraf check chart.ag
algraf render chart.ag --output chart.svg
algraf render chart.ag --format svg+json --output chart
algraf render chart.ag --output chart.png
algraf format chart.ag
algraf format chart.ag --write
algraf schema chart.ag --json
algraf ast chart.ag
algraf ir chart.ag
algraf init --skill
algraf init --codex
algraf init --claude
algraf init --agy
algraf lsp
```

Caller-provided data:

```bash
algraf render chart.ag --data data.csv --output chart.svg
cat data.csv | algraf render chart.ag --data - --output chart.svg
pdl run prep.pdl --stdout-format arrow-stream | algraf render chart.ag --data - --data-format arrow-stream --output chart.svg
```

### Reasoning about graphical correctness

Use the native CLI to test analytical requirements without editing the chart.

```bash
algraf explain chart.ag --json
algraf compare original.ag revised.ag --relation points
algraf verify chart.ag --space 1 --require dimensions=2 --require complete-pairs
algraf counterexample original.ag revised.ag
algraf counterexample chart.ag --require category-area
algraf optimize chart.ag --json
```

- `explain` shows source positions, traversal, statistical scope, valid Point
  positions and supported glyph laws. Use `--chart N` to select a chart in a
  document. Space and chart numbers start at one. For `Partition`, look up
  `partitions.<table>` in JSON for each cell’s one-based input rows, local
  allocations, denominators and cumulative `areaFraction`. This share can
  be positive even when the stored bounds coincide. Only a true zero
  allocation has `collapsed: true`. Use
  `algraf explain treemap.ag --cell cells:2` to trace one row. Try
  `algraf describe examples.treemap` for a complete example.
- `compare` defaults to `semantic` under common inputs. Use `points` for
  positional multisets or `multiplicity` for their counts on a single ordinary
  Cartesian Point layer. Use `svg` for byte equality on the supplied inputs.
- `verify` combines all `--require` assertions. With no requirements it audits
  applicable Point, pair and pie properties. Options include `dimensions=N`,
  `multiplicity=N`, `grouped-by=FIELD`, `faceted-by=FIELD`, `point-count=N`,
  `complete-observations`, `complete-pairs`, `independent-observations`,
  `matching-totals`, `unsaturated-scale`, `local-normalization`, `additive-area`
  and `category-area`. Set `--unit-factor 1000` only when a unit of child mass
  represents 1,000 host units.
- `counterexample` returns a witness for a failed requirement or comparison.
  A generated logical row uses typed nulls. Preserve the schema when replaying it.
- `optimize` prints a certified simplification of one chart to stdout. With
  `--json` it reports source and edits. Keep the original for review.

All five accept `--json`. Distinguish `proven` laws from `checked` facts on
supplied data. Read every `conditional` premise before passing
`--accept-conditions` to verify. `refuted` has a witness. `unknown` withholds
a conclusion. Unmet verification and comparison requests exit 1. A counterexample
exits 0 only when a witness exists. An SVG match alone cannot prove equivalence.

## Common Agent Pitfalls

- Do not write JSON chart specs. Algraf uses block syntax, not Vega-Lite JSON.
- Do not write ggplot2 code such as `ggplot(...) + geom_point(...)`.
- Do not use JavaScript callbacks, event handlers, or inline scripts in source.
- Do not use Python syntax, imports, loops, or functions.
- Do not use SQL unless the documented gated `Sqlite(...)` path is explicitly
  required and enabled.
- Do not treat `x` and `y` as strings in `Guide(axis: x)` or `Scale(axis: x)`;
  they are bare language selectors.
- Do quote enum values such as `"stack"`, `"fill"`, `"circle"`, `"linear"`, and
  `"temporal"`.
- Do not assume an identifier value is a string. If it is meant to be literal
  text, quote it.
- `algraf check` validates against the chart's data source. If the data source
  is generated by PDL, run the PDL pipeline first so the CSV exists and has the
  expected columns.
- `Parse(...)` for dates and datetimes requires an explicit `format:`,
  `formats:`, or `unit:`. For ISO date CSV columns such as `2024-04-01`, use
  `Parse(column: author_month, as: "date", format: "%Y-%m-%d")`.
- Do not collapse missing dates on a temporal axis by converting dates to month
  labels unless a categorical axis is intended.
- Do not put geometries directly at top level; put them inside `Space`.
- Do not put `Derive` inside `Space` unless the current language explicitly
  supports that shape. Prefer chart-scoped `Derive`.
- Stacked `Area(...)` charts can use `layout: "stack"`. If a chart needs
  separate colors for both a split period and a measure type, create one
  categorical column in the data such as `change_segment` instead of trying to
  map two fields to one fill channel.
- For stacked additions/deletions by a date split, a useful long table has rows
  like `Before cutoff additions`, `Before cutoff deletions`,
  `After cutoff additions`, and `After cutoff deletions`; map `fill` to that
  combined segment and use an explicit `Scale(fill: ..., range: [...])`.
- If legend text is clipped, shorten the category labels first, then increase
  chart `width` or `marginRight` as needed.
- If a diagnostic says a column is unknown, run `algraf schema chart.ag --json`
  and verify the data source path and column spelling.

## Project Agent Setup

For a small bootstrap run `algraf init --skill` in the project directory.
It installs `.agents/skills/algraf/SKILL.md`. Use `algraf describe` to learn
one concept at a time. Add `--codex`, `--agy` or `--claude` to also request
the full reference and the corresponding agent guidance file. Existing
customized skills are preserved.

If this file was generated by `algraf init`, keep it at the project root and
have agent instruction files reference it. Do not paste this whole reference
into every agent file.

This reference documents the language surface implemented by the `algraf`
binary it shipped with — every geometry, property, scale/guide key, theme
token, chart argument, enum value, and CLI command listed here is accepted by
that binary. It does not describe planned or deferred features. In the Algraf
source repository this file is composed from the maintained language template at
`crates/algraf-cli/templates/ALGRAF_LANGUAGE.md` and tooling template at
`crates/algraf-cli/templates/ALGRAF_TOOLING.md`; both are updated in lockstep
with the implementation whenever new surface lands (see `AGENTS.md`/`CLAUDE.md`).
If a feature is missing here, run `algraf check` to confirm whether your binary
supports it before relying on it.
