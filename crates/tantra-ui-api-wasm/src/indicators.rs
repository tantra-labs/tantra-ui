//! Technical indicators over exact Decimal series.

use rust_decimal::Decimal;

use tantra_market_indicators::{Ema, EmaSeed, Indicator, Rsi};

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
/// Delegates to canonical `tantra_market_indicators::Ema`.
pub fn ema(values: &[Decimal], period: usize) -> Result<Vec<Decimal>, ApiError> {
    if period == 0 {
        return Err(ApiError::InvalidArgument("period must be > 0".to_string()));
    }
    let mut ind = Ema::with_seed(period, EmaSeed::First);
    Ok(values.iter().filter_map(|&v| ind.update(v)).collect())
}

/// Wilder Relative Strength Index; first value at index `period`.
/// Delegates to canonical `tantra_market_indicators::Rsi`.
pub fn rsi(values: &[Decimal], period: usize) -> Result<Vec<Option<Decimal>>, ApiError> {
    if period == 0 {
        return Err(ApiError::InvalidArgument("period must be > 0".to_string()));
    }
    let mut ind = Rsi::new(period);
    Ok(values.iter().map(|&v| ind.update(v)).collect())
}
