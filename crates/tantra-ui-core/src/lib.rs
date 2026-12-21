//! # व्यापार・face tantra-ui-core
//!
//! Presentational primitives for the Tantra workstation: pure layout and
//! rendering atoms/molecules, chart geometry (`charts`), static assets &
//! themes (`assets`), push-based client events (`client`), zero-I/O syntax
//! highlighting (`highlight`), screener/home/portfolio/paper/system/simulator
//! view-models, and strategy optimization / trade suggestion models.
//!
//! Contracts (migration-guide.md §1 and `tantra-ui/.agents/AGENTS.md`):
//! - **Presentational purity**: atoms and view-models describe layout/rendering
//!   intent without I/O or UI framework coupling.
//! - **WASM-safe**: zero-I/O, no `tokio`, compiles for `wasm32-unknown-unknown`.
//! - **Zero-floats**: prices, deltas, and ratios use `rust_decimal::Decimal`
//!   (re-exported through `tantra_core`).

pub mod algos;
pub mod assets;
pub mod atoms;
pub mod backtest;
pub mod charts;
pub mod client;
pub mod dossier;
pub mod ee;
pub mod highlight;
pub mod home;
pub mod paper;
pub mod portfolio;
pub mod scene_projector;
pub mod screener;
pub mod simulator;
pub mod strategy;
pub mod studio_ee;
pub mod system;

pub use algos::{AlgoManagerViewModel, AlgoRow, AlgoStatus};
pub use atoms::{
    Accent, Badge, BadgeTone, Delta, EquityPoint, MetricValue, Spacing, StatusPill, Tag, TextAlign,
    TrendDirection, TrendPill,
};
pub use backtest::{BacktestResultView, BacktestStatus, BacktestSummary};
pub use dossier::{
    CandidateRowViewModel, ConcentrationDeltaViewModel, DossierViewError, FanPointViewModel,
    OptionsSuitabilityViewModel, ResearchDossierViewModel, SipInstallmentRow,
    SipProjectionViewModel, VerificationSealViewModel, WeightBar, dossier_text_lines,
};
pub use ee::{
    EE_STOP_LABELS, StudioViewport, ee_level_report_rows, ee_seed_last_price, ee_seed_level_map,
    ee_seed_positions, ee_seed_signals, ee_signal_report_rows, studio_ee_bands, studio_ee_lines,
    studio_ee_marks, studio_ee_positions, studio_ee_regime, studio_ee_stops,
};
pub use home::{AccountSummary, MarketStatus, MarketStatusKind, WatchlistRow, WatchlistViewModel};
pub use paper::{
    PaperDepthRow, PaperFeature, PaperFill, PaperMode, PaperOrderKind, PaperOrderTicket,
    PaperPosition, PaperSide, PaperWorkingOrder, paper_depth, paper_fills, paper_order_ticket,
    paper_positions_equity, paper_working_orders,
};
pub use portfolio::{
    PortfolioHoldingRow, PortfolioPositionRow, PortfolioTotals, PortfolioViewModel,
};
pub use scene_projector::{
    CanvasCandleGlyph, CanvasGlyph, CanvasGlyphKind, CanvasRectBand, CanvasRightAxisTick,
    CanvasSegment, CanvasSeriesTrace, CanvasStrokeKind, CanvasTone, HedgeCardView, HedgeLegView,
    HintInspectorItem, LIVE_RUNTIME_API_SOURCE, LayerPillView, LoopCandle, LoopDeltaSummary,
    OFFLINE_SEEDED_FIXTURE_SOURCE, PenetrationBucketRow, PenetrationHistogramView,
    ProjectedSceneCanvas, StopPolicyTableRow, StrategyLoopConfig, StrategyLoopViewModel,
    SweepLeaderboardRow, build_layer_pills, build_penetration_histogram,
    evaluate_offline_strategy_loop, format_hedge_card_ascii, format_signed_r,
    format_stop_comparison_ascii, format_strategy_loop_cli_report, format_sweep_leaderboard_ascii,
    infer_asset_class, normalize_sparkline_bins, project_overlay_scene,
    render_penetration_histogram_ascii,
};
pub use screener::{
    ScreenerColumn, ScreenerFilterChip, ScreenerRowModel, ScreenerSort, ScreenerSortOrder,
    ScreenerViewModel,
};
pub use simulator::{EquityCurvePoint, SimulatorFeature, SimulatorPhase};
pub use strategy::{
    BacktestReport, BuiltinStrategySource, OptimizationResult, RiskSizing, StatutoryCharges,
    StrategyDescriptor, StrategyParameterSpec, StrategySource, StrategySourceError,
    StrategySourceKind, TradeBias, TradeRow, TradeSignal, TradeSuggestion,
    calculate_deflated_sharpe, calculate_max_drawdown, calculate_risk_sizing, calculate_sharpe,
    calculate_trade_charges,
};
pub use studio_ee::StudioEeFeature;
pub use system::{SubsystemState, SubsystemStatus, SystemFeature};
