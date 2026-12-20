//! Technical indicators over exact Decimal series.

use rust_decimal::Decimal;

use tantra_market_compute::indicators::{
    Adx, Atr, BollingerBands, Ema, EmaSeed, Indicator, Macd, Rsi, Stochastic,
};

use crate::bindings::ApiError;

/// Simple moving average. `period` must be >= 1 and `values.len() >= period`.
/// Returns one entry per input value; positions before the first full window
/// are `None`. Delegates rolling math to canonical `tantra_core::quant::rolling_mean`.
pub fn sma(values: &[Decimal], period: usize) -> Result<Vec<Option<Decimal>>, ApiError> {
    if period == 0 {
        return Err(ApiError::InvalidArgument("period must be > 0".to_string()));
    }
    if values.len() < period {
        return Err(ApiError::InsufficientData);
    }
    let input: tantra_core::QuantSeries = values.to_vec().into();
    let result = tantra_core::quant::rolling_mean(&input, period)?;
    let series = result.into_inner();
    let mut out = Vec::with_capacity(values.len());
    for i in 0..values.len() {
        if i + 1 < period {
            out.push(None);
        } else {
            out.push(Some(series[i + 1 - period]));
        }
    }
    Ok(out)
}

/// Exponential moving average with smoothing factor `2 / (period + 1)`.
///
/// Output has the same length as the input. The first value seeds the EMA.
/// Delegates to canonical `tantra_market_compute::indicators::Ema`.
pub fn ema(values: &[Decimal], period: usize) -> Result<Vec<Decimal>, ApiError> {
    if period == 0 {
        return Err(ApiError::InvalidArgument("period must be > 0".to_string()));
    }
    let mut ind = Ema::with_seed(period, EmaSeed::First);
    Ok(values.iter().filter_map(|&v| ind.update(v)).collect())
}

/// Wilder Relative Strength Index; first value at index `period`.
/// Delegates to canonical `tantra_market_compute::indicators::Rsi`.
pub fn rsi(values: &[Decimal], period: usize) -> Result<Vec<Option<Decimal>>, ApiError> {
    if period == 0 {
        return Err(ApiError::InvalidArgument("period must be > 0".to_string()));
    }
    let mut ind = Rsi::new(period);
    Ok(values.iter().map(|&v| ind.update(v)).collect())
}

/// `(a, b, c)` decimal triple row.
pub type Triple = (Decimal, Decimal, Decimal);
/// Stochastic `(%K, %D)` row; `%D` is `None` until its window fills.
pub type StochPoint = (Decimal, Option<Decimal>);

fn check_period(name: &str, n: usize) -> Result<(), ApiError> {
    if n == 0 {
        return Err(ApiError::InvalidArgument(format!("{name} must be > 0")));
    }
    Ok(())
}

fn check_hlc(h: &[Decimal], l: &[Decimal], c: &[Decimal]) -> Result<(), ApiError> {
    if h.len() != l.len() || h.len() != c.len() {
        return Err(ApiError::InvalidArgument(
            "highs, lows and closes must have equal length".to_string(),
        ));
    }
    Ok(())
}

/// Bollinger Bands as `(upper, middle, lower)`; `None` during warm-up.
pub fn bollinger(
    values: &[Decimal],
    period: usize,
    k: Decimal,
) -> Result<Vec<Option<Triple>>, ApiError> {
    check_period("period", period)?;
    let mut ind = BollingerBands::new(period, k);
    Ok(values
        .iter()
        .map(|&v| ind.update(v).map(|b| (b.upper, b.middle, b.lower)))
        .collect())
}

/// MACD as `(macd, signal, histogram)`; requires `0 < fast < slow`, `signal > 0`.
pub fn macd(
    values: &[Decimal],
    fast: usize,
    slow: usize,
    signal: usize,
) -> Result<Vec<Option<Triple>>, ApiError> {
    check_period("fast", fast)?;
    check_period("slow", slow)?;
    check_period("signal", signal)?;
    if fast >= slow {
        return Err(ApiError::InvalidArgument("fast must be < slow".to_string()));
    }
    let mut ind = Macd::new(fast, slow, signal);
    Ok(values
        .iter()
        .map(|&v| ind.update(v).map(|m| (m.macd, m.signal, m.histogram)))
        .collect())
}

/// Average True Range over equal-length high/low/close slices.
pub fn atr(
    highs: &[Decimal],
    lows: &[Decimal],
    closes: &[Decimal],
    period: usize,
) -> Result<Vec<Option<Decimal>>, ApiError> {
    check_period("period", period)?;
    check_hlc(highs, lows, closes)?;
    let mut ind = Atr::new(period);
    Ok((0..closes.len())
        .map(|i| ind.update_hlc(highs[i], lows[i], closes[i]))
        .collect())
}

/// Average Directional Index over equal-length high/low/close slices.
pub fn adx(
    highs: &[Decimal],
    lows: &[Decimal],
    closes: &[Decimal],
    period: usize,
) -> Result<Vec<Option<Decimal>>, ApiError> {
    check_period("period", period)?;
    check_hlc(highs, lows, closes)?;
    let mut ind = Adx::new(period);
    Ok((0..closes.len())
        .map(|i| ind.update_hlc(highs[i], lows[i], closes[i]))
        .collect())
}

/// Stochastic oscillator as `(%K, %D)`; `%D` is `None` until its window fills.
pub fn stochastic(
    highs: &[Decimal],
    lows: &[Decimal],
    closes: &[Decimal],
    k_period: usize,
    d_period: usize,
) -> Result<Vec<Option<StochPoint>>, ApiError> {
    check_period("k_period", k_period)?;
    check_period("d_period", d_period)?;
    check_hlc(highs, lows, closes)?;
    let mut ind = Stochastic::new(k_period, d_period);
    Ok((0..closes.len())
        .map(|i| {
            ind.update_hlc(highs[i], lows[i], closes[i])
                .map(|s| (s.k, s.d))
        })
        .collect())
}
