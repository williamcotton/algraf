//! Author-facing transform signatures. Semantic analysis owns column
//! resolution, schema construction and context-sensitive validation.
use super::ArgDoc;
use crate::StatKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    Any,
    Numeric,
    Continuous,
    Scalar,
    Geometry,
}

impl Input {
    pub fn accepts(self, ty: algraf_data::DataType) -> bool {
        use algraf_data::DataType;
        ty == DataType::Unknown
            || match self {
                Self::Any => true,
                Self::Numeric => matches!(ty, DataType::Integer | DataType::Float),
                Self::Continuous => ty.is_continuous() || ty == DataType::Temporal,
                Self::Scalar => !ty.is_geometry(),
                Self::Geometry => ty.is_geometry(),
            }
    }
    pub fn description(self) -> &'static str {
        match self {
            Self::Any => "Column",
            Self::Numeric => "Numeric column",
            Self::Continuous => "Numeric or temporal column",
            Self::Scalar => "Scalar column",
            Self::Geometry => "Geometry column",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Derive(StatKind),
    Nested { parent: StatKind, key: &'static str },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Constraint {
    Required(&'static str),
    ExactlyOne(&'static [&'static str]),
    LastInputOrKey(&'static str),
    RepeatLast,
}

#[derive(Debug)]
pub struct Transform {
    pub name: &'static str,
    pub role: Role,
    pub description: &'static str,
    pub example: &'static str,
    pub inputs: &'static [(&'static str, Input)],
    pub args: &'static [ArgDoc],
    pub keys: &'static [&'static str],
    pub constraints: &'static [Constraint],
}

impl Transform {
    pub fn parameters(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.inputs
            .iter()
            .map(|(name, _)| *name)
            .chain(self.keys.iter().copied())
    }
    pub fn help(&self, key: &str) -> Option<&'static str> {
        self.args
            .iter()
            .find(|a| a.name == key)
            .map(|a| a.doc)
            .or_else(|| {
                self.inputs
                    .iter()
                    .find(|(n, _)| *n == key)
                    .map(|(_, ty)| ty.description())
            })
    }
    /// Literal choices that can be inserted directly into a named slot.
    pub fn suggestions(&self, key: &str) -> &'static [&'static str] {
        if !self.keys.contains(&key) {
            return &[];
        }
        match key {
            "orientation" => &["\"vertical\"", "\"horizontal\""],
            "direction" => &["\"hv\"", "\"vh\""],
            "interval" => &[
                "\"minute\"",
                "\"hour\"",
                "\"day\"",
                "\"week\"",
                "\"month\"",
                "\"quarter\"",
                "\"year\"",
            ],
            "closed" => &["\"left\"", "\"right\""],
            "method" => &["\"lm\"", "\"loess\""],
            "se" | "reference" => &["true", "false"],
            "distribution" => &["\"normal\""],
            "predicate" => &["\"within\""],
            "reducer" => {
                const SUMMARY: &[&str] = &[
                    "\"count\"",
                    "\"mean\"",
                    "\"min\"",
                    "\"max\"",
                    "\"sum\"",
                    "\"median\"",
                    "\"mean_se\"",
                ];
                if matches!(
                    self.role,
                    Role::Derive(StatKind::Summary | StatKind::SummaryBin)
                ) {
                    SUMMARY
                } else {
                    &SUMMARY[..6]
                }
            }
            "width" if self.name == "JitterPoints" => &["0.2"],
            "width" => &["0.8"],
            "height" => &["0.2"],
            "capWidth" => &["0.4"],
            "lengthScale" => &["1"],
            "curvature" => &["0.35"],
            "points" => &["16"],
            "bins" | "binWidth" | "boundary" => &["30"],
            _ => &[],
        }
    }
    pub fn allows(&self, key: &str, present: &[String]) -> bool {
        self.keys.contains(&key)
            && !present.iter().any(|item| item == key)
            && !self.constraints.iter().any(|c| {
                matches!(c,Constraint::ExactlyOne(keys)
            if keys.contains(&key) && present.iter().any(|p|keys.contains(&p.as_str())))
            })
    }
}

// Generate the borrowed key slice needed by existing clients from the
// same arguments used in the documentation. No runtime string interning.
macro_rules! transform {
    ($name:literal, $role:expr, $description:literal, $example:literal,
     [$($slot:literal : $ty:ident),*], [$($constraint:expr),*],
     [$($key:literal => ($form:literal,$default:expr,$help:literal)),* $(,)?]) => {
        Transform {
            name: $name, role: $role, description:$description, example:$example,
            inputs: &[$(($slot, Input::$ty)),*], constraints: &[$($constraint),*],
            args: &[$(ArgDoc{name:$key,value:$form,default:$default,doc:$help}),*],
            keys: &[$($key),*]
        }
    }
}

pub const TRANSFORMS: &[Transform] = &[
    transform!(
        "Bin", Role::Derive(StatKind::Bin),
        "Derives one-dimensional bin boundaries and counts.",
        "Derive bins = Bin(value, bins: 30)",
        ["value": Continuous], [],
        [
            "bins" => ("number ≥ 1", Some("30"), "Requested bin count. Use instead of binWidth or interval."),
            "binWidth" => ("positive number", None, "Fixed bin width in data units."),
            "boundary" => ("number", None, "Place a bin boundary at this value."),
            "closed" => ("left or right", Some("left"), "Choose the included edge."),
            "interval" => ("calendar interval", None, "Choose a calendar unit for temporal input."),
        ]
    ),
    transform!(
        "Smooth", Role::Derive(StatKind::Smooth),
        "Supply x and y columns before method, span or se. Derive fitted rows for linear or loess smoothing.",
        "Derive trend = Smooth(x, y, method: \"lm\")",
        ["x": Numeric, "y": Numeric], [],
        [
            "method" => ("lm or loess", Some("lm"), "Fit a linear model or local regression."),
            "span" => ("number in (0, 1]", None, "Fraction of neighbors for loess."),
            "se" => ("boolean", Some("false"), "Include confidence band columns."),
        ]
    ),
    transform!(
        "Partition", Role::Derive(StatKind::Partition),
        "Subdivide the unit square into treemap cells. Returns the step keys, x0, x1, y0, y1, midx and midy.",
        "Derive cells = Partition(steps: [Split(x: group), Split(y: name, weight: value)])",
        [], [Constraint::Required("steps")],
        [
            "steps" => ("nonempty list of Split calls", None, "Apply the ordered subdivisions inside each parent."),
        ]
    ),
    transform!(
        "Split", Role::Nested { parent: StatKind::Partition, key: "steps" },
        "Divide each parent by one x or y key in first-seen order. Use equal shares or sum a weight column within each key.",
        "Split(x: group, weight: value)",
        [], [Constraint::ExactlyOne(&["x","y"])],
        [
            "x" => ("scalar column", None, "Divide horizontally. Specify exactly one of x and y."),
            "y" => ("scalar column", None, "Divide vertically. Specify exactly one of x and y."),
            "weight" => ("numeric column", Some("equal shares"), "Sum nonnegative weights within each child."),
        ]
    ),
    transform!(
        "Distinct", Role::Derive(StatKind::Distinct),
        "Derives first-retained distinct source rows by the input columns.",
        "Derive unique = Distinct(species, island)",
        ["column": Any], [Constraint::RepeatLast],
        []
    ),
    transform!(
        "Ecdf", Role::Derive(StatKind::Ecdf),
        "Derives empirical cumulative distribution vertices with x and y columns.",
        "Derive ecdf = Ecdf(latency_ms)",
        ["value": Numeric], [],
        []
    ),
    transform!(
        "Qq", Role::Derive(StatKind::Qq),
        "Derives normal QQ sample and theoretical quantile rows.",
        "Derive qq = Qq(residual, distribution: \"normal\")",
        ["value": Numeric], [],
        [
            "distribution" => ("normal", Some("normal"), "Reference distribution for the theoretical quantiles."),
            "reference" => ("boolean", Some("true"), "Include reference line endpoints."),
        ]
    ),
    transform!(
        "Summary", Role::Derive(StatKind::Summary),
        "Aggregates a value column, optionally by grouping columns.",
        "Derive means = Summary(outcome, by: [group], reducer: \"mean_se\")",
        ["value": Any], [],
        [
            "by" => ("list of columns", None, "Group independently by these keys."),
            "reducer" => ("count, mean, min, max, sum, median or mean_se", Some("mean"), "Use count for nonnumeric input. With mean_se the result includes uncertainty bounds."),
        ]
    ),
    transform!(
        "SummaryBin", Role::Derive(StatKind::SummaryBin),
        "Aggregates values in deterministic bins over a continuous x column.",
        "Derive bins = SummaryBin(x, value, bins: 12)",
        ["x": Numeric, "value": Numeric], [],
        [
            "by" => ("list of columns", None, "Group independently by these keys."),
            "bins" => ("number ≥ 1", Some("30"), "Number of equal-width bins."),
            "binWidth" => ("positive number", None, "Use a fixed bin width."),
            "boundary" => ("number", None, "Anchor a bin edge at this value."),
            "closed" => ("left or right", Some("left"), "Choose the included edge."),
            "reducer" => ("count, mean, min, max, sum, median or mean_se", Some("mean"), "With mean_se the result includes uncertainty bounds."),
        ]
    ),
    transform!(
        "Cut", Role::Derive(StatKind::Cut),
        "Derives a binned class column from numeric break values.",
        "Derive classes = Cut(score, breaks: [0, 50, 80], labels: [\"low\", \"mid\", \"high\"])",
        ["value": Numeric], [Constraint::Required("breaks")],
        [
            "breaks" => ("ordered numbers", None, "Strictly increasing boundaries for the classes."),
            "labels" => ("list of strings", None, "Name each class in order."),
            "output" => ("string", Some("input name with _class suffix"), "Name the new class column."),
        ]
    ),
    transform!(
        "Centroid", Role::Derive(StatKind::Centroid),
        "Derives centroid geometries from a geometry column.",
        "Derive points = Centroid(geom)",
        ["geom": Geometry], [],
        []
    ),
    transform!(
        "Simplify", Role::Derive(StatKind::Simplify),
        "Derives simplified geometries from a geometry column.",
        "Derive simple = Simplify(geom, tolerance: 0.01)",
        ["geom": Geometry], [],
        [
            "tolerance" => ("nonnegative number", None, "Simplification tolerance in input coordinates."),
        ]
    ),
    transform!(
        "SpatialJoin", Role::Derive(StatKind::SpatialJoin),
        "Joins point geometries to a chart-scoped polygon table.",
        "Derive joined = SpatialJoin(point_geom, table: regions)",
        ["point_geom": Geometry], [Constraint::Required("table")],
        [
            "table" => ("table name", None, "Select a chart-scoped polygon table."),
            "predicate" => ("within", Some("within"), "Match points contained in the polygon."),
        ]
    ),
    transform!(
        "StepVertices", Role::Derive(StatKind::StepVertices),
        "Expands source x/y rows into orthogonal Path vertices.",
        "Derive steps = StepVertices(x, y, direction: \"hv\")",
        ["x": Scalar, "y": Scalar], [],
        [
            "direction" => ("hv or vh", Some("hv"), "Step horizontally then vertically, or reverse that order."),
        ]
    ),
    transform!(
        "JitterPoints", Role::Derive(StatKind::JitterPoints),
        "Derives deterministic x/y point coordinates with data-space jitter.",
        "Derive jittered = JitterPoints(x, y, width: 0.2, height: 0)",
        ["x": Continuous, "y": Continuous], [],
        [
            "width" => ("nonnegative number", Some("0"), "Horizontal jitter in data units."),
            "height" => ("nonnegative number", Some("0"), "Vertical jitter in data units."),
        ]
    ),
    transform!(
        "VectorEndpoints", Role::Derive(StatKind::VectorEndpoints),
        "Computes Segment endpoint columns from x/y, angle in radians, and length.",
        "Derive vectors = VectorEndpoints(x, y, angle, length)",
        ["x": Numeric, "y": Numeric, "angle": Numeric, "length": Numeric], [],
        [
            "lengthScale" => ("nonnegative number", Some("1"), "Multiply the vector length. Angles are in radians."),
        ]
    ),
    transform!(
        "CurveSample", Role::Derive(StatKind::CurveSample),
        "Samples grouped Path vertices for one quadratic curve per row.",
        "Derive curves = CurveSample(x, y, xend, yend, points: 24)",
        ["x": Numeric, "y": Numeric, "xend": Numeric, "yend": Numeric], [],
        [
            "curvature" => ("finite number", Some("0.35"), "Control the bend of each quadratic curve."),
            "points" => ("integer from 2 to 1024", Some("16"), "Number of vertices sampled per curve."),
        ]
    ),
    transform!(
        "IntervalSegments", Role::Derive(StatKind::IntervalSegments),
        "Derives primitive Segment endpoint rows for vertical or horizontal intervals.",
        "Derive intervals = IntervalSegments(x, low, high)",
        ["x": Scalar, "low": Scalar, "high": Scalar], [],
        [
            "orientation" => ("vertical or horizontal", Some("vertical"), "Choose which axis carries the interval."),
            "capWidth" => ("nonnegative number", None, "Width of each end cap."),
        ]
    ),
    transform!(
        "IntervalRects", Role::Derive(StatKind::IntervalRects),
        "Derives primitive Rect bounds for interval bodies.",
        "Derive bands = IntervalRects(x, low, high)",
        ["x": Scalar, "low": Scalar, "high": Scalar], [],
        [
            "orientation" => ("vertical or horizontal", Some("vertical"), "Choose which axis carries the interval."),
            "width" => ("nonnegative number", None, "Width across the position axis."),
        ]
    ),
    transform!(
        "IntervalMiddles", Role::Derive(StatKind::IntervalMiddles),
        "Derives primitive Segment endpoint rows for interval middle lines.",
        "Derive mids = IntervalMiddles(x, mid)",
        ["x": Scalar, "mid": Scalar], [],
        [
            "orientation" => ("vertical or horizontal", Some("vertical"), "Choose which axis carries the interval."),
            "width" => ("nonnegative number", None, "Width across the position axis."),
        ]
    ),
    transform!(
        "Bin2D", Role::Derive(StatKind::Bin2D),
        "Derives rectangular two-dimensional bins.",
        "Derive binned = Bin2D(x, y, bins: 20)",
        ["x": Numeric, "y": Numeric], [],
        [
            "bins" => ("number ≥ 1", Some("30"), "Resolution of the bin grid."),
        ]
    ),
    transform!(
        "HexBin", Role::Derive(StatKind::HexBin),
        "Derives hexagonal two-dimensional bins.",
        "Derive hex = HexBin(x, y, bins: 20)",
        ["x": Numeric, "y": Numeric], [],
        [
            "bins" => ("number ≥ 1", Some("30"), "Resolution of the bin grid."),
        ]
    ),
    transform!(
        "Summary2D", Role::Derive(StatKind::Summary2D),
        "Aggregates a z column into rectangular x/y bins.",
        "Derive cells = Summary2D(x, y, z: value, reducer: \"mean\")",
        ["x": Numeric, "y": Numeric], [Constraint::LastInputOrKey("z")],
        [
            "z" => ("numeric column", None, "Supply the third column either positionally or with z."),
            "bins" => ("number or pair ≥ 1", Some("30"), "Set the horizontal and vertical bin counts."),
            "reducer" => ("count, mean, min, max, sum or median", Some("mean"), "Aggregate z within each occupied cell."),
        ]
    ),
    transform!(
        "SummaryHex", Role::Derive(StatKind::SummaryHex),
        "Aggregates a z column into hexagonal x/y bins.",
        "Derive hex = SummaryHex(x, y, z: value, reducer: \"mean\")",
        ["x": Numeric, "y": Numeric], [Constraint::LastInputOrKey("z")],
        [
            "z" => ("numeric column", None, "Supply the third column either positionally or with z."),
            "bins" => ("number ≥ 1", Some("30"), "Resolution of the bin grid."),
            "reducer" => ("count, mean, min, max, sum or median", Some("mean"), "Aggregate z within each occupied cell."),
        ]
    ),
    transform!(
        "ContourLines", Role::Derive(StatKind::ContourLines),
        "Derives isoline vertices from regular x/y/z gridded data.",
        "Derive lines = ContourLines(x, y, z: value, levels: 10)",
        ["x": Numeric, "y": Numeric], [Constraint::LastInputOrKey("z")],
        [
            "z" => ("numeric column", None, "Supply the third column either positionally or with z."),
            "levels" => ("count or increasing numbers", None, "Choose the number of levels or supply their explicit values."),
        ]
    ),
    transform!(
        "ContourBands", Role::Derive(StatKind::ContourBands),
        "Derives filled contour-band geometries from regular x/y/z gridded data.",
        "Derive bands = ContourBands(x, y, z: value, levels: 10)",
        ["x": Numeric, "y": Numeric], [Constraint::LastInputOrKey("z")],
        [
            "z" => ("numeric column", None, "Supply the third column either positionally or with z."),
            "levels" => ("count or increasing numbers", None, "Choose the number of levels or supply their explicit values. Bands need two or more explicit levels."),
        ]
    ),
    transform!(
        "Density2D", Role::Derive(StatKind::Density2D),
        "Derives a deterministic two-dimensional Gaussian KDE grid.",
        "Derive density = Density2D(x, y, bandwidth: 1)",
        ["x": Numeric, "y": Numeric], [],
        [
            "bandwidth" => ("positive number", None, "Set the kernel bandwidth."),
            "grid" => ("number or pair ≥ 2", Some("64"), "Set the grid resolution along each axis."),
        ]
    ),
    transform!(
        "Density2DContours", Role::Derive(StatKind::Density2DContours),
        "Derives isoline vertices from a two-dimensional KDE.",
        "Derive lines = Density2DContours(x, y, levels: 8)",
        ["x": Numeric, "y": Numeric], [],
        [
            "bandwidth" => ("positive number", None, "Set the kernel bandwidth."),
            "grid" => ("number or pair ≥ 2", Some("64"), "Set the grid resolution along each axis."),
            "levels" => ("count or increasing numbers", None, "Choose the number of levels or supply their explicit values."),
        ]
    ),
    transform!(
        "Density2DBands", Role::Derive(StatKind::Density2DBands),
        "Derives filled contour-band geometries from a two-dimensional KDE.",
        "Derive bands = Density2DBands(x, y, levels: 8)",
        ["x": Numeric, "y": Numeric], [],
        [
            "bandwidth" => ("positive number", None, "Set the kernel bandwidth."),
            "grid" => ("number or pair ≥ 2", Some("64"), "Set the grid resolution along each axis."),
            "levels" => ("count or increasing numbers", None, "Choose the number of levels or supply their explicit values. Bands need two or more explicit levels."),
        ]
    ),
];

pub fn transform(name: &str) -> Option<&'static Transform> {
    TRANSFORMS.iter().find(|t| t.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn call_identity_and_constraints_are_consistent() {
        let mut names = std::collections::HashSet::new();
        for def in TRANSFORMS {
            assert!(names.insert(def.name));
            match def.role {
                Role::Derive(kind) => {
                    assert_eq!(crate::discovery::derive_stat(def.name), Some(kind))
                }
                Role::Nested { parent, key } => {
                    assert!(crate::discovery::derive_stat(def.name).is_none());
                    assert!(transform(parent.display_name())
                        .unwrap()
                        .keys
                        .contains(&key));
                }
            }
            for c in def.constraints {
                match c {
                    Constraint::ExactlyOne(keys) => {
                        assert!(keys.iter().all(|key| def.keys.contains(key)))
                    }
                    Constraint::Required(key) | Constraint::LastInputOrKey(key) => {
                        assert!(def.keys.contains(key))
                    }
                    Constraint::RepeatLast => assert!(!def.inputs.is_empty()),
                }
            }
            assert!(def
                .parameters()
                .all(|name| def.help(name).is_some_and(|s| !s.is_empty())));
        }
        assert!(Input::Continuous.accepts(algraf_data::DataType::Temporal));
        assert!(!Input::Numeric.accepts(algraf_data::DataType::Temporal));
        let step = transform("Split").unwrap();
        assert!(!step.allows("y", &["x".into()]));
        assert!(step.allows("weight", &["x".into()]));
    }
}
