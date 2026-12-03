# 0014 — `tantra ask` backtest queries shell out to a generated Python script on synthetic bars

**Status**: open
**Filed**: 2026-12-02 — review of gap 0008 (root gap 0012) · **Kind**: design-flaw · **Severity**: high

## What's stubbed or hardcoded

- `crates/tantra-cli/src/backtest_gen.rs` `handle_backtest_query` now parses the prompt
  (`parse_backtest_query`) and returns an explicit "not available" `CliError::Execution`. The fabricated
  path (generated Python script on `synthetic_bars`, `python3` shell-out, synthetic metrics report) is
  removed. Real execution is still missing.

## Why

A user asking "backtest a monthly-rebalanced NIFTY 30 portfolio with 5 lakh" must get real results or an
honest error, never seeded-random metrics (root gap 0012, `.agents/rules/architecture-and-coupling.md` §2.5,
`.agents/rules/interface-first-and-modularity.md` §1.3).

## How to close it

Wire `tantra_runtime_api::client` `POST /api/v2/backtests` over real lakehouse bars in
`handle_backtest_query` (using the parsed `BacktestQuerySpec`), and render the runtime's real result.

**Verification**: a `tantra-cli` test that a backtest prompt returns the explicit unavailable error (`tests/backtest_ask_test.rs`) until it hits a stub runtime (`--server`, as in
`tests/strategy_cli_test.rs`); `rg synthetic_bars crates/*/src`
returns nothing; `cargo clippy -p tantra-cli --all-targets --profile prod -- -D warnings`.

## Related

- Closed gap 0008; root gap 0012 (fabricated data presented as real).
- [0011](0011-ui-core-purity.md) (`backtest_gen.rs` float capital parsing).
