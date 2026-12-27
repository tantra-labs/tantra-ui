//! Tests for margin bindings.

use rust_decimal::Decimal;
use tantra_core::types::{Exchange, InstrumentId, Price, Quantity};
use tantra_ui_wasm::margin::{margin_required, margin_required_pct};

fn dec(s: &str) -> Decimal {
    s.parse().unwrap()
}

fn price(s: &str) -> Price {
    Price::try_new(dec(s)).unwrap()
}

#[test]
fn leverage_two_halves_margin() {
    let inst = InstrumentId::try_new(Exchange::Nfo, "NIFTY").unwrap();
    let m = margin_required(&inst, price("20000"), Quantity::from_u64(50), dec("2"));
    // notional = 1,000,000 / 2 = 500,000
    assert_eq!(m.amount(), dec("500000"));
}

#[test]
fn leverage_one_equals_notional() {
    let inst = InstrumentId::try_new(Exchange::Nse, "RELIANCE").unwrap();
    let m = margin_required(&inst, price("2500"), Quantity::from_u64(10), Decimal::ONE);
    assert_eq!(m.amount(), dec("25000"));
}

#[test]
fn zero_or_negative_leverage_defaults_to_one() {
    let inst = InstrumentId::try_new(Exchange::Nse, "TCS").unwrap();
    let m = margin_required(&inst, price("1000"), Quantity::from_u64(5), Decimal::ZERO);
    assert_eq!(m.amount(), dec("5000"));
}

#[test]
fn margin_required_pct_computes_exact_decimal() {
    assert_eq!(margin_required_pct("100000", "15").unwrap(), "15000");
    assert_eq!(margin_required_pct("1234.50", "12.5").unwrap(), "154.3125");
    assert_eq!(margin_required_pct("0", "20").unwrap(), "0");
    assert_eq!(margin_required_pct("50000", "0").unwrap(), "0");
}

#[test]
fn margin_required_pct_rejects_invalid_and_negative_inputs() {
    assert!(margin_required_pct("-100", "10").is_err());
    assert!(margin_required_pct("100", "-5").is_err());
    assert!(margin_required_pct("not-a-number", "10").is_err());
    assert!(margin_required_pct("100", "NaN").is_err());
    assert!(margin_required_pct("", "10").is_err());
}
