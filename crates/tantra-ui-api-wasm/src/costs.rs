//! Fee and position-sizing bindings.
//!
//! Thin delegation to the canonical `tantra-market-finance` India fee schedule
//! and `tantra_core::calculate_position_size`, so the web UI stops hand-rolling
//! costs (tantra-ui gap 0012; consumer: tantra-ui-web gap 0090).

use tantra_core::{
    FeeBreakdown, FeeEstimateRequest, FeeSchedulePort, PositionSizingRequest, PositionSizingResult,
    Price, calculate_position_size,
};
use tantra_market_finance::india::costs::IndiaFeeSchedule;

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
