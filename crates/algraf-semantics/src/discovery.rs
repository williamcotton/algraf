//! Compiler vocabulary shared with discovery, editor help and verification.
//! Store source spellings on their original typed definitions wherever possible.
use crate::StatKind;
use algraf_syntax::ast::AlgebraOp;

pub struct OperatorDoc {
    pub op: AlgebraOp,
    pub topic: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub signature: &'static str,
    pub multiplicity: &'static str,
    pub missing: &'static str,
}

pub const OPERATORS: &[OperatorDoc] = &[
    OperatorDoc {
        op: AlgebraOp::Cross, topic: "algebra.product", title: "Cross operator",
        description: "Combine dimensions from the same row in order. The first axis is x and the second is y.",
        signature: "A * B  →  concatenate the ordered domains of A and B",
        multiplicity: "m(A * B) = m(A) × m(B)",
        missing: "Each position requires all its coordinates. Independent alternatives can still survive.",
    },
    OperatorDoc {
        op: AlgebraOp::Blend, topic: "algebra.choice", title: "Choice",
        description: "Concatenate compatible tagged alternatives. Preserve duplicates and branch identity. Map the generated series column to distinguish arms.",
        signature: "σ(A) ~ σ(B)  ⇒  σ(A + B) = their common ordered domain",
        multiplicity: "m(A + B) = m(A) + m(B)",
        missing: "Each alternative has an independent validity condition.",
    },
    OperatorDoc {
        op: AlgebraOp::Nest, topic: "algebra.nesting", title: "Nest operator",
        description: "The right key indexes panels or outer bands for the left operand. Parenthesize the whole plane to facet it.",
        signature: "(x * y) / city gives panels. (item / group) * value gives nested bands.",
        multiplicity: "Nesting partitions positions without multiplying their count.",
        missing: "The position must remain valid within its panel or band.",
    },
    OperatorDoc {
        op: AlgebraOp::By, topic: "algebra.grouping", title: "Partition operator",
        description: "Keep series separate on shared axes. Repeat by to refine the grouping tuple.",
        signature: "A by key keeps the dimensions of A and refines its traversal.",
        multiplicity: "m(A by key) = m(A)",
        missing: "Line gaps are handled within each group according to the space's missing policy.",
    },
    OperatorDoc {
        op: AlgebraOp::Extent, topic: "algebra.extent", title: "Closed interval",
        description: "Supply ordered lower and upper bounds on one dimension. Both bounds train the axis.",
        signature: "low .. high requires compatible scalar bounds with low ≤ high.",
        multiplicity: "One bounded coordinate on a complete valid row.",
        missing: "Incomplete or reversed intervals are omitted. See R0007.",
    },
    OperatorDoc {
        op: AlgebraOp::Connect, topic: "algebra.connection", title: "Directed connection",
        description: "Connect compatible positions in order. Point draws both ends. Arrow preserves direction.",
        signature: "A -> B requires compatible endpoints. A shared axis can be factored out.",
        multiplicity: "One relationship per complete row, with two endpoint positions for Point.",
        missing: "Both endpoints share a validity guard. A missing coordinate removes the whole pair.",
    },
];

/// The transforms that can actually be named in Derive. Some StatKind
/// variants are private lowering steps for geometries.
pub const DERIVE_STATS: &[StatKind] = &[
    StatKind::Bin,
    StatKind::Smooth,
    StatKind::StepVertices,
    StatKind::JitterPoints,
    StatKind::VectorEndpoints,
    StatKind::CurveSample,
    StatKind::IntervalSegments,
    StatKind::IntervalRects,
    StatKind::IntervalMiddles,
    StatKind::Bin2D,
    StatKind::HexBin,
    StatKind::Summary2D,
    StatKind::SummaryHex,
    StatKind::ContourLines,
    StatKind::ContourBands,
    StatKind::Density2D,
    StatKind::Density2DContours,
    StatKind::Density2DBands,
    StatKind::Distinct,
    StatKind::Partition,
    StatKind::Ecdf,
    StatKind::Qq,
    StatKind::Summary,
    StatKind::SummaryBin,
    StatKind::Cut,
    StatKind::Centroid,
    StatKind::Simplify,
    StatKind::SpatialJoin,
];

pub fn derive_stat(name: &str) -> Option<StatKind> {
    DERIVE_STATS
        .iter()
        .copied()
        .find(|s| s.display_name() == name)
}

/// Name, parameter placeholder and claim checked by algraf verify.
pub const REQUIREMENTS: &[(&str, &str, &str)] = &[
    (
        "dimensions",
        "=N",
        "Physical coordinate dimensions before statistical lowering.",
    ),
    (
        "multiplicity",
        "=N",
        "Positional observations per complete row before layer expansion.",
    ),
    (
        "grouped-by",
        "=FIELD",
        "The field is a traversal key on shared axes.",
    ),
    ("faceted-by", "=FIELD", "The field is a panel key."),
    (
        "point-count",
        "=N",
        "Number of valid Point positions on the supplied input, before clipping.",
    ),
    (
        "complete-observations",
        "",
        "No Point positions are lost to invalid coordinates.",
    ),
    (
        "complete-pairs",
        "",
        "Every directed pair has both endpoints on this input.",
    ),
    (
        "independent-observations",
        "",
        "Each alternative admits observations independently of the other arms.",
    ),
    (
        "matching-totals",
        "",
        "Each host total matches the converted child sum and every child belongs to one host.",
    ),
    (
        "unsaturated-scale",
        "",
        "Every host total lies in the trained scale domain.",
    ),
    (
        "local-normalization",
        "",
        "Each full polar filled bar normalizes nonnegative mass with a positive local sum.",
    ),
    (
        "additive-area",
        "",
        "A common unsaturated calibration assigns equal disk area per unit.",
    ),
    (
        "category-area",
        "",
        "Sector area preserves category mass under the listed conditions.",
    ),
];
