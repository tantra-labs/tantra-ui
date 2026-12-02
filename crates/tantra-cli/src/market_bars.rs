//! Daily market bars for strategy run/tune/suggest, fetched from the configured
//! runtime (`GET /api/v2/bars/{id}`). There is no synthetic fallback: when the
//! runtime cannot supply bars the caller gets an actionable error.

use std::sync::Arc;

use chrono::{DateTime, Duration, Utc};
use tantra_runtime_api::client::{BlockingRuntimeClient, ClientError};
use tantra_tui::market_feed::{
    DEFAULT_RUNTIME_BASE, PriceFeed, PriceFeedError, bars_path_id, parse_market_bars,
};
use tantra_ui_core::strategy::MarketBar;

use crate::runner::resolve_cli_runtime;

/// Days of history requested ending at `as_of`.
const LOOKBACK_DAYS: i64 = 200;

/// Synchronous bar fetcher injected into the jobs runtime (tests swap it).
pub type BlockingBarFetcher =
    Arc<dyn Fn(&str, DateTime<Utc>) -> Result<Vec<MarketBar>, String> + Send + Sync>;

fn runtime_target(server: Option<&str>) -> (String, Option<String>) {
    resolve_cli_runtime(server).unwrap_or_else(|| (DEFAULT_RUNTIME_BASE.to_string(), None))
}

fn unreachable_msg(symbol: &str, base: &str) -> String {
    format!(
        "market bars unavailable for {symbol}: cannot reach the runtime at {base} (start `tantra serve <data_dir>`)"
    )
}

fn no_bars_msg(symbol: &str) -> String {
    format!("no daily bars for {symbol} in the runtime dataset")
}

fn feed_error_msg(symbol: &str, base: &str, err: PriceFeedError) -> String {
    match err {
        PriceFeedError::Unreachable(_) => unreachable_msg(symbol, base),
        PriceFeedError::NoBars => no_bars_msg(symbol),
        PriceFeedError::Http(status) => {
            format!(
                "market bars unavailable for {symbol}: runtime at {base} answered HTTP {status}"
            )
        }
        PriceFeedError::BadBody(m) => {
            format!("market bars unavailable for {symbol}: malformed bars response ({m})")
        }
    }
}

/// Async fetch for use inside a Tokio runtime.
pub async fn fetch_daily_bars(
    symbol: &str,
    as_of: DateTime<Utc>,
    server: Option<&str>,
) -> Result<Vec<MarketBar>, String> {
    let (base, token) = runtime_target(server);
    let from = as_of.date_naive() - Duration::days(LOOKBACK_DAYS);
    PriceFeed::new(base.clone(), token)
        .daily_bars(symbol, from)
        .await
        .map_err(|e| feed_error_msg(symbol, &base, e))
}

fn fetch_blocking_inner(
    symbol: &str,
    as_of: DateTime<Utc>,
    server: Option<&str>,
) -> Result<Vec<MarketBar>, String> {
    let (base, token) = runtime_target(server);
    let from = (as_of.date_naive() - Duration::days(LOOKBACK_DAYS))
        .format("%Y-%m-%d")
        .to_string();
    let client =
        BlockingRuntimeClient::new(&base, token).map_err(|_| unreachable_msg(symbol, &base))?;
    let body = client
        .bars(&bars_path_id(symbol), "1d", Some(&from), None)
        .map_err(|e| match e {
            ClientError::Http { status: 404, .. } => no_bars_msg(symbol),
            ClientError::Http { status, .. } => {
                feed_error_msg(symbol, &base, PriceFeedError::Http(status))
            }
            ClientError::BadBody(m) => feed_error_msg(symbol, &base, PriceFeedError::BadBody(m)),
            _ => unreachable_msg(symbol, &base),
        })?;
    parse_market_bars(&body).map_err(|e| feed_error_msg(symbol, &base, e))
}

/// Blocking fetch for sync call sites. Safe to call from a Tokio worker or
/// blocking-pool thread: when a runtime context is present the HTTP work runs
/// on a dedicated OS thread so the blocking client never nests a runtime.
pub fn fetch_daily_bars_blocking(
    symbol: &str,
    as_of: DateTime<Utc>,
    server: Option<&str>,
) -> Result<Vec<MarketBar>, String> {
    if tokio::runtime::Handle::try_current().is_ok() {
        std::thread::scope(|scope| {
            scope
                .spawn(|| fetch_blocking_inner(symbol, as_of, server))
                .join()
                .unwrap_or_else(|_| {
                    Err(format!(
                        "market bars unavailable for {symbol}: fetch panicked"
                    ))
                })
        })
    } else {
        fetch_blocking_inner(symbol, as_of, server)
    }
}
