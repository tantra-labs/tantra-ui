//! Natural language backtest query parser.
//!
//! Enables queries like:
//! `tantra ask "backtest 10L on Alpha30 stocks ; with 15 day rebalancing"`
//! is parsed into a `BacktestQuerySpec`; both explicit-symbol and named-universe prompts run via
//! the runtime backtest API.

use chrono::Datelike;
use rust_decimal::Decimal;
use std::collections::BTreeMap;
use std::str::FromStr;
use tantra_core::{
    CashFlowSchedule, CashFlowScheduleParts, ContributionCadence, Currency, MAX_INSTALLMENTS, Money,
};
use tantra_runtime_api::client::BlockingRuntimeClient;
use tantra_runtime_api::requests::BacktestRequest;
use tantra_runtime_api::responses::{BacktestResponse, RunStatus};

use crate::args::OutputFormat;
use crate::runner::{CliError, CommandOutcome};

/// Parsed parameters for a backtest query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BacktestQuerySpec {
    /// Initial account capital.
    pub capital: Decimal,
    /// Human-friendly capital representation (e.g. "10L").
    pub capital_label: String,
    /// Target universe name (e.g. "Alpha30").
    pub universe: String,
    /// Periodic rebalancing interval in trading days.
    pub rebalance_days: u32,
    /// Total simulation duration in days.
    pub days: u32,
}

/// Detect if prompt expresses a backtest request and extract its parameters.
pub fn parse_backtest_query(prompt: &str) -> Option<BacktestQuerySpec> {
    let lower = prompt.to_lowercase();
    if !lower.contains("backtest") {
        return None;
    }

    let (capital, capital_label) = parse_capital(prompt);
    let universe = parse_universe(prompt);
    let rebalance_days = parse_rebalance_cadence(prompt);
    let days = 250; // standard 1-year trading window

    Some(BacktestQuerySpec {
        capital,
        capital_label,
        universe,
        rebalance_days,
        days,
    })
}

/// Parses a non-negative decimal literal exactly (no floats).
fn parse_amount(text: &str) -> Option<Decimal> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return None;
    }
    Decimal::from_str(text).ok()
}

/// Scaled amount for a number and unit; `None` on parse failure or overflow.
fn scaled(num: &str, scale: Decimal) -> Option<(Decimal, Decimal)> {
    let n = parse_amount(num)?;
    Some((n.checked_mul(scale)?, n))
}

fn parse_capital(prompt: &str) -> (Decimal, String) {
    let lower = prompt.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| c.is_whitespace() || c == ';' || c == ',' || c == ':')
        .filter(|w| !w.is_empty())
        .collect();

    let lakh = Decimal::from(100_000);
    let crore = Decimal::from(10_000_000);
    let thousand = Decimal::from(1_000);
    let lakh_units = ["l", "lac", "lakh", "lakhs"];
    let cr_units = ["cr", "crore", "crores"];

    for (i, &w) in words.iter().enumerate() {
        let next = words.get(i + 1).copied();

        for (units, scale, tag) in [(&lakh_units[..], lakh, "L"), (&cr_units[..], crore, "Cr")] {
            for sfx in units {
                if let Some((amt, n)) = w.strip_suffix(sfx).and_then(|s| scaled(s, scale)) {
                    return (amt, format!("{}{tag}", n.normalize()));
                }
            }
            if next.is_some_and(|nx| units.contains(&nx)) {
                if let Some((amt, n)) = scaled(w, scale) {
                    return (amt, format!("{}{tag}", n.normalize()));
                }
            }
        }

        // "50k"
        if let Some((amt, n)) = w.strip_suffix('k').and_then(|s| scaled(s, thousand)) {
            return (amt, format!("{}K", n.normalize()));
        }

        // Raw number like "1000000" or "500000"
        let cleaned = w.replace(',', "");
        if let Ok(val) = cleaned.parse::<u64>() {
            if val >= 1000 {
                let amt = Decimal::from(val);
                let display = if val >= 100_000 {
                    format!("{}L", val / 100_000)
                } else {
                    format!("{val}")
                };
                return (amt, display);
            }
        }
    }

    (Decimal::from(1_000_000), "10L".to_string())
}

fn parse_universe(prompt: &str) -> String {
    let lower = prompt.to_lowercase();
    if lower.contains("alpha30") || lower.contains("alpha 30") || lower.contains("alpha") {
        "Alpha30".to_string()
    } else if lower.contains("nifty50") || lower.contains("nifty 50") {
        "NIFTY50".to_string()
    } else if lower.contains("banknifty") || lower.contains("bank nifty") {
        "BANKNIFTY".to_string()
    } else {
        "Alpha30".to_string()
    }
}

fn parse_rebalance_cadence(prompt: &str) -> u32 {
    let lower = prompt.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| c.is_whitespace() || c == ';' || c == ',' || c == ':')
        .filter(|w| !w.is_empty())
        .collect();

    for (i, &w) in words.iter().enumerate() {
        let suffixes = ["-day", "-days", "day", "days", "d"];
        for sfx in &suffixes {
            if let Some(num_str) = w.strip_suffix(sfx) {
                if let Ok(days) = num_str.parse::<u32>() {
                    if days > 0 {
                        return days;
                    }
                }
            }
        }

        if i + 1 < words.len() {
            let next = words[i + 1];
            if next.starts_with("day") || next.starts_with("days") {
                if let Ok(days) = w.parse::<u32>() {
                    if days > 0 {
                        return days;
                    }
                }
            }
        }
    }

    if lower.contains("monthly") {
        return 30;
    }
    if lower.contains("weekly") {
        return 7;
    }
    if lower.contains("daily") {
        return 1;
    }

    15
}

/// Fixed RNG seed for prompt-driven runs (the runtime requires a non-zero seed).
pub const PROMPT_BACKTEST_SEED: u64 = 42;
/// Poll attempts while waiting for a run to reach a terminal status.
const POLL_TRIES: u32 = 120;
/// Delay between polls.
const POLL_INTERVAL: std::time::Duration = std::time::Duration::from_millis(500);
/// Exchanges recognised in `EXCHANGE:SYMBOL` tokens.
const EXCHANGES: [&str; 6] = ["NSE", "BSE", "NFO", "BFO", "MCX", "CDS"];

/// Extract explicit instruments, normalised to `SYMBOL.EXCHANGE`, in prompt order.
fn explicit_symbols(prompt: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in prompt.split(|c: char| c.is_whitespace() || c == ',' || c == ';') {
        let tok = raw.trim_matches(|c: char| {
            !(c.is_ascii_alphanumeric() || c == '.' || c == ':' || c == '&' || c == '-' || c == '_')
        });
        let norm = if let Some((a, b)) = tok.split_once(':') {
            (EXCHANGES.contains(&a) && !b.is_empty()).then(|| format!("{b}.{a}"))
        } else if let Some((sym, ex)) = tok.rsplit_once('.') {
            (EXCHANGES.contains(&ex)
                && !sym.is_empty()
                && sym.chars().all(|c| {
                    c.is_ascii_uppercase() || c.is_ascii_digit() || matches!(c, '&' | '-' | '_')
                }))
            .then(|| tok.to_string())
        } else {
            None
        };
        if let Some(n) = norm {
            if !out.contains(&n) {
                out.push(n);
            }
        }
    }
    out
}

/// ISO dates `(start, end)`: end is `now` in IST, start is `days` earlier (365 when zero).
fn date_window(now: chrono::DateTime<chrono::Utc>, days: u32) -> (String, String) {
    let ist = chrono::Duration::minutes(330);
    let end = (now + ist).date_naive();
    let span = if days == 0 { 365 } else { days };
    let start = end - chrono::Duration::days(i64::from(span));
    (start.to_string(), end.to_string())
}

fn render_text(resp: &BacktestResponse) -> String {
    let mut out = format!("Backtest run {} ({:?})\n", resp.run_id, resp.status);
    if let Some(m) = &resp.metrics {
        out.push_str(&format!(
            "  Trades: {}\n  Net PnL: {}\n  Total return: {}\n  Sharpe: {}\n  Max drawdown: {}\n",
            m.trades, m.net_pnl, m.total_return, m.sharpe, m.max_drawdown
        ));
    }
    if let Some(a) = &resp.assumptions {
        out.push_str(&format!(
            "Assumptions (runtime):\n{}\n",
            serde_json::to_string_pretty(a).unwrap_or_else(|_| a.to_string())
        ));
    }
    if let Some(v) = &resp.validation {
        let rendered = serde_json::to_string_pretty(v).unwrap_or_else(|_| format!("{v:?}"));
        out.push_str(&format!("Validation (runtime):\n{rendered}\n"));
    }
    out
}

/// Map a parsed universe name to the runtime's canonical universe identifier.
fn map_named_universe(u: &str) -> String {
    match u.trim().to_ascii_uppercase().as_str() {
        "ALPHA30" | "NIFTY30" | "NIFTY 30" => "nifty200_alpha30".to_string(),
        "NIFTY50" | "NIFTY 50" => "nifty50".to_string(),
        "NIFTY100" | "NIFTY 100" => "nifty100".to_string(),
        "NIFTYMIDCAP150" | "MIDCAP150" => "niftymidcap150".to_string(),
        _ => u.to_ascii_lowercase().replace(' ', "_"),
    }
}

/// Handle a natural-language backtest prompt.
///
/// Returns `None` when the prompt is not a backtest request. Both named universes and explicit
/// `SYMBOL.EXCHANGE` lists run through the runtime `/api/v2/backtests` API at `server`. No
/// metrics are ever fabricated.
pub fn handle_backtest_query(
    prompt: &str,
    format: OutputFormat,
    _quiet: bool,
    server: Option<&str>,
) -> Option<Result<CommandOutcome, CliError>> {
    handle_backtest_query_at(prompt, format, _quiet, server, chrono::Utc::now())
}

/// Like [`handle_backtest_query`] with an explicit `now` (the CLI-boundary clock read).
pub fn handle_backtest_query_at(
    prompt: &str,
    format: OutputFormat,
    _quiet: bool,
    server: Option<&str>,
    now: chrono::DateTime<chrono::Utc>,
) -> Option<Result<CommandOutcome, CliError>> {
    let spec = parse_backtest_query(prompt)?;
    let symbols = explicit_symbols(prompt);
    let Some(base) = server else {
        return Some(Err(CliError::Execution(
            "a running runtime is required for backtests: start one with `tantra serve` and pass \
             --server <url>"
                .to_string(),
        )));
    };
    let universe = if symbols.is_empty() {
        map_named_universe(&spec.universe)
    } else {
        symbols.join(",")
    };
    Some(run_via_runtime(prompt, &spec, &universe, format, base, now))
}

fn run_via_runtime(
    prompt: &str,
    spec: &BacktestQuerySpec,
    universe: &str,
    format: OutputFormat,
    base: &str,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<CommandOutcome, CliError> {
    let base = base.trim_end_matches('/');
    let token = crate::runner::resolve_cli_runtime(Some(base)).and_then(|(_, t)| t);
    let client = BlockingRuntimeClient::new(base, token)
        .map_err(|e| CliError::Execution(format!("failed to build HTTP client: {e}")))?;
    let lower = prompt.to_lowercase();
    let is_sip = lower.contains("sip") || lower.contains("monthly") || lower.contains("rebalanc");
    let strategy = if is_sip {
        "equal_weight_lot_sip"
    } else {
        "buy_and_hold"
    };
    let (start, end) = date_window(now, spec.days);
    let mut params = BTreeMap::new();
    let mut cashflow_schedule = None;
    if is_sip {
        params.insert("lots".to_string(), serde_json::json!(1));
        params.insert("ignore_unaffordable".to_string(), serde_json::json!(true));
        params.insert("sweep_residual".to_string(), serde_json::json!(true));
        if spec.rebalance_days > 0 && spec.capital > Decimal::ZERO {
            let start_naive = chrono::NaiveDate::parse_from_str(&start, "%Y-%m-%d")
                .map_err(|e| CliError::Execution(format!("invalid start date {start}: {e}")))?;
            let cadence = match spec.rebalance_days {
                7 => ContributionCadence::Weekly,
                90 => ContributionCadence::Quarterly,
                30 => ContributionCadence::MonthlyIstDay {
                    day: start_naive.day().min(28) as u8,
                },
                d => ContributionCadence::EveryNDays {
                    days: u16::try_from(d).unwrap_or(u16::MAX).max(1),
                },
            };
            let installments = (spec.days / spec.rebalance_days)
                .max(1)
                .min(u32::from(MAX_INSTALLMENTS)) as u16;
            let money = Money::new(spec.capital, Currency::Inr);
            let schedule = CashFlowSchedule::try_new(CashFlowScheduleParts {
                initial_capital: money,
                periodic_amount: Some(money),
                sizing: None,
                cadence,
                installments,
                start_date_ist: start_naive,
                max_installments: None,
                contribution_end_date: None,
                rebalance_after_sip: false,
            })
            .map_err(|e| CliError::Execution(format!("invalid cashflow schedule: {e}")))?;
            cashflow_schedule = Some(schedule);
        }
    }
    let req = BacktestRequest {
        start: Some(start),
        end: Some(end),
        strategy: Some(strategy.to_string()),
        universe: Some(universe.to_string()),
        // Capital comes from the prompt parser (tantra-ui docs/gaps/0011).
        initial_capital: Some(spec.capital),
        seed: Some(PROMPT_BACKTEST_SEED),
        cashflow_schedule,
        params,
        ..Default::default()
    };
    let mut resp = client
        .backtest_submit(&req)
        .map_err(|e| CliError::Execution(format!("backtest submit failed: {e}")))?;
    let mut tries = 0;
    while !matches!(
        resp.status,
        RunStatus::Completed | RunStatus::Failed | RunStatus::Cancelled
    ) {
        if tries >= POLL_TRIES {
            return Err(CliError::Execution(format!(
                "backtest run {} did not finish in time (status {:?})",
                resp.run_id, resp.status
            )));
        }
        tries += 1;
        std::thread::sleep(POLL_INTERVAL);
        resp = client
            .backtest_get(&resp.run_id)
            .map_err(|e| CliError::Execution(format!("backtest poll failed: {e}")))?;
    }
    if resp.status != RunStatus::Completed || resp.error.is_some() {
        return Err(CliError::Execution(format!(
            "backtest run {} {:?}: {}",
            resp.run_id,
            resp.status,
            resp.error
                .as_ref()
                .map(|e| e.message.clone())
                .unwrap_or_else(|| "no error text returned".to_string())
        )));
    }
    let text = match format {
        OutputFormat::Json => serde_json::to_string_pretty(&resp)
            .map_err(|e| CliError::Execution(format!("failed to encode response: {e}")))?,
        OutputFormat::Text => render_text(&resp),
    };
    Ok(CommandOutcome::Answer(text))
}
