//! Money-weighted (XIRR) and time-weighted (TWRR) performance bindings over
//! `tantra_ledger::performance` (gap 0015). Exact `Decimal`, INR, zero floats.
//!
//! DTOs carry `date` as `YYYY-MM-DD` and `amount` as a decimal string.
//! The discrete lot-rebalance / lot-SIP types in `tantra-ledger` do not derive
//! serde, so they are intentionally not exported here (see gap 0015).

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use tantra_ledger::performance::{ValuationPoint, XirrError};

use crate::bindings::{ApiError, ApiResult};

/// A dated cash flow: `amount` is a decimal string (INR).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlowDto {
    /// Calendar date, `YYYY-MM-DD`.
    pub date: NaiveDate,
    /// Signed decimal amount, ledger convention: positive = deposit into the
    /// portfolio, negative = withdrawal (the terminal value is a positive value).
    pub amount: Decimal,
}

/// A dated end-of-day valuation with the net external flow of that day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValuationDto {
    /// Calendar date, `YYYY-MM-DD`.
    pub date: NaiveDate,
    /// End-of-day market value, after that day's flow.
    pub market_value: Decimal,
    /// Net external flow that day (+ deposit, - withdrawal).
    #[serde(default)]
    pub external_flow: Decimal,
}

fn map_xirr_error(err: XirrError) -> ApiError {
    match err {
        XirrError::NoFlows | XirrError::NoSignChange => ApiError::InsufficientData,
        other => ApiError::InvalidArgument(other.to_string()),
    }
}

fn inr(amount: Decimal) -> tantra_core::Money {
    tantra_core::Money::inr(amount)
}

/// Annualised money-weighted return (XIRR) of dated `flows` plus a terminal
/// value. Returns [`ApiError::InsufficientData`] when there are no flows or no
/// sign change.
pub fn xirr(flows: &[FlowDto], terminal: &FlowDto) -> ApiResult<Decimal> {
    let flows: Vec<(NaiveDate, tantra_core::Money)> =
        flows.iter().map(|f| (f.date, inr(f.amount))).collect();
    tantra_ledger::performance::xirr(&flows, (terminal.date, inr(terminal.amount)))
        .map_err(map_xirr_error)
}

/// Cumulative time-weighted return series, one `(date, return)` per valuation
/// point after the first.
pub fn twrr_series(points: &[ValuationDto]) -> ApiResult<Vec<(NaiveDate, Decimal)>> {
    let pts: Vec<ValuationPoint> = points
        .iter()
        .map(|p| ValuationPoint {
            date: p.date,
            market_value: inr(p.market_value),
            external_flow: inr(p.external_flow),
        })
        .collect();
    tantra_ledger::performance::twrr_series(&pts).map_err(map_xirr_error)
}
