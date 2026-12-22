//! Theme bases, nested overrides, text attributes and legend placement.

use super::AxisPositionIr;

/// A resolved theme: an optional named base plus override values layered on top
/// (spec §20.1, §20.8).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ThemeIr {
    /// The named base theme (e.g. `"minimal"`), or `None` to inherit.
    pub base: Option<String>,
    /// Per-field overrides applied on top of the base.
    pub overrides: ThemeOverrides,
}

impl ThemeIr {
    /// A theme that only selects a named base, with no overrides.
    pub fn named(name: String) -> ThemeIr {
        ThemeIr {
            base: Some(name),
            overrides: ThemeOverrides::default(),
        }
    }
}

/// Source-level overrides for individual theme fields (spec §20.8). `None`
/// leaves the base theme's value unchanged.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ThemeOverrides {
    pub font_family: Option<String>,
    pub font_size: Option<f64>,
    pub background: Option<String>,
    pub plot_background: Option<String>,
    pub axis_color: Option<String>,
    pub grid_major_color: Option<String>,
    pub grid_major_width: Option<f64>,
    pub text_color: Option<String>,
    pub title_size: Option<f64>,
    pub point_size: Option<f64>,
    pub line_width: Option<f64>,
    pub grid: Option<bool>,
    /// Per-axis grid-line visibility defaults (spec §20.1 `gridX`/`gridY`).
    pub grid_x: Option<bool>,
    pub grid_y: Option<bool>,
    pub axes: Option<bool>,
    pub plot_title: Option<ThemeTextIr>,
    pub plot_subtitle: Option<ThemeTextIr>,
    pub plot_caption: Option<ThemeTextIr>,
    /// Style for the `source:` attribution line (spec §20.1 `plotSource`).
    pub plot_source: Option<ThemeTextIr>,
    pub axis_title: Option<ThemeTextIr>,
    pub axis_text: Option<ThemeTextIr>,
    pub axis_line: Option<ThemeLineIr>,
    pub axis_ticks: Option<ThemeLineIr>,
    pub axis_tick_length: Option<f64>,
    pub strip_text: Option<ThemeTextIr>,
    pub legend_title: Option<ThemeTextIr>,
    pub legend_text: Option<ThemeTextIr>,
    pub panel_background: Option<ThemeRectIr>,
    pub grid_major: Option<ThemeLineIr>,
    pub grid_minor: Option<ThemeLineIr>,
    pub legend_position: Option<LegendPositionIr>,
    pub legend_spacing: Option<f64>,
    /// Theme-level default y-axis side (spec §20.1 `axisYPosition`).
    pub axis_y_position: Option<AxisPositionIr>,
    /// Theme-level default x-axis side (spec §20.1 `axisXPosition`).
    pub axis_x_position: Option<AxisPositionIr>,
}

impl ThemeOverrides {
    /// Layer `other` on top of this override set. Only fields explicitly set in
    /// `other` replace existing values.
    pub fn merge_from(&mut self, other: &ThemeOverrides) {
        macro_rules! merge_fields {
            ($($field:ident),+ $(,)?) => {
                $(
                    if other.$field.is_some() {
                        self.$field = other.$field.clone();
                    }
                )+
            };
        }

        // A shorthand in a later layer takes precedence over an earlier
        // element. In the same layer element fields still win, as in Theme.
        macro_rules! reset_on {
            ($shorthand:ident, $field:ident, $($element:ident),+) => {
                if other.$shorthand.is_some() {
                    $(if let Some(element) = &mut self.$element { element.$field = None; })+
                }
            };
        }
        reset_on!(
            font_family,
            font_family,
            plot_title,
            plot_subtitle,
            plot_caption,
            plot_source,
            axis_title,
            axis_text,
            strip_text,
            legend_title,
            legend_text
        );
        reset_on!(
            text_color,
            fill,
            plot_title,
            plot_subtitle,
            plot_caption,
            plot_source,
            axis_title,
            axis_text,
            strip_text,
            legend_title,
            legend_text
        );
        reset_on!(
            font_size,
            size,
            plot_subtitle,
            plot_caption,
            axis_title,
            axis_text,
            strip_text,
            legend_title,
            legend_text
        );
        reset_on!(title_size, size, plot_title);
        reset_on!(axis_color, stroke, axis_line, axis_ticks);
        reset_on!(grid_major_color, stroke, grid_major);
        reset_on!(grid_major_width, stroke_width, grid_major);
        reset_on!(plot_background, fill, panel_background);

        macro_rules! merge_elements {
            ($($field:ident),+) => {
                $(if let Some(source) = &other.$field {
                    self.$field.get_or_insert_with(Default::default).merge_from(source);
                })+
            };
        }
        merge_elements!(
            plot_title,
            plot_subtitle,
            plot_caption,
            plot_source,
            axis_title,
            axis_text,
            strip_text,
            legend_title,
            legend_text,
            axis_line,
            axis_ticks,
            grid_major,
            grid_minor,
            panel_background
        );
        merge_fields!(
            font_family,
            font_size,
            background,
            plot_background,
            axis_color,
            grid_major_color,
            grid_major_width,
            text_color,
            title_size,
            point_size,
            line_width,
            grid,
            grid_x,
            grid_y,
            axes,
            axis_tick_length,
            legend_position,
            legend_spacing,
            axis_y_position,
            axis_x_position,
        );
    }
}

macro_rules! theme_element_merge {
    ($kind:ty, $($field:ident),+) => {
        impl $kind {
            fn merge_from(&mut self, source: &Self) {
                $(if source.$field.is_some() {
                    self.$field.clone_from(&source.$field);
                })+
            }
        }
    };
}
theme_element_merge!(
    ThemeTextIr,
    font_family,
    size,
    fill,
    weight,
    style,
    align,
    hidden
);
theme_element_merge!(ThemeLineIr, stroke, stroke_width, dash);
theme_element_merge!(ThemeRectIr, fill, stroke, stroke_width);

/// A structured `Text(...)` theme-element override. Each field is optional so
/// source can override one text property without restating the inherited style.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ThemeTextIr {
    pub font_family: Option<String>,
    pub size: Option<f64>,
    pub fill: Option<String>,
    /// Font weight (spec §20.8, since 0.83.0).
    pub weight: Option<FontWeightIr>,
    /// Font style (spec §20.8, since 0.83.0).
    pub style: Option<FontStyleIr>,
    /// Horizontal alignment of the text block (spec §20.8, since 0.83.0).
    pub align: Option<TextAlignIr>,
    /// When `true`, the text element is suppressed entirely (spec §20.8, since
    /// 0.83.0).
    pub hidden: Option<bool>,
}

/// Font weight for a theme text token (spec §20.8). `Numeric` holds an SVG
/// weight in the `100`–`900` range (multiples of `100`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FontWeightIr {
    #[default]
    Normal,
    Bold,
    Numeric(u16),
}

impl FontWeightIr {
    /// The SVG `font-weight` attribute value, or `None` when the weight is the
    /// default `normal` (so no attribute is emitted and output stays byte-stable).
    pub fn svg_attr(self) -> Option<String> {
        match self {
            FontWeightIr::Normal => None,
            FontWeightIr::Bold => Some("bold".to_string()),
            FontWeightIr::Numeric(n) => Some(n.to_string()),
        }
    }
}

/// Font style for a theme text token (spec §20.8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FontStyleIr {
    #[default]
    Normal,
    Italic,
}

impl FontStyleIr {
    /// The SVG `font-style` attribute value, or `None` for the default upright
    /// style.
    pub fn svg_attr(self) -> Option<&'static str> {
        match self {
            FontStyleIr::Normal => None,
            FontStyleIr::Italic => Some("italic"),
        }
    }
}

/// Horizontal alignment of a theme text block (spec §20.8). `start`/`middle`/
/// `end` are accepted as synonyms of `left`/`center`/`right`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextAlignIr {
    #[default]
    Left,
    Center,
    Right,
}

impl TextAlignIr {
    pub fn as_str(self) -> &'static str {
        match self {
            TextAlignIr::Left => "left",
            TextAlignIr::Center => "center",
            TextAlignIr::Right => "right",
        }
    }
}

/// A structured `Line(...)` theme-element override.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ThemeLineIr {
    pub stroke: Option<String>,
    pub stroke_width: Option<f64>,
    pub dash: Option<String>,
}

/// A structured `Rect(...)` theme-element override.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ThemeRectIr {
    pub fill: Option<String>,
    pub stroke: Option<String>,
    pub stroke_width: Option<f64>,
}

/// Deterministic legend placement requested by the active theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LegendPositionIr {
    #[default]
    Right,
    Bottom,
    Top,
    Left,
}

impl LegendPositionIr {
    pub fn as_str(self) -> &'static str {
        match self {
            LegendPositionIr::Right => "right",
            LegendPositionIr::Bottom => "bottom",
            LegendPositionIr::Top => "top",
            LegendPositionIr::Left => "left",
        }
    }
}
