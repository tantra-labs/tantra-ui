//! `wasm_bindgen` exports for chart rendering.
//!
//! These wrap the `canvas::bridge` functions (which talk to `window.tantraCharts`)
//! so the Next.js app can mount, update, and destroy charts from TypeScript.
//! All Decimal values cross the boundary as JSON strings — see
//! `docs/gaps/0001-decimal-js-marshaling.md`.

use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

use crate::charts::canvas::bridge;

/// Mount a chart on the given canvas element. Returns the chart id (f64).
#[wasm_bindgen(js_name = mountChart)]
pub fn mount_static(canvas: HtmlCanvasElement) -> Result<f64, JsValue> {
    // HtmlCanvasElement derefs into HtmlElement via the web-sys type hierarchy.
    let element: web_sys::HtmlElement = canvas.unchecked_into();
    bridge::mount_static(&element)
}

/// Replace a series' data. `kind` is "candlestick"|"bar"|"line"|"area"|"histogram".
/// `style_json` and `bars_json` are JSON strings.
#[wasm_bindgen(js_name = setSeries)]
pub fn set_series(
    id: f64,
    kind: String,
    style_json: String,
    bars_json: String,
) -> Result<bool, JsValue> {
    bridge::set_series(id, &kind, &style_json, &bars_json)
}

/// Update or append the last bar (live streaming). `bar_json` is a JSON string.
#[wasm_bindgen(js_name = updateLast)]
pub fn update_last(id: f64, bar_json: String) -> Result<bool, JsValue> {
    bridge::update_last(id, &bar_json)
}

/// Destroy a mounted chart and release its canvases.
#[wasm_bindgen(js_name = destroyChart)]
pub fn destroy(id: f64) -> Result<bool, JsValue> {
    bridge::destroy(id)
}

/// Attach a volume histogram overlay to the primary pane.
#[wasm_bindgen(js_name = addVolumeOverlay)]
pub fn add_volume_overlay(id: f64) -> Result<bool, JsValue> {
    bridge::add_volume_overlay(id)
}

/// Restyle every mounted chart from the active skin.
#[wasm_bindgen(js_name = refreshThemeAll)]
pub fn refresh_theme_all() -> Result<(), JsValue> {
    bridge::refresh_theme_all()
}
