//! # व्यापार・paper — in-browser paper trading session
//!
//! A thin, deterministic wrapper around the WASM-portable
//! [`tantra_exec_paper::PaperExchange`] matching engine (exec plan 0003 P0,
//! root plan 0007 T14 P3; plan 0008 D1). One browser tab = one isolated
//! paper account: the exchange is a single-user, zero-I/O, Decimal-only venue
//! that never reads the wall clock — every transition takes an explicit
//! `DateTime<Utc>`, so replaying an identical tape produces byte-identical
//! fills and events in-browser and in native tests.
//!
//! Mirrors `replay.rs`: plain structs + pure functions over `tantra_core`
//! types, no `wasm_bindgen` annotation (the browser JS bindgen shim is gated
//! behind `feature = "browser"`), zero-I/O, `Decimal`-only, `wasm32`-targetable.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use tantra_core::{
    Bar, Exchange, FillReport, InstrumentId, OrderRequest, OrderSide, OrderType, Price, Quantity,
    Tick,
};
use tantra_ui_core::paper::{
    PaperDepthRow, PaperFeature, PaperFill, PaperPosition, PaperSide, PaperWorkingOrder,
};
use uuid::Uuid;

pub use tantra_exec_paper::{
    ExchangeError, ExchangeEvent, NetworkLatency, OrderState, PaperExchange, ZeroFillCost,
};

/// A single-user paper trading session wrapping the owned matching engine.
///
/// Default fee model is [`ZeroFillCost`] (no statutory charges), keeping fill
/// accounting byte-identical to the golden parity tape.
pub struct PaperSession {
    exchange: PaperExchange,
}

impl PaperSession {
    /// Create a new session with `cash` initial INR balance.
    ///
    /// * `seed: Some(n)` — a seeded in-browser network-latency profile
    ///   (deterministic across runs with the same seed; orders become
    ///   matchable after their simulated latency via [`PaperSession::advance_to`]);
    /// * `seed: None` — fully deterministic zero-latency session (orders
    ///   match immediately at the transition timestamp).
    pub fn new(cash: Decimal, seed: Option<u64>) -> Self {
        let exchange = PaperExchange::new(cash).with_cost_fn(Box::new(ZeroFillCost));
        let exchange = match seed {
            Some(seed) => exchange.with_latency(NetworkLatency::new(250, 80, seed)),
            None => exchange,
        };
        Self { exchange }
    }

    /// Submit an order at explicit time `ts`; returns the broker order id.
    pub fn submit(
        &mut self,
        order: OrderRequest,
        ts: DateTime<Utc>,
    ) -> Result<String, ExchangeError> {
        self.exchange.submit_order(order, ts)
    }

    /// Cancel an active order at explicit time `ts`.
    pub fn cancel_order(&mut self, id: &str, ts: DateTime<Utc>) -> Result<(), ExchangeError> {
        self.exchange.cancel_order(id, ts)
    }

    /// Feed a bar into the session's market data.
    ///
    /// Note: the engine derives its matching timestamp from the bar itself
    /// (`bar.timestamp`); `_ts` is accepted for signature uniformity with the
    /// other session transitions.
    pub fn feed_bar(&mut self, bar: &Bar, _ts: DateTime<Utc>) {
        self.exchange.feed_bar(bar);
    }

    /// Feed a tick into the session's market data (matching time comes from
    /// the tick's receive timestamp).
    pub fn feed_tick(&mut self, tick: &Tick) {
        self.exchange.feed_tick(tick);
    }

    /// Advance the simulated clock to `ts`: cancels expired GTD orders and
    /// matches any order whose simulated network latency has elapsed.
    pub fn advance_to(&mut self, ts: DateTime<Utc>) {
        self.exchange.advance_to(ts);
    }

    /// Current best bid/ask for an instrument (feed-book depth), if any.
    pub fn depth(&self, instrument: &InstrumentId) -> Option<(Option<Price>, Option<Price>)> {
        self.exchange.depth(instrument)
    }

    /// Every fill produced so far, in order.
    pub fn fills(&self) -> &[FillReport] {
        self.exchange.fills()
    }

    /// Every exchange event produced so far, in order.
    pub fn events(&self) -> &[ExchangeEvent] {
        self.exchange.events()
    }

    /// Signed net positions per instrument.
    pub fn positions(&self) -> HashMap<InstrumentId, Decimal> {
        self.exchange.positions()
    }

    /// Current free cash balance (INR).
    pub fn cash(&self) -> Decimal {
        self.exchange.cash()
    }

    /// Equity = cash + Σ(position qty × last price).
    pub fn equity(&self) -> Decimal {
        self.exchange.equity()
    }

    /// The lifecycle state of a tracked order, if known.
    pub fn order_state(&self, id: &str) -> Option<OrderState> {
        self.exchange.order(id).map(|o| o.state)
    }

    /// The average (VWAP) fill price of a tracked order, if known.
    pub fn order_avg_fill_price(&self, id: &str) -> Option<Price> {
        self.exchange.order(id).map(|o| o.avg_fill_price)
    }
}

/// Run the deterministic embedded demo tape through [`PaperSession`] and project
/// the result into a [`PaperFeature`] view-model (plan 0008 D2):
///
/// 1. buy limit 100 @ 95;
/// 2. a bar at 90 crosses below the limit -> filled 100 @ 90;
/// 3. buy limit 50 @ 85 rests below the market;
/// 4. a bar at 88 leaves the book depth at 88.
pub fn run_embedded_paper_demo(feature: &mut PaperFeature) {
    let inst = InstrumentId::try_new(Exchange::Nse, "RELIANCE").expect("valid RELIANCE instrument");
    let ts0 = DateTime::from_timestamp(1_700_000_000, 0).expect("valid demo ts");
    let mut session = PaperSession::new(feature.cash, None);

    let _id1 = session
        .submit(
            OrderRequest::with_id(
                Uuid::from_u128(1),
                inst.clone(),
                OrderSide::Buy,
                OrderType::Limit(Price::from_rupees("95").expect("price")),
                Quantity::from_u64(100),
                "ui_paper_demo",
            ),
            ts0,
        )
        .expect("buy limit accepted");

    let bar90 = demo_bar(&inst, "95", "95", "85", "90", 1000, ts0);
    session.feed_bar(&bar90, ts0);

    let id2 = session
        .submit(
            OrderRequest::with_id(
                Uuid::from_u128(2),
                inst.clone(),
                OrderSide::Buy,
                OrderType::Limit(Price::from_rupees("85").expect("price")),
                Quantity::from_u64(50),
                "ui_paper_demo",
            ),
            ts0,
        )
        .expect("resting buy accepted");

    let bar88 = demo_bar(&inst, "90", "90", "84", "88", 800, ts0);
    session.feed_bar(&bar88, ts0);

    let id2_state = session
        .order_state(&id2)
        .map(|s| format!("{s:?}"))
        .unwrap_or_else(|| "n/a".to_string());
    feature.working_orders = vec![PaperWorkingOrder {
        order_id: id2,
        instrument: inst.to_string(),
        side: PaperSide::Buy,
        quantity: Decimal::from(50u64),
        price: Decimal::from(85u64),
        state: id2_state,
    }];
    feature.fills = session
        .fills()
        .iter()
        .map(|f| PaperFill {
            order_id: f.order_id.clone(),
            instrument: f.instrument.to_string(),
            side: match f.side {
                OrderSide::Buy => PaperSide::Buy,
                OrderSide::Sell => PaperSide::Sell,
            },
            quantity: f.quantity.value(),
            price: f.price.value(),
        })
        .collect();
    feature.depth = match session.depth(&inst) {
        Some((bid, ask)) => vec![PaperDepthRow {
            instrument: inst.to_string(),
            bid: bid.map(|p| p.value()),
            ask: ask.map(|p| p.value()),
        }],
        None => Vec::new(),
    };
    feature.positions = session
        .positions()
        .iter()
        .map(|(inst, qty)| PaperPosition {
            instrument: inst.to_string(),
            quantity: *qty,
        })
        .collect();
    feature.cash = session.cash();
    feature.equity = session.equity();
}

fn demo_bar(
    inst: &InstrumentId,
    open: &str,
    high: &str,
    low: &str,
    close: &str,
    volume: u64,
    ts: DateTime<Utc>,
) -> Bar {
    Bar {
        instrument: inst.clone(),
        open: Price::from_rupees(open).expect("price"),
        high: Price::from_rupees(high).expect("price"),
        low: Price::from_rupees(low).expect("price"),
        close: Price::from_rupees(close).expect("price"),
        volume: Quantity::from_u64(volume),
        timestamp: ts,
        interval: tantra_core::Timeframe::D1,
    }
}
