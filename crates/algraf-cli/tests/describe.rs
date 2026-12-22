use algraf_editor_services::describe::describe;
use algraf_semantics::{discovery, registry};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

struct Project(PathBuf);
impl Project {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("algraf-discovery-{name}-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
    fn run(&self, args: &[&str], status: i32) -> String {
        let r = Command::new(env!("CARGO_BIN_EXE_algraf"))
            .args(args)
            .current_dir(&self.0)
            .output()
            .unwrap();
        assert_eq!(
            r.status.code(),
            Some(status),
            "{args:?}\n{}\n{}",
            String::from_utf8_lossy(&r.stderr),
            String::from_utf8_lossy(&r.stdout)
        );
        String::from_utf8(r.stdout).unwrap()
    }
    fn json(&self, args: &[&str], status: i32) -> Value {
        let mut args = args.to_vec();
        args.push("--json");
        serde_json::from_str(&self.run(&args, status)).unwrap()
    }
}
impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn progressive_disclosure_and_direct_lookup() {
    let p = Project::new("index");
    let index = p.run(&["describe"], 0);
    assert!(index.contains("algebra") && index.contains("Reasoning") && index.len() < 1800);
    let root = p.json(&["describe"], 0);
    assert_eq!(root["kind"], "index");
    assert_eq!(root["version"], env!("CARGO_PKG_VERSION"));
    let algebra = p.json(&["describe", "algebra"], 0);
    assert_eq!(algebra["items"].as_array().unwrap().len(), 6);
    let choice = p.run(&["describe", "algebra.choice"], 0);
    assert!(
        choice.contains("A + B")
            && choice.contains("m(A)")
            && choice.contains("algebra.connection")
    );
    for (alias, key) in [
        ("+", "algebra.choice"),
        ("->", "algebra.connection"),
        ("Point", "geometries.point"),
        ("geometries.point.fill", "properties.fill"),
        ("Pie", "coordinates.polar"),
        ("Partition", "statistics.partition"),
        ("Split", "statistics.partition"),
        ("e1101", "diagnostics.E1101"),
        ("algebra.GROUPING", "algebra.grouping"),
    ] {
        assert_eq!(p.json(&["describe", alias], 0)["topic"]["id"], key);
    }
    assert!(p.run(&["describe", "E1101"], 0).contains("schema"));
}

#[test]
fn intent_search_is_stable_and_bounded() {
    let p = Project::new("search");
    for (query,expected) in [
        ("pie charts on a map","glyphs glyphs.keyed coordinates.geo coordinates.polar scales.area examples.election laws.category-area"),
        ("before and after measurements","algebra.choice algebra.connection geometries.point geometries.segment geometries.arrow"),
        ("side by side bars","examples.grouped-bars algebra.nesting geometries.bar"),
        ("scatter plot","geometries.point examples.scatter"),
        ("time series","geometries.line examples.groups"),
        ("unknown column","diagnostics.E1101"),
        ("treemap with proportional area","statistics.partition examples.treemap"),
    ] {
        let args=["describe","--search",query];
        let j=p.json(&args,0);
        assert_eq!(j,p.json(&args,0));
        let items=j["items"].as_array().unwrap();
        assert!(items.len()<=10);
        for key in expected.split_whitespace(){
            assert!(items.iter().any(|i|i["id"]==key),"{query:?} missed {key}: {items:?}");
        }
    }
    let limited = p.json(
        &[
            "describe",
            "--limit",
            "1",
            "--search",
            "pie charts on a map",
        ],
        0,
    );
    assert_eq!(limited["items"].as_array().unwrap().len(), 1);
    assert_eq!(limited["items"][0]["id"], "examples.election");
    assert!(limited["total"].as_u64().unwrap() > 1);
    let miss = p.json(&["describe", "--search", "quuxxyzzy"], 1);
    assert_eq!(miss["total"], 0);
    let suggestion = p.json(&["describe", "algebra.choce"], 2);
    assert_eq!(suggestion["items"][0]["id"], "algebra.choice");
    for args in [
        &["describe", "algebra", "--search", "low"][..],
        &["describe", "--limit", "2"],
        &["describe", "--search", "   "],
        &["describe", "--search", "day", "--limit", "0"],
        &["describe", "--search", "a", "--limit", "51"],
        &["describe", "language", "--write", "demo"],
    ] {
        p.run(args, 2);
    }
    assert!(!p.0.join("demo").exists());
}

#[test]
fn discovery_tracks_the_compiler() {
    for name in registry::geometry_names() {
        let page = describe(Some(&format!("geometries.{name}")), None, None)
            .topic
            .unwrap();
        assert_eq!(page.item.summary, registry::geometry_doc(name));
        for prop in registry::geometry(name).unwrap().props {
            assert!(page.sections.iter().any(|(_, s)| s
                .lines()
                .any(|l| l.split_whitespace().next() == Some(prop.name))));
            assert!(
                describe(Some(&format!("properties.{}", prop.name)), None, None)
                    .topic
                    .is_some()
            );
        }
    }
    for &(name, arg, _) in discovery::REQUIREMENTS {
        let prop = format!(
            "{name}{}",
            match arg {
                "=N" => "=2",
                "=FIELD" => "=city",
                _ => "",
            }
        );
        assert!(prop.parse::<algraf_reason::Requirement>().is_ok());
        assert!(describe(Some(&format!("verification.{name}")), None, None)
            .topic
            .is_some());
    }
}

#[test]
fn every_example_can_check_and_render_outside_the_checkout() {
    let p = Project::new("examples");
    let examples = p.json(&["describe", "examples"], 0);
    let items = examples["items"].as_array().unwrap();
    assert!(items.len() >= 18);
    for entry in items {
        let id = entry["id"].as_str().unwrap();
        let detail = p.json(&["describe", id], 0);
        let bundle = &detail["topic"]["example"];
        let file = bundle["filename"].as_str().unwrap();
        let path = format!("{id}/{file}");
        assert!(!p.0.join(id).exists());
        p.run(&["describe", id, "--write", id], 0);
        assert_eq!(
            fs::read_to_string(p.0.join(&path)).unwrap(),
            bundle["source"]
        );
        for (key, data) in bundle["files"].as_object().unwrap() {
            assert_eq!(Path::new(key).components().count(), 1);
            assert_eq!(fs::read_to_string(p.0.join(id).join(key)).unwrap(), *data);
        }
        p.run(&["check", &path], 0);
        assert!(p.run(&["render", &path], 0).contains("<svg"));
        if id == "examples.election" {
            let j = p.json(&["verify", &path, "--require", "category-area"], 1);
            assert_eq!(j["status"], "conditional");
        }
        if id != "examples.scatter" {
            continue;
        }
        fs::write(p.0.join(&path), "my edits").unwrap();
        p.run(&["describe", id, "--write", id], 2);
        assert_eq!(fs::read_to_string(p.0.join(&path)).unwrap(), "my edits");
    }
    let witness = p.json(
        &[
            "counterexample",
            "examples.independent/independent_measurements.ag",
            "examples.connected/connected_measurements.ag",
        ],
        0,
    );
    assert_eq!(witness["witness"]["leftCount"], 1);
    assert_eq!(witness["witness"]["rightCount"], 0);
}

#[test]
fn skill_only_install_is_small_idempotent_and_preserves_edits() {
    let p = Project::new("skill");
    let args = ["init", "--skill", "project"];
    p.run(&args, 0);
    let dir = p.0.join("project");
    assert!(!dir.join("ALGRAF_LANG.md").exists() && !dir.join("AGENTS.md").exists());
    let file = dir.join(".agents/skills/algraf/SKILL.md");
    let content = fs::read_to_string(&file).unwrap();
    assert!(
        content.starts_with("---\nname: algraf\n")
            && content.contains("algraf describe --search")
            && content.len() <= 3072
    );
    assert!(p.run(&args, 0).contains("unchanged"));
    p.run(&["init", "--skill", "--codex", "project"], 0);
    assert!(dir.join("ALGRAF_LANG.md").exists() && dir.join("AGENTS.md").exists());
    fs::write(&file, "my custom skill").unwrap();
    p.run(&args, 2);
    assert_eq!(fs::read_to_string(file).unwrap(), "my custom skill");
}

// Registry examples are intentionally fragments. Supply the typed context
// they require, then run the actual parser and analyzer for every example.
#[test]
fn documented_call_fragments_typecheck_in_context() {
    use algraf_data::{ColumnDef, DataType};
    let mut schema = Vec::new();
    for (names, dtype) in [
        ("x y x0 y0 x1 y1 xend yend x_min x_max y_min y_max low high mid value outcome score mass angle length latency_ms residual day noon before after minimum maximum sales votes total share", DataType::Float),
        ("name species island group series city logo region product category county candidate", DataType::String),
        ("geom point_geom", DataType::Geometry),
    ] {
        for name in names.split_whitespace() {
            schema.push(ColumnDef {
                name: name.into(),
                dtype,
                nullable: false,
                examples: vec![],
            });
        }
    }
    let tables = [("regions".into(), schema.clone())].into();
    let mut errors = vec![];
    let mut typecheck = |header: &str, fragment: String| {
        let src = format!("{header}\nChart(data: input) {{ {fragment} }}");
        let ast = algraf_syntax::parse(&src);
        let analysis = algraf_semantics::analyze_with_tables(&ast.syntax(), &schema, &tables);
        if let Some(chart) = &analysis.ir {
            for table in &chart.derived_tables {
                assert!(table.stat.is_consistent(), "{fragment}");
                if let Some(name) = fragment
                    .split(" = ")
                    .nth(1)
                    .and_then(|rhs| rhs.split('(').next())
                {
                    if let Some(kind) = discovery::derive_stat(name) {
                        assert_eq!(table.stat.kind(), kind, "{fragment}");
                    }
                }
            }
        }
        for diag in ast.diagnostics().iter().chain(&analysis.diagnostics) {
            if diag.severity == algraf_core::Severity::Error {
                errors.push(format!("{fragment} → {}", diag.message));
            }
        }
    };
    for d in algraf_syntax::source::SOURCE_CONSTRUCTORS {
        let page = describe(Some(d.name), None, None).topic.unwrap();
        let header = page
            .sections
            .iter()
            .find(|(key, _)| key == "Required file header")
            .map_or("", |(_, text)| text.as_str());
        typecheck(
            header,
            format!("Table regions = {} Space(x * y) {{ Point() }}", d.example),
        );
    }
    let mut check = |fragment| typecheck("", fragment);
    for name in registry::geometry_names() {
        let frame = match name {
            "Histogram" | "FreqPoly" | "Density" => "x",
            "Bar" | "Boxplot" | "Violin" | "Sina" => "group * y",
            "Arrow" => "x * (low -> high)",
            "Interval" => "x * (low .. high)",
            "Geo" | "Graticule" => "geom, projection: \"mercator\"",
            "Tile" => "group * city",
            _ => "x * y",
        };
        check(format!(
            "Space({frame}) {{ {} }}",
            registry::geometry_example(name)
        ));
    }
    for stat in discovery::DERIVE_STATS {
        let extra = if stat.display_name() == "SpatialJoin" {
            "Table regions = GeoJson(\"regions.geojson\")"
        } else {
            ""
        };
        check(format!(
            "{extra} {} Space(x * y) {{ Point() }}",
            registry::stat_example(stat.display_name())
        ));
    }
    for op in discovery::OPERATORS {
        let topic = describe(Some(op.topic), None, None).topic.unwrap();
        check(
            topic
                .sections
                .iter()
                .find(|(key, _)| key == "Example")
                .unwrap()
                .1
                .clone(),
        );
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn incomplete_examples_cannot_pass_the_documentation_checks() {
    let schema = algraf_data::read_csv_str("x,y\n1,2\n").unwrap().frame;
    use algraf_data::Table;
    for name in discovery::DERIVE_STATS.iter().map(|s| s.display_name()) {
        let source =
            format!("Chart(data: input) {{ Derive bad = {name}() Space(x * y) {{ Point() }} }}");
        let analysis = algraf_semantics::analyze_source(&source, schema.schema());
        assert!(
            analysis
                .diagnostics
                .iter()
                .any(|d| d.severity == algraf_core::Severity::Error
                    && d.span.start >= source.find(name).unwrap()
                    && d.span.end <= source.len()),
            "{name}: {:?}",
            analysis.diagnostics
        );
    }
}

#[test]
fn contributor_guidance_uses_the_shared_checklist() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let guide = std::fs::read_to_string(root.join("AGENTS.md")).unwrap();
    let client = std::fs::read_to_string(root.join("CLAUDE.md")).unwrap();
    assert!(guide.contains("### Changing a transform"));
    assert!(client.lines().any(|line| line == "@AGENTS.md"));
}
