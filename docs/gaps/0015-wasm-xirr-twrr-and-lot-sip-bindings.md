# Gap 0015: `tantra-ui-wasm` Lacks `xirr` / `twrr_series` and Discrete Lot-SIP Rebalance Browser Bindings

- **Severity**: medium
- **Status**: open (narrowed 2026-12-20: `xirr` / `twrrSeries` exported via `src/ledger_bindings.rs` + `browser_bindings.rs`, wasm32 + `--features browser` green, tests `ledger_bindings_test.rs`; sign convention: deposits positive, withdrawals negative, terminal value positive. `rebalanceEqualWeightLotPool` / `simulateEqualWeightLotSip` landed 2026-12-21 (ledger types are serde-ready; India discount fee schedule; tests in `ledger_bindings_test.rs`; instrument maps cross as `{instrument, value}` arrays). Remaining: only the `tantra-ui-web` stand-in deletion, gap 0093.)
- **Area**: `crates/tantra-ui-wasm` (`Cargo.toml`, `src/analytics.rs`, `src/browser_bindings.rs`)
- **Related**: `tantra-ledger` gap `0027`, `tantra-runtime` gap `0056`, `tantra-ui-web` gap `0093`

## Problem

`tantra-ui-wasm` exports `sma`, `sharpeRatio`, `valueAtRisk`, `conditionalValueAtRisk`, `trackingError`, `correlation`, `beta`, `maxDrawdown`, `realizedVolatility`, `roundTripFees`, and single-leg `orderFees` to browser callers, but does **not** link `tantra-ledger` (`performance::xirr`, `performance::twrr_series`, or discrete allocation / lot-SIP rebalancing):

1. **No WASM `xirr` / `twrrSeries` Export**: Exact-`Decimal` Newton/bisection `xirr` and `twrr_series` live in `tantra-ledger::performance::xirr` (`L1`, WASM-compatible), so `tantra-ui-web` currently evaluates money-weighted XIRR in `decimal.js` on the client when running local range simulations before `tantra-runtime` gap `0056` lands.
2. **No WASM Discrete Lot-SIP Rebalancer Export**: Once `tantra-ledger` gap `0027` (`lot_rebalance`) lands, exposing `rebalanceEqualWeightLotPool` and `simulateEqualWeightLotSip` through `tantra-ui-wasm` will allow both the Leptos Studio (`tantra-ui-app`), CLI/TUI, and `tantra-ui-web` offline previews to share a single Rust implementation.

## Required Changes

1. Verify `tantra-ledger` (unified crate) compiles cleanly for `wasm32-unknown-unknown` with zero OS/clock/I/O dependencies, and add it as a workspace dependency of `tantra-ui-wasm`.
2. Export `#[wasm_bindgen(js_name = xirr)]` and `#[wasm_bindgen(js_name = twrrSeries)]` in `browser_bindings.rs` marshaling JSON arrays of `{ date, amount }` decimal strings.
3. Once `tantra-ledger` gap `0027` closes, export `rebalanceEqualWeightLotPool` to WASM and delete the TypeScript stand-in in `tantra-ui-web` (gap `0093`).
