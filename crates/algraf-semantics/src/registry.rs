//! Geometry and property registry (spec §13.8–13.9).
//!
//! The registry drives geometry-name validation, property validation, and
//! completion. Each geometry lists its accepted properties; each property lists
//! the value forms it accepts and whether it is required.

use crate::ir::{GeometryKind, PropertyKey};

/// Recognized `Chart(...)` arguments.
pub const CHART_ARGS: &[&str] = &[
    "data",
    "width",
    "height",
    "title",
    "subtitle",
    "caption",
    "source",
    "alt",
    "description",
    "marginTop",
    "marginRight",
    "marginBottom",
    "marginLeft",
];

/// Recognized named base themes (spec §20.1).
pub const THEME_NAMES: &[&str] = &[
    "minimal", "classic", "light", "dark", "void", "gray", "bw", "linedraw",
];

/// Scale aesthetic targets accepted in `Scale(...)` declarations.
pub const SCALE_AESTHETIC_TARGETS: &[&str] = &["fill", "stroke", "size", "area", "strokeWidth"];

/// Named scale types accepted by `Scale(type: ...)`.
pub const SCALE_TYPE_NAMES: &[&str] = &["linear", "log10", "sqrt", "categorical", "temporal"];

/// Named categorical palettes accepted by `Scale(palette: ...)`.
pub const PALETTE_NAMES: &[&str] = &["default", "accent"];

/// Named continuous gradients accepted by `Scale(gradient: ...)`.
pub const GRADIENT_NAMES: &[&str] = &["viridis"];

/// Recognized `On(...)` event-emitter arguments (spec §14.25).
pub const EVENT_EMITTER_ARGS: &[&str] = &["event", "emit"];

/// Documentation for a single call argument or property.
#[derive(Debug, Clone, Copy)]
pub struct ArgDoc {
    pub name: &'static str,
    pub value: &'static str,
    pub default: Option<&'static str>,
    pub doc: &'static str,
}

/// Documentation for a declaration-style call.
#[derive(Debug, Clone, Copy)]
pub struct CallDoc {
    pub name: &'static str,
    pub kind: &'static str,
    pub description: &'static str,
    pub args: &'static [ArgDoc],
    pub example: &'static str,
}

const CHART_DOC_ARGS: &[ArgDoc] = &[
    ArgDoc {
        name: "data",
        value: "source",
        default: None,
        doc: "Primary data source path, `stdin`, or a source constructor.",
    },
    ArgDoc {
        name: "width",
        value: "number",
        default: Some("800"),
        doc: "Viewport width in pixels.",
    },
    ArgDoc {
        name: "height",
        value: "number",
        default: Some("520"),
        doc: "Viewport height in pixels.",
    },
    ArgDoc {
        name: "title",
        value: "string",
        default: None,
        doc: "Main chart title.",
    },
    ArgDoc {
        name: "subtitle",
        value: "string",
        default: None,
        doc: "Secondary title text.",
    },
    ArgDoc {
        name: "caption",
        value: "string",
        default: None,
        doc: "Caption below the plot. Honors `\\n` for stacked lines.",
    },
    ArgDoc {
        name: "source",
        value: "string",
        default: None,
        doc: "De-emphasized source/attribution line below the caption. Honors `\\n`.",
    },
    ArgDoc {
        name: "alt",
        value: "string",
        default: None,
        doc: "Accessible short text label for the chart.",
    },
    ArgDoc {
        name: "description",
        value: "string",
        default: None,
        doc: "Accessible long description for the chart.",
    },
    ArgDoc {
        name: "marginTop",
        value: "number",
        default: Some("computed"),
        doc: "Minimum top plot margin in pixels.",
    },
    ArgDoc {
        name: "marginRight",
        value: "number",
        default: Some("computed"),
        doc: "Minimum right plot margin in pixels.",
    },
    ArgDoc {
        name: "marginBottom",
        value: "number",
        default: Some("computed"),
        doc: "Minimum bottom plot margin in pixels.",
    },
    ArgDoc {
        name: "marginLeft",
        value: "number",
        default: Some("computed"),
        doc: "Minimum left plot margin in pixels.",
    },
];

const EVENT_EMITTER_DOC_ARGS: &[ArgDoc] = &[
    ArgDoc {
        name: "event",
        value: "\"click\"",
        default: None,
        doc: "The only supported event is `\"click\"`.",
    },
    ArgDoc {
        name: "emit",
        value: "column",
        default: None,
        doc: "Column whose per-row value is emitted for the activated mark.",
    },
];

const SPACE_DOC_ARGS: &[ArgDoc] = &[
    ArgDoc {
        name: "frame",
        value: "algebra",
        default: None,
        doc: "Positional algebra expression such as `x * y` or `category / group`.",
    },
    ArgDoc {
        name: "data",
        value: "table name",
        default: Some("primary"),
        doc: "Bind the space to a chart-scoped `Table` or `Derive` result.",
    },
    ArgDoc {
        name: "coords",
        value: "\"cartesian\" | \"polar\"",
        default: Some("\"cartesian\""),
        doc: "Coordinate system for the space.",
    },
    ArgDoc {
        name: "theta",
        value: "\"x\" | \"y\"",
        default: Some("\"x\""),
        doc: "Polar axis mapped to angle.",
    },
    ArgDoc {
        name: "innerRadius",
        value: "number",
        default: Some("0"),
        doc: "Polar inner-radius fraction in `[0, 1)`.",
    },
    ArgDoc {
        name: "startAngle",
        value: "number",
        default: Some("0"),
        doc: "Polar start angle in degrees.",
    },
    ArgDoc {
        name: "direction",
        value: "\"clockwise\" | \"counterclockwise\"",
        default: Some("\"clockwise\""),
        doc: "Polar sweep direction.",
    },
    ArgDoc {
        name: "projection",
        value: "string",
        default: None,
        doc: "Spatial projection alias or PROJ string.",
    },
    ArgDoc {
        name: "orderBy",
        value: "[column, ...]",
        default: None,
        doc: "Sort rows by these columns within each group, preserving ties in input order.",
    },
    ArgDoc {
        name: "missing",
        value: "gap | omit | zero",
        default: Some("gap"),
        doc: "How to handle missing observations in a series.",
    },
    ArgDoc {
        name: "zoomX",
        value: "[number | null, number | null]",
        default: None,
        doc: "Visual x-axis zoom without pre-stat data filtering.",
    },
    ArgDoc {
        name: "zoomY",
        value: "[number | null, number | null]",
        default: None,
        doc: "Visual y-axis zoom without pre-stat data filtering.",
    },
    ArgDoc {
        name: "aspect",
        value: "number",
        default: None,
        doc: "Fixed Cartesian x/y unit aspect ratio.",
    },
];

/// Recognized `Theme(...)` override arguments with their documentation
/// (spec §20.8). This is the single source for override-key spellings.
pub const THEME_OVERRIDE_DOC_ARGS: &[ArgDoc] = &[
    ArgDoc {
        name: "axisText",
        value: "Text(size?, fill?, fontFamily?)",
        default: None,
        doc: "Axis tick-label text style.",
    },
    ArgDoc {
        name: "axisTitle",
        value: "Text(size?, fill?, fontFamily?)",
        default: None,
        doc: "Axis title text style.",
    },
    ArgDoc {
        name: "axisLine",
        value: "Line(stroke?, strokeWidth?, dash?)",
        default: None,
        doc: "Axis baseline style.",
    },
    ArgDoc {
        name: "axisTicks",
        value: "Line(stroke?, strokeWidth?, dash?)",
        default: None,
        doc: "Axis tick mark style.",
    },
    ArgDoc {
        name: "axisTickLength",
        value: "number",
        default: None,
        doc: "Axis tick length in pixels.",
    },
    ArgDoc {
        name: "plotTitle",
        value: "Text(size?, fill?, fontFamily?)",
        default: None,
        doc: "Main chart title text style.",
    },
    ArgDoc {
        name: "plotSubtitle",
        value: "Text(size?, fill?, fontFamily?)",
        default: None,
        doc: "Chart subtitle text style.",
    },
    ArgDoc {
        name: "plotCaption",
        value: "Text(size?, fill?, fontFamily?)",
        default: None,
        doc: "Chart caption text style.",
    },
    ArgDoc {
        name: "plotSource",
        value: "Text(size?, fill?, fontFamily?)",
        default: None,
        doc: "Chart source/attribution text style.",
    },
    ArgDoc {
        name: "stripText",
        value: "Text(size?, fill?, fontFamily?)",
        default: None,
        doc: "Facet strip label text style.",
    },
    ArgDoc {
        name: "legendTitle",
        value: "Text(size?, fill?, fontFamily?)",
        default: None,
        doc: "Legend title text style.",
    },
    ArgDoc {
        name: "legendText",
        value: "Text(size?, fill?, fontFamily?)",
        default: None,
        doc: "Legend entry text style.",
    },
    ArgDoc {
        name: "panelBackground",
        value: "Rect(fill?, stroke?, strokeWidth?)",
        default: None,
        doc: "Plot panel background style.",
    },
    ArgDoc {
        name: "gridMajor",
        value: "Line(stroke?, strokeWidth?, dash?)",
        default: None,
        doc: "Major grid-line style.",
    },
    ArgDoc {
        name: "gridMinor",
        value: "Line(stroke?, strokeWidth?, dash?)",
        default: None,
        doc: "Minor grid-line style.",
    },
    ArgDoc {
        name: "legendPosition",
        value: "\"right\" | \"bottom\" | \"top\" | \"left\"",
        default: Some("\"right\""),
        doc: "Legend placement outside the plot panel.",
    },
    ArgDoc {
        name: "legendSpacing",
        value: "number",
        default: None,
        doc: "Spacing between legend blocks in pixels.",
    },
    ArgDoc {
        name: "axisYPosition",
        value: "\"left\" | \"right\"",
        default: None,
        doc: "Default side for y-axis guides.",
    },
    ArgDoc {
        name: "axisXPosition",
        value: "\"bottom\" | \"top\"",
        default: None,
        doc: "Default side for x-axis guides.",
    },
    ArgDoc {
        name: "fontFamily",
        value: "string",
        default: None,
        doc: "Font family used for chart text.",
    },
    ArgDoc {
        name: "fontSize",
        value: "number",
        default: None,
        doc: "Base text size in pixels.",
    },
    ArgDoc {
        name: "titleSize",
        value: "number",
        default: None,
        doc: "Title text size in pixels.",
    },
    ArgDoc {
        name: "pointSize",
        value: "number",
        default: None,
        doc: "Default point radius.",
    },
    ArgDoc {
        name: "lineWidth",
        value: "number",
        default: None,
        doc: "Default line width.",
    },
    ArgDoc {
        name: "background",
        value: "color",
        default: None,
        doc: "Chart background color.",
    },
    ArgDoc {
        name: "plotBackground",
        value: "color",
        default: None,
        doc: "Plot area background color.",
    },
    ArgDoc {
        name: "axisColor",
        value: "color",
        default: None,
        doc: "Axis stroke color.",
    },
    ArgDoc {
        name: "gridColor",
        value: "color",
        default: None,
        doc: "Grid-line color.",
    },
    ArgDoc {
        name: "textColor",
        value: "color",
        default: None,
        doc: "Default text color.",
    },
    ArgDoc {
        name: "grid",
        value: "boolean",
        default: None,
        doc: "Enable or disable grid lines.",
    },
    ArgDoc {
        name: "gridX",
        value: "boolean",
        default: None,
        doc: "Enable or disable vertical grid lines.",
    },
    ArgDoc {
        name: "gridY",
        value: "boolean",
        default: None,
        doc: "Enable or disable horizontal grid lines.",
    },
    ArgDoc {
        name: "axes",
        value: "boolean",
        default: None,
        doc: "Enable or disable axes.",
    },
];

/// Recognized `Theme(...)` override keys (spec §20.8).
pub const THEME_OVERRIDE_KEYS: &[&str] = &THEME_OVERRIDE_KEY_NAMES;

const THEME_OVERRIDE_KEY_NAMES: [&str; THEME_OVERRIDE_DOC_ARGS.len()] = theme_override_key_names();
const THEME_DOC_ARG_TABLE: [ArgDoc; THEME_OVERRIDE_DOC_ARGS.len() + 2] = theme_doc_args();
const THEME_DOC_ARGS: &[ArgDoc] = &THEME_DOC_ARG_TABLE;
const THEME_ARG_NAMES: [&str; THEME_OVERRIDE_KEYS.len() + 2] = theme_arg_names();

const fn theme_override_key_names() -> [&'static str; THEME_OVERRIDE_DOC_ARGS.len()] {
    let mut names = [""; THEME_OVERRIDE_DOC_ARGS.len()];
    let mut i = 0;
    while i < THEME_OVERRIDE_DOC_ARGS.len() {
        names[i] = THEME_OVERRIDE_DOC_ARGS[i].name;
        i += 1;
    }
    names
}

const fn theme_doc_args() -> [ArgDoc; THEME_OVERRIDE_DOC_ARGS.len() + 2] {
    let mut args = [ArgDoc {
        name: "",
        value: "",
        default: None,
        doc: "",
    }; THEME_OVERRIDE_DOC_ARGS.len() + 2];
    args[0] = ArgDoc {
        name: "name",
        value: "\"minimal\" | \"classic\" | \"light\" | \"dark\" | \"void\" | \"gray\" | \"bw\" | \"linedraw\"",
        default: Some("inherited"),
        doc: "Built-in base theme name.",
    };
    args[1] = ArgDoc {
        name: "base",
        value: "theme name | document theme",
        default: Some("inherited"),
        doc: "Built-in theme string or document theme binding to inherit before local overrides.",
    };
    let mut i = 0;
    while i < THEME_OVERRIDE_DOC_ARGS.len() {
        args[i + 2] = THEME_OVERRIDE_DOC_ARGS[i];
        i += 1;
    }
    args
}

const SCALE_DOC_ARGS: &[ArgDoc] = &[
    ArgDoc {
        name: "axis",
        value: "x | y",
        default: None,
        doc: "Axis scale target.",
    },
    ArgDoc {
        name: "type",
        value: "\"linear\" | \"log10\" | \"sqrt\" | \"categorical\" | \"temporal\"",
        default: Some("\"linear\""),
        doc: "Position scale transform, categorical axis override, or explicit temporal axis.",
    },
    ArgDoc {
        name: "domain",
        value: "[number | null, number | null] | [string, ...]",
        default: None,
        doc: "Explicit numeric bounds or categorical axis order.",
    },
    ArgDoc {
        name: "mode",
        value: "\"binned\" | \"identity\"",
        default: None,
        doc: "Aesthetic scale mode for binned or identity color scales.",
    },
    ArgDoc {
        name: "breaks",
        value: "array",
        default: None,
        doc: "Exact axis ticks or legend entries.",
    },
    ArgDoc {
        name: "tickInterval",
        value: "\"<count> <unit>\"",
        default: None,
        doc: "Generated calendar tick cadence for a temporal axis, such as \"3 months\" or \"1 week\". Units: millisecond, second, minute, hour, day, week, month, quarter, year. Exact `breaks` win when both are declared.",
    },
    ArgDoc {
        name: "expand",
        value: "number | [number, number]",
        default: None,
        doc: "Domain expansion padding.",
    },
    ArgDoc {
        name: "reverse",
        value: "boolean",
        default: Some("false"),
        doc: "Reverse scale direction.",
    },
    ArgDoc {
        name: "integer",
        value: "boolean",
        default: Some("false"),
        doc: "Prefer whole-number axis ticks.",
    },
    ArgDoc {
        name: "fill",
        value: "column",
        default: None,
        doc: "Fill aesthetic target.",
    },
    ArgDoc {
        name: "stroke",
        value: "column",
        default: None,
        doc: "Stroke aesthetic target.",
    },
    ArgDoc { name:"area",value:"column",default:None,doc:"Nonnegative glyph area. Scale range gives screen radii in pixels." },
    ArgDoc {
        name: "size",
        value: "column",
        default: None,
        doc: "Size aesthetic target.",
    },
    ArgDoc {
        name: "strokeWidth",
        value: "column",
        default: None,
        doc: "Stroke-width aesthetic target.",
    },
    ArgDoc {
        name: "palette",
        value: "\"default\" | \"accent\"",
        default: Some("\"default\""),
        doc: "Categorical palette.",
    },
    ArgDoc {
        name: "gradient",
        value: "array | \"viridis\"",
        default: None,
        doc: "Continuous color gradient stops or a named gradient.",
    },
    ArgDoc {
        name: "range",
        value: "array | map",
        default: None,
        doc: "Output range or categorical color map.",
    },
    ArgDoc {
        name: "labels",
        value: "array | map",
        default: None,
        doc: "Manual break labels or category labels.",
    },
    ArgDoc {
        name: "timeFormat",
        value: "string",
        default: None,
        doc: "Temporal legend-entry label format for categorical fill or stroke scales.",
    },
    ArgDoc {
        name: "label",
        value: "string",
        default: None,
        doc: "Legend title for an aesthetic scale.",
    },
];

const GUIDE_DOC_ARGS: &[ArgDoc] = &[
    ArgDoc {
        name: "axis",
        value: "x | y",
        default: None,
        doc: "Axis targeted by guide settings.",
    },
    ArgDoc {
        name: "label",
        value: "string",
        default: None,
        doc: "Axis label override.",
    },
    ArgDoc {
        name: "timeFormat",
        value: "string",
        default: None,
        doc: "Temporal axis label format.",
    },
    ArgDoc {
        name: "position",
        value: "string",
        default: None,
        doc: "Axis side: y `\"left\"`/`\"right\"`, x `\"top\"`/`\"bottom\"`.",
    },
    ArgDoc {
        name: "format",
        value: "string",
        default: None,
        doc: "Numeric axis tick label format: `.0f`, `.1f`, `$.2f`, `.0%`, etc.",
    },
    ArgDoc {
        name: "tickLabelAngle",
        value: "number",
        default: Some("0"),
        doc: "Axis tick label angle in degrees.",
    },
    ArgDoc {
        name: "tickLabelRows",
        value: "number",
        default: Some("1"),
        doc: "Deterministic multi-row tick-label dodging.",
    },
    ArgDoc {
        name: "legend",
        value: "boolean",
        default: Some("true"),
        doc: "Enable or disable legends.",
    },
    ArgDoc {
        name: "fill",
        value: "null",
        default: None,
        doc: "Suppress the fill legend with `null`.",
    },
    ArgDoc {
        name: "stroke",
        value: "null",
        default: None,
        doc: "Suppress the stroke legend with `null`.",
    },
    ArgDoc {
        name: "grid",
        value: "boolean",
        default: Some("true"),
        doc: "Enable or disable grid lines.",
    },
];

const LAYOUT_DOC_ARGS: &[ArgDoc] = &[
    ArgDoc {
        name: "facetColumns",
        value: "number",
        default: Some("auto"),
        doc: "Number of columns in a facet-wrap layout.",
    },
    ArgDoc {
        name: "facetRows",
        value: "column",
        default: None,
        doc: "Facet-grid row column.",
    },
    ArgDoc {
        name: "facetCols",
        value: "column",
        default: None,
        doc: "Facet-grid column column.",
    },
    ArgDoc {
        name: "facetScales",
        value: "\"fixed\" | \"free-x\" | \"free-y\" | \"free\"",
        default: Some("\"fixed\""),
        doc: "Facet panel scale-sharing mode.",
    },
    ArgDoc {
        name: "facetLabel",
        value: "\"value\" | \"name-value\" | null",
        default: Some("\"value\""),
        doc: "Facet strip label format.",
    },
    ArgDoc {
        name: "facetLabels",
        value: "map",
        default: None,
        doc: "Facet value label map.",
    },
    ArgDoc {
        name: "panelSpacing",
        value: "number | [number, number]",
        default: Some("theme"),
        doc: "Horizontal/vertical facet panel spacing in pixels.",
    },
];

const TABLE_DOC_ARGS: &[ArgDoc] = &[
    ArgDoc {
        name: "name",
        value: "identifier",
        default: None,
        doc: "Chart-scoped table name.",
    },
    ArgDoc {
        name: "source",
        value: "source",
        default: None,
        doc: "Path or source constructor loaded like `Chart(data:)`.",
    },
];

const GLYPH_DOC_ARGS: &[ArgDoc] = &[
    ArgDoc {
        name: "data",
        value: "table name",
        default: None,
        doc: "Child table the glyph renders, one instance per matched host row.",
    },
    ArgDoc {
        name: "key",
        value: "column | list",
        default: None,
        doc: "Correlation columns resolved against the host row context.",
    },
    ArgDoc {
        name: "scales",
        value: "\"shared\" | \"local\"",
        default: Some("\"shared\""),
        doc: "Default scale training scope; per-`Scale` `train:` overrides it.",
    },
];

const GLYPH_CALL_DOC_ARGS: &[ArgDoc] = &[
    ArgDoc {
        name: "area",
        value: "column",
        default: None,
        doc: "Nonnegative glyph area. Scale range gives screen radii in pixels.",
    },
    ArgDoc {
        name: "size",
        value: "column",
        default: None,
        doc: "Host column mapped through `Scale(size:)` to the glyph footprint.",
    },
    ArgDoc {
        name: "width",
        value: "number",
        default: None,
        doc: "Fixed rectangular footprint width (mutually exclusive with `size`).",
    },
    ArgDoc {
        name: "height",
        value: "number",
        default: None,
        doc: "Fixed rectangular footprint height (mutually exclusive with `size`).",
    },
    ArgDoc {
        name: "clip",
        value: "\"rect\" | \"circle\" | false",
        default: Some("\"rect\""),
        doc: "Clip shape for the glyph viewport.",
    },
    ArgDoc {
        name: "padding",
        value: "number",
        default: Some("2"),
        doc: "Inner padding between the viewport edge and child marks.",
    },
    ArgDoc {
        name: "at",
        value: "\"position\" | \"mark-center\" | \"centroid\"",
        default: Some("\"position\""),
        doc: "Host-row placement strategy for the glyph viewport.",
    },
    ArgDoc {
        name: "dx",
        value: "number",
        default: Some("0"),
        doc: "Horizontal pixel offset after placement resolution.",
    },
    ArgDoc {
        name: "dy",
        value: "number",
        default: Some("0"),
        doc: "Vertical pixel offset after placement resolution.",
    },
    ArgDoc {
        name: "legend",
        value: "boolean",
        default: Some("true"),
        doc: "Whether the glyph's scales contribute chart-level legends.",
    },
];

/// Human-facing declaration documentation shared by hover providers.
pub fn declaration_doc(name: &str) -> Option<CallDoc> {
    match name {
        "Chart" => Some(CallDoc {
            name: "Chart",
            kind: "Declaration",
            description: "Root chart block with a primary data source and chart-level settings.",
            args: CHART_DOC_ARGS,
            example: "Chart(data: \"data.csv\") {\n    Space(x * y) { Point() }\n}",
        }),
        "Space" => Some(CallDoc {
            name: "Space",
            kind: "Declaration",
            description: "Coordinate space that binds a frame algebra expression to a table.",
            args: SPACE_DOC_ARGS,
            example: "Space(x * y, data: binned) {\n    Rect(xmin: x_min, xmax: x_max, ymin: y_min, ymax: y_max)\n}",
        }),
        "Glyph" => Some(CallDoc {
            name: "Glyph",
            kind: "Declaration",
            description: "Chart-scoped, chart-valued mark template invoked like a geometry.",
            args: GLYPH_DOC_ARGS,
            example: "Glyph pie(data: mix, key: store) {\n    Space(share, coords: \"polar\", theta: \"y\") { Bar(fill: category, layout: \"fill\") }\n}",
        }),
        "Theme" => Some(CallDoc {
            name: "Theme",
            kind: "Declaration",
            description:
                "Inherit a built-in or document theme. Partial text, line and rectangle overrides retain the other style fields.",
            args: THEME_DOC_ARGS,
            example: "Theme(base: $house, grid: false)",
        }),
        "Scale" => Some(CallDoc {
            name: "Scale",
            kind: "Declaration",
            description: "Overrides an axis or aesthetic scale.",
            args: SCALE_DOC_ARGS,
            example: "Scale(axis: y, type: \"sqrt\")",
        }),
        "Guide" => Some(CallDoc {
            name: "Guide",
            kind: "Declaration",
            description: "Overrides axis labels, tick formatting, grid lines, and legends.",
            args: GUIDE_DOC_ARGS,
            example: "Guide(axis: x, label: \"Flipper length\")",
        }),
        "Layout" => Some(CallDoc {
            name: "Layout",
            kind: "Declaration",
            description: "Configures chart-level layout behavior such as facet wrapping.",
            args: LAYOUT_DOC_ARGS,
            example: "Layout(facetColumns: 2)",
        }),
        "Table" => Some(CallDoc {
            name: "Table",
            kind: "Declaration",
            description: "Declares a chart-scoped named table loaded from its own source.",
            args: TABLE_DOC_ARGS,
            example: "Table cities = \"cities.csv\"",
        }),
        _ => None,
    }
}

/// Human-facing documentation for declarative event-emitter calls.
pub fn event_emitter_doc(name: &str) -> Option<CallDoc> {
    match name {
        "On" => Some(CallDoc {
            name: "On",
            kind: "Interaction",
            description:
                "Attaches inert host-side event metadata to the preceding mark in the same Space.",
            args: EVENT_EMITTER_DOC_ARGS,
            example: "Point(fill: zone)\nOn(event: \"click\", emit: zone)",
        }),
        _ => None,
    }
}

/// Concise examples for geometry call hover.
pub fn geometry_example(name: &str) -> &'static str {
    match name {
        "Point" => "Point(fill: species, size: mass)",
        "Line" => "Line(stroke: series, group: series)",
        "Path" => "Path(stroke: series)",
        "Bar" => "Bar(fill: group, layout: \"stack\")",
        "Rect" => "Rect(xmin: x_min, xmax: x_max, ymin: y_min, ymax: y_max)",
        "Histogram" => "Histogram(bins: 30, fill: \"#4f6bed\")",
        "FreqPoly" => "FreqPoly(bins: 30, stroke: group)",
        "Bin2D" => "Bin2D(bins: 20)",
        "HexBin" => "HexBin(bins: 20)",
        "Smooth" => "Smooth(method: \"lm\", se: true)",
        "Boxplot" => "Boxplot(fill: group)",
        "Violin" => "Violin(fill: group, quantiles: [0.25, 0.5, 0.75])",
        "Sina" => "Sina(fill: \"#aaaaaa\", side: \"top\")",
        "Density" => "Density(bandwidth: 0.8)",
        "ErrorBar" => "ErrorBar(ymin: low, ymax: high)",
        "LineRange" => "LineRange(ymin: low, ymax: high)",
        "PointRange" => "PointRange(ymin: low, ymax: high)",
        "CrossBar" => "CrossBar(ymin: low, ymax: high)",
        "Ribbon" => "Ribbon(ymin: low, ymax: high)",
        "Tile" => "Tile(fill: value, width: 0.95, height: 0.95)",
        "HLine" => "HLine(y: 0, label: \"baseline\")",
        "VLine" => "VLine(x: 0)",
        "Rug" => "Rug(sides: \"b\")",
        "Area" => "Area(fill: series, layout: \"stack\")",
        "Text" => "Text(label: name, anchor: \"middle\")",
        "Label" => "Label(label: series, at: \"end\", group: series)",
        "Image" => "Image(src: logo, size: 22)",
        "Arrow" => "Arrow()",
        "Interval" => "Interval()",
        "Segment" => "Segment(x: x0, y: y0, xend: x1, yend: y1)",
        "Geo" => "Geo(fill: region)",
        "Graticule" => "Graticule(step: 10)",
        _ => "",
    }
}

/// Concise examples for stat call hover.
pub fn stat_example(name: &str) -> &'static str {
    match name {
        "Bin" => "Derive bins = Bin(value, bins: 30)",
        "Smooth" => "Derive trend = Smooth(x, y, method: \"lm\")",
        "Bin2D" => "Derive binned = Bin2D(x, y, bins: 20)",
        "HexBin" => "Derive hex = HexBin(x, y, bins: 20)",
        "ContourLines" => "Derive lines = ContourLines(x, y, z: value, levels: 10)",
        "ContourBands" => "Derive bands = ContourBands(x, y, z: value, levels: 10)",
        "Density2D" => "Derive density = Density2D(x, y, bandwidth: 1)",
        "Density2DContours" => "Derive lines = Density2DContours(x, y, levels: 8)",
        "Density2DBands" => "Derive bands = Density2DBands(x, y, levels: 8)",
        "Partition" => {
            "Derive cells = Partition(steps: [Split(x: group), Split(y: name, weight: value)])"
        }
        "Split" => "Split(x: group, weight: value)",
        "Distinct" => "Derive unique = Distinct(species, island)",
        "Ecdf" => "Derive ecdf = Ecdf(latency_ms)",
        "Qq" => "Derive qq = Qq(residual, distribution: \"normal\")",
        "Summary" => "Derive means = Summary(outcome, by: [group], reducer: \"mean_se\")",
        "SummaryBin" => "Derive bins = SummaryBin(x, value, bins: 12)",
        "Cut" => {
            "Derive classes = Cut(score, breaks: [0, 50, 80], labels: [\"low\", \"mid\", \"high\"])"
        }
        "Summary2D" => "Derive cells = Summary2D(x, y, z: value, reducer: \"mean\")",
        "SummaryHex" => "Derive hex = SummaryHex(x, y, z: value, reducer: \"mean\")",
        "StepVertices" => "Derive steps = StepVertices(x, y, direction: \"hv\")",
        "JitterPoints" => "Derive jittered = JitterPoints(x, y, width: 0.2, height: 0)",
        "VectorEndpoints" => "Derive vectors = VectorEndpoints(x, y, angle, length)",
        "CurveSample" => "Derive curves = CurveSample(x, y, xend, yend, points: 24)",
        "IntervalSegments" => "Derive intervals = IntervalSegments(x, low, high)",
        "IntervalRects" => "Derive bands = IntervalRects(x, low, high)",
        "IntervalMiddles" => "Derive mids = IntervalMiddles(x, mid)",
        "Centroid" => "Derive points = Centroid(geom)",
        "Simplify" => "Derive simple = Simplify(geom, tolerance: 0.01)",
        "SpatialJoin" => "Derive joined = SpatialJoin(point_geom, table: regions)",
        _ => "",
    }
}

/// The ordered argument names for a declaration keyword.
pub fn declaration_arg_docs(decl: &str) -> &'static [ArgDoc] {
    declaration_doc(decl).map(|doc| doc.args).unwrap_or(&[])
}

/// The ordered argument names for a declaration keyword.
/// Documentation for the call-site arguments accepted by any glyph mark
/// (spec §14.27). Glyph names are user-defined, so this is keyed by construct
/// kind rather than name.
pub fn glyph_call_doc_args() -> &'static [ArgDoc] {
    GLYPH_CALL_DOC_ARGS
}

/// Call-site argument names accepted by a glyph mark invocation (spec §14.27).
pub fn glyph_call_arg_names() -> &'static [&'static str] {
    &[
        "size", "area", "width", "height", "clip", "padding", "at", "dx", "dy", "legend",
    ]
}

pub fn declaration_arg_names(decl: &str) -> &'static [&'static str] {
    match decl {
        "Algraf" => &["version", "features"],
        "Layout" => &[
            "facetColumns",
            "facetRows",
            "facetCols",
            "facetScales",
            "facetLabel",
            "facetLabels",
            "panelSpacing",
        ],
        "Parse" => &[
            "table", "column", "as", "format", "formats", "unit", "timezone", "onError", "anchor",
        ],
        "Guide" => &[
            "axis",
            "label",
            "timeFormat",
            "tickLabelAngle",
            "tickLabelRows",
            "legend",
            "fill",
            "stroke",
            "grid",
        ],
        "Theme" => &THEME_ARG_NAMES,
        "Scale" => &[
            "axis",
            "type",
            "domain",
            "mode",
            "breaks",
            "tickInterval",
            "expand",
            "expansion",
            "reverse",
            "integer",
            "fill",
            "stroke",
            "size",
            "area",
            "strokeWidth",
            "palette",
            "gradient",
            "range",
            "labels",
            "timeFormat",
            "label",
            "train",
        ],
        "Glyph" => &["data", "key", "scales"],
        "Style" => &[
            "fill",
            "stroke",
            "strokeWidth",
            "alpha",
            "size",
            "shape",
            "group",
            "label",
            "dx",
            "dy",
            "nudge",
            "nudgeData",
        ],
        "Stop" => &["value", "color"],
        "Bin" => &["bins", "binWidth", "boundary", "closed", "interval"],
        "ContourLines" => &["z", "levels"],
        "ContourBands" => &["z", "levels"],
        "Density2D" => &["bandwidth", "grid"],
        "Density2DContours" => &["bandwidth", "grid", "levels"],
        "Density2DBands" => &["bandwidth", "grid", "levels"],
        "Partition" => &["steps"],
        "Split" => &["x", "y", "weight"],
        "Distinct" => &[],
        "Ecdf" => &[],
        "Qq" => &["distribution", "reference"],
        "Summary" => &["by", "reducer"],
        "SummaryBin" => &["by", "bins", "binWidth", "boundary", "closed", "reducer"],
        "Cut" => &["breaks", "labels", "output"],
        "Summary2D" => &["z", "bins", "reducer"],
        "SummaryHex" => &["z", "bins", "reducer"],
        "Smooth" => &["method", "span", "se"],
        "StepVertices" => &["direction"],
        "JitterPoints" => &["width", "height"],
        "VectorEndpoints" => &["lengthScale"],
        "CurveSample" => &["curvature", "points"],
        "IntervalSegments" => &["orientation", "capWidth"],
        "IntervalRects" => &["orientation", "width"],
        "IntervalMiddles" => &["orientation", "width"],
        "Simplify" => &["tolerance"],
        "SpatialJoin" => &["table", "predicate"],
        _ => &[],
    }
}

const fn theme_arg_names() -> [&'static str; THEME_OVERRIDE_KEYS.len() + 2] {
    let mut names = [""; THEME_OVERRIDE_KEYS.len() + 2];
    names[0] = "name";
    names[1] = "base";
    let mut i = 0;
    while i < THEME_OVERRIDE_KEYS.len() {
        names[i + 2] = THEME_OVERRIDE_KEYS[i];
        i += 1;
    }
    names
}

/// Human-facing stat documentation shared by editor completion and hover.
pub fn stat_doc(name: &str) -> &'static str {
    match name {
        "Bin" => "Derives one-dimensional bin boundaries and counts.",
        "Smooth" => "Supply x and y columns before method, span or se. Derive fitted rows for linear or loess smoothing.",
        "Bin2D" => "Derives rectangular two-dimensional bins.",
        "HexBin" => "Derives hexagonal two-dimensional bins.",
        "ContourLines" => "Derives isoline vertices from regular x/y/z gridded data.",
        "ContourBands" => "Derives filled contour-band geometries from regular x/y/z gridded data.",
        "Density2D" => "Derives a deterministic two-dimensional Gaussian KDE grid.",
        "Density2DContours" => "Derives isoline vertices from a two-dimensional KDE.",
        "Density2DBands" => "Derives filled contour-band geometries from a two-dimensional KDE.",
        "Partition" => "Subdivide the unit square into treemap cells. Returns the step keys, x0, x1, y0, y1, midx and midy.",
        "Split" => "Divide each parent by one x or y key in first-seen order. Use equal shares or sum a weight column within each key.",
        "Distinct" => "Derives first-retained distinct source rows by the input columns.",
        "Ecdf" => "Derives empirical cumulative distribution vertices with x and y columns.",
        "Qq" => "Derives normal QQ sample and theoretical quantile rows.",
        "Summary" => "Aggregates a value column, optionally by grouping columns.",
        "SummaryBin" => "Aggregates values in deterministic bins over a continuous x column.",
        "Cut" => "Derives a binned class column from numeric break values.",
        "Summary2D" => "Aggregates a z column into rectangular x/y bins.",
        "SummaryHex" => "Aggregates a z column into hexagonal x/y bins.",
        "StepVertices" => "Expands source x/y rows into orthogonal Path vertices.",
        "JitterPoints" => "Derives deterministic x/y point coordinates with data-space jitter.",
        "VectorEndpoints" => {
            "Computes Segment endpoint columns from x/y, angle in radians, and length."
        }
        "CurveSample" => "Samples grouped Path vertices for one quadratic curve per row.",
        "IntervalSegments" => {
            "Derives primitive Segment endpoint rows for vertical or horizontal intervals."
        }
        "IntervalRects" => "Derives primitive Rect bounds for interval bodies.",
        "IntervalMiddles" => "Derives primitive Segment endpoint rows for interval middle lines.",
        "Centroid" => "Derives centroid geometries from a geometry column.",
        "Simplify" => "Derives simplified geometries from a geometry column.",
        "SpatialJoin" => "Joins point geometries to a chart-scoped polygon table.",
        _ => "Algraf stat.",
    }
}

/// A value form a property accepts (spec §13.9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accept {
    /// A column mapping (bare or quoted identifier).
    Column,
    /// A numeric literal.
    Number,
    /// A color string literal.
    Color,
    /// A free string literal (e.g. an axis label).
    Str,
    /// A boolean literal.
    Bool,
    /// One of a fixed set of string-literal enum values.
    Enum(&'static [&'static str]),
    /// An array of numeric literals.
    NumberArray,
}

/// A geometry property definition (spec §13.9). `key` is the typed property
/// identity; `name` is its authoritative source spelling, derived from `key` so
/// the registry never duplicates a property name (spec §13.9).
#[derive(Debug, Clone, Copy)]
pub struct PropSpec {
    pub key: PropertyKey,
    pub name: &'static str,
    pub accepts: &'static [Accept],
    pub required: bool,
}

const fn opt(key: PropertyKey, accepts: &'static [Accept]) -> PropSpec {
    PropSpec {
        key,
        name: key.as_str(),
        accepts,
        required: false,
    }
}

const fn req(key: PropertyKey, accepts: &'static [Accept]) -> PropSpec {
    PropSpec {
        key,
        name: key.as_str(),
        accepts,
        required: true,
    }
}

/// A geometry definition (spec §13.8). `name` is derived from
/// [`GeometryKind::display_name`] so the registry never duplicates a geometry's
/// authoritative spelling.
#[derive(Debug, Clone, Copy)]
pub struct GeometryDef {
    pub name: &'static str,
    pub kind: GeometryKind,
    pub props: &'static [PropSpec],
}

const fn geo(kind: GeometryKind, props: &'static [PropSpec]) -> GeometryDef {
    GeometryDef {
        name: kind.display_name(),
        kind,
        props,
    }
}

// Common aesthetic value forms.
const FILL: &[Accept] = &[Accept::Column, Accept::Color];
const STROKE: &[Accept] = &[Accept::Column, Accept::Color];
const ALPHA: &[Accept] = &[Accept::Number, Accept::Column];
const SIZE: &[Accept] = &[Accept::Number, Accept::Column];
const SHAPE: &[Accept] = &[Accept::Column, Accept::Str];
const SRC: &[Accept] = &[Accept::Column, Accept::Str];
const STROKE_WIDTH: &[Accept] = &[Accept::Number];
const DASH: &[Accept] = &[Accept::Enum(&["solid", "dotted", "dashed"])];
const GENERATED_AXIS_ORIENTATION: &[Accept] = &[Accept::Enum(&["vertical", "horizontal"])];
/// `strokeWidth` for `Line`/`Path`, which support a data-driven (per-segment)
/// width in addition to a constant line width (spec §13.8).
const LINE_STROKE_WIDTH: &[Accept] = &[Accept::Number, Accept::Column];
const POS: &[Accept] = &[Accept::Column, Accept::Number];
const GROUP: &[Accept] = &[Accept::Column];
const LEGEND_SETTING: PropSpec = opt(PropertyKey::Legend, &[Accept::Bool]);
const BIN_INTERVAL: &[Accept] = &[Accept::Enum(&[
    "minute", "hour", "day", "week", "month", "quarter", "year",
])];
const POSITION_ADJUST: &[Accept] = &[Accept::NumberArray];

const POINT: &[PropSpec] = &[
    opt(PropertyKey::Fill, FILL),
    opt(PropertyKey::Stroke, STROKE),
    opt(PropertyKey::Alpha, ALPHA),
    opt(PropertyKey::Size, SIZE),
    opt(PropertyKey::Shape, SHAPE),
    opt(PropertyKey::Jitter, POSITION_ADJUST),
    opt(PropertyKey::Nudge, POSITION_ADJUST),
    opt(PropertyKey::NudgeData, POSITION_ADJUST),
    LEGEND_SETTING,
];

const LINE: &[PropSpec] = &[
    opt(PropertyKey::Stroke, STROKE),
    opt(PropertyKey::StrokeWidth, LINE_STROKE_WIDTH),
    opt(PropertyKey::Dash, DASH),
    opt(PropertyKey::Alpha, ALPHA),
    opt(PropertyKey::Group, GROUP),
    opt(PropertyKey::Taper, &[Accept::Bool]),
    LEGEND_SETTING,
];

const PATH: &[PropSpec] = &[
    opt(PropertyKey::Stroke, STROKE),
    opt(PropertyKey::StrokeWidth, LINE_STROKE_WIDTH),
    opt(PropertyKey::Dash, DASH),
    opt(PropertyKey::Alpha, ALPHA),
    opt(PropertyKey::Group, GROUP),
    opt(PropertyKey::Taper, &[Accept::Bool]),
    LEGEND_SETTING,
];

const BAR: &[PropSpec] = &[
    opt(PropertyKey::Fill, FILL),
    opt(PropertyKey::Stroke, STROKE),
    opt(PropertyKey::StrokeWidth, STROKE_WIDTH),
    opt(PropertyKey::Alpha, ALPHA),
    opt(
        PropertyKey::Layout,
        &[Accept::Enum(&["identity", "stack", "fill"])],
    ),
    opt(PropertyKey::Stat, &[Accept::Enum(&["identity", "count"])]),
    // A categorical `radius:` mapping selects concentric rings for the polar
    // `radial_bar` mode (spec §16.16); ignored for Cartesian bars.
    opt(PropertyKey::Radius, &[Accept::Column]),
    LEGEND_SETTING,
];

const RECT: &[PropSpec] = &[
    req(PropertyKey::Xmin, POS),
    req(PropertyKey::Xmax, POS),
    req(PropertyKey::Ymin, POS),
    req(PropertyKey::Ymax, POS),
    opt(PropertyKey::Fill, FILL),
    opt(PropertyKey::Stroke, STROKE),
    opt(PropertyKey::StrokeWidth, STROKE_WIDTH),
    opt(PropertyKey::Alpha, ALPHA),
    LEGEND_SETTING,
];

const HISTOGRAM: &[PropSpec] = &[
    opt(PropertyKey::Bins, &[Accept::Number]),
    opt(PropertyKey::BinWidth, &[Accept::Number]),
    opt(PropertyKey::Boundary, &[Accept::Number]),
    opt(PropertyKey::Closed, &[Accept::Enum(&["left", "right"])]),
    opt(PropertyKey::Interval, BIN_INTERVAL),
    opt(PropertyKey::Orientation, GENERATED_AXIS_ORIENTATION),
    opt(
        PropertyKey::Layout,
        &[Accept::Enum(&["stack", "overlay", "dodge"])],
    ),
    opt(PropertyKey::Fill, FILL),
    opt(PropertyKey::Stroke, &[Accept::Color]),
    opt(PropertyKey::StrokeWidth, STROKE_WIDTH),
    opt(PropertyKey::Alpha, ALPHA),
    opt(PropertyKey::Group, GROUP),
    LEGEND_SETTING,
];

const FREQ_POLY: &[PropSpec] = &[
    opt(PropertyKey::Bins, &[Accept::Number]),
    opt(PropertyKey::BinWidth, &[Accept::Number]),
    opt(PropertyKey::Boundary, &[Accept::Number]),
    opt(PropertyKey::Closed, &[Accept::Enum(&["left", "right"])]),
    opt(PropertyKey::Interval, BIN_INTERVAL),
    opt(PropertyKey::Orientation, GENERATED_AXIS_ORIENTATION),
    opt(PropertyKey::Stroke, STROKE),
    opt(PropertyKey::StrokeWidth, STROKE_WIDTH),
    opt(PropertyKey::Alpha, ALPHA),
    opt(PropertyKey::Group, GROUP),
    LEGEND_SETTING,
];

const BIN2D: &[PropSpec] = &[
    opt(PropertyKey::Bins, &[Accept::Number]),
    opt(PropertyKey::Fill, &[Accept::Color]),
    opt(PropertyKey::Stroke, STROKE),
    opt(PropertyKey::StrokeWidth, STROKE_WIDTH),
    opt(PropertyKey::Alpha, ALPHA),
    LEGEND_SETTING,
];

const HEXBIN: &[PropSpec] = &[
    opt(PropertyKey::Bins, &[Accept::Number]),
    opt(PropertyKey::Fill, &[Accept::Color]),
    opt(PropertyKey::Stroke, STROKE),
    opt(PropertyKey::StrokeWidth, STROKE_WIDTH),
    opt(PropertyKey::Alpha, ALPHA),
    LEGEND_SETTING,
];

const SMOOTH: &[PropSpec] = &[
    opt(PropertyKey::Method, &[Accept::Enum(&["lm", "loess"])]),
    opt(PropertyKey::Span, &[Accept::Number]),
    opt(PropertyKey::Se, &[Accept::Bool]),
    opt(PropertyKey::Fill, &[Accept::Color]),
    opt(PropertyKey::Stroke, STROKE),
    opt(PropertyKey::StrokeWidth, STROKE_WIDTH),
    opt(PropertyKey::Dash, DASH),
    opt(PropertyKey::Alpha, ALPHA),
    opt(PropertyKey::Group, GROUP),
    LEGEND_SETTING,
];

const DENSITY: &[PropSpec] = &[
    opt(PropertyKey::Bandwidth, &[Accept::Number]),
    opt(PropertyKey::N, &[Accept::Number]),
    opt(PropertyKey::Fill, &[Accept::Color]),
    opt(PropertyKey::Stroke, &[Accept::Color]),
    opt(PropertyKey::StrokeWidth, STROKE_WIDTH),
    opt(PropertyKey::Alpha, ALPHA),
    LEGEND_SETTING,
];

const ERROR_BAR: &[PropSpec] = &[
    opt(PropertyKey::Xmin, &[Accept::Column]),
    opt(PropertyKey::Xmax, &[Accept::Column]),
    opt(PropertyKey::Ymin, &[Accept::Column]),
    opt(PropertyKey::Ymax, &[Accept::Column]),
    opt(PropertyKey::Orientation, GENERATED_AXIS_ORIENTATION),
    opt(PropertyKey::CapWidth, &[Accept::Number]),
    opt(PropertyKey::Stroke, STROKE),
    opt(PropertyKey::StrokeWidth, STROKE_WIDTH),
    opt(PropertyKey::Dash, DASH),
    opt(PropertyKey::Alpha, ALPHA),
    LEGEND_SETTING,
];

const LINE_RANGE: &[PropSpec] = &[
    opt(PropertyKey::Xmin, &[Accept::Column]),
    opt(PropertyKey::Xmax, &[Accept::Column]),
    opt(PropertyKey::Ymin, &[Accept::Column]),
    opt(PropertyKey::Ymax, &[Accept::Column]),
    opt(PropertyKey::Orientation, GENERATED_AXIS_ORIENTATION),
    opt(PropertyKey::Stroke, STROKE),
    opt(PropertyKey::StrokeWidth, STROKE_WIDTH),
    opt(PropertyKey::Dash, DASH),
    opt(PropertyKey::Alpha, ALPHA),
    LEGEND_SETTING,
];

const POINT_RANGE: &[PropSpec] = &[
    opt(PropertyKey::Xmin, &[Accept::Column]),
    opt(PropertyKey::Xmax, &[Accept::Column]),
    opt(PropertyKey::Ymin, &[Accept::Column]),
    opt(PropertyKey::Ymax, &[Accept::Column]),
    opt(PropertyKey::Orientation, GENERATED_AXIS_ORIENTATION),
    opt(PropertyKey::Fill, FILL),
    opt(PropertyKey::Stroke, STROKE),
    opt(PropertyKey::StrokeWidth, STROKE_WIDTH),
    opt(PropertyKey::Dash, DASH),
    opt(PropertyKey::Alpha, ALPHA),
    opt(PropertyKey::Size, SIZE),
    opt(PropertyKey::Shape, SHAPE),
    LEGEND_SETTING,
];

const CROSS_BAR: &[PropSpec] = &[
    opt(PropertyKey::Xmin, &[Accept::Column]),
    opt(PropertyKey::Xmax, &[Accept::Column]),
    opt(PropertyKey::Ymin, &[Accept::Column]),
    opt(PropertyKey::Ymax, &[Accept::Column]),
    opt(PropertyKey::Orientation, GENERATED_AXIS_ORIENTATION),
    opt(PropertyKey::Width, &[Accept::Number]),
    opt(PropertyKey::Fill, FILL),
    opt(PropertyKey::Stroke, STROKE),
    opt(PropertyKey::StrokeWidth, STROKE_WIDTH),
    opt(PropertyKey::Dash, DASH),
    opt(PropertyKey::Alpha, ALPHA),
    LEGEND_SETTING,
];

const BOXPLOT: &[PropSpec] = &[
    opt(PropertyKey::Fill, FILL),
    opt(PropertyKey::Stroke, STROKE),
    opt(PropertyKey::StrokeWidth, STROKE_WIDTH),
    opt(PropertyKey::Alpha, ALPHA),
    opt(PropertyKey::Width, &[Accept::Number]),
    opt(PropertyKey::Outliers, &[Accept::Bool]),
    LEGEND_SETTING,
];

const VIOLIN: &[PropSpec] = &[
    opt(PropertyKey::Bandwidth, &[Accept::Number]),
    opt(PropertyKey::N, &[Accept::Number]),
    opt(PropertyKey::Quantiles, &[Accept::NumberArray]),
    opt(
        PropertyKey::Side,
        &[Accept::Enum(&["both", "left", "right", "top", "bottom"])],
    ),
    opt(PropertyKey::Fill, FILL),
    opt(PropertyKey::Stroke, STROKE),
    opt(PropertyKey::StrokeWidth, STROKE_WIDTH),
    opt(PropertyKey::Alpha, ALPHA),
    opt(PropertyKey::Width, &[Accept::Number]),
    LEGEND_SETTING,
];

const SINA: &[PropSpec] = &[
    opt(PropertyKey::Bandwidth, &[Accept::Number]),
    opt(PropertyKey::N, &[Accept::Number]),
    opt(
        PropertyKey::Side,
        &[Accept::Enum(&["both", "left", "right", "top", "bottom"])],
    ),
    opt(PropertyKey::Fill, FILL),
    opt(PropertyKey::Alpha, ALPHA),
    opt(PropertyKey::Size, SIZE),
    opt(PropertyKey::Width, &[Accept::Number]),
    LEGEND_SETTING,
];

const RIBBON: &[PropSpec] = &[
    req(PropertyKey::Ymin, POS),
    req(PropertyKey::Ymax, POS),
    opt(PropertyKey::Fill, FILL),
    opt(PropertyKey::Stroke, STROKE),
    opt(PropertyKey::StrokeWidth, STROKE_WIDTH),
    opt(PropertyKey::Alpha, ALPHA),
    LEGEND_SETTING,
];

const TILE: &[PropSpec] = &[
    opt(PropertyKey::Fill, FILL),
    opt(PropertyKey::Stroke, STROKE),
    opt(PropertyKey::StrokeWidth, STROKE_WIDTH),
    opt(PropertyKey::Alpha, ALPHA),
    opt(PropertyKey::Width, &[Accept::Number]),
    opt(PropertyKey::Height, &[Accept::Number]),
    LEGEND_SETTING,
];

const HLINE: &[PropSpec] = &[
    req(PropertyKey::Y, &[Accept::Number]),
    opt(PropertyKey::Stroke, STROKE),
    opt(PropertyKey::StrokeWidth, STROKE_WIDTH),
    opt(PropertyKey::Dash, DASH),
    opt(PropertyKey::Alpha, ALPHA),
    opt(PropertyKey::Label, &[Accept::Str]),
    opt(
        PropertyKey::LabelPosition,
        &[Accept::Enum(&["start", "end"])],
    ),
    opt(PropertyKey::LabelShape, LABEL_SHAPE),
    opt(PropertyKey::LabelFill, &[Accept::Color]),
    opt(PropertyKey::LabelStroke, &[Accept::Color]),
    LEGEND_SETTING,
];

const VLINE: &[PropSpec] = &[
    req(PropertyKey::X, &[Accept::Number]),
    opt(PropertyKey::Stroke, STROKE),
    opt(PropertyKey::StrokeWidth, STROKE_WIDTH),
    opt(PropertyKey::Dash, DASH),
    opt(PropertyKey::Alpha, ALPHA),
    opt(PropertyKey::Label, &[Accept::Str]),
    opt(
        PropertyKey::LabelPosition,
        &[Accept::Enum(&["top", "bottom"])],
    ),
    opt(PropertyKey::LabelShape, LABEL_SHAPE),
    opt(PropertyKey::LabelFill, &[Accept::Color]),
    opt(PropertyKey::LabelStroke, &[Accept::Color]),
    LEGEND_SETTING,
];

const LABEL_SHAPE: &[Accept] = &[Accept::Enum(&["none", "circle", "square"])];

const RUG: &[PropSpec] = &[
    opt(PropertyKey::Sides, &[Accept::Str]),
    opt(PropertyKey::Stroke, STROKE),
    opt(PropertyKey::StrokeWidth, STROKE_WIDTH),
    opt(PropertyKey::Alpha, ALPHA),
    LEGEND_SETTING,
];

const AREA: &[PropSpec] = &[
    opt(PropertyKey::Baseline, &[Accept::Number]),
    opt(PropertyKey::Fill, FILL),
    opt(PropertyKey::Stroke, STROKE),
    opt(PropertyKey::StrokeWidth, STROKE_WIDTH),
    opt(PropertyKey::Alpha, ALPHA),
    opt(
        PropertyKey::Layout,
        &[Accept::Enum(&["identity", "stack", "fill"])],
    ),
    opt(PropertyKey::Group, GROUP),
    LEGEND_SETTING,
];

const TEXT: &[PropSpec] = &[
    req(PropertyKey::Label, &[Accept::Column, Accept::Str]),
    opt(PropertyKey::X, POS),
    opt(PropertyKey::Y, POS),
    opt(PropertyKey::Fill, FILL),
    opt(PropertyKey::Alpha, ALPHA),
    opt(PropertyKey::Size, SIZE),
    opt(
        PropertyKey::Anchor,
        &[Accept::Enum(&["start", "middle", "end"])],
    ),
    opt(PropertyKey::Dx, &[Accept::Column, Accept::Number]),
    opt(PropertyKey::Dy, &[Accept::Column, Accept::Number]),
    opt(PropertyKey::Nudge, POSITION_ADJUST),
    opt(PropertyKey::NudgeData, POSITION_ADJUST),
    opt(PropertyKey::Declutter, &[Accept::Bool]),
    opt(PropertyKey::Format, &[Accept::Str]),
    // Format a temporal `label:` column using the §19.4 named/custom model.
    opt(PropertyKey::TimeFormat, &[Accept::Str]),
    LEGEND_SETTING,
];

const LABEL: &[PropSpec] = &[
    req(PropertyKey::Label, &[Accept::Column, Accept::Str]),
    opt(PropertyKey::At, &[Accept::Enum(&["start", "end"])]),
    opt(PropertyKey::Group, GROUP),
    opt(PropertyKey::Fill, FILL),
    opt(PropertyKey::Alpha, ALPHA),
    opt(PropertyKey::Size, SIZE),
    opt(
        PropertyKey::Anchor,
        &[Accept::Enum(&["start", "middle", "end"])],
    ),
    opt(PropertyKey::Dx, &[Accept::Column, Accept::Number]),
    opt(PropertyKey::Dy, &[Accept::Column, Accept::Number]),
    opt(PropertyKey::Format, &[Accept::Str]),
    LEGEND_SETTING,
];

const IMAGE: &[PropSpec] = &[
    req(PropertyKey::Src, SRC),
    opt(PropertyKey::Alpha, ALPHA),
    opt(PropertyKey::Size, SIZE),
    opt(PropertyKey::Jitter, POSITION_ADJUST),
    opt(PropertyKey::Nudge, POSITION_ADJUST),
    opt(PropertyKey::NudgeData, POSITION_ADJUST),
    LEGEND_SETTING,
];

const GEO: &[PropSpec] = &[
    opt(PropertyKey::Fill, FILL),
    opt(PropertyKey::Stroke, STROKE),
    opt(PropertyKey::StrokeWidth, STROKE_WIDTH),
    opt(PropertyKey::Alpha, ALPHA),
    LEGEND_SETTING,
];

const GRATICULE: &[PropSpec] = &[
    opt(PropertyKey::Stroke, &[Accept::Color]),
    opt(PropertyKey::StrokeWidth, STROKE_WIDTH),
    opt(PropertyKey::Alpha, ALPHA),
    opt(PropertyKey::Step, &[Accept::Number]),
];

const DIRECTED: &[PropSpec] = &[
    opt(PropertyKey::Stroke, STROKE),
    opt(PropertyKey::StrokeWidth, STROKE_WIDTH),
    opt(PropertyKey::Dash, DASH),
    opt(PropertyKey::Alpha, ALPHA),
    LEGEND_SETTING,
];
const SEGMENT: &[PropSpec] = &[
    req(PropertyKey::X, POS),
    req(PropertyKey::Y, POS),
    req(PropertyKey::Xend, POS),
    req(PropertyKey::Yend, POS),
    opt(PropertyKey::Stroke, STROKE),
    opt(PropertyKey::StrokeWidth, STROKE_WIDTH),
    opt(PropertyKey::Dash, DASH),
    opt(PropertyKey::Alpha, ALPHA),
    LEGEND_SETTING,
];

const GEOMETRIES: &[GeometryDef] = &[
    geo(GeometryKind::Point, POINT),
    geo(GeometryKind::Line, LINE),
    geo(GeometryKind::Path, PATH),
    geo(GeometryKind::Bar, BAR),
    geo(GeometryKind::Rect, RECT),
    geo(GeometryKind::Histogram, HISTOGRAM),
    geo(GeometryKind::FreqPoly, FREQ_POLY),
    geo(GeometryKind::Bin2D, BIN2D),
    geo(GeometryKind::HexBin, HEXBIN),
    geo(GeometryKind::Smooth, SMOOTH),
    geo(GeometryKind::Boxplot, BOXPLOT),
    geo(GeometryKind::Violin, VIOLIN),
    geo(GeometryKind::Sina, SINA),
    geo(GeometryKind::Density, DENSITY),
    geo(GeometryKind::ErrorBar, ERROR_BAR),
    geo(GeometryKind::LineRange, LINE_RANGE),
    geo(GeometryKind::PointRange, POINT_RANGE),
    geo(GeometryKind::CrossBar, CROSS_BAR),
    geo(GeometryKind::Ribbon, RIBBON),
    geo(GeometryKind::Tile, TILE),
    geo(GeometryKind::HLine, HLINE),
    geo(GeometryKind::VLine, VLINE),
    geo(GeometryKind::Rug, RUG),
    geo(GeometryKind::Area, AREA),
    geo(GeometryKind::Text, TEXT),
    geo(GeometryKind::Label, LABEL),
    geo(GeometryKind::Image, IMAGE),
    geo(GeometryKind::Segment, SEGMENT),
    geo(GeometryKind::Arrow, DIRECTED),
    geo(GeometryKind::Interval, DIRECTED),
    geo(GeometryKind::Geo, GEO),
    geo(GeometryKind::Graticule, GRATICULE),
];

/// Declarative interaction property names accepted on geometries that support
/// them (spec §14.25). These are not in any geometry's `PropSpec` list because
/// they carry a distinct value shape (a column, an array of columns, or a
/// grouping key) handled directly during analysis.
pub const INTERACTION_PROPS: &[&str] = &["tooltip", "highlight"];

/// Whether a geometry accepts declarative interaction metadata (`tooltip`,
/// `highlight`; spec §14.25, §24.6).
///
/// Interaction metadata attaches to one filled mark per datum, so a per-mark
/// accessible `<title>` and highlight group attach cleanly. The supported set is
/// the per-datum filled marks: `Point`, `Image`, `Bar`, `Rect`, and `Tile`.
pub fn supports_interaction(kind: GeometryKind) -> bool {
    matches!(
        kind,
        GeometryKind::Point
            | GeometryKind::Image
            | GeometryKind::Bar
            | GeometryKind::Rect
            | GeometryKind::Tile
    )
}

/// Look up a geometry definition by exact (case-sensitive) name.
pub fn geometry(name: &str) -> Option<&'static GeometryDef> {
    GEOMETRIES.iter().find(|g| g.name == name)
}

/// All known geometry names, for suggestions and completion.
pub fn geometry_names() -> impl Iterator<Item = &'static str> {
    GEOMETRIES.iter().map(|g| g.name)
}

impl GeometryDef {
    pub fn prop(&self, name: &str) -> Option<&'static PropSpec> {
        self.props.iter().find(|p| p.name == name)
    }

    pub fn prop_names(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.props.iter().map(|p| p.name)
    }
}

/// Human-facing geometry documentation shared by LSP completion and hover.
pub fn geometry_doc(name: &str) -> &'static str {
    match name {
        "Point" => "Draws one marker per position, including both endpoints of a connection.",
        "Line" => "Draws connected line segments through row coordinates.",
        "Path" => "Connects positions in source order within each series unless an explicit order is supplied.",
        "Bar" => {
            "Draws bars as categorical bands or inset temporal slots, including grouped temporal slots, in the inherited Cartesian space."
        }
        "Rect" => "Draws rectangles from explicit bounds or extents in the space expression.",
        "Histogram" => "Bins one continuous vector and draws count bars.",
        "FreqPoly" => "Bins one continuous vector and connects bin centers.",
        "Bin2D" => "Bins two continuous dimensions into rectangles.",
        "HexBin" => "Bins two continuous dimensions into hexagons.",
        "Smooth" => "Draws a fitted smooth line over a two-dimensional space.",
        "Boxplot" => "Draws distribution summaries for grouped values.",
        "Violin" => "Draws KDE distributions per category, mirrored or one-sided.",
        "Sina" => "Draws observations with density-aware spread inside each category.",
        "Density" => "Draws a kernel density estimate over one continuous vector.",
        "ErrorBar" => "Lowers to IntervalSegments plus Segment rows with optional caps.",
        "LineRange" => "Lowers to IntervalSegments plus Segment rows without caps.",
        "PointRange" => "Lowers to IntervalSegments plus Segment, then Point.",
        "CrossBar" => "Lowers to IntervalRects plus Rect and IntervalMiddles plus Segment.",
        "Ribbon" => "Draws a band between lower and upper y values.",
        "Tile" => "Draws heatmap-style tiles in a two-dimensional space.",
        "HLine" => "Draws a horizontal reference line.",
        "VLine" => "Draws a vertical reference line.",
        "Rug" => "Draws marginal tick marks for observations.",
        "Area" => "Draws a filled area from a baseline to y values, optionally stacked by group.",
        "Text" => "Draws text labels in the inherited space.",
        "Label" => "Draws one terminal text label per series at the physical start or end.",
        "Image" => "Draws one local image per row in the inherited space.",
        "Interval" => "Draws a horizontal or vertical interval between the bounds of an extent.",
        "Arrow" => "Draws an arrow from the start of a connection to its end.",
        "Segment" => "Draws explicit line segments between endpoints.",
        "Geo" => "Draws geometry values in a spatial space.",
        "Graticule" => "Draws projected longitude/latitude grid lines in a spatial space.",
        _ => "Algraf geometry.",
    }
}

/// Human-facing property documentation shared by LSP completion, hover, and
/// signature help.
pub fn property_doc(name: &str) -> &'static str {
    match name {
        "steps" => "Ordered list of Split calls. Each subdivides the groups from the previous step.",
        "weight" => "Numeric column summed for each Split key within its parent. Omit for equal lengths.",
        "fill" => "Fill color setting or data column mapping.",
        "stroke" => "Stroke color setting or data column mapping.",
        "strokeWidth" => "Stroke width numeric setting.",
        "dash" => "Line dash style: `\"solid\"`, `\"dotted\"`, or `\"dashed\"`.",
        "alpha" => "Opacity setting or data column mapping.",
        "size" => "Point or text size, or a host column for glyph diameter.",
        "area" => "Nonnegative host quantity mapped to glyph disk area. Range values are radii in pixels.",
        "orderBy" => "Sort rows in ascending order by these columns within each series, preserving ties.",
        "missing" => "Use gap, omit or zero for missing observations in a series.",
        "shape" => "Point shape setting or data column mapping.",
        "src" => "Local image source path or string column mapping.",
        "group" => "Series grouping column, independent from color aesthetics.",
        "layout" => "Placement of groups. Histograms support stack, overlay and dodge. Bars and areas support identity, stack and fill.",
        "format" => "Numeric text format: `.0f`, `.1f`, `.2f`, `$.2f`, `.0%`, `.1%`, or `.2%`.",
        "radius" => "Categorical column mapping selecting concentric rings for a polar radial bar chart (theta: \"y\").",
        "stat" => "Geometry statistic option.",
        "bins" => "Histogram bin count.",
        "binWidth" => "Histogram bin width.",
        "boundary" => "Histogram bin boundary.",
        "closed" => "Histogram interval closure: `\"left\"` or `\"right\"`.",
        "interval" => "Calendar interval for temporal bins.",
        "bandwidth" => "Kernel density bandwidth.",
        "n" => "Number of kernel density grid points.",
        "quantiles" => "Violin quantile line positions.",
        "outliers" => "Render Boxplot points beyond the 1.5·IQR whiskers (boolean, default true).",
        "side" => "Distribution side: `\"both\"`, `\"left\"`, `\"right\"`, `\"top\"`, or `\"bottom\"`.",
        "orientation" => "Generated-axis or interval direction: `\"vertical\"` or `\"horizontal\"`.",
        "capWidth" => "ErrorBar cap width in position-axis data units.",
        "gradient" => "Continuous color gradient stops.",
        "style" => "Reusable `Style(...)` fragment applied at this argument position.",
        "timeFormat" => "Temporal label format: `\"iso-date\"`, `\"iso-minute\"`, or a chrono-style pattern.",
        "tickLabelAngle" => "Axis tick label rotation angle in degrees, from -90 to 90.",
        "position" => "Axis side: y `\"left\"`/`\"right\"`, x `\"top\"`/`\"bottom\"`.",
        "features" => "Source feature gates reserved for future language capabilities.",
        "version" => "Algraf source language version.",
        "base" => "Theme base: a built-in theme string or a bare document theme binding.",
        "xmin" => "Rectangle minimum x boundary.",
        "xmax" => "Rectangle maximum x boundary.",
        "ymin" => "Lower y boundary.",
        "ymax" => "Upper y boundary.",
        "method" => "Smooth fitting method: `\"lm\"` (linear) or `\"loess\"` (local regression).",
        "span" => "Loess neighborhood fraction in (0, 1]; larger values are smoother.",
        "se" => "Draw a confidence band around the smooth (boolean).",
        "curvature" => "CurveSample bend amount; negative values bend the opposite way.",
        "points" => "CurveSample vertices per source row, from 2 to 1024.",
        "lengthScale" => "Scale factor applied to VectorEndpoints lengths.",
        "width" => "Geometry width setting. On Tile this is a band-width fraction in (0, 1].",
        "height" => "Geometry height setting. On Tile this is a band-height fraction in (0, 1].",
        "legend" => "Whether this geometry layer contributes mapped aesthetic legends.",
        "baseline" => "Area or bar baseline.",
        "label" => "Text label or reference-line label.",
        "labelPosition" => "Reference-line label placement: VLine `\"top\"`/`\"bottom\"`, HLine `\"start\"`/`\"end\"`.",
        "labelShape" => "Reference-line callout badge shape: `\"none\"`, `\"circle\"`, or `\"square\"`.",
        "labelFill" => "Reference-line callout badge fill color.",
        "labelStroke" => "Reference-line callout badge border color.",
        "anchor" => "Text anchor: `\"start\"`, `\"middle\"`, or `\"end\"`.",
        "at" => "Terminal Label endpoint: `\"start\"` or `\"end\"`.",
        "dx" => "Horizontal text offset, in pixels: a number or a column mapping.",
        "dy" => "Vertical text offset, in pixels: a number or a column mapping.",
        "jitter" => "Deterministic point jitter as [x, y] in data units for continuous axes or band fractions for categorical axes.",
        "nudge" => "Pixel-space position offset as [dx, dy].",
        "nudgeData" => "Data-space position offset as [dx, dy] before scale mapping.",
        "declutter" => "Spread vertically-overlapping Text labels apart (boolean).",
        "taper" => {
            "Render a Line/Path with mapped strokeWidth as a filled tapered ribbon (boolean)."
        }
        "x" => "X position.",
        "y" => "Y position.",
        "xend" => "Segment end x position.",
        "yend" => "Segment end y position.",
        "sides" => "Rug sides setting.",
        "step" => {
            "Graticule line spacing in degrees (defaults to a value chosen from the map extent)."
        }
        "marginTop" => "Minimum top plot margin in pixels (floor over the computed margin).",
        "marginRight" => "Minimum right plot margin in pixels (floor over the computed margin).",
        "marginBottom" => "Minimum bottom plot margin in pixels (floor over the computed margin).",
        "marginLeft" => "Minimum left plot margin in pixels (floor over the computed margin).",
        "tooltip" => {
            "Declarative tooltip: a column or array of columns whose per-row values describe a mark. Inert metadata — never script."
        }
        "highlight" => {
            "Declarative highlight grouping key: a column whose value identifies marks that emphasize together on hover."
        }
        "event" => "The only supported event is `\"click\"`.",
        "emit" => "Column whose row value is emitted by a declarative event emitter.",
        _ => "Algraf argument.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::{GeometryKind, GEOMETRY_KINDS, PROPERTY_KEYS};

    #[test]
    fn every_geometry_kind_has_one_matching_registry_entry() {
        assert_eq!(GEOMETRIES.len(), GEOMETRY_KINDS.len());

        let mut names = std::collections::HashSet::new();
        let mut css_classes = std::collections::HashSet::new();
        for &kind in GEOMETRY_KINDS {
            let name = kind.display_name();
            assert_eq!(GeometryKind::from_name(name), Some(kind));
            let def = geometry(name).unwrap_or_else(|| panic!("{name} missing from registry"));
            assert_eq!(def.name, name);
            assert_eq!(def.kind, kind);
            assert!(names.insert(name), "duplicate geometry name {name}");
            assert!(
                css_classes.insert(kind.css_class()),
                "duplicate geometry CSS class {}",
                kind.css_class()
            );
        }
    }

    #[test]
    fn every_registry_property_resolves_to_its_typed_key() {
        // The registry derives `name` from `key.as_str()`, so a property's name
        // and typed key must always agree and round-trip through `from_name`.
        for geo in GEOMETRIES {
            for prop in geo.props {
                assert_eq!(prop.name, prop.key.as_str());
                assert_eq!(PropertyKey::from_name(prop.name), Some(prop.key));
            }
        }
    }

    #[test]
    fn property_key_as_str_round_trips() {
        for &key in PROPERTY_KEYS {
            assert_eq!(PropertyKey::from_name(key.as_str()), Some(key));
        }
    }

    #[test]
    fn property_key_spellings_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for &key in PROPERTY_KEYS {
            assert!(seen.insert(key.as_str()), "duplicate spelling {key:?}");
        }
    }

    #[test]
    fn theme_valid_args_are_name_base_plus_override_keys() {
        let mut expected = vec!["name", "base"];
        expected.extend(THEME_OVERRIDE_KEYS.iter().copied());

        assert_eq!(declaration_arg_names("Theme"), expected.as_slice());
        assert_eq!(
            THEME_DOC_ARGS
                .iter()
                .map(|arg| arg.name)
                .collect::<Vec<_>>(),
            expected
        );
    }

    fn theme_override_key_names_in_template(template: &str) -> Vec<&str> {
        let block = template
            .split("Theme override keys:")
            .nth(1)
            .expect("template has Theme override keys section");
        let fenced = block
            .split("```text")
            .nth(1)
            .and_then(|rest| rest.split("```").next())
            .expect("template has fenced Theme override key list");
        fenced.split_whitespace().collect()
    }

    #[test]
    fn theme_override_keys_are_documented_in_language_templates() {
        let registry_names = THEME_OVERRIDE_KEYS
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>();
        for (label, template) in [
            (
                "ALGRAF_LANGUAGE.md",
                include_str!("../../../crates/algraf-cli/templates/ALGRAF_LANGUAGE.md"),
            ),
            (
                "ALGRAF_LANG.md",
                include_str!("../../../crates/algraf-cli/templates/ALGRAF_LANG.md"),
            ),
        ] {
            let template_names = theme_override_key_names_in_template(template)
                .into_iter()
                .collect::<std::collections::BTreeSet<_>>();
            let missing = registry_names
                .difference(&template_names)
                .copied()
                .collect::<Vec<_>>();
            let extra = template_names
                .difference(&registry_names)
                .copied()
                .collect::<Vec<_>>();
            assert!(
                missing.is_empty() && extra.is_empty(),
                "{label} theme override keys drifted; missing: {missing:?}; extra: {extra:?}"
            );
        }
    }

    #[test]
    fn every_property_key_is_registered_or_builtin_special() {
        let mut seen = std::collections::HashSet::new();
        for geo in GEOMETRIES {
            for prop in geo.props {
                seen.insert(prop.key);
            }
        }
        for &key in PROPERTY_KEYS {
            assert!(
                seen.contains(&key),
                "{} is a PropertyKey but no geometry registry entry accepts it",
                key.as_str()
            );
        }
    }
}
