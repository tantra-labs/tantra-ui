//! # व्यापार・face tantra-ui-charts
//!
//! Chart geometry primitives for the Tantra workstation. This is the
//! re-export alias for the `openalgo-charts-rs` heritage (migration-guide.md
//! §1: *"Rename crate `openalgo-charts-rs` → `tantra-ui-charts` (or re-export
//! alias `openalgo_charts_rs`)"*).
//!
//! Contracts:
//! - **Zero-floats**: all price/value math is `rust_decimal::Decimal`.
//!   Pixel geometry is computed from Decimal through exact rounding into
//!   integer coordinates (`u16`), never through `f32`/`f64` intermediaries.
//! - **WASM-safe**: no I/O, no `tokio`, compiles for `wasm32-unknown-unknown`.
//! - **Presentational purity**: these types describe *geometry*; rendering to
//!   canvas/ratatui happens in the consumer.
//! - **Tests in `tests/`** (all tests live in `tests/`, zero inline test modules).

pub mod axis;
pub mod candle;
pub mod color;
pub mod levels;
pub mod markers;
pub mod payoff;
pub mod scene;
pub mod series;
pub mod stops;
pub mod theme;
pub mod zones;

pub use axis::{AxisTicks, ChartRange, tick_positions};
pub use candle::{Candle, CandlestickChart, GeometryError};
pub use color::{ColorSpec, SEMANTIC_COLOR_TOKENS};
pub use levels::{LevelLine, LevelLineStyle};
pub use markers::{MarkerKind, MarkerLocation, MarkerShape, MarkerSide, SignalMarker};
pub use payoff::{PayoffCurveGeometry, PayoffSegment, PayoffSegmentKind};
pub use scene::{
    AnchorPoint, BackgroundSpan, BarColorOverride, ConnectorAnchors, HedgeLegSide,
    HedgeLevelOverlay, HedgeOptionKind, HintAnnotation, HintMetric, HintSeverity, HudTableCell,
    HudTableRow, HudTableSpec, MAX_HUD_TABLE_CELLS, MAX_HUD_TABLE_ROWS, MAX_SCENE_COLLECTION_LEN,
    OverlayScene, SceneLayerCounts, SceneLayerGroup, SceneLayerMask, SeriesFillSpec, TablePosition,
    TradeConnectorRay,
};
pub use series::{ChartPoint, ChartSeries, LineChart, PlotStyle};
pub use stops::{StopKind, StopLine};
pub use theme::ChartPalette;
pub use zones::ZoneBand;
