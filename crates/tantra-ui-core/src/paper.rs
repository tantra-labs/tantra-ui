//! Paper trading view-model (plan 0008 D2): order ticket + working orders /
//! fills / depth / positions for the in-browser (embedded) and server-backed
//! paper exchange. Pure `view_model` helpers render from [`PaperFeature`]
//! state so tests stay unit-level and renderers stay thin.
//!
//! Driving an embedded [`PaperSession`] lives in `tantra_ui_api_wasm::paper`
//! (`run_embedded_paper_demo`) so `tantra-ui-core` remains free of execution
//! engine dependencies.

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

/// Where the paper session runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaperMode {
    /// In-browser `PaperSession` (offline, deterministic).
    Embedded,
    /// A `tantra-runtime-api-rest` paper server (`/api/v2/orders` + `/api/v2/stream`).
    Server,
}

/// Order ticket side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PaperSide {
    /// Buy order.
    Buy,
    /// Sell order.
    Sell,
}

/// Order ticket kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PaperOrderKind {
    /// Limit order (fill at `price` or better).
    Limit,
    /// Market order (fill at the prevailing feed price).
    Market,
}

/// The drafted order ticket.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaperOrderTicket {
    /// Instrument display string (e.g. `NSE:RELIANCE`).
    pub instrument: String,
    /// Order direction.
    pub side: PaperSide,
    /// Limit or market.
    pub kind: PaperOrderKind,
    /// Quantity to trade.
    pub quantity: Decimal,
    /// Limit price (`0` for market orders).
    pub price: Decimal,
    /// Time in force (`"Day"` or `"IOC"`).
    pub tif: String,
}

/// One working (active) order row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaperWorkingOrder {
    /// Broker-assigned order id.
    pub order_id: String,
    /// Instrument display string.
    pub instrument: String,
    /// Order direction.
    pub side: PaperSide,
    /// Remaining (unfilled) quantity.
    pub quantity: Decimal,
    /// Working limit price.
    pub price: Decimal,
    /// Human-readable lifecycle state.
    pub state: String,
}

/// One execution fill row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaperFill {
    /// Broker-assigned order id.
    pub order_id: String,
    /// Instrument display string.
    pub instrument: String,
    /// Fill direction.
    pub side: PaperSide,
    /// Filled quantity.
    pub quantity: Decimal,
    /// Exact fill price.
    pub price: Decimal,
}

/// Best bid/ask ladder row for one instrument.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaperDepthRow {
    /// Instrument display string.
    pub instrument: String,
    /// Best bid, if any.
    pub bid: Option<Decimal>,
    /// Best ask, if any.
    pub ask: Option<Decimal>,
}

/// One open position row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaperPosition {
    /// Instrument display string.
    pub instrument: String,
    /// Signed net quantity (positive long, negative short).
    pub quantity: Decimal,
}

/// The paper trading feature state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaperFeature {
    /// Which session backend this feature drives.
    pub mode: PaperMode,
    /// The drafted order ticket.
    pub ticket: PaperOrderTicket,
    /// Active working orders.
    pub working_orders: Vec<PaperWorkingOrder>,
    /// The fills feed (newest last).
    pub fills: Vec<PaperFill>,
    /// Per-instrument depth ladder.
    pub depth: Vec<PaperDepthRow>,
    /// Open positions.
    pub positions: Vec<PaperPosition>,
    /// Free cash balance (INR).
    pub cash: Decimal,
    /// Equity = cash + Σ(position qty × last price).
    pub equity: Decimal,
}

impl Default for PaperFeature {
    fn default() -> Self {
        Self::new()
    }
}

impl PaperFeature {
    /// A fresh feature: embedded mode, a default RELIANCE limit-buy ticket,
    /// empty rows, seeded 1,000,000 INR cash.
    pub fn new() -> Self {
        Self {
            mode: PaperMode::Embedded,
            ticket: PaperOrderTicket {
                instrument: "NSE:RELIANCE".to_string(),
                side: PaperSide::Buy,
                kind: PaperOrderKind::Limit,
                quantity: Decimal::from(100u64),
                price: Decimal::from(95u64),
                tif: "Day".to_string(),
            },
            working_orders: Vec::new(),
            fills: Vec::new(),
            depth: Vec::new(),
            positions: Vec::new(),
            cash: Decimal::from(1_000_000u64),
            equity: Decimal::from(1_000_000u64),
        }
    }
}

/// Short side label (`BUY` / `SELL`).
fn side_label(side: PaperSide) -> &'static str {
    match side {
        PaperSide::Buy => "BUY",
        PaperSide::Sell => "SELL",
    }
}

// ---------------------------------------------------------------------------
// Pure `view_model` helpers — host-testable without UI framework rendering.
// ---------------------------------------------------------------------------

/// Order ticket rows as `(label, value)`.
pub fn paper_order_ticket(state: &PaperFeature) -> Vec<(String, String)> {
    vec![
        ("instrument".to_string(), state.ticket.instrument.clone()),
        ("side".to_string(), format!("{:?}", state.ticket.side)),
        ("kind".to_string(), format!("{:?}", state.ticket.kind)),
        ("quantity".to_string(), state.ticket.quantity.to_string()),
        ("price".to_string(), state.ticket.price.to_string()),
        ("tif".to_string(), state.ticket.tif.clone()),
        ("mode".to_string(), format!("{:?}", state.mode)),
    ]
}

/// Working (active) order rows as text.
pub fn paper_working_orders(state: &PaperFeature) -> Vec<String> {
    state
        .working_orders
        .iter()
        .map(|o| {
            format!(
                "{} {} {} {} @ {} [{}]",
                o.order_id,
                o.instrument,
                side_label(o.side),
                o.quantity,
                o.price,
                o.state
            )
        })
        .collect()
}

/// Fills feed rows as text.
pub fn paper_fills(state: &PaperFeature) -> Vec<String> {
    state
        .fills
        .iter()
        .map(|f| {
            format!(
                "{} {} {} {} @ {}",
                f.order_id,
                f.instrument,
                side_label(f.side),
                f.quantity,
                f.price
            )
        })
        .collect()
}

/// Depth ladder rows as text.
pub fn paper_depth(state: &PaperFeature) -> Vec<String> {
    state
        .depth
        .iter()
        .map(|d| {
            let bid = d
                .bid
                .map(|b| b.to_string())
                .unwrap_or_else(|| "-".to_string());
            let ask = d
                .ask
                .map(|a| a.to_string())
                .unwrap_or_else(|| "-".to_string());
            format!("{} bid {bid} / ask {ask}", d.instrument)
        })
        .collect()
}

/// Positions + cash/equity rows as text.
pub fn paper_positions_equity(state: &PaperFeature) -> Vec<String> {
    let mut lines: Vec<String> = state
        .positions
        .iter()
        .map(|p| format!("{} {}", p.instrument, p.quantity))
        .collect();
    lines.push(format!("cash {}", state.cash));
    lines.push(format!("equity {}", state.equity));
    lines
}
