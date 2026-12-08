//! Tests for `option_greeks` (Black-Scholes / Black-76 dispatch).

use rust_decimal::Decimal;
use tantra_core::OptionType;
use tantra_ui_api_wasm::pricing::{PricingModelKind, option_greeks};

fn dec(s: &str) -> Decimal {
    s.parse().unwrap()
}

fn close(a: Decimal, b: &str, tol: &str) {
    assert!(
        (a - dec(b)).abs() <= dec(tol),
        "{a} not within {tol} of {b}"
    );
}

fn bs(
    kind: OptionType,
    vol: &str,
) -> Result<
    tantra_market_compute::finance::pricing::Greeks,
    tantra_market_compute::finance::pricing::PricingError,
> {
    option_greeks(
        kind,
        PricingModelKind::BlackScholes,
        dec("100"),
        dec("100"),
        dec("1"),
        dec("0.05"),
        dec("0"),
        dec(vol),
    )
}

#[test]
fn black_scholes_call_known_values() {
    let g = bs(OptionType::Call, "0.2").unwrap();
    close(g.price, "10.4506", "0.001");
    close(g.delta, "0.6368", "0.001");
    assert!(g.gamma > Decimal::ZERO && g.vega > Decimal::ZERO);
}

#[test]
fn put_call_parity() {
    let c = bs(OptionType::Call, "0.2").unwrap().price;
    let p = bs(OptionType::Put, "0.2").unwrap().price;
    // C - P = S - K e^{-rT}
    close(c - p, "4.8771", "0.001");
}

#[test]
fn black76_call_positive_and_delta_bounded() {
    let g = option_greeks(
        OptionType::Call,
        PricingModelKind::Black76,
        dec("100"),
        dec("100"),
        dec("1"),
        dec("0.05"),
        dec("0"),
        dec("0.2"),
    )
    .unwrap();
    assert!(g.price > Decimal::ZERO);
    assert!(g.delta > Decimal::ZERO && g.delta < Decimal::ONE);
}

#[test]
fn invalid_vol_is_error() {
    assert!(bs(OptionType::Call, "0").is_err());
    assert!(bs(OptionType::Call, "-0.2").is_err());
}
