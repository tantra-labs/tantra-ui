//! Portfolio analytics: Sharpe, Sortino, drawdown, VaR, CVaR, tracking error,
//! correlation, beta, and realized volatility over exact Decimal return series.

use rust_decimal::Decimal;
use rust_decimal::MathematicalOps;

use crate::bindings::{ApiError, ApiResult};

/// Compute the annualized Sharpe ratio of a per-period return series.
///
/// Uses the sample (n−1) standard deviation. Returns [`ApiError::InsufficientData`]
/// when there are fewer than 2 returns or the standard deviation is zero.
pub fn sharpe_ratio(returns: &[Decimal], periods_per_year: u32) -> ApiResult<Decimal> {
    if returns.len() < 2 {
        return Err(ApiError::InsufficientData);
    }
    if periods_per_year == 0 {
        return Err(ApiError::InvalidArgument(
            "periods_per_year must be > 0".to_string(),
        ));
    }
    let mean = mean(returns);
    let variance = variance(returns, mean)?;
    let Some(std) = variance.sqrt() else {
        return Err(ApiError::InsufficientData);
    };
    if std.is_zero() {
        return Err(ApiError::InsufficientData);
    }
    let scale = Decimal::from(periods_per_year).sqrt().unwrap_or_default();
    Ok((mean / std) * scale)
}

/// Compute the Sortino ratio using only downside deviation.
pub fn sortino_ratio(returns: &[Decimal], periods_per_year: u32) -> ApiResult<Decimal> {
    if returns.len() < 2 {
        return Err(ApiError::InsufficientData);
    }
    if periods_per_year == 0 {
        return Err(ApiError::InvalidArgument(
            "periods_per_year must be > 0".to_string(),
        ));
    }
    let mean = mean(returns);
    let downside = downside_deviation(returns, mean)?;
    if downside.is_zero() {
        return Err(ApiError::InsufficientData);
    }
    let scale = Decimal::from(periods_per_year).sqrt().unwrap_or_default();
    Ok((mean / downside) * scale)
}

/// Maximum drawdown of an equity/price series (as a positive fraction, e.g.
/// `0.25` for a 25% drawdown). Returns 0 for a monotonic (never declining)
/// series.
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

fn mean(values: &[Decimal]) -> Decimal {
    values.iter().sum::<Decimal>() / Decimal::from(values.len())
}

fn variance(values: &[Decimal], mean: Decimal) -> ApiResult<Decimal> {
    let sum_sq = values
        .iter()
        .map(|v| {
            let d = *v - mean;
            d * d
        })
        .sum::<Decimal>();
    Ok(sum_sq / Decimal::from(values.len().saturating_sub(1)))
}

fn downside_deviation(values: &[Decimal], mean: Decimal) -> ApiResult<Decimal> {
    let mut sum_sq = Decimal::ZERO;
    let mut count = 0u32;
    for v in values {
        if *v < mean {
            let d = mean - *v;
            sum_sq += d * d;
            count += 1;
        }
    }
    if count == 0 {
        return Err(ApiError::InsufficientData);
    }
    Ok((sum_sq / Decimal::from(count)).sqrt().unwrap_or_default())
}
