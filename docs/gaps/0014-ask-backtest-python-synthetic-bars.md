# 0014 — `tantra ask` backtest queries shell out to a generated Python script on synthetic bars

**Status**: open
**Filed**: 2026-12-02 — review of gap 0008 (root gap 0012) · **Kind**: design-flaw · **Severity**: high

## What's stubbed or hardcoded

- Narrowed (slice A2): prompts naming explicit `SYMBOL.EXCHANGE` (or `EXCHANGE:SYMBOL`) instruments now run
  through the runtime `POST /api/v2/backtests` + `GET /api/v2/backtests/{id}` (client methods from
  tantra-runtime `36f1d09`) when `--server` is given; the runtime's metrics/assumptions/validation are
  rendered as returned. Without `--server` the CLI errors (no in-process fallback).
- Remaining: named universes (Alpha30, NIFTY 30, ...) still return an explicit "not available" error, and the
  prompt's rebalance cadence is parsed but not honoured (output says so). Both are blocked on
  tantra-runtime `docs/gaps/0056-parameterized-portfolio-backtest-and-rebalance-api.md`. Capital still comes
  from the f64 parser (gap 0011); window is end = today (IST), start = end minus the spec's 250 days (CLI-side, not parsed from the prompt).

## Why

A user asking "backtest a monthly-rebalanced NIFTY 30 portfolio with 5 lakh" must get real results or an
honest error, never seeded-random metrics (root gap 0012, `.agents/rules/architecture-and-coupling.md` §2.5,
`.agents/rules/interface-first-and-modularity.md` §1.3).

## How to close it

Once tantra-runtime gap 0056 lands (named universes + rebalance cadence), map the parsed
`BacktestQuerySpec` universe/cadence onto the request in `handle_backtest_query` and drop the caveat.

**Verification**: a `tantra-cli` test that a backtest prompt returns the explicit gap-0056 error, and explicit symbols hit a stub runtime (`tests/backtest_ask_test.rs`); `rg synthetic_bars crates/*/src`
returns nothing; `cargo clippy -p tantra-cli --all-targets --profile prod -- -D warnings`.

## Related

- Closed gap 0008; root gap 0012 (fabricated data presented as real).
- [0011](0011-ui-core-purity.md) (`backtest_gen.rs` float capital parsing).
