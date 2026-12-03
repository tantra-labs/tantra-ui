//! `tantra ask` backtest prompts must fail explicitly (gap 0014), never fabricate metrics.

use tantra_cli::args::OutputFormat;
use tantra_cli::handle_backtest_query;
use tantra_cli::runner::CliError;

#[test]
fn backtest_prompt_returns_explicit_unavailable_error_and_writes_nothing() {
    let prompt = "backtest a monthly-rebalanced NIFTY 30 portfolio with 5 lakh";
    let res = handle_backtest_query(prompt, OutputFormat::Text, true);
    match res {
        Some(Err(CliError::Execution(msg))) => {
            assert!(msg.contains("not available"), "unexpected message: {msg}");
            assert!(!msg.contains("Sharpe"));
        }
        other => panic!("expected Some(Err(Execution)), got {other:?}"),
    }
    let stray: Vec<_> = std::fs::read_dir(".")
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            n.starts_with("backtest_") && n.ends_with(".py")
        })
        .collect();
    assert!(stray.is_empty(), "script files were written: {stray:?}");
}

#[test]
fn non_backtest_prompt_returns_none() {
    assert!(handle_backtest_query("what is momentum?", OutputFormat::Text, true).is_none());
}
