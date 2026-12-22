//! Coordinate modes, projections, view bounds and spatial mark restrictions.

use super::*;

impl Analyzer<'_> {
    /// Read the optional `projection:` argument of a space as a string literal
    /// (spec §16.14). The string's validity (alias or PROJ form) is checked at
    /// render time, where the projection registry lives (`E1802`).
    pub(super) fn space_projection(&mut self, space: &SpaceBlock) -> Option<String> {
        let arg = space
            .args()
            .into_iter()
            .find(|a| a.key().as_deref() == Some("projection"))?;
        match arg.value() {
            Some(ValueExpr::Literal(lit)) if lit.kind() == Some(LiteralKind::String) => {
                Some(string_value(&lit.text().unwrap_or_default()))
            }
            Some(value) => {
                self.diag(Diagnostic::error(
                    codes::E1802,
                    "`projection` expects a string literal (an alias or a `+proj=…` string)",
                    node_span(value.syntax()),
                ));
                None
            }
            None => None,
        }
    }

    /// Read Cartesian coordinate-view controls (`zoomX`, `zoomY`, and
    /// `aspect`). They affect rendering after stat materialization and are
    /// ignored for polar or spatial spaces.
    pub(super) fn space_view(
        &mut self,
        space: &SpaceBlock,
        coords: &CoordsIr,
        has_projection: bool,
    ) -> CoordinateViewIr {
        if matches!(coords, CoordsIr::Polar { .. }) || has_projection {
            return CoordinateViewIr::default();
        }
        let args = space.args();
        CoordinateViewIr {
            zoom_x: self.space_zoom_arg(&args, "zoomX"),
            zoom_y: self.space_zoom_arg(&args, "zoomY"),
            aspect: self.space_aspect_arg(&args),
        }
    }

    fn space_zoom_arg(&mut self, args: &[Arg], key: &str) -> Option<AxisViewDomainIr> {
        let arg = args.iter().find(|a| a.key().as_deref() == Some(key))?;
        let value = arg.value()?;
        let Some(bounds) = self.view_bounds(&value) else {
            self.diag(Diagnostic::error(
                codes::E1204,
                format!("`{key}` expects [min, max] with numbers, temporal literals, or null"),
                node_span(value.syntax()),
            ));
            return None;
        };
        Some(AxisViewDomainIr {
            min: bounds[0],
            max: bounds[1],
        })
    }

    fn space_aspect_arg(&mut self, args: &[Arg]) -> Option<f64> {
        let arg = args.iter().find(|a| a.key().as_deref() == Some("aspect"))?;
        match arg.value() {
            Some(ValueExpr::Literal(lit)) if lit.kind() == Some(LiteralKind::Number) => {
                let value = lit
                    .text()
                    .and_then(|t| t.parse::<f64>().ok())
                    .unwrap_or(0.0);
                if value.is_finite() && value > 0.0 {
                    Some(value)
                } else {
                    self.diag(Diagnostic::error(
                        codes::E1204,
                        "`aspect` expects a positive finite number",
                        node_span(lit.syntax()),
                    ));
                    None
                }
            }
            Some(value) => {
                self.diag(Diagnostic::error(
                    codes::E1204,
                    "`aspect` expects a positive finite number",
                    node_span(value.syntax()),
                ));
                None
            }
            None => None,
        }
    }

    fn view_bounds(&mut self, value: &ValueExpr) -> Option<[Option<f64>; 2]> {
        let ValueExpr::Array(array) = value else {
            return None;
        };
        let elems = array.values();
        if elems.len() != 2 {
            return None;
        }
        let mut out = [None, None];
        for (index, elem) in elems.iter().enumerate() {
            match elem {
                ValueExpr::Literal(lit) => match lit.kind() {
                    Some(LiteralKind::Number) => {
                        let n = lit.text().and_then(|t| t.parse::<f64>().ok())?;
                        if !n.is_finite() {
                            return None;
                        }
                        out[index] = Some(n);
                    }
                    Some(LiteralKind::Null) => out[index] = None,
                    _ => return None,
                },
                ValueExpr::Call(call) => {
                    out[index] = Some(self.temporal_view_bound(call)? as f64);
                }
                _ => return None,
            }
        }
        Some(out)
    }

    fn temporal_view_bound(&mut self, call: &algraf_syntax::ast::CallValue) -> Option<i64> {
        let name = call.name().unwrap_or_default();
        let require_date = match name.as_str() {
            "date" => true,
            "datetime" => false,
            _ => return None,
        };
        let span = node_span(call.syntax());
        let args = call.args();
        let text = match args.first() {
            Some(arg) if args.len() == 1 && arg.key().is_none() => match arg.value() {
                Some(ValueExpr::Literal(lit)) if lit.kind() == Some(LiteralKind::String) => {
                    string_value(&lit.text().unwrap_or_default())
                }
                _ => {
                    self.diag(Diagnostic::error(
                        codes::E1017,
                        format!("`{name}(...)` expects a single quoted temporal string"),
                        span,
                    ));
                    return None;
                }
            },
            _ => {
                self.diag(Diagnostic::error(
                    codes::E1017,
                    format!("`{name}(...)` expects a single quoted temporal string"),
                    span,
                ));
                return None;
            }
        };
        match parse_temporal_literal(&text, require_date) {
            Some(micros) => Some(micros),
            None => {
                self.diag(Diagnostic::error(
                    codes::E1017,
                    format!(
                        "{text:?} is not a recognized {} literal",
                        if require_date { "date" } else { "datetime" }
                    ),
                    span,
                ));
                None
            }
        }
    }

    /// Read and validate the polar coordinate arguments of a space (spec §4.2,
    /// §16.16): `coords` (`"cartesian"` default | `"polar"`), `theta` (`"x"`
    /// default | `"y"`), and `innerRadius` (a fraction in `[0, 1)`). Cartesian is
    /// returned for any non-polar or invalid configuration so rendering is
    /// unaffected. A spatial (projected) space ignores `coords` — combining polar
    /// with geographic projections is deferred.
    pub(super) fn space_coords(
        &mut self,
        space: &SpaceBlock,
        frame: &FrameIr,
        has_projection: bool,
    ) -> CoordsIr {
        let args = space.args();
        let Some(coords_arg) = args.iter().find(|a| a.key().as_deref() == Some("coords")) else {
            return CoordsIr::Cartesian;
        };
        let (coords_value, value_span) = match coords_arg.value() {
            Some(ValueExpr::Literal(lit)) if lit.kind() == Some(LiteralKind::String) => (
                string_value(&lit.text().unwrap_or_default()),
                node_span(lit.syntax()),
            ),
            Some(value) => {
                self.diag(Diagnostic::error(
                    codes::E1901,
                    "`coords` expects a string literal: \"cartesian\" or \"polar\"",
                    node_span(value.syntax()),
                ));
                return CoordsIr::Cartesian;
            }
            None => return CoordsIr::Cartesian,
        };
        match coords_value.as_str() {
            "cartesian" => CoordsIr::Cartesian,
            "polar" => {
                if has_projection {
                    // Polar + geographic projection is deferred (spec §16.15);
                    // the projection wins and the space stays spatial.
                    return CoordsIr::Cartesian;
                }
                let theta = self.polar_theta(&args);
                let inner_radius = self.polar_inner_radius(&args);
                let start_angle = self.polar_start_angle(&args);
                let direction = self.polar_direction(&args);
                // A facet places a plane. Only the placed axes go through the transform.
                match frame {
                    FrameIr::Nested { outer, inner } if !matches!((outer.as_ref(), inner.as_ref()), (FrameIr::Cartesian(axes), FrameIr::Vector(_)) if axes.len()==2) =>
                    {
                        self.diag(Diagnostic::error(
                            codes::E1904,
                            "polar coordinates require a vector or a plane per panel",
                            value_span,
                        ));
                        CoordsIr::Cartesian
                    }
                    FrameIr::Invalid => CoordsIr::Cartesian,
                    _ => CoordsIr::Polar {
                        theta,
                        inner_radius,
                        start_angle,
                        direction,
                    },
                }
            }
            _ => {
                self.diag(Diagnostic::error(
                    codes::E1901,
                    format!("unknown coordinate system {coords_value:?}; expected \"cartesian\" or \"polar\""),
                    value_span,
                ));
                CoordsIr::Cartesian
            }
        }
    }

    /// Read the `theta:` argument (`"x"` default | `"y"`), selecting which frame
    /// axis maps to the angle under a polar transform (spec §16.16).
    fn polar_theta(&mut self, args: &[Arg]) -> PolarThetaIr {
        let Some(arg) = args.iter().find(|a| a.key().as_deref() == Some("theta")) else {
            return PolarThetaIr::X;
        };
        match arg.value() {
            Some(ValueExpr::Literal(lit)) if lit.kind() == Some(LiteralKind::String) => {
                match string_value(&lit.text().unwrap_or_default()).as_str() {
                    "x" => PolarThetaIr::X,
                    "y" => PolarThetaIr::Y,
                    other => {
                        self.diag(Diagnostic::error(
                            codes::E1902,
                            format!("`theta` must be \"x\" or \"y\", not {other:?}"),
                            node_span(lit.syntax()),
                        ));
                        PolarThetaIr::X
                    }
                }
            }
            Some(value) => {
                self.diag(Diagnostic::error(
                    codes::E1902,
                    "`theta` expects a string literal: \"x\" or \"y\"",
                    node_span(value.syntax()),
                ));
                PolarThetaIr::X
            }
            None => PolarThetaIr::X,
        }
    }

    /// Read the `innerRadius:` argument: a numeric literal in `[0, 1)` (a fraction
    /// of the maximum radius; `0` = pie, `> 0` = donut, spec §16.16).
    fn polar_inner_radius(&mut self, args: &[Arg]) -> f64 {
        let Some(arg) = args
            .iter()
            .find(|a| a.key().as_deref() == Some("innerRadius"))
        else {
            return 0.0;
        };
        match arg.value() {
            Some(ValueExpr::Literal(lit)) if lit.kind() == Some(LiteralKind::Number) => {
                match lit.text().and_then(|t| t.parse::<f64>().ok()) {
                    Some(value) if (0.0..1.0).contains(&value) => value,
                    _ => {
                        self.diag(Diagnostic::error(
                            codes::E1903,
                            "`innerRadius` must be a number in [0, 1)",
                            node_span(lit.syntax()),
                        ));
                        0.0
                    }
                }
            }
            Some(value) => {
                self.diag(Diagnostic::error(
                    codes::E1903,
                    "`innerRadius` expects a numeric literal in [0, 1)",
                    node_span(value.syntax()),
                ));
                0.0
            }
            None => 0.0,
        }
    }

    /// Read the `startAngle:` argument: a finite numeric literal in degrees,
    /// clockwise from 12 o'clock, placing the theta-domain minimum. The default
    /// `0` reproduces the fixed 12-o'clock origin of earlier versions (spec
    /// §16.16). Accepts the full `[-360, 360]` range so any orientation is
    /// expressible.
    fn polar_start_angle(&mut self, args: &[Arg]) -> f64 {
        let Some(arg) = args
            .iter()
            .find(|a| a.key().as_deref() == Some("startAngle"))
        else {
            return 0.0;
        };
        match arg.value() {
            Some(ValueExpr::Literal(lit)) if lit.kind() == Some(LiteralKind::Number) => {
                match lit.text().and_then(|t| t.parse::<f64>().ok()) {
                    Some(value) if value.is_finite() && (-360.0..=360.0).contains(&value) => value,
                    _ => {
                        self.diag(Diagnostic::error(
                            codes::E1909,
                            "`startAngle` must be a finite number of degrees in [-360, 360]",
                            node_span(lit.syntax()),
                        ));
                        0.0
                    }
                }
            }
            Some(value) => {
                self.diag(Diagnostic::error(
                    codes::E1909,
                    "`startAngle` expects a numeric literal in degrees",
                    node_span(value.syntax()),
                ));
                0.0
            }
            None => 0.0,
        }
    }

    /// Read the `direction:` argument (`"clockwise"` default |
    /// `"counterclockwise"`), selecting the angular sweep sense (spec §16.16).
    fn polar_direction(&mut self, args: &[Arg]) -> PolarDirectionIr {
        let Some(arg) = args
            .iter()
            .find(|a| a.key().as_deref() == Some("direction"))
        else {
            return PolarDirectionIr::Clockwise;
        };
        match arg.value() {
            Some(ValueExpr::Literal(lit)) if lit.kind() == Some(LiteralKind::String) => {
                match string_value(&lit.text().unwrap_or_default()).as_str() {
                    "clockwise" => PolarDirectionIr::Clockwise,
                    "counterclockwise" => PolarDirectionIr::CounterClockwise,
                    other => {
                        self.diag(Diagnostic::error(
                            codes::E1910,
                            format!(
                                "`direction` must be \"clockwise\" or \"counterclockwise\", not {other:?}"
                            ),
                            node_span(lit.syntax()),
                        ));
                        PolarDirectionIr::Clockwise
                    }
                }
            }
            Some(value) => {
                self.diag(Diagnostic::error(
                    codes::E1910,
                    "`direction` expects a string literal: \"clockwise\" or \"counterclockwise\"",
                    node_span(value.syntax()),
                ));
                PolarDirectionIr::Clockwise
            }
            None => PolarDirectionIr::Clockwise,
        }
    }

    /// Validate `Geo` marks against their space frame (spec §16.14, §14.x). A
    /// `Geo` mark requires a spatial space: its frame must be a single geometry
    /// column. A single non-geometry column is `E1801`; a planar (multi-axis)
    /// frame is `E1804`.
    pub(super) fn check_spatial_geometries<'a>(
        &mut self,
        geometries: impl Iterator<Item = &'a GeometryIr>,
        frame: &FrameIr,
        has_projection: bool,
    ) {
        for geo in geometries {
            match geo.kind {
                GeometryKind::Geo => self.check_geo_mark(frame, geo.span),
                GeometryKind::Graticule => {
                    self.check_graticule_mark(frame, has_projection, geo.span)
                }
                _ => {}
            }
        }
    }

    /// A `Geo` mark requires a single geometry column (spec §14.23).
    fn check_geo_mark(&mut self, frame: &FrameIr, span: algraf_core::Span) {
        match frame {
            FrameIr::Vector(col) if col.dtype == DataType::Geometry => {}
            // The column was already reported as unknown (E1101); avoid a
            // confusing second diagnostic.
            FrameIr::Vector(col) if col.dtype == DataType::Unknown => {}
            FrameIr::Vector(_) => self.diag(Diagnostic::error(
                codes::E1801,
                "a spatial space requires a geometry column; \
                 `Geo` must be used in a `Space(geom)` over a geometry column",
                span,
            )),
            FrameIr::Invalid => {}
            _ => self.diag(Diagnostic::error(
                codes::E1804,
                "`Geo` mark requires a spatial space (a `Space` over a geometry column), \
                 not a planar Cartesian space",
                span,
            )),
        }
    }

    /// A `Graticule` mark requires a spatial space: a geometry-column frame, or a
    /// planar frame with a declared `projection:` (spec §14.24).
    fn check_graticule_mark(
        &mut self,
        frame: &FrameIr,
        has_projection: bool,
        span: algraf_core::Span,
    ) {
        let spatial = has_projection
            || matches!(frame, FrameIr::Vector(col) if col.dtype == DataType::Geometry);
        // Unknown columns / invalid frames already produced their own diagnostic.
        let suppressed = matches!(frame, FrameIr::Invalid)
            || matches!(frame, FrameIr::Vector(col) if col.dtype == DataType::Unknown);
        if !spatial && !suppressed {
            self.diag(Diagnostic::error(
                codes::E1804,
                "`Graticule` mark requires a spatial space (a geometry column \
                 or a space with a declared `projection:`)",
                span,
            ));
        }
    }
}
