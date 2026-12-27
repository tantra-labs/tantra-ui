//! Margin estimation for a prospective order.

use std::str::FromStr;

use rust_decimal::Decimal;
use tantra_core::types::{InstrumentId, Money, Price, Quantity};

/// Estimate the margin blocked by an order.
///
/// Margin is `notional / leverage` when a leverage factor is given; for
/// fully-collateralized products (leverage of 1) this equals the notional.
/// Returns [`Money`] in the instrument venue's currency.
pub fn margin_required(
    instrument: &InstrumentId,
    price: Price,
    quantity: Quantity,
    leverage: Decimal,
) -> Money {
    let notional = Money::notional(price, quantity, instrument.exchange().currency());
    let safe_leverage = if leverage <= Decimal::ZERO {
        Decimal::ONE
    } else {
        leverage
    };
    let amount = notional.amount() / safe_leverage;
    Money::inr(amount)
}

/// Compute `notional * margin_pct / 100` using exact `Decimal` arithmetic.
///
/// Rejects non-decimal or negative inputs with a descriptive error string.
pub fn margin_required_pct(notional: &str, margin_pct: &str) -> Result<String, String> {
    let notional_dec = Decimal::from_str(notional.trim())
        .map_err(|e| format!("invalid notional {notional:?}: {e}"))?;
    if notional_dec < Decimal::ZERO {
        return Err("notional must be non-negative".to_string());
    }
    let margin_pct_dec = Decimal::from_str(margin_pct.trim())
        .map_err(|e| format!("invalid margin_pct {margin_pct:?}: {e}"))?;
    if margin_pct_dec < Decimal::ZERO {
        return Err("margin_pct must be non-negative".to_string());
    }
    let product = notional_dec
        .checked_mul(margin_pct_dec)
        .ok_or_else(|| "margin calculation overflowed".to_string())?;
    let margin = product / Decimal::from(100);
    Ok(margin.normalize().to_string())
}
