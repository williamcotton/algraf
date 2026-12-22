use super::Topic;
use algraf_semantics::{
    discovery::DERIVE_STATS,
    registry::{self, Accept},
};
use std::collections::BTreeMap;

fn form(a: &Accept) -> String {
    match a {
        Accept::Column => "column".into(),
        Accept::Number => "number".into(),
        Accept::Color => "color string".into(),
        Accept::Str => "string".into(),
        Accept::Bool => "boolean".into(),
        Accept::Enum(values) => values
            .iter()
            .map(|s| format!("\"{s}\""))
            .collect::<Vec<_>>()
            .join(" | "),
        Accept::NumberArray => "number array".into(),
    }
}

pub(super) fn add_topics(pages: &mut Vec<Topic>) {
    for d in algraf_syntax::source::SOURCE_CONSTRUCTORS {
        let mut page = Topic::new(&format!("data.{}", d.name.to_lowercase()), d.name, d.doc)
            .aliases(&[d.name])
            .links("language.table data");
        if d.kind == algraf_syntax::source::SourceConstructorKind::Sqlite {
            page = page.section("Required file header", r#"Algraf(features: ["sql"])"#);
        }
        pages.push(page.section("Constructor", d.example));
    }
    for name in [
        "Chart", "Space", "Table", "Glyph", "Scale", "Guide", "Theme", "Layout",
    ] {
        let doc = registry::declaration_doc(name).expect("registered declaration");
        let mut page = Topic::new(
            &format!("language.{}", name.to_lowercase()),
            name,
            doc.description,
        )
        .aliases(&[name])
        .section("Syntax", doc.example);
        for arg in doc.args {
            let default = arg
                .default
                .map(|s| format!(" (default {s})"))
                .unwrap_or_default();
            page = page.section(arg.name, format!("{}{}. {}", arg.value, default, arg.doc));
        }
        if name == "Theme" {
            page = page.section("Built-in themes", registry::THEME_NAMES.join(", "))
                .section("CLI base", "algraf render chart.ag --theme dark selects the base before applying explicit chart and space styles.")
                .words("override inherited colors custom theme");
        }
        if name == "Scale" {
            page = page.section("Scale types", registry::SCALE_TYPE_NAMES.join(", "));
        }
        pages.push(page.links(match name {
            "Space" => "algebra coordinates geometries",
            "Glyph" => "glyphs glyphs.keyed examples.election",
            "Chart" | "Table" => "data examples.scatter",
            "Scale" | "Guide" => "scales",
            _ => "language examples",
        }));
    }
    let mut props = BTreeMap::<&str, Vec<String>>::new();
    for name in registry::geometry_names() {
        let def = registry::geometry(name).unwrap();
        let id = format!("geometries.{}", name.to_lowercase());
        let (words,links)=match name {
            "Point"=>("scatterplot scatter dot bubble individual before after measurements pair geom_point markers","examples.scatter algebra.choice algebra.connection"),
            "Segment"=>("connect before after measurements paired dumbbell line endpoints","algebra.connection"),
            "Arrow"=>("before after measurements pair direction flow vectors slope change arrows","examples.arrows algebra.connection"),
            "Line"=>("trends time series lineplot spaghetti graph geom_line","algebra.grouping examples.groups"),
            "Path"=>("trajectory path connected scatterplot journey ordered trip","algebra.grouping"),
            "Bar"=>("columns stacked group dodge horizontal side by side comparison geom_bar count percent pie","examples.grouped-bars examples.stacked-bars coordinates.polar"),
            "Histogram"=>("distribution frequency histogram overlapping overlay bins bucket counts geom_histogram","examples.astronauts statistics.bin"),
            "Density"=>("distribution probability kernel kde smooth densityplot","statistics.density2d"),
            "Tile"=>("heatmap matrix grid correlation color tiles","examples.heatmap scales.color"),
            "Smooth"=>("trend fit regression linear least squares best loess geom_smooth","statistics.smooth"),
            "Geo"=>("choropleth map countries states county geographic polygon boundary geojson","coordinates.geo examples.election"),
            "Rect"=>("range duration timeline gantt rectangle floating bars","algebra.extent"),
            "Text"|"Label"=>("annotations text labels names values annotate","language.guide"),
            "Interval"|"Ribbon"|"ErrorBar"|"PointRange"=>("range confidence interval uncertainty error bars shade band envelope","algebra.extent examples.intervals examples.summary"),
            "Boxplot"|"Violin"|"Sina"=>("distribution grouped spread quartiles outliers box whisker","examples.boxplot"),
            _=>("","algebra"),
        };
        let mut page = Topic::new(&id, name, registry::geometry_doc(name))
            .aliases(&[name])
            .section("Call", registry::geometry_example(name))
            .words(words)
            .links(links);
        let mut rows = vec![];
        for prop in def.props {
            let mut forms = prop
                .accepts
                .iter()
                .map(form)
                .collect::<Vec<_>>()
                .join(" | ");
            if prop.required {
                forms.push_str(" (required)");
            }
            rows.push(format!("{}  {forms}", prop.name));
            props.entry(prop.name).or_default().push(id.clone());
        }
        if registry::supports_interaction(def.kind) {
            for &key in registry::INTERACTION_PROPS {
                rows.push(format!(
                    "{key}  {}",
                    if key == "tooltip" {
                        "column or list of columns"
                    } else {
                        "column"
                    }
                ));
                props.entry(key).or_default().push(id.clone());
            }
        }
        if !rows.is_empty() {
            page = page
                .section("Properties", rows.join("\n"))
                .links("properties");
        }
        pages.push(page);
    }
    for (name, geoms) in props {
        let mut page = Topic::new(
            &format!("properties.{}", name.to_lowercase()),
            name,
            registry::property_doc(name),
        );
        for id in geoms {
            page.aliases.push(format!("{id}.{}", name.to_lowercase()));
            page.related.push(id);
        }
        pages.push(page);
    }
    for kind in DERIVE_STATS {
        let name = kind.display_name();
        let mut page = Topic::new(
            &format!("statistics.{}", name.to_lowercase()),
            name,
            registry::stat_doc(name),
        )
        .section("Syntax", registry::stat_example(name))
        .links("statistics");
        if registry::geometry(name).is_none() {
            page = page.aliases(&[name]);
        }
        let args = registry::declaration_arg_names(name);
        if let Some(def) = registry::transform(name) {
            if !def.inputs.is_empty() {
                page = page.section(
                    "Inputs in order",
                    def.inputs
                        .iter()
                        .map(|(slot, ty)| format!("{slot}  {}", ty.description()))
                        .collect::<Vec<_>>()
                        .join("\n"),
                );
            }
            for arg in def.args {
                let default = arg
                    .default
                    .map(|v| format!(" (default {v})"))
                    .unwrap_or_default();
                page = page.section(arg.name, format!("{}{default}. {}", arg.value, arg.doc));
            }
        } else if !args.is_empty() {
            page = page.section("Arguments", args.join(", "));
        }
        pages.push(match name {
            "Partition" => page
                .aliases(&["Split", "treemap", "statistics.split"])
                .words("layout algebra hierarchical subdivision proportional area weighted rectangle mosaic treemap marimekko mekko normalized stacked bars slice and dice")
                .section("Split", registry::stat_doc("Split"))
                .section("Split arguments",registry::declaration_arg_docs("Split").iter().map(|a|format!("{}  {}",a.name,a.doc)).collect::<Vec<_>>().join("\n"))
                .section("Allocation", "Supply one or more steps. Weights must be finite and nonnegative with a positive total in each parent. Only zero mass stops a path early. Coincident bounds retain positive allocations.")
                .section("Use the result", "Space((x0 .. x1) * (y0 .. y1), data: cells) { Rect(fill: group) }\nSpace(midx * midy, data: cells) { Text(label: name) }\nRun algraf explain to trace input rows and local fractions. Add --cell cells:2 to select just the second leaf.")
                .links("examples.treemap statistics.distinct algebra.extent geometries.rect"),
            "Summary"=>page.words("average mean median grouped sum reduction error confidence interval aggregate group by").links("examples.summary"),
            "JitterPoints"=>page.words("overplotting scatter noise spread jitter"),
            "Bin" =>page.words("histogram bucket counts frequency").links("geometries.histogram"),
            "Smooth"=>page.words("loess linear trend regression fit"),
            _=>page,
        });
    }
    diagnostics(pages);
}

fn diagnostics(pages: &mut Vec<Topic>) {
    let headings = include_str!(concat!(env!("OUT_DIR"), "/diagnostics.txt"))
        .lines()
        .filter_map(|s| s.split_once(' '))
        .collect::<BTreeMap<_, _>>();
    let mut groups = BTreeMap::new();
    for &diagnostic in algraf_core::all_codes() {
        let code = diagnostic.as_str();
        let title = headings
            .get(code)
            .copied()
            .unwrap_or("Uncatalogued diagnostic");
        let (group,summary,advice,links)=match &code[..3] {
            "E00"=>("syntax","Parsing and source headers","Check the indicated token and the preceding delimiter. Verify spelling, quoting and the feature declaration.","language"),
            "E10"=>("data","Sources and data loading","Check the source path relative to the chart, its format and the inferred types.","data commands.schema"),
            "E11"=>("names","Names, tables and columns","Inspect algraf schema chart.ag --json. Check spelling and the active table. Quote identifiers containing spaces with backticks.","data.types language.table"),
            "E12"=>("marks","Geometries and properties","Look up the exact mark name under geometries. Check required properties and value forms.","geometries properties"),
            "E13"=>("algebra","Dimensions, operands and grouping","Check compatible dimensions and domains. Use (x * y) / key for panels and x * y by key for groups.","algebra algebra.nesting"),
            "E14"|"E15"=>("statistics","Derived tables and statistics","Check the Derive call, its input columns and the order of table dependencies.","statistics"),
            "E16"|"E17"=>("settings","Scales, themes and bindings","Check the accepted options, literal types and mapped columns of the declaration.","language.scale language.theme language.bindings"),
            "E18"|"E19"=>("coordinates","Geography, polar coordinates and formatting","Check the selected coordinate system, projection and argument values.","coordinates.geo coordinates.polar"),
            "E22"=>("glyphs","Glyph selection, sizing and limits","Check that child and host keys agree, placement is defined and viewport sizes are valid.","glyphs.keyed examples.election"),
            "W20"=>("warnings","Warnings about the chart or input","Review affected layers and inspect eligible positions with algraf explain.","commands.explain"),
            "H30"=>("hints","Suggestions for clearer source","Review the suggested change and check the result on the same input.","language"),
            _=>("render","Rendering and resource limits","Inspect the affected layer, its inputs, trained scale and mark count.","commands.render commands.explain"),
        };
        let (advice,links)=match diagnostic {
            algraf_core::codes::E1401=>("Check the indicated row and field. For Partition supply present keys and finite nonnegative weights with a positive finite sum in each parent.","statistics.partition commands.explain"),
            algraf_core::codes::E1201=>("Use a registered geometry or a declared glyph. For a pie, use Bar in a polar Space.","geometries coordinates.polar"),
            algraf_core::codes::E1308=>("Check the key column and operand domains. Both sides of a choice or connection must have compatible dimensions.","algebra.choice algebra.connection algebra.grouping"),
            algraf_core::codes::R0007=>("Check for a missing endpoint or reversed bounds. Choose + if each measurement should survive independently.","laws.missing-pairs algebra.extent verification.complete-pairs"),
            algraf_core::codes::R0008=>("Check nonnegative finite host values and positive child sums in matching units.","scales.area verification.matching-totals"),
            _=>(advice,links),
        };
        let parent = format!("diagnostics.{group}");
        groups.insert(parent.clone(), summary);
        let mut page = Topic::new(&format!("diagnostics.{code}"), code, title)
            .aliases(&[code])
            .section("Check", advice)
            .links(links);
        page.parent = parent;
        pages.push(page);
    }
    for (id, summary) in groups {
        pages.push(Topic::new(&id, summary, summary));
    }
}
