//! A small equational theory. Never infer equivalence from an SVG or
//! discard a choice arm. Non-expression tokens participate in the certificate.
use super::Status;
use algraf_core::Span;
use algraf_syntax::{
    ast::{AlgebraExpr as E, AlgebraOp as Op, SpaceBlock},
    node_span, parse, SyntaxKind, SyntaxNode,
};
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Term {
    Atom(String),
    Literal(String),
    Op(Op, Box<Term>, Box<Term>),
}

impl Term {
    fn node(op: Op, a: Self, b: Self) -> Self {
        Self::Op(op, Box::new(a), Box::new(b))
    }
    fn read(expr: E, source: &str, laws: &mut Vec<&'static str>) -> Option<Self> {
        match expr {
            E::Paren(p) => Self::read(p.inner()?, source, laws),
            E::Name(_) | E::Number(_) => {
                let span = node_span(expr.syntax());
                let text = source.get(span.start..span.end)?.to_string();
                Some(if matches!(expr, E::Number(_)) {
                    Self::Literal(text)
                } else {
                    Self::Atom(text)
                })
            }
            E::Binary(b) => {
                let a = Self::read(b.lhs()?, source, laws)?;
                let c = Self::read(b.rhs()?, source, laws)?;
                let op = b.op()?;
                if op == Op::By && matches!(&a,Self::Op(Op::By,_,key) if key.as_ref()==&c) {
                    laws.push("idempotent partition");
                    return Some(a);
                }
                if op == Op::Connect {
                    if let (Self::Op(Op::Cross, x, y), Self::Op(Op::Cross, u, v)) = (&a, &c) {
                        if [x, y, u, v]
                            .iter()
                            .all(|p| matches!(p.as_ref(), Self::Atom(_)))
                        {
                            if x == u {
                                laws.push("lift shared x through a directed pair");
                                return Some(Self::Op(
                                    Op::Cross,
                                    x.clone(),
                                    Box::new(Self::Op(Op::Connect, y.clone(), v.clone())),
                                ));
                            }
                            if y == v {
                                laws.push("lift shared y through a directed pair");
                                return Some(Self::Op(
                                    Op::Cross,
                                    Box::new(Self::Op(Op::Connect, x.clone(), u.clone())),
                                    y.clone(),
                                ));
                            }
                        }
                    }
                }
                Some(Self::node(op, a, c))
            }
            _ => None,
        }
    }
    fn print(&self, min: u8) -> String {
        match self {
            Self::Atom(s) | Self::Literal(s) => s.clone(),
            Self::Op(op, l, r) => {
                let p = match op {
                    Op::By => 1,
                    Op::Connect => 2,
                    Op::Blend => 3,
                    Op::Cross => 4,
                    Op::Extent => 5,
                    Op::Nest => 6,
                };
                let left = l.print(if matches!(op, Op::Connect | Op::Extent) {
                    p + 1
                } else {
                    p
                });
                let right = r.print(p + 1);
                let text = format!("{left} {} {right}", op.symbol());
                if p < min {
                    format!("({text})")
                } else {
                    text
                }
            }
        }
    }
}

fn token_text(node: &SyntaxNode) -> Vec<(SyntaxKind, String)> {
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !t.kind().is_trivia())
        .map(|t| (t.kind(), t.text().to_string()))
        .collect()
}

#[derive(Debug, Serialize)]
pub struct Edit {
    pub span: Span,
    pub before: String,
    pub after: String,
    pub laws: Vec<&'static str>,
}
#[derive(Debug, Serialize)]
pub struct Optimization {
    pub status: Status,
    pub source: String,
    pub edits: Vec<Edit>,
}

fn expressions(root: &SyntaxNode) -> impl Iterator<Item = E> {
    root.descendants()
        .filter_map(SpaceBlock::cast)
        .filter_map(|s| s.frame())
}

/// A structural certificate covers the *entire* parsed document, including
/// data declarations, options, styling and layer order.
#[derive(PartialEq, Eq)]
enum Item {
    Token(SyntaxKind, String),
    Frame(Term),
}
fn certificate(source: &str) -> Option<Vec<Item>> {
    let parsed = parse(source);
    if parsed
        .diagnostics()
        .iter()
        .any(|d| d.severity == algraf_core::Severity::Error)
    {
        return None;
    }
    let root = parsed.syntax();
    let mut frames = expressions(&root).peekable();
    let mut skip = 0;
    let mut out = vec![];
    for t in root
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| !t.kind().is_trivia())
    {
        let at = u32::from(t.text_range().start()) as usize;
        if at < skip {
            continue;
        }
        if let Some(frame) = frames.peek() {
            let span = node_span(frame.syntax());
            if at == span.start {
                out.push(Item::Frame(Term::read(
                    frames.next()?,
                    source,
                    &mut vec![],
                )?));
                skip = span.end;
                continue;
            }
        }
        out.push(Item::Token(t.kind(), t.text().to_string()));
    }
    frames.next().is_none().then_some(out)
}

/// Callers establish successful semantic analysis under common input bindings.
pub fn certified_equal(a: &str, b: &str) -> bool {
    matches!((certificate(a),certificate(b)),(Some(l),Some(r)) if l==r)
}

/// Generate a candidate. The CLI also reanalyzes the returned source on
/// the same schemas before making it available to the caller.
pub fn optimize(source: &str) -> Option<Optimization> {
    let root = parse(source).syntax();
    let mut edits = vec![];
    for e in expressions(&root) {
        let span = node_span(e.syntax());
        let before = source.get(span.start..span.end)?;
        if e.syntax()
            .descendants_with_tokens()
            .any(|t| t.kind() == SyntaxKind::COMMENT)
        {
            continue;
        }
        let old = token_text(e.syntax());
        let mut laws = vec![];
        let term = Term::read(e, source, &mut laws)?;
        let after = term.print(0);
        let next = algraf_syntax::parse_algebra(&after);
        let new_tokens = token_text(&next.syntax());
        if new_tokens == old || new_tokens.len() >= old.len() {
            continue;
        }
        if laws.is_empty() {
            laws.push("redundant parentheses");
        }
        edits.push(Edit {
            span,
            before: before.into(),
            after,
            laws,
        });
    }
    let mut output = source.to_string();
    for e in edits.iter().rev() {
        output.replace_range(e.span.start..e.span.end, &e.after);
    }
    certified_equal(source, &output).then_some(Optimization {
        status: Status::Proven,
        source: output,
        edits,
    })
}
