//! The `wasm_bindgen` JS boundary for browser builds (`--features browser`).
//! `Decimal` has no native JS/TS equivalent, so every exported function takes
//! and returns JSON strings of decimal strings (see
//! `tantra-ui-web/docs/gaps/0001-decimal-js-marshaling.md`).

use std::str::FromStr;

use rust_decimal::Decimal;
use wasm_bindgen::prelude::*;

use crate::{analytics, costs, indicators};

fn parse_decimals(json: &str) -> Result<Vec<Decimal>, JsValue> {
    let raw: Vec<String> = serde_json::from_str(json)
        .map_err(|e| JsValue::from_str(&format!("invalid JSON array of decimal strings: {e}")))?;
    raw.iter()
        .map(|s| {
            Decimal::from_str(s)
                .map_err(|e| JsValue::from_str(&format!("invalid decimal {s:?}: {e}")))
        })
        .collect()
}

/// JS-facing SMA. `values_json` is a JSON array of decimal strings
/// (e.g. `["101.5","102.0"]`). Returns a JSON array of nullable decimal strings.
#[wasm_bindgen(js_name = sma)]
pub fn sma_js(values_json: &str, period: usize) -> Result<String, JsValue> {
    let values = parse_decimals(values_json)?;
    let result = indicators::sma(&values, period).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let as_strings: Vec<Option<String>> = result
        .into_iter()
        .map(|v| v.map(|d| d.to_string()))
        .collect();
    serde_json::to_string(&as_strings).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// JS-facing EMA. Returns a JSON array of decimal strings (same length as input).
#[wasm_bindgen(js_name = ema)]
pub fn ema_js(values_json: &str, period: usize) -> Result<String, JsValue> {
    let values = parse_decimals(values_json)?;
    let result = indicators::ema(&values, period).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let as_strings: Vec<String> = result.into_iter().map(|d| d.to_string()).collect();
    serde_json::to_string(&as_strings).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// JS-facing Wilder RSI. Returns a JSON array of nullable decimal strings.
#[wasm_bindgen(js_name = rsi)]
pub fn rsi_js(values_json: &str, period: usize) -> Result<String, JsValue> {
    let values = parse_decimals(values_json)?;
    let result = indicators::rsi(&values, period).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let as_strings: Vec<Option<String>> = result
        .into_iter()
        .map(|v| v.map(|d| d.to_string()))
        .collect();
    serde_json::to_string(&as_strings).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// JS-facing Sharpe ratio. `returns_json` is a JSON array of decimal strings.
/// Returns a decimal string.
#[wasm_bindgen(js_name = sharpeRatio)]
pub fn sharpe_ratio_js(returns_json: &str, periods_per_year: u32) -> Result<String, JsValue> {
    let returns = parse_decimals(returns_json)?;
    let result = analytics::sharpe_ratio(&returns, periods_per_year)
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    Ok(result.to_string())
}

/// JS-facing Value at Risk. `returns_json` is a JSON array of decimal strings,
/// `confidence` is a decimal string. Returns a decimal string.
#[wasm_bindgen(js_name = valueAtRisk)]
pub fn value_at_risk_js(returns_json: &str, confidence: &str) -> Result<String, JsValue> {
    let returns = parse_decimals(returns_json)?;
    let confidence = Decimal::from_str(confidence)
        .map_err(|e| JsValue::from_str(&format!("invalid decimal {confidence:?}: {e}")))?;
    let result = analytics::value_at_risk(&returns, confidence)
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    Ok(result.to_string())
}

/// JS-facing Conditional Value at Risk. `returns_json` is a JSON array of decimal strings,
/// `confidence` is a decimal string. Returns a decimal string.
#[wasm_bindgen(js_name = conditionalValueAtRisk)]
pub fn conditional_value_at_risk_js(
    returns_json: &str,
    confidence: &str,
) -> Result<String, JsValue> {
    let returns = parse_decimals(returns_json)?;
    let confidence = Decimal::from_str(confidence)
        .map_err(|e| JsValue::from_str(&format!("invalid decimal {confidence:?}: {e}")))?;
    let result = analytics::conditional_value_at_risk(&returns, confidence)
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    Ok(result.to_string())
}

/// JS-facing tracking error. `asset_returns_json` and `benchmark_returns_json` are JSON arrays
/// of decimal strings. Returns a decimal string.
#[wasm_bindgen(js_name = trackingError)]
pub fn tracking_error_js(
    asset_returns_json: &str,
    benchmark_returns_json: &str,
    periods_per_year: u32,
) -> Result<String, JsValue> {
    let asset_returns = parse_decimals(asset_returns_json)?;
    let benchmark_returns = parse_decimals(benchmark_returns_json)?;
    let result = analytics::tracking_error(&asset_returns, &benchmark_returns, periods_per_year)
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    Ok(result.to_string())
}

/// JS-facing Pearson correlation. `a_json` and `b_json` are JSON arrays of decimal strings.
/// Returns a decimal string.
#[wasm_bindgen(js_name = correlation)]
pub fn correlation_js(a_json: &str, b_json: &str) -> Result<String, JsValue> {
    let a = parse_decimals(a_json)?;
    let b = parse_decimals(b_json)?;
    let result = analytics::correlation(&a, &b).map_err(|e| JsValue::from_str(&e.to_string()))?;
    Ok(result.to_string())
}

/// JS-facing beta. `asset_returns_json` and `benchmark_returns_json` are JSON arrays of decimal
/// strings. Returns a decimal string.
#[wasm_bindgen(js_name = beta)]
pub fn beta_js(asset_returns_json: &str, benchmark_returns_json: &str) -> Result<String, JsValue> {
    let asset_returns = parse_decimals(asset_returns_json)?;
    let benchmark_returns = parse_decimals(benchmark_returns_json)?;
    let result = analytics::beta(&asset_returns, &benchmark_returns)
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    Ok(result.to_string())
}

/// JS-facing max drawdown. `equity_curve_json` is a JSON array of decimal strings.
/// Returns a decimal string.
#[wasm_bindgen(js_name = maxDrawdown)]
pub fn max_drawdown_js(equity_curve_json: &str) -> Result<String, JsValue> {
    let equity_curve = parse_decimals(equity_curve_json)?;
    let result =
        analytics::max_drawdown(&equity_curve).map_err(|e| JsValue::from_str(&e.to_string()))?;
    Ok(result.to_string())
}

/// JS-facing realized volatility. `returns_json` is a JSON array of decimal strings.
/// Returns a decimal string.
#[wasm_bindgen(js_name = realizedVolatility)]
pub fn realized_volatility_js(
    returns_json: &str,
    periods_per_year: u32,
) -> Result<String, JsValue> {
    let returns = parse_decimals(returns_json)?;
    let result = analytics::realized_volatility(&returns, periods_per_year)
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    Ok(result.to_string())
}

/// JS-facing single-leg order statutory fees (canonical `IndiaFeeSchedule`).
/// Returns JSON with decimal-string fields.
#[wasm_bindgen(js_name = orderFees)]
pub fn order_fees_js(
    instrument: &str,
    kind: &str,
    product: &str,
    side: &str,
    price: &str,
    qty: &str,
) -> Result<String, JsValue> {
    let fees = costs::order_fees_str(instrument, kind, product, side, price, qty)
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    serde_json::to_string(&fees).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// JS-facing round-trip statutory fees (canonical `IndiaFeeSchedule`).
/// `side` is the ENTRY side. Returns JSON with decimal-string fields.
#[wasm_bindgen(js_name = roundTripFees)]
pub fn round_trip_fees_js(
    instrument: &str,
    kind: &str,
    product: &str,
    side: &str,
    entry_price: &str,
    exit_price: &str,
    qty: &str,
) -> Result<String, JsValue> {
    let fees = costs::round_trip_fees_str(
        instrument,
        kind,
        product,
        side,
        entry_price,
        exit_price,
        qty,
    )
    .map_err(|e| JsValue::from_str(&e.to_string()))?;
    serde_json::to_string(&fees).map_err(|e| JsValue::from_str(&e.to_string()))
}

fn parse_dec(s: &str) -> Result<Decimal, JsValue> {
    Decimal::from_str(s).map_err(|e| JsValue::from_str(&format!("invalid decimal {s:?}: {e}")))
}

/// JS-facing option price + Greeks. `kind` is "call"/"put", `model` is
/// "black_scholes"/"black76"; numeric args are decimal strings. Returns a JSON
/// object of decimal strings `{price,delta,gamma,theta,vega,rho}` in Rust units
/// (theta per year, vega/rho per 1.0).
#[allow(clippy::too_many_arguments)]
#[wasm_bindgen(js_name = optionGreeks)]
pub fn option_greeks_js(
    kind: &str,
    model: &str,
    spot: &str,
    strike: &str,
    t_years: &str,
    rate: &str,
    dividend_yield: &str,
    vol: &str,
) -> Result<String, JsValue> {
    let kind = match kind {
        "call" => tantra_core::OptionType::Call,
        "put" => tantra_core::OptionType::Put,
        other => return Err(JsValue::from_str(&format!("invalid option kind {other:?}"))),
    };
    let model = match model {
        "black_scholes" => crate::pricing::PricingModelKind::BlackScholes,
        "black76" => crate::pricing::PricingModelKind::Black76,
        other => {
            return Err(JsValue::from_str(&format!(
                "invalid pricing model {other:?}"
            )));
        }
    };
    let g = crate::pricing::option_greeks(
        kind,
        model,
        parse_dec(spot)?,
        parse_dec(strike)?,
        parse_dec(t_years)?,
        parse_dec(rate)?,
        parse_dec(dividend_yield)?,
        parse_dec(vol)?,
    )
    .map_err(|e| JsValue::from_str(&e.to_string()))?;
    let obj = serde_json::json!({
        "price": g.price.to_string(),
        "delta": g.delta.to_string(),
        "gamma": g.gamma.to_string(),
        "theta": g.theta.to_string(),
        "vega": g.vega.to_string(),
        "rho": g.rho.to_string(),
    });
    Ok(obj.to_string())
}
