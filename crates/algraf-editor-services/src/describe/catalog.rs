use super::Topic;
use algraf_semantics::discovery::{OPERATORS, REQUIREMENTS};
use algraf_syntax::ast::AlgebraOp;

pub(super) fn topics() -> Vec<Topic> {
    let t = Topic::new;
    let mut pages=vec![
        t("language","Language","Structure of an Algraf program")
            .section("Start here","Chart contains Space blocks. A space selects positions and a table. Geometries consume those positions in layer order. Start directly with Chart.")
            .section("Try","algraf describe examples.scatter --write demo\nalgraf check demo/scatter.ag\nalgraf render demo/scatter.ag --output chart.svg")
            .words("syntax tutorial getting started introduction basics file program").links("data algebra geometries examples.scatter"),
        t("data","Data","Sources, named tables and column types")
            .section("Inspect","Use algraf schema chart.ag --json to inspect inferred column names and types. Paths resolve relative to the chart file.")
            .section("Files","Use a quoted path for CSV, TSV, JSON or NDJSON. Use a constructor for geometry data, Parquet or a SQLite query.")
            .words("read load import dataset file spreadsheet csv tsv json ndjson dataframe schema column types").links("language.chart language.table data.input data.types"),
        t("algebra","Coordinate space algebra","Construct positions, groups and panels")
            .section("Reading an expression","A bare column supplies one coordinate. Operators combine coordinates from the same row. The number of positions per row can differ from the number of axes.")
            .section("Precedence","From tightest to loosest, / then .. then * then + then -> then by. Use parentheses to make intent explicit.")
            .words("operators axes dimensions frame syntax").links("laws verification equivalence"),
        t("geometries","Geometries","Graphical marks and their accepted properties")
            .section("Usage","Choose a geometry for the position supplied by Space. Look up the mark for its accepted arguments and the property for value forms.")
            .words("marks geoms ggplot ggplot2 ggplot geom layer diagram shape plot").links("properties algebra examples"),
        t("properties","Properties","Settings and column mappings accepted by marks")
            .section("Values","Use bare column names for mappings. Quote string settings and literal colors. Check each geometry's accepted value forms.")
            .words("attributes channels aesthetic encoding arguments options style").links("geometries scales"),
        t("statistics","Statistical transformations","Compute derived tables and summaries")
            .section("Scope","Derive gives a transformation a table name. Read it with Space(..., data: name). Inspect algraf explain for evaluation scope, grouping and panel keys.")
            .section("Syntax","Derive summary = Summary(outcome, by: [treatment, cohort], reducer: \"mean_se\")")
            .aliases(&["Derive","stats"]).words("aggregate aggregate transformation reduction calculation summarize").links("examples.summary algebra.grouping"),
        t("coordinates","Coordinates","Cartesian, geographic and polar spaces")
            .section("Cartesian","Space(x * y) selects two ordered axes by default. Choose a projection for geographic data or polar coordinates for angular layouts.").links("algebra.product"),
        t("scales","Scales","Map values to locations, sizes and colors")
            .section("Training","Set domain for input bounds and range for output values. A scale on the chart can govern multiple spaces.")
            .words("encoding axis color palette range limits log logarithmic ticks").links("language.scale language.guide properties.fill"),
        t("glyphs","Glyphs","Place charts inside another chart")
            .section("Composition","Declare a Glyph with a child table and Space. Invoke its name in a host space. The host locates each child viewport. The child plots its selected rows.")
            .words("recursive nested inset small multiple pie map sparkline embedded subchart composition overlay")
            .links("glyphs.keyed coordinates.geo coordinates.polar scales.area examples.election laws.category-area"),
        t("interaction","Interaction","Tooltips, highlighting and click events")
            .section("Output","Use algraf render chart.ag --interactive --output chart.svg for an interactive SVG. Use --format svg+json for metadata alongside SVG.")
            .words("interactivity hover brushing linked selection mouse click").links("properties.tooltip properties.highlight examples.tooltips"),
        t("laws","Mathematical laws","Invariants, assumptions and counterexamples")
            .section("Choose a relation","An equation needs an observation level. Equal counts can conceal different positions. Equal positions can conceal different order or group membership.")
            .links("equivalence verification"),
        t("verification","Verification","Correctness requirements for algraf verify")
            .section("Usage","algraf verify chart.ag --require dimensions=2 --require complete-pairs\nalgraf counterexample chart.ag --require complete-pairs")
            .section("Evidence","Repeat --require for conjunction. Select an authored space with --space N. Proven means structural proof. Checked concerns these inputs. Conditional requires review before --accept-conditions. Refuted has a witness. Unknown withholds judgment.")
            .aliases(&["verify"]).words("correctness check validation evidence conditions property assert requirements").links("equivalence laws commands.explain"),
        t("equivalence","Equivalence","Compare ordered programs, points, counts or SVG")
            .section("Usage","algraf compare a.ag b.ag --relation points\nalgraf counterexample a.ag b.ag --relation multiplicity")
            .section("Relations","semantic checks ordered computation under common bindings. points compares multisets and multiplicity compares counts for one supported Cartesian Point layer. svg checks actual bytes on supplied inputs only.")
            .section("Limits","One typed row can refute equality. Search is bounded to 16 fields and 1,024 combined terms. Exhaustion leaves the answer unknown.")
            .words("compare equality difference counterexample witness semantics equivalent identical image").links("laws.missing-pairs commands.compare commands.counterexample"),
        t("examples","Working examples","Runnable charts with their input files")
            .section("Export","algraf describe examples.election --write election-demo\nalgraf render election-demo/election_map.ag --output election.svg")
            .section("Offline","Choose a new directory. Each bundle contains the chart and every data file it reads. Use --json to inspect the file contents without writing them.")
            .words("sample tutorial recipe template runnable working program dataset"),
        t("diagnostics","Diagnostics","Errors, warnings, hints and suggested repairs")
            .section("Lookup","Use a code directly, for example algraf describe E1101. Check the reported span and help, make one change, then run algraf check chart.ag again.")
            .words("error debug problem fix compiler warnings codes failure").links("commands.check commands.schema"),
        t("commands","Commands","Native workflows and reasoning tools")
            .section("CLI","Use algraf COMMAND --help for the full flag list. Run algraf --version to identify the installed compiler.")
            .words("cli tooling terminal binary flags installation")
    ];
    pages.extend([
        t("language.bindings","Bindings","Reference named constants and reusable style fragments with $")
            .section("Syntax","let accent = \"#176e61\"\nPoint(fill: $accent)").aliases(&["let"]).words("variables constant binding style reuse").links("language.theme properties.fill"),
        t("data.input","Caller input","Supply data from a file override or a pipe")
            .section("Syntax","Chart(data: input) { Space(x * y) { Point() } }")
            .section("Run","algraf render chart.ag --data points.csv\nalgraf render chart.ag --data - --data-format arrow-stream")
            .aliases(&["stdin"]).words("stdin streaming stream pipe Arrow IPC PDL caller input").links("commands.schema data.types"),
        t("data.types","Column types","Interpret numbers, categories, booleans, dates and geometry")
            .section("Columns","Use an identifier for a field and backticks for names with spaces. Use Parse to specify temporal input. Inspect the actual inferred schema before choosing axes.")
            .words("dates parsing date time datetime timestamp categorical numerical values temporal mixed").aliases(&["Parse"]).links("commands.schema scales.temporal diagnostics.E1101"),
        t("coordinates.geo","Geographic projections","Project longitude and latitude onto a map")
            .section("Syntax","Space(geom, projection: \"mercator\", data: regions) { Geo() }\nSpace(x * y, projection: \"mercator\") { pie(area: total, padding: 0) }")
            .section("Alignment","Use the same projection on the boundary layer and host points. For the United States see albers_usa. Use longitude first.")
            .words("pie map usa united states county world choropleth geography projection latitude longitude gis spatial").links("data.geojson geometries.geo glyphs.keyed examples.election"),
        t("coordinates.polar","Polar coordinates","Use angle and radius to draw pie, donut and radial charts")
            .section("Syntax","Space(sales, coords: \"polar\", theta: \"y\") { Bar(fill: product, layout: \"fill\") }")
            .section("Parts of a whole","A filled Bar normalizes the angular measure. Set innerRadius between 0 and 1 for a donut. A pie is a composition of a mark and a coordinate system.")
            .aliases(&["Pie","Donut"]).words("pie map doughnut radial circular rose coxcomb wedges sectors part whole proportions percentage").links("examples.pie examples.election geometries.bar laws.category-area"),
        t("scales.area","Proportional disk area","Size each glyph by the area assigned to its host value")
            .section("Syntax","Scale(area: total, domain: [0, 100], range: [0, 90])\npie(area: total, padding: 0)")
            .section("Units","The range gives radii in pixels. Radius grows with the square root of the value until saturation. size maps diameter instead.")
            .words("pie map bubble proportional symbol population votes disk radius sqrt circle size").links("laws.category-area verification.unsaturated-scale examples.election"),
        t("scales.temporal","Temporal scales","Control date and time tick spacing")
            .section("Syntax","Scale(axis: x, tickInterval: \"month\")")
            .words("calendar dates time series timestamp interval tick labels").links("data.types language.scale"),
        t("scales.color","Color scales","Choose a palette, gradient or explicit category colors")
            .section("Syntax","Scale(fill: candidate, range: [\"A\" => \"#126a67\", \"B\" => \"#e99842\"])")
            .words("colour color legend categorical palette viridis gradient continuous discrete").links("language.scale language.guide properties.fill properties.stroke"),
        t("glyphs.keyed","Keyed glyphs","Match each host to rows of a child table")
            .section("Syntax","Glyph pie(data: ballots, key: county, scales: \"shared\") { Space(votes, coords: \"polar\", theta: \"y\") { Bar(fill: candidate, layout: \"fill\") } }")
            .section("Selection","Keys must agree in type and meaning. Each host selects its own rows. Shared scale training does not pool local counts.")
            .words("pie map join matching table key child parent inset county election recursive composition").links("examples.election verification.matching-totals scales.area"),
        t("interaction.events","Click events","Attach an event to a preceding mark")
            .section("Syntax","On(event: \"click\", emit: id)").words("event emitter listener select interactive handler").aliases(&["On"]).links("examples.tooltips"),
        t("laws.distributivity","Distributivity","Preserve positional multiplicity when distributing a product over a choice")
            .section("Law","A * (B + C) and A * B + A * C give the same point multiset for compatible columns. The first expands within rows. The second can traverse arms first.")
            .section("Limit","Paint, path order and identities can change. Compare with --relation points for the positional claim.").links("algebra.product algebra.choice equivalence"),
        t("laws.missing-pairs","Missing endpoint law","Count the observations lost when requiring complete pairs")
            .section("Law","With a valid day and endpoint indicators b and a, independent positions contribute b + a. A directed pair contributes 2ba. The difference is |b − a|.")
            .words("before after observation missing value pair unmatched treatment").links("examples.independent examples.connected algebra.connection algebra.choice"),
        t("laws.category-area","Area under regrouping","Preserve category area across groups")
            .section("Law","A(x+y) = A(x) + A(y) forces A(n) = kn for counts. A filled sector with a of n votes then occupies kn × a/n = ka.")
            .section("Premises","Use disjoint matches, equal units, matching totals, a fixed unsaturated calibration across groupings and unobscured full disks.")
            .words("pie map election vote proportional sectors category area homomorphism additive invariant").links("scales.area verification.category-area examples.election"),
    ]);
    for op in OPERATORS {
        let (words,example,links)=match op.op {
            AlgebraOp::Cross=>("cartesian product x y dimensions scatterplot","Space(x * y) { Point() }","examples.scatter algebra.choice laws.distributivity"),
            AlgebraOp::Blend=>("before after observation independent measurement unpaired unmatched union fold melt pivot longer stack wide low high","Space(day * (low + high)) { Point(fill: series) }","algebra.product algebra.connection laws.distributivity verification.independent-observations examples.independent"),
            AlgebraOp::Nest=>("facet panel small multiples trellis grid nested band dodge side by side","Space((day * noon) / city) { Point() }","examples.facets examples.grouped-bars algebra.grouping"),
            AlgebraOp::By=>("series split group partition lines separate","Space(day * noon by city) { Line() }","examples.groups verification.grouped-by algebra.nesting"),
            AlgebraOp::Extent=>("bounds uncertainty interval range low high minimum maximum confidence error bar","Space(day * (low .. high)) { Interval() }","examples.intervals geometries.interval algebra.connection"),
            AlgebraOp::Connect=>("before after observation paired measurements slopegraph change dumbbell direction endpoints treatment","Space(day * (before -> after)) { Point() }","algebra.choice examples.connected examples.arrows verification.complete-pairs laws.missing-pairs"),
        };
        let symbol = op.op.symbol();
        let mut topic = t(
            op.topic,
            &format!("{} ({symbol})", op.title),
            op.description,
        )
        .aliases(&[symbol])
        .words(words)
        .section("Syntax", format!("A {symbol} B"))
        .section("Signature", op.signature)
        .section("Multiplicity", op.multiplicity)
        .section("Missing values", op.missing)
        .section("Example", example)
        .links(links);
        topic.item.symbol = Some(symbol);
        pages.push(topic);
    }
    for &(name, arg, description) in REQUIREMENTS {
        let (value, links) = match name {
            "dimensions" => ("=2", "algebra.product"),
            "multiplicity" => ("=2", "algebra.choice"),
            "point-count" => ("=6", "examples.independent"),
            "grouped-by" => ("=city", "examples.groups"),
            "faceted-by" => ("=city", "examples.facets"),
            "independent-observations" => ("", "algebra.choice examples.independent"),
            "complete-pairs" | "complete-observations" => {
                ("", "laws.missing-pairs examples.connected")
            }
            _ => ("", "laws.category-area examples.election scales.area"),
        };
        pages.push(
            t(
                &format!("verification.{name}"),
                &format!("{name}{arg}"),
                description,
            )
            .aliases(&[name])
            .section(
                "Check",
                format!("algraf verify chart.ag --require {name}{value} --json"),
            )
            .links(links)
            .links("verification"),
        );
    }
    for (cmd, summary, args) in [
        (
            "describe",
            "Find a topic or a runnable example",
            "--search \"before and after measurements\"",
        ),
        (
            "init",
            "Install a project skill or the full agent reference",
            "--skill",
        ),
        (
            "schema",
            "Inspect column names and inferred types",
            "chart.ag --json",
        ),
        (
            "check",
            "Parse and validate source against the data",
            "chart.ag",
        ),
        (
            "explain",
            "Inspect dimensions, observations and graphical laws",
            "chart.ag --json",
        ),
        (
            "verify",
            "Test an analytical requirement",
            "chart.ag --require dimensions=2",
        ),
        (
            "compare",
            "Compare programs under a named relation",
            "a.ag b.ag --relation points",
        ),
        (
            "counterexample",
            "Find a distinguishing input or violated premise",
            "a.ag b.ag --relation multiplicity",
        ),
        (
            "optimize",
            "Print certified simplifications without overwriting files",
            "chart.ag --json",
        ),
        (
            "render",
            "Export SVG, PNG, draw-list JSON or interactive graphics",
            "chart.ag --output chart.svg",
        ),
        ("format", "Print canonical source", "chart.ag"),
        ("ast", "Inspect the parse tree", "chart.ag"),
        (
            "ir",
            "Inspect the typed intermediate representation",
            "chart.ag --json",
        ),
        ("lsp", "Start the editor language server over stdio", ""),
    ] {
        let mut page = t(&format!("commands.{cmd}"), cmd, summary)
            .section("Usage", format!("algraf {cmd} {args}").trim_end());
        if cmd != "verify" {
            page = page.aliases(&[cmd]);
        }
        pages.push(match cmd {
            "init"=>page.section("Targets","--skill installs .agents/skills/algraf/SKILL.md. Use --codex, --claude or --agy for the full reference.").links("commands.describe"),
            "compare"|"counterexample"=>page.links("equivalence laws.missing-pairs"),
            "verify"=>page.links("verification laws"),
            "explain"=>page.section("Trace one rectangle", "algraf explain treemap.ag --cell cells:2 [--json] selects the second row of the Partition output named cells.").links("statistics.partition examples.treemap verification laws"),
            "optimize"=>page.section("Laws","Remove redundant parentheses, collapse repeated partition keys and lift a shared coordinate out of a connection. Review the source and edits.").links("equivalence"),
            "render"=>page.links("interaction examples"),
            _=>page.links("language"),
        });
    }
    pages
}
