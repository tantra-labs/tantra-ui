//! Tests for fee and sizing bindings (tantra-ui gap 0012).

use rust_decimal::Decimal;
use tantra_core::{
    Exchange, FeeEstimateRequest, FeeProduct, FeeSchedulePort, InstrumentId, InstrumentKind, Money,
    OrderSide, PositionSide, PositionSizingRequest, Price, Quantity, RiskBudget, SizingMethod,
};
use tantra_market_finance::india::costs::IndiaFeeSchedule;
use tantra_ui_api_wasm::{FEE_SCHEDULE_ID, order_fees, position_size, round_trip_fees};

fn dec(n: i64) -> Decimal {
    Decimal::new(n, 0)
}

fn fee_req() -> FeeEstimateRequest {
    FeeEstimateRequest {
        instrument: InstrumentId::try_new(Exchange::Nse, "RELIANCE").unwrap(),
        instrument_kind: InstrumentKind::Equity,
        side: OrderSide::Buy,
        price: Price::try_new(dec(2500)).unwrap(),
        quantity: Quantity::try_new(dec(100)).unwrap(),
        product: FeeProduct::Delivery,
    }
}

fn sizing_req(entry: i64, stop: i64) -> PositionSizingRequest {
    let equity = Money::inr(dec(1_000_000));
    let fraction = Decimal::new(1, 2);
    PositionSizingRequest::new(
        InstrumentId::try_new(Exchange::Nse, "NIFTY50").unwrap(),
        PositionSide::Long,
        Price::try_new(dec(entry)).unwrap(),
        equity,
        RiskBudget::new(equity, fraction, Quantity::try_new(Decimal::ONE).unwrap()),
        SizingMethod::FixedFractional { risk_pct: fraction },
    )
    .with_stop_loss(Price::try_new(dec(stop)).unwrap())
}

#[test]
fn round_trip_matches_schedule() {
    let req = fee_req();
    let exit = Price::try_new(dec(2600)).unwrap();
    let got = round_trip_fees(&req, exit).unwrap();
    let want = IndiaFeeSchedule::discount_broker_2026()
        .estimate_round_trip_fees(&req, exit)
        .unwrap();
    assert_eq!(got, want);
}

#[test]
fn order_fees_have_stt_on_delivery() {
    let fb = order_fees(&fee_req()).unwrap();
    assert!(fb.stt.amount() > Decimal::ZERO);
}

#[test]
fn position_size_matches_expected() {
    let res = position_size(&sizing_req(24000, 23800)).unwrap();
    assert_eq!(res.quantity.value(), dec(50));
}

#[test]
fn non_positive_entry_is_error() {
    assert!(position_size(&sizing_req(0, 23800)).is_err());
}

#[test]
fn schedule_id_matches() {
    assert_eq!(
        FEE_SCHEDULE_ID,
        IndiaFeeSchedule::discount_broker_2026().schedule_id()
    );
}
