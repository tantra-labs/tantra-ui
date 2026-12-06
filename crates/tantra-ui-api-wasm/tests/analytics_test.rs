//! Tests for analytics bindings.

use rust_decimal::Decimal;
use tantra_ui_api_wasm::ApiError;
use tantra_ui_api_wasm::analytics::{
    beta, conditional_value_at_risk, correlation, drawdown, max_drawdown, realized_volatility,
    sharpe_ratio, sortino_ratio, tracking_error, value_at_risk,
};

fn dec(s: &str) -> Decimal {
    s.parse().unwrap()
}

#[test]
fn sharpe_of_constant_returns_errors() {
    let returns = vec![dec("0.01"), dec("0.01")];
    assert_eq!(sharpe_ratio(&returns, 252), Err(ApiError::InsufficientData));
}

#[test]
fn sharpe_positive_for_uptrending_series() {
    let returns = vec![
        dec("0.01"),
        dec("0.02"),
        dec("0.015"),
        dec("0.03"),
        dec("0.02"),
    ];
    let s = sharpe_ratio(&returns, 252).unwrap();
    assert!(s > Decimal::ZERO);
}

#[test]
fn sharpe_insufficient_data() {
    assert_eq!(
        sharpe_ratio(&[dec("0.01")], 252),
        Err(ApiError::InsufficientData)
    );
    assert_eq!(
        sharpe_ratio(&[dec("0.01"), dec("0.02")], 0),
        Err(ApiError::InvalidArgument(
            "periods_per_year must be > 0".to_string()
        ))
    );
}

#[test]
fn sortino_positive_for_uptrending_series() {
    let returns = vec![
        dec("0.01"),
        dec("0.02"),
        dec("0.015"),
        dec("0.03"),
        dec("0.02"),
        dec("-0.005"),
    ];
    let s = sortino_ratio(&returns, 252).unwrap();
    assert!(s > Decimal::ZERO);
}

#[test]
fn drawdown_of_peak_then_trough() {
    // equity 100 -> 120 -> 90: peak 120, trough 90 => 25% drawdown.
    let equity = vec![dec("100"), dec("120"), dec("90")];
    assert_eq!(drawdown(&equity).unwrap(), dec("0.25"));
}

#[test]
fn drawdown_monotonic_is_zero() {
    let equity = vec![dec("100"), dec("110"), dec("120")];
    assert_eq!(drawdown(&equity).unwrap(), Decimal::ZERO);
}

#[test]
fn drawdown_empty_errors() {
    assert_eq!(drawdown(&[]), Err(ApiError::InsufficientData));
}

#[test]
fn value_at_risk_golden() {
    // sorted ascending: [-0.08, -0.05, -0.02, -0.01, 0.01, 0.02, 0.03, 0.04]
    // rank = floor((1 - 0.75) * 8) = 2 -> sorted[2] = -0.02 -> VaR = 0.02
    let returns = vec![
        dec("-0.05"),
        dec("-0.02"),
        dec("0.01"),
        dec("0.03"),
        dec("-0.08"),
        dec("0.04"),
        dec("-0.01"),
        dec("0.02"),
    ];
    let result = value_at_risk(&returns, dec("0.75")).unwrap();
    assert_eq!(result, dec("0.02"));
}

#[test]
fn conditional_value_at_risk_golden() {
    // mean of sorted[0..=2] = (-0.08 + -0.05 + -0.02) / 3 = -0.05 -> CVaR = 0.05
    let returns = vec![
        dec("-0.05"),
        dec("-0.02"),
        dec("0.01"),
        dec("0.03"),
        dec("-0.08"),
        dec("0.04"),
        dec("-0.01"),
        dec("0.02"),
    ];
    let result = conditional_value_at_risk(&returns, dec("0.75")).unwrap();
    assert_eq!(result, dec("0.05"));
}

#[test]
fn correlation_requires_two_points() {
    let a = vec![dec("1.0")];
    let b = vec![dec("1.0")];
    assert!(correlation(&a, &b).is_err());
}

#[test]
fn extended_quant_wrappers_work() {
    let asset = vec![dec("0.02"), dec("0.04"), dec("-0.01"), dec("0.03")];
    let bench = vec![dec("0.01"), dec("0.02"), dec("-0.01"), dec("0.02")];
    assert!(tracking_error(&asset, &bench, 252).unwrap() > Decimal::ZERO);
    assert!(beta(&asset, &bench).unwrap() > Decimal::ZERO);
    assert!(realized_volatility(&asset, 252).unwrap() > Decimal::ZERO);
    let equity = vec![dec("100"), dec("120"), dec("90")];
    assert_eq!(max_drawdown(&equity).unwrap(), dec("0.25"));
}

#[test]
fn sharpe_and_sortino_match_core_kernel() {
    let returns = vec![
        dec("0.02"),
        dec("-0.01"),
        dec("0.03"),
        dec("-0.02"),
        dec("0.015"),
    ];
    let series: tantra_core::QuantSeries = returns.clone().into();
    let factor = Decimal::from(252u32);
    assert_eq!(
        sharpe_ratio(&returns, 252).unwrap(),
        tantra_core::sharpe_ratio(&series, Decimal::ZERO, factor).unwrap()
    );
    assert_eq!(
        sortino_ratio(&returns, 252).unwrap(),
        tantra_core::sortino_ratio(&series, Decimal::ZERO, factor).unwrap()
    );
}

#[test]
fn sortino_without_downside_is_insufficient_data() {
    // Gap 0015: target-0 downside; an all-positive series has none.
    let returns = vec![dec("0.01"), dec("0.02"), dec("0.03")];
    assert_eq!(
        sortino_ratio(&returns, 252),
        Err(ApiError::InsufficientData)
    );
}
