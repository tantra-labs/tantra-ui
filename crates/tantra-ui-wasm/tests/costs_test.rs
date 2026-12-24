//! Tests for fee and sizing bindings (tantra-ui gap 0012 & consolidated JS wire helpers).

use std::str::FromStr;

use rust_decimal::Decimal;
use tantra_core::{
    Exchange, FeeEstimateRequest, FeeProduct, FeeSchedulePort, InstrumentId, InstrumentKind, Money,
    OrderSide, PositionSide, PositionSizingRequest, Price, Quantity, RiskBudget, SizingMethod,
};
use tantra_market_compute::finance::india::costs::IndiaFeeSchedule;
use tantra_ui_wasm::{
    FEE_SCHEDULE_ID, FeeInputError, order_fees, order_fees_str, position_size, position_size_json,
    round_trip_fees, round_trip_fees_str,
};

fn dec(n: i64) -> Decimal {
    Decimal::new(n, 0)
}

fn dec_str(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap()
}

fn fee_req() -> FeeEstimateRequest {
    FeeEstimateRequest {
        instrument: InstrumentId::try_new(Exchange::Nse, "RELIANCE").unwrap(),
        instrument_kind: InstrumentKind::Equity,
        side: OrderSide::Buy,
        price: Price::try_new(dec(2500)).unwrap(),
        quantity: Quantity::try_new(dec(100)).unwrap(),
        product: FeeProduct::Delivery,
        commodity_class: None,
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

fn direct(
    product: FeeProduct,
    side: OrderSide,
    entry: &str,
    exit: &str,
    qty: &str,
) -> tantra_core::FeeBreakdown {
    let req = FeeEstimateRequest {
        instrument: InstrumentId::try_new(Exchange::Nse, "RELIANCE").unwrap(),
        instrument_kind: InstrumentKind::Equity,
        side,
        price: Price::try_new(dec_str(entry)).unwrap(),
        quantity: Quantity::try_new(dec_str(qty)).unwrap(),
        product,
        commodity_class: None,
    };
    IndiaFeeSchedule::discount_broker_2026()
        .estimate_round_trip_fees(&req, Price::try_new(dec_str(exit)).unwrap())
        .unwrap()
}

fn assert_parity(product: FeeProduct, pname: &str) {
    let b = direct(product, OrderSide::Buy, "1000.00", "1010.00", "100");
    let f = round_trip_fees_str(
        "NSE:RELIANCE",
        "equity",
        pname,
        "buy",
        "1000.00",
        "1010.00",
        "100",
    )
    .unwrap();
    assert_eq!(f.brokerage, b.brokerage.amount());
    assert_eq!(f.stt, b.stt.amount());
    assert_eq!(f.exchange_charges, b.exchange_charges.amount());
    assert_eq!(f.gst, b.gst.amount());
    assert_eq!(f.stamp_duty, b.stamp_duty.amount());
    assert_eq!(f.sebi_charges, b.sebi_charges.amount());
    assert_eq!(
        f.total,
        f.brokerage + f.stt + f.exchange_charges + f.gst + f.stamp_duty + f.sebi_charges
    );
    assert!(f.total > Decimal::ZERO);
}

#[test]
fn intraday_equity_matches_schedule() {
    assert_parity(FeeProduct::Intraday, "intraday");
}

#[test]
fn delivery_equity_matches_schedule() {
    assert_parity(FeeProduct::Delivery, "delivery");
}

#[test]
fn single_leg_delivery_order_fees_str_matches_schedule() {
    for (side, sname) in [(OrderSide::Buy, "buy"), (OrderSide::Sell, "sell")] {
        let req = FeeEstimateRequest {
            instrument: InstrumentId::try_new(Exchange::Nse, "RELIANCE").unwrap(),
            instrument_kind: InstrumentKind::Equity,
            side,
            price: Price::try_new(dec_str("1250.50")).unwrap(),
            quantity: Quantity::try_new(dec_str("12")).unwrap(),
            product: FeeProduct::Delivery,
            commodity_class: None,
        };
        let want = IndiaFeeSchedule::discount_broker_2026()
            .estimate_order_fees(&req)
            .unwrap();
        let got =
            order_fees_str("NSE:RELIANCE", "equity", "delivery", sname, "1250.50", "12").unwrap();
        assert_eq!(got.brokerage, want.brokerage.amount());
        assert_eq!(got.stt, want.stt.amount());
        assert_eq!(got.exchange_charges, want.exchange_charges.amount());
        assert_eq!(got.gst, want.gst.amount());
        assert_eq!(got.stamp_duty, want.stamp_duty.amount());
        assert_eq!(got.sebi_charges, want.sebi_charges.amount());
        assert_eq!(
            got.total,
            got.brokerage
                + got.stt
                + got.exchange_charges
                + got.gst
                + got.stamp_duty
                + got.sebi_charges
        );
        assert!(got.total > Decimal::ZERO);
    }
    // Delivery buy pays stamp duty; delivery sell pays 0 stamp duty.
    let buy = order_fees_str("NSE:RELIANCE", "equity", "delivery", "buy", "1000", "10").unwrap();
    let sell = order_fees_str("NSE:RELIANCE", "equity", "delivery", "sell", "1000", "10").unwrap();
    assert!(buy.stamp_duty > Decimal::ZERO);
    assert_eq!(sell.stamp_duty, Decimal::ZERO);
}

#[test]
fn bad_decimal_is_error() {
    let e = round_trip_fees_str(
        "NSE:RELIANCE",
        "equity",
        "intraday",
        "buy",
        "abc",
        "1010",
        "100",
    )
    .unwrap_err();
    assert!(matches!(
        e,
        FeeInputError::InvalidDecimal {
            field: "entry_price",
            ..
        }
    ));
}

#[test]
fn bad_kind_is_error() {
    let e = round_trip_fees_str(
        "NSE:RELIANCE",
        "bond",
        "intraday",
        "buy",
        "1000",
        "1010",
        "100",
    )
    .unwrap_err();
    assert!(matches!(
        e,
        FeeInputError::InvalidEnum { field: "kind", .. }
    ));
}

#[test]
fn bad_side_is_error() {
    let e = round_trip_fees_str(
        "NSE:RELIANCE",
        "equity",
        "intraday",
        "long",
        "1000",
        "1010",
        "100",
    )
    .unwrap_err();
    assert!(matches!(
        e,
        FeeInputError::InvalidEnum { field: "side", .. }
    ));
}

#[test]
fn position_size_json_round_trips_and_rejects_garbage() {
    let req = serde_json::to_string(&sizing_req(24000, 23800)).unwrap();
    let out = position_size_json(&req).unwrap();
    let res: tantra_core::PositionSizingResult = serde_json::from_str(&out).unwrap();
    assert_eq!(res, position_size(&sizing_req(24000, 23800)).unwrap());
    assert!(position_size_json("{").is_err());
}
