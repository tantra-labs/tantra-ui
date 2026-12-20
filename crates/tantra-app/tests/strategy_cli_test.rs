mod common;

use chrono::Utc;
use clap::Parser;
use common::synthetic_test_bars;
use rust_decimal::Decimal;
use tantra_app::args::{Cli, CliArgs, Command, OutputFormat, StrategyArgs, StrategyRunArgs};
#[cfg(feature = "serve")]
use tantra_app::args::{StrategySuggestArgs, StrategyTuneArgs};
use tantra_app::runner::{CliError, CommandOutcome, run};
use tantra_app::strategy_bridge::StrategyBridge;

#[test]
fn test_strategy_bridge_discovery() {
    let strategies = StrategyBridge::discover_strategies();
    assert!(strategies.len() >= 4);

    let ids: Vec<&str> = strategies.iter().map(|s| s.id.as_str()).collect();
    assert!(ids.contains(&"turtle_breakout"));
    assert!(ids.contains(&"sma_crossover"));
    assert!(ids.contains(&"rsi_reversal"));
    assert!(ids.contains(&"buy_and_hold"));
}

#[test]
fn test_strategy_bridge_backtest() {
    let report = StrategyBridge::run_backtest(
        "turtle_breakout",
        "NSE:NIFTY50-INDEX",
        &synthetic_test_bars("NSE:NIFTY50-INDEX", 120),
        None,
        Decimal::new(1000000, 0),
        Utc::now(),
    )
    .expect("backtest should succeed");

    assert_eq!(report.initial_capital, Decimal::new(1000000, 0));
    assert!(report.total_trades > 0);
    assert!(report.max_drawdown_pct >= Decimal::ZERO);
}

#[test]
fn test_strategy_bridge_tuning() {
    let opt = StrategyBridge::tune_strategy(
        "turtle_breakout",
        "NSE:NIFTY50-INDEX",
        &synthetic_test_bars("NSE:NIFTY50-INDEX", 120),
        Decimal::new(1000000, 0),
        "sharpe",
        Utc::now(),
    )
    .expect("tuning should succeed");

    assert_eq!(opt.strategy_id, "turtle_breakout");
    assert!(opt.total_trials > 1);
    assert!(opt.tuned_params.contains_key("entry_period"));
    assert!(opt.tuned_params.contains_key("exit_period"));
    assert!(opt.deflated_sharpe > Decimal::ZERO);
}

#[test]
fn test_strategy_bridge_suggestion() {
    let sugg = StrategyBridge::generate_trade_suggestion(
        "turtle_breakout",
        "NSE:NIFTY50-INDEX",
        &synthetic_test_bars("NSE:NIFTY50-INDEX", 120),
        Decimal::new(1000000, 0),
        Decimal::new(10, 1), // 1.0%
        Utc::now(),
    )
    .expect("suggestion should succeed");

    assert_eq!(sugg.strategy.id, "turtle_breakout");
    assert_eq!(sugg.symbol, "NSE:NIFTY50-INDEX");
    assert!(sugg.signal.entry_price > Decimal::ZERO);
    assert!(sugg.signal.stop_loss < sugg.signal.entry_price);
    assert!(sugg.signal.target_1 > sugg.signal.entry_price);
    assert!(sugg.signal.target_2 > sugg.signal.target_1);
    assert_eq!(sugg.sizing.account_capital, Decimal::new(1000000, 0));
    assert_eq!(sugg.sizing.risk_amount, Decimal::new(10000, 0));
    assert!(sugg.sizing.quantity > 0);
    assert!(sugg.statutory_charges.total_charges > Decimal::ZERO);
}

#[test]
fn test_cli_parse_strategy_list() {
    let parsed = Cli::try_parse_from(["tantra", "strategy", "list"]).expect("parse list");
    let args: CliArgs = parsed.into();

    assert_eq!(args.command, Command::Strategy(StrategyArgs::List));
}

#[test]
fn test_cli_parse_strategy_run() {
    let parsed = Cli::try_parse_from([
        "tantra",
        "strategy",
        "run",
        "sma_crossover",
        "--symbol",
        "NSE:RELIANCE-EQ",
        "--capital",
        "500000",
        "--format",
        "json",
    ])
    .expect("parse run");
    let args: CliArgs = parsed.into();

    match args.command {
        Command::Strategy(StrategyArgs::Run(run_args)) => {
            assert_eq!(run_args.name, "sma_crossover");
            assert_eq!(run_args.symbol, "NSE:RELIANCE-EQ");
            assert_eq!(run_args.capital, Decimal::new(500000, 0));
            assert_eq!(run_args.format, OutputFormat::Json);
        }
        _ => panic!("expected StrategyArgs::Run"),
    }
}

#[test]
fn test_cli_parse_strategy_tune() {
    let parsed = Cli::try_parse_from([
        "tantra",
        "strategy",
        "tune",
        "rsi_reversal",
        "--symbol",
        "NSE:HDFCBANK-EQ",
        "--metric",
        "pnl",
    ])
    .expect("parse tune");
    let args: CliArgs = parsed.into();

    match args.command {
        Command::Strategy(StrategyArgs::Tune(tune_args)) => {
            assert_eq!(tune_args.name, "rsi_reversal");
            assert_eq!(tune_args.symbol, "NSE:HDFCBANK-EQ");
            assert_eq!(tune_args.metric, "pnl");
        }
        _ => panic!("expected StrategyArgs::Tune"),
    }
}

#[test]
fn test_cli_parse_strategy_suggest() {
    let parsed = Cli::try_parse_from([
        "tantra",
        "strategy",
        "suggest",
        "turtle_breakout",
        "--capital",
        "2000000",
        "--risk-pct",
        "2.0",
    ])
    .expect("parse suggest");
    let args: CliArgs = parsed.into();

    match args.command {
        Command::Strategy(StrategyArgs::Suggest(sugg_args)) => {
            assert_eq!(sugg_args.name, "turtle_breakout");
            assert_eq!(sugg_args.capital, Decimal::new(2000000, 0));
            assert_eq!(sugg_args.risk_pct, Decimal::new(20, 1));
        }
        _ => panic!("expected StrategyArgs::Suggest"),
    }
}

#[test]
fn test_cli_runner_strategy_list() {
    let cli = CliArgs {
        command: Command::Strategy(StrategyArgs::List),
        ..Default::default()
    };
    let outcome = run(&cli).expect("runner should succeed");
    match outcome {
        CommandOutcome::StrategySuccess(msg) => {
            assert!(msg.contains("turtle_breakout"));
            assert!(msg.contains("sma_crossover"));
            assert!(msg.contains("rsi_reversal"));
        }
        _ => panic!("expected StrategySuccess"),
    }
}

#[cfg(feature = "serve")]
fn nifty_server() -> String {
    let addr =
        common::boot_runtime_with_daily_bars(tantra_core::Exchange::Nse, "NIFTY50-INDEX", 100);
    format!("http://{addr}")
}

#[test]
fn test_cli_runner_strategy_run_reports_unreachable_runtime() {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let cli = CliArgs {
        command: Command::Strategy(StrategyArgs::Run(StrategyRunArgs {
            name: "turtle_breakout".to_string(),
            symbol: "NSE:NIFTY50-INDEX".to_string(),
            params: None,
            capital: Decimal::new(1000000, 0),
            server: Some(format!("http://127.0.0.1:{port}")),
            format: OutputFormat::Text,
        })),
        ..Default::default()
    };
    match run(&cli) {
        Err(CliError::Execution(msg)) => assert!(msg.contains("cannot reach the runtime"), "{msg}"),
        other => panic!("expected Execution error, got {other:?}"),
    }
}

#[test]
#[cfg(feature = "serve")]
fn test_cli_runner_strategy_run() {
    let server = nifty_server();
    let cli = CliArgs {
        command: Command::Strategy(StrategyArgs::Run(StrategyRunArgs {
            name: "turtle_breakout".to_string(),
            symbol: "NSE:NIFTY50-INDEX".to_string(),
            params: None,
            capital: Decimal::new(1000000, 0),
            server: Some(server.clone()),
            format: OutputFormat::Text,
        })),
        ..Default::default()
    };
    let outcome = run(&cli).expect("runner should succeed");
    match outcome {
        CommandOutcome::StrategySuccess(msg) => {
            assert!(msg.contains("Strategy Backtest Execution Report: turtle_breakout"));
            assert!(msg.contains("Initial Capital:"));
            assert!(msg.contains("Sharpe Ratio:"));
        }
        _ => panic!("expected StrategySuccess"),
    }
}

#[test]
#[cfg(feature = "serve")]
fn test_cli_runner_strategy_tune() {
    let server = nifty_server();
    let cli = CliArgs {
        command: Command::Strategy(StrategyArgs::Tune(StrategyTuneArgs {
            name: "turtle_breakout".to_string(),
            symbol: "NSE:NIFTY50-INDEX".to_string(),
            metric: "sharpe".to_string(),
            capital: Decimal::new(1000000, 0),
            server: Some(server.clone()),
            format: OutputFormat::Text,
        })),
        ..Default::default()
    };
    let outcome = run(&cli).expect("runner should succeed");
    match outcome {
        CommandOutcome::StrategySuccess(msg) => {
            assert!(msg.contains("Strategy Parameter Tuning & Overfitting Audit: turtle_breakout"));
            assert!(msg.contains("Tuned Value"));
            assert!(msg.contains("Deflated Sharpe:"));
        }
        _ => panic!("expected StrategySuccess"),
    }
}

#[test]
#[cfg(feature = "serve")]
fn test_cli_runner_strategy_suggest_json_and_text() {
    let server = nifty_server();
    // 1. Text format
    let cli_text = CliArgs {
        command: Command::Strategy(StrategyArgs::Suggest(StrategySuggestArgs {
            name: "turtle_breakout".to_string(),
            symbol: "NSE:NIFTY50-INDEX".to_string(),
            capital: Decimal::new(1000000, 0),
            risk_pct: Decimal::new(10, 1),
            server: Some(server.clone()),
            format: OutputFormat::Text,
        })),
        ..Default::default()
    };
    let outcome_text = run(&cli_text).expect("runner should succeed");
    match outcome_text {
        CommandOutcome::StrategySuccess(msg) => {
            assert!(msg.contains("TANTRA OPTIMAL TRADE SUGGESTION: TURTLE DONCHIAN BREAKOUT"));
            assert!(msg.contains("PARAMETER TUNING & STATISTICAL AUDIT"));
            assert!(msg.contains("OPTIMAL TRADE EXECUTION CARD"));
            assert!(msg.contains("CAPITAL ALLOCATION & RISK BUDGETING"));
            assert!(msg.contains("Recommended Size"));
            assert!(msg.contains("Net Risk-Reward"));
        }
        _ => panic!("expected StrategySuccess"),
    }

    // 2. JSON format
    let cli_json = CliArgs {
        command: Command::Strategy(StrategyArgs::Suggest(StrategySuggestArgs {
            name: "turtle_breakout".to_string(),
            symbol: "NSE:NIFTY50-INDEX".to_string(),
            capital: Decimal::new(1000000, 0),
            risk_pct: Decimal::new(10, 1),
            server: Some(server.clone()),
            format: OutputFormat::Json,
        })),
        ..Default::default()
    };
    let outcome_json = run(&cli_json).expect("runner should succeed");
    match outcome_json {
        CommandOutcome::StrategySuccess(json_str) => {
            let parsed: serde_json::Value =
                serde_json::from_str(&json_str).expect("should be valid JSON");
            assert_eq!(parsed["strategy"]["id"], "turtle_breakout");
            assert_eq!(parsed["symbol"], "NSE:NIFTY50-INDEX");
            assert!(parsed["signal"]["entry_price"].is_string());
            assert!(parsed["sizing"]["quantity"].is_number());
            assert!(parsed["statutory_charges"]["total_charges"].is_string());
        }
        _ => panic!("expected StrategySuccess"),
    }
}

#[test]
fn fs_source_overlays_manifest_on_builtins() {
    use tantra_app::strategy_source_fs::{FsStrategySource, discover_with_fs};
    use tantra_ui_core::strategy::{BuiltinStrategySource, StrategySource};
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("x.toml"),
        "name = \"manifest_x\"\nversion = \"1.2.3\"\n",
    )
    .unwrap();
    let all = discover_with_fs(&FsStrategySource::new(vec![dir.path().to_path_buf()])).unwrap();
    let builtin = BuiltinStrategySource.list().unwrap();
    assert_eq!(all.len(), builtin.len() + 1);
    assert!(all.iter().any(|s| s.id == "manifest_x"));
    // Missing directories are skipped, leaving exactly the builtin set.
    let only = discover_with_fs(&FsStrategySource::new(vec!["/nonexistent-dir".into()])).unwrap();
    let ids = |v: &[tantra_ui_core::strategy::StrategyDescriptor]| {
        v.iter().map(|s| s.id.clone()).collect::<Vec<_>>()
    };
    assert_eq!(ids(&only), ids(&builtin));
}

#[test]
fn fs_source_malformed_manifest_is_typed_error() {
    use tantra_app::strategy_source_fs::FsStrategySource;
    use tantra_ui_core::strategy::{StrategySource, StrategySourceError};
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("bad.toml"), "not = [valid").unwrap();
    let err = FsStrategySource::new(vec![dir.path().to_path_buf()])
        .list()
        .unwrap_err();
    assert!(matches!(err, StrategySourceError::Malformed(_)));
}
