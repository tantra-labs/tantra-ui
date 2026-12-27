# Gaps — `tantra-ui`

Every gap filed in this repo, newest last. See
`.agents/rules/gap-tracking.md` for the binding rule.

## Open

| # | Title | Area |
| :--- | :--- | :--- |
| [0017](0017-overlay-scene-pine-visual-primitives.md) | Extend `OverlayScene` & `scene_projector` with Pine-equivalent visual primitives (`bar_colors`, `bg_spans`, `fills`, plot styles, shapes, `tables`) | `tantra-ui-core`, `tantra-app` (TUI) |
| [0009](0009-tui-panic-guard-and-async-loop.md) | TUI session reconnect still awaited inline; pty panic smoke test manual (medium, narrowed) | `tantra-app` |
| [0011](0011-ui-core-purity.md) | `tantra-ui-core` purity: TUI manifest source injection, manifest-only run, wasm CI job remain (medium, narrowed) | `tantra-ui-core` |
| [0012](0012-deduplicate-ui-core-sizing-fees-and-add-dossier-primitives.md) | `tantra ask` still bypasses `AcpClient`; TUI SIP fan chart and wasm sizing/fee exposure remain (medium, narrowed; plan `0012`, root plan `0024`) | `tantra-ui-core`, `tantra-ui-charts`, `tantra-app` |
| [0018](0018-cli-output-contract-and-offline-gate.md) | CLI `--output`/exit-code contract, `--offline` fixture gate, completions, and shared `DisplayBlock`/`CommandSpec` | `tantra-ui-core`, `tantra-app` |

## Closed

| # | Title | Area | Resolution |
| :--- | :--- | :--- | :--- |
| 0014 | `tantra ask` backtests run named universes & rebalance cadence via runtime `/api/v2/backtests` | `tantra-app` `backtest_gen.rs` | Closed 2026-12-27 (root plan 0027 step 31): mapped named universes and rebalance cadence (`equal_weight_lot_sip` + `CashFlowSchedule`) onto `BacktestRequest`, dropped gap-0056 caveat; `backtest_ask_test` 6/6, clippy, `make prod`. |
| 0016 | `cargo test -p tantra-ui-core` does not build on its own | `tantra-ui-core` tests | 2026-12-25: `ee623e3` uses `Uuid::from_u128` |
| 0015 | `tantra-ui-wasm` lacks XIRR/TWRR and lot-SIP bindings | `tantra-ui-wasm` | Closed 2026-12-21: `xirr`, `twrrSeries`, `rebalanceEqualWeightLotPool`, `simulateEqualWeightLotSip` (`5276ab1`). The TypeScript stand-in is `tantra-ui-web` gap 0093. |
| 0013 | `tantra serve` could not enable the order approval queue | `tantra-app` | Closed 2026-12-20: `--approval-queue <N>` (1..=10000, off when absent) sets `ServeConfig.orders.approval_queue_size`; tests `approval_queue_flag_test.rs`. Unblocks `tantra-ui-web` gap 0088 staging. |
| 0010 | Serve state CWD-relative; boot recovery on every command | `tantra-app` | Closed 2026-12-20: fallible `tantra_home_dir()` (`TANTRA_HOME`, else platform home; typed `HomeError`, no relative fallback); serve defaults to absolute `<home>/state/{profiles,portfolios,journals}` and logs them; `boot_recover` only for `jobs`/`tools`. Tests `state_home_test.rs`. Provider `bootstrap.rs` default unchanged (no longer reached from the CLI). |
| 0008 | Synthetic sine-wave bars drove strategy run/tune/suggest | `tantra-ui-core` strategy, `tantra-app` | Closed 2026-12-03 `7d9fa39`: entry points take real bars + `as_of` (min 30 bars, else "market bars unavailable"), CLI/TUI fetch daily bars from the runtime (`--server`), real equity curve; generator only in `tests/`. Sharpe/DSR float maths moved to [0011](0011-ui-core-purity.md); ask-path Python backtest is 0014 (closed). Root gap 0012. |
| 0007 | Charts lack level-line / zone-band / marker / entry-SL-TSL line primitives (EE+ Strategy Studio) | `tantra-ui-charts` | Closed 2026-11-17 (T12.9, `f597915`): `LevelLine` (`price_to_row` mapping), `ZoneBand` (`overlaps`/`y_rows`), `SignalMarker` (`anchor`, `MarkerSide`/`MarkerKind`), `StopLine` (`update` re-render path + `previous_price`) geometry primitives in `crates/tantra-ui-charts`; `GeometryError::InvalidGeometry`; wasm32 green. Tests `levels_test`/`zones_test`/`markers_test`/`stops_test` (28). Follow-on (ui plan 0006): the Strategy Studio view layer consuming these primitives. |
| 0001 | CLI `scan` was `NotWired`; wired to canonical screener | `tantra-app` runner | Implemented via `crates/tantra-app/src/scan.rs` + `runner.rs` (`CommandOutcome::ScanResults`); tests in `crates/tantra-app/tests/unit_tests.rs`. Gap doc removed (implemented). |
| 0002 | Job `trades.json` wrote aggregates only; no per-trade rows | `tantra-ui-core` strategy | `BacktestReport.trades: Vec<TradeRow>` + `simulate_strategy` row emission; `jobs_runtime.rs` journals the row list; tests in `crates/tantra-ui-core/tests/strategy_primitives_test.rs`. Gap doc removed (implemented). |
| 0003 | CLI `memory`/`plugin`/`skills`/`mcp`/`doctor`/`purge`/`health` commands return canned string reports | `tantra-app` runner | Implemented via real on-disk stores (`memory_store.rs` JSONL journal, `~/.tantra/{memory,plugins,skills,mcp}` dirs), real doctor env checks, purge real-path listing, factual health report (no stale "scan pending universe"); hermetic `*_with_home` variants. Tests in `tests/unit_tests.rs`. Gap doc removed (implemented, `19b8acd`). |
| 0004 | `tantra-ui-app` has feature-state models but no Leptos/CSR view layer | `tantra-ui-app` | Implemented via `src/web.rs` Leptos 0.8 CSR view layer (8 `AppRoute` components + pure `view_model` helpers + `mount_app`); WASM check green (pre-existing `tantra-ui-core` wasm `std::fs` break fixed via cfg-gated host helper); tests in `tests/web_view_test.rs`. Gap doc removed (implemented, `19b8acd`). |
| 0005 | TUI Watchlist tab renders hardcoded rows; Screener/Portfolio/Orders are placeholder panels | `tantra-app` ui | Implemented via `src/live_data.rs` `LiveData` + pure `ClientEvent` fold, real `draw_watchlist`/`draw_screener`/`draw_portfolio`/`draw_orders` over `TuiApp.live` with honest empty-states and the `TuiApp::publish` feed seam; tests in `tests/live_data_test.rs`. Gap doc removed (implemented, `19b8acd`). |
| 0006 | CLI `scan` runs against an in-memory 4-scrip fixture universe instead of a live `GET /screener/scan` | `tantra-app` scan | Implemented via `scan.rs` `--server` live path (`GET /screener/scan`, `ScreenerQuery`/`ScreenerResponse` wire types, `reqwest`, canonical filter serialization); fixture kept as offline fallback only; integration test boots an in-memory `tantra-runtime-api-rest` router on an ephemeral port in `tests/live_scan_test.rs`. Gap doc removed (implemented, `19b8acd`). |
