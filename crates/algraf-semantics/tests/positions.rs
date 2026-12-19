use algraf_core::Span;
use algraf_semantics::position::{DomainIr, PositionIr, PositionIr::*, ScalarIr};

fn n(x: usize) -> ScalarIr {
    ScalarIr::Literal(x as f64, Span::empty(x))
}
fn v(x: usize) -> PositionIr {
    Value(n(x))
}

#[test]
fn same_four_scalars_give_four_distinct_objects() {
    let independent = Product(vec![Choice(vec![v(1), v(2)]), Choice(vec![v(3), v(4)])]);
    let paired = Choice(vec![Product(vec![v(1), v(3)]), Product(vec![v(2), v(4)])]);
    let rect = Product(vec![Extent(n(1), n(2)), Extent(n(3), n(4))]);
    let directed = Connection(
        Box::new(Product(vec![v(1), v(3)])),
        Box::new(Product(vec![v(2), v(4)])),
    );
    for (p, count) in [(&independent, 4), (&paired, 2), (&rect, 1), (&directed, 1)] {
        assert_eq!(p.domains(), Some(vec![DomainIr::Numeric; 2]));
        assert_eq!(p.alternatives(4).unwrap().len(), count);
        assert!(p.alternatives(count - 1).is_none());
    }
    let arms = independent.alternatives(4).unwrap();
    assert_eq!(arms[1].path, [0, 1]);
    assert_eq!(arms[1].factors, [v(1), v(4)]);
    assert_ne!(Product(vec![v(1), v(2)]), Product(vec![v(2), v(1)]));
    assert_ne!(
        Connection(Box::new(v(1)), Box::new(v(2))),
        Connection(Box::new(v(2)), Box::new(v(1)))
    );
    assert_eq!(Choice(vec![v(1), rect]).domains(), None);
}
#[test]
fn distribution_preserves_values_but_cannot_reorder_a_path() {
    for left in [true, false] {
        let pair = |x, y| {
            if left {
                Product(vec![x, y])
            } else {
                Product(vec![y, x])
            }
        };
        let a = pair(Choice(vec![v(1), v(1), v(2)]), v(3));
        let b = Choice(vec![pair(v(1), v(3)), pair(v(1), v(3)), pair(v(2), v(3))]);
        let arms = a.alternatives(3).unwrap();
        assert_eq!(arms, b.alternatives(3).unwrap());
        assert_ne!(arms[0].path, arms[1].path);
        let rows = [0, 1];
        let by_row = rows
            .iter()
            .flat_map(|r| arms.iter().map(move |a| (r, &a.path)))
            .collect::<Vec<_>>();
        let by_arm = arms
            .iter()
            .flat_map(|a| rows.iter().map(move |r| (r, &a.path)))
            .collect::<Vec<_>>();
        assert_ne!(by_row, by_arm);
    }
}
