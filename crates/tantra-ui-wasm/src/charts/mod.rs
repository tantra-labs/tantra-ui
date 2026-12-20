//! Chart rendering tier — ports `openalgo-charts-rs` from tantra-workspace,
//! renamed to `tantra-charts` for the Tantra ecosystem.
//!
//! Provides Rust-side chart engine types (`CanvasEngine`, `SeriesKind`,
//! `SeriesStyle`, `ChartId`, `CandleData`, `ChartTheme`) and `wasm_bindgen`
//! exports that the Next.js app consumes instead of `lightweight-charts`.

pub mod canvas;
pub mod chart;
pub mod curves;
pub mod depth;
pub mod drawing;
pub mod events;
pub mod indicators;
pub mod theme;
pub mod types;
pub mod wasm_bindings;

// Public types consumed by both Rust and TS.
pub use canvas::engine::{CanvasEngine, ChartId, SeriesKind, SeriesStyle};
pub use theme::ChartTheme;
pub use types::CandleData;

// wasm_bindgen entry points consumed by TypeScript.
pub use wasm_bindings::{
    add_volume_overlay as add_volume_overlay_wasm, destroy as destroy_chart_wasm,
    mount_static as mount_chart_wasm, refresh_theme_all as refresh_theme_all_wasm,
    set_series as set_series_wasm, update_last as update_last_wasm,
};
