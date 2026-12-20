//! Strategy run/tune/suggest use real runtime bars (ui gap 0008 part B).
#![cfg(feature = "tui")]

use rust_decimal::Decimal;
use tantra_app::tui::TuiApp;
use tantra_ui_core::strategy::MarketBar;

fn fixture(n: usize) -> Vec<MarketBar> {
    (0..n)
        .map(|i| {
            let wave = Decimal::from((i as i64 % 10) - 5);
            let close = Decimal::from(100 + i as i64) + wave;
            MarketBar {
                open: close - Decimal::ONE,
                high: close + Decimal::from(2),
                low: close - Decimal::from(2),
                close,
                volume: 1000 + i as u64,
            }
        })
        .collect()
}

fn requested_symbol(app: &mut TuiApp) -> String {
    let msg = app.run_backtest_for_strategy("").unwrap_or_default();
    assert!(msg.contains("Fetching daily bars"), "{msg}");
    app.take_bars_request().unwrap_or_default()
}

#[test]
fn startup_has_no_precomputed_results() {
    let app = TuiApp::new();
    assert!(app.backtest_report.is_none());
    assert!(app.optimization_result.is_none());
    assert!(app.trade_suggestion.is_none());
}

#[test]
fn run_without_cache_requests_bars_once() {
    let mut app = TuiApp::new();
    let sym = requested_symbol(&mut app);
    assert!(!sym.is_empty());
    assert!(app.take_bars_request().is_none());
}

#[test]
fn bars_arrival_completes_pending_run() {
    let mut app = TuiApp::new();
    let sym = requested_symbol(&mut app);
    app.apply_strategy_bars(sym, Ok(fixture(80)));
    assert!(app.backtest_report.is_some());
}

#[test]
fn bars_error_reports_and_never_fabricates() {
    let mut app = TuiApp::new();
    let sym = requested_symbol(&mut app);
    app.apply_strategy_bars(sym, Err("runtime down".to_string()));
    assert!(app.backtest_report.is_none());
    let last = app.chat.last().map(|m| m.text.clone());
    assert!(last.unwrap_or_default().contains("Market bars unavailable"));
}

#[test]
fn cached_bars_compute_immediately() {
    let mut app = TuiApp::new();
    let sym = requested_symbol(&mut app);
    app.apply_strategy_bars(sym, Ok(fixture(80)));
    app.backtest_report = None;
    let msg = app.run_backtest_for_strategy("");
    assert!(msg.is_ok());
    assert!(app.backtest_report.is_some());
    assert!(app.take_bars_request().is_none());
}

fn two_symbol_app() -> (TuiApp, String, String) {
    let mut app = TuiApp::new();
    assert!(app.algos.len() >= 2, "need two registered algos");
    app.algos[0].descriptor.target_instruments = vec!["NSE:AAA-EQ".to_string()];
    app.algos[1].descriptor.target_instruments = vec!["NSE:BBB-EQ".to_string()];
    let a = app.algos[0].descriptor.id.clone();
    let b = app.algos[1].descriptor.id.clone();
    (app, a, b)
}

#[test]
fn two_symbols_both_complete_after_bars_arrive() {
    let (mut app, a, b) = two_symbol_app();
    app.run_backtest_for_strategy(&a).unwrap();
    app.tune_for_strategy(&b).unwrap();
    assert_eq!(app.take_bars_request().as_deref(), Some("NSE:AAA-EQ"));
    assert_eq!(app.take_bars_request().as_deref(), Some("NSE:BBB-EQ"));
    assert!(app.take_bars_request().is_none());
    app.apply_strategy_bars("NSE:AAA-EQ".to_string(), Ok(fixture(80)));
    assert!(app.backtest_report.is_some());
    assert_eq!(app.pending_strategy.len(), 1);
    app.backtest_report = None;
    app.apply_strategy_bars("NSE:BBB-EQ".to_string(), Ok(fixture(80)));
    assert!(app.pending_strategy.is_empty());
    assert!(app.optimization_result.is_some());
}

#[test]
fn error_for_one_symbol_reports_only_that_symbol() {
    let (mut app, a, b) = two_symbol_app();
    app.run_backtest_for_strategy(&a).unwrap();
    app.run_backtest_for_strategy(&b).unwrap();
    app.apply_strategy_bars("NSE:AAA-EQ".to_string(), Err("down".to_string()));
    let last = app.chat.last().map(|m| m.text.clone()).unwrap_or_default();
    assert!(last.contains("NSE:AAA-EQ"), "{last}");
    assert!(app.backtest_report.is_none());
    assert_eq!(app.pending_strategy.len(), 1);
    assert_eq!(app.pending_strategy[0].symbol, "NSE:BBB-EQ");
}

#[test]
fn pending_queue_is_bounded_and_reports_drops() {
    let (mut app, a, b) = two_symbol_app();
    for _ in 0..3 {
        app.run_backtest_for_strategy(&a).unwrap();
    }
    app.run_backtest_for_strategy(&b).unwrap();
    assert_eq!(app.pending_strategy.len(), 4);
    app.tune_for_strategy(&b).unwrap();
    assert_eq!(app.pending_strategy.len(), 4);
    let msgs: Vec<String> = app.chat.messages.iter().map(|m| m.text.clone()).collect();
    assert!(
        msgs.iter()
            .any(|m| m.contains("Dropped queued Backtest for NSE:AAA-EQ"))
    );
}
