mod common;
use algraf_render::{DrawOp, DrawRole};
use common::*;

const HOST: &str = "city,x,y,v,n,team,zone,lo,hi\nA,1,2,10,1,U,E,1,10\nB,2,3,40,2,V,E,2,20\n";
const SAMPLES: &str = "city,n,z,part\nA,1,1,P\nA,1,2,Q\nA,1,3,P\nB,2,4,P\nB,3,5,Q\nB,4,6,P\n";
const HIST: &str = r#"Chart(data: "host.csv") {
    Table samples = "samples.csv"
    Glyph hist(data: samples, key: city) {
        Space(n) { Histogram(binWidth: 1, boundary: 0) }
    }
    Space(x * y) { hist(width: 60) }
}"#;

fn occupied(source: &str, hosts: &str, samples: &str) -> Vec<f64> {
    draw_list_with_tables(source, hosts, &[("samples", samples)])
        .ops
        .into_iter()
        .filter_map(|op| match op {
            DrawOp::Rect {
                role: DrawRole::Mark,
                height,
                ..
            } if height > 0. => Some(height),
            _ => None,
        })
        .collect()
}

#[test]
fn generated_bins_follow_the_child_selection_and_share_only_the_grid() {
    let heights = occupied(HIST, HOST, SAMPLES);
    assert_eq!(heights.len(), 4, "{heights:?}");
    assert!((heights[0] - 3. * heights[1]).abs() < 1e-6);
    assert_eq!(
        heights,
        occupied(HIST, &HOST.replace("10,1,", "10,5,"), SAMPLES)
    );
    assert_eq!(heights, occupied(HIST, "city,x,y\nA,1,2\nB,2,3\n", SAMPLES));
    let edited = occupied(HIST, HOST, &SAMPLES.replace("A,1,1", "A,4,1"));
    assert_eq!(edited.len(), 5);
    assert!((edited[0] - 2. * edited[1]).abs() < 1e-6);
    assert!(edited[1..].iter().all(|h| (h - edited[1]).abs() < 1e-6));
    let repeated = "city,x,y\nA,1,2\nA,2,2\nB,3,3\nC,4,4\n";
    assert_eq!(occupied(HIST, repeated, SAMPLES).len(), 5);
    let twice = HIST.replace("hist(width: 60)", "hist(width: 60) hist(width: 60)");
    assert_eq!(occupied(&twice, HOST, SAMPLES).len(), 8);
}

#[test]
fn explicit_count_reference_and_nested_composite_keys() {
    let reference = r#"Chart(data: "host.csv") {
        Table samples = "samples.csv"
        Derive bins from samples = SummaryBin(n, n, by: [city], reducer: "count", binWidth: 1, boundary: 0)
        Glyph hist(data: bins, key: city) {
            Space(bin_start * count) { Rect(xmin: bin_start, xmax: bin_end, ymin: 0, ymax: count) }
        }
        Space(x * y) { hist(width: 60) }
    }"#;
    for samples in [SAMPLES.to_owned(), SAMPLES.replace("A,1,1", "A,4,1")] {
        assert_eq!(
            occupied(reference, HOST, &samples),
            occupied(HIST, HOST, &samples)
        );
    }
    let nested = r#"Chart(data: "host.csv") {
        Table samples = "samples.csv"
        Table groups = "groups.csv"
        Glyph hist(data: samples, key: [city => outer.city, part => part], scales: "local") {
            Space(n) { Histogram(binWidth: 1, boundary: 0) }
        }
        Glyph panel(data: groups, key: city) {
            Space(x * y) { hist(width: 30) }
        }
        Space(x * y) { panel(width: 90) }
    }"#;
    let groups = "city,part,x,y\nA,P,1,2\nB,P,2,3\nB,,3,2\n";
    let samples = format!("{SAMPLES}B,5,7,\n");
    let draw = draw_list_with_tables(nested, HOST, &[("groups", groups), ("samples", &samples)]);
    assert_eq!(
        draw.ops
            .iter()
            .filter(|op| matches!(op,DrawOp::Rect{role:DrawRole::Mark,height,..} if *height>0.))
            .count(),
        3
    );
}

#[test]
fn mixed_layers_expand_at_their_authored_slot() {
    let src = HIST.replace(
        "Space(n) { Histogram(binWidth: 1, boundary: 0) }",
        "Space(n * z) { Point() }",
    );
    let range = "LineRange(ymin: lo, ymax: hi)";
    let segment = "Segment(x: x, y: lo, xend: x, yend: hi)";
    let glyph = "hist(width: 60)";
    let marks = |body: &str| {
        draw_list_with_tables(&src.replace(glyph, body), HOST, &[("samples", SAMPLES)])
            .ops
            .into_iter()
            .filter_map(|op| match op {
                DrawOp::Line {
                    role: DrawRole::Mark,
                    x1,
                    y1,
                    x2,
                    y2,
                    ..
                } => Some(('L', x1, y1, x2, y2)),
                DrawOp::Circle {
                    role: DrawRole::Mark,
                    cx,
                    cy,
                    ..
                } => Some(('C', cx, cy, 0., 0.)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    for body in [
        format!("{range} {glyph}"),
        format!("{glyph} {range}"),
        format!("{glyph} {range} {glyph}"),
    ] {
        let actual = marks(&body);
        assert!(actual.len() >= 8);
        assert_eq!(actual, marks(&body.replace(range, segment)));
    }
    let ordered = marks(&format!("PointRange(ymin: lo, ymax: hi) {glyph} {range}"));
    assert_eq!(
        ordered.iter().map(|m| m.0).collect::<String>(),
        "LLCCCCCCCCLL"
    );
}

#[test]
fn facets_are_placed_inside_each_host_before_coordinate_transforms() {
    for coords in ["", ", coords: \"polar\""] {
        let src = HIST.replace(
            "Space(n) { Histogram(binWidth: 1, boundary: 0) }",
            &format!("Space((n * z) / part{coords}) {{ Point() }}"),
        );
        let draw = draw_list_with_tables(&src, HOST, &[("samples", SAMPLES)]);
        let child = draw
            .interactions
            .plots
            .iter()
            .filter(|p| p.id.contains(":i"))
            .collect::<Vec<_>>();
        assert_eq!(child.len(), 4);
        for pair in child.chunks_exact(2) {
            assert!(pair[0].plot_rect.right() <= pair[1].plot_rect.x);
            assert!(pair[1].plot_rect.right() - pair[0].plot_rect.x <= 60.);
        }
        assert_eq!(
            draw.ops
                .iter()
                .filter(|op| matches!(
                    op,
                    DrawOp::Circle {
                        role: DrawRole::Mark,
                        ..
                    }
                ))
                .count(),
            6
        );
    }
    let polar = r#"Chart(data: "d.csv") { Space((x * y) / team, coords: "polar") { Point() } }"#;
    let draw = draw_list(polar, HOST);
    assert_eq!(draw.interactions.plots.len(), 2);
}

#[test]
fn glyph_diameters_and_legend_radii_use_the_same_scale() {
    for domain in ["[0, 40]", "[0, null]"] {
        let source=HIST.replace("Space(x * y)",&format!("Scale(size: v, domain: {domain}, range: [0, 40], breaks: [10, 40]) Space(x * y)"))
            .replace("width: 60","size: v, padding: 0");
        let draw = draw_list_with_tables(&source, HOST, &[("samples", SAMPLES)]);
        let widths = draw
            .interactions
            .plots
            .iter()
            .filter(|p| p.id.contains(":i"))
            .map(|p| p.plot_rect.width)
            .collect::<Vec<_>>();
        assert_eq!(widths, vec![10., 40.]);
        let radii = draw
            .ops
            .iter()
            .filter_map(|op| match op {
                DrawOp::Circle {
                    role: DrawRole::Legend,
                    r,
                    ..
                } => Some(*r),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(radii, vec![5., 20.]);
    }
}

#[test]
fn ribbon_trains_both_limits_and_numeric_lines_use_the_gradient() {
    let src = r#"Chart(data: "d.csv") { Space(x * lo) {
        Ribbon(ymin: lo, ymax: hi)
        Line(stroke: hi)
    }}"#;
    let draw = draw_list(src, "x,lo,hi\n1,1,100\n2,2,250\n3,1,190\n");
    let colors = draw
        .ops
        .iter()
        .filter_map(|op| match op {
            DrawOp::Line {
                role: DrawRole::Mark,
                stroke,
                ..
            } => Some(stroke),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(colors.len(), 2);
    assert_ne!(colors[0], colors[1]);
    let band = draw
        .ops
        .iter()
        .find_map(|op| match op {
            DrawOp::Path {
                role: DrawRole::Mark,
                d,
                ..
            } => Some(d),
            _ => None,
        })
        .unwrap();
    assert!(!band.contains('-'), "{band}");
}

#[test]
fn missing_cells_are_distinct_from_observed_zeros() {
    use algraf_data::Table;
    use algraf_semantics::ir::{MissingIr, SpaceLayerIr};
    let count = |mark: &str, extra: &str, policy: MissingIr| {
        let frame = algraf_data::read_csv_str(&format!(
            "day,y,g\n1,4,A\n2,4,A\n3,4,A\n1,3,B\n3,3,B\n{extra}"
        ))
        .unwrap()
        .frame;
        let mut ir = algraf_semantics::analyze_source(
            &format!("Chart(data: \"d.csv\") {{ Space(day * y) {{ {mark} }} }}"),
            frame.schema(),
        )
        .ir
        .unwrap();
        let space = &mut ir.spaces[0];
        space.geometries[0].traversal.missing = policy;
        space.layers[0] = SpaceLayerIr::Geometry(space.geometries[0].clone());
        algraf_render::render_draw_list(&ir, &frame, &algraf_render::Theme::minimal(), None)
            .unwrap()
            .draw_list
            .ops
            .iter()
            .filter(|op| {
                matches!(
                    op,
                    DrawOp::Path {
                        role: DrawRole::Mark,
                        ..
                    }
                )
            })
            .count()
    };
    for missing in ["", "2,,B\n"] {
        assert_eq!(count("Line(group: g)", missing, MissingIr::Gap), 3);
        assert_eq!(count("Line(group: g)", missing, MissingIr::Omit), 2);
        assert_eq!(
            count("Area(group: g, layout: \"stack\")", missing, MissingIr::Gap),
            0
        );
        assert_eq!(
            count(
                "Area(group: g, layout: \"stack\")",
                missing,
                MissingIr::Zero
            ),
            2
        );
    }
    assert_eq!(count("Line(group: g)", "2,0,B\n", MissingIr::Gap), 2);
}

const WEATHER:&str="day,team,zone,lo,hi,series\n1,A,X,1,20,s\n2,A,X,2,30,s\n1,B,X,3,25,s\n2,B,X,4,35,s\n1,C,Y,5,22,t\n2,C,Y,6,24,t\n1,D,Y,7,30,t\n2,D,Y,8,36,t\n";
fn structural(body: &str) -> algraf_render::DrawList {
    let src = format!("Algraf(version: \"1.0\")\nChart(data: \"weather.csv\") {{ Space({body} }}");
    let fmt = algraf_syntax::format(&src);
    assert_eq!(fmt, algraf_syntax::format(&fmt));
    draw_list(&src, WEATHER)
}
#[test]
fn tagged_alternatives_keep_rows_duplicates_and_real_series() {
    for (expr, count) in [
        ("day * (lo + hi)", 16),
        ("day * (lo + lo)", 16),
        ("(day + hi) * (lo + hi)", 32),
        ("day * lo + hi * lo", 16),
    ] {
        let d = structural(&format!(
            "{expr}) {{ Point(fill: __series, tooltip: [series, __series]) }}"
        ));
        assert_eq!(
            d.ops
                .iter()
                .filter(|op| matches!(
                    op,
                    DrawOp::Circle {
                        role: DrawRole::Mark,
                        ..
                    }
                ))
                .count(),
            count
        );
    }
}
#[test]
fn structural_series_ignore_restyling_and_refine_per_panel() {
    for stroke in ["team", "\"red\""] {
        let d=structural(&format!("((day * (lo + hi)) by team) / zone, orderBy: [day], missing: \"gap\") {{ Line(stroke: {stroke}) }}"));
        assert_eq!(d.interactions.plots.len(), 2);
        assert_eq!(
            d.ops
                .iter()
                .filter(|op| matches!(
                    op,
                    DrawOp::Path {
                        role: DrawRole::Mark,
                        ..
                    }
                ))
                .count(),
            8
        );
    }
    let d = structural("lo / zone) { Histogram(binWidth: 1) }");
    assert_eq!(d.interactions.plots.len(), 2);
}

#[test]
fn intervals_connections_and_endpoint_validation() {
    let d = structural("day * lo .. hi) { Interval() }");
    let lines = |draw: &algraf_render::DrawList| {
        draw.ops
            .iter()
            .filter(|op| {
                matches!(
                    op,
                    DrawOp::Line {
                        role: DrawRole::Mark,
                        ..
                    }
                )
            })
            .count()
    };
    assert_eq!(lines(&d), 8);
    let dumbbell = structural("team * (lo -> hi)) { Segment() Point() }");
    assert_eq!(lines(&dumbbell), 8);
    assert_eq!(
        dumbbell
            .ops
            .iter()
            .filter(|op| matches!(
                op,
                DrawOp::Circle {
                    role: DrawRole::Mark,
                    ..
                }
            ))
            .count(),
        16
    );
    assert_eq!(lines(&structural("day * lo -> lo * hi) { Arrow() }")), 24);
    assert_eq!(lines(&structural("day * lo -> day * lo) { Arrow() }")), 8);
    assert_eq!(
        lines(&structural(
            "day * lo -> lo * hi, projection: \"equirectangular\") { Arrow() }"
        )),
        24
    );
    let source =
        r#"Algraf(version: "1.0") Chart(data: "d.csv") { Space(day * lo .. hi) { Interval() } }"#;
    let result = render_result_with_tables(source, "day,lo,hi\n1,8,2\n2,1,9\n3,,10\n4,0,0\n", &[]);
    assert_eq!(
        result
            .diagnostics
            .iter()
            .filter(|d| d.code == "R0007" && d.message.contains("2 "))
            .count(),
        1
    );
    for (expr, csv) in [
        (
            "(start .. end) * task",
            "start,end,task\n2020-01-01,2020-01-04,Build\n",
        ),
        ("0..x * lo..hi", "x,lo,hi\n1,1,10\n"),
    ] {
        let d = draw_list(
            &source
                .replace("day * lo .. hi", expr)
                .replace("Interval()", "Rect()"),
            csv,
        );
        assert!(d.ops.iter().any(|op| matches!(
            op,
            DrawOp::Rect {
                role: DrawRole::Mark,
                ..
            }
        )));
    }
}

#[test]
fn area_sizing_is_proportional_and_padding_cannot_change_the_disk() {
    let source = r#"Algraf(version: "1.0")
    Chart(data: "h.csv") {
        Table counts = "c.csv"
        Scale(area: v, domain: [0, 40], range: [0, 20], breaks: [10, 40])
        Glyph pie(data: counts, key: city) {
            Space(n, coords: "polar", theta: "y") { Bar(fill: part, layout: "fill") }
        }
        Space(x * y) { pie(area: v, padding: 3, clip: "circle") }
    }"#;
    let hosts = "city,x,y,v\nA,1,1,10\nB,2,2,40\nA,3,1,0\nB,4,2,-2\nB,5,2,\n";
    let tables = [("counts", "city,n,part\nA,5,L\nA,5,R\nB,5,L\nB,35,R\n")];
    for src in [
        source.to_owned(),
        source.replace("padding: 3", "padding: 0"),
        source.replace("x * y", "x * y, projection: \"equirectangular\""),
    ] {
        let draw = draw_list_with_tables(&src, hosts, &tables);
        let diameters = draw
            .interactions
            .plots
            .iter()
            .filter(|p| p.id.contains(":i"))
            .map(|p| p.plot_rect.width)
            .collect::<Vec<_>>();
        assert_eq!(diameters, vec![20., 40.]);
        let radii = draw
            .ops
            .iter()
            .filter_map(|op| {
                if let DrawOp::Circle {
                    role: DrawRole::Legend,
                    r,
                    ..
                } = op
                {
                    Some(*r)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        assert_eq!(radii, vec![10., 20.]);
        let wedges = draw
            .ops
            .iter()
            .filter_map(|op| {
                if let DrawOp::Path {
                    role: DrawRole::Mark,
                    d,
                    ..
                } = op
                {
                    Some(d)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        assert_eq!(wedges.len(), 4);
        assert_eq!(radii[0].powi(2) * 5. / 10., radii[1].powi(2) * 5. / 40.);
        let result = render_result_with_tables(&src, hosts, &tables);
        assert!(result.diagnostics.iter().any(|d| d.code == "R0008"));
    }
}

#[test]
fn moving_city_pies_preserves_angles_and_count_areas() {
    let grid = include_str!("../../../examples/city_area_grid.ag");
    let projected = grid
        .replace(
            "Space(x * y)",
            "Space(long * lat, projection: \"albers_usa\")",
        )
        .replace("Scale(axis: x, domain: [0.5, 4.5])", "")
        .replace("Scale(axis: y, domain: [0.4, 2.6])", "");
    let mix = include_str!("../../../examples/city_population_mix.csv");
    for (source, hosts) in [
        (grid, include_str!("../../../examples/city_grid.csv")),
        (
            projected.as_str(),
            include_str!("../../../examples/inset_cities.csv"),
        ),
    ] {
        let draw = draw_list_with_tables(source, hosts, &[("city_mix", mix)]);
        let mut sectors = draw.ops.iter().filter_map(|op| {
            let DrawOp::Path {
                role: DrawRole::Mark,
                d,
                ..
            } = op
            else {
                return None;
            };
            // M start A rx ry rotation large sweep end L center Z
            let numbers = d
                .split_whitespace()
                .filter_map(|s| s.parse::<f64>().ok())
                .collect::<Vec<_>>();
            let [x, y, radius, _, _, _, _, x2, y2, cx, cy] = numbers[..] else {
                panic!("{d}")
            };
            let angle = ((y2 - cy).atan2(x2 - cx) - (y - cy).atan2(x - cx))
                .to_degrees()
                .rem_euclid(360.);
            Some((angle, radius * radius * angle / 360.))
        });
        assert_eq!(hosts.lines().skip(1).count(), 8);
        for host in hosts.lines().skip(1) {
            let city = host.split(',').next().unwrap();
            let mut degrees = 0.;
            let mut slices = 0;
            for row in mix
                .lines()
                .skip(1)
                .filter(|s| s.split(',').next() == Some(city))
            {
                let count = row.rsplit(',').next().unwrap().parse::<f64>().unwrap();
                let (angle, area_over_pi) = sectors.next().unwrap();
                // Child counts are thousands. Both Seattle and Miami have 90 in the last slice.
                assert!((area_over_pi - 625. * count / 8400.).abs() < 0.05, "{row}");
                if row == "Chicago,25-64,1500" {
                    assert!((angle - 200.).abs() < 0.02);
                }
                degrees += angle;
                slices += 1;
            }
            assert_eq!(slices, 3);
            assert!((degrees - 360.).abs() < 0.02);
        }
        assert!(sectors.next().is_none());
    }
}

#[test]
fn generated_statistics_keep_all_structural_keys_and_repeated_arms() {
    let rows = "day,team,zone,lo,hi,series\n1,A,X,1,20,s\n2,A,X,2,30,s\n1,B,X,3,25,s\n2,B,X,4,35,s\n1,A,Y,5,22,t\n2,A,Y,6,24,t\n1,B,Y,7,30,t\n2,B,Y,8,36,t\n";
    for (expr, expected) in [
        ("lo by team by zone", 4),
        ("lo + lo", 2),
        ("lo + lo by team by zone", 8),
    ] {
        let src = format!(
            r#"Algraf(version: "1.0") Chart(data: "weather.csv") {{ Space({expr}) {{ Histogram(binWidth: 10, boundary: 0) }} }}"#
        );
        let d = draw_list(&src, rows);
        let heights = d
            .ops
            .iter()
            .filter_map(|op| match op {
                DrawOp::Rect {
                    role: DrawRole::Mark,
                    height,
                    ..
                } if *height > 0. => Some(*height),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(heights.len(), expected, "{expr} {heights:?}");
        assert!(heights.iter().all(|h| (h - heights[0]).abs() < 1e-6));
    }
    for mark in ["Density()", "FreqPoly(binWidth: 1)"] {
        let src = format!(
            r#"Algraf(version: "1.0") Chart(data: "weather.csv") {{ Space(lo + hi by team) {{ {mark} }} }}"#
        );
        let d = draw_list(&src, rows);
        let paths = d
            .ops
            .iter()
            .filter(|op| {
                matches!(
                    op,
                    DrawOp::Path {
                        role: DrawRole::Mark,
                        ..
                    }
                )
            })
            .count();
        assert_eq!(paths, 4, "{mark}");
    }
}

#[test]
fn legacy_glyphs_named_like_structural_marks_keep_their_meaning() {
    for name in ["Arrow", "Interval"] {
        let src = HIST.replace("hist", name);
        assert_eq!(occupied(&src, HOST, SAMPLES), occupied(HIST, HOST, SAMPLES));
    }
}
