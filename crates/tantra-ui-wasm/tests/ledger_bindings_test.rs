//! Tests for XIRR / TWRR ledger bindings (gap 0015).

use chrono::NaiveDate;
use rust_decimal::Decimal;
use tantra_ui_wasm::ApiError;
use tantra_ui_wasm::ledger_bindings::{FlowDto, ValuationDto, twrr_series, xirr};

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

// ---- lot-SIP rebalancer bindings (gap 0015) ----

mod lot_sip {
    use serde_json::{Value, json};
    use tantra_core::{Exchange, InstrumentId, Price, Quantity};
    use tantra_ui_wasm::ApiError;
    use tantra_ui_wasm::ledger_bindings::{rebalance_lot_pool_json, simulate_lot_sip_json};

    fn id(s: &str) -> Value {
        serde_json::to_value(InstrumentId::try_new(Exchange::Nse, s).unwrap()).unwrap()
    }

    fn px(v: &str) -> Value {
        serde_json::to_value(Price::try_new(v.parse().unwrap()).unwrap()).unwrap()
    }

    fn entries(rows: &[(&str, Value)]) -> String {
        let v: Vec<Value> = rows
            .iter()
            .map(|(s, v)| json!({"instrument": id(s), "value": v}))
            .collect();
        serde_json::to_string(&v).unwrap()
    }

    fn session(date: &str, a: &str, b: &str, lots: &str) -> Value {
        json!({
            "date": date,
            "prices": serde_json::from_str::<Value>(&entries(&[("A", px(a)), ("B", px(b))])).unwrap(),
            "lots": lots,
        })
    }

    fn config() -> String {
        serde_json::to_string(&tantra_ledger::allocation::RebalanceConfig::default()).unwrap()
    }

    #[test]
    fn rebalance_buys_both_names_with_empty_holdings() {
        let prices = entries(&[("A", px("100")), ("B", px("100"))]);
        let out = rebalance_lot_pool_json(&prices, "[]", "10000", "1", &config()).unwrap();
        let plan: Value = serde_json::from_str(&out).unwrap();
        let buys = plan["buys"].as_array().unwrap();
        assert_eq!(buys.len(), 2);
        let zero = serde_json::to_value(Quantity::try_new("0".parse().unwrap()).unwrap()).unwrap();
        for b in buys {
            assert_ne!(b["value"], zero);
        }
        assert!(plan["sells"].as_array().unwrap().is_empty());
    }

    #[test]
    fn simulate_three_sessions_has_structural_invariants() {
        let sessions = json!([
            session("2024-01-01", "100", "100", "1"),
            session("2024-02-01", "100", "200", "1"),
            session("2024-03-01", "100", "200", "0"),
        ]);
        let cfg = json!({"rebalance": serde_json::from_str::<Value>(&config()).unwrap(), "ignore_unaffordable": false});
        let out = simulate_lot_sip_json("0", &sessions.to_string(), &cfg.to_string()).unwrap();
        let sim: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(sim["rebalances"].as_array().unwrap().len(), 3);
        assert_eq!(sim["equity_curve"].as_array().unwrap().len(), 3);
        let cash: rust_decimal::Decimal = sim["final_cash"]["amount"]
            .as_str()
            .unwrap()
            .parse()
            .unwrap();
        assert!(cash >= rust_decimal::Decimal::ZERO);
    }

    #[test]
    fn malformed_json_is_invalid_argument() {
        let e = rebalance_lot_pool_json("not json", "[]", "0", "1", &config()).unwrap_err();
        assert!(matches!(e, ApiError::InvalidArgument(_)));
        let e = simulate_lot_sip_json("0", "{", &config()).unwrap_err();
        assert!(matches!(e, ApiError::InvalidArgument(_)));
        let e = rebalance_lot_pool_json("[]", "[]", "x", "1", &config()).unwrap_err();
        assert!(matches!(e, ApiError::InvalidArgument(_)));
    }

    #[test]
    fn duplicate_instrument_entries_are_rejected() {
        let prices = entries(&[("A", px("100")), ("A", px("101"))]);
        let e = rebalance_lot_pool_json(&prices, "[]", "0", "1", &config()).unwrap_err();
        assert!(matches!(e, ApiError::InvalidArgument(_)));
    }
}
