//! Author-facing transform signatures. Semantic analysis owns column
//! resolution, schema construction and context-sensitive validation.
use super::ArgDoc;
use crate::StatKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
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
                Self::Numeric => matches!(ty, DataType::Integer | DataType::Float),
                Self::Continuous => ty.is_continuous() || ty == DataType::Temporal,
                Self::Scalar => !ty.is_geometry(),
                Self::Geometry => ty.is_geometry(),
            }
    }
    pub fn description(self) -> &'static str {
        match self {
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
