//! Simple pricing helpers: notional, P&L, and mark-to-market.

use rust_decimal::Decimal;
use tantra_core::OptionType as CoreOptionType;
use tantra_core::types::{InstrumentId, Money, Price, Quantity};
use tantra_market_compute::finance::pricing::{
    Black76Model, BlackScholesModel, Greeks, PriceParams, PricingError, PricingModel,
};

/// Notional value of an order/position, in the instrument venue's currency.
pub fn notional(instrument: &InstrumentId, price: Price, quantity: Quantity) -> Money {
    Money::notional(price, quantity, instrument.exchange().currency())
}

/// Realized P&L for a buy-then-sell or sell-then-buy round trip.
///
/// Positive when the exit price is better than the entry price for the given
/// side. For a long (buy) position, P&L = `(exit − entry) × qty`; for a
/// short, P&L = `(entry − exit) × qty`.
pub fn pnl(
    side: tantra_core::order::OrderSide,
    entry: Price,
    exit: Price,
    quantity: Quantity,
) -> Money {
    let qty = quantity.value();
    let pnl = match side {
        tantra_core::order::OrderSide::Buy => (exit.value() - entry.value()) * qty,
        tantra_core::order::OrderSide::Sell => (entry.value() - exit.value()) * qty,
    };
    Money::inr(pnl)
}

/// Mark-to-market P&L of a position given its current price.
pub fn mtm(
    _instrument: &InstrumentId,
    side: tantra_core::order::OrderSide,
    entry: Price,
    current: Price,
    quantity: Quantity,
) -> Money {
    pnl(side, entry, current, quantity)
}

/// Break-even price for a position including an entry cost per unit.
pub fn break_even(entry: Price, per_unit_cost: Decimal) -> Price {
    Price::try_new((entry.value() + per_unit_cost).max(Decimal::ZERO))
        .expect("non-negative break-even price")
}

/// Which closed-form model [`option_greeks`] dispatches to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PricingModelKind {
    /// Black-Scholes (spot underlying).
    BlackScholes,
    /// Black-76 (futures underlying).
    Black76,
}

/// Option fair value and Greeks (per-year theta, per-1.0 vega/rho).
#[allow(clippy::too_many_arguments)]
pub fn option_greeks(
    kind: CoreOptionType,
    model: PricingModelKind,
    spot: Decimal,
    strike: Decimal,
    time_to_expiry_years: Decimal,
    rate: Decimal,
    dividend_yield: Decimal,
    vol: Decimal,
) -> Result<Greeks, PricingError> {
    let invalid = |what: &str| PricingError::InvalidArgument(what.to_string());
    let params = PriceParams {
        spot: Price::try_new(spot).map_err(|_| invalid("spot must be positive"))?,
        strike: Price::try_new(strike).map_err(|_| invalid("strike must be positive"))?,
        time_to_expiry: time_to_expiry_years,
        risk_free_rate: rate,
        dividend_yield,
        volatility: vol,
        option_type: kind,
    };
    match model {
        PricingModelKind::BlackScholes => BlackScholesModel.greeks(&params),
        PricingModelKind::Black76 => Black76Model.greeks(&params),
    }
}
