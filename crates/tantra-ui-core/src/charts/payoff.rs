//! Option payoff chart geometry (tantra-ui plan 0012 / gap 0012).
//!
//! Pure, zero-float, WASM-clean projection of a payoff curve into a line
//! series, profit/loss segments split at zero crossings, and axis ranges.

use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::charts::axis::ChartRange;
use crate::charts::candle::GeometryError;
use crate::charts::series::{ChartPoint, ChartSeries};

/// Whether a payoff segment lies in profit or loss territory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PayoffSegmentKind {
    /// Segment where the payoff is non-negative with at least one positive point.
    Profit,
    /// Segment where the payoff is non-positive.
    Loss,
}

/// A contiguous run of payoff points on one side of zero.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PayoffSegment {
    /// Profit or loss classification.
    pub kind: PayoffSegmentKind,
    /// Ordered points (x = underlying price, y = pnl).
    pub points: Vec<ChartPoint>,
}

/// Chart-ready geometry for an option payoff curve.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PayoffCurveGeometry {
    /// Full curve, named `payoff`.
    pub curve: ChartSeries,
    /// Contiguous runs split at every zero crossing.
    pub segments: Vec<PayoffSegment>,
    /// Breakeven underlying prices.
    pub breakevens: Vec<Decimal>,
    /// X range of the curve.
    pub x_range: ChartRange,
    /// Y range; always includes zero.
    pub y_range: ChartRange,
    /// Maximum profit, when bounded.
    pub max_profit: Option<Decimal>,
    /// Maximum loss, when bounded.
    pub max_loss: Option<Decimal>,
    /// Spot marker, when known.
    pub spot: Option<Decimal>,
    /// X band of spot +/- 1 sigma move, when known.
    pub one_sigma: Option<ChartRange>,
}

fn kind_of(points: &[ChartPoint]) -> PayoffSegmentKind {
    if points.iter().any(|p| p.y > Decimal::ZERO) {
        PayoffSegmentKind::Profit
    } else {
        PayoffSegmentKind::Loss
    }
}

impl PayoffCurveGeometry {
    /// Builds geometry from a validated core payoff spec.
    pub fn from_spec(spec: &tantra_research::PayoffCurveSpec) -> Result<Self, GeometryError> {
        let points: Vec<ChartPoint> = spec
            .points()
            .iter()
            .map(|p| ChartPoint::new(p.underlying_price.value(), p.pnl.amount()))
            .collect();
        let breakevens: Vec<Decimal> = spec.breakevens().iter().map(|b| b.value()).collect();
        let mut geometry = Self::from_points(&points, &breakevens)?;
        geometry.max_profit = spec.max_profit().map(|m| m.amount());
        geometry.max_loss = spec.max_loss().map(|m| m.amount());
        Ok(geometry)
    }

    /// Builds geometry from raw points (strictly ascending x, at least 2).
    pub fn from_points(
        points: &[ChartPoint],
        breakevens: &[Decimal],
    ) -> Result<Self, GeometryError> {
        if points.len() < 2 {
            return Err(GeometryError::EmptySeries);
        }
        if points.windows(2).any(|w| w[1].x <= w[0].x) {
            return Err(GeometryError::InvalidGeometry);
        }
        let mut segments: Vec<PayoffSegment> = Vec::new();
        let mut current: Vec<ChartPoint> = vec![points[0]];
        for w in points.windows(2) {
            let (a, b) = (&w[0], &w[1]);
            let crosses = (a.y > Decimal::ZERO && b.y < Decimal::ZERO)
                || (a.y < Decimal::ZERO && b.y > Decimal::ZERO);
            if crosses {
                let dx = b.x.checked_sub(a.x).ok_or(GeometryError::InvalidGeometry)?;
                let dy = b.y.checked_sub(a.y).ok_or(GeometryError::InvalidGeometry)?;
                let x = dx
                    .checked_mul(-a.y)
                    .and_then(|n| n.checked_div(dy))
                    .and_then(|t| a.x.checked_add(t))
                    .ok_or(GeometryError::InvalidGeometry)?;
                let cross = ChartPoint::new(x, Decimal::ZERO);
                current.push(cross);
                segments.push(PayoffSegment {
                    kind: kind_of(&current),
                    points: std::mem::take(&mut current),
                });
                current.push(cross);
            }
            current.push(*b);
        }
        segments.push(PayoffSegment {
            kind: kind_of(&current),
            points: current,
        });

        let mut y_min = Decimal::ZERO;
        let mut y_max = Decimal::ZERO;
        for p in points {
            y_min = y_min.min(p.y);
            y_max = y_max.max(p.y);
        }
        let x_range = ChartRange::new(points[0].x, points[points.len() - 1].x);
        Ok(Self {
            curve: ChartSeries::new("payoff", points.to_vec()),
            segments,
            breakevens: breakevens.to_vec(),
            x_range,
            y_range: ChartRange::new(y_min, y_max),
            max_profit: None,
            max_loss: None,
            spot: None,
            one_sigma: None,
        })
    }

    /// Sets the spot marker.
    #[must_use]
    pub fn with_spot(mut self, spot: Decimal) -> Self {
        self.spot = Some(spot);
        self
    }

    /// Sets spot and the 1-sigma band `spot * (1 -/+ pct / 100)`.
    #[must_use]
    pub fn with_one_sigma_pct(mut self, spot: Decimal, sigma_pct: Decimal) -> Self {
        self.spot = Some(spot);
        let frac = sigma_pct / Decimal::ONE_HUNDRED;
        let lo = spot * (Decimal::ONE - frac);
        let hi = spot * (Decimal::ONE + frac);
        self.one_sigma = Some(ChartRange::new(lo, hi));
        self
    }

    /// Exact linear interpolation of pnl at `x`; `None` outside the x range.
    pub fn pnl_at(&self, x: Decimal) -> Option<Decimal> {
        if x < self.x_range.min || x > self.x_range.max {
            return None;
        }
        self.curve.points.windows(2).find_map(|w| {
            let (a, b) = (&w[0], &w[1]);
            if x < a.x || x > b.x {
                return None;
            }
            let t = (x - a.x).checked_div(b.x - a.x)?;
            a.y.checked_add((b.y - a.y).checked_mul(t)?)
        })
    }
}
