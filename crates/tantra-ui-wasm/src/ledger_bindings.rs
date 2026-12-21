//! Money-weighted (XIRR) and time-weighted (TWRR) performance bindings over
//! `tantra_ledger::performance` (gap 0015). Exact `Decimal`, INR, zero floats.
//!
//! DTOs carry `date` as `YYYY-MM-DD` and `amount` as a decimal string.
//! The discrete equal-weight lot rebalancer and lot-SIP simulator from
//! `tantra_ledger::allocation` are also exposed (JSON in/out). Instrument-keyed
//! maps cross the boundary as arrays of `{instrument, value}` entries, and fees
//! use the canonical India discount-broker schedule.

use std::collections::BTreeMap;
use std::str::FromStr;

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use tantra_core::{InstrumentId, Price, Quantity};
use tantra_ledger::allocation::{
    EqualWeightRebalancePlan, LotSipConfig, LotSipSession, LotSipSimulation, RebalanceConfig,
    rebalance_equal_weight_lot_pool, simulate_equal_weight_lot_sip,
};
use tantra_ledger::performance::{ValuationPoint, XirrError};
use tantra_market_compute::finance::india::costs::IndiaFeeSchedule;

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

/// One `{instrument, value}` entry of an instrument-keyed map.
#[derive(Debug, Clone, Deserialize)]
pub struct InstrumentEntry<V> {
    /// Instrument key.
    pub instrument: InstrumentId,
    /// Mapped value.
    pub value: V,
}

/// Collect entries into a map, rejecting duplicate instruments.
pub fn entries_to_map<V>(entries: Vec<InstrumentEntry<V>>) -> ApiResult<BTreeMap<InstrumentId, V>> {
    let mut map = BTreeMap::new();
    for e in entries {
        if map.insert(e.instrument.clone(), e.value).is_some() {
            return Err(ApiError::InvalidArgument(format!(
                "duplicate instrument {}",
                e.instrument
            )));
        }
    }
    Ok(map)
}

fn alloc_err(e: tantra_ledger::allocation::AllocationError) -> ApiError {
    ApiError::InvalidArgument(e.to_string())
}

/// Full-pool equal-weight lot rebalance priced with the India fee schedule.
pub fn rebalance_lot_pool(
    prices: &BTreeMap<InstrumentId, Price>,
    held: &BTreeMap<InstrumentId, Quantity>,
    pool_cash: Decimal,
    lots: Decimal,
    config: &RebalanceConfig,
) -> ApiResult<EqualWeightRebalancePlan> {
    let fees = IndiaFeeSchedule::discount_broker_2026();
    rebalance_equal_weight_lot_pool(prices, held, inr(pool_cash), lots, &fees, config)
        .map_err(alloc_err)
}

/// Equal-weight lot-SIP simulation priced with the India fee schedule.
pub fn simulate_lot_sip(
    initial_cash: Decimal,
    sessions: &[LotSipSession],
    config: &LotSipConfig,
) -> ApiResult<LotSipSimulation> {
    let fees = IndiaFeeSchedule::discount_broker_2026();
    simulate_equal_weight_lot_sip(inr(initial_cash), sessions, &fees, config).map_err(alloc_err)
}

fn parse_json<T: serde::de::DeserializeOwned>(what: &str, json: &str) -> ApiResult<T> {
    serde_json::from_str(json)
        .map_err(|e| ApiError::InvalidArgument(format!("invalid {what} JSON: {e}")))
}

fn parse_decimal(what: &str, s: &str) -> ApiResult<Decimal> {
    Decimal::from_str(s)
        .map_err(|e| ApiError::InvalidArgument(format!("invalid {what} decimal {s:?}: {e}")))
}

fn to_json<T: Serialize>(v: &T) -> ApiResult<String> {
    serde_json::to_string(v).map_err(|e| ApiError::InvalidArgument(e.to_string()))
}

/// JSON entry point for [`rebalance_lot_pool`]. `prices_json`/`held_json` are
/// arrays of `{instrument, value}`; `pool_cash`/`lots` are decimal strings.
pub fn rebalance_lot_pool_json(
    prices_json: &str,
    held_json: &str,
    pool_cash: &str,
    lots: &str,
    config_json: &str,
) -> ApiResult<String> {
    let prices = entries_to_map(parse_json::<Vec<InstrumentEntry<Price>>>(
        "prices",
        prices_json,
    )?)?;
    let held = entries_to_map(parse_json::<Vec<InstrumentEntry<Quantity>>>(
        "held", held_json,
    )?)?;
    let config: RebalanceConfig = parse_json("config", config_json)?;
    let plan = rebalance_lot_pool(
        &prices,
        &held,
        parse_decimal("pool_cash", pool_cash)?,
        parse_decimal("lots", lots)?,
        &config,
    )?;
    to_json(&plan)
}

/// JSON entry point for [`simulate_lot_sip`].
pub fn simulate_lot_sip_json(
    initial_cash: &str,
    sessions_json: &str,
    config_json: &str,
) -> ApiResult<String> {
    let sessions: Vec<LotSipSession> = parse_json("sessions", sessions_json)?;
    let config: LotSipConfig = parse_json("config", config_json)?;
    let sim = simulate_lot_sip(
        parse_decimal("initial_cash", initial_cash)?,
        &sessions,
        &config,
    )?;
    to_json(&sim)
}
