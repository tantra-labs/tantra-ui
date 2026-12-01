//! Payoff geometry tests (tantra-ui plan 0012 / gap 0012).
use rust_decimal::Decimal;
use tantra_ui_core::charts::{ChartPoint, GeometryError, PayoffCurveGeometry, PayoffSegmentKind};

fn d(n: i64) -> Decimal {
    Decimal::from(n)
}

fn geometry() -> PayoffCurveGeometry {
    let pts = [(100, -500), (110, -500), (120, 500), (130, 1500)]
        .map(|(x, y)| ChartPoint::new(d(x), d(y)));
    PayoffCurveGeometry::from_points(&pts, &[d(115)]).unwrap()
}

#[test]
fn splits_at_crossing() {
    let g = geometry();
    assert_eq!(g.segments.len(), 2);
    assert_eq!(g.segments[0].kind, PayoffSegmentKind::Loss);
    assert_eq!(
        g.segments[0].points.last().unwrap(),
        &ChartPoint::new(d(115), d(0))
    );
    assert_eq!(g.segments[1].kind, PayoffSegmentKind::Profit);
    assert_eq!(g.segments[1].points[0], ChartPoint::new(d(115), d(0)));
}

#[test]
fn y_range_includes_zero() {
    let g = geometry();
    assert_eq!(g.y_range.min, d(-500));
    assert_eq!(g.y_range.max, d(1500));
    let pts = [(1, 5), (2, 9)].map(|(x, y)| ChartPoint::new(d(x), d(y)));
    let p = PayoffCurveGeometry::from_points(&pts, &[]).unwrap();
    assert_eq!(p.y_range.min, d(0));
}

#[test]
fn interpolation() {
    let g = geometry();
    assert_eq!(g.pnl_at(d(115)), Some(d(0)));
    assert_eq!(g.pnl_at(d(125)), Some(d(1000)));
    assert_eq!(g.pnl_at(d(99)), None);
}

#[test]
fn rejects_bad_input() {
    let one = [ChartPoint::new(d(1), d(1))];
    assert_eq!(
        PayoffCurveGeometry::from_points(&one, &[]),
        Err(GeometryError::EmptySeries)
    );
    let desc = [ChartPoint::new(d(2), d(1)), ChartPoint::new(d(1), d(1))];
    assert_eq!(
        PayoffCurveGeometry::from_points(&desc, &[]),
        Err(GeometryError::InvalidGeometry)
    );
}

#[test]
fn one_sigma_band_and_round_trip() {
    let g = geometry().with_one_sigma_pct(d(120), d(5));
    let band = g.one_sigma.unwrap();
    assert_eq!((band.min, band.max), (d(114), d(126)));
    assert_eq!(g.spot, Some(d(120)));
    let json = serde_json::to_string(&g).unwrap();
    let back: PayoffCurveGeometry = serde_json::from_str(&json).unwrap();
    assert_eq!(g, back);
}
