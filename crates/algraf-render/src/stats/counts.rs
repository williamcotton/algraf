//! Convert authored numbers only at the execution boundary. Keep the raw
//! options for IR reports and leave kernel-specific grid caps in zfield.
use super::GridSize;
use algraf_semantics::GridBinsIr;
use std::num::NonZeroUsize;

fn requested(value: Option<f64>, minimum: usize) -> Option<NonZeroUsize> {
    let value = value?;
    if !value.is_finite() || value < minimum as f64 {
        return None;
    }
    let rounded = value.round();
    // Reserve room for an extra edge. An out-of-range float cast saturates
    // to usize::MAX, which cannot be used as an interval count.
    if rounded >= usize::MAX as f64 {
        return None;
    }
    NonZeroUsize::new(rounded as usize)
}

pub(crate) fn bins(value: Option<f64>) -> usize {
    requested(value, 1).map_or(30, NonZeroUsize::get)
}
pub(crate) fn density_samples(value: Option<f64>) -> usize {
    requested(value, 2).map_or(256, NonZeroUsize::get)
}
pub(crate) fn levels(value: Option<f64>) -> Option<usize> {
    requested(value, 1).map(NonZeroUsize::get)
}

pub(crate) fn summary_grid(grid: GridBinsIr) -> GridSize {
    GridSize {
        x: bins(grid.x),
        y: bins(grid.y),
    }
}
pub(crate) fn density_grid(grid: GridBinsIr) -> GridSize {
    let points = |value| requested(value, 2).map_or(64, NonZeroUsize::get);
    GridSize {
        x: points(grid.x),
        y: points(grid.y),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn authored_counts_round_once_and_preserve_absence() {
        for (raw, n) in [(1., 1), (2.49, 2), (2.5, 3), (2.51, 3)] {
            assert_eq!(bins(Some(raw)), n);
            assert_eq!(levels(Some(raw)), Some(n));
        }
        for raw in [
            None,
            Some(0.99),
            Some(-1.),
            Some(f64::NAN),
            Some(f64::INFINITY),
            Some(f64::MAX),
            Some(usize::MAX as f64),
        ] {
            assert_eq!(bins(raw), 30);
            assert_eq!(levels(raw), None);
            assert_eq!(density_samples(raw), 256);
        }
        let axes = GridBinsIr {
            x: Some(1.5),
            y: Some(7.5),
        };
        let summary = summary_grid(axes);
        let density = density_grid(axes);
        assert_eq!((summary.x, summary.y), (2, 8));
        assert_eq!((density.x, density.y), (64, 8));
        assert_eq!(density_samples(Some(2.5)), 3);
        assert_eq!(density_samples(Some(1.99)), 256);
    }
}
