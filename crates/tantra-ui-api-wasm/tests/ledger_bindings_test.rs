//! Tests for XIRR / TWRR ledger bindings (gap 0015).

use chrono::NaiveDate;
use rust_decimal::Decimal;
use tantra_ui_api_wasm::ApiError;
use tantra_ui_api_wasm::ledger_bindings::{FlowDto, ValuationDto, twrr_series, xirr};

fn dec(s: &str) -> Decimal {
    s.parse().unwrap()
}

fn d(s: &str) -> NaiveDate {
    s.parse().unwrap()
}

fn flow(date: &str, amount: &str) -> FlowDto {
    FlowDto {
        date: d(date),
        amount: dec(amount),
    }
}

#[test]
fn xirr_two_flows_one_year_is_ten_percent() {
    // Ledger convention: flows are investor deposits (+), terminal is value.
    let flows = vec![flow("2023-01-01", "1000")];
    let terminal = flow("2024-01-01", "1100");
    // 365 days: (1100/1000)^(365/365) - 1 = 0.10 exactly.
    let rate = xirr(&flows, &terminal).unwrap();
    assert_eq!(rate.round_dp(6), dec("0.100000"));
}

#[test]
fn xirr_without_sign_change_is_insufficient_data() {
    let flows = vec![flow("2023-01-01", "-1000")];
    let terminal = flow("2024-01-01", "1100");
    assert_eq!(xirr(&flows, &terminal), Err(ApiError::InsufficientData));
}

#[test]
fn xirr_without_flows_is_insufficient_data() {
    let terminal = flow("2024-01-01", "1100");
    assert_eq!(xirr(&[], &terminal), Err(ApiError::InsufficientData));
}

#[test]
fn twrr_with_mid_period_flow_ignores_the_deposit() {
    let pts = vec![
        ValuationDto {
            date: d("2024-01-01"),
            market_value: dec("1000"),
            external_flow: dec("0"),
        },
        // +10% on 1000 -> 1100, then a 1000 deposit lands the same day-end.
        ValuationDto {
            date: d("2024-02-01"),
            market_value: dec("2100"),
            external_flow: dec("1000"),
        },
        // 2100 -> 2310 = +10% again.
        ValuationDto {
            date: d("2024-03-01"),
            market_value: dec("2310"),
            external_flow: dec("0"),
        },
    ];
    let series = twrr_series(&pts).unwrap();
    let last = series.last().unwrap();
    assert_eq!(last.0, d("2024-03-01"));
    // (1.1 * 1.1) - 1 = 0.21 regardless of the deposit.
    assert_eq!(last.1.round_dp(6), dec("0.210000"));
}

#[test]
fn twrr_unsorted_dates_are_invalid_argument() {
    let pts = vec![
        ValuationDto {
            date: d("2024-02-01"),
            market_value: dec("1000"),
            external_flow: dec("0"),
        },
        ValuationDto {
            date: d("2024-01-01"),
            market_value: dec("1100"),
            external_flow: dec("0"),
        },
    ];
    assert!(matches!(
        twrr_series(&pts),
        Err(ApiError::InvalidArgument(_))
    ));
}
