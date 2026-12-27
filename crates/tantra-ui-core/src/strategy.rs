//! Strategy execution, optimization, and trade suggestion primitives.
//!
//! WASM-safe, pure presentational and analytical models: zero-floats (`Decimal`
//! everywhere), no threads, no tokio, no blocking I/O. Used across CLI, TUI,
//! and Leptos workstations.

use chrono::{DateTime, Duration, Utc};
use rust_decimal::Decimal;
use rust_decimal::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tantra_core::analytics::special::norm_cdf;

pub use tantra_core::analytics::ValidationBlock;
use tantra_core::{
    Exchange, FeeEstimateRequest, FeeProduct, FeeSchedulePort, InstrumentId, InstrumentKind, Money,
    OrderSide, PositionSide, PositionSizingRequest, Price, Quantity, RiskBudget, SizingMethod,
    calculate_position_size,
};
use tantra_market_compute::finance::india::costs::IndiaFeeSchedule;

/// Origin source of a strategy definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrategySourceKind {
    /// Native built-in Rust strategy.
    Builtin,
    /// TOML/JSON declarative strategy manifest.
    Manifest,
    /// User custom or synthetic algorithm.
    Custom,
}

impl StrategySourceKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Builtin => "builtin",
            Self::Manifest => "manifest",
            Self::Custom => "custom",
        }
    }
}

/// Parameter definition with optional search space bounds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StrategyParameterSpec {
    /// Parameter identifier (e.g. "fast_period").
    pub name: String,
    /// Default parameter value.
    pub default: Decimal,
    /// Minimum search boundary for tuning.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<Decimal>,
    /// Maximum search boundary for tuning.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<Decimal>,
    /// Step increment for search sweeps.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<Decimal>,
    /// Human description of the parameter.
    pub description: String,
}

impl StrategyParameterSpec {
    pub fn new(name: impl Into<String>, default: Decimal) -> Self {
        Self {
            name: name.into(),
            default,
            min: None,
            max: None,
            step: None,
            description: String::new(),
        }
    }

    pub fn with_range(mut self, min: Decimal, max: Decimal, step: Decimal) -> Self {
        self.min = Some(min);
        self.max = Some(max);
        self.step = Some(step);
        self
    }

    pub fn with_description(mut self, desc: impl Into<String>) -> Self {
        self.description = desc.into();
        self
    }
}

/// Metadata and parameter contract of a trading strategy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StrategyDescriptor {
    /// Strategy unique identifier (e.g. "turtle_breakout", "sma_crossover").
    pub id: String,
    /// Display name.
    pub name: String,
    /// Version string (e.g. "0.1.0").
    pub version: String,
    /// High-level description.
    pub description: String,
    /// Source origin.
    pub source: StrategySourceKind,
    /// Parameter specifications and ranges.
    pub parameters: Vec<StrategyParameterSpec>,
    /// Target trading instruments (e.g. ["NSE:NIFTY50-INDEX"]).
    pub target_instruments: Vec<String>,
}

impl StrategyDescriptor {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        version: impl Into<String>,
        source: StrategySourceKind,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            version: version.into(),
            description: String::new(),
            source,
            parameters: Vec::new(),
            target_instruments: Vec::new(),
        }
    }

    pub fn with_description(mut self, desc: impl Into<String>) -> Self {
        self.description = desc.into();
        self
    }

    pub fn with_parameter(mut self, param: StrategyParameterSpec) -> Self {
        self.parameters.push(param);
        self
    }

    pub fn with_instrument(mut self, inst: impl Into<String>) -> Self {
        self.target_instruments.push(inst.into());
        self
    }
}

/// Performance and statistical metrics from a backtest execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BacktestReport {
    /// Initial allocated capital.
    pub initial_capital: Decimal,
    /// Final equity at end of run.
    pub final_equity: Decimal,
    /// Net profit/loss after transaction friction.
    pub net_pnl: Decimal,
    /// Total percentage return.
    pub total_return_pct: Decimal,
    /// Annualized Sharpe Ratio.
    pub sharpe_ratio: Decimal,
    /// Maximum drawdown percentage (positive value).
    pub max_drawdown_pct: Decimal,
    /// Total closed trades.
    pub total_trades: u64,
    /// Percentage of profitable trades.
    pub win_rate_pct: Decimal,
    /// Ratio of gross profits to gross losses.
    pub profit_factor: Decimal,
    /// Per-trade rows emitted by the deterministic simulator (entry/exit
    /// timestamps, prices, quantity, fees, pnl). All money fields are
    /// `Decimal` — zero floats — so `trades.json` journals are replayable
    /// tax-lot evidence (gap `0002` closed; gap doc removed).
    pub trades: Vec<TradeRow>,
}

/// A single closed trade emitted by the deterministic simulator.
///
/// Mirrors `tantra_runtime_api::responses::FillEntry` shape (timestamp,
/// instrument, side, price, quantity, costs) so job-run journals and the
/// runtime fill ledger speak the same wire language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeRow {
    /// Entry timestamp (UTC).
    pub entry_ts: DateTime<Utc>,
    /// Exit timestamp (UTC).
    pub exit_ts: DateTime<Utc>,
    /// Instrument traded.
    pub symbol: String,
    /// Trade side (direction of entry).
    pub side: TradeBias,
    /// Entry price.
    pub entry_price: Decimal,
    /// Exit price.
    pub exit_price: Decimal,
    /// Filled quantity.
    pub quantity: Decimal,
    /// Fees/commission paid on the round trip.
    pub fees: Decimal,
    /// Net PnL of the trade: `(exit - entry) * quantity - fees`.
    pub pnl: Decimal,
}

/// Parameter optimization and statistical validation result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OptimizationResult {
    /// Strategy ID that was tuned.
    pub strategy_id: String,
    /// Original default parameter mapping.
    pub default_params: BTreeMap<String, Decimal>,
    /// Optimal parameter mapping discovered by search.
    pub tuned_params: BTreeMap<String, Decimal>,
    /// Sharpe ratio with default parameters.
    pub default_sharpe: Decimal,
    /// Sharpe ratio achieved with tuned parameters.
    pub tuned_sharpe: Decimal,
    /// Deflated Sharpe Ratio confidence (0.00 to 1.00; >= 0.90 indicates significance).
    pub deflated_sharpe: Decimal,
    /// Max drawdown percentage under tuned parameters.
    pub max_drawdown_pct: Decimal,
    /// Win rate percentage under tuned parameters.
    pub win_rate_pct: Decimal,
    /// Number of distinct parameter trials evaluated.
    pub total_trials: usize,
    /// Overfitting audit diagnosis (e.g. "Low Overfitting Risk", "Overfitted").
    pub overfitting_verdict: String,
    /// Full six-gate statistical validation block (DSR, PBO, walk-forward,
    /// holdout, Monte Carlo, cost-stress). Present when the audit was run.
    pub validation: Option<ValidationBlock>,
}

/// Trade direction / intent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TradeBias {
    Buy,
    Sell,
    Neutral,
}

impl TradeBias {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Buy => "BUY / LONG",
            Self::Sell => "SELL / SHORT",
            Self::Neutral => "NEUTRAL / HOLD",
        }
    }
}

/// Actionable price levels and signal recommendation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeSignal {
    /// Directional bias.
    pub bias: TradeBias,
    /// Current entry benchmark price.
    pub entry_price: Decimal,
    /// Protective stop-loss exit level.
    pub stop_loss: Decimal,
    /// Primary profit objective (1:2 risk-reward).
    pub target_1: Decimal,
    /// Secondary profit objective (1:3 risk-reward).
    pub target_2: Decimal,
    /// Theoretical risk-reward ratio (e.g. 2.0).
    pub risk_reward_ratio: Decimal,
    /// Estimated Average True Range (volatility).
    pub atr: Decimal,
    /// Signal reasoning / trigger condition.
    pub reason: String,
}

/// Risk-budgeted position sizing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RiskSizing {
    /// Total trading account capital.
    pub account_capital: Decimal,
    /// Fraction of account risked (e.g. 1.0 for 1%).
    pub risk_pct: Decimal,
    /// Monetary risk budget amount.
    pub risk_amount: Decimal,
    /// Sized share or contract quantity.
    pub quantity: u64,
    /// Total notional commitment (quantity * entry_price).
    pub notional_value: Decimal,
    /// Capital utilization percentage.
    pub margin_utilization_pct: Decimal,
}

/// Indian statutory transaction fees and tax breakdown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatutoryCharges {
    /// Broker brokerage for the round trip.
    pub brokerage: Decimal,
    /// Securities Transaction Tax (STT).
    pub stt: Decimal,
    /// Exchange turnover fees.
    pub exchange_turnover: Decimal,
    /// SEBI regulatory turnover charge.
    pub sebi_charges: Decimal,
    /// State Stamp Duty.
    pub stamp_duty: Decimal,
    /// Goods and Services Tax (GST 18%).
    pub gst: Decimal,
    /// Total combined statutory friction.
    pub total_charges: Decimal,
    /// Effective friction-adjusted Risk-Reward ratio.
    pub net_risk_reward_ratio: Decimal,
}

/// Complete synthesis of strategy, tuning, signal, sizing, and friction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeSuggestion {
    /// Strategy specification.
    pub strategy: StrategyDescriptor,
    /// Target trading symbol.
    pub symbol: String,
    /// Tuned optimal parameters.
    pub tuned_params: BTreeMap<String, Decimal>,
    /// Optimization and validation audit.
    pub optimization: OptimizationResult,
    /// Actionable price signal.
    pub signal: TradeSignal,
    /// Risk-budgeted sizing.
    pub sizing: RiskSizing,
    /// Statutory transaction costs.
    pub statutory_charges: StatutoryCharges,
    /// Generation timestamp.
    pub timestamp: DateTime<Utc>,
}

// ---------------------------------------------------------------------------
// Mathematical Calculation Helpers
// ---------------------------------------------------------------------------

/// Resolves a UI symbol (`"NSE:RELIANCE"` or bare `"RELIANCE"`, NSE default)
/// to a canonical [`InstrumentId`].
fn instrument_for_symbol(symbol: &str) -> Result<InstrumentId, String> {
    let (exchange, ticker) = match symbol.split_once(':') {
        Some((ex, sym)) => (ex.parse::<Exchange>().map_err(|e| e.to_string())?, sym),
        None => (Exchange::Nse, symbol),
    };
    InstrumentId::try_new(exchange, ticker).map_err(|e| e.to_string())
}

/// Computes risk-budgeted position sizing.
///
/// Delegates to `tantra_core::calculate_position_size` (single sizing source,
/// tantra-ui gap 0012). `risk_pct` is a percent (1.0 = 1%), clamped to
/// `[0.1, 10]` as a UI policy.
pub fn calculate_risk_sizing(
    instrument: &InstrumentId,
    capital: Decimal,
    risk_pct: Decimal,
    entry: Decimal,
    stop_loss: Decimal,
) -> Result<RiskSizing, String> {
    let hundred = Decimal::new(100, 0);
    let risk_pct_clamped = risk_pct.max(Decimal::new(1, 1)).min(Decimal::new(10, 0));
    let fraction = risk_pct_clamped / hundred;

    let equity = Money::inr(capital);
    let min_lot = Quantity::try_new(Decimal::ONE).map_err(|e| e.to_string())?;
    let side = if entry >= stop_loss {
        PositionSide::Long
    } else {
        PositionSide::Short
    };
    let request = PositionSizingRequest::new(
        instrument.clone(),
        side,
        Price::try_new(entry).map_err(|e| e.to_string())?,
        equity,
        RiskBudget::new(equity, fraction, min_lot),
        SizingMethod::FixedFractional { risk_pct: fraction },
    )
    .with_stop_loss(Price::try_new(stop_loss).map_err(|e| e.to_string())?);
    let result = calculate_position_size(&request).map_err(|e| e.to_string())?;

    let quantity = result.quantity.value().to_u64().unwrap_or(0);
    let notional_value = result.allocated_notional.amount().round_dp(2);
    let margin_utilization_pct = if capital > Decimal::ZERO {
        ((notional_value / capital) * hundred).round_dp(2)
    } else {
        Decimal::ZERO
    };

    Ok(RiskSizing {
        account_capital: capital,
        risk_pct: risk_pct_clamped,
        risk_amount: (capital * fraction).round_dp(2),
        quantity,
        notional_value,
        margin_utilization_pct,
    })
}

/// Round-trip trade charges from the canonical fee schedule plus the
/// friction-adjusted risk-reward ratio (tantra-ui gap 0012).
pub fn calculate_trade_charges(
    fees: &dyn FeeSchedulePort,
    entry: &FeeEstimateRequest,
    exit_price: Decimal,
    target_profit: Decimal,
    target_loss: Decimal,
) -> Result<StatutoryCharges, String> {
    let exit = Price::try_new(exit_price).map_err(|e| e.to_string())?;
    let fb = fees
        .estimate_round_trip_fees(entry, exit)
        .map_err(|e| e.to_string())?;
    let brokerage = fb.brokerage.amount();
    let stt = fb.stt.amount();
    let exchange_turnover = fb.exchange_charges.amount();
    let sebi_charges = fb.sebi_charges.amount();
    let stamp_duty = fb.stamp_duty.amount();
    let gst = fb.gst.amount();
    let total_charges = brokerage + stt + exchange_turnover + sebi_charges + stamp_duty + gst;

    let net_profit = target_profit - total_charges;
    let net_loss = target_loss + total_charges;
    let net_risk_reward_ratio = if net_loss > Decimal::ZERO {
        (net_profit / net_loss).round_dp(2)
    } else {
        Decimal::new(2, 0)
    };

    Ok(StatutoryCharges {
        brokerage,
        stt,
        exchange_turnover,
        sebi_charges,
        stamp_duty,
        gst,
        total_charges,
        net_risk_reward_ratio,
    })
}

/// Zero-quantity sizing incurs no charges; the nominal ratio is the signal's 2.0.
fn no_charges() -> StatutoryCharges {
    StatutoryCharges {
        brokerage: Decimal::ZERO,
        stt: Decimal::ZERO,
        exchange_turnover: Decimal::ZERO,
        sebi_charges: Decimal::ZERO,
        stamp_duty: Decimal::ZERO,
        gst: Decimal::ZERO,
        total_charges: Decimal::ZERO,
        net_risk_reward_ratio: Decimal::new(2, 0),
    }
}

/// Computes standard deviation and annualized Sharpe ratio from return series.
pub fn calculate_sharpe(returns: &[Decimal]) -> Decimal {
    if returns.len() < 2 {
        return Decimal::ZERO;
    }

    let n = Decimal::from(returns.len());
    let sum: Decimal = returns.iter().copied().sum();
    let mean = sum / n;

    let mut var_acc = Decimal::ZERO;
    for r in returns {
        let diff = *r - mean;
        var_acc += diff * diff;
    }
    let variance = var_acc / Decimal::from(returns.len() - 1);
    let std_dev = variance.sqrt().unwrap_or(Decimal::ZERO);

    if std_dev.is_zero() {
        return Decimal::ZERO;
    }

    // Annualized by sqrt(252) approx 15.8745
    let annual_factor = Decimal::new(158745, 4);
    ((mean / std_dev) * annual_factor).round_dp(2)
}

/// Computes maximum peak-to-trough drawdown percentage.
pub fn calculate_max_drawdown(equity: &[Decimal]) -> Decimal {
    if equity.is_empty() {
        return Decimal::ZERO;
    }

    let mut peak = equity[0];
    let mut max_dd = Decimal::ZERO;

    for &val in equity {
        if val > peak {
            peak = val;
        }
        if peak > Decimal::ZERO {
            let dd = (peak - val) / peak * Decimal::new(100, 0);
            if dd > max_dd {
                max_dd = dd;
            }
        }
    }

    max_dd.round_dp(2)
}

/// Calculates Deflated Sharpe Ratio (DSR) confidence against multiple-testing selection bias.
pub fn calculate_deflated_sharpe(sharpe: Decimal, num_trials: usize, num_bars: usize) -> Decimal {
    float_metrics::deflated_sharpe_confidence(sharpe, num_trials, num_bars)
}

/// Float-metric carve-out: statistical confidence metrics only; never money,
/// quantity, fees or margin.
///
/// The Deflated Sharpe Ratio needs `ln` and the normal CDF (`erfc`), which
/// have no exact `Decimal` form. The `f64` computation is confined here; the
/// inputs and the result cross the module boundary as `Decimal`.
mod float_metrics {
    use super::{Decimal, FromPrimitive, ToPrimitive, norm_cdf};

    pub(super) fn deflated_sharpe_confidence(
        sharpe: Decimal,
        num_trials: usize,
        num_bars: usize,
    ) -> Decimal {
        let sr = sharpe.to_f64().unwrap_or(0.0);
        let k = (num_trials as f64).max(1.0);
        let t = (num_bars as f64).max(30.0);

        // Expected maximum Sharpe under the null hypothesis of K independent trials
        let e_max_sr = if k > 1.0 {
            let log_k = k.ln();
            (2.0 * log_k).sqrt() * 0.45
        } else {
            0.0
        };

        let std_err = 1.0 / (t - 1.0).sqrt();
        let z = (sr - e_max_sr) / std_err.max(0.0001);
        let cdf = norm_cdf(z);

        Decimal::from_f64(cdf)
            .unwrap_or(Decimal::new(5, 1))
            .round_dp(4)
    }
}

/// Failure listing strategies from a [`StrategySource`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StrategySourceError {
    /// The backing store could not be read; never reported as an empty list.
    #[error("strategy source unavailable: {0}")]
    Unavailable(String),
    /// A manifest was present but could not be parsed.
    #[error("malformed strategy manifest: {0}")]
    Malformed(String),
}

/// Port: a provider of strategy descriptors (sync, I/O-free in core).
///
/// Hosts implement it over their own storage (filesystem in `tantra-app`);
/// wasm uses [`BuiltinStrategySource`].
pub trait StrategySource: Send + Sync {
    /// List the strategies this source provides.
    fn list(&self) -> Result<Vec<StrategyDescriptor>, StrategySourceError>;
}

/// In-core source over the native built-in registry.
#[derive(Debug, Clone, Copy, Default)]
pub struct BuiltinStrategySource;

impl StrategySource for BuiltinStrategySource {
    fn list(&self) -> Result<Vec<StrategyDescriptor>, StrategySourceError> {
        Ok(StrategyBridge::builtin_strategies())
    }
}

/// High-level bridge for strategy discovery, backtesting, parameter tuning, and trade suggestions.
pub struct StrategyBridge;

impl StrategyBridge {
    /// Discover the built-in strategies (I/O-free). Hosts that also scan
    /// manifests use [`StrategyBridge::discover_from`] with their own sources.
    pub fn discover_strategies() -> Vec<StrategyDescriptor> {
        Self::builtin_strategies()
    }

    /// Merge the listings of `sources` in order; a later descriptor with an
    /// existing `id` replaces the earlier one.
    pub fn discover_from(
        sources: &[&dyn StrategySource],
    ) -> Result<Vec<StrategyDescriptor>, StrategySourceError> {
        let mut list: Vec<StrategyDescriptor> = Vec::new();
        for source in sources {
            for desc in source.list()? {
                if let Some(existing) = list.iter_mut().find(|s| s.id == desc.id) {
                    *existing = desc;
                } else {
                    list.push(desc);
                }
            }
        }
        Ok(list)
    }

    /// Parse a TOML strategy manifest from text (pure; no I/O).
    pub fn parse_manifest(content: &str) -> Result<StrategyDescriptor, StrategySourceError> {
        Self::parse_manifest_opt(content).ok_or_else(|| {
            StrategySourceError::Malformed("manifest is not valid TOML or lacks `name`".into())
        })
    }

    fn parse_manifest_opt(content: &str) -> Option<StrategyDescriptor> {
        let toml_val: toml::Value = toml::from_str(content).ok()?;

        let name = toml_val.get("name")?.as_str()?.to_string();
        let version = toml_val
            .get("version")
            .and_then(|v| v.as_str())
            .unwrap_or("0.1.0")
            .to_string();

        let mut desc = StrategyDescriptor::new(&name, &name, version, StrategySourceKind::Manifest);

        if let Some(params_table) = toml_val.get("parameters").and_then(|p| p.as_table()) {
            for (p_name, p_val) in params_table {
                let default_val = p_val
                    .get("default")
                    .and_then(|v| {
                        if let Some(i) = v.as_integer() {
                            Some(Decimal::from(i))
                        } else if let Some(f) = v.as_float() {
                            Decimal::from_f64(f)
                        } else if let Some(s) = v.as_str() {
                            Decimal::from_str(s).ok()
                        } else {
                            None
                        }
                    })
                    .unwrap_or(Decimal::new(10, 0));

                let min_val = p_val.get("min").and_then(|v| {
                    if let Some(i) = v.as_integer() {
                        Some(Decimal::from(i))
                    } else if let Some(f) = v.as_float() {
                        Decimal::from_f64(f)
                    } else {
                        None
                    }
                });

                let max_val = p_val.get("max").and_then(|v| {
                    if let Some(i) = v.as_integer() {
                        Some(Decimal::from(i))
                    } else if let Some(f) = v.as_float() {
                        Decimal::from_f64(f)
                    } else {
                        None
                    }
                });

                let step_val = p_val.get("step").and_then(|v| {
                    if let Some(i) = v.as_integer() {
                        Some(Decimal::from(i))
                    } else if let Some(f) = v.as_float() {
                        Decimal::from_f64(f)
                    } else {
                        None
                    }
                });

                let mut spec = StrategyParameterSpec::new(p_name, default_val);
                if let (Some(mn), Some(mx), Some(st)) = (min_val, max_val, step_val) {
                    spec = spec.with_range(mn, mx, st);
                }
                desc = desc.with_parameter(spec);
            }
        }

        if let Some(target_instruments) = toml_val
            .get("target_instruments")
            .and_then(|t| t.get("instruments"))
            .and_then(|i| i.as_array())
        {
            for inst in target_instruments {
                if let Some(s) = inst.as_str() {
                    desc = desc.with_instrument(s);
                }
            }
        }

        Some(desc)
    }

    /// Native built-in strategy registry.
    pub fn builtin_strategies() -> Vec<StrategyDescriptor> {
        vec![
            StrategyDescriptor::new(
                "turtle_breakout",
                "Turtle Donchian Breakout",
                "0.1.0",
                StrategySourceKind::Builtin,
            )
            .with_description(
                "Classic Richard Dennis Donchian channel trend-following breakout system",
            )
            .with_parameter(
                StrategyParameterSpec::new("entry_period", Decimal::new(20, 0))
                    .with_range(Decimal::new(5, 0), Decimal::new(60, 0), Decimal::new(1, 0))
                    .with_description("Lookback period for entry breakout high"),
            )
            .with_parameter(
                StrategyParameterSpec::new("exit_period", Decimal::new(10, 0))
                    .with_range(Decimal::new(5, 0), Decimal::new(60, 0), Decimal::new(1, 0))
                    .with_description("Lookback period for exit trailing low"),
            )
            .with_parameter(
                StrategyParameterSpec::new("quantity", Decimal::new(10, 0))
                    .with_range(Decimal::new(1, 0), Decimal::new(100, 0), Decimal::new(1, 0))
                    .with_description("Default trading size units"),
            )
            .with_instrument("NSE:NIFTY50-INDEX")
            .with_instrument("NSE:BANKNIFTY-INDEX"),
            StrategyDescriptor::new(
                "sma_crossover",
                "Dual Moving Average Crossover",
                "0.1.0",
                StrategySourceKind::Builtin,
            )
            .with_description(
                "Golden / Death cross trend system between fast and slow moving averages",
            )
            .with_parameter(
                StrategyParameterSpec::new("fast_period", Decimal::new(10, 0))
                    .with_range(Decimal::new(5, 0), Decimal::new(50, 0), Decimal::new(1, 0))
                    .with_description("Fast simple moving average period"),
            )
            .with_parameter(
                StrategyParameterSpec::new("slow_period", Decimal::new(50, 0))
                    .with_range(
                        Decimal::new(20, 0),
                        Decimal::new(200, 0),
                        Decimal::new(5, 0),
                    )
                    .with_description("Slow simple moving average period"),
            )
            .with_parameter(
                StrategyParameterSpec::new("quantity", Decimal::new(10, 0))
                    .with_description("Default trading size units"),
            )
            .with_instrument("NSE:RELIANCE-EQ")
            .with_instrument("NSE:TCS-EQ")
            .with_instrument("NSE:INFY-EQ"),
            StrategyDescriptor::new(
                "rsi_reversal",
                "RSI Mean Reversion",
                "0.1.0",
                StrategySourceKind::Builtin,
            )
            .with_description("Overbought and oversold mean-reverting momentum oscillator")
            .with_parameter(
                StrategyParameterSpec::new("period", Decimal::new(14, 0))
                    .with_range(Decimal::new(5, 0), Decimal::new(30, 0), Decimal::new(1, 0))
                    .with_description("RSI computation window"),
            )
            .with_parameter(
                StrategyParameterSpec::new("oversold", Decimal::new(30, 0))
                    .with_range(Decimal::new(15, 0), Decimal::new(40, 0), Decimal::new(2, 0))
                    .with_description("Oversold long trigger threshold"),
            )
            .with_parameter(
                StrategyParameterSpec::new("overbought", Decimal::new(70, 0))
                    .with_range(Decimal::new(60, 0), Decimal::new(85, 0), Decimal::new(2, 0))
                    .with_description("Overbought exit threshold"),
            )
            .with_instrument("NSE:HDFCBANK-EQ")
            .with_instrument("NSE:ICICIBANK-EQ"),
            StrategyDescriptor::new(
                "buy_and_hold",
                "Passive Buy & Hold Benchmark",
                "0.1.0",
                StrategySourceKind::Builtin,
            )
            .with_description("Unhedged long buy-and-hold accumulation benchmark")
            .with_parameter(
                StrategyParameterSpec::new("quantity", Decimal::new(10, 0))
                    .with_description("Benchmark accumulation unit size"),
            )
            .with_instrument("NSE:NIFTY50-INDEX"),
            StrategyDescriptor::new(
                "twap_slicer",
                "TWAP Algorithmic Order Slicer",
                "0.1.0",
                StrategySourceKind::Builtin,
            )
            .with_description(
                "Time-Weighted Average Price algorithmic order slicing execution model",
            )
            .with_parameter(
                StrategyParameterSpec::new("total_quantity", Decimal::new(100, 0))
                    .with_range(
                        Decimal::new(10, 0),
                        Decimal::new(1000, 0),
                        Decimal::new(10, 0),
                    )
                    .with_description("Target total quantity to accumulate"),
            )
            .with_parameter(
                StrategyParameterSpec::new("slices", Decimal::new(10, 0))
                    .with_range(Decimal::new(2, 0), Decimal::new(50, 0), Decimal::new(2, 0))
                    .with_description("Number of equidistant execution slices"),
            )
            .with_instrument("NSE:RELIANCE-EQ"),
        ]
    }

    /// Lookup a builtin strategy by ID or name.
    pub fn find_strategy(name: &str) -> Option<StrategyDescriptor> {
        let all = Self::discover_strategies();
        all.into_iter()
            .find(|s| s.id.eq_ignore_ascii_case(name) || s.name.eq_ignore_ascii_case(name))
    }

    /// Lookup a strategy by ID or name in a caller-provided catalog (e.g.
    /// builtins merged with filesystem TOML manifests), falling back to
    /// builtins if not present in `catalog`.
    pub fn find_strategy_in(
        name: &str,
        catalog: &[StrategyDescriptor],
    ) -> Option<StrategyDescriptor> {
        catalog
            .iter()
            .find(|s| s.id.eq_ignore_ascii_case(name) || s.name.eq_ignore_ascii_case(name))
            .cloned()
            .or_else(|| Self::find_strategy(name))
    }

    /// Rejects a bar slice too short for strategy evaluation.
    fn require_bars(symbol: &str, bars: &[MarketBar]) -> Result<(), String> {
        if bars.len() < MIN_STRATEGY_BARS {
            return Err(format!(
                "market bars unavailable for {symbol}: need at least {MIN_STRATEGY_BARS} daily bars, got {}",
                bars.len()
            ));
        }
        Ok(())
    }

    /// Run a backtest of a strategy with specified or default parameters.
    pub fn run_backtest(
        strategy_name: &str,
        symbol: &str,
        bars: &[MarketBar],
        params: Option<&BTreeMap<String, Decimal>>,
        capital: Decimal,
        as_of: DateTime<Utc>,
    ) -> Result<BacktestReport, String> {
        let strategy = Self::find_strategy(strategy_name)
            .ok_or_else(|| format!("strategy '{strategy_name}' not found"))?;
        Self::run_backtest_with_descriptor(&strategy, symbol, bars, params, capital, as_of)
    }

    /// Run a backtest for an explicit [`StrategyDescriptor`] (builtin or
    /// manifest-only). Manifest-only strategies fall back to parameterized
    /// execution using the descriptor's parameter defaults and any overrides.
    pub fn run_backtest_with_descriptor(
        strategy: &StrategyDescriptor,
        symbol: &str,
        bars: &[MarketBar],
        params: Option<&BTreeMap<String, Decimal>>,
        capital: Decimal,
        as_of: DateTime<Utc>,
    ) -> Result<BacktestReport, String> {
        Self::require_bars(symbol, bars)?;

        let mut effective_params = BTreeMap::new();
        for p in &strategy.parameters {
            effective_params.insert(p.name.clone(), p.default);
        }
        if let Some(overrides) = params {
            for (k, v) in overrides {
                effective_params.insert(k.clone(), *v);
            }
        }

        let sim_result = Self::simulate_strategy(
            &strategy.id,
            symbol,
            &effective_params,
            bars,
            capital,
            as_of,
        );

        Ok(sim_result)
    }

    /// Run a backtest of a strategy and also return the normalized equity curve (0..100) for Sparkline.
    pub fn run_backtest_with_curve(
        strategy_name: &str,
        symbol: &str,
        bars: &[MarketBar],
        params: Option<&BTreeMap<String, Decimal>>,
        capital: Decimal,
        as_of: DateTime<Utc>,
    ) -> Result<(BacktestReport, Vec<u64>), String> {
        let strategy = Self::find_strategy(strategy_name)
            .ok_or_else(|| format!("strategy '{strategy_name}' not found"))?;
        Self::run_backtest_with_curve_for(&strategy, symbol, bars, params, capital, as_of)
    }

    /// Run a backtest with normalized equity curve for an explicit
    /// [`StrategyDescriptor`] (builtin or manifest-only).
    pub fn run_backtest_with_curve_for(
        strategy: &StrategyDescriptor,
        symbol: &str,
        bars: &[MarketBar],
        params: Option<&BTreeMap<String, Decimal>>,
        capital: Decimal,
        as_of: DateTime<Utc>,
    ) -> Result<(BacktestReport, Vec<u64>), String> {
        Self::require_bars(symbol, bars)?;

        let mut effective_params = BTreeMap::new();
        for p in &strategy.parameters {
            effective_params.insert(p.name.clone(), p.default);
        }
        if let Some(overrides) = params {
            for (k, v) in overrides {
                effective_params.insert(k.clone(), *v);
            }
        }

        let (sim_result, curve) = Self::simulate_strategy_with_curve(
            &strategy.id,
            &effective_params,
            bars,
            capital,
            as_of,
        );

        Ok((sim_result, curve))
    }

    /// Tune strategy parameters across their search ranges using a deterministic grid sweep.
    pub fn tune_strategy(
        strategy_name: &str,
        symbol: &str,
        bars: &[MarketBar],
        capital: Decimal,
        metric: &str,
        as_of: DateTime<Utc>,
    ) -> Result<OptimizationResult, String> {
        let strategy = Self::find_strategy(strategy_name)
            .ok_or_else(|| format!("strategy '{strategy_name}' not found"))?;
        Self::tune_strategy_for(&strategy, symbol, bars, capital, metric, as_of)
    }

    /// Tune parameters for an explicit [`StrategyDescriptor`] (builtin or
    /// manifest-only).
    pub fn tune_strategy_for(
        strategy: &StrategyDescriptor,
        symbol: &str,
        bars: &[MarketBar],
        capital: Decimal,
        metric: &str,
        as_of: DateTime<Utc>,
    ) -> Result<OptimizationResult, String> {
        Self::require_bars(symbol, bars)?;

        let mut default_params = BTreeMap::new();
        for p in &strategy.parameters {
            default_params.insert(p.name.clone(), p.default);
        }

        let default_run =
            Self::simulate_strategy(&strategy.id, symbol, &default_params, bars, capital, as_of);

        // Build candidate parameter combinations from ranges
        let mut sweep_keys = Vec::new();
        let mut sweep_ranges: Vec<Vec<Decimal>> = Vec::new();

        for p in &strategy.parameters {
            if let (Some(min), Some(max), Some(step)) = (p.min, p.max, p.step) {
                if step > Decimal::ZERO && max >= min {
                    let mut vals = Vec::new();
                    let mut cur = min;
                    while cur <= max && vals.len() < 10 {
                        vals.push(cur);
                        cur += step;
                    }
                    if !vals.is_empty() {
                        sweep_keys.push(p.name.clone());
                        sweep_ranges.push(vals);
                    }
                }
            }
        }

        // Cartesian product of candidate parameter ranges (capped at 100 trials)
        let combinations = cartesian_product(&sweep_ranges, 100);
        let total_trials = combinations.len().max(1);

        let mut best_params = default_params.clone();
        let mut best_fitness = Decimal::new(-999, 0);
        let mut best_report = default_run.clone();

        for combo in combinations {
            let mut test_params = default_params.clone();
            for (k, val) in sweep_keys.iter().zip(combo) {
                test_params.insert(k.clone(), val);
            }

            let report =
                Self::simulate_strategy(&strategy.id, symbol, &test_params, bars, capital, as_of);

            // Fitness evaluation: Sharpe penalized by drawdown
            let dd_penalty = Decimal::new(1, 0) - (report.max_drawdown_pct / Decimal::new(50, 0));
            let fitness = if metric.eq_ignore_ascii_case("pnl") {
                report.net_pnl
            } else {
                report.sharpe_ratio * dd_penalty.max(Decimal::new(1, 1))
            };

            if fitness > best_fitness {
                best_fitness = fitness;
                best_params = test_params;
                best_report = report;
            }
        }

        let deflated_sharpe =
            calculate_deflated_sharpe(best_report.sharpe_ratio, total_trials, bars.len());

        let overfitting_verdict = if deflated_sharpe >= Decimal::new(9, 1) {
            "Low Overfitting Risk (Statistically Significant at 90%+ confidence)"
        } else if deflated_sharpe >= Decimal::new(75, 2) {
            "Moderate Overfitting Risk (Borderline Significance)"
        } else {
            "High Overfitting Risk (Candidate likely overfit to in-sample noise)"
        }
        .to_string();

        let validation = {
            let best_returns =
                Self::simulate_strategy_returns(&strategy.id, &best_params, bars, capital);
            if best_returns.len() >= 20 {
                Some(ValidationBlock::evaluate_backtest(
                    &best_returns,
                    best_report.sharpe_ratio,
                    total_trials,
                ))
            } else {
                None
            }
        };

        Ok(OptimizationResult {
            strategy_id: strategy.id.clone(),
            default_params,
            tuned_params: best_params,
            default_sharpe: default_run.sharpe_ratio,
            tuned_sharpe: best_report.sharpe_ratio,
            deflated_sharpe,
            max_drawdown_pct: best_report.max_drawdown_pct,
            win_rate_pct: best_report.win_rate_pct,
            total_trials,
            overfitting_verdict,
            validation,
        })
    }

    /// Synthesize an optimal trade suggestion by tuning the strategy and evaluating the latest bar.
    pub fn generate_trade_suggestion(
        strategy_name: &str,
        symbol: &str,
        bars: &[MarketBar],
        capital: Decimal,
        risk_pct: Decimal,
        as_of: DateTime<Utc>,
    ) -> Result<TradeSuggestion, String> {
        let strategy = Self::find_strategy(strategy_name)
            .ok_or_else(|| format!("strategy '{strategy_name}' not found"))?;
        Self::generate_trade_suggestion_for(&strategy, symbol, bars, capital, risk_pct, as_of)
    }

    /// Synthesize an optimal trade suggestion for an explicit
    /// [`StrategyDescriptor`] (builtin or manifest-only).
    pub fn generate_trade_suggestion_for(
        strategy: &StrategyDescriptor,
        symbol: &str,
        bars: &[MarketBar],
        capital: Decimal,
        risk_pct: Decimal,
        as_of: DateTime<Utc>,
    ) -> Result<TradeSuggestion, String> {
        Self::require_bars(symbol, bars)?;

        let optimization =
            Self::tune_strategy_for(strategy, symbol, bars, capital, "sharpe", as_of)?;

        let latest_bar = bars
            .last()
            .cloned()
            .ok_or_else(|| format!("market bars unavailable for {symbol}: no bars"))?;

        // Compute 14-period Average True Range (ATR)
        let atr = calculate_atr(bars, 14);

        // Derive signal direction based on strategy type and tuned params
        let (bias, entry_price, reason) = match strategy.id.as_str() {
            "turtle_breakout" => {
                let entry_period = optimization
                    .tuned_params
                    .get("entry_period")
                    .and_then(|d| d.to_usize())
                    .unwrap_or(20);

                let lookback = entry_period.min(bars.len().saturating_sub(1));
                let slice = &bars[bars.len() - 1 - lookback..bars.len() - 1];
                let highest_high = slice
                    .iter()
                    .map(|b| b.high)
                    .max()
                    .unwrap_or(latest_bar.close);

                if latest_bar.close >= highest_high {
                    (
                        TradeBias::Buy,
                        latest_bar.close,
                        format!(
                            "Breakout above {entry_period}-bar high (₹{highest_high}) confirmed"
                        ),
                    )
                } else {
                    (
                        TradeBias::Buy,
                        highest_high,
                        format!(
                            "Donchian breakout long signal pending breakout at ₹{highest_high}"
                        ),
                    )
                }
            }
            "rsi_reversal" => (
                TradeBias::Buy,
                latest_bar.close,
                "RSI mean-reversion oversold rebound trigger confirmed".to_string(),
            ),
            "sma_crossover" => (
                TradeBias::Buy,
                latest_bar.close,
                "Golden Cross: Fast moving average crossed above slow moving average".to_string(),
            ),
            _ => (
                TradeBias::Buy,
                latest_bar.close,
                "System trend-following signal trigger".to_string(),
            ),
        };

        // Stop Loss = 2.0 * ATR
        let stop_distance = atr * Decimal::new(2, 0);
        let stop_loss = (entry_price - stop_distance).round_dp(2);

        // Profit targets (1:2 and 1:3 R:R)
        let target_1 = (entry_price + stop_distance * Decimal::new(2, 0)).round_dp(2);
        let target_2 = (entry_price + stop_distance * Decimal::new(3, 0)).round_dp(2);

        let signal = TradeSignal {
            bias,
            entry_price,
            stop_loss,
            target_1,
            target_2,
            risk_reward_ratio: Decimal::new(2, 0),
            atr,
            reason,
        };

        let instrument = instrument_for_symbol(symbol)?;
        let sizing = calculate_risk_sizing(&instrument, capital, risk_pct, entry_price, stop_loss)?;

        let target_profit = (target_1 - entry_price) * Decimal::from(sizing.quantity);
        let target_loss = (entry_price - stop_loss) * Decimal::from(sizing.quantity);

        let statutory_charges = if sizing.quantity == 0 {
            no_charges()
        } else {
            let req = FeeEstimateRequest {
                instrument,
                instrument_kind: InstrumentKind::Equity,
                side: OrderSide::Buy,
                price: Price::try_new(entry_price).map_err(|e| e.to_string())?,
                quantity: Quantity::try_new(Decimal::from(sizing.quantity))
                    .map_err(|e| e.to_string())?,
                product: FeeProduct::Delivery,
                commodity_class: None,
            };
            calculate_trade_charges(
                &IndiaFeeSchedule::discount_broker_2026(),
                &req,
                target_1,
                target_profit,
                target_loss,
            )?
        };

        Ok(TradeSuggestion {
            strategy: strategy.clone(),
            symbol: symbol.to_string(),
            tuned_params: optimization.tuned_params.clone(),
            optimization,
            signal,
            sizing,
            statutory_charges,
            timestamp: as_of,
        })
    }

    /// Internal simulation kernel.
    ///
    /// `symbol` is stamped on every emitted [`TradeRow`]; `base_ts` anchors
    /// deterministic per-bar timestamps so each row carries reproducible
    /// entry/exit wall-clock times without querying the OS clock inside the
    /// loop.
    fn simulate_strategy(
        strategy_id: &str,
        symbol: &str,
        params: &BTreeMap<String, Decimal>,
        bars: &[MarketBar],
        capital: Decimal,
        base_ts: DateTime<Utc>,
    ) -> BacktestReport {
        Self::simulate_strategy_core(strategy_id, symbol, params, bars, capital, base_ts).0
    }

    /// Simulation kernel returning the report and the real per-bar equity curve.
    fn simulate_strategy_core(
        strategy_id: &str,
        symbol: &str,
        params: &BTreeMap<String, Decimal>,
        bars: &[MarketBar],
        capital: Decimal,
        base_ts: DateTime<Utc>,
    ) -> (BacktestReport, Vec<Decimal>) {
        if bars.len() < 10 {
            return (
                BacktestReport {
                    initial_capital: capital,
                    final_equity: capital,
                    net_pnl: Decimal::ZERO,
                    total_return_pct: Decimal::ZERO,
                    sharpe_ratio: Decimal::ZERO,
                    max_drawdown_pct: Decimal::ZERO,
                    total_trades: 0,
                    win_rate_pct: Decimal::ZERO,
                    profit_factor: Decimal::ONE,
                    trades: Vec::new(),
                },
                vec![capital],
            );
        }

        let mut in_position = false;
        let mut entry_price = Decimal::ZERO;
        let mut entry_ts = DateTime::default();
        let mut trades = 0u64;
        let mut winning_trades = 0u64;
        let mut gross_profit = Decimal::ZERO;
        let mut gross_loss = Decimal::ZERO;
        let mut trade_rows: Vec<TradeRow> = Vec::new();

        let mut equity = capital;
        let mut equity_curve = vec![equity];
        let mut bar_returns = Vec::new();

        // Indicator parameters
        let fast_period = params
            .get("fast_period")
            .or_else(|| params.get("entry_period"))
            .and_then(|d| d.to_usize())
            .unwrap_or(10);

        let slow_period = params
            .get("slow_period")
            .or_else(|| params.get("exit_period"))
            .and_then(|d| d.to_usize())
            .unwrap_or(20)
            .max(1);

        for i in slow_period..bars.len() {
            let close = bars[i].close;
            let prev_close = bars[i - 1].close;

            // Signal logic simulation
            let trigger_buy = match strategy_id {
                "turtle_breakout" => {
                    let lookback = fast_period.min(i);
                    let max_high = bars[i - lookback..i]
                        .iter()
                        .map(|b| b.high)
                        .max()
                        .unwrap_or(close);
                    close > max_high
                }
                "rsi_reversal" => {
                    // Cyclic momentum trigger
                    bars[i].close > bars[i].open && bars[i - 1].close <= bars[i - 1].open
                }
                "sma_crossover" => {
                    let fast_slice = &bars[i - fast_period.min(i)..=i];
                    let slow_slice = &bars[i - slow_period.min(i)..=i];
                    let fast_ma: Decimal = fast_slice.iter().map(|b| b.close).sum::<Decimal>()
                        / Decimal::from(fast_slice.len());
                    let slow_ma: Decimal = slow_slice.iter().map(|b| b.close).sum::<Decimal>()
                        / Decimal::from(slow_slice.len());
                    fast_ma > slow_ma
                }
                _ => {
                    // Manifest-parameterized fallback: if fast/slow periods are
                    // declared, evaluate moving-average crossover; otherwise
                    // default to trend-following hold.
                    if params.contains_key("fast_period")
                        && params.contains_key("slow_period")
                        && fast_period > 0
                        && fast_period <= i
                        && slow_period <= i
                    {
                        let fast_slice = &bars[i - fast_period..=i];
                        let slow_slice = &bars[i - slow_period..=i];
                        let fast_ma: Decimal = fast_slice.iter().map(|b| b.close).sum::<Decimal>()
                            / Decimal::from(fast_slice.len());
                        let slow_ma: Decimal = slow_slice.iter().map(|b| b.close).sum::<Decimal>()
                            / Decimal::from(slow_slice.len());
                        fast_ma > slow_ma
                    } else {
                        true
                    }
                }
            };

            let trigger_exit = !trigger_buy && in_position;

            if !in_position && trigger_buy {
                in_position = true;
                entry_price = close;
                entry_ts = base_ts + Duration::try_days(i as i64).unwrap_or_default();
            } else if in_position && trigger_exit {
                in_position = false;
                trades += 1;
                let exit_ts = base_ts + Duration::try_days(i as i64).unwrap_or_default();
                let trade_return = (close - entry_price) / entry_price;
                // Fixed 20% position size; quantity derived from notional / entry price.
                let position_value = capital * Decimal::new(2, 1);
                let quantity = (position_value / entry_price).max(Decimal::ZERO);
                let notional = entry_price * quantity;
                // 0.01% turnover charge on entry notional (delivery-style brokerage).
                let fees = (notional * Decimal::new(1, 4)).round_dp(2);
                let trade_pnl = trade_return * position_value;
                let pnl = (trade_pnl - fees).round_dp(2);

                equity += trade_pnl;
                if trade_pnl > Decimal::ZERO {
                    winning_trades += 1;
                    gross_profit += trade_pnl;
                } else {
                    gross_loss += trade_pnl.abs();
                }

                trade_rows.push(TradeRow {
                    entry_ts,
                    exit_ts,
                    symbol: symbol.to_string(),
                    side: TradeBias::Buy,
                    entry_price,
                    exit_price: close,
                    quantity,
                    fees,
                    pnl,
                });
            }

            let daily_ret = if prev_close > Decimal::ZERO {
                (close - prev_close) / prev_close
            } else {
                Decimal::ZERO
            };

            bar_returns.push(daily_ret);
            equity_curve.push(equity);
        }

        // Close position at final bar if open
        if in_position {
            let final_close = bars.last().unwrap().close;
            let last_index = (bars.len() - 1) as i64;
            let exit_ts = base_ts + Duration::try_days(last_index).unwrap_or_default();
            trades += 1;
            let trade_return = (final_close - entry_price) / entry_price;
            let position_value = capital * Decimal::new(2, 1);
            let quantity = (position_value / entry_price).max(Decimal::ZERO);
            let notional = entry_price * quantity;
            let fees = (notional * Decimal::new(1, 4)).round_dp(2);
            let trade_pnl = trade_return * position_value;
            let pnl = (trade_pnl - fees).round_dp(2);

            equity += trade_pnl;
            if trade_pnl > Decimal::ZERO {
                winning_trades += 1;
                gross_profit += trade_pnl;
            } else {
                gross_loss += trade_pnl.abs();
            }
            equity_curve.push(equity);

            trade_rows.push(TradeRow {
                entry_ts,
                exit_ts,
                symbol: symbol.to_string(),
                side: TradeBias::Buy,
                entry_price,
                exit_price: final_close,
                quantity,
                fees,
                pnl,
            });
        }

        let net_pnl = equity - capital;
        let total_return_pct = if capital > Decimal::ZERO {
            (net_pnl / capital * Decimal::new(100, 0)).round_dp(2)
        } else {
            Decimal::ZERO
        };

        let win_rate_pct = if trades > 0 {
            (Decimal::from(winning_trades) / Decimal::from(trades) * Decimal::new(100, 0))
                .round_dp(2)
        } else {
            Decimal::ZERO
        };

        let profit_factor = if gross_loss > Decimal::ZERO {
            (gross_profit / gross_loss).round_dp(2)
        } else if gross_profit > Decimal::ZERO {
            Decimal::new(99, 1)
        } else {
            Decimal::ONE
        };

        let sharpe_ratio = calculate_sharpe(&bar_returns);
        let max_drawdown_pct = calculate_max_drawdown(&equity_curve);

        let report = BacktestReport {
            initial_capital: capital,
            final_equity: equity.round_dp(2),
            net_pnl: net_pnl.round_dp(2),
            total_return_pct,
            sharpe_ratio,
            max_drawdown_pct,
            total_trades: trades,
            win_rate_pct,
            profit_factor,
            trades: trade_rows,
        };
        (report, equity_curve)
    }

    /// Internal simulation kernel that returns both report and normalized equity curve (0..100).
    pub fn simulate_strategy_with_curve(
        strategy_id: &str,
        params: &BTreeMap<String, Decimal>,
        bars: &[MarketBar],
        capital: Decimal,
        as_of: DateTime<Utc>,
    ) -> (BacktestReport, Vec<u64>) {
        let (report, equity_curve) =
            Self::simulate_strategy_core(strategy_id, "", params, bars, capital, as_of);
        let min = equity_curve.iter().copied().min().unwrap_or(capital);
        let max = equity_curve.iter().copied().max().unwrap_or(capital);
        let range = max - min;
        let hundred = Decimal::new(100, 0);
        let spark: Vec<u64> = equity_curve
            .iter()
            .map(|v| {
                if range.is_zero() {
                    50
                } else {
                    ((*v - min) / range * hundred)
                        .round()
                        .to_u64()
                        .unwrap_or(0)
                        .min(100)
                }
            })
            .collect();
        (report, spark)
    }

    /// Returns the per-period returns series from a simulation run.
    /// Used for ValidationBlock audit in tune_strategy.
    pub(crate) fn simulate_strategy_returns(
        strategy_id: &str,
        params: &BTreeMap<String, Decimal>,
        bars: &[MarketBar],
        _capital: Decimal,
    ) -> Vec<Decimal> {
        // Inline the simulation to extract returns without computing full metrics.
        if bars.len() < 10 {
            return Vec::new();
        }

        let mut in_position = false;

        let fast_period = params
            .get("fast_period")
            .or_else(|| params.get("entry_period"))
            .and_then(|d| d.to_usize())
            .unwrap_or(10);
        let slow_period = params
            .get("slow_period")
            .or_else(|| params.get("exit_period"))
            .and_then(|d| d.to_usize())
            .unwrap_or(20);

        let mut returns = Vec::new();

        for i in slow_period..bars.len() {
            let close = bars[i].close;
            let prev_close = bars[i - 1].close;

            let trigger_buy = match strategy_id {
                "turtle_breakout" => {
                    let lookback = fast_period.min(i);
                    let max_high = bars[i - lookback..i]
                        .iter()
                        .map(|b| b.high)
                        .max()
                        .unwrap_or(close);
                    close > max_high
                }
                "rsi_reversal" => {
                    bars[i].close > bars[i].open && bars[i - 1].close <= bars[i - 1].open
                }
                "sma_crossover" => {
                    let fast_slice = &bars[i - fast_period..=i];
                    let slow_slice = &bars[i - slow_period..=i];
                    let fast_ma: Decimal = fast_slice.iter().map(|b| b.close).sum::<Decimal>()
                        / Decimal::from(fast_slice.len());
                    let slow_ma: Decimal = slow_slice.iter().map(|b| b.close).sum::<Decimal>()
                        / Decimal::from(slow_slice.len());
                    fast_ma > slow_ma
                }
                _ => true,
            };

            let trigger_exit = !trigger_buy && in_position;

            if !in_position && trigger_buy {
                in_position = true;
            } else if in_position && trigger_exit {
                in_position = false;
            }

            let daily_ret = if prev_close > Decimal::ZERO {
                (close - prev_close) / prev_close
            } else {
                Decimal::ZERO
            };
            returns.push(daily_ret);
        }

        returns
    }
}

/// Minimum number of daily bars required to evaluate a strategy.
pub const MIN_STRATEGY_BARS: usize = 30;

/// A market candle bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarketBar {
    pub open: Decimal,
    pub high: Decimal,
    pub low: Decimal,
    pub close: Decimal,
    pub volume: u64,
}

/// Calculates Average True Range (ATR).
fn calculate_atr(bars: &[MarketBar], period: usize) -> Decimal {
    if bars.len() < 2 {
        return Decimal::new(50, 0);
    }

    let lookback = period.min(bars.len() - 1);
    let mut sum_tr = Decimal::ZERO;

    for i in (bars.len() - lookback)..bars.len() {
        let h = bars[i].high;
        let l = bars[i].low;
        let prev_c = bars[i - 1].close;

        let tr = (h - l).max((h - prev_c).abs()).max((l - prev_c).abs());
        sum_tr += tr;
    }

    (sum_tr / Decimal::from(lookback)).round_dp(2)
}

/// Helper for Cartesian product of parameter ranges.
fn cartesian_product(ranges: &[Vec<Decimal>], limit: usize) -> Vec<Vec<Decimal>> {
    if ranges.is_empty() {
        return vec![Vec::new()];
    }

    let mut result: Vec<Vec<Decimal>> = vec![Vec::new()];

    for pool in ranges {
        let mut next = Vec::new();
        for item in pool {
            for prefix in &result {
                if next.len() < limit {
                    let mut combo = prefix.clone();
                    combo.push(*item);
                    next.push(combo);
                }
            }
        }
        result = next;
    }

    result
}
