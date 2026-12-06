//! Portfolio analytics: Sharpe, Sortino, drawdown, VaR, CVaR, tracking error,
//! correlation, beta, and realized volatility over exact Decimal return series.

use rust_decimal::Decimal;

use crate::bindings::{ApiError, ApiResult};

/// Map a core quant failure onto the binding error: insufficient data and
/// zero-denominator (constant / no-downside series) both surface as
/// [`ApiError::InsufficientData`]; everything else is an invalid argument.
fn map_ratio_error(err: tantra_core::QuantError) -> ApiError {
    match err {
        tantra_core::QuantError::InsufficientData { .. }
        | tantra_core::QuantError::DivisionByZero => ApiError::InsufficientData,
        other => ApiError::InvalidArgument(other.to_string()),
    }
}

fn require_periods(periods_per_year: u32) -> ApiResult<()> {
    if periods_per_year == 0 {
        return Err(ApiError::InvalidArgument(
            "periods_per_year must be > 0".to_string(),
        ));
    }
    Ok(())
}

/// Annualized Sharpe ratio of a per-period return series with a zero
/// risk-free rate (`tantra_core::sharpe_ratio`, sample n-1 standard deviation).
///
/// Returns [`ApiError::InsufficientData`] when there are fewer than 2 returns
/// or the standard deviation is zero.
pub fn sharpe_ratio(returns: &[Decimal], periods_per_year: u32) -> ApiResult<Decimal> {
    require_periods(periods_per_year)?;
    let series: tantra_core::QuantSeries = returns.to_vec().into();
    tantra_core::sharpe_ratio(&series, Decimal::ZERO, Decimal::from(periods_per_year))
        .map_err(map_ratio_error)
}

/// Annualized Sortino ratio with a zero target (`tantra_core::sortino_ratio`).
///
/// Definition (gap 0015): downside deviation is `sqrt(sum(min(r, 0)^2) / n)`
/// over all `n` observations, and the numerator is `mean(r)`. This replaces
/// the earlier local variant that measured downside about the series mean
/// over only the below-mean count.
pub fn sortino_ratio(returns: &[Decimal], periods_per_year: u32) -> ApiResult<Decimal> {
    require_periods(periods_per_year)?;
    let series: tantra_core::QuantSeries = returns.to_vec().into();
    tantra_core::sortino_ratio(&series, Decimal::ZERO, Decimal::from(periods_per_year))
        .map_err(map_ratio_error)
}

/// Maximum drawdown of an equity/price series (as a positive fraction, e.g.
/// `0.25` for a 25% drawdown). Returns 0 for a monotonic (never declining)
/// series. Unlike `tantra_core::max_drawdown` (which errors on a zero peak),
/// zero peaks are skipped here, so this stays a local implementation.
pub fn drawdown(equity: &[Decimal]) -> ApiResult<Decimal> {
    if equity.is_empty() {
        return Err(ApiError::InsufficientData);
    }
    let mut peak = equity[0];
    let mut max_dd = Decimal::ZERO;
    for &v in equity {
        if v > peak {
            peak = v;
        }
        if peak.is_zero() {
            continue;
        }
        let dd = (peak - v) / peak;
        if dd > max_dd {
            max_dd = dd;
        }
    }
    Ok(max_dd)
}

/// Historical Value at Risk at the given confidence level (`tantra_core::historical_var`).
pub fn value_at_risk(returns: &[Decimal], confidence: Decimal) -> ApiResult<Decimal> {
    let series: tantra_core::QuantSeries = returns.to_vec().into();
    tantra_core::historical_var(&series, confidence).map_err(ApiError::from)
}

/// Historical Conditional VaR / Expected Shortfall (`tantra_core::historical_cvar`).
pub fn conditional_value_at_risk(returns: &[Decimal], confidence: Decimal) -> ApiResult<Decimal> {
    let series: tantra_core::QuantSeries = returns.to_vec().into();
    tantra_core::historical_cvar(&series, confidence).map_err(ApiError::from)
}

/// Annualized tracking error between asset and benchmark returns (`tantra_core::tracking_error`).
pub fn tracking_error(
    asset_returns: &[Decimal],
    benchmark_returns: &[Decimal],
    periods_per_year: u32,
) -> ApiResult<Decimal> {
    let asset: tantra_core::QuantSeries = asset_returns.to_vec().into();
    let benchmark: tantra_core::QuantSeries = benchmark_returns.to_vec().into();
    tantra_core::tracking_error(&asset, &benchmark, Decimal::from(periods_per_year))
        .map_err(ApiError::from)
}

/// Pearson correlation coefficient between two series (`tantra_core::correlation`).
pub fn correlation(a: &[Decimal], b: &[Decimal]) -> ApiResult<Decimal> {
    let a_series: tantra_core::QuantSeries = a.to_vec().into();
    let b_series: tantra_core::QuantSeries = b.to_vec().into();
    tantra_core::correlation(&a_series, &b_series).map_err(ApiError::from)
}

/// Beta of asset returns relative to benchmark returns (`tantra_core::beta`).
pub fn beta(asset_returns: &[Decimal], benchmark_returns: &[Decimal]) -> ApiResult<Decimal> {
    let asset: tantra_core::QuantSeries = asset_returns.to_vec().into();
    let benchmark: tantra_core::QuantSeries = benchmark_returns.to_vec().into();
    tantra_core::beta(&asset, &benchmark).map_err(ApiError::from)
}

/// Maximum drawdown over an equity curve (`tantra_core::max_drawdown`).
pub fn max_drawdown(equity_curve: &[Decimal]) -> ApiResult<Decimal> {
    let series: tantra_core::QuantSeries = equity_curve.to_vec().into();
    tantra_core::max_drawdown(&series).map_err(ApiError::from)
}

/// Annualized realized volatility of a return series (`tantra_core::realized_volatility`).
pub fn realized_volatility(returns: &[Decimal], periods_per_year: u32) -> ApiResult<Decimal> {
    let series: tantra_core::QuantSeries = returns.to_vec().into();
    tantra_core::realized_volatility(&series, Decimal::from(periods_per_year))
        .map_err(ApiError::from)
}
