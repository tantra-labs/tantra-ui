//! # व्यापार・face tantra-ui-wasm
//!
//! Canonical WASM-safe computation and browser `wasm_bindgen` bridge for the
//! Tantra workstation and `tantra-ui-web`.
//!
//! Every financial computation here is deterministic, zero-I/O, and exact
//! `rust_decimal::Decimal` over `tantra-core` wire types. Browser DOM /
//! `wasm-bindgen` bindings live in [`browser_bindings`] and [`charts`] behind
//! the optional `browser` Cargo feature (`cdylib` target), keeping native
//! consumers (`tantra-app`, native tests) free of JS/DOM dependencies.
//!
//! Contracts:
//! - **WASM-safe**: no `tokio`, no filesystem, no OS threads.
//! - **Zero-floats**: all math is `Decimal`; `f64` conversion in [`charts`] is
//!   strictly isolated at the `window.tantraCharts` JS bridge boundary.
//! - **Tests in `tests/`**: `analytics_test.rs`, `costs_test.rs`,
//!   `golden_parity_test.rs`, `indicators_test.rs`, `ledger_bindings_test.rs`, `margin_test.rs`,
//!   `pairing_test.rs`, `paper_test.rs`, `payoff_test.rs`, `pricing_test.rs`,
//!   `replay_test.rs`, `screener_test.rs`.

pub mod analytics;
pub mod bindings;
#[cfg(feature = "browser")]
pub mod browser_bindings;
#[cfg(feature = "browser")]
pub mod charts;
pub mod costs;
pub mod indicators;
pub mod ledger_bindings;
pub mod margin;
pub mod pairing;
pub mod paper;
pub mod payoff;
pub mod pricing;
pub mod replay;
pub mod screener;

pub use analytics::{
    beta, conditional_value_at_risk, correlation, drawdown, max_drawdown, realized_volatility,
    sharpe_ratio, sortino_ratio, tracking_error, value_at_risk,
};
pub use bindings::{ApiError, ApiResult, Bindings};
#[cfg(feature = "browser")]
pub use browser_bindings::{
    beta_js, conditional_value_at_risk_js, correlation_js, ema_js, margin_required_js,
    max_drawdown_js, order_fees_js, realized_volatility_js, round_trip_fees_js, rsi_js,
    sharpe_ratio_js, sma_js, tracking_error_js, value_at_risk_js,
};
#[cfg(feature = "browser")]
pub use charts::canvas::engine::{CanvasEngine, ChartId, SeriesKind, SeriesStyle};
#[cfg(feature = "browser")]
pub use charts::theme::ChartTheme;
#[cfg(feature = "browser")]
pub use charts::types::CandleData;
#[cfg(feature = "browser")]
pub use charts::{
    add_volume_overlay_wasm as add_volume_overlay, destroy_chart_wasm as destroy_chart,
    mount_chart_wasm as mount_chart, refresh_theme_all_wasm as refresh_theme_all,
    set_series_wasm as set_series, update_last_wasm as update_last,
};
pub use costs::{
    FEE_SCHEDULE_ID, FeeInputError, RoundTripFees, order_fees, order_fees_str, position_size,
    position_size_json, round_trip_fees, round_trip_fees_str,
};
pub use indicators::{adx, atr, bollinger, ema, macd, rsi, sma, stochastic};
pub use margin::{margin_required, margin_required_pct};
pub use pairing::pair_series;
pub use paper::PaperSession;
pub use payoff::{OptionType, payoff};
pub use pricing::{PricingModelKind, notional, option_greeks, pnl};
pub use replay::{PositionView, replay_ticks};
pub use screener::{ScanError, apply_scan};
