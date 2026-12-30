# Gap 0019 — Ad-hoc `-EQ` stripping & HTTP calls in `tantra-app`, `tantra ask` off `AcpClient`, and missing CLI/TUI `C1`/`C4`–`C7` broker workflows

- **Status**: open (2026-12-30)
- **Plan**: [`0013`](../plans/0013-cli-tui-and-wasm-canonical-v2-api-alignment.md) (root [`0037`](../../../docs/plans/0037-systematic-categorized-api-architecture.md))
- **Area**: `crates/tantra-app`, `crates/tantra-ui-core`

## What's stubbed or hardcoded

1. `crates/tantra-app/src/market_feed.rs` performs ad-hoc `-EQ` suffix stripping instead of `tantra_core::InstrumentId::canonical_listing()` (noted in `HANDOFF.md` Plan 0033 follow-ups), and `tantra ask` still awaits full cutover onto `tantra-agent-acp`'s `AcpClient` (`agent` plan `0019`).
2. `tantra` CLI (`crates/tantra-app/src/args.rs`) and TUI expose paper study/scan/backtest commands but lack first-class commands and views for `C1` broker session health/renewal/egress, `C4`–`C5` order modify/cancel-all/smart/GTT/Super/multi-leg options, `C6` pre-trade basket margin calculator & scoped kill switches, and `C7` funds/holdings/day-tradebook/position conversion.

## Why

CLI/TUI surfaces were built against the initial `/studies/*` and `/backtests` runtime endpoints before full `C1`/`C4`–`C7` `/api/v2` broker endpoints (`tantra-runtime` plan `0020`) were specified.

## How to close it

1. Route all `tantra-app` REST/stream calls through generated `tantra_runtime_api::client`, adopt `InstrumentId::canonical_listing()`, and switch `tantra ask` exclusively to `/api/v2/acp`.
2. Add `session`, `order`, `margin`, `account`, and `kill-switch` CLI subcommands and TUI views with offline golden-fixture tests in `crates/tantra-app/tests/` (`make prod`).
