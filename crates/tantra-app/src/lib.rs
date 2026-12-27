//! # व्यापार・face tantra-app
//!
//! The Tantra quantitative AI workstation and developer CLI (`tantra` binary)
//! implementing the full Quantcept command hierarchy:
//! - `tui`: interactive multi-tab Ratatui workstation (`tantra [message]`).
//! - `ask`: single-turn headless quantitative question answering.
//! - `chat`: interactive multi-turn terminal conversation.
//! - `strategy`: algorithmic strategy discovery, backtesting, hyperparameter tuning, and trade suggestions.
//! - `scan`: vectorized universe screener scanner.
//! - `jobs`: autonomous scheduled research jobs, cron evaluator, and approval gates.
//! - `verify`: static strategy verification for lookahead bias and data leakage.
//! - `memory`: semantic knowledge store, note indexing, and distillation.
//! - `plugin`: skills, plugin extensions, and marketplace.
//! - `skills`: financial skill suites and allowed tool sets.
//! - `mcp`: Model Context Protocol server connectors.
//! - `doctor`: environment diagnostic health check and auto-fix.
//! - `purge`: cache and temporary artifact purge.

pub mod args;
pub mod ask_acp;
pub mod backtest_gen;
pub mod block_render;
pub mod dossier;
pub mod egress;
pub mod elephant;
pub mod jobs_runtime;
pub mod market_bars;
pub mod market_feed;
pub mod memory_store;
pub mod paper;
pub mod runner;
pub mod scan;
pub mod strategy_bridge;
pub mod strategy_source_fs;
pub mod study_loop;
#[cfg(feature = "tui")]
pub mod tui;

pub use args::{
    ApprovalPolicyArg, AskArgs, ChatArgs, CliArgs, Command, DoctorArgs, DossierArgs, JobsArgs,
    LogLevel, MarketplaceArgs, McpArgs, MemoryArgs, MissedPolicy, OutputFormat, PaperArgs,
    PaperMode, PluginArgs, PurgeArgs, ScanArgs, SkillsArgs, StrategyArgs, StrategyRunArgs,
    StrategySubcommand, StrategySuggestArgs, StrategyTuneArgs, StudyLoopArgs, VerifyArgs,
    resolve_log_level,
};
pub use backtest_gen::{BacktestQuerySpec, handle_backtest_query, parse_backtest_query};
pub use egress::{blocking_http_client_builder, build_blocking_http_client, local_runtime_egress};
pub use elephant::run_elephant_report;
pub use jobs_runtime::{
    AddRequest, JobRunRecord, JobsRuntime, RunDisposition, RunReceipt, TickReport, boot_recover,
    mint_run_id, short_id,
};
pub use paper::{run_embedded_report, run_server_instructions};
pub use runner::{
    CliError, CommandOutcome, HomeError, ServeStateDirs, prepare_serve_state, resolve_provider,
    resolve_tantra_home, run, run_doctor_with_home, run_health_with_home, run_jobs_with_home,
    run_mcp, run_mcp_with_home, run_memory_with_home, run_plugin_with_home, run_purge_with_home,
    run_skills_with_home, run_tools, run_with_provider, serve_state_dirs, tantra_home_dir,
};
#[cfg(feature = "serve")]
pub use runner::{run_serve_with_home, serve_config_for};
pub use strategy_bridge::StrategyBridge;
pub use study_loop::{config_from_args, run_study_loop};
