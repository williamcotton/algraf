<p>
  <img src="demo/public/site-brand-mark.svg" alt="Algraf site brand mark" width="76" height="76">
</p>

# Algraf

[![Test Suite](https://github.com/williamcotton/algraf/workflows/CI/badge.svg)](https://github.com/williamcotton/algraf/actions/workflows/ci.yml)

[Download VS Code VSIX](https://github.com/williamcotton/algraf/releases/latest/download/algraf-vscode-latest.vsix) | [Download browser WASM](https://github.com/williamcotton/algraf/releases/latest/download/algraf-wasm-latest.wasm)

Algraf is a declarative language for data visualization. Write a chart
in a `.ag` file and use `algraf` to check it against your data, inspect
what it means and render it as deterministic SVG.

Read CSV, TSV, JSON or GeoJSON, query a local SQLite database, or use
the native CLI to load Parquet and pipe in Arrow streams from tools
such as [PDL](https://github.com/williamcotton/pdl).

[Try Algraf in the browser](https://williamcotton.github.io/algraf/) ·
[Edit a live demo](https://williamcotton.github.io/algraf/demos/) ·
[Browse the example gallery](examples/README.md) · [Install the CLI](#install-and-run)

## Discover Algraf offline

Use [`algraf describe`](docs/ALGRAF_SPEC.md#2212-describe-command) to
search by chart type, look up an operator or find help for a diagnostic.
The compiler includes runnable examples and their data, so you can try
a chart without cloning the repository.

```sh
algraf describe
algraf describe --search "pie charts on a map"
algraf describe algebra.choice
algraf describe E1101
algraf describe examples.election --write election-demo
algraf check election-demo/election_map.ag
algraf explain election-demo/election_map.ag
algraf render election-demo/election_map.ag --output election.svg
```

Choose a new directory for `--write`. For structured results add `--json`.
To bootstrap a coding agent, run `algraf init --skill` in your project.
It writes a small `.agents/skills/algraf/SKILL.md` that points to the
executable. The `--codex`, `--claude` and `--agy` targets install the
full reference. Try the [interactive topic browser](https://williamcotton.github.io/algraf/docs/tooling/#discovery).

## How the algebra shapes a chart

Start with `Chart`. Inside it, a `Space` expression determines which
observations share axes, form a group or occupy a panel. Compare
[three lines on shared axes](examples/weekly_groups.ag) with
[one panel per city](examples/weekly_facets.ag). Both use the same readings.

The [reasoning commands](docs/V1_2_0_SPEC.md) can explain a chart, compare
programs, verify a requirement, find a counterexample or simplify an expression.
Try two questions with measurable answers.

- [Which measurements count?](#which-measurements-count) Remove one value and
  see how `+` and `->` handle its partner.
- [How much area represents a vote?](#how-much-area-represents-a-vote) Compare
  sizing a pie by diameter with sizing it by area.

Read the [mathematical reference](docs/ALGRAF_ALGEBRA.md) or
[try the algebra interactively](https://williamcotton.github.io/algraf/docs/algebra/).
For older charts, the [migration table](docs/ALGRAF_SPEC.md#398-migration)
and [language changes](docs/V1_1_0_SPEC.md) cover grouping, band order and
source headers.

## A tour in nine parts

The [examples](examples/) start with one `Space` and one geometry. Follow
the tour to add layers, fit a trend, split a chart into panels and combine
multiple data sources.

## 1. Scatter: one space, one mark

`Chart` names the data source. `Space(flipper_length * body_mass)` puts
flipper length on the x axis and body mass on the y axis. `Point` draws a
marker for each complete pair. Mapping `fill: species` gives each species
a color and creates the legend.

```algraf
Chart(data: "penguins.csv", width: 760, height: 500) {
    Theme(name: "minimal")

    Space(flipper_length * body_mass) {
        Point(fill: species, alpha: 0.82, size: 4)
    }
}
```

![scatter](examples/scatter.svg)

## 2. Smooth: add a statistical layer

Add `Smooth(method: "lm")` to the same `Space` to fit a linear trend to
the source rows. The fitted line and the raw points share both axes.
Lowering the opacity of the points makes the line easier to follow.

```algraf
Chart(data: "penguins.csv", width: 760, height: 500) {
    Space(flipper_length * body_mass) {
        Point(fill: species, alpha: 0.55, size: 3)
        Smooth(method: "lm", stroke: "#333333", strokeWidth: 2)
    }
}
```

![smooth](examples/smooth.svg)

## Inspecting the fitted values

In `Derive`, the first two arguments of `Smooth` are columns. Compare its signature with the mark above. The fitted table supplies the coordinates for the line.

```algraf
Chart(data: "penguins.csv", width: 660, height: 380,
      title: "Body mass and flipper length") {
    Derive trend = Smooth(flipper_length, body_mass, method: "lm")
    Space(flipper_length * body_mass) {
        Point(fill: "#347e82", alpha: 0.5, size: 3)
    }
    Space(x * y, data: trend) {
        Line(stroke: "#933f21", strokeWidth: 3)
    }
}
```

![smooth_inputs](examples/smooth_inputs.svg)

## 3. Facets: split one chart into panels

In `(time * sales) / region by product`, `time * sales` defines the axes.
The `/ region` term gives each region its own panel, and `by product`
keeps the product lines separate within each panel.

```algraf
Chart(data: "regional_sales.csv") {
    // This creates a separate line chart for each 'region'
    Space((time * sales) / region by product) {
        Line(stroke: product)
    }
}
```

![facet](examples/facet.svg)

## 4. Weather: compose layers with multiple spaces

The forecast and the observations share a date axis. In the first
`Space`, `Ribbon` shades the range from `temp_min` to `temp_max` around
the forecast line. The second `Space` plots the actual temperatures as
points. The chart’s `Scale` and `Guide` declarations set the temperature
range and axis labels for both layers.

```algraf
Chart(data: "weather_forecast.csv", width: 760, height: 420, title: "7-Day Weather Forecast & Observations", marginRight: 50) {
    Theme(name: "minimal")
    Scale(axis: y, domain: [8, 28])
    Guide(axis: x, label: "Date")
    Guide(axis: y, label: "Temperature (°C)")

    Space(date * temp_forecast) {
        Ribbon(ymin: temp_min, ymax: temp_max, fill: "#add8e6", alpha: 0.4)
        Line(stroke: "#4a90e2", strokeWidth: 3)
    }

    Space(date * temp_actual) {
        Point(fill: "#ff6b6b", size: 6)
    }
}
```

![weather_forecast](examples/weather_forecast.svg)

### Domain-derived clipping

A half-open axis domain pins only the bound you write. In this example,
`domain: [0, null]` clips the lower y edge at zero so losses below the floor are
masked, while the top edge stays data-trained and open.

```algraf
Chart(data: "monthly_profit.csv", width: 760, height: 420, title: "Pinned floor clips losses") {
    Theme(name: "minimal")
    Scale(axis: y, domain: [0, null],
          breaks: [0, 10000, 20000, 30000, 40000],
          labels: ["0", "10k", "20k", "30k", "40k"])
    Guide(axis: x, label: "Month")
    Guide(axis: y, label: "Monthly profit")

    Space(month * profit) {
        Area(baseline: 0, fill: "#9ecae1", alpha: 0.45)
        Line(stroke: "#1f77b4", strokeWidth: 2.5)
        Point(fill: "#1f77b4", size: 4)
        HLine(y: 0, stroke: "#333333", strokeWidth: 1)
    }
}
```

![domain_floor_clip](examples/domain_floor_clip.svg)

### Temporal categories with formatted labels

Temporal buckets can also be drawn as discrete bands with
`Scale(axis: x, type: "categorical")`. The category keys stay deterministic
RFC3339 strings internally, while `Guide(axis:, timeFormat:)` controls the
visible tick labels.

```algraf
Chart(
    data: "temporal_categorical_axis.csv",
    width: 720,
    height: 420,
    title: "Monthly commits as categories",
    subtitle: "Guide(timeFormat:) formats temporal category labels"
) {
    Theme(name: "minimal")
    Scale(axis: x, type: "categorical")
    Scale(axis: y, domain: [0, 40], breaks: [0, 10, 20, 30, 40])
    Guide(axis: x, label: "Month", tickLabelAngle: -35, timeFormat: "%b %Y")
    Guide(axis: y, label: "Commits")

    Space(bucket_start * commit_count) {
        Bar(fill: "#0f766e", alpha: 0.86, tooltip: [bucket_start, commit_count])
        Text(label: commit_count, dy: -8, anchor: "middle", size: 10)
    }
}
```

![temporal_categorical_axis](examples/temporal_categorical_axis.svg)

### A treemap from lines of code

The [compiler data](examples/compiler_hierarchy.csv) has three columns, `subsystem`,
`component` and `lines`. The first `Split` gives the front end 60% of the
width. The second gives Parser two thirds of that column, or 40% of the
whole chart. Because the second split changes only y, `Distinct` can
recover one heading per column from the shared horizontal midpoint.

```ag
Chart(data: "compiler_hierarchy.csv", width: 680, height: 400) {
    Theme(name: "void")
    Derive cells = Partition(steps: [
        Split(x: subsystem, weight: lines),
        Split(y: component, weight: lines)
    ])
    Derive headings from cells = Distinct(subsystem, midx)

    Scale(axis: x, domain: [0, 1], expand: 0)
    Scale(axis: y, domain: [-0.14, 1], expand: 0, reverse: true)

    Space((x0 .. x1) * (y0 .. y1), data: cells) {
        Scale(fill: subsystem, range: ["Front end" => "#176e61", "Back end" => "#395785"])
        Rect(fill: subsystem, stroke: "#ffffff", strokeWidth: 3, legend: false)
    }
    Space(midx * midy, data: cells) {
        Text(label: component, fill: "#ffffff", size: 18, anchor: "middle", dy: 6)
    }
    Space(midx * midy, data: headings) {
        Text(label: subsystem, y: -0.07, size: 16, anchor: "middle", dy: 5)
    }
}
```

![Treemap of four compiler components by lines of code](examples/treemap.svg)

Run `algraf explain examples/treemap.ag --cell cells:2` from the repository
root to trace Parser back to its input row. Remove `weight: lines` from
the first split only and Parser occupies a third of the chart. See the
[layout algebra](docs/LAYOUT_ALGEBRA.md) for the calculation.

### Annotated heatmap: tile gutters and contrast labels

The air-passenger heatmap uses `Tile(width:, height:)` for narrow white gutters,
`Text(..., legend: false)` for direct numeric labels that do not add a second
legend, and a derived `Cut(...)` class to switch label color over the continuous
passenger fill scale.

```algraf
Chart(
    data: "annotated_heatmap.csv",
    width: 1280,
    height: 900,
    marginTop: 24,
    marginRight: 160,
    marginBottom: 58,
    marginLeft: 150
) {
    Derive annotated = Cut(
        passengers,
        breaks: [0, 300],
        labels: ["low", "high"],
        output: "p_group"
    )

    Theme(
        background: "#ffffff",
        plotBackground: "#ffffff",
        panelBackground: Rect(fill: "#ffffff", stroke: "#ffffff", strokeWidth: 0),
        axisTitle: Text(hidden: true),
        axisText: Text(size: 24, fill: "#555555"),
        axisLine: Line(strokeWidth: 0),
        axisTicks: Line(strokeWidth: 0),
        legendTitle: Text(size: 30, fill: "#000000"),
        legendText: Text(size: 22, fill: "#000000"),
        legendPosition: "right"
    )

    Space(year * month, data: annotated, aspect: 1) {
        Scale(axis: x, type: "categorical", expand: [0, 0])
        Scale(
            axis: y,
            domain: [
                "January", "February", "March", "April", "May", "June",
                "July", "August", "September", "October", "November", "December",
            ],
            reverse: true,
            expand: [0, 0]
        )
        Scale(
            fill: passengers,
            gradient: "viridis",
            breaks: [200, 300, 400, 500, 600],
            label: "passengers"
        )
        Scale(fill: p_group, range: ["low" => "#ffffff", "high" => "#000000"])
        Guide(grid: false)

        Tile(fill: passengers, width: 0.95, height: 0.95)
        Text(label: passengers, fill: p_group, size: 24, anchor: "middle", dy: 8, legend: false)
    }
}
```

![annotated_heatmap](examples/annotated_heatmap.svg)

## 5. Comparing astronaut ages

Each astronaut supplies a mission age and a selection age. The expression
`mission_age + selection_age` tags them as two series, and `Histogram`
counts them on the same one-year grid. With `layout: "overlay"`, both
distributions start at zero. Transparency makes their overlap visible.
`VLine` and `Text` use the resulting age and count axes.
[Try the chart](https://williamcotton.github.io/algraf/demos/#astronaut-ages).

```algraf
Chart(
    data: "astronauts.csv",
    width: 760,
    height: 460,
    title: "How old are astronauts on their most recent mission?",
    subtitle: "Age of astronauts when they were selected and when they were sent on their mission",
) {
    Theme(
        name: "minimal",
        plotBackground: "#EBEBEB",
        gridMajor: Line(stroke: "#FFFFFF", strokeWidth: 1),
    )
    Scale(axis: x, domain: [20, 80])
    Scale(axis: y, domain: [0, 69])
    Scale(
        fill: series,
        range: ["selection_age" => "#beaed4", "mission_age" => "#7fc97f"],
        labels: ["selection_age" => "Age at selection", "mission_age" => "Age at mission"],
        label: "",
    )
    Guide(axis: x, label: "Age of astronaut (years)")
    Guide(axis: y, label: "count")

    Space((mission_age + selection_age)) {
        Histogram(layout: "overlay", binWidth: 1, alpha: 0.8, stroke: "#000000")
        VLine(x: 34, stroke: "#000000", strokeWidth: 1, dash: "dotted")
        VLine(x: 44, stroke: "#000000", strokeWidth: 1, dash: "dotted")
        Text(x: 34, y: 66, label: "Mean age at selection = 34", anchor: "start", dx: 15, dy: 10, size: 14)
        Text(x: 44, y: 49, label: "Mean age at mission = 44", anchor: "start", dx: 15, dy: 10, size: 14)
        Text(
            x: 60,
            y: 20,
            label: "John Glenn was 77\non his last mission -\nthe oldest person to\ntravel in space!",
            anchor: "start",
            dx: 6,
            size: 14,
        )
    }
}
```

![astronauts](examples/astronauts.svg)

### Horizontal counts by exam session

Each five-point interval contains one slot per session. `group: cohort`
selects the students to count and `layout: "dodge"` keeps the counts
separate. Horizontal orientation puts the counts on x and scores on y.

```algraf
Chart(data: "exam_scores.csv", width: 690, height: 460,
      title: "Exam scores by cohort", subtitle: "Students in each five-point score interval") {
    Theme(name: "minimal")
    Guide(axis: x, label: "Students")
    Guide(axis: y, label: "Score")
    Scale(fill: cohort, palette: "accent", label: "Exam session")

    Space(score) {
        Histogram(group: cohort, layout: "dodge", orientation: "horizontal",
                  binWidth: 5, boundary: 45, fill: cohort)
    }
}
```

![Exam scores by cohort](examples/horizontal_dodged_histogram.svg)

### Which measurements count?

One day has two measurements. With `+` each valid measurement contributes
a point. With `->` both measurements must be present for either point to
appear. On [the complete input](examples/paired_measurements.csv) these charts
produce byte-for-byte identical SVG.

[`independent_measurements.ag`](examples/independent_measurements.ag)

```algraf
Chart(data: "paired_measurements.csv", width: 540, height: 270) {
    Theme(name: "void")
    Space(day * (before + after)) {
        Point(fill: "#176e61", size: 5)
    }
}
```

![Six independently valid measurements](examples/independent_measurements.svg)

[`connected_measurements.ag`](examples/connected_measurements.ag)

```algraf
Chart(data: "paired_measurements.csv", width: 540, height: 270) {
    Theme(name: "void")
    Space(day * (before -> after)) {
        Point(fill: "#176e61", size: 5)
    }
}
```

![Three complete pairs of measurements](examples/connected_measurements.svg)

Clear a cell in the first row, keeping the day and both other rows intact.

| Missing in row one | Independent | Paired |
| --- | ---: | ---: |
| Neither | 6 | 6 |
| After | 5 | 4 |
| Before | 5 | 4 |
| Both | 4 | 4 |

Run these commands from the repository root with the original data. The first
checks the image. The second constructs one typed row that distinguishes the
programs. The third prints a certified source simplification for review.

```sh
algraf compare examples/independent_measurements.ag examples/connected_measurements.ag --relation svg
algraf counterexample examples/independent_measurements.ag examples/connected_measurements.ag --relation points
algraf optimize examples/astronauts.ag --json
```

### Proportional pie charts on a map

The `examples.election` discovery bundle combines two fictional
[county boundaries](examples/election_regions.geojson), [host locations and totals](examples/election_counties.csv)
and [vote counts](examples/election_votes.csv). The layers share a projection.
The key selects the votes for each pie. The area scale gives every voter
the same amount of disk area.

[`election_map.ag`](examples/election_map.ag)

```algraf
Chart(data: "election_counties.csv", width: 680, height: 400,
      title: "One vote, one share of area",
      subtitle: "Two fictional counties · Candidate A in teal, B in orange") {
    Theme(name: "void")
    Table regions = GeoJson("election_regions.geojson")
    Table ballots = "election_votes.csv"
    Glyph pie(data: ballots, key: county, scales: "shared") {
        Space(votes, coords: "polar", theta: "y") {
            Scale(fill: candidate, range: ["A" => "#126a67", "B" => "#e99842"])
            Bar(layout: "fill", fill: candidate)
        }
    }
    Scale(area: total, domain: [0, 100], range: [0, 90])
    Space(geom, projection: "mercator", data: regions) {
        Geo(fill: "#edf2ef", stroke: "#869f97", strokeWidth: 1.5)
    }
    Space(x * y, projection: "mercator") {
        pie(area: total, padding: 0, clip: "circle", legend: false)
        Text(label: county, dy: 98, size: 14, anchor: "middle")
    }
}
```

![Two fictional counties with proportional pie charts](examples/election_map.svg)

### How much area represents a vote?

In this synthetic election A wins 28 of 30 votes in Lake and 26 of 70 in Hill.
Both programs use the same [counties](examples/election_counties.csv) and
[votes](examples/election_votes.csv). Change just `area` to `size` in the call to `pie`.

[`election_area.ag`](examples/election_area.ag)

```algraf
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

![A receives 54 percent of the votes and 54 percent of the sector area](examples/election_area.svg)

[`election_diameter.ag`](examples/election_diameter.ag)

```algraf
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

![A receives 54 percent of votes and only 45.86 percent of sector area](examples/election_diameter.svg)

The first encoding assigns the same area to each vote. The second weights
the counties by the square of their totals. A's share of the area falls from
54% to (30 × 28 + 70 × 26) / (30² + 70²), or 45.86%.

```sh
algraf explain examples/election_area.ag
algraf verify examples/election_area.ag --require matching-totals --require unsaturated-scale
algraf verify examples/election_area.ag --require category-area --json
algraf counterexample examples/election_diameter.ag --require additive-area
```

The category claim is conditional. Keep the calibration fixed across
regroupings, use consistent units and keep all sectors visible. Read the
premises before using `--accept-conditions`. See the [reasoning specification](docs/V1_2_0_SPEC.md)
for the distinction between proofs, input checks and counterexamples.

### Noon temperatures in three cities

`noon / city` gives each city its own histogram. Each panel uses the same
five-degree bins so the distributions are easy to compare.

```algraf
Chart(data: "temperature_readings.csv", width: 700, height: 380,
      title: "Noon temperatures by city") {
    Theme(name: "minimal")
    Guide(axis: x, label: "Temperature (°F)")
    Guide(axis: y, label: "Readings")
    Layout(facetColumns: 3)
    Space(noon / city) {
        Histogram(binWidth: 5, boundary: 0, fill: "#217b76")
    }
}
```

![temperature_histograms](examples/temperature_histograms.svg)

### Histograms inside glyphs

Each glyph counts its own five noon readings. The common bin edges and count scale make the distributions comparable.

```algraf
Chart(data: "temperature_cities.csv", width: 680, height: 260,
      title: "Noon temperatures by city", subtitle: "Five days per city · 5 °F bins on a shared scale") {
    Theme(name: "void")
    Table readings = "temperature_readings.csv"
    Glyph distribution(data: readings, key: city, scales: "shared") {
        Space(noon) { Histogram(binWidth: 5, boundary: 0, fill: "#197c80") }
    }
    Space(x * y) {
        Scale(axis: x, domain: [0.4, 3.6])
        distribution(width: 180, height: 100)
        Text(label: city, dy: 68, anchor: "middle")
    }
}
```

![city_histograms](examples/city_histograms.svg)

### Interleaving glyphs and range marks

Each range draws first, then a five-day inset and a point at the mean noon temperature.

```algraf
Chart(data: "city_ranges.csv", width: 700, height: 390,
      title: "Temperature ranges and daily patterns",
      subtitle: "Whiskers span the week’s extremes. Insets show the five noon readings.") {
    Theme(name: "minimal")
    Table readings = "temperature_readings.csv"
    Glyph week(data: readings, key: city) {
        Space(day * noon) {
            Line(stroke: "#057c7b", strokeWidth: 2)
            Point(fill: "#057c7b", size: 3)
        }
    }
    Guide(axis: x, label: "City")
    Guide(axis: y, label: "Temperature (°F)")
    Space(city * mean) {
        LineRange(ymin: minimum, ymax: maximum, stroke: "#59728b", strokeWidth: 3)
        week(width: 90, height: 64, dx: 53)
        Point(fill: "#ce5129", size: 5)
    }
}
```

![city_ranges](examples/city_ranges.svg)

### Population as pie area

The host supplies population in people. The pie normalizes counts in thousands within each city. The largest disk has a radius of 25 pixels.

```algraf
Chart(data: GeoJson("us_counties.geojson"), width: 860, height: 520,
      title: "Population and age mix by city", marginTop: 82,
      subtitle: "Disk area represents population. Each slice shows an age group.") {
    Theme(name: "void")
    Table cities = "inset_cities.csv"
    Table city_mix = "city_population_mix.csv"

    Glyph pie(data: city_mix, key: [city], scales: "shared") {
        Space(count, coords: "polar", theta: "y") {
            Scale(fill: age_group,
                  range: ["under 25" => "#4E79A7", "25-64" => "#F28E2B", "65+" => "#59A14F"],
                  label: "Age group")
            Bar(fill: age_group, layout: "fill")
        }
    }

    Scale(area: population, domain: [0, 8400000], range: [0, 25],
          breaks: [500000, 2700000, 8400000], labels: ["0.5M", "2.7M", "8.4M"], label: "Population")

    Space(geom, projection: "albers_usa") {
        Geo(fill: "#f3f4f6", stroke: "#d1d5db", strokeWidth: 0.25)
    }

    Space(long * lat, projection: "albers_usa", data: cities) {
        pie(area: population, clip: "circle", padding: 0)
        Text(label: city, dy: -30, size: 10, fill: "#1f2937", anchor: "middle")
    }
}
```

![city_area_map](examples/city_area_map.svg)

### Changing placement while keeping area

The same key, counts, scale and zero padding put the eight pies on a grid. Compare the oldest groups in Seattle and Miami. Both represent 90,000 people.

```algraf
Chart(data: "city_grid.csv", width: 860, height: 340,
      title: "Comparing the same cities in a grid",
      subtitle: "Disk area represents population. Each slice shows an age group.") {
    Theme(name: "void")
    Table city_mix = "city_population_mix.csv"

    Glyph pie(data: city_mix, key: [city], scales: "shared") {
        Space(count, coords: "polar", theta: "y") {
            Scale(fill: age_group,
                  range: ["under 25" => "#4E79A7", "25-64" => "#F28E2B", "65+" => "#59A14F"],
                  label: "Age group")
            Bar(fill: age_group, layout: "fill")
        }
    }

    Scale(area: population, domain: [0, 8400000], range: [0, 25],
          breaks: [500000, 2700000, 8400000], labels: ["0.5M", "2.7M", "8.4M"], label: "Population")

    Space(x * y) {
        Scale(axis: x, domain: [0.5, 4.5])
        Scale(axis: y, domain: [0.4, 2.6])
        pie(area: population, clip: "circle", padding: 0)
        Text(label: city, dy: 43, size: 11, fill: "#1f2937", anchor: "middle")
    }
}
```

![city_area_grid](examples/city_area_grid.svg)

### Daily ranges and numeric stroke

Both limits of the band train the y axis. Each line segment takes its color from the starting day’s high.

```algraf
Chart(data: "temperature_readings.csv", width: 820, height: 320,
      title: "Daily lows and highs", subtitle: "The line follows the daily low. Color shows the high at the start of each segment.") {
    Theme(name: "minimal")
    Layout(facetColumns: 3)
    Guide(axis: y, label: "Temperature (°F)")
    Scale(stroke: high, label: "High (°F)")
    Space((day * low) / city) {
        Ribbon(ymin: low, ymax: high, fill: "#38888d", alpha: 0.18)
        Line(stroke: high, strokeWidth: 3)
    }
}
```

![weekly_band](examples/weekly_band.svg)

### Matching facet keys

The grid arranges the existing city panels in one row. To wrap the same panels onto two rows, use `Layout(facetColumns: 2)`.

```algraf
Chart(data: "temperature_readings.csv", width: 760, height: 300,
      title: "Noon temperatures, Monday to Friday") {
    Theme(name: "minimal")
    Layout(facetCols: city)
    Guide(axis: y, label: "Temperature (°F)")
    Space((day * noon) / city) {
        Line(stroke: "#356997", strokeWidth: 2)
        Point(fill: "#356997", size: 4)
    }
}
```

![weekly_facets](examples/weekly_facets.svg)

### Three cities on one pair of axes

Compare this chart with the panels above. The same fifteen noon readings now share one pair of axes. `by city` keeps the three traces separate even if you replace `stroke: city` with a single color. Hover over a point for its city, day and temperature.

```algraf
Chart(data: "temperature_readings.csv", width: 710, height: 340,
      title: "Noon temperatures on the same axes") {
    Theme(name: "minimal")
    Guide(axis: x, label: "Day")
    Guide(axis: y, label: "Temperature (°F)")
    Scale(stroke: city, label: "City")
    Space(day * noon by city) {
        Line(stroke: city, strokeWidth: 2.5)
        Point(fill: city, size: 4, legend: false, tooltip: [city, day, noon])
    }
}
```

![weekly_groups](examples/weekly_groups.svg)

### Daily highs and lows as separate lines

With `low + high`, each complete row contributes two positions. The
generated `series` key keeps the two lines separate within each city panel.

```algraf
Chart(data: "temperature_readings.csv", width: 800, height: 330,
      title: "Highs and lows by city") {
    Theme(name: "minimal")
    Layout(facetColumns: 3)
    Guide(axis: y, label: "Temperature (°F)")
    Space((day * (low + high)) / city) {
        Scale(stroke: series, label: "Reading")
        Line(stroke: series, strokeWidth: 2.5)
        Point(fill: series, size: 3, legend: false)
    }
}
```

![tagged_temperatures](examples/tagged_temperatures.svg)

### Sharing bounds across layers

The Ribbon and the five vertical intervals per city read the same ordered bounds.

```algraf
Chart(data: "temperature_readings.csv", width: 810, height: 320,
      title: "Each day’s temperature range") {
    Theme(name: "minimal")
    Layout(facetColumns: 3)
    Guide(axis: y, label: "Temperature (°F)")
    Space((day * low .. high) / city) {
        Ribbon(fill: "#24877b", alpha: 0.15)
        Interval(stroke: "#146f71", strokeWidth: 4)
    }
}
```

![temperature_intervals](examples/temperature_intervals.svg)

### A production schedule with date intervals

Each row in `project_timeline.csv` supplies a closed date interval and a task. Rect uses the start and finish dates as its horizontal bounds and the task band as its height. Writing and illustration overlap even though they belong to different teams.

```algraf
Chart(data: "project_timeline.csv", width: 830, height: 335,
      title: "From research to launch", subtitle: "Production schedule for the May issue") {
    Theme(name: "minimal")
    Guide(axis: y, label: "Task")
    Guide(axis: x, label: "May 2026")
    Scale(fill: team, label: "Team")
    Space((start .. finish) * task) {
        Rect(fill: team, alpha: 0.85)
    }
}
```

![project_timeline](examples/project_timeline.svg)

### Directed connections

The category stays fixed while the arrow connects the lowest and highest readings. Swapping the endpoints reverses its direction.

```algraf
Chart(data: "city_ranges.csv", width: 690, height: 300,
      title: "From weekly low to weekly high") {
    Theme(name: "minimal")
    Guide(axis: x, label: "Temperature (°F)")
    Space((minimum -> maximum) * city) {
        Arrow(stroke: "#146f71", strokeWidth: 2.5)
    }
}
```

![temperature_arrows](examples/temperature_arrows.svg)

### Both endpoints of a temperature range

A connection supplies the two endpoints to both layers. Segment draws the line between them, and Point draws two pickable markers for each city. For Denver, check the dots at −5 °C and 33 °C.

```algraf
Chart(data: "temperature_range.csv", width: 710, height: 355,
      title: "Annual lows and highs in six cities") {
    Theme(name: "minimal")
    Guide(axis: y, label: "City")
    Guide(axis: x, label: "Temperature (°C)")
    Space((low -> high) * city) {
        Segment(stroke: "#83beba", strokeWidth: 4)
        Point(fill: "#114c5c", size: 5, tooltip: [city, low, high])
    }
}
```

![paired_temperatures](examples/paired_temperatures.svg)

### Polar facets

The city key selects the observations in each panel before the polar transform maps weekdays to angles.

```algraf
Chart(data: "temperature_readings.csv", width: 800, height: 340,
      title: "A week of noon temperatures", subtitle: "Each spoke represents one weekday · °F") {
    Theme(name: "minimal")
    Layout(facetColumns: 3)
    Scale(axis: y, domain: [0, 80], breaks: [20, 40, 60, 80])
    Space((day * noon) / city, coords: "polar", innerRadius: 0.15) {
        Bar(fill: "#277b8f", alpha: 0.85)
    }
}
```

![polar_week](examples/polar_week.svg)

## 6. Minard: multiple tables and data-driven paths

Minard's map of Napoleon's 1812 campaign uses the same longitude and
latitude axes for two tables. In the troop table, `Path(group: group)`
connects each route in data order. Color distinguishes advance from
retreat, and line width shows how many troops survived. `Table cities`
loads the city names and `Space(long * lat, data: cities)` places them
along the route.

```algraf
Chart(
    data: "minard_troops.csv",
    title: "Napoleon's Russian Campaign",
    subtitle: "Inspired by the graphic of C.J. Minard",
    marginRight: 40
) {
    Table cities = "minard_cities.csv"

    Scale(stroke: direction,
          range: ["A" => "burlywood", "R" => "black"],
          labels: ["A" => "Advance", "R" => "Retreat"],
          label: "Direction")
    Scale(strokeWidth: survivors, domain: [0, null], range: [0, 30],
          breaks: [50000, 100000, 200000, 300000, 340000],
          labels: ["50k", "100k", "200k", "300k", "340k"], label: "Troops")

    Guide(axis: x, label: null)
    Guide(axis: y, label: null)

    Space(long * lat) {
        Path(stroke: direction, strokeWidth: survivors, group: group)
    }

    Space(long * lat, data: cities) {
        Text(label: city, size: 6)
    }
}
```

![minard](examples/minard.svg)

## 7. Station labels: declutter nearby text

The three stations at six trips have similar dock capacities. Their labels
would collide above the points. `declutter: true` separates the labels
after applying the text offset and leaves each point in place. Point size
shows revenue, and the tooltip gives the exact figures.

```algraf
Chart(data: "station_throughput.csv", width: 760, height: 470, title: "Station throughput vs dock capacity") {
    Theme(name: "minimal")
    Scale(fill: zone, palette: "accent", label: "Zone")
    Scale(size: revenue,
          range: [5, 13],
          breaks: [20, 50, 100],
          labels: ["$20", "$50", "$100"],
          label: "Revenue")
    Scale(axis: x, domain: [0, 36], breaks: [0, 10, 20, 30], labels: ["0", "10", "20", "30"], expand: [0, 0.05])
    Scale(axis: y, domain: [0, 8], breaks: [0, 2, 4, 6, 8], labels: ["0", "2", "4", "6", "8"], expand: [0, 0.05])
    Guide(axis: x, label: "Dock capacity")
    Guide(axis: y, label: "Trips")

    Space(capacity * trips) {
        Point(
            fill: zone,
            size: revenue,
            alpha: 0.85,
            tooltip: [station_name, zone, capacity, trips, revenue]
        )
        Text(label: station_name, dy: -12, size: 10, declutter: true)
    }
}
```

![station_throughput](examples/station_throughput.svg)

## 8. Share a house theme across charts

Define `let house = Theme(...)` at document scope to share a style across
charts. Each chart or space can inherit it with `Theme(base: $house)` and
override individual settings. Here the chart inherits the axis text and
grid styles from `$house`.

```algraf
let ink = "#24313d"
let paper = "#f7f1e6"
let panel = "#fffaf0"
let faint = "#d8cbb5"
let accent = "#126c73"

let house = Theme(
    name: "minimal",
    background: $paper,
    plotBackground: $panel,
    axisText: Text(size: 11, fill: $ink),
    axisTitle: Text(size: 12, fill: $ink),
    gridMajor: Line(stroke: $faint, strokeWidth: 1),
    legendPosition: "bottom",
    legendSpacing: 16,
    axisYPosition: "right"
)

Chart(data: "penguins.csv", width: 760, height: 520,
      title: "Reusable house theme",
      subtitle: "A document-scoped Theme reused as a chart base",
      caption: "Top-level let bindings supply the shared colors and theme.",
      source: "Source: sample penguin measurements") {
    Theme(
        base: $house,
        gridX: false,
        plotTitle: Text(size: 22, weight: "bold", fill: $accent),
        plotSource: Text(size: 10, fill: "#6f7d84")
    )
    Scale(fill: species, label: "Species")
    Guide(axis: x, label: "Flipper length (mm)")
    Guide(axis: y, label: "Body mass (g)")

    Space(flipper_length * body_mass) {
        Point(fill: species, alpha: 0.76, size: 4)
    }
}
```

![theme_reuse](examples/theme_reuse.svg)

## Inheriting part of a theme

Change the title color and grid stroke while keeping the title weight, size and dashed grid inherited from the house theme.

```algraf
let house = Theme(
    plotTitle: Text(size: 23, weight: "bold"),
    gridMajor: Line(dash: "dashed"),
    panelBackground: Rect(stroke: "#bdcfcd", strokeWidth: 1)
)

Chart(data: "series.csv", width: 680, height: 340, title: "Monthly readings by region") {
    Theme(
        base: $house,
        plotTitle: Text(fill: "#165b59"),
        gridMajor: Line(stroke: "#cadeda"),
        panelBackground: Rect(fill: "#f5faf9")
    )
    Guide(axis: y, label: "Reading")
    Space(day * value by series) {
        Line(stroke: series, strokeWidth: 3)
        Point(fill: series, size: 4)
    }
}
```

![inherited_theme](examples/inherited_theme.svg)

## Choosing a base at render time

Run `algraf render examples/theme_base.ag --theme dark --output night.svg` to change the defaults. The title weight and the local axis text size are explicit, so both survive the switch.

```algraf
Chart(data: "temperature_readings.csv", width: 820, height: 310,
      title: "Noon temperatures across the week") {
    Theme(base: "minimal", plotTitle: Text(weight: "bold", size: 22))
    Layout(facetCols: city)
    Guide(axis: y, label: "Temperature (°F)")
    Space((day * noon) / city) {
        Theme(axisText: Text(size: 13))
        Line(stroke: "#2b9289", strokeWidth: 3)
        Point(fill: "#2b9289", size: 4)
    }
}
```

![theme_base](examples/theme_base.svg)

## 9. Strategic reserves: an editorial house style

The chart places the value axis on the right with `axisYPosition` and
shows only horizontal grid lines with `gridX: false`. The y ticks fall
every 200 million barrels. `Guide(axis: y, format: ".0f")` displays them
as whole numbers.

Each `VLine` marks an event with a numbered circle. The caption explains
the numbers, and `plotSource` gives the source credit a lighter color.

```algraf
Chart(data: "strategic_reserves.csv", width: 600, height: 560,
    marginTop: 70, marginRight: 64,
    title: "Oil spill",
    subtitle: "Crude-oil strategic reserves*, m barrels",
    caption: "1 Russia invades Ukraine\n2 US-Israeli air strikes on Iran begin\n*Excludes private reserves",
    source: "Sources: EIA; Japan's Ministry of Economy, Trade and Industry") {
    Theme(name: "minimal",
        background: "#f3f0eb",
        plotBackground: "#f3f0eb",
        gridMajor: Line(stroke: "#d8d4cc", strokeWidth: 1),
        axisText: Text(size: 11, fill: "#7a7a7a"),
        plotSource: Text(size: 10, fill: "#9a9a9a"),
        axisYPosition: "right",
        gridX: false)
    Scale(stroke: country, range: ["United States" => "#e3120b", "Japan" => "#f6a6a1"])
    Scale(axis: y, domain: [0, 800], breaks: [0, 200, 400, 600, 800])
    Guide(axis: x, label: null)
    Guide(axis: y, label: null, format: ".0f")
    Guide(legend: false)

    Space(year * reserves) {
        Line(group: country, stroke: country, strokeWidth: 3)
        VLine(x: 2022, stroke: "#111111", label: "1", labelShape: "circle", labelPosition: "top")
        VLine(x: 2025, stroke: "#111111", label: "2", labelShape: "circle", labelPosition: "top")
        Text(x: 2008, y: 640, label: "United States", fill: "#e3120b", size: 13, anchor: "middle")
        Text(x: 2010, y: 250, label: "Japan", fill: "#d98884", size: 13, anchor: "middle")
    }
}
```

![strategic_reserves](examples/strategic_reserves.svg)

### Typographic control of chart text

Every text token a chart draws — title, subtitle, caption, source, and the
axis/legend/strip text — takes the same typographic vocabulary through the
`Text(...)` theme override: `weight` (`"normal"`/`"bold"`/`100`–`900`), `style`
(`"normal"`/`"italic"`), `align` (`"left"`/`"center"`/`"right"`), and `hidden`.
Alignment moves the title, subtitle, caption, and source blocks; `hidden`
removes a text element entirely and reclaims its space. Here the title is
centered and bold, the subtitle centered and italic, the caption and source are
left-aligned, and the axis titles are hidden so the plot reclaims the band.

```algraf
Chart(data: "strategic_reserves.csv", width: 640, height: 520,
    title: "Oil spill",
    subtitle: "Crude-oil strategic reserves, m barrels",
    caption: "Excludes private reserves",
    source: "Source: EIA") {
    Theme(name: "minimal",
        plotTitle: Text(size: 24, weight: "bold", align: "center", fill: "#111111"),
        plotSubtitle: Text(size: 13, style: "italic", align: "center", fill: "#666666"),
        plotCaption: Text(align: "left"),
        plotSource: Text(align: "left", style: "italic", fill: "#9a9a9a"),
        axisTitle: Text(hidden: true))
    Scale(stroke: country, range: ["United States" => "#e3120b", "Japan" => "#f6a6a1"])
    Guide(legend: false)

    Space(year * reserves) {
        Line(group: country, stroke: country, strokeWidth: 2)
    }
}
```

![text_chrome](examples/text_chrome.svg)

## Install and run

From a checkout, build the native binary:

```bash
cargo build -p algraf-cli
target/debug/algraf render examples/scatter.ag --output /tmp/scatter.svg
target/debug/algraf check examples/scatter.ag
target/debug/algraf explain examples/election_area.ag
target/debug/algraf counterexample examples/independent_measurements.ag examples/connected_measurements.ag
```

Install the packaged binary with Homebrew:

```bash
brew tap williamcotton/algraf
brew install algraf
```

Then use `algraf` directly:

```bash
algraf render examples/minard.ag --output /tmp/minard.svg
algraf render examples/highlight.ag --format svg+json --output /tmp/highlight
algraf schema examples/scatter.ag --json
```

Pipeline tools and host runtimes can call the same executable commands:

```bash
algraf render path/to/chart.ag --output chart.svg
algraf render path/to/chart.ag --format draw-list --output chart.json
```

`algraf render` accepts `--data -` for piped primary data and `--data-format`
when stdin or an override path cannot be inferred from a file extension.

```bash
cat data.csv | algraf render chart.ag --data - --data-format csv --output chart.svg
pdl run prep.pdl --stdout-format arrow-stream | algraf render chart.ag --data - --data-format arrow-stream --output chart.svg
```

[PDL](https://github.com/williamcotton/pdl) is the recommended preparation
companion: its CLI emits typed Arrow IPC streams that Algraf can read directly
on stdin without an intermediate file.

## Output backends

`render` selects its output backend with `--format` (spec §24.6):

| `--format` | Output | Notes |
| --- | --- | --- |
| `svg` (default) | Deterministic SVG. A `.png` `--output` rasterizes the SVG through a system-font wrapper. | The canonical, pixel-faithful path. |
| `svg+json` | Deterministic SVG plus a `.meta.json` interaction sidecar. | For host runtimes that want tooltips, crosshairs, and highlights without scraping SVG. |
| `draw-list` | A serializable JSON draw list of scene primitives (`clipStart`/`clipEnd`/`rect`/`circle`/`path`/`polygon`/`image`/`line`/`text`). | A complete scene description, one op per mark plus all guides, for Canvas/WebGL/raster clients. |
| `raster` | A PNG drawn directly from the draw-list scene model with a CPU rasterizer. | Honors `--png-scale`/`--png-dpi`. Renders shapes; text glyphs and image ops are not drawn. |

```bash
algraf render examples/scatter.ag --format svg       --output /tmp/scatter.svg
algraf render examples/highlight.ag --format svg+json  --output /tmp/highlight
algraf render examples/scatter.ag --format draw-list  --output /tmp/scatter.json
algraf render examples/scatter.ag --format raster     --output /tmp/scatter.png
```

All backends consume the same planned scene, so they agree on coordinates and
colors; SVG is the source of truth for appearance.

## Large data demos

Large demo inputs and benchmark outputs are generated locally instead of being
checked into git. Use:

```bash
cargo run -p algraf-bench -- generate --tier smoke
cargo run -p algraf-bench -- run --suite large --tier smoke --run-label smoke
```

The smoke suite writes deterministic fixtures under `bench/data/generated/` and
bounded SVG outputs plus `report.csv` under `bench/runs/<run-label>/`. The suite
also generates `bench/data/generated/million-row.csv` and renders it through
`SummaryBin`, so the input can be large while the SVG stays bounded. TLC and SFO
Museum sources are opt-in:

```bash
cargo run -p algraf-bench -- download --dataset all
cargo run -p algraf-bench -- prepare --dataset all
cargo run -p algraf-bench -- run --suite large --run-label with-external
```

Large raw SVG is guarded by a mark budget. Prefer `Bin`, `Bin2D`, `SummaryBin`,
sampling, SQLite aggregate queries, or Parquet columnar sources when the input is
large but the chart should stay visually bounded.

## Embedding in a host runtime

Interactive hosts should render static SVG and consume the JSON sidecar rather
than scraping axis ticks or re-running layout. The sidecar includes chart
metadata (`title`, `subtitle`, `caption`, `alt`, `description`), legend position
and rectangle metadata, `plot_rect`, invertible `axes`, pickable `marks[]` with
`x_px`/`y_px`, tooltip rows, highlight groups, and optional
`interaction` event emitters such as `On(event: "click", emit: zone)`.

```bash
algraf render examples/highlight.ag \
  --output chart.svg \
  --metadata chart.meta.json
```

See [`examples/event_emitter.ag`](examples/event_emitter.ag) for a small chart
whose sidecar lets a host map a clicked bar to a `zone` value.

The in-tree host reference lives in [`demo/src/AlgrafChart.tsx`](demo/src/AlgrafChart.tsx).
It reads the sidecar, picks the nearest mark from `x_px`/`y_px`, inverts
serialized axes for crosshair labels, renders tooltip rows, and dims static SVG
marks by `data-algraf-highlight` group. The host owns the UX; Algraf provides
deterministic data.

## Running Algraf in the browser

The root-level [`demo/`](demo) app builds `crates/algraf-wasm` for the browser,
loads the generated `wasm/algraf.wasm` asset through the host's configured
public base path, and calls the manual render ABI with source text plus
host-supplied data text. The landing page (`/`) includes a small live Monaco
editor, `/docs` provides a guided tutorial, and `/demos` keeps the full demo gallery.

```bash
cd demo
npm install
npm run dev
```

The runtime returns `{ svg, sidecar, diagnostics, error }`. The demo fetches its
sample data before calling WASM; browser networking stays host-owned, and the
WASM runtime itself only sees the in-memory `files` map.

For your own app, `algraf-wasm` includes the compiler, loader and TypeScript
types. `algraf-editor` supplies the Monaco and React integration. The demo
builds its compiler from the workspace. If your app copies the packaged
`dist/algraf.wasm`, refresh that copy whenever you upgrade. See the
[browser package guide](docs/NPM_PACKAGES.md) for installation and publishing.

## Workspace layout

The Cargo workspace is organized under [`crates/`](crates/). The
[architecture guide](docs/V1_ARCHITECTURE_CHANGES.md) traces the path
from source text to rendered marks.

| Crate | Responsibility |
| --- | --- |
| `algraf-core` | Shared primitives: `Span`, `Diagnostic`, `Severity` |
| `algraf-syntax` | Lexer, parser, AST/CST (rowan), parse diagnostics, formatter |
| `algraf-data` | CSV loading, schema inference, dataframe, type inference |
| `algraf-semantics` | Name resolution, validation, IR, geometry registry |
| `algraf-driver` | Shared source resolution, data/schema loading, analysis prep |
| `algraf-render` | Scale training, layout, stats, geometries, SVG emission |
| `algraf-editor-services` | Completion, hover, tokens, actions and the offline discovery catalog |
| `algraf-reason` | Verification, comparison, counterexamples and optimization |
| `algraf-bench` | Benchmark workloads, reports and baseline comparisons |
| `algraf-lsp` | tower-lsp backend, document cache, LSP transport |
| `algraf-cli` | The `algraf` binary: arg parsing, command dispatch, I/O |
| `algraf-wasm` | Browser/WASM runtime over the driver and render pipeline |
