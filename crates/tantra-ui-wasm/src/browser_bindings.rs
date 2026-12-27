//! The `wasm_bindgen` JS boundary for browser builds (`--features browser`).
//! `Decimal` has no native JS/TS equivalent, so every exported function takes
//! and returns JSON strings of decimal strings (see
//! `tantra-ui-web/docs/gaps/0001-decimal-js-marshaling.md`).

use std::str::FromStr;

use rust_decimal::Decimal;
use wasm_bindgen::prelude::*;

use crate::ledger_bindings::{self, FlowDto, ValuationDto};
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

/// JS-facing canonical position sizing (`tantra_core::calculate_position_size`).
/// `request_json` is a serialized `PositionSizingRequest`; returns the
/// serialized `PositionSizingResult` (gap 0012).
#[wasm_bindgen(js_name = positionSize)]
pub fn position_size_js(request_json: &str) -> Result<String, JsValue> {
    let json =
        costs::position_size_json(request_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    Ok(json)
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

fn to_json<T: serde::Serialize>(v: &T) -> Result<String, JsValue> {
    serde_json::to_string(v).map_err(|e| JsValue::from_str(&e.to_string()))
}

fn js_err(e: crate::bindings::ApiError) -> JsValue {
    JsValue::from_str(&e.to_string())
}

fn opt_str(v: Option<Decimal>) -> Option<String> {
    v.map(|d| d.to_string())
}

fn triples(rows: Vec<Option<(Decimal, Decimal, Decimal)>>) -> Vec<Option<[String; 3]>> {
    rows.into_iter()
        .map(|r| r.map(|(a, b, c)| [a.to_string(), b.to_string(), c.to_string()]))
        .collect()
}

/// JS-facing Bollinger Bands. Rows are null or `[upper, middle, lower]`.
#[wasm_bindgen(js_name = bollinger)]
pub fn bollinger_js(values_json: &str, period: usize, k_str: &str) -> Result<String, JsValue> {
    let values = parse_decimals(values_json)?;
    let k = Decimal::from_str(k_str)
        .map_err(|e| JsValue::from_str(&format!("invalid decimal {k_str:?}: {e}")))?;
    to_json(&triples(
        indicators::bollinger(&values, period, k).map_err(js_err)?,
    ))
}

/// JS-facing MACD. Rows are null or `[macd, signal, histogram]`.
#[wasm_bindgen(js_name = macd)]
pub fn macd_js(
    values_json: &str,
    fast: usize,
    slow: usize,
    signal: usize,
) -> Result<String, JsValue> {
    let values = parse_decimals(values_json)?;
    to_json(&triples(
        indicators::macd(&values, fast, slow, signal).map_err(js_err)?,
    ))
}

/// JS-facing ATR. Returns a JSON array of nullable decimal strings.
#[wasm_bindgen(js_name = atr)]
pub fn atr_js(
    highs_json: &str,
    lows_json: &str,
    closes_json: &str,
    period: usize,
) -> Result<String, JsValue> {
    let (h, l, c) = (
        parse_decimals(highs_json)?,
        parse_decimals(lows_json)?,
        parse_decimals(closes_json)?,
    );
    let out: Vec<Option<String>> = indicators::atr(&h, &l, &c, period)
        .map_err(js_err)?
        .into_iter()
        .map(opt_str)
        .collect();
    to_json(&out)
}

/// JS-facing ADX. Returns a JSON array of nullable decimal strings.
#[wasm_bindgen(js_name = adx)]
pub fn adx_js(
    highs_json: &str,
    lows_json: &str,
    closes_json: &str,
    period: usize,
) -> Result<String, JsValue> {
    let (h, l, c) = (
        parse_decimals(highs_json)?,
        parse_decimals(lows_json)?,
        parse_decimals(closes_json)?,
    );
    let out: Vec<Option<String>> = indicators::adx(&h, &l, &c, period)
        .map_err(js_err)?
        .into_iter()
        .map(opt_str)
        .collect();
    to_json(&out)
}

/// JS-facing Stochastic. Rows are null or `[k, d]` where `d` may be null.
#[wasm_bindgen(js_name = stochastic)]
pub fn stochastic_js(
    highs_json: &str,
    lows_json: &str,
    closes_json: &str,
    k_period: usize,
    d_period: usize,
) -> Result<String, JsValue> {
    let (h, l, c) = (
        parse_decimals(highs_json)?,
        parse_decimals(lows_json)?,
        parse_decimals(closes_json)?,
    );
    let out: Vec<Option<(String, Option<String>)>> =
        indicators::stochastic(&h, &l, &c, k_period, d_period)
            .map_err(js_err)?
            .into_iter()
            .map(|r| r.map(|(k, d)| (k.to_string(), opt_str(d))))
            .collect();
    to_json(&out)
}

/// JS-facing XIRR. `flows_json` is a JSON array of `{date, amount}` (decimal
/// string amounts, INR); `terminal_json` is one `{date, amount}`. Returns the
/// annualised rate as a decimal string.
#[wasm_bindgen(js_name = xirr)]
pub fn xirr_js(flows_json: &str, terminal_json: &str) -> Result<String, JsValue> {
    let flows: Vec<FlowDto> = serde_json::from_str(flows_json)
        .map_err(|e| JsValue::from_str(&format!("invalid flows JSON: {e}")))?;
    let terminal: FlowDto = serde_json::from_str(terminal_json)
        .map_err(|e| JsValue::from_str(&format!("invalid terminal JSON: {e}")))?;
    let rate =
        ledger_bindings::xirr(&flows, &terminal).map_err(|e| JsValue::from_str(&e.to_string()))?;
    Ok(rate.to_string())
}

/// JS-facing TWRR series. `points_json` is a JSON array of
/// `{date, market_value, external_flow}` (decimal strings). Returns a JSON
/// array of `{date, value}` with decimal-string values.
#[wasm_bindgen(js_name = twrrSeries)]
pub fn twrr_series_js(points_json: &str) -> Result<String, JsValue> {
    let points: Vec<ValuationDto> = serde_json::from_str(points_json)
        .map_err(|e| JsValue::from_str(&format!("invalid valuation JSON: {e}")))?;
    let series =
        ledger_bindings::twrr_series(&points).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let out: Vec<serde_json::Value> = series
        .into_iter()
        .map(|(d, v)| serde_json::json!({ "date": d.to_string(), "value": v.to_string() }))
        .collect();
    serde_json::to_string(&out).map_err(|e| JsValue::from_str(&e.to_string()))
}

/// JS-facing equal-weight lot-pool rebalance. `prices_json`/`held_json` are
/// arrays of `{instrument, value}`; `pool_cash`/`lots` are decimal strings.
/// Returns the plan as JSON.
#[wasm_bindgen(js_name = rebalanceEqualWeightLotPool)]
pub fn rebalance_equal_weight_lot_pool_js(
    prices_json: &str,
    held_json: &str,
    pool_cash: &str,
    lots: &str,
    config_json: &str,
) -> Result<String, JsValue> {
    ledger_bindings::rebalance_lot_pool_json(prices_json, held_json, pool_cash, lots, config_json)
        .map_err(js_err)
}

/// JS-facing equal-weight lot-SIP simulation. Returns the simulation as JSON.
#[wasm_bindgen(js_name = simulateEqualWeightLotSip)]
pub fn simulate_equal_weight_lot_sip_js(
    initial_cash: &str,
    sessions_json: &str,
    config_json: &str,
) -> Result<String, JsValue> {
    ledger_bindings::simulate_lot_sip_json(initial_cash, sessions_json, config_json).map_err(js_err)
}

/// JS-facing margin required: `(notional * margin_pct / 100)` using exact `Decimal`.
/// Rejects invalid or negative inputs with `JsValue::from_str`.
#[wasm_bindgen(js_name = marginRequired)]
pub fn margin_required_js(notional: &str, margin_pct: &str) -> Result<String, JsValue> {
    crate::margin::margin_required_pct(notional, margin_pct).map_err(|e| JsValue::from_str(&e))
}
