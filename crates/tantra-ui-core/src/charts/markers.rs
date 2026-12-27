//! Signal-marker glyph anchoring (buy/sell arrows at price + candle index).

use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::charts::axis::ChartRange;
use crate::charts::candle::GeometryError;
use crate::charts::color::ColorSpec;
use crate::charts::levels::price_to_row;

/// Side of a signal marker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MarkerSide {
    /// Buy signal.
    Buy,
    /// Sell signal.
    Sell,
}

/// Signal kind drawn as a marker glyph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MarkerKind {
    /// Trend breakout.
    Breakout,
    /// Trend reversal.
    Reversal,
    /// Level retest.
    Retest,
    /// Stop-line touch.
    StopLine,
    /// Institutional liquidity sweep probe.
    Sweep,
    /// Tight stop-loss hunted while outer shield stop survived.
    SweepSaved,
    /// Profit target hit (e.g. `2R` / `3R` / `5R`).
    TargetHit,
    /// High-momentum institutional elephant candle (`range >= 1.5x ATR`, strong body).
    ElephantBar,
}

/// Explicit glyph shape for a signal marker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MarkerShape {
    /// Upward arrow.
    ArrowUp,
    /// Downward arrow.
    ArrowDown,
    /// Filled circle.
    Circle,
    /// Cross / X mark.
    Cross,
    /// Diamond.
    Diamond,
    /// Upward triangle.
    TriangleUp,
    /// Downward triangle.
    TriangleDown,
    /// Text label badge.
    Label,
}

/// Vertical anchor placement for a signal marker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MarkerLocation {
    /// Place above the bar high.
    AboveBar,
    /// Place below the bar low.
    BelowBar,
    /// Place at the exact marker price.
    Price,
}

/// A signal marker anchored at a price and a candle index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SignalMarker {
    /// Marker price.
    pub price: Decimal,
    /// Candle index (0-based) anchoring the x coordinate.
    pub index: usize,
    /// Buy or sell.
    pub side: MarkerSide,
    /// Signal kind.
    pub kind: MarkerKind,
    /// Optional explicit glyph shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<MarkerShape>,
    /// Optional vertical placement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<MarkerLocation>,
    /// Optional short display text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Optional color override.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<ColorSpec>,
}

impl SignalMarker {
    /// Create a new signal marker.
    pub fn new(price: Decimal, index: usize, side: MarkerSide, kind: MarkerKind) -> Self {
        Self {
            price,
            index,
            side,
            kind,
            shape: None,
            location: None,
            text: None,
            color: None,
        }
    }

    /// The `(x, y)` pixel anchor: `x = index × candle_width`, `y` the price row.
    ///
    /// An `index × candle_width` product that overflows `u16` clamps to
    /// `u16::MAX`; the y coordinate clamps to the chart edge rows.
    pub fn anchor(
        &self,
        range: &ChartRange,
        height: u16,
        candle_width: u16,
    ) -> Result<(u16, u16), GeometryError> {
        let x =
            u16::try_from(self.index.saturating_mul(usize::from(candle_width))).unwrap_or(u16::MAX);
        let y = price_to_row(self.price, range, height)?;
        Ok((x, y))
    }
}
