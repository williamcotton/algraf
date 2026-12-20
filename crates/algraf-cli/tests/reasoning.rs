//! Check the public evidence against actual renderings, including cases in
//! which matching output conceals a difference in the underlying programs.
use serde_json::Value;
use std::io::Write;
use std::process::{Command, Stdio};

const CHOICE: &str = "examples/independent_measurements.ag";
const PAIR: &str = "examples/connected_measurements.ag";
const AREA: &str = "examples/election_area.ag";
const DIAMETER: &str = "examples/election_diameter.ag";

fn run(args: &[&str], input: &str, expected: i32) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_algraf"))
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(expected),
        "{args:?}\n{}\n{}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    String::from_utf8(out.stdout).unwrap()
}
fn report(args: &[&str], expected: i32) -> Value {
    let mut args = args.to_owned();
    args.push("--json");
    serde_json::from_str(&run(&args, "", expected)).unwrap()
}

#[test]
fn complete_svg_equality_does_not_prove_semantic_equivalence() {
    let svg = report(&["compare", CHOICE, PAIR, "--relation", "svg"], 0);
    assert_eq!(svg["status"], "checked");
    for (source, required) in [
        (CHOICE, vec!["before", "day"]),
        (PAIR, vec!["after", "before", "day"]),
    ] {
        let explanation = report(&["explain", source], 0);
        let term = &explanation["spaces"][0]["pointTerms"][0];
        assert_eq!(term["tuple"], serde_json::json!(["day", "before"]));
        assert_eq!(term["guard"], serde_json::json!(required));
    }
    let diff = report(&["compare", CHOICE, PAIR], 1);
    assert_eq!(diff["status"], "refuted");
    assert_eq!(diff["witness"]["leftCount"], 1);
    assert_eq!(diff["witness"]["rightCount"], 0);
    let rows = diff["witness"]["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert!(rows[0]["day"].is_number());
    assert_ne!(rows[0]["before"].is_null(), rows[0]["after"].is_null());
    for relation in ["semantic", "points", "multiplicity"] {
        let counter = report(&["counterexample", CHOICE, PAIR, "--relation", relation], 0);
        assert_eq!(counter["witness"], diff["witness"]);
        assert_eq!(counter["success"], true);
    }
    let same = report(&["counterexample", PAIR, PAIR], 1);
    assert_eq!(same["status"], "proven");
    assert!(same["witness"].is_null());
}

#[test]
fn missing_value_law_agrees_with_svg_on_every_validity_mask() {
    for (row, counts) in [
        ("1,15,12", [6, 6]),
        ("1,15,", [5, 4]),
        ("1,,12", [5, 4]),
        ("1,,", [4, 4]),
        (",15,12", [4, 4]),
    ] {
        let data = format!("day,before,after\n{row}\n2,9,13\n3,18,11\n");
        for (source, count) in [CHOICE, PAIR].iter().zip(counts) {
            let text = run(&["explain", source, "--json", "--data", "-"], &data, 0);
            let result: Value = serde_json::from_str(&text).unwrap();
            assert_eq!(result["spaces"][0]["pointCount"], count);
            let svg = run(&["render", source, "--data", "-"], &data, 0);
            assert_eq!(svg.matches("<circle ").count(), count);
            let prop = if *source == PAIR {
                "complete-pairs"
            } else {
                "complete-observations"
            };
            let check = run(
                &["verify", source, "--data", "-", "--json", "--require", prop],
                &data,
                i32::from(count < 6),
            );
            let result: Value = serde_json::from_str(&check).unwrap();
            if count < 6 {
                assert_eq!(result["witness"]["row"], 1);
            }
        }
    }
}

fn program(expr: &str) -> String {
    format!(
        r#"Chart(data: "examples/paired_measurements.csv", title: "Δ") {{ Space({expr}) {{ Point() }} }}"#
    )
}

#[test]
fn guarded_multisets_retain_duplicates_and_ignore_only_the_requested_structure() {
    let compare = |expr: &str, relation: &str, code| {
        let text = run(
            &["compare", "-", CHOICE, "--json", "--relation", relation],
            &program(expr),
            code,
        );
        serde_json::from_str::<Value>(&text).unwrap()
    };
    for expr in ["day * before + day * after", "day * (after + before)"] {
        assert_eq!(compare(expr, "points", 0)["status"], "proven");
        assert_eq!(compare(expr, "semantic", 1)["status"], "unknown");
    }
    assert_eq!(
        compare("(before + after) * day", "multiplicity", 0)["status"],
        "proven"
    );
    assert_eq!(
        compare("(before + after) * day", "points", 1)["status"],
        "refuted"
    );
    assert_eq!(
        compare("day * (before + after + after)", "points", 1)["witness"]["leftCount"],
        3
    );
    assert_eq!(
        report(&["compare", AREA, AREA, "--relation", "points"], 1)["status"],
        "unknown"
    );
}

#[test]
fn explicit_requirements_are_conjunctive_and_check_the_selected_site() {
    let proof = report(
        &[
            "verify",
            CHOICE,
            "--space",
            "1",
            "--require",
            "dimensions=2",
            "--require",
            "multiplicity=2",
            "--require",
            "independent-observations",
        ],
        0,
    );
    assert_eq!(proof["status"], "proven");
    assert_eq!(proof["checks"].as_array().unwrap().len(), 3);
    let count = report(
        &[
            "verify",
            PAIR,
            "--require",
            "multiplicity=1",
            "--require",
            "point-count=6",
        ],
        0,
    );
    assert_eq!(count["status"], "checked");
    let failure = report(
        &[
            "verify",
            PAIR,
            "--require",
            "complete-pairs",
            "--require",
            "point-count=5",
        ],
        1,
    );
    assert_eq!(failure["witness"]["actual"], 6);
    let unknown = report(
        &[
            "verify",
            CHOICE,
            "--require",
            "category-area",
            "--accept-conditions",
        ],
        1,
    );
    assert_eq!(unknown["status"], "unknown");
    assert_eq!(
        report(
            &["verify", PAIR, "--require", "independent-observations"],
            1
        )["status"],
        "refuted"
    );
}

#[test]
fn majority_reversal_matches_the_compilers_sector_geometry() {
    let diff = report(&["compare", AREA, DIAMETER], 1);
    assert_eq!(diff["witness"]["role"], "glyph size roles");
    for (source, side, fraction) in [(AREA, "left", 0.54), (DIAMETER, "right", 2660. / 5800.)] {
        let explanation = report(&["explain", source], 0);
        let pie = &explanation["spaces"][0]["glyphs"][0];
        assert_eq!(pie["angularMeasure"], "votes");
        if source == AREA {
            assert!(
                (pie["areaPerHostUnit"].as_f64().unwrap() - 81. * std::f64::consts::PI).abs()
                    < 1e-10
            );
        } else {
            assert!(pie["areaPerHostUnit"].is_null());
        }
        let candidate = &pie["shares"][0];
        assert_eq!(candidate["category"], "A");
        assert_eq!(candidate["massFraction"], 0.54);
        assert!((candidate["areaFraction"].as_f64().unwrap() - fraction).abs() < 1e-12);
        assert_eq!(diff["witness"][side]["sharesOnSuppliedData"][0], *candidate);
        // Independently integrate the SVG sectors from the path start,
        // end, center, radius and clockwise sweep, allowing SVG rounding.
        let svg = run(&["render", source], "", 0);
        let mut total = 0.;
        let mut teal = 0.;
        for line in svg.lines().filter(|l| l.contains("<path d=\"M ")) {
            let fields = line.split_ascii_whitespace().collect::<Vec<_>>();
            let n = |i: usize| fields[i].parse::<f64>().unwrap();
            let a = (n(3) - n(14)).atan2(n(2) - n(13));
            let b = (n(11) - n(14)).atan2(n(10) - n(13));
            let area = n(5).powi(2) * (b - a).rem_euclid(std::f64::consts::TAU) / 2.;
            total += area;
            if line.contains("#126a67") {
                teal += area;
            }
        }
        assert!(
            (teal / total - fraction).abs() < 0.00002,
            "{}",
            teal / total
        );
    }
}

#[test]
fn area_law_requires_explicit_premises_and_valid_data() {
    let claim = report(&["verify", AREA, "--require", "category-area"], 1);
    assert_eq!(claim["status"], "conditional");
    assert_eq!(claim["success"], false);
    assert!(!claim["checks"][0]["conditions"]
        .as_array()
        .unwrap()
        .is_empty());
    let accepted = report(&["verify", AREA, "--accept-conditions"], 0);
    assert_eq!(accepted["status"], "conditional");
    assert_eq!(accepted["checks"].as_array().unwrap().len(), 5);
    let violation = report(
        &["counterexample", DIAMETER, "--require", "additive-area"],
        0,
    );
    assert_eq!(
        violation["witness"]["totals"],
        serde_json::json!([30., 70.])
    );
    let bad_units = report(
        &[
            "verify",
            AREA,
            "--require",
            "matching-totals",
            "--unit-factor",
            "2",
        ],
        1,
    );
    assert_eq!(bad_units["status"], "refuted");
    let scaled = report(
        &[
            "verify",
            "examples/city_area_grid.ag",
            "--require",
            "matching-totals",
            "--unit-factor",
            "1000",
        ],
        0,
    );
    assert_eq!(scaled["status"], "checked");
    let saturation = include_str!("../../../examples/election_area.ag")
        .replace("domain: [0, 100]", "domain: [0, 50]");
    let clipped = report(
        &[
            "verify",
            "-e",
            &saturation,
            "--base-dir",
            "examples",
            "--require",
            "unsaturated-scale",
            "--require",
            "category-area",
            "--accept-conditions",
        ],
        1,
    );
    assert_eq!(clipped["witness"]["row"], 2);
    assert_eq!(clipped["checks"][1]["status"], "refuted");
}

#[test]
fn optimizer_preserves_order_comments_source_and_pair_guards() {
    let source = program("(day * before) -> (day * after)");
    let r = report(&["optimize", "-e", &source], 0);
    assert_eq!(r["source"], program("day * (before -> after)"));
    assert_eq!(r["edits"].as_array().unwrap().len(), 1);
    let new = r["source"].as_str().unwrap();
    let edit = &r["edits"][0];
    let pos = |k: &str| edit["span"][k].as_u64().unwrap() as usize;
    assert_eq!(&source[pos("start")..pos("end")], edit["before"]);
    assert_eq!(run(&["optimize", "-e", new], "", 0), new);
    for data in ["1,15,12", "1,,12"] {
        let csv = format!("day,before,after\n{data}\n2,9,13\n3,18,11\n");
        let svg = |s: &str| run(&["render", "-e", s, "--data", "-"], &csv, 0);
        assert_eq!(svg(&source), svg(new));
    }
    for expr in [
        "day * (after + before + before)",
        "((day // retained\n * before))",
    ] {
        let s = program(expr);
        assert_eq!(run(&["optimize", "-e", &s], "", 0), s);
    }
    let s = program("((day * before)) by day by day");
    assert_eq!(
        run(&["optimize", "-e", &s], "", 0),
        program("day * before by day")
    );
}

#[test]
fn usage_errors_do_not_turn_into_proofs() {
    run(&["verify", PAIR, "--require", "made-up"], "", 2);
    run(&["verify", CHOICE, "--space", "0"], "", 2);
    run(&["explain", AREA, "--unit-factor", "NaN"], "", 2);
    run(&["explain", "examples/multi_chart.ag"], "", 2);
    let multi = report(&["explain", "examples/multi_chart.ag", "--chart", "2"], 0);
    assert!(!multi["spaces"].as_array().unwrap().is_empty());
    run(
        &["optimize", "examples/multi_chart.ag", "--chart", "1"],
        "",
        2,
    );
    run(&["compare", PAIR, CHOICE, "--data", "-"], "", 2);
    run(&["optimize", "-e", &program("day * absent")], "", 1);
}

#[test]
fn lowering_preserves_source_dimensions_grouping_and_evaluation_scope() {
    let report = report(&["explain", "examples/astronauts.ag"], 0);
    let space = &report["spaces"][0];
    assert_eq!(space["coordinates"], "cartesian");
    assert_eq!(space["dimensions"], 1);
    assert_eq!(space["multiplicity"], 2);
    let stat = &report["statistics"][0];
    assert_eq!(stat["statistic"], "Bin");
    assert_eq!(stat["scope"], "space");
    assert_eq!(stat["groups"], serde_json::json!(["series"]));
    for (file, property) in [
        ("examples/weekly_groups.ag", "grouped-by=city"),
        ("examples/weekly_facets.ag", "faceted-by=city"),
    ] {
        run(&["verify", file, "--require", property], "", 0);
    }
}

#[test]
fn missing_and_duplicate_key_assignments_cannot_verify_category_mass() {
    for data in [
        "county,x,y,total\nLake,1,1,30\n",
        "county,x,y,total\nLake,1,1,30\nLake,2,1,30\nHill,3,1,70\n",
    ] {
        let result: Value = serde_json::from_str(&run(
            &[
                "counterexample",
                AREA,
                "--require",
                "category-area",
                "--json",
                "--data",
                "-",
            ],
            data,
            0,
        ))
        .unwrap();
        assert_eq!(result["status"], "refuted");
        assert_ne!(result["witness"]["assignments"], 1);
        assert!(result["witness"]["childRow"].is_number());
    }
}

#[test]
fn merging_counties_preserves_each_sector_only_at_a_fixed_area_calibration() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("algraf-merge-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let votes = dir.join("election_votes.csv");
    fs::write(&votes, "county,candidate,votes\nUnion,A,54\nUnion,B,46\n").unwrap();
    for source in [AREA, DIAMETER] {
        let original = report(&["explain", source], 0);
        let merged: Value = serde_json::from_str(&run(
            &[
                "explain",
                source,
                "--json",
                "--base-dir",
                dir.to_str().unwrap(),
                "--data",
                "-",
            ],
            "county,x,y,total\nUnion,2,1,100\n",
            0,
        ))
        .unwrap();
        for i in 0..2 {
            let before = &original["spaces"][0]["glyphs"][0]["shares"][i];
            let after = &merged["spaces"][0]["glyphs"][0]["shares"][i];
            assert_eq!(before["mass"], after["mass"]);
            let delta = (before["area"].as_f64().unwrap() - after["area"].as_f64().unwrap()).abs();
            assert_eq!(delta < 1e-8, source == AREA);
        }
    }
    fs::remove_file(votes).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn inferred_scale_requires_fixing_the_maximum_before_regrouping() {
    let input =
        include_str!("../../../examples/election_area.ag").replace("domain: [0, 100], ", "");
    let r = report(
        &[
            "verify",
            "-e",
            &input,
            "--base-dir",
            "examples",
            "--require",
            "category-area",
        ],
        1,
    );
    assert_eq!(r["status"], "conditional");
    assert!(r["checks"][0]["conditions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c.as_str().unwrap().contains("inferred")));
}
