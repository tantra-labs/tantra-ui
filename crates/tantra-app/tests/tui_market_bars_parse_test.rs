#![cfg(feature = "tui")]
use rust_decimal::Decimal;
use serde_json::json;
use tantra_app::tui::market_feed::{PriceFeedError, parse_market_bars};

#[test]
fn parses_string_and_number_fields() {
    let body = json!({"data": {"bars": [
        {"open": "100.5", "high": 102, "low": "99.25", "close": 101.75, "volume": 1200},
        {"open": 101, "high": "103", "low": 100, "close": "102", "volume": "3400"},
    ]}});
    let bars = parse_market_bars(&body).unwrap();
    assert_eq!(bars.len(), 2);
    assert_eq!(bars[0].open, Decimal::new(1005, 1));
    assert_eq!(bars[0].high, Decimal::new(102, 0));
    assert_eq!(bars[0].low, Decimal::new(9925, 2));
    assert_eq!(bars[0].close, Decimal::new(10175, 2));
    assert_eq!(bars[0].volume, 1200);
    assert_eq!(bars[1].volume, 3400);
}

#[test]
fn missing_volume_is_bad_body_not_zero() {
    let body = json!({"bars": [{"open": 1, "high": 2, "low": 1, "close": 2}]});
    assert!(matches!(
        parse_market_bars(&body),
        Err(PriceFeedError::BadBody(_))
    ));
}

#[test]
fn invalid_volume_is_bad_body() {
    let body = json!({"bars": [{"open": 1, "high": 2, "low": 1, "close": 2, "volume": "x"}]});
    assert!(matches!(
        parse_market_bars(&body),
        Err(PriceFeedError::BadBody(_))
    ));
}

#[test]
fn empty_bars_is_no_bars() {
    let body = json!({"data": {"bars": []}});
    assert_eq!(parse_market_bars(&body), Err(PriceFeedError::NoBars));
}
