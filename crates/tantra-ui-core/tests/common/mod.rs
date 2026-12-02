//! Test fixture only: deterministic synthetic daily bars. Never use from `src/`.
#![allow(dead_code)]

use rust_decimal::Decimal;
use rust_decimal::prelude::FromPrimitive;
use tantra_ui_core::strategy::MarketBar;

pub fn synthetic_test_bars(symbol: &str, count: usize) -> Vec<MarketBar> {
    let base_price = match symbol {
        s if s.contains("NIFTY50") => 24000.0,
        s if s.contains("BANKNIFTY") => 51000.0,
        s if s.contains("RELIANCE") => 2800.0,
        _ => 1000.0,
    };
    let mut bars = Vec::with_capacity(count);
    let mut curr = base_price;
    for i in 0..count {
        let cycle = ((i as f64) * 0.12).sin() * 0.015;
        let noise = (((i * 7 + 13) % 23) as f64 - 11.0) * 0.001;
        let open = curr;
        let close = (open * (1.0 + cycle + noise)).max(1.0);
        let high = open.max(close) * 1.006;
        let low = open.min(close) * 0.994;
        let d = |v: f64| Decimal::from_f64(v).unwrap_or(Decimal::ONE);
        bars.push(MarketBar {
            open: d(open),
            high: d(high),
            low: d(low),
            close: d(close),
            volume: 10000 + ((i * 137) % 5000) as u64,
        });
        curr = close;
    }
    bars
}
