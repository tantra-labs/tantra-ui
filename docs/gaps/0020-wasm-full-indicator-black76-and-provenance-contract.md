# Gap 0020 — `tantra-ui-wasm` exposes only 8 of ~70 indicators and lacks Black-76 exchange-cutoff Greeks & multi-leg payoff bindings

- **Status**: open (2026-12-30)
- **Plan**: [`0013`](../plans/0013-cli-tui-and-wasm-canonical-v2-api-alignment.md) (root [`0037`](../../../docs/plans/0037-systematic-categorized-api-architecture.md))
- **Area**: `crates/tantra-ui-wasm`

## What's stubbed or hardcoded

1. `crates/tantra-ui-wasm/src/indicators.rs` and `browser_bindings.rs` export only 8 indicators (`adx`, `atr`, `bollinger`, `ema`, `macd`, `rsi`, `sma`, `stochastic`) whereas `tantra-market-compute` implements ~70 `Decimal` indicators.
2. `crates/tantra-ui-wasm/src/pricing.rs` and `payoff.rs` (1.1 KB) lack multi-leg option-structure payoff/Greeks aggregation (`evaluate_option_structure`) with Indian exchange IST expiry cutoffs (`15:30` NFO/BFO, `12:30` CDS, `23:30` MCX) and `Provenance`-stamped outputs.

## Why

`tantra-ui-wasm` bound individual indicator functions by hand before generic `IndicatorSpec` dispatch (`tantra-market` gap `0030`) was planned.

## How to close it

1. Add generic `compute_indicator_wasm(spec_json, bars_json)` backed by `tantra_market_compute::IndicatorSpec` so all ~70 zero-float `Decimal` indicators are available in browser/TUI charts without per-indicator boilerplate.
2. Expose `Black76Model` + multi-leg `evaluate_option_structure` and updated DP-inclusive fee schedules in `tantra-ui-wasm`, verified by `golden_parity_test.rs` and `wasm32-unknown-unknown` check (`make prod`).
