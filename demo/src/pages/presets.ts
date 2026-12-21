import electionArea from "../../../examples/election_area.ag?raw";
import electionDiameter from "../../../examples/election_diameter.ag?raw";
import electionCountiesUrl from "../../../examples/election_counties.csv?url";
import electionVotesUrl from "../../../examples/election_votes.csv?url";
import independentMeasurements from "../../../examples/independent_measurements.ag?raw";
import connectedMeasurements from "../../../examples/connected_measurements.ag?raw";
import measurementsUrl from "../../../examples/paired_measurements.csv?url";
import treemap from "../../../examples/treemap.ag?raw";
import hierarchyUrl from "../../../examples/compiler_hierarchy.csv?url";
import astronauts from "../../../examples/astronauts.ag?raw";
import taggedTemperatures from "../../../examples/tagged_temperatures.ag?raw";
import temperatureIntervals from "../../../examples/temperature_intervals.ag?raw";
import temperatureArrows from "../../../examples/temperature_arrows.ag?raw";
import readingsUrl from "../../../examples/temperature_readings.csv?url";
import rangesUrl from "../../../examples/city_ranges.csv?url";
import { publicAssetUrl } from "../publicAssets";

export interface DemoDataFile {
  file: string;
  label: string;
  rows: number;
  columns: number;
  url: string;
}

export interface DemoDataset extends DemoDataFile {
  auxiliaryFiles?: DemoDataFile[];
}

export interface ChartPreset {
  id: string;
  title: string;
  dataset: string;
  summary: string;
  source: string;
}

export const DATASETS: Record<string, DemoDataset> = {
  penguins: {
    file: "penguins.csv",
    label: "Palmer penguins",
    rows: 344,
    columns: 8,
    url: publicAssetUrl("data/penguins.csv"),
  },
  gapminder: {
    file: "gapminder.csv",
    label: "Gapminder",
    rows: 1704,
    columns: 6,
    url: publicAssetUrl("data/gapminder.csv"),
  },
  iris: {
    file: "iris.csv",
    label: "Iris flowers",
    rows: 150,
    columns: 5,
    url: publicAssetUrl("data/iris.csv"),
  },
  stocks: {
    file: "stocks.csv",
    label: "Tech stocks",
    rows: 559,
    columns: 3,
    url: publicAssetUrl("data/stocks.csv"),
  },
  weather: {
    file: "seattle-weather.csv",
    label: "Seattle weather",
    rows: 1461,
    columns: 6,
    url: publicAssetUrl("data/seattle-weather.csv"),
  },
  election: {
    file: "election_counties.csv",
    label: "County totals",
    rows: 2,
    columns: 4,
    url: electionCountiesUrl,
    auxiliaryFiles: [
      { file: "election_votes.csv", label: "Votes", rows: 4, columns: 3, url: electionVotesUrl },
    ],
  },
  measurements: {
    file: "paired_measurements.csv",
    label: "Before and after",
    rows: 3,
    columns: 3,
    url: measurementsUrl,
  },
  hierarchy: {
    file: "compiler_hierarchy.csv",
    label: "Compiler components",
    rows: 4,
    columns: 3,
    url: hierarchyUrl,
  },
  astronauts: {
    file: "astronauts.csv",
    label: "Astronaut ages",
    rows: 564,
    columns: 2,
    url: publicAssetUrl("data/astronauts.csv"),
  },
  readings: {
    file: "temperature_readings.csv",
    label: "Daily readings",
    rows: 15,
    columns: 5,
    url: readingsUrl,
  },
  ranges: {
    file: "city_ranges.csv",
    label: "Weekly extremes",
    rows: 3,
    columns: 5,
    url: rangesUrl,
  },
  minard: {
    file: "minard_troops.csv",
    label: "Minard campaign",
    rows: 50,
    columns: 6,
    url: publicAssetUrl("data/minard_troops.csv"),
    auxiliaryFiles: [
      {
        file: "minard_cities.csv",
        label: "Minard cities",
        rows: 19,
        columns: 4,
        url: publicAssetUrl("data/minard_cities.csv"),
      },
    ],
  },
};

export const CHART_PRESETS: ChartPreset[] = [
  {
    id: "penguins-morphology",
    title: "Penguins",
    dataset: "penguins",
    summary: "Scatter, trend, tooltips, highlight",
    source: `Chart(data: "penguins.csv", width: 820, height: 520, title: "Palmer penguin morphology") {
    Theme(name: "minimal")
    Scale(fill: species, palette: "accent")
    Scale(size: bill_length_mm, range: [2.5, 8.5], breaks: [35, 40, 45, 50, 55, 60], label: "Bill length (mm)")
    Guide(axis: x, label: "Flipper length (mm)")
    Guide(axis: y, label: "Body mass (g)")

    Space(flipper_length_mm * body_mass_g by species) {
        Point(
            fill: species,
            shape: island,
            size: bill_length_mm,
            alpha: 0.68,
            tooltip: [species, island, sex, bill_length_mm, flipper_length_mm, body_mass_g],
            highlight: species
        )
        Smooth(method: "lm", stroke: species, strokeWidth: 2.4)
    }
}
`,
  },
  {
    id: "gapminder-bubbles",
    title: "Gapminder",
    dataset: "gapminder",
    summary: "Log scale, bubbles, 1,704 rows",
    source: `Chart(data: "gapminder.csv", width: 840, height: 520, title: "Wealth, health, and population") {
    Theme(name: "minimal")
    Scale(axis: x, type: "log10")
    Scale(fill: continent, palette: "default")
    Scale(size: pop, range: [1.5, 16], breaks: [100000000, 300000000, 600000000, 900000000, 1200000000],
          labels: ["100M", "300M", "600M", "900M", "1.2B"], label: "Population")
    Guide(axis: x, label: "GDP per capita")
    Guide(axis: y, label: "Life expectancy")

    Space(gdpPercap * lifeExp) {
        Point(
            fill: continent,
            size: pop,
            alpha: 0.36,
            tooltip: [country, year, continent, lifeExp, gdpPercap, pop],
            highlight: continent
        )
    }
}
`,
  },
  {
    id: "iris-petals",
    title: "Iris",
    dataset: "iris",
    summary: "Quoted fields, shape and color",
    source: `Chart(data: "iris.csv", width: 760, height: 500, title: "Iris petal measurements") {
    Theme(name: "minimal")
    Scale(fill: \`class\`, palette: "accent")
    Guide(axis: x, label: "Petal length")
    Guide(axis: y, label: "Petal width")

    Space(\`petal length\` * \`petal width\`) {
        Point(
            fill: \`class\`,
            shape: \`class\`,
            size: \`sepal width\`,
            alpha: 0.72,
            tooltip: [\`class\`, \`sepal length\`, \`sepal width\`, \`petal length\`, \`petal width\`],
            highlight: \`class\`
        )
    }
}
`,
  },
  {
    id: "stocks-lines",
    title: "Stocks",
    dataset: "stocks",
    summary: "Temporal parse and grouped lines",
    source: `Chart(data: "stocks.csv", width: 840, height: 500, title: "Stock prices by symbol") {
    Theme(name: "minimal")
    Parse(column: date, as: "date", format: "%b %-d %Y")
    Guide(axis: x, label: "Month", timeFormat: "%Y")
    Guide(axis: y, label: "Price")

    Space(date * price by symbol) {
        Line(stroke: symbol, strokeWidth: 2.1)
        Point(
            fill: symbol,
            size: 2.2,
            alpha: 0.5,
            tooltip: [symbol, date, price],
            highlight: symbol
        )
    }
}
`,
  },
  {
    id: "weather-range",
    title: "Weather",
    dataset: "weather",
    summary: "Daily interval and highs",
    source: `Chart(data: "seattle-weather.csv", width: 840, height: 500, title: "Seattle daily temperature range") {
    Theme(name: "minimal")
    Guide(axis: x, label: "Date", timeFormat: "%Y")
    Guide(axis: y, label: "Temperature (C)")

    Space(date * temp_min .. temp_max) {
        Ribbon(fill: "#9ecae1", alpha: 0.36)
    }
    Space(date * temp_max) {
        Line(stroke: "#d95f02", strokeWidth: 1.8)
        Point(
            fill: weather,
            size: 1.8,
            alpha: 0.45,
            tooltip: [date, weather, temp_min, temp_max, precipitation, wind],
            highlight: weather
        )
    }
}
`,
  },
  {
    id: "treemap",
    title: "Treemap",
    dataset: "hierarchy",
    summary: "Split area by lines of code",
    source: treemap,
  },
  {
    id: "astronaut-ages",
    title: "Astronauts",
    dataset: "astronauts",
    summary: "Tagged ages, overlaid bins",
    source: astronauts,
  },
  {
    id: "election-area",
    title: "Area per vote",
    dataset: "election",
    summary: "A wins 54% of the votes and area",
    source: electionArea,
  },
  {
    id: "election-diameter",
    title: "Diameter per vote",
    dataset: "election",
    summary: "Same votes, 45.86% of area for A",
    source: electionDiameter,
  },
  {
    id: "independent-measurements",
    title: "Independent readings",
    dataset: "measurements",
    summary: "Keep an unmatched measurement",
    source: independentMeasurements,
  },
  {
    id: "connected-measurements",
    title: "Complete pairs",
    dataset: "measurements",
    summary: "Require both endpoints",
    source: connectedMeasurements,
  },
  {
    id: "tagged-temperatures",
    title: "Highs & lows",
    dataset: "readings",
    summary: "Two series in each city",
    source: taggedTemperatures,
  },
  {
    id: "temperature-intervals",
    title: "Daily ranges",
    dataset: "readings",
    summary: "Intervals and ribbons",
    source: temperatureIntervals,
  },
  {
    id: "temperature-arrows",
    title: "Low to high",
    dataset: "ranges",
    summary: "Directed endpoints",
    source: temperatureArrows,
  },
  {
    id: "minard-campaign",
    title: "Minard",
    dataset: "minard",
    summary: "Path widths, labels, two CSVs",
    source: `Chart(
    data: "minard_troops.csv",
    title: "Napoleon's Russian Campaign",
    subtitle: "Inspired by the graphic of C.J. Minard",
    marginRight: 40
) {
    Theme(name: "void")
    Table cities = "minard_cities.csv"

    Scale(stroke: direction,
          range: ["A" => "burlywood", "R" => "black"],
          labels: ["A" => "Advance", "R" => "Retreat"],
          label: "Direction")
    Scale(strokeWidth: survivors, domain: [0, null], range: [0, 30],
          breaks: [50000, 100000, 200000, 300000, 340000],
          labels: ["50k", "100k", "200k", "300k", "340k"], label: "Troops")

    Space(long * lat) {
        Path(stroke: direction, strokeWidth: survivors, group: group)
    }

    Space(long * lat, data: cities) {
        Text(label: city, size: 6)
    }
}
`,
  },
];
