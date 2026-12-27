//! Tests for `tantra_ui_core::scene_projector` (`Track T21.4`):
//! - 6-layer `OverlayScene` projection & interactive layer-mask filtering
//! - Pure `Decimal` sparkline normalization & ASCII penetration histogram
//! - Multi-strategy (`elephant_edge_v3`, `orb_15`) & multi-asset
//!   (`NSE:NIFTY50-INDEX`, `NSE:RELIANCE-EQ`, `MCX:GOLD`) deterministic evaluators
//! - Interactive parameter tweaks producing non-zero KPI deltas

use rust_decimal::Decimal;
use tantra_ui_core::charts::color::ColorSpec;
use tantra_ui_core::charts::markers::{
    MarkerKind, MarkerLocation, MarkerShape, MarkerSide, SignalMarker,
};
use tantra_ui_core::charts::scene::{
    BackgroundSpan, BarColorOverride, HudTableCell, HudTableRow, HudTableSpec, OverlayScene,
    SceneLayerGroup, SeriesFillSpec, TablePosition,
};
use tantra_ui_core::charts::series::{ChartPoint, ChartSeries, PlotStyle};
use tantra_ui_core::{
    LoopCandle, OFFLINE_SEEDED_FIXTURE_SOURCE, StrategyLoopConfig, evaluate_offline_strategy_loop,
    format_strategy_loop_cli_report, project_overlay_scene, render_penetration_histogram_ascii,
};

#[test]
fn projects_all_six_layers_and_respects_layer_toggles() {
    let mut vm = evaluate_offline_strategy_loop(&StrategyLoopConfig::default(), None);
    assert_eq!(vm.data_source, OFFLINE_SEEDED_FIXTURE_SOURCE);
    assert_eq!(vm.candles.len(), 32);

    // Initially all 6 layers are active & populated
    assert!(!vm.projected.signals.is_empty());
    assert!(!vm.projected.bands.is_empty());
    assert!(!vm.projected.stops.is_empty());
    assert!(!vm.projected.overlay_traces.is_empty());
    assert!(!vm.projected.subpane_traces.is_empty());
    assert!(!vm.projected.hints.is_empty());
    assert!(!vm.projected.hedges.is_empty());
    assert_eq!(vm.projected.layer_pills.len(), 6);
    assert!(vm.projected.layer_pills.iter().all(|p| p.active));

    // Sub-pane sparkline bins stay cleanly inside 0..=100
    for tr in &vm.projected.subpane_traces {
        assert!(!tr.sparkline_bins.is_empty());
        assert!(tr.sparkline_bins.iter().all(|&b| b <= 100));
    }

    // Toggling off Signals hides signals & connectors while preserving counts metadata
    let now_visible = vm.toggle_layer(SceneLayerGroup::Signals);
    assert!(!now_visible);
    assert!(vm.projected.signals.is_empty());
    assert!(vm.projected.connectors.is_empty());
    assert!(vm.projected.layer_counts.signals > 0);
    assert!(!vm.projected.layer_pills[0].active);

    // Toggling off Stops & Hedges hides those layers cleanly
    assert!(!vm.toggle_layer(SceneLayerGroup::Stops));
    assert!(vm.projected.stops.is_empty());
    assert!(!vm.toggle_layer(SceneLayerGroup::Hedges));
    assert!(vm.projected.hedges.is_empty());
}

#[test]
fn supports_multi_strategy_and_multi_asset_presets_and_parameter_deltas() {
    let base = StrategyLoopConfig::default();
    let run1 = evaluate_offline_strategy_loop(&base, None);
    assert_eq!(run1.run_seq, 1);
    assert!(run1.delta_summary.is_none());
    assert_eq!(run1.stop_comparison.len(), 4);
    assert!(!run1.sweep_rows.is_empty());
    assert_eq!(run1.all_horizon_hedges.len(), 4);

    // Tweaking sl_buffer_atr down to 0.00 exposes tight stop-outs and computes delta
    let tight_cfg = StrategyLoopConfig {
        sl_buffer_atr: Decimal::ZERO,
        ..base.clone()
    };
    let run2 = evaluate_offline_strategy_loop(&tight_cfg, Some(&run1));
    assert_eq!(run2.run_seq, 2);
    let delta = run2.delta_summary.as_ref().expect("delta vs run1");
    assert!(
        delta.avg_r_delta != Decimal::ZERO || delta.stop_out_rate_pct_delta != Decimal::ZERO,
        "tweaking SL buffer must change KPI outcome: {delta:?}"
    );

    // Second distinct strategy `orb_15` on Equity (`NSE:RELIANCE-EQ`) and Commodity (`MCX:GOLD`)
    let orb_cfg = StrategyLoopConfig {
        strategy_id: "orb_15".to_string(),
        symbol: "NSE:RELIANCE-EQ".to_string(),
        asset_class: "fno_stock".to_string(),
        timeframe: "5m".to_string(),
        expiry_horizon: "monthly".to_string(),
        entry_trigger_mode: "auto".to_string(),
        sl_buffer_atr: Decimal::new(25, 2),
        horizon_bars: 5,
        target_r: Decimal::from(3),
    };
    let orb_vm = evaluate_offline_strategy_loop(&orb_cfg, None);
    assert_eq!(orb_vm.config.entry_trigger_mode, "orb_breakout");
    assert!(
        orb_vm
            .scene
            .bands
            .iter()
            .any(|b| b.label.as_deref() == Some("OR_LOW"))
    );
    assert!(orb_vm.hedge_card.structure.contains("ProtectiveCollar"));

    let gold_cfg = StrategyLoopConfig {
        strategy_id: "elephant_edge_v3".to_string(),
        symbol: "MCX:GOLD".to_string(),
        asset_class: "commodity".to_string(),
        timeframe: "1d".to_string(),
        expiry_horizon: "commodity_cycle".to_string(),
        entry_trigger_mode: "rejection_wick".to_string(),
        sl_buffer_atr: Decimal::new(50, 2),
        horizon_bars: 5,
        target_r: Decimal::from(3),
    };
    let gold_vm = evaluate_offline_strategy_loop(&gold_cfg, None);
    assert!(gold_vm.spot_price > Decimal::from(50_000));
    assert!(gold_vm.hedge_card.structure.contains("CalendarRoll"));
}

#[test]
fn ascii_formatters_render_penetration_histogram_and_report() {
    let vm = evaluate_offline_strategy_loop(&StrategyLoopConfig::default(), None);
    let hist_txt = render_penetration_histogram_ascii(&vm.penetration);
    assert!(hist_txt.contains("P50"));
    assert!(hist_txt.contains("P95"));
    assert!(hist_txt.contains("█"));

    let report = format_strategy_loop_cli_report(&vm, true, true);
    assert!(report.contains("elephant_edge_v3"));
    assert!(report.contains("NSE:NIFTY50-INDEX"));
    assert!(report.contains(OFFLINE_SEEDED_FIXTURE_SOURCE));
    assert!(report.contains("Stop-Hunt Buffer Benchmark"));
    assert!(report.contains("Parameter Sweep Leaderboard"));
    assert!(report.contains("Hedge Recommendation"));
}

#[test]
fn projects_pane_id_routing_and_pine_visual_primitives() {
    let candles = vec![
        LoopCandle {
            index: 0,
            timestamp: "t0".into(),
            open: Decimal::from(100),
            high: Decimal::from(105),
            low: Decimal::from(98),
            close: Decimal::from(104),
            volume: Decimal::from(1000),
        },
        LoopCandle {
            index: 1,
            timestamp: "t1".into(),
            open: Decimal::from(104),
            high: Decimal::from(108),
            low: Decimal::from(102),
            close: Decimal::from(107),
            volume: Decimal::from(1200),
        },
    ];

    let mut scene = OverlayScene::new("pine_test", "NSE:INFY", "5m");

    // Series named "RSI(14)" normally routes to subpane, but pane_id = "price" forces overlay.
    let mut rsi_overlay = ChartSeries::new(
        "RSI(14)",
        vec![
            ChartPoint::new(Decimal::ZERO, Decimal::from(101)),
            ChartPoint::new(Decimal::ONE, Decimal::from(106)),
        ],
    );
    rsi_overlay.pane_id = Some("price".to_string());
    rsi_overlay.style = Some(PlotStyle::Step);
    rsi_overlay.color = Some(ColorSpec::parse("accent").unwrap());
    scene.indicators.push(rsi_overlay);

    // Series named "EMA(20)" normally routes to overlay, but pane_id = "oscillator" forces subpane.
    let mut ema_sub = ChartSeries::new(
        "EMA(20)",
        vec![
            ChartPoint::new(Decimal::ZERO, Decimal::from(40)),
            ChartPoint::new(Decimal::ONE, Decimal::from(60)),
        ],
    );
    ema_sub.pane_id = Some("oscillator".to_string());
    ema_sub.style = Some(PlotStyle::Histogram);
    scene.indicators.push(ema_sub);

    let mut sig = SignalMarker::new(Decimal::from(104), 0, MarkerSide::Buy, MarkerKind::Breakout);
    sig.shape = Some(MarkerShape::Diamond);
    sig.location = Some(MarkerLocation::BelowBar);
    sig.text = Some("Breakout".to_string());
    sig.color = Some(ColorSpec::parse("#14C290").unwrap());
    scene.signals.push(sig);

    scene.bar_colors.push(BarColorOverride {
        bar_index: 1,
        body: Some(ColorSpec::parse("warning").unwrap()),
        wick: None,
        border: None,
        priority: 5,
    });
    scene.bg_spans.push(BackgroundSpan {
        x0: Decimal::ZERO,
        x1: Decimal::ONE,
        color: ColorSpec::parse("info").unwrap(),
        opacity: Decimal::new(2, 1),
    });
    scene.fills.push(SeriesFillSpec {
        upper_series: "RSI(14)".to_string(),
        lower_series: "EMA(20)".to_string(),
        color_up: ColorSpec::parse("bull").unwrap(),
        color_down: None,
        opacity: Decimal::new(1, 1),
    });
    scene.tables.push(HudTableSpec {
        position: TablePosition::TopLeft,
        rows: vec![HudTableRow {
            cells: vec![HudTableCell {
                text: "HUD".to_string(),
                color: Some(ColorSpec::parse("neutral").unwrap()),
                bg_color: None,
            }],
        }],
    });

    let projected = project_overlay_scene(&candles, &scene);
    assert_eq!(projected.overlay_traces.len(), 1);
    assert_eq!(projected.overlay_traces[0].name, "RSI(14)");
    assert_eq!(projected.overlay_traces[0].style, Some(PlotStyle::Step));
    assert_eq!(
        projected.overlay_traces[0].pane_id.as_deref(),
        Some("price")
    );

    assert_eq!(projected.subpane_traces.len(), 1);
    assert_eq!(projected.subpane_traces[0].name, "EMA(20)");
    assert_eq!(
        projected.subpane_traces[0].style,
        Some(PlotStyle::Histogram)
    );

    assert_eq!(projected.signals.len(), 1);
    assert_eq!(projected.signals[0].glyph, "◆");
    assert_eq!(projected.signals[0].label, "◆ Breakout");
    assert_eq!(
        projected.signals[0].color.as_ref().map(ColorSpec::as_str),
        Some("#14C290")
    );

    assert_eq!(projected.bar_colors.len(), 1);
    assert_eq!(projected.bg_spans.len(), 1);
    assert_eq!(projected.fills.len(), 1);
    assert_eq!(projected.tables.len(), 1);
}
