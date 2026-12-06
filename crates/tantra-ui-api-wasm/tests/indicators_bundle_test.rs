//! Bollinger / MACD / ATR / ADX / Stochastic bundle (root gap 0016).

use rust_decimal::Decimal;
use serde_json::Value;
use tantra_ui_api_wasm::bindings::ApiError;
use tantra_ui_api_wasm::indicators::{adx, atr, bollinger, macd, stochastic};

const FIXTURE: &str = include_str!("golden/indicator_parity.json");

fn dec(v: &Value) -> Decimal {
    v.as_str()
        .and_then(|s| {
            s.parse::<Decimal>()
                .ok()
                .or_else(|| Decimal::from_scientific(s).ok())
                // Python emits `0E-30`-style zeros beyond Decimal's scale limit.
                .or_else(|| s.starts_with("0E").then_some(Decimal::ZERO))
        })
        .expect("decimal string")
}

fn d(n: i64) -> Decimal {
    Decimal::from(n)
}

fn close(g: Decimal, w: &Value, ctx: &str) {
    assert_eq!(g.round_dp(20), dec(w).round_dp(20), "{ctx}");
}

#[test]
fn bollinger_and_macd_match_golden_fixture() {
    let root: Value = serde_json::from_str(FIXTURE).expect("fixture json");
    let (mut nb, mut nm) = (0, 0);
    for c in root["cases"].as_array().expect("cases") {
        let name = c["case"].as_str().unwrap_or("?");
        let closes: Vec<Decimal> = c["closes"].as_array().unwrap().iter().map(dec).collect();
        let want = c["values"].as_array().unwrap();
        match c["indicator"].as_str().unwrap_or("") {
            "BollingerBands" => {
                let p = c["params"]["period"].as_u64().unwrap() as usize;
                let k = dec(&c["params"]["deviations"]);
                let got = bollinger(&closes, p, k).expect("bollinger");
                assert_eq!(got.len(), want.len(), "{name}");
                for (i, (g, w)) in got.iter().zip(want).enumerate() {
                    match (g, w.is_null()) {
                        (None, true) => {}
                        (Some((u, m, l)), false) => {
                            close(*u, &w["upper"], &format!("{name} upper {i}"));
                            close(*m, &w["middle"], &format!("{name} middle {i}"));
                            close(*l, &w["lower"], &format!("{name} lower {i}"));
                        }
                        _ => panic!("{name}: row {i} null mismatch"),
                    }
                }
                nb += 1;
            }
            "MACD" => {
                let f = c["params"]["fast"].as_u64().unwrap() as usize;
                let s = c["params"]["slow"].as_u64().unwrap() as usize;
                let sg = c["params"]["signal"].as_u64().unwrap() as usize;
                let got = macd(&closes, f, s, sg).expect("macd");
                assert_eq!(got.len(), want.len(), "{name}");
                for (i, (g, w)) in got.iter().zip(want).enumerate() {
                    match (g, w.is_null()) {
                        (None, true) => {}
                        (Some((m, s, h)), false) => {
                            close(*m, &w["macd"], &format!("{name} macd {i}"));
                            close(*s, &w["signal"], &format!("{name} signal {i}"));
                            close(*h, &w["histogram"], &format!("{name} hist {i}"));
                        }
                        _ => panic!("{name}: row {i} null mismatch"),
                    }
                }
                nm += 1;
            }
            _ => {}
        }
    }
    assert!(nb > 0 && nm > 0, "fixture had no bollinger/macd cases");
}

#[test]
fn constant_bars_give_zero_atr_and_flat_adx_lengths() {
    let h = vec![d(10); 40];
    let a = atr(&h, &h, &h, 14).expect("atr");
    assert_eq!(a.len(), 40);
    assert!(a.iter().flatten().all(|v| v.is_zero()));
    assert!(a.iter().any(Option::is_some));
    let x = adx(&h, &h, &h, 14).expect("adx");
    assert_eq!(x.len(), 40);
    assert!(x[0].is_none());
}

#[test]
fn stochastic_rising_series_pins_at_hundred() {
    let c: Vec<Decimal> = (1..=30).map(d).collect();
    let s = stochastic(&c, &c, &c, 5, 3).expect("stoch");
    assert_eq!(s.len(), 30);
    assert!(s[0].is_none());
    let (k, dv) = s[29].expect("value");
    assert_eq!(k, d(100));
    assert_eq!(dv, Some(d(100)));
}

#[test]
fn invalid_arguments_rejected() {
    let v = vec![d(1); 5];
    let bad = |e: ApiError| matches!(e, ApiError::InvalidArgument(_));
    assert!(bad(bollinger(&v, 0, d(2)).unwrap_err()));
    assert!(bad(macd(&v, 0, 26, 9).unwrap_err()));
    assert!(bad(macd(&v, 26, 12, 9).unwrap_err()));
    assert!(bad(macd(&v, 12, 26, 0).unwrap_err()));
    assert!(bad(atr(&v, &v, &v, 0).unwrap_err()));
    assert!(bad(adx(&v, &v, &v, 0).unwrap_err()));
    assert!(bad(stochastic(&v, &v, &v, 0, 3).unwrap_err()));
    assert!(bad(stochastic(&v, &v, &v, 3, 0).unwrap_err()));
    let short = vec![d(1); 4];
    assert!(bad(atr(&v, &short, &v, 3).unwrap_err()));
    assert!(bad(adx(&v, &v, &short, 3).unwrap_err()));
    assert!(bad(stochastic(&short, &v, &v, 3, 2).unwrap_err()));
}

fn bars_hlc(c: &Value) -> (Vec<Decimal>, Vec<Decimal>, Vec<Decimal>) {
    let rows = c["bars"].as_array().expect("bars");
    let col = |i: usize| rows.iter().map(|r| dec(&r[i])).collect::<Vec<_>>();
    (col(1), col(2), col(3))
}

#[test]
fn atr_adx_stochastic_match_golden_fixture() {
    let root: Value = serde_json::from_str(FIXTURE).expect("fixture json");
    let (mut na, mut nx, mut ns) = (0, 0, 0);
    for c in root["cases"].as_array().expect("cases") {
        let name = c["case"].as_str().unwrap_or("?");
        let want = c["values"].as_array().unwrap();
        let kind = c["indicator"].as_str().unwrap_or("");
        if !matches!(kind, "ATR" | "ADX" | "Stochastic") {
            continue;
        }
        let (h, l, cl) = bars_hlc(c);
        let p = c["params"]["period"].as_u64().unwrap() as usize;
        match kind {
            "ATR" | "ADX" => {
                let got = if kind == "ATR" {
                    atr(&h, &l, &cl, p).expect("atr")
                } else {
                    adx(&h, &l, &cl, p).expect("adx")
                };
                assert_eq!(got.len(), want.len(), "{kind} {name}");
                for (i, (g, w)) in got.iter().zip(want).enumerate() {
                    match (g, w.is_null()) {
                        (None, true) => {}
                        (Some(v), false) => close(*v, w, &format!("{kind} {name} {i}")),
                        _ => panic!("{kind} {name}: row {i} null mismatch"),
                    }
                }
                if kind == "ATR" {
                    na += 1;
                } else {
                    nx += 1;
                }
            }
            _ => {
                let dp = c["params"]["d_period"].as_u64().unwrap() as usize;
                let got = stochastic(&h, &l, &cl, p, dp).expect("stochastic");
                assert_eq!(got.len(), want.len(), "{name}");
                for (i, (g, w)) in got.iter().zip(want).enumerate() {
                    match (g, w.is_null()) {
                        (None, true) => {}
                        (Some((k, d)), false) => {
                            close(*k, &w["k"], &format!("{name} k {i}"));
                            match (d, w["d"].is_null()) {
                                (None, true) => {}
                                (Some(d), false) => close(*d, &w["d"], &format!("{name} d {i}")),
                                _ => panic!("{name}: row {i} d null mismatch"),
                            }
                        }
                        _ => panic!("{name}: row {i} null mismatch"),
                    }
                }
                ns += 1;
            }
        }
    }
    assert_eq!((na, nx, ns), (4, 4, 4), "atr/adx/stochastic case counts");
}
