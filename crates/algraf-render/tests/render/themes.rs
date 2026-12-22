//! Theme overrides, defaults and SVG output.

use super::*;

#[test]
fn test_void_theme_has_no_axes() {
    let svg = render_svg(
        "Chart(data: \"p.csv\") { Space(x * y) { Point() } }",
        "x,y\n1,2\n2,3\n",
    );
    let void = {
        let frame = read_csv_str("x,y\n1,2\n2,3\n").unwrap().frame;
        let parsed = parse("Chart(data: \"p.csv\") { Space(x * y) { Point() } }");
        let ir = analyze(&parsed.syntax(), frame.schema()).ir.unwrap();
        render(&ir, &frame, &Theme::void(), None).unwrap().svg
    };
    assert!(svg.contains("algraf-axes"));
    assert!(!void.contains("algraf-axes"));
}

#[test]
fn test_space_local_theme_does_not_leak_to_other_spaces() {
    // Two spaces: the second has a space-local void theme. Only the second
    // panel should have no plot background ink besides what minimal provides.
    let svg = render_svg(
        "Chart(data: \"p.csv\") {\n  Theme(name: \"minimal\")\n  Space(x * y) { Point() }\n  Space(x * y) { Theme(name: \"void\") Point() }\n}",
        "x,y\n1,2\n2,3\n",
    );
    // The chart still draws axes for the first panel.
    assert!(svg.contains("algraf-axes"));
}

#[test]
fn test_custom_theme_overrides_apply_to_svg() {
    let source = "Chart(data: \"p.csv\") {\n  Theme(name: \"minimal\", gridMajor: Line(stroke: \"#dddddd\", strokeWidth: 2), plotBackground: \"#fafafa\")\n  Space(x * y) { Point() }\n}";
    let csv = "x,y\n1,2\n2,3\n3,1\n";
    let frame = read_csv_str(csv).expect("csv").frame;
    let parsed = parse(source);
    let analysis = analyze(&parsed.syntax(), frame.schema());
    let ir = analysis.ir.expect("ir");
    let theme = Theme::from_ir(ir.theme.as_ref().expect("theme"));
    let svg = render(&ir, &frame, &theme, None).expect("render").svg;
    assert!(svg.contains("#fafafa"), "custom plot background applied");
    assert!(
        svg.contains("stroke=\"#dddddd\" stroke-width=\"2\""),
        "custom grid stroke and width applied"
    );
}

#[test]
fn neutral_theme_presets_have_stable_core_values() {
    let gray = Theme::gray();
    assert_eq!(gray.name, "gray");
    assert_eq!(gray.plot_background, "#ebebeb");
    assert_eq!(gray.grid_major.stroke, "#ffffff");
    assert_eq!(gray.legend_text.fill, "#1f1f1f");

    let bw = Theme::bw();
    assert_eq!(bw.name, "bw");
    assert_eq!(bw.panel_background.stroke.as_deref(), Some("#111111"));
    assert_eq!(bw.grid_minor.stroke, "#eeeeee");
    assert_eq!(bw.axis_text.fill, "#111111");

    let linedraw = Theme::linedraw();
    assert_eq!(linedraw.name, "linedraw");
    assert_eq!(linedraw.axis_color, "#000000");
    assert_eq!(linedraw.line_width, 0.8);
    assert_eq!(linedraw.plot_title.fill, "#000000");
}

#[test]
fn structured_theme_overrides_reach_chart_axes_and_legends() {
    let source = r##"Chart(data: "p.csv", title: "Styled") {
  Theme(
    name: "bw",
    plotTitle: Text(size: 22, fill: "#123456"),
    axisText: Text(size: 10, fill: "#654321"),
    legendText: Text(size: 11, fill: "#005500"),
    panelBackground: Rect(fill: "#fafafa", stroke: "#111111", strokeWidth: 1)
  )
  Space(x * y) { Point(fill: g) }
}"##;
    let frame = read_csv_str("x,y,g\n1,2,A\n2,3,B\n").expect("csv").frame;
    let parsed = parse(source);
    let analysis = analyze(&parsed.syntax(), frame.schema());
    let ir = analysis.ir.expect("ir");
    let theme = Theme::from_ir(ir.theme.as_ref().expect("theme"));
    let svg = render(&ir, &frame, &theme, None).expect("render").svg;

    assert!(svg.contains("font-size=\"22\" font-weight=\"600\" fill=\"#123456\""));
    assert!(svg.contains("font-size=\"10\" fill=\"#654321\""));
    assert!(svg.contains("font-size=\"11\" fill=\"#005500\""));
    assert!(svg.contains("fill=\"#fafafa\" stroke=\"#111111\" stroke-width=\"1\""));
}

#[test]
fn theme_line_dash_and_axis_styles_affect_guides() {
    let svg = render_svg(
        "Chart(data: \"d.csv\", width: 400, height: 300) { Space(year * reserves) { Theme(gridMajor: Line(stroke: \"#dddddd\", strokeWidth: 1, dash: \"dashed\"), axisLine: Line(stroke: \"none\", strokeWidth: 0), axisTicks: Line(stroke: \"none\", strokeWidth: 0), axisTickLength: 0) Line(group: country) } }",
        EDITORIAL_CSV,
    );
    assert!(svg.contains("stroke-dasharray=\"4 4\""));
    let axes = svg
        .split_once("algraf-axes")
        .map(|(_, after)| after)
        .unwrap_or(svg.as_str());
    let axes = axes
        .split_once("</g>")
        .map(|(before, _)| before)
        .unwrap_or(axes);
    assert!(
        !axes.contains("<line"),
        "axis line and ticks should be hidden"
    );
    assert!(axes.contains("<text"), "axis text should remain visible");
}

#[test]
fn nested_theme_partial_styles_render_like_explicit_styles() {
    let draw = |theme: &str| {
        let source = format!(r#"{} Space(x * y) {{ Point() }} }}"#, theme);
        let frame = read_csv_str("x,y\n1,2\n2,3\n3,1\n").unwrap().frame;
        let analysis = analyze(&parse(&source).syntax(), frame.schema());
        assert!(
            analysis.diagnostics.is_empty(),
            "{:?}",
            analysis.diagnostics
        );
        let ir = analysis.ir.unwrap();
        let theme = Theme::from_ir(ir.theme.as_ref().unwrap());
        render(&ir, &frame, &theme, None).unwrap().svg
    };
    let layered = draw(
        r##"let base = Theme(plotTitle: Text(size: 31, weight: "bold"), gridMajor: Line(dash: "dashed"), panelBackground: Rect(stroke: "#112233", strokeWidth: 4))
Chart(data: "p.csv", title: "Compiler") { Theme(base: $base, plotTitle: Text(fill: "#cc2255"), gridMajor: Line(stroke: "#cceeff"), panelBackground: Rect(fill: "#ededed"))"##,
    );
    let flat = draw(
        r##"Chart(data: "p.csv", title: "Compiler") { Theme(plotTitle: Text(size: 31, weight: "bold", fill: "#cc2255"), gridMajor: Line(stroke: "#cceeff", dash: "dashed"), panelBackground: Rect(fill: "#ededed", stroke: "#112233", strokeWidth: 4))"##,
    );
    assert!(layered == flat);
    let alias = draw(
        r##"let base = Theme(plotTitle: Text(size: 31), axisText: Text(size: 27), gridMajor: Line(stroke: "#112233"), panelBackground: Rect(fill: "#abcdef"))
Chart(data: "p.csv", title: "Compiler") { Theme(base: $base, titleSize: 22, fontSize: 13, gridColor: "#cccccc", plotBackground: "#ffffff")"##,
    );
    assert!(
        alias
            == draw(
                r##"Chart(data: "p.csv", title: "Compiler") { Theme(titleSize: 22, fontSize: 13, gridColor: "#cccccc", plotBackground: "#ffffff")"##
            )
    );
}
