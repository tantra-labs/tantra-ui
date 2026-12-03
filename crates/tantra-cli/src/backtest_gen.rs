//! Natural language backtest query parser.
//!
//! Enables queries like:
//! `tantra ask "backtest 10L on Alpha30 stocks ; with 15 day rebalancing"`
//! is parsed into a `BacktestQuerySpec`; execution is unavailable until wired to the runtime
//! backtest API (docs/gaps/0014).

use rust_decimal::Decimal;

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

fn parse_capital(prompt: &str) -> (Decimal, String) {
    let lower = prompt.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| c.is_whitespace() || c == ';' || c == ',' || c == ':')
        .filter(|w| !w.is_empty())
        .collect();

    for (i, &w) in words.iter().enumerate() {
        // "10l", "10lac", "10lakh", "10lakhs"
        let suffixes = ["l", "lac", "lakh", "lakhs"];
        for sfx in &suffixes {
            if let Some(num_str) = w.strip_suffix(sfx) {
                if let Ok(num) = num_str.parse::<f64>() {
                    let amt = Decimal::from_f64_retain(num * 100_000.0)
                        .unwrap_or_else(|| Decimal::from(1_000_000));
                    return (amt, format!("{num}L"));
                }
            }
        }

        // "10" followed by "l" / "lac" / "lakh" / "lakhs"
        if i + 1 < words.len() {
            let next = words[i + 1];
            if suffixes.contains(&next) {
                if let Ok(num) = w.parse::<f64>() {
                    let amt = Decimal::from_f64_retain(num * 100_000.0)
                        .unwrap_or_else(|| Decimal::from(1_000_000));
                    return (amt, format!("{num}L"));
                }
            }
        }

        // "1cr" / "1 crore"
        let cr_suffixes = ["cr", "crore", "crores"];
        for sfx in &cr_suffixes {
            if let Some(num_str) = w.strip_suffix(sfx) {
                if let Ok(num) = num_str.parse::<f64>() {
                    let amt = Decimal::from_f64_retain(num * 10_000_000.0)
                        .unwrap_or_else(|| Decimal::from(10_000_000));
                    return (amt, format!("{num}Cr"));
                }
            }
        }
        if i + 1 < words.len() {
            let next = words[i + 1];
            if cr_suffixes.contains(&next) {
                if let Ok(num) = w.parse::<f64>() {
                    let amt = Decimal::from_f64_retain(num * 10_000_000.0)
                        .unwrap_or_else(|| Decimal::from(10_000_000));
                    return (amt, format!("{num}Cr"));
                }
            }
        }

        // "50k"
        if let Some(num_str) = w.strip_suffix('k') {
            if let Ok(num) = num_str.parse::<f64>() {
                let amt = Decimal::from_f64_retain(num * 1_000.0)
                    .unwrap_or_else(|| Decimal::from(50_000));
                return (amt, format!("{num}K"));
            }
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

/// Handle a natural-language backtest prompt.
///
/// Returns `None` when the prompt is not a backtest request. Otherwise returns an explicit
/// "not available" error: portfolio backtests need real lakehouse bars through the runtime
/// backtest API (tantra-ui docs/gaps/0014). No metrics are ever fabricated and no files are written.
pub fn handle_backtest_query(
    prompt: &str,
    _format: OutputFormat,
    _quiet: bool,
) -> Option<Result<CommandOutcome, CliError>> {
    let spec = parse_backtest_query(prompt)?;
    Some(Err(CliError::Execution(format!(
        "portfolio backtests from natural-language prompts are not available yet: they need real \
         lakehouse bars via the runtime backtest API (tantra-ui docs/gaps/0014). Parsed request: \
         universe {}, capital {}, cadence {} day(s). Use `tantra strategy ...` or the runtime \
         /api/v2/backtests directly.",
        spec.universe, spec.capital_label, spec.rebalance_days
    ))))
}
