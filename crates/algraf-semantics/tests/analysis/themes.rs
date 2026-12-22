//! Theme binding, inheritance and validation.

use super::*;

#[test]
fn test_theme_name_is_validated() {
    assert!(has(
        "Chart(data: \"p.csv\") {\n  Theme(name: \"neon\")\n  Space(flipper_length * body_mass) { Point() }\n}",
        "E1204"
    ));
    clean("Chart(data: \"p.csv\") {\n  Theme(name: \"light\")\n  Space(flipper_length * body_mass) { Point() }\n}");
}

#[test]
fn test_space_local_theme_is_recorded() {
    let analysis = analyze_source(
        "Chart(data: \"p.csv\") {\n  Theme(name: \"minimal\")\n  Space(flipper_length * body_mass) {\n    Theme(name: \"void\")\n    Point()\n  }\n}",
        &schema(),
    );
    assert!(
        analysis.diagnostics.is_empty(),
        "{:?}",
        analysis.diagnostics
    );
    let ir = analysis.ir.expect("ir");
    assert_eq!(ir.theme.as_ref().unwrap().base.as_deref(), Some("minimal"));
    assert_eq!(
        ir.spaces[0].theme.as_ref().unwrap().base.as_deref(),
        Some("void")
    );
}

#[test]
fn test_theme_overrides_are_recorded() {
    let analysis = analyze_source(
        "Chart(data: \"p.csv\") {\n  Theme(name: \"minimal\", axisText: Text(size: 12, fill: \"#333333\"), axisTitle: Text(size: 13), axisLine: Line(stroke: \"none\", strokeWidth: 0), axisTicks: Line(stroke: \"#bbbbbb\", strokeWidth: 0.5), axisTickLength: 0, legendTitle: Text(fill: \"#111111\"), gridMajor: Line(stroke: \"#dddddd\", strokeWidth: 1, dash: \"dashed\"), gridMinor: Line(stroke: \"#eeeeee\", strokeWidth: 0.5), panelBackground: Rect(fill: \"#fafafa\"), legendPosition: \"bottom\", legendSpacing: 24)\n  Space(flipper_length * body_mass) { Point() }\n}",
        &schema(),
    );
    assert!(
        analysis.diagnostics.is_empty(),
        "{:?}",
        analysis.diagnostics
    );
    let theme = analysis.ir.expect("ir").theme.expect("theme");
    assert_eq!(theme.base.as_deref(), Some("minimal"));
    assert_eq!(theme.overrides.font_size, Some(12.0));
    assert_eq!(theme.overrides.text_color.as_deref(), Some("#333333"));
    assert_eq!(
        theme
            .overrides
            .axis_text
            .as_ref()
            .and_then(|text| text.fill.as_deref()),
        Some("#333333")
    );
    assert_eq!(
        theme
            .overrides
            .axis_title
            .as_ref()
            .and_then(|text| text.size),
        Some(13.0)
    );
    assert_eq!(
        theme
            .overrides
            .legend_title
            .as_ref()
            .and_then(|text| text.fill.as_deref()),
        Some("#111111")
    );
    assert_eq!(theme.overrides.grid_major_color.as_deref(), Some("#dddddd"));
    assert_eq!(theme.overrides.grid_major_width, Some(1.0));
    assert_eq!(
        theme
            .overrides
            .grid_major
            .as_ref()
            .and_then(|line| line.dash.as_deref()),
        Some("dashed")
    );
    assert_eq!(
        theme
            .overrides
            .axis_line
            .as_ref()
            .and_then(|line| line.stroke.as_deref()),
        Some("none")
    );
    assert_eq!(theme.overrides.axis_tick_length, Some(0.0));
    assert_eq!(theme.overrides.plot_background.as_deref(), Some("#fafafa"));
    assert_eq!(
        theme
            .overrides
            .grid_minor
            .as_ref()
            .and_then(|line| line.stroke_width),
        Some(0.5)
    );
    assert_eq!(
        theme.overrides.legend_position.map(|pos| pos.as_str()),
        Some("bottom")
    );
    assert_eq!(theme.overrides.legend_spacing, Some(24.0));
}

fn representative_theme_override_value(key: &str) -> &'static str {
    match key {
        "axisText" | "axisTitle" | "plotTitle" | "plotSubtitle" | "plotCaption" | "plotSource"
        | "stripText" | "legendTitle" | "legendText" => {
            "Text(size: 12, fill: \"#333333\", fontFamily: \"system-ui\")"
        }
        "axisLine" | "axisTicks" | "gridMajor" | "gridMinor" => {
            "Line(stroke: \"#dddddd\", strokeWidth: 1, dash: \"dashed\")"
        }
        "panelBackground" => "Rect(fill: \"#ffffff\", stroke: \"#111111\", strokeWidth: 1)",
        "legendPosition" => "\"bottom\"",
        "axisYPosition" => "\"right\"",
        "axisXPosition" => "\"top\"",
        "fontFamily" => "\"system-ui\"",
        "grid" | "gridX" | "gridY" | "axes" => "true",
        "background" | "plotBackground" | "axisColor" | "gridColor" | "textColor" => "\"#ffffff\"",
        "axisTickLength" | "legendSpacing" | "fontSize" | "titleSize" | "pointSize"
        | "lineWidth" => "12",
        other => panic!("missing representative Theme override value for {other}"),
    }
}

#[test]
fn test_every_registry_theme_override_key_is_accepted() {
    for key in registry::THEME_OVERRIDE_KEYS {
        let source = format!(
            "Chart(data: \"p.csv\") {{\n  Theme({key}: {})\n  Space(value) {{ Point() }}\n}}",
            representative_theme_override_value(key)
        );
        let analysis = analyze_source(&source, &schema());
        assert!(
            analysis.diagnostics.is_empty(),
            "{key} produced diagnostics: {:?}",
            analysis.diagnostics
        );
    }
}

#[test]
fn test_theme_unknown_property_is_reported() {
    assert!(has(
        "Chart(data: \"p.csv\") {\n  Theme(axisColour: \"#333\")\n  Space(value) { Point() }\n}",
        "E1704",
    ));
}

#[test]
fn test_theme_unknown_property_suggests_closest_registry_key() {
    let analysis = analyze_source(
        "Chart(data: \"p.csv\") {\n  Theme(axisColour: \"#333\")\n  Space(value) { Point() }\n}",
        &schema(),
    );
    let diag = analysis
        .diagnostics
        .iter()
        .find(|diag| diag.code == "E1704")
        .expect("E1704 diagnostic");
    assert_eq!(diag.help.as_deref(), Some("did you mean `axisColor`?"));
}

#[test]
fn test_theme_property_type_mismatch_is_reported() {
    assert!(has(
        "Chart(data: \"p.csv\") {\n  Theme(fontSize: \"big\")\n  Space(value) { Point() }\n}",
        "E1705",
    ));
}

#[test]
fn test_theme_grouped_override_wrong_shape_is_reported() {
    assert!(has(
        "Chart(data: \"p.csv\") {\n  Theme(gridMajor: 5)\n  Space(value) { Point() }\n}",
        "E1705",
    ));
}

#[test]
fn test_theme_invalid_legend_position_is_reported() {
    assert!(has(
        "Chart(data: \"p.csv\") {\n  Theme(legendPosition: \"inside\")\n  Space(value) { Point() }\n}",
        "E1705",
    ));
}

#[test]
fn test_theme_text_typography_is_recorded() {
    let analysis = analyze_source(
        "Chart(data: \"p.csv\") {\n  Theme(name: \"minimal\", plotTitle: Text(weight: \"bold\", style: \"italic\", align: \"center\"), plotCaption: Text(align: \"left\"), axisTitle: Text(weight: 700, hidden: true))\n  Space(flipper_length * body_mass) { Point() }\n}",
        &schema(),
    );
    assert!(
        analysis.diagnostics.is_empty(),
        "{:?}",
        analysis.diagnostics
    );
    let theme = analysis.ir.expect("ir").theme.expect("theme");
    let title = theme.overrides.plot_title.as_ref().expect("plotTitle");
    assert_eq!(title.weight, Some(FontWeightIr::Bold));
    assert_eq!(title.style, Some(FontStyleIr::Italic));
    assert_eq!(title.align, Some(TextAlignIr::Center));
    assert_eq!(
        theme.overrides.plot_caption.as_ref().and_then(|t| t.align),
        Some(TextAlignIr::Left)
    );
    let axis_title = theme.overrides.axis_title.as_ref().expect("axisTitle");
    assert_eq!(axis_title.weight, Some(FontWeightIr::Numeric(700)));
    assert_eq!(axis_title.hidden, Some(true));
}

#[test]
fn test_theme_align_synonyms_map_to_canonical() {
    let analysis = analyze_source(
        "Chart(data: \"p.csv\") {\n  Theme(name: \"minimal\", plotTitle: Text(align: \"end\"), plotSubtitle: Text(align: \"middle\"))\n  Space(flipper_length * body_mass) { Point() }\n}",
        &schema(),
    );
    assert!(
        analysis.diagnostics.is_empty(),
        "{:?}",
        analysis.diagnostics
    );
    let theme = analysis.ir.expect("ir").theme.expect("theme");
    assert_eq!(
        theme.overrides.plot_title.as_ref().and_then(|t| t.align),
        Some(TextAlignIr::Right)
    );
    assert_eq!(
        theme.overrides.plot_subtitle.as_ref().and_then(|t| t.align),
        Some(TextAlignIr::Center)
    );
}

#[test]
fn test_theme_invalid_weight_is_reported() {
    // 150 is not a multiple of 100.
    assert!(has(
        "Chart(data: \"p.csv\") {\n  Theme(plotTitle: Text(weight: 150))\n  Space(value) { Point() }\n}",
        "E1705",
    ));
    // A weight string outside normal/bold.
    assert!(has(
        "Chart(data: \"p.csv\") {\n  Theme(plotTitle: Text(weight: \"heavy\"))\n  Space(value) { Point() }\n}",
        "E1705",
    ));
}

#[test]
fn test_theme_invalid_style_is_reported() {
    assert!(has(
        "Chart(data: \"p.csv\") {\n  Theme(plotTitle: Text(style: \"oblique\"))\n  Space(value) { Point() }\n}",
        "E1705",
    ));
}

#[test]
fn test_theme_invalid_align_is_reported() {
    assert!(has(
        "Chart(data: \"p.csv\") {\n  Theme(plotTitle: Text(align: \"justify\"))\n  Space(value) { Point() }\n}",
        "E1705",
    ));
}

#[test]
fn test_theme_non_boolean_hidden_is_reported() {
    assert!(has(
        "Chart(data: \"p.csv\") {\n  Theme(plotTitle: Text(hidden: \"yes\"))\n  Space(value) { Point() }\n}",
        "E1705",
    ));
}

#[test]
fn test_theme_unknown_text_property_is_reported() {
    assert!(has(
        "Chart(data: \"p.csv\") {\n  Theme(plotTitle: Text(slant: 5))\n  Space(value) { Point() }\n}",
        "E1705",
    ));
}

#[test]
fn test_theme_override_composes_with_let() {
    let analysis = analyze_source(
        "Chart(data: \"p.csv\") {\n  let ink = \"#101010\"\n  Theme(textColor: $ink)\n  Space(flipper_length * body_mass) { Point() }\n}",
        &schema(),
    );
    assert!(
        analysis.diagnostics.is_empty(),
        "{:?}",
        analysis.diagnostics
    );
    let theme = analysis.ir.expect("ir").theme.expect("theme");
    assert_eq!(theme.overrides.text_color.as_deref(), Some("#101010"));
}

#[test]
fn test_document_theme_binding_and_base_reference_are_flattened() {
    let analysis = analyze_source(
        "let house = Theme(base: \"minimal\", textColor: \"#101010\", gridMajor: Line(stroke: \"#dddddd\", strokeWidth: 1))\nChart(data: \"p.csv\") {\n  Theme(base: $house, axisYPosition: \"right\")\n  Space(flipper_length * body_mass) { Point() }\n}",
        &schema(),
    );
    assert!(
        analysis.diagnostics.is_empty(),
        "{:?}",
        analysis.diagnostics
    );
    let theme = analysis.ir.expect("ir").theme.expect("theme");
    assert_eq!(theme.base.as_deref(), Some("minimal"));
    assert_eq!(theme.overrides.text_color.as_deref(), Some("#101010"));
    assert_eq!(theme.overrides.grid_major_color.as_deref(), Some("#dddddd"));
    assert_eq!(
        theme.overrides.axis_y_position.map(|pos| pos.as_str()),
        Some("right")
    );
}

#[test]
fn test_document_theme_without_base_defaults_to_minimal() {
    let analysis = analyze_source(
        "let house = Theme(textColor: \"#101010\")\nChart(data: \"p.csv\") {\n  Theme(base: $house)\n  Space(flipper_length * body_mass) { Point() }\n}",
        &schema(),
    );
    assert!(
        analysis.diagnostics.is_empty(),
        "{:?}",
        analysis.diagnostics
    );
    let theme = analysis.ir.expect("ir").theme.expect("theme");
    assert_eq!(theme.base.as_deref(), Some("minimal"));
    assert_eq!(theme.overrides.text_color.as_deref(), Some("#101010"));
}

#[test]
fn test_document_theme_base_chaining_layers_in_order() {
    let analysis = analyze_source(
        "let house = Theme(base: \"minimal\", textColor: \"#101010\")\nlet compact_house = Theme(base: $house, fontSize: 10, legendSpacing: 10)\nChart(data: \"p.csv\") {\n  Theme(base: $compact_house, textColor: \"#202020\")\n  Space(flipper_length * body_mass) { Point() }\n}",
        &schema(),
    );
    assert!(
        analysis.diagnostics.is_empty(),
        "{:?}",
        analysis.diagnostics
    );
    let theme = analysis.ir.expect("ir").theme.expect("theme");
    assert_eq!(theme.base.as_deref(), Some("minimal"));
    assert_eq!(theme.overrides.font_size, Some(10.0));
    assert_eq!(theme.overrides.legend_spacing, Some(10.0));
    assert_eq!(theme.overrides.text_color.as_deref(), Some("#202020"));
}

#[test]
fn test_theme_base_builtin_string_is_supported() {
    let analysis = analyze_source(
        "Chart(data: \"p.csv\") {\n  Theme(base: \"dark\", grid: false)\n  Space(flipper_length * body_mass) { Point() }\n}",
        &schema(),
    );
    assert!(
        analysis.diagnostics.is_empty(),
        "{:?}",
        analysis.diagnostics
    );
    let theme = analysis.ir.expect("ir").theme.expect("theme");
    assert_eq!(theme.base.as_deref(), Some("dark"));
    assert_eq!(theme.overrides.grid, Some(false));
}

#[test]
fn test_theme_name_and_base_conflict_is_reported() {
    assert!(has(
        "Chart(data: \"p.csv\") {\n  Theme(name: \"minimal\", base: \"dark\")\n  Space(value) { Point() }\n}",
        "E1705",
    ));
}

#[test]
fn test_theme_unknown_document_base_is_reported() {
    assert!(has(
        "Chart(data: \"p.csv\") {\n  Theme(base: house)\n  Space(value) { Point() }\n}",
        "E1705",
    ));
}

#[test]
fn test_document_theme_base_cycle_is_reported() {
    assert!(has(
        "let a = Theme(base: $b)\nlet b = Theme(base: $a)\nChart(data: \"p.csv\") {\n  Space(value) { Point() }\n}",
        "E1705",
    ));
}

#[test]
fn test_document_theme_binding_rejects_data_dependent_values() {
    assert!(has(
        "let house = Theme(textColor: species)\nChart(data: \"p.csv\") {\n  Theme(base: $house)\n  Space(value) { Point() }\n}",
        "E1705",
    ));
}

#[test]
fn test_theme_base_requires_sigiled_let_reference() {
    assert!(has(
        "let house = Theme(textColor: \"#101010\")\nChart(data: \"p.csv\") {\n  Theme(base: house)\n  Space(value) { Point() }\n}",
        "E1707",
    ));
}

#[test]
fn test_theme_editorial_tokens_are_recorded() {
    let analysis = analyze_source(
        "Chart(data: \"p.csv\") {\n  Theme(name: \"minimal\", plotSource: Text(size: 10, fill: \"#9a9a9a\"), axisYPosition: \"right\", axisXPosition: \"top\", gridX: false, gridY: true)\n  Space(flipper_length * body_mass) { Point() }\n}",
        &schema(),
    );
    assert!(
        analysis.diagnostics.is_empty(),
        "{:?}",
        analysis.diagnostics
    );
    let theme = analysis.ir.expect("ir").theme.expect("theme");
    assert_eq!(
        theme.overrides.plot_source.as_ref().and_then(|t| t.size),
        Some(10.0)
    );
    assert_eq!(
        theme.overrides.axis_y_position.map(|p| p.as_str()),
        Some("right")
    );
    assert_eq!(
        theme.overrides.axis_x_position.map(|p| p.as_str()),
        Some("top")
    );
    assert_eq!(theme.overrides.grid_x, Some(false));
    assert_eq!(theme.overrides.grid_y, Some(true));
}

#[test]
fn test_theme_axis_position_wrong_value_emits_e1705() {
    assert!(has(
        "Chart(data: \"p.csv\") {\n  Theme(axisYPosition: \"top\")\n  Space(flipper_length * body_mass) { Point() }\n}",
        "E1705",
    ));
}

#[test]
fn nested_theme_layers_preserve_fields_and_explicit_resets() {
    let analysis = analyze_source(
        r##"
let base = Theme(plotTitle: Text(size: 31, weight: "bold", hidden: true), gridMajor: Line(dash: "dashed"), panelBackground: Rect(stroke: "#123456", strokeWidth: 4))
let house = Theme(base: $base, plotTitle: Text(fill: "#cc2255"), gridMajor: Line(stroke: "#abcdef"), panelBackground: Rect(fill: "#eeeeee"))
Chart(data: "p.csv") {
    Theme(base: $house)
    Space(flipper_length * body_mass) {
        Theme(base: $house, plotTitle: Text(hidden: false), gridMajor: Line(dash: "solid"), panelBackground: Rect(strokeWidth: 0))
        Point()
    }
    Space(flipper_length * body_mass) { Theme(base: "minimal") Point() }
}"##,
        &schema(),
    );
    assert!(
        analysis.diagnostics.is_empty(),
        "{:?}",
        analysis.diagnostics
    );
    let chart = analysis.ir.unwrap();
    let ov = chart.theme.unwrap().overrides;
    let title = ov.plot_title.unwrap();
    assert_eq!(title.size, Some(31.));
    assert_eq!(title.hidden, Some(true));
    assert_eq!(title.fill.as_deref(), Some("#cc2255"));
    assert_eq!(ov.grid_major.unwrap().dash.as_deref(), Some("dashed"));
    assert_eq!(ov.panel_background.unwrap().stroke_width, Some(4.));
    let local = &chart.spaces[0].theme.as_ref().unwrap().overrides;
    assert_eq!(local.plot_title.as_ref().unwrap().hidden, Some(false));
    assert_eq!(
        local.grid_major.as_ref().unwrap().dash.as_deref(),
        Some("solid")
    );
    assert_eq!(
        local.panel_background.as_ref().unwrap().stroke_width,
        Some(0.)
    );
    assert!(chart.spaces[1]
        .theme
        .as_ref()
        .unwrap()
        .overrides
        .plot_title
        .is_none());
}
