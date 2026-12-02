# 0014 — `tantra ask` backtest queries shell out to a generated Python script on synthetic bars

**Status**: open
**Filed**: 2026-12-02 — review of gap 0008 (root gap 0012) · **Kind**: design-flaw · **Severity**: high

## What's stubbed or hardcoded

- `crates/tantra-cli/src/runner.rs` (`run_ask`, the "direct backtest simulation query" branch) routes
  portfolio/rebalancing prompts to `crate::backtest_gen::handle_backtest_query` before any LLM is consulted.
- `crates/tantra-cli/src/backtest_gen.rs` `generate_python_script` (~l.194) writes a Python script that imports
  `tantra_examples.synthetic_bars` (~l.227) and builds every constituent's history from
  `synthetic_bars(sym, days=..., seed=idx * 7 + 11, base_price_paise=15_000 + idx * 800)` (~l.258);
  `handle_backtest_query` (~l.425) runs it with `python3` and prints the metrics as a backtest report.
- The resulting CAGR / Sharpe / drawdown are computed from seeded random bars, not market data, and the
  report does not say so.

## Why

A user asking "backtest a monthly-rebalanced NIFTY 30 portfolio with 5 lakh" gets numbers that look like a
real backtest. This is the same failure as closed gap 0008 (synthetic bars behind strategy run/tune/suggest)
on a different path, and it also breaks `.agents/rules/architecture-and-coupling.md` §2.5 ("Do not shell out
to generated Python scripts from Rust CLIs (`tantra-cli`) to run backtests; invoke `tantra-runtime` /
`tantra-ffi` directly") and `.agents/rules/interface-first-and-modularity.md` §1.3 (no fake defaults).

## How to close it

1. Replace the generated-script path with a call to the runtime backtest API (`POST /api/v2/backtests` via
   `tantra_runtime_api::client`) over real lakehouse bars, or fail with an explicit "portfolio backtests need
   the runtime" message.
2. Delete `generate_python_script` / the `synthetic_bars` import; keep only prompt parsing
   (`parse_backtest_query`, `parse_capital`, `parse_universe`, `parse_rebalance_cadence`) if still useful.
3. Until then, label the output "synthetic data — not a market backtest" so it cannot be mistaken for one.

**Verification**: a `tantra-cli` test that a backtest prompt either hits a stub runtime (`--server`, as in
`tests/strategy_cli_test.rs`) or returns the explicit unavailable error; `rg synthetic_bars crates/*/src`
returns nothing; `cargo clippy -p tantra-cli --all-targets --profile prod -- -D warnings`.

## Related

- Closed gap 0008; root gap 0012 (fabricated data presented as real).
- [0011](0011-ui-core-purity.md) (`backtest_gen.rs` float capital parsing).
