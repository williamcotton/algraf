//! Checked roles for frames and the observation algebra. A position
//! describes a *single input row*. Only a caller with a row selection can
//! turn its alternatives into observations.
use crate::{ColumnRef, FrameIr, GeometryKind};
use algraf_core::Span;
use algraf_data::DataType;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DomainIr {
    Numeric,
    Temporal,
    Category,
    Spatial,
    Unknown,
}
impl DomainIr {
    pub fn of(dtype: DataType) -> Self {
        match dtype {
            DataType::Float | DataType::Integer => Self::Numeric,
            DataType::Temporal => Self::Temporal,
            DataType::Geometry => Self::Spatial,
            DataType::Unknown => Self::Unknown,
            _ => Self::Category,
        }
    }
    pub fn compatible(self, other: Self) -> bool {
        self == other || self == Self::Unknown || other == Self::Unknown
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ScalarIr {
    Column(ColumnRef),
    Literal(f64, Span),
}
impl ScalarIr {
    pub fn domain(&self) -> DomainIr {
        match self {
            Self::Column(c) => DomainIr::of(c.dtype),
            Self::Literal(..) => DomainIr::Numeric,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PositionIr {
    Value(ScalarIr),
    Band { outer: ColumnRef, inner: ColumnRef },
    Product(Vec<Self>),
    Choice(Vec<Self>),
    Extent(ScalarIr, ScalarIr),
    Connection(Box<Self>, Box<Self>),
    Invalid,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlternativeIr {
    pub path: Vec<usize>,
    pub factors: Vec<PositionIr>,
}

impl PositionIr {
    /// Ordered physical dimensions. Keys and choice ordinals never add axes.
    pub fn domains(&self) -> Option<Vec<DomainIr>> {
        match self {
            Self::Value(v) => Some(vec![v.domain()]),
            Self::Band { .. } => Some(vec![DomainIr::Category]),
            Self::Product(parts) => {
                let mut axes = Vec::new();
                for part in parts {
                    axes.extend(part.domains()?);
                }
                Some(axes)
            }
            Self::Choice(parts) => {
                let mut axes = parts.first()?.domains()?;
                for arm in parts.iter().skip(1) {
                    unify(&mut axes, arm.domains()?)?;
                }
                Some(axes)
            }
            Self::Connection(a, b) => {
                let mut axes = a.domains()?;
                unify(&mut axes, b.domains()?)?;
                Some(axes)
            }
            Self::Extent(a, b) => {
                let mut axes = vec![a.domain()];
                unify(&mut axes, vec![b.domain()])?;
                matches!(
                    axes[0],
                    DomainIr::Numeric | DomainIr::Temporal | DomainIr::Unknown
                )
                .then_some(axes)
            }
            Self::Invalid => None,
        }
    }

    /// Left-major Cartesian choice, bounded before allocating a product.
    /// No algebraic rewrite may sort or deduplicate occurrences.
    pub fn alternatives(&self, limit: usize) -> Option<Vec<AlternativeIr>> {
        if limit == 0 {
            return None;
        }
        match self {
            Self::Invalid => None,
            Self::Choice(parts) => {
                let mut result = vec![];
                for (ordinal, part) in parts.iter().enumerate() {
                    for mut arm in part.alternatives(limit - result.len())? {
                        arm.path.insert(0, ordinal);
                        result.push(arm);
                    }
                }
                Some(result)
            }
            Self::Product(parts) => {
                let mut result = vec![AlternativeIr {
                    path: vec![],
                    factors: vec![],
                }];
                for part in parts {
                    let next = part.alternatives(limit.checked_div(result.len())?)?;
                    result = result
                        .into_iter()
                        .flat_map(|l| {
                            next.iter().map(move |r| AlternativeIr {
                                path: [l.path.as_slice(), r.path.as_slice()].concat(),
                                factors: [l.factors.as_slice(), r.factors.as_slice()].concat(),
                            })
                        })
                        .collect();
                }
                Some(result)
            }
            _ => Some(vec![AlternativeIr {
                path: vec![],
                factors: vec![self.clone()],
            }]),
        }
    }
}

fn unify(axes: &mut [DomainIr], other: Vec<DomainIr>) -> Option<()> {
    if axes.len() != other.len() {
        return None;
    }
    for (a, b) in axes.iter_mut().zip(other) {
        if !a.compatible(b) {
            return None;
        }
        if *a == DomainIr::Unknown {
            *a = b;
        }
    }
    Some(())
}

/// A physical scale consumes one of these, never an entire panel family.
/// Internal domain unions describe training inputs without expanding rows.
pub enum AxisIr<'a> {
    Column(&'a ColumnRef),
    Band(&'a ColumnRef, &'a ColumnRef),
    Union(Vec<&'a ColumnRef>),
    Unavailable,
}

impl FrameIr {
    pub fn facet(&self) -> Option<(&Self, &ColumnRef)> {
        let Self::Nested { outer, inner } = self else {
            return None;
        };
        match (outer.as_ref(), inner.as_ref()) {
            (Self::Cartesian(axes), Self::Vector(key)) if axes.len() == 2 => Some((outer, key)),
            _ => None,
        }
    }

    pub fn axis_role(&self) -> AxisIr<'_> {
        match self {
            Self::Vector(c) => AxisIr::Column(c),
            Self::Nested { outer, inner } => match (outer.as_ref(), inner.as_ref()) {
                (Self::Vector(o), Self::Vector(i)) => AxisIr::Band(o, i),
                _ => AxisIr::Unavailable,
            },
            Self::Union(parts) => AxisIr::Union(
                parts
                    .iter()
                    .filter_map(|p| {
                        if let Self::Vector(c) = p {
                            Some(c)
                        } else {
                            None
                        }
                    })
                    .collect(),
            ),
            _ => AxisIr::Unavailable,
        }
    }

    pub fn physical_axes(&self) -> &[Self] {
        match self {
            Self::Cartesian(axes) => axes,
            Self::Invalid => &[],
            _ => self.facet().map_or_else(
                || std::slice::from_ref(self),
                |(plane, _)| plane.physical_axes(),
            ),
        }
    }

    pub fn position(&self) -> PositionIr {
        match self {
            Self::Vector(c) => PositionIr::Value(ScalarIr::Column(c.clone())),
            Self::Cartesian(v) => PositionIr::Product(v.iter().map(Self::position).collect()),
            Self::Union(v) => PositionIr::Choice(v.iter().map(Self::position).collect()),
            _ => match self.axis_role() {
                AxisIr::Band(outer, inner) => PositionIr::Band {
                    outer: outer.clone(),
                    inner: inner.clone(),
                },
                _ => self
                    .facet()
                    .map_or(PositionIr::Invalid, |(plane, _)| plane.position()),
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsumerIr {
    Samples,
    Plane,
    Positions,
    Bounds,
    Endpoints,
    Spatial,
}
impl GeometryKind {
    pub const fn consumer(self) -> ConsumerIr {
        use GeometryKind::*;
        match self {
            Histogram | Density | FreqPoly | Boxplot | Violin | Sina => ConsumerIr::Samples,
            Smooth | Bin2D | HexBin | Line | Path | Area | Tile | Label => ConsumerIr::Plane,
            Point | Bar | Text | Image | Rug | HLine | VLine => ConsumerIr::Positions,
            Rect | ErrorBar | LineRange | PointRange | CrossBar | Ribbon => ConsumerIr::Bounds,
            Segment | Arrow => ConsumerIr::Endpoints,
            Interval => ConsumerIr::Bounds,
            Geo | Graticule => ConsumerIr::Spatial,
        }
    }
}

/// Source-level meaning before expansion and statistical lowering. A glyph
/// declaration can be analyzed more than once under different host contexts.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceSpaceIr {
    pub span: Span,
    pub expression: Span,
    pub position: PositionIr,
    pub data: crate::SpaceDataRef,
    pub traversal: crate::ir::TraversalIr,
    pub family: Vec<ColumnRef>,
    pub calls: Vec<String>,
    pub nested: bool,
}

/// A projection retains the original row, each occurrence's label and a
/// scalar recipe per generated column. All names are allocated in the
/// source schema, so a generated value can never replace an authored one.
#[derive(Debug, Clone, PartialEq)]
pub struct ObservationIr {
    pub span: Span,
    pub checks: Vec<(ScalarIr, ScalarIr, bool)>,
    pub source: crate::SpaceDataRef,
    pub name: String,
    pub arm_major: bool,
    pub series: Option<ColumnRef>,
    pub labels: Vec<String>,
    pub columns: Vec<(ColumnRef, Vec<ScalarIr>)>,
    pub family: Option<(ColumnRef, Vec<ColumnRef>)>,
}
