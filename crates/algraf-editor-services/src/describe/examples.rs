use super::{Bundle, Topic};

// Source and fixtures are shared with the gallery. An installed executable
// can return the complete bundle without locating a checkout at runtime.
macro_rules! bundle {
    ($stem:literal, $($data:literal),+) => {
        Bundle {
            filename:concat!($stem,".ag"),
            source:include_str!(concat!("../../../../examples/",$stem,".ag")),
            files: [$(($data,include_str!(concat!("../../../../examples/",$data)))),+].into(),
        }
    };
}
pub(super) fn add_examples(pages: &mut Vec<Topic>) {
    let entries = [
        (
            "scatter",
            "Penguin scatterplot",
            "Map two numeric columns and distinguish species.",
            "scatter points correlation",
            "algebra.product geometries.point",
            bundle!("scatter", "penguins.csv"),
        ),
        (
            "independent",
            "Independent observations",
            "Retain each available before and after measurement.",
            "before after measurements missing treatment",
            "algebra.choice examples.connected laws.missing-pairs",
            bundle!("independent_measurements", "paired_measurements.csv"),
        ),
        (
            "connected",
            "Complete pairs",
            "Require both measurements to draw the pair.",
            "before after measurements missing paired treatment",
            "algebra.connection examples.independent laws.missing-pairs",
            bundle!("connected_measurements", "paired_measurements.csv"),
        ),
        (
            "election",
            "Proportional pie glyphs on a map",
            "Map the votes of two fictional counties using area per voter.",
            "pie charts on a map election county votes population proportional geographic inset united states",
            "glyphs.keyed coordinates.geo coordinates.polar scales.area laws.category-area",
            bundle!("election_map", "election_regions.geojson", "election_counties.csv", "election_votes.csv"),
        ),
        (
            "area",
            "Fixed area calibration",
            "Preserve category area across two counties.",
            "proportional election votes",
            "examples.diameter laws.category-area",
            bundle!("election_area", "election_counties.csv", "election_votes.csv"),
        ),
        (
            "diameter",
            "Majority reversal",
            "Weight the same votes by diameter to see the distortion.",
            "election distortion area",
            "examples.area verification.additive-area",
            bundle!("election_diameter", "election_counties.csv", "election_votes.csv"),
        ),
        (
            "pie",
            "Revenue share",
            "Normalize categories into sectors of a full pie.",
            "pie slices percent part whole",
            "coordinates.polar geometries.bar",
            bundle!("pie", "pie_sales.csv"),
        ),
        (
            "groups",
            "Grouped lines",
            "Separate time series on shared axes with by.",
            "lineplot series trends",
            "algebra.grouping geometries.line",
            bundle!("weekly_groups", "temperature_readings.csv"),
        ),
        (
            "facets",
            "Small multiples",
            "Give each city a panel with shared scales.",
            "facet grid plots trellis separate panels",
            "algebra.nesting language.layout",
            bundle!("weekly_facets", "temperature_readings.csv"),
        ),
        (
            "arrows",
            "Direction of change",
            "Connect a weekly low and high with an arrow.",
            "slopegraph paired endpoints",
            "algebra.connection geometries.arrow",
            bundle!("temperature_arrows", "city_ranges.csv"),
        ),
        (
            "intervals",
            "Temperature ranges",
            "Combine intervals with a shaded ribbon.",
            "error bands bounds envelope range",
            "algebra.extent geometries.ribbon",
            bundle!("temperature_intervals", "temperature_readings.csv"),
        ),
        (
            "astronauts",
            "Astronaut ages",
            "Overlay two histograms on shared bin edges.",
            "histogram overlay comparison distributions",
            "algebra.choice geometries.histogram statistics.bin",
            bundle!("astronauts", "astronauts.csv"),
        ),
        (
            "treemap",
            "Treemap from a hierarchy",
            "Split the compiler by lines of code and recover subsystem headings with Distinct.",
            "layout hierarchical weighted proportional area rectangle subdivision marimekko slice and dice",
            "statistics.partition statistics.distinct geometries.rect",
            bundle!("treemap", "compiler_hierarchy.csv"),
        ),
        (
            "summary",
            "Mean and uncertainty",
            "Compute group means and standard errors.",
            "aggregate error bars summary mean confidence interval",
            "statistics.summary",
            bundle!("summary_intervals", "trial_observations.csv"),
        ),
        (
            "tooltips",
            "Hover details",
            "Inspect values on individual marks.",
            "interaction hover tooltip",
            "interaction properties.tooltip",
            bundle!("tooltips", "penguins.csv"),
        ),
        (
            "stacked-bars",
            "Stacked bars",
            "Stack categories within each band.",
            "barchart stacked columns",
            "geometries.bar properties.layout",
            bundle!("stacked_bar", "financials.csv"),
        ),
        (
            "grouped-bars",
            "Side by side bars",
            "Dodge bars with nested categorical bands.",
            "grouped bars dodge cluster barchart",
            "geometries.bar algebra.nesting",
            bundle!("grouped_bar", "financials.csv"),
        ),
        (
            "heatmap",
            "Heatmap",
            "Color each cell of a matrix.",
            "heat map grid color tile",
            "geometries.tile scales.color",
            bundle!("heatmap", "heatmap.csv"),
        ),
        (
            "boxplot",
            "Box and whisker plot",
            "Compare grouped distributions.",
            "boxplot quartile spread",
            "geometries.boxplot",
            bundle!("boxplot", "demographics.csv"),
        ),
    ];
    for (id, title, summary, words, links, example) in entries {
        let mut page=Topic::new(&format!("examples.{id}"),title,summary)
            .aliases(&[example.filename]).words(words).links(links)
            .section("Run",format!("algraf describe examples.{id} --write demo\nalgraf check demo/{}\nalgraf render demo/{} --output chart.svg",example.filename,example.filename));
        page.example = Some(example);
        pages.push(page);
    }
}
