//! Test fixture only: deterministic synthetic daily bars. Never use from `src/`.
#![allow(dead_code)]

use rust_decimal::Decimal;
use rust_decimal::prelude::FromPrimitive;
use tantra_app::strategy_bridge::MarketBar;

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

use std::sync::Arc;

use chrono::{DateTime, Utc};
use tantra_app::market_bars::BlockingBarFetcher;
use tantra_app::strategy_bridge::BarSource;

/// Fixture bar source (no runtime needed).
pub struct FixtureBars;

#[async_trait::async_trait]
impl BarSource for FixtureBars {
    async fn daily_bars(
        &self,
        symbol: &str,
        _as_of: DateTime<Utc>,
    ) -> Result<Vec<MarketBar>, String> {
        Ok(synthetic_test_bars(symbol, 120))
    }
}

pub fn fixture_fetcher() -> BlockingBarFetcher {
    Arc::new(|symbol, _as_of| Ok(synthetic_test_bars(symbol, 120)))
}

/// Boot an in-process runtime REST server serving `days` weekday daily bars
/// for `symbol` on `exchange`, ending today. Returns its bound address.
#[cfg(feature = "serve")]
pub fn boot_runtime_with_daily_bars(
    exchange: tantra_core::Exchange,
    symbol: &str,
    days: usize,
) -> std::net::SocketAddr {
    use chrono::Datelike;
    use tantra_runtime_server::market_feed::wire::{
        BarAggregation, BarSpecification, PriceType, UnixNanos,
    };
    use tantra_runtime_server::market_feed::{ColumnarSliceBuilder, Dataset, DatasetReader};
    use tantra_runtime_server::{AppState, api_router_with};

    // Collect the last `days` weekdays ending today, oldest first.
    let mut dates = Vec::with_capacity(days);
    let mut cur = Utc::now().date_naive();
    while dates.len() < days {
        if !matches!(cur.weekday(), chrono::Weekday::Sat | chrono::Weekday::Sun) {
            dates.push(cur);
        }
        cur = cur.pred_opt().unwrap();
    }
    dates.reverse();

    let spec = BarSpecification::new(1, BarAggregation::Day, PriceType::Last);
    let mut builder = ColumnarSliceBuilder::new(
        tantra_core::InstrumentId::try_new(exchange, symbol).unwrap(),
        spec,
    );
    let mut price = 24000.0_f64;
    for (i, d) in dates.iter().enumerate() {
        let drift = (((i as f64) * 0.15).sin() * 0.012) + (((i * 7 + 3) % 11) as f64 - 5.0) * 0.001;
        let open = price;
        let close = (open * (1.0 + drift)).max(100.0);
        let high = open.max(close) * 1.006;
        let low = open.min(close) * 0.994;
        let dt = d.and_hms_opt(10, 0, 0).unwrap().and_utc();
        builder
            .push(
                UnixNanos::from_datetime(dt),
                open,
                high,
                low,
                close,
                250_000.0,
            )
            .unwrap();
        price = close;
    }
    let dataset = Dataset::from_slices(vec![builder.finish().unwrap()]).unwrap();
    let router = api_router_with(AppState::from_reader(DatasetReader::from_dataset(dataset)));
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    listener.set_nonblocking(true).unwrap();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let _enter = rt.enter();
        let listener = tokio::net::TcpListener::from_std(listener).unwrap();
        drop(_enter);
        rt.block_on(axum::serve(listener, router).into_future())
            .unwrap();
    });
    addr
}
