# 0013 — CLI, TUI, and WASM Canonical `/api/v2` API Alignment

**Status**: Proposed (2026-12-30)  
**Master Plan**: root [`0037`](../../../docs/plans/0037-systematic-categorized-api-architecture.md)  
**Target Scope**: `tantra-ui` (`tantra-ui-core`, `tantra-app`, `tantra-ui-wasm`)

---

## 0. Executive Summary & Objective

Align all three native/WASM workstation surfaces in `tantra-ui` (L5: `tantra` CLI, Ratatui TUI, and `tantra-ui-wasm`) with the categorized `/api/v2` contract (`C1`–`C12`): route every CLI/TUI HTTP and `/stream` interaction exclusively through `tantra_runtime_api::client` with `InstrumentId::canonical_listing()`, expose operator workflows for broker session health, smart/modify/GTT/Super orders, pre-trade basket margins, funds/holdings/position conversion, and scoped kill switches, and expand `tantra-ui-wasm` to full `IndicatorSpec` + Black-76 options parity.

---

## 1. Context & Gaps Covered

| Gap | Summary |
|---|---|
| [`0019`](../gaps/0019-cli-tui-generated-v2-client-orders-margins-and-canonical-ids.md) | Route all CLI/TUI calls through generated `tantra_runtime_api::client` + `/api/v2/acp` + `/api/v2/stream`, replace ad-hoc `-EQ` strips in `market_feed.rs` with `InstrumentId::canonical_listing()`, and add `sessions`, `orders` (`modify`/`smart`/`gtt`/`super`), `margins`, `funds`/`holdings`, and `kill-switch` commands/views |
| [`0020`](../gaps/0020-wasm-full-indicator-black76-and-provenance-contract.md) | Expand `tantra-ui-wasm` from 8 indicators & Black-Scholes-only pricing to full `IndicatorSpec` catalog, Black-76 exchange-cutoff Greeks, multi-leg payoff/margin preview, and DP-charge-inclusive fee parity |

---

## 2. Component Specifications & Phases

### Phase 1 — CLI & TUI Canonical `/api/v2` Client & Trading Workflows (`0019`)
1. Eliminate remaining ad-hoc URL builders and `-EQ` string stripping (`crates/tantra-app/src/market_feed.rs`) in favor of `tantra_runtime_api::client` and `InstrumentId::canonical_listing()`; finish `tantra ask` migration onto `AcpClient` (`/api/v2/acp`).
2. Add deterministic CLI subcommands (honoring gap `0018` `--output json|table` contract) and TUI panes for `tantra session {status,login,renew,egress}`, `tantra order {place,modify,cancel,cancel-all,smart,basket,gtt,super}`, `tantra margin {order,basket}`, `tantra account {funds,positions,holdings,trades,convert}`, and `tantra risk kill-switch`.

### Phase 2 — `tantra-ui-wasm` Compute & Pricing Parity (`0020`)
- Delegate `tantra-ui-wasm` indicators to `tantra_market_compute::IndicatorSpec` (all ~70 zero-float `Decimal` indicators instead of the 8 hardcoded functions in `crates/tantra-ui-wasm/src/indicators.rs`), expose `Black76Model` Greeks with Indian exchange IST expiry cutoffs alongside `BlackScholesModel`, and align fee/DP-charge & multi-leg payoff helpers with `tantra-core` (`core 0023, 0024`).

### Verification
- Offline fixture tests + golden parity tests in `crates/*/tests/` (zero inline `#[cfg(test)]`), `wasm32-unknown-unknown` target check, `cargo fmt --check`, `cargo clippy --workspace --all-targets --profile prod -- -D warnings`, `make prod`.
