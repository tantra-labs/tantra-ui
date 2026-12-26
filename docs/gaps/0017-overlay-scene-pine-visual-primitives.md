# 0017 — Extend `OverlayScene` & `scene_projector` with Pine-equivalent visual primitives (`bar_colors`, `bg_spans`, `fills`, plot styles, shapes, `tables`)

**Status**: open
**Filed**: 2026-12-24 · **Kind**: missing-feature / incremental-schema · **Severity**: medium

## What's stubbed or hardcoded

- `OverlayScene` (`crates/tantra-ui-core/src/charts/scene.rs`) and `Candle` (`crates/tantra-ui-core/src/charts/candle.rs`) currently support 6 fixed primitive groups (`signals`, `bands`, `stops`, `indicators`, `hints`, `hedges`) where:
  - Candles have no per-bar body/wick/border color override (`barcolor()` equivalent).
  - Charts have no vertical background tint spans (`bgcolor()` equivalent).
  - `ChartSeries` (`indicators`) carries only `(name, points)` with no plot style (`line`, `linebr`, `step`, `histogram`, `column`, `area`, `circles`), series/per-point color, line width, or explicit `pane_id` (all non-price series share a single `pane:` prefix convention).
  - Shaded regions (`ZoneBand`) are restricted to flat horizontal rectangles and cannot represent dynamic series-to-series clouds (`fill(p1, p2)`).
  - `SignalMarker` supports a closed `MarkerKind` enum without custom shape, bar-relative location (`abovebar`/`belowbar`/`price`), text label, or color override (`plotshape()`/`label.new()`).
  - There is no structured HUD table primitive (`table.new()`) for strategy status dashboards.

## Why

The canonical 6-layer `OverlayScene` is already shared across Web Canvas, TUI `ratatui::widgets::Canvas` (`StrategyLab`), CLI exports, and Python (`charts_python_scene_contract_test.rs`). Extending it incrementally with backward-compatible (`#[serde(default)]`) optional visual primitives lets Python strategies and `tantra_library` indicators express Pine Script-grade chart visuals without introducing a separate charting contract or per-indicator UI code, while keeping exact `Decimal` coordinates and strict theme/hex color validation.

## How to close it

1. Add a validated `ColorSpec` (semantic palette tokens such as `bull`/`bear`/`accent`/`warning`/`neutral` or validated `#RRGGBB`/`#RRGGBBAA` hex; reject arbitrary CSS strings) in `tantra-ui-core::charts`.
2. Extend `OverlayScene` (`crates/tantra-ui-core/src/charts/scene.rs`) with backward-compatible (`#[serde(default)]`) fields and bounded validation:
   - `bar_colors: Vec<BarColorOverride>` (sparse `{ bar_index, body, wick, border, priority }`)
   - `bg_spans: Vec<BackgroundSpan>` (`{ x0, x1, color, opacity }`)
   - Optional `style` (`Line`, `LineBr`, `Step`, `Histogram`, `Column`, `Area`, `Circles`), `color` (series-level and optional per-point override), `line_width`, `dashed`, and `pane_id` on `ChartSeries`
   - `fills: Vec<SeriesFillSpec>` (`{ upper_series, lower_series, color_up, color_down, opacity }`)
   - Optional `shape`, `location` (`AboveBar`, `BelowBar`, `Price`), `text`, and `color` on `SignalMarker` (or additive `labels: Vec<ChartLabel>`)
   - `tables: Vec<HudTableSpec>` (`{ position, rows }`)
3. Update `scene_projector.rs` and TUI `StrategyLab` (`tantra-app`) to map `bar_colors`, `bg_spans`, plot styles, and `tables` cleanly onto terminal ANSI colors/widgets (degrading gracefully when terminal capabilities are limited).
4. Update `charts_scene_test.rs`, `charts_roundtrip_test.rs`, and `charts_python_scene_contract_test.rs` with backward-compatibility (legacy 6-layer JSON still parses) and negative validation tests (invalid colors, out-of-range opacity, inverted spans).

**Verification**: `cargo fmt --check`, `cargo clippy --workspace --all-targets --profile prod -- -D warnings`, targeted `tantra-ui-core` & `tantra-ui-wasm` tests (`charts_scene_test`, `charts_roundtrip_test`, `charts_python_scene_contract_test`), `wasm32` check, `make prod`.

## Related

- Sibling wire/renderer gaps: `tantra-runtime` gap `0070` (`OverlaySceneDto` & OpenAPI v2 parity), `tantra-ui-web` gap `0095` (Web Canvas & `openalgo-charts` wiring).
- Consumer plan: `tantra-strategies` plan `0008` (Pine-ergonomic Python visual & series DSL).
