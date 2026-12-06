//! Shared indicator golden fixture parity (root gap 0016).

use rust_decimal::Decimal;
use serde_json::Value;
use tantra_ui_api_wasm::bindings::ApiError;
use tantra_ui_api_wasm::indicators::{ema, rsi, sma};

const FIXTURE: &str = include_str!("golden/indicator_parity.json");

fn dec(v: &Value) -> Decimal {
    v.as_str()
        .and_then(|s| s.parse::<Decimal>().ok())
        .expect("decimal string")
}

fn check(case: &str, got: Vec<Option<Decimal>>, want: &[Value]) {
    assert_eq!(got.len(), want.len(), "{case}: length");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        match (g, w.is_null()) {
            (None, true) => {}
            (Some(g), false) => {
                assert_eq!(g.round_dp(20), dec(w).round_dp(20), "{case}: row {i}");
            }
            _ => panic!("{case}: row {i} null mismatch: got {g:?}, want {w}"),
        }
    }
}

#[test]
fn sma_ema_rsi_match_golden_fixture() {
    let root: Value = serde_json::from_str(FIXTURE).expect("fixture json");
    let mut seen = 0;
    for c in root["cases"].as_array().expect("cases") {
        let name = c["case"].as_str().unwrap_or("?");
        let indicator = c["indicator"].as_str().unwrap_or("");
        let period = c["params"]["period"].as_u64().unwrap_or(0) as usize;
        let closes: Vec<Decimal> = c["closes"]
            .as_array()
            .expect("closes")
            .iter()
            .map(dec)
            .collect();
        let want = c["values"].as_array().expect("values");
        match indicator {
            "SMA" => {
                if closes.len() < period {
                    assert_eq!(sma(&closes, period), Err(ApiError::InsufficientData));
                    assert!(want.iter().all(Value::is_null), "{name}");
                } else {
                    check(name, sma(&closes, period).expect("sma"), want);
                }
            }
            "EMA" => {
                let got = ema(&closes, period)
                    .expect("ema")
                    .into_iter()
                    .map(Some)
                    .collect();
                check(name, got, want);
            }
            "RSI" => check(name, rsi(&closes, period).expect("rsi"), want),
            _ => continue,
        }
        seen += 1;
    }
    assert!(seen > 0, "no cases consumed");
}
