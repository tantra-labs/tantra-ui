mod common;

use chrono::Utc;
use common::synthetic_test_bars;
use rust_decimal::Decimal;
use tantra_core::{
    Exchange, FeeEstimateRequest, FeeProduct, FeeSchedulePort, InstrumentId, InstrumentKind,
    OrderSide, Price, Quantity,
};
use tantra_market_compute::finance::india::costs::IndiaFeeSchedule;
use tantra_ui_core::strategy::{
    StrategyBridge, StrategyDescriptor, StrategyParameterSpec, StrategySourceKind, TradeBias,
    calculate_deflated_sharpe, calculate_max_drawdown, calculate_risk_sizing, calculate_sharpe,
    calculate_trade_charges,
};

#[test]
fn test_strategy_descriptor_builder() {
    let desc = StrategyDescriptor::new(
        "turtle_breakout",
        "Turtle Breakout System",
        "0.1.0",
        StrategySourceKind::Builtin,
    )
    .with_description("Classic Donchian channel breakout trend-following system")
    .with_parameter(
        StrategyParameterSpec::new("entry_period", Decimal::new(20, 0))
            .with_range(Decimal::new(5, 0), Decimal::new(60, 0), Decimal::new(1, 0))
            .with_description("Entry breakout lookback bars"),
    )
    .with_instrument("NSE:NIFTY50-INDEX");

    assert_eq!(desc.id, "turtle_breakout");
    assert_eq!(desc.source, StrategySourceKind::Builtin);
    assert_eq!(desc.parameters.len(), 1);
    assert_eq!(desc.parameters[0].default, Decimal::new(20, 0));
    assert_eq!(desc.parameters[0].min, Some(Decimal::new(5, 0)));
    assert_eq!(desc.parameters[0].max, Some(Decimal::new(60, 0)));
    assert_eq!(desc.target_instruments, vec!["NSE:NIFTY50-INDEX"]);
}

#[test]
fn test_risk_sizing_calculation() {
    let capital = Decimal::new(1000000, 0); // ₹10,00,000
    let risk_pct = Decimal::new(10, 1); // 1.0% = ₹10,000
    let entry = Decimal::new(24000, 0);
    let stop_loss = Decimal::new(23800, 0); // ₹200 risk per share

    let sizing = calculate_risk_sizing(
        &InstrumentId::try_new(Exchange::Nse, "NIFTY50").unwrap(),
        capital,
        risk_pct,
        entry,
        stop_loss,
    )
    .unwrap();

    assert_eq!(sizing.risk_amount, Decimal::new(10000, 0));
    assert_eq!(sizing.quantity, 50); // 10000 / 200 = 50
    assert_eq!(sizing.notional_value, Decimal::new(1200000, 0)); // 50 * 24000
    assert_eq!(sizing.margin_utilization_pct, Decimal::new(120, 0));
}

#[test]
fn test_trade_charges_delegate_to_fee_schedule() {
    let schedule = IndiaFeeSchedule::discount_broker_2026();
    let req = FeeEstimateRequest {
        instrument: InstrumentId::try_new(Exchange::Nse, "RELIANCE").unwrap(),
        instrument_kind: InstrumentKind::Equity,
        side: OrderSide::Buy,
        price: Price::try_new(Decimal::new(2500, 0)).unwrap(),
        quantity: Quantity::try_new(Decimal::new(100, 0)).unwrap(),
        product: FeeProduct::Delivery,
        commodity_class: None,
    };
    let exit = Decimal::new(2600, 0);
    let charges = calculate_trade_charges(
        &schedule,
        &req,
        exit,
        Decimal::new(10000, 0),
        Decimal::new(5000, 0),
    )
    .unwrap();

    let fb = schedule
        .estimate_round_trip_fees(&req, Price::try_new(exit).unwrap())
        .unwrap();
    let expected = fb.brokerage.amount()
        + fb.stt.amount()
        + fb.exchange_charges.amount()
        + fb.gst.amount()
        + fb.stamp_duty.amount()
        + fb.sebi_charges.amount();
    assert_eq!(charges.total_charges, expected);
    assert!(charges.stt > Decimal::ZERO);
    assert!(charges.net_risk_reward_ratio < Decimal::new(2, 0));
}

#[test]
fn test_generate_trade_suggestion_uses_canonical_fees() {
    let name = StrategyBridge::discover_strategies()
        .first()
        .map(|d| d.id.clone())
        .unwrap();
    let s = StrategyBridge::generate_trade_suggestion(
        &name,
        "NSE:RELIANCE",
        &synthetic_test_bars("NSE:RELIANCE", 120),
        Decimal::new(1_000_000, 0),
        Decimal::new(1, 0),
        Utc::now(),
    )
    .unwrap();
    let c = &s.statutory_charges;
    assert_eq!(
        c.total_charges,
        c.brokerage + c.stt + c.exchange_turnover + c.sebi_charges + c.stamp_duty + c.gst
    );
}

#[test]
fn test_sharpe_and_drawdown_metrics() {
    let returns = vec![
        Decimal::new(1, 2),
        Decimal::new(-5, 3),
        Decimal::new(2, 2),
        Decimal::new(15, 3),
        Decimal::new(-8, 3),
        Decimal::new(12, 3),
        Decimal::new(4, 3),
    ];
    let sharpe = calculate_sharpe(&returns);
    assert!(sharpe > Decimal::ZERO);

    let equity = vec![
        Decimal::new(100, 0),
        Decimal::new(110, 0),
        Decimal::new(105, 0), // -4.54% from 110
        Decimal::new(120, 0),
        Decimal::new(114, 0), // -5.0% from 120
        Decimal::new(125, 0),
    ];
    let max_dd = calculate_max_drawdown(&equity);
    assert_eq!(max_dd, Decimal::new(5, 0));
}

#[test]
fn test_deflated_sharpe_ratio() {
    // High Sharpe with 1 trial should have very high confidence
    let dsr_single = calculate_deflated_sharpe(Decimal::new(25, 1), 1, 100);
    assert!(dsr_single > Decimal::new(9, 1));

    // Moderate Sharpe with 100 trials suffers from multiple testing penalty
    let dsr_mined = calculate_deflated_sharpe(Decimal::new(11, 1), 100, 100);
    assert!(dsr_mined < dsr_single);
}

#[test]
fn test_trade_bias_formatting() {
    assert_eq!(TradeBias::Buy.as_str(), "BUY / LONG");
    assert_eq!(TradeBias::Sell.as_str(), "SELL / SHORT");
    assert_eq!(TradeBias::Neutral.as_str(), "NEUTRAL / HOLD");
}

#[test]
fn run_backtest_emits_per_trade_rows() {
    // `buy_and_hold` always enters on the first evaluated bar and holds to the
    // end, so it deterministically produces exactly one closed trade row.
    let report = StrategyBridge::run_backtest(
        "buy_and_hold",
        "NSE:RELIANCE-EQ",
        &synthetic_test_bars("NSE:RELIANCE-EQ", 120),
        None,
        Decimal::new(1_000_000, 0),
        Utc::now(),
    )
    .unwrap();

    // Every closed trade must surface a row.
    assert!(!report.trades.is_empty(), "expected at least one trade row");
    assert_eq!(
        report.trades.len() as u64,
        report.total_trades,
        "trade row count must match total_trades"
    );

    for trade in &report.trades {
        assert_eq!(trade.symbol, "NSE:RELIANCE-EQ");
        assert!(trade.entry_price > Decimal::ZERO);
        assert!(trade.exit_price > Decimal::ZERO);
        assert!(trade.quantity > Decimal::ZERO);
        assert!(trade.exit_ts >= trade.entry_ts);
        // fees are Decimal — zero floats.
        assert!(trade.fees >= Decimal::ZERO);
        // Round-trip pnl must reconcile against entry/exit/quantity/fees.
        let expected_pnl = (trade.exit_price - trade.entry_price) * trade.quantity - trade.fees;
        assert_eq!(trade.pnl, expected_pnl.round_dp(2));
    }
}

#[test]
fn run_backtest_trade_rows_are_decimal_only() {
    let report = StrategyBridge::run_backtest(
        "buy_and_hold",
        "NSE:NIFTY50-INDEX",
        &synthetic_test_bars("NSE:NIFTY50-INDEX", 120),
        None,
        Decimal::new(500_000, 0),
        Utc::now(),
    )
    .unwrap();

    for trade in &report.trades {
        // All money/price fields must be `Decimal` (no f64 leaked in).
        let _: Decimal = trade.entry_price;
        let _: Decimal = trade.exit_price;
        let _: Decimal = trade.quantity;
        let _: Decimal = trade.fees;
        let _: Decimal = trade.pnl;
        // Timestamps are explicit wall-clock, not OS clock queries in the loop.
        let _: chrono::DateTime<Utc> = trade.entry_ts;
        let _: chrono::DateTime<Utc> = trade.exit_ts;
    }
}

#[test]
fn short_bar_history_is_rejected() {
    let bars = synthetic_test_bars("NSE:RELIANCE-EQ", 29);
    let err = StrategyBridge::run_backtest(
        "sma_crossover",
        "NSE:RELIANCE-EQ",
        &bars,
        None,
        Decimal::new(1_000_000, 0),
        Utc::now(),
    )
    .unwrap_err();
    assert!(err.contains("market bars unavailable"), "{err}");
    let err = StrategyBridge::tune_strategy(
        "sma_crossover",
        "NSE:RELIANCE-EQ",
        &[],
        Decimal::new(1_000_000, 0),
        "sharpe",
        Utc::now(),
    )
    .unwrap_err();
    assert!(err.contains("market bars unavailable"), "{err}");
}

#[test]
fn trade_suggestion_timestamp_is_injected_as_of() {
    let as_of = chrono::TimeZone::with_ymd_and_hms(&Utc, 2026, 1, 2, 3, 4, 5).unwrap();
    let s = StrategyBridge::generate_trade_suggestion(
        "sma_crossover",
        "NSE:RELIANCE",
        &synthetic_test_bars("NSE:RELIANCE", 120),
        Decimal::new(1_000_000, 0),
        Decimal::new(1, 0),
        as_of,
    )
    .unwrap();
    assert_eq!(s.timestamp, as_of);
}

#[test]
fn equity_curve_is_real_normalized_series() {
    let bars = synthetic_test_bars("NSE:RELIANCE-EQ", 120);
    let capital = Decimal::new(1_000_000, 0);
    let (report, curve) = StrategyBridge::run_backtest_with_curve(
        "buy_and_hold",
        "NSE:RELIANCE-EQ",
        &bars,
        None,
        capital,
        Utc::now(),
    )
    .unwrap();

    // One initial point plus at most one point per bar and a final close-out.
    assert!(
        curve.len() >= 2 && curve.len() <= bars.len() + 2,
        "{}",
        curve.len()
    );
    assert!(curve.iter().all(|v| *v <= 100));
    assert!(curve.contains(&100) && curve.contains(&0));
    let (first, last) = (curve[0], curve[curve.len() - 1]);
    if report.final_equity > capital {
        assert!(last >= first, "first={first} last={last}");
    } else if report.final_equity < capital {
        assert!(last <= first, "first={first} last={last}");
    }
}

#[test]
fn builtin_source_matches_builtin_registry_and_discovery() {
    use tantra_ui_core::strategy::{BuiltinStrategySource, StrategySource};
    let ids = |v: Vec<tantra_ui_core::strategy::StrategyDescriptor>| {
        v.into_iter().map(|d| d.id).collect::<Vec<_>>()
    };
    let via_trait = ids(BuiltinStrategySource.list().unwrap());
    assert_eq!(via_trait, ids(StrategyBridge::builtin_strategies()));
    assert_eq!(via_trait, ids(StrategyBridge::discover_strategies()));
    let merged = StrategyBridge::discover_from(&[&BuiltinStrategySource]).unwrap();
    assert_eq!(via_trait, ids(merged));
}

#[test]
fn parse_manifest_is_pure_and_typed() {
    assert!(StrategyBridge::parse_manifest("name = \"a\"").is_ok());
    assert!(StrategyBridge::parse_manifest("garbage = [").is_err());
}

#[test]
fn manifest_only_strategy_can_be_found_and_run() {
    let manifest_toml = r#"
name = "custom_momentum_manifest"
version = "0.2.0"
description = "Manifest-only parameterized strategy"

[params]
fast_period = 5
slow_period = 15
"#;
    let manifest = StrategyBridge::parse_manifest(manifest_toml).unwrap();
    assert_eq!(manifest.source, StrategySourceKind::Manifest);

    let catalog = vec![manifest];
    let found = StrategyBridge::find_strategy_in("custom_momentum_manifest", &catalog)
        .expect("manifest-only strategy must be found in catalog");
    assert_eq!(found.id, "custom_momentum_manifest");

    let bars = synthetic_test_bars("NSE:RELIANCE-EQ", 60);
    let capital = Decimal::new(1_000_000, 0);
    let report = StrategyBridge::run_backtest_with_descriptor(
        &found,
        "NSE:RELIANCE-EQ",
        &bars,
        None,
        capital,
        Utc::now(),
    )
    .expect("manifest-only strategy must execute");
    assert_eq!(report.initial_capital, capital);
    assert!(report.total_trades >= 1);

    let (curve_report, curve) = StrategyBridge::run_backtest_with_curve_for(
        &found,
        "NSE:RELIANCE-EQ",
        &bars,
        None,
        capital,
        Utc::now(),
    )
    .expect("manifest-only strategy curve must execute");
    assert_eq!(curve_report.total_trades, report.total_trades);
    assert!(!curve.is_empty());

    let opt = StrategyBridge::tune_strategy_for(
        &found,
        "NSE:RELIANCE-EQ",
        &bars,
        capital,
        "sharpe",
        Utc::now(),
    )
    .expect("manifest-only strategy must tune");
    assert_eq!(opt.strategy_id, "custom_momentum_manifest");
}
