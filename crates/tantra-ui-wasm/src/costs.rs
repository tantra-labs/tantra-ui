//! Fee and position-sizing bindings.
//!
//! Thin delegation to the canonical `tantra-market-compute` India fee schedule
//! and `tantra_core::calculate_position_size`, so both Rust WASM callers and the
//! Next.js web UI share one statutory fee schedule.

use std::str::FromStr;

use rust_decimal::Decimal;
use serde::Serialize;
use tantra_core::{
    Exchange, FeeBreakdown, FeeEstimateRequest, FeeProduct, FeeSchedulePort, InstrumentId,
    InstrumentKind, OrderSide, PositionSizingRequest, PositionSizingResult, Price, Quantity,
    calculate_position_size,
};
use tantra_market_compute::finance::india::costs::IndiaFeeSchedule;

use crate::bindings::{ApiError, ApiResult};

/// Identifier of the fee schedule these bindings use.
pub const FEE_SCHEDULE_ID: &str = "india-discount-2026-04";

/// Round-trip (entry + exit) fees.
pub fn round_trip_fees(entry: &FeeEstimateRequest, exit_price: Price) -> ApiResult<FeeBreakdown> {
    IndiaFeeSchedule::discount_broker_2026()
        .estimate_round_trip_fees(entry, exit_price)
        .map_err(|e| ApiError::InvalidArgument(e.to_string()))
}

/// Fees for a single order.
pub fn order_fees(req: &FeeEstimateRequest) -> ApiResult<FeeBreakdown> {
    IndiaFeeSchedule::discount_broker_2026()
        .estimate_order_fees(req)
        .map_err(|e| ApiError::InvalidArgument(e.to_string()))
}

/// Canonical position sizing.
pub fn position_size(req: &PositionSizingRequest) -> ApiResult<PositionSizingResult> {
    calculate_position_size(req).map_err(|e| ApiError::InvalidArgument(e.to_string()))
}

/// Input validation error for string-based fee estimation across the WASM/JS boundary.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FeeInputError {
    #[error("invalid decimal for {field}: {value:?}")]
    InvalidDecimal { field: &'static str, value: String },
    #[error("invalid {field}: {value:?}")]
    InvalidEnum { field: &'static str, value: String },
    #[error("invalid instrument id: {0}")]
    InvalidInstrument(String),
    #[error("fee schedule error: {0}")]
    Schedule(String),
}

/// Fee components (decimal strings on the wire) plus their sum.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RoundTripFees {
    pub brokerage: Decimal,
    pub stt: Decimal,
    pub exchange_charges: Decimal,
    pub gst: Decimal,
    pub stamp_duty: Decimal,
    pub sebi_charges: Decimal,
    pub total: Decimal,
}

impl RoundTripFees {
    pub fn from_breakdown(b: &FeeBreakdown) -> Self {
        let brokerage = b.brokerage.amount();
        let stt = b.stt.amount();
        let exchange_charges = b.exchange_charges.amount();
        let gst = b.gst.amount();
        let stamp_duty = b.stamp_duty.amount();
        let sebi_charges = b.sebi_charges.amount();
        let total = brokerage + stt + exchange_charges + gst + stamp_duty + sebi_charges;
        Self {
            brokerage,
            stt,
            exchange_charges,
            gst,
            stamp_duty,
            sebi_charges,
            total,
        }
    }
}

fn dec(field: &'static str, s: &str) -> Result<Decimal, FeeInputError> {
    Decimal::from_str(s).map_err(|_| FeeInputError::InvalidDecimal {
        field,
        value: s.to_string(),
    })
}

fn parse_instrument(s: &str) -> Result<InstrumentId, FeeInputError> {
    let bad = |why: String| FeeInputError::InvalidInstrument(format!("{s:?}: {why}"));
    let (exchange, symbol) = s
        .split_once(':')
        .ok_or_else(|| bad("expected EXCHANGE:SYMBOL".into()))?;
    let exchange = Exchange::from_str(exchange).map_err(|e| bad(e.to_string()))?;
    InstrumentId::try_new(exchange, symbol).map_err(|e| bad(e.to_string()))
}

fn parse_fee_request(
    instrument: &str,
    kind: &str,
    product: &str,
    side: &str,
    price_field: &'static str,
    price_raw: &str,
    qty_raw: &str,
) -> Result<FeeEstimateRequest, FeeInputError> {
    let instrument_kind = match kind {
        "equity" => InstrumentKind::Equity,
        "future" => InstrumentKind::Future,
        "option" => InstrumentKind::Option,
        other => {
            return Err(FeeInputError::InvalidEnum {
                field: "kind",
                value: other.into(),
            });
        }
    };
    let product = match product {
        "delivery" => FeeProduct::Delivery,
        "intraday" => FeeProduct::Intraday,
        "carryforward" => FeeProduct::Carryforward,
        other => {
            return Err(FeeInputError::InvalidEnum {
                field: "product",
                value: other.into(),
            });
        }
    };
    let side = match side {
        "buy" => OrderSide::Buy,
        "sell" => OrderSide::Sell,
        other => {
            return Err(FeeInputError::InvalidEnum {
                field: "side",
                value: other.into(),
            });
        }
    };
    let price = Price::try_new(dec(price_field, price_raw)?)
        .map_err(|e| FeeInputError::Schedule(e.to_string()))?;
    let quantity = Quantity::try_new(dec("qty", qty_raw)?)
        .map_err(|e| FeeInputError::Schedule(e.to_string()))?;
    let instrument = parse_instrument(instrument)?;
    Ok(FeeEstimateRequest {
        instrument,
        instrument_kind,
        side,
        price,
        quantity,
        product,
        commodity_class: None,
    })
}

/// Estimate single-leg order fees from raw wire/UI strings (consumable by JS `wasm_bindgen` wrappers).
pub fn order_fees_str(
    instrument: &str,
    kind: &str,
    product: &str,
    side: &str,
    price: &str,
    qty: &str,
) -> Result<RoundTripFees, FeeInputError> {
    let req = parse_fee_request(instrument, kind, product, side, "price", price, qty)?;
    let breakdown = IndiaFeeSchedule::discount_broker_2026()
        .estimate_order_fees(&req)
        .map_err(|e| FeeInputError::Schedule(e.to_string()))?;
    Ok(RoundTripFees::from_breakdown(&breakdown))
}

/// Estimate round-trip fees from raw wire/UI strings (consumable by JS `wasm_bindgen` wrappers).
pub fn round_trip_fees_str(
    instrument: &str,
    kind: &str,
    product: &str,
    side: &str,
    entry_price: &str,
    exit_price: &str,
    qty: &str,
) -> Result<RoundTripFees, FeeInputError> {
    let req = parse_fee_request(
        instrument,
        kind,
        product,
        side,
        "entry_price",
        entry_price,
        qty,
    )?;
    let exit = Price::try_new(dec("exit_price", exit_price)?)
        .map_err(|e| FeeInputError::Schedule(e.to_string()))?;
    let breakdown = IndiaFeeSchedule::discount_broker_2026()
        .estimate_round_trip_fees(&req, exit)
        .map_err(|e| FeeInputError::Schedule(e.to_string()))?;
    Ok(RoundTripFees::from_breakdown(&breakdown))
}

/// JSON wrapper over [`position_size`] for the JS boundary: parses a
/// `PositionSizingRequest`, returns the serialized `PositionSizingResult`.
pub fn position_size_json(request_json: &str) -> ApiResult<String> {
    let req: PositionSizingRequest = serde_json::from_str(request_json)
        .map_err(|e| ApiError::InvalidArgument(format!("invalid sizing request: {e}")))?;
    let res = position_size(&req)?;
    serde_json::to_string(&res).map_err(|e| ApiError::InvalidArgument(e.to_string()))
}
