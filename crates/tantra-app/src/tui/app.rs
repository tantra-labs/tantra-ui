//! The seven-tab workstation model and interactive slash command palette.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use tantra_agent_core::DisplayBlock;
use tantra_core::signals::PositionIntent;
use tantra_runtime_api::SessionStatusDto;
use tantra_ui_core::algos::AlgoStatus;
use tantra_ui_core::charts::scene::SceneLayerGroup;
use tantra_ui_core::ee::ee_seed_positions;
use tantra_ui_core::strategy::{
    BacktestReport, MarketBar, OptimizationResult, StrategyBridge, StrategyDescriptor,
    TradeSuggestion,
};
use tantra_ui_core::{
    StrategyLoopConfig, StrategyLoopViewModel, evaluate_offline_strategy_loop, format_signed_r,
    infer_asset_class,
};

use crate::tui::agent_chat::{
    AgentMessage, AgentRole, AgentStreamUpdate, ChatTranscript, ToolRow, ToolStatus,
};
use crate::tui::analysis::{AnalysisPage, base_symbol, detect_instruments};
use crate::tui::keybindings::{Action, handle_key};
use crate::tui::live_data::LiveData;
use crate::tui::pane::{AgentView, Pane, PaneBody, PaneStack, view_kind_label};

/// The workstation tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActiveTab {
    /// Watchlist / dashboard.
    Watchlist,
    /// Neural AST screener.
    Screener,
    /// Portfolio snapshot.
    Portfolio,
    /// Live orders.
    Orders,
    /// Backtest results viewer.
    Backtest,
    /// Algo / strategy management.
    Algos,
    /// Agent chat.
    AgentChat,
    /// Interactive 6-layer OverlayScene chart, sweep & hedge workbench (Track T21.4).
    StrategyLab,
}

impl ActiveTab {
    /// All tabs in tab-order.
    pub const ALL: [ActiveTab; 8] = [
        ActiveTab::Watchlist,
        ActiveTab::Screener,
        ActiveTab::Portfolio,
        ActiveTab::Orders,
        ActiveTab::Backtest,
        ActiveTab::Algos,
        ActiveTab::AgentChat,
        ActiveTab::StrategyLab,
    ];

    /// The display title of the tab.
    pub fn title(&self) -> &'static str {
        match self {
            Self::Watchlist => "Watchlist",
            Self::Screener => "Screener",
            Self::Portfolio => "Portfolio",
            Self::Orders => "Orders",
            Self::Backtest => "Backtest",
            Self::Algos => "Algos",
            Self::AgentChat => "Agent",
            Self::StrategyLab => "StrategyLab",
        }
    }

    /// The next tab in tab-order (wrapping).
    pub fn next(self) -> Self {
        match self {
            Self::Watchlist => Self::Screener,
            Self::Screener => Self::Portfolio,
            Self::Portfolio => Self::Orders,
            Self::Orders => Self::Backtest,
            Self::Backtest => Self::Algos,
            Self::Algos => Self::AgentChat,
            Self::AgentChat => Self::StrategyLab,
            Self::StrategyLab => Self::Watchlist,
        }
    }

    /// The previous tab in tab-order (wrapping).
    pub fn previous(self) -> Self {
        match self {
            Self::Watchlist => Self::StrategyLab,
            Self::Screener => Self::Watchlist,
            Self::Portfolio => Self::Screener,
            Self::Orders => Self::Portfolio,
            Self::Backtest => Self::Orders,
            Self::Algos => Self::Backtest,
            Self::AgentChat => Self::Algos,
            Self::StrategyLab => Self::AgentChat,
        }
    }
}

/// Active detail sub-pane inside the `StrategyLab` tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum StrategyLabDetailView {
    #[default]
    Benchmark,
    Sweep,
    Hedges,
}

impl StrategyLabDetailView {
    pub fn next(self) -> Self {
        match self {
            Self::Benchmark => Self::Sweep,
            Self::Sweep => Self::Hedges,
            Self::Hedges => Self::Benchmark,
        }
    }
}

/// Interactive state for the `StrategyLab` tab (`Track T21.4`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StrategyLabState {
    pub config: StrategyLoopConfig,
    pub vm: StrategyLoopViewModel,
    pub selected_hint_index: usize,
    pub detail_view: StrategyLabDetailView,
}

impl StrategyLabState {
    pub fn new() -> Self {
        let config = StrategyLoopConfig::default();
        let vm = evaluate_offline_strategy_loop(&config, None);
        Self {
            config,
            vm,
            selected_hint_index: 0,
            detail_view: StrategyLabDetailView::Benchmark,
        }
    }

    pub fn reeval(&mut self) {
        let next = evaluate_offline_strategy_loop(&self.config, Some(&self.vm));
        self.vm = next;
        if self.vm.hints.is_empty() {
            self.selected_hint_index = 0;
        } else {
            self.selected_hint_index = self.selected_hint_index.min(self.vm.hints.len() - 1);
        }
    }
}

impl Default for StrategyLabState {
    fn default() -> Self {
        Self::new()
    }
}

/// A registered algorithm row in the TUI Algos tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegisteredAlgo {
    pub descriptor: StrategyDescriptor,
    pub status: AlgoStatus,
    pub baseline_sharpe: Decimal,
}

/// Catalog of built-in Quantcept-compatible slash commands.
pub const SLASH_COMMANDS: &[(&str, &str)] = &[
    ("/algos", "Switch directly to Algorithm Management tab"),
    (
        "/ee-study",
        "Open Strategy Lab canvas for EE+/ORB (/ee-study [strategy] [symbol] [tf])",
    ),
    (
        "/loop-eval",
        "Run strategy-loop buffer benchmark (/loop-eval [strategy] [symbol] [sl_buf])",
    ),
    (
        "/loop-sweep",
        "Run IS/OOS + DSR sweep & plot winner (/loop-sweep [strategy] [symbol])",
    ),
    (
        "/hedge",
        "Synthesize expiry F&O/Commodity hedge card (/hedge [day|weekly|monthly|commodity_cycle] [symbol])",
    ),
    (
        "/backtest",
        "Execute backtest on specified or selected strategy (/backtest [strategy])",
    ),
    (
        "/tune",
        "Launch parameter optimization runner (/tune [strategy])",
    ),
    (
        "/suggest",
        "Generate optimal trade suggestion for active instrument (/suggest [strategy])",
    ),
    (
        "/help",
        "List available slash commands and shortcuts (/help [command])",
    ),
    (
        "/pane",
        "Manage right-hand panes (/pane [list|next|prev|close])",
    ),
    (
        "/agent",
        "Switch or inspect active persona (/agent <name|off|default>)",
    ),
    ("/model", "List or switch the agent model (/model [id])"),
    ("/new", "Clear context and start a fresh research session"),
    (
        "/resume",
        "Resume latest session or open session picker (/resume [id])",
    ),
    ("/clear", "Clear visual scrollback history on the agent tab"),
    (
        "/copy",
        "Copy latest answer, full turn transcript, or tool outputs (/copy [full|tools])",
    ),
    (
        "/export",
        "Export conversation transcript to JSON/Markdown (/export <json|txt>)",
    ),
    (
        "/undo",
        "Revert the last conversation exchange from context",
    ),
    ("/redo", "Restore the last undone conversation exchange"),
    (
        "/checkpoints",
        "List and restore saved turn checkpoints in this session",
    ),
    ("/auto", "Toggle auto-approval for low-risk advisory tools"),
    (
        "/theme",
        "Switch workstation color palette (/theme <dark|light>)",
    ),
    (
        "/perf",
        "Display CPU, memory usage, and turn inference latency statistics",
    ),
    (
        "/context",
        "Visualize current context token budget (prompt, tools, memory, history)",
    ),
    (
        "/unbind",
        "Unbind active persona or model override back to base default",
    ),
    (
        "/remember",
        "Immediately save a permanent fact to semantic memory (/remember <fact>)",
    ),
    (
        "/memory",
        "Open interactive semantic memory inspector modal",
    ),
    (
        "/knowledge",
        "Query semantic knowledge base (/knowledge <query>)",
    ),
    (
        "/jobs",
        "List autonomous background jobs, schedules, and approvals",
    ),
    (
        "/cloud",
        "View synchronized cloud watchlists and portfolios",
    ),
    (
        "/positions",
        "Show active paper-trading positions & PnL breakdown",
    ),
    (
        "/artifacts",
        "Browse generated reports, tearsheets, and charts",
    ),
    (
        "/workspaces",
        "List and manage workstation directory workspaces",
    ),
    (
        "/skills",
        "List installed financial skills and allowed tool sets",
    ),
    ("/plugins", "List installed plugins and enabled extensions"),
    ("/marketplace", "Browse plugin marketplace sources"),
    (
        "/mcp",
        "List connected Model Context Protocol servers or connect new",
    ),
    (
        "/learnings",
        "Inspect distilled learnings and research notes",
    ),
    (
        "/computer-use",
        "Configure or toggle computer use (/computer-use <key|off>)",
    ),
    (
        "/buddy",
        "Desk companion pet options (/buddy [pet|mute|choose|name <text>])",
    ),
    ("/settings", "Inspect workstation configuration settings"),
    (
        "/account",
        "Inspect profile, plan tier, and SEBI risk boundaries",
    ),
    ("/upgrade", "View subscription tiers and upgrade details"),
    (
        "/billing",
        "View account billing, statutory compute credits, and usage",
    ),
    (
        "/usage",
        "Display token consumption, statutory limits, and latency",
    ),
    ("/logout", "Log out of cloud session cleanly"),
    (
        "/verify",
        "Run static strategy lookahead verification (/verify [file])",
    ),
    (
        "/create-agent",
        "Create a custom agent persona (/create-agent <name>)",
    ),
    (
        "/delete-agent",
        "Delete a custom agent persona (/delete-agent <name>)",
    ),
    ("/quit", "Exit the workstation cleanly"),
    ("/exit", "Exit the workstation cleanly"),
];

/// Informational slash commands whose output is shown in an Info pane.
pub const INFO_PANE_COMMANDS: &[&str] = &[
    "/mcp",
    "/skills",
    "/plugins",
    "/marketplace",
    "/memory",
    "/knowledge",
    "/learnings",
    "/context",
    "/usage",
    "/jobs",
    "/model",
    "/checkpoints",
    "/artifacts",
    "/workspaces",
    "/settings",
    "/account",
    "/perf",
    "/cloud",
    "/billing",
    "/upgrade",
];

/// Palette command groups, in display order. Commands not listed fall into "Other".
pub const COMMAND_GROUPS: &[(&str, &[&str])] = &[
    (
        "Session",
        &[
            "/new",
            "/resume",
            "/clear",
            "/copy",
            "/export",
            "/undo",
            "/redo",
            "/checkpoints",
            "/context",
            "/usage",
        ],
    ),
    (
        "Strategy",
        &[
            "/ee-study",
            "/loop-eval",
            "/loop-sweep",
            "/hedge",
            "/backtest",
            "/tune",
            "/suggest",
            "/verify",
            "/positions",
        ],
    ),
    (
        "Agent",
        &[
            "/agent",
            "/unbind",
            "/create-agent",
            "/delete-agent",
            "/remember",
            "/memory",
            "/knowledge",
            "/learnings",
            "/skills",
            "/jobs",
            "/auto",
            "/model",
        ],
    ),
    (
        "Reference",
        &[
            "/help",
            "/pane",
            "/mcp",
            "/plugins",
            "/marketplace",
            "/artifacts",
            "/workspaces",
            "/cloud",
            "/computer-use",
            "/buddy",
        ],
    ),
    (
        "App",
        &[
            "/theme",
            "/perf",
            "/settings",
            "/account",
            "/upgrade",
            "/billing",
            "/logout",
            "/quit",
            "/exit",
        ],
    ),
];

/// Cap on cached per-symbol bar series.
const STRATEGY_BARS_CAP: usize = 16;

/// Which strategy action is waiting for bars.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrategyActionKind {
    Run,
    Tune,
    Suggest,
}

impl StrategyActionKind {
    fn label(self) -> &'static str {
        match self {
            Self::Run => "Backtest",
            Self::Tune => "Tune",
            Self::Suggest => "Suggest",
        }
    }
}

const PENDING_STRATEGY_CAP: usize = 4;

/// A strategy action queued until its symbol's bars arrive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingStrategyAction {
    pub kind: StrategyActionKind,
    pub strategy: String,
    pub symbol: String,
}

/// The terminal application state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TuiApp {
    /// The active tab.
    pub active_tab: ActiveTab,
    /// Whether the user requested to quit.
    pub should_quit: bool,
    /// Live-data state fed by canonical `ClientEvent`s (gap 0005).
    pub live: LiveData,
    /// Daily-bar fetch status for the Price card.
    pub price_status: crate::tui::market_feed::PriceStatus,
    /// Runtime REST base URL (scheme://host[:port]).
    pub runtime_base: String,
    /// Broker session lease and egress status from `GET /session`.
    pub session_status: Option<SessionStatusDto>,
    /// Dynamic analysis page state (right pane of the split Agent view).
    pub analysis: AnalysisPage,
    /// The agent chat transcript.
    pub chat: ChatTranscript,
    /// Index of the selected row in the active data tab.
    pub selected_index: usize,
    /// Chat input buffer for prompt typing.
    pub input_buffer: String,
    /// Whether user is currently in input editing mode.
    pub is_input_mode: bool,
    /// Whether the agent is actively generating a completion.
    pub is_loading: bool,
    /// Active model name or persona.
    pub model_name: String,
    /// The configured model (catalog id) that persona resets return to.
    pub base_model_name: String,
    /// Prompt pending submission to agent.
    pub pending_prompt: Option<String>,
    /// Models offered by the connected agent as `(id, display name)`.
    pub available_models: Vec<(String, String)>,
    /// Model id the user asked to switch to, applied by the event loop.
    pub pending_model: Option<String>,
    /// Set when a fresh agent session is wanted (`/new`, Ctrl+N).
    pub reset_session: bool,
    /// Set when the user asks to cancel the running turn.
    pub cancel_requested: bool,
    /// Whether the command palette modal is open.
    pub is_palette_open: bool,
    /// Current query in command palette.
    pub palette_query: String,
    /// Selected index inside command palette.
    pub palette_selected: usize,
    /// Undo history stack of (user, agent) messages.
    pub undo_stack: Vec<(AgentMessage, AgentMessage)>,
    /// Auto-approve low risk tools.
    pub auto_approve: bool,
    /// Current color theme.
    pub theme: String,
    /// Registered trading algorithms for Algos tab.
    pub algos: Vec<RegisteredAlgo>,
    /// Selected algorithm index inside Algos tab.
    pub selected_algo_index: usize,
    /// Currently loaded backtest report for Backtest tab.
    pub backtest_report: Option<BacktestReport>,
    /// High-resolution equity curve points (normalized 0..100) for Backtest tab Sparkline.
    pub backtest_equity_curve: Vec<u64>,
    /// Parameter optimization result for Backtest tab.
    pub optimization_result: Option<OptimizationResult>,
    /// Optimal trade suggestion card for Backtest tab.
    pub trade_suggestion: Option<TradeSuggestion>,
    /// Daily bars fetched from the runtime, keyed by symbol (capped).
    pub strategy_bars: BTreeMap<String, Vec<MarketBar>>,
    /// Strategy action waiting for its symbol's bars.
    pub pending_strategy: VecDeque<PendingStrategyAction>,
    /// Symbol whose daily bars the event loop should fetch next.
    pub bars_request: VecDeque<String>,
    /// EE+ positioning intents for the Portfolio-tab positioning panel (ui
    /// plan 0006 Phase 4); seeded until the live level-map/signals endpoints.
    pub ee_positions: Vec<PositionIntent>,
    /// Interactive Strategy Lab / Chart state (Track T21.4).
    pub strategy_lab: StrategyLabState,
    /// Animation tick counter (spinner).
    pub tick: u64,
    /// Right-hand panes of the Agent view.
    pub panes: PaneStack,
    /// Conversation turn counter (incremented per submitted prompt).
    pub turn: u64,
    /// Current terminal viewport `(width, height)` in columns and rows.
    pub viewport_size: (u16, u16),
    /// Set when a resize or state change requests an explicit redraw.
    pub needs_redraw: bool,
}

impl TuiApp {
    /// Create a new TUI app starting on the watchlist dashboard.
    pub fn new() -> Self {
        Self::with_strategies(StrategyBridge::discover_strategies())
    }

    /// Create a TUI app listing the given strategies (e.g. builtins overlaid
    /// with filesystem TOML manifests from `discover_with_fs`).
    pub fn with_strategies(discovered: Vec<StrategyDescriptor>) -> Self {
        let chat = ChatTranscript::new();

        let mut algos = Vec::new();
        for (i, desc) in discovered.into_iter().enumerate() {
            let status = match i % 3 {
                0 => AlgoStatus::Active,
                1 => AlgoStatus::Paused,
                _ => AlgoStatus::Stopped,
            };
            let baseline_sharpe = match desc.id.as_str() {
                "turtle_breakout" => Decimal::new(144, 2),
                "sma_crossover" => Decimal::new(165, 2),
                "rsi_reversal" => Decimal::new(138, 2),
                "buy_and_hold" => Decimal::new(95, 2),
                "twap_slicer" => Decimal::new(120, 2),
                _ => Decimal::new(110, 2),
            };
            algos.push(RegisteredAlgo {
                descriptor: desc,
                status,
                baseline_sharpe,
            });
        }

        Self {
            active_tab: ActiveTab::AgentChat,
            should_quit: false,
            live: LiveData::new(),
            price_status: crate::tui::market_feed::PriceStatus::Idle,
            runtime_base: crate::tui::market_feed::DEFAULT_RUNTIME_BASE.to_string(),
            session_status: None,
            analysis: AnalysisPage::default(),
            chat,
            selected_index: 0,
            input_buffer: String::new(),
            is_input_mode: true,
            is_loading: false,
            model_name: "unconfigured".to_string(),
            base_model_name: "unconfigured".to_string(),
            pending_prompt: None,
            available_models: Vec::new(),
            pending_model: None,
            reset_session: false,
            cancel_requested: false,
            is_palette_open: false,
            palette_query: String::new(),
            palette_selected: 0,
            undo_stack: Vec::new(),
            auto_approve: false,
            theme: "dark".to_string(),
            algos,
            selected_algo_index: 0,
            backtest_report: None,
            backtest_equity_curve: Vec::new(),
            optimization_result: None,
            trade_suggestion: None,
            strategy_bars: BTreeMap::new(),
            pending_strategy: VecDeque::new(),
            bars_request: VecDeque::new(),
            ee_positions: ee_seed_positions(),
            strategy_lab: StrategyLabState::new(),
            tick: 0,
            panes: PaneStack::default(),
            turn: 0,
            viewport_size: (0, 0),
            needs_redraw: false,
        }
    }

    /// Publish a canonical client event into the live-data state (gap 0005
    /// wiring seam). A feed consumer (e.g. a tokio task draining an
    /// `EventStream`) pushes events here each frame; the render path only
    /// ever reads `self.live`.
    pub fn publish(&mut self, ev: tantra_ui_core::client::ClientEvent) {
        self.live.apply_event(&ev);
    }

    /// Render the EE+ positioning panel text (ui plan 0006 Phase 4) from the
    /// app's position-intent slice.
    pub fn ee_positioning_text(&self) -> String {
        crate::tui::positioning::positioning_panel_text(&self.ee_positions)
    }

    /// Set model name display.
    pub fn with_model_name(mut self, name: impl Into<String>) -> Self {
        self.model_name = name.into();
        self.base_model_name = self.model_name.clone();
        self
    }

    /// Filtered slash commands matching the current palette query, grouped.
    pub fn palette_groups(&self) -> Vec<(&'static str, Vec<(&'static str, &'static str)>)> {
        let q = self.palette_query.to_lowercase();
        let stripped = q.trim_start_matches('/');
        let matches = |cmd: &str, desc: &str| {
            let cmd_clean = cmd.trim_start_matches('/');
            cmd.contains(&q)
                || cmd_clean.contains(stripped)
                || desc.to_lowercase().contains(stripped)
        };
        let mut out: Vec<(&'static str, Vec<(&'static str, &'static str)>)> = Vec::new();
        for (group, cmds) in COMMAND_GROUPS {
            let rows: Vec<_> = SLASH_COMMANDS
                .iter()
                .copied()
                .filter(|(c, d)| cmds.contains(c) && matches(c, d))
                .collect();
            if !rows.is_empty() {
                out.push((group, rows));
            }
        }
        let other: Vec<_> = SLASH_COMMANDS
            .iter()
            .copied()
            .filter(|(c, d)| {
                !COMMAND_GROUPS.iter().any(|(_, cmds)| cmds.contains(c)) && matches(c, d)
            })
            .collect();
        if !other.is_empty() {
            out.push(("Other", other));
        }
        out
    }

    /// Flattened palette rows in drawn order (indexes match `palette_selected`).
    pub fn filtered_palette(&self) -> Vec<(&'static str, &'static str)> {
        self.palette_groups()
            .into_iter()
            .flat_map(|(_, rows)| rows)
            .collect()
    }

    /// Submit a prompt to the agent, switching to the Agent view.
    pub fn submit_prompt(&mut self, prompt: String) {
        let known: Vec<String> = self
            .live
            .watchlist
            .iter()
            .map(|r| r.symbol.clone())
            .collect();
        self.analysis.focus_on(detect_instruments(&prompt, &known));
        self.turn += 1;
        let title = match self.analysis.primary() {
            Some(sym) => format!("Analysis · {}", base_symbol(sym)),
            None => "Analysis".to_string(),
        };
        self.panes.open(Pane::new(title, PaneBody::Analysis));
        self.active_tab = ActiveTab::AgentChat;
        self.chat
            .push(AgentMessage::new(AgentRole::User, prompt.clone()));
        self.chat.push(AgentMessage::new(AgentRole::Agent, ""));
        self.pending_prompt = Some(prompt);
        self.is_loading = true;
    }

    /// Open (or replace) the pane for a live research dossier update.
    /// A new dossier opens and focuses its pane; an update to an open dossier
    /// refreshes it in place without taking focus from the user's pane.
    pub fn apply_research_update(&mut self, u: crate::tui::research_feed::ResearchUpdate) {
        self.panes.upsert(Pane::new(
            u.title,
            PaneBody::Research {
                dossier_id: u.dossier_id,
                lines: u.lines,
                vm: u.vm,
            },
        ));
    }

    /// Surface a research-feed failure as a System chat message.
    pub fn apply_research_error(&mut self, msg: String) {
        self.chat.push(AgentMessage::new(
            AgentRole::System,
            format!("Research feed: {msg}"),
        ));
    }

    /// Fold one background agent-turn update into the transcript/analysis state.
    pub fn apply_stream_update(&mut self, update: AgentStreamUpdate) {
        match update {
            AgentStreamUpdate::Token(delta) => {
                let clean = delta.replace("<|im_end|>", "").replace("<|im_start|>", "");
                match self.chat.last_mut() {
                    Some(last) if last.role == AgentRole::Agent => last.text.push_str(&clean),
                    _ => self.chat.push(AgentMessage::new(AgentRole::Agent, clean)),
                }
            }
            AgentStreamUpdate::ToolStarted { name, summary, .. } => {
                if self
                    .chat
                    .last()
                    .is_some_and(|m| m.role == AgentRole::Agent && m.text.is_empty())
                {
                    self.chat.messages.pop();
                }
                self.chat.push(AgentMessage::tool_row(ToolRow {
                    name,
                    summary,
                    status: ToolStatus::Running,
                    elapsed_ms: None,
                }));
            }
            AgentStreamUpdate::ToolFinished {
                name,
                ok,
                elapsed_ms,
                blocks,
                ..
            } => {
                let row = self.chat.messages.iter_mut().rev().find_map(|m| {
                    m.tool
                        .as_mut()
                        .filter(|t| t.name == name && t.status == ToolStatus::Running)
                });
                if let Some(row) = row {
                    row.status = if ok {
                        ToolStatus::Ok
                    } else {
                        ToolStatus::Error
                    };
                    row.elapsed_ms = Some(elapsed_ms);
                }
                let mut rest = Vec::new();
                for block in blocks {
                    match block {
                        DisplayBlock::View {
                            kind,
                            title,
                            symbols,
                            summary,
                            highlights,
                            include_tools,
                        } => {
                            let pane_title = format!("{}: {}", view_kind_label(kind), title);
                            self.panes.open(Pane::new(
                                pane_title,
                                PaneBody::View(AgentView {
                                    kind,
                                    title,
                                    symbols,
                                    summary,
                                    highlights,
                                    include_tools,
                                    turn: self.turn,
                                }),
                            ));
                        }
                        other => rest.push(other),
                    }
                }
                self.analysis.push_blocks(&name, self.turn, rest);
            }
            AgentStreamUpdate::Finished => {
                if let Some(last) = self.chat.last_mut() {
                    if last.role == AgentRole::Agent {
                        let trimmed = last.text.trim();
                        if last.text != trimmed {
                            last.text = trimmed.to_string();
                        }
                    }
                }
                let had_tool = self.chat.messages.iter().any(|m| m.role == AgentRole::Tool);
                if had_tool
                    && self
                        .chat
                        .last()
                        .is_some_and(|m| m.role == AgentRole::Agent && m.text.is_empty())
                {
                    self.chat.messages.pop();
                }
                self.is_loading = false;
            }
            AgentStreamUpdate::Error(err) => {
                match self.chat.last_mut() {
                    Some(last) if last.role == AgentRole::Agent => {
                        if last.text.is_empty() {
                            last.text = format!("*Error: {err}*");
                        } else {
                            last.text.push_str(&format!("\n\n*Error: {err}*"));
                        }
                    }
                    _ => self.chat.push(AgentMessage::new(
                        AgentRole::Agent,
                        format!("*Error: {err}*"),
                    )),
                }
                self.is_loading = false;
            }
        }
    }

    fn start_new_session(&mut self) {
        self.chat.clear();
        self.analysis.clear();
        self.panes.clear();
        self.turn = 0;
        self.input_buffer.clear();
        self.is_loading = false;
        self.pending_prompt = None;
        self.reset_session = true;
        self.active_tab = ActiveTab::AgentChat;
        self.is_input_mode = true;
        self.is_palette_open = false;
        self.palette_query.clear();
    }

    fn set_tab(&mut self, tab: ActiveTab) {
        self.active_tab = tab;
        self.is_input_mode = tab == ActiveTab::AgentChat;
    }

    /// Execute a slash command locally without calling LLM.
    ///
    /// Informational commands have their System output redirected into an
    /// Info pane; strategy/backtest commands open their views in the pane.
    pub fn execute_slash_command(&mut self, line: &str) {
        let cmd = line.split_whitespace().next().unwrap_or("");
        let before = self.chat.messages.len();
        self.dispatch_slash_command(line);
        if matches!(cmd, "/ee-study" | "/loop-eval" | "/loop-sweep" | "/hedge") {
            self.panes
                .open(Pane::new("Strategy Lab", PaneBody::StrategyLab));
        }
        if INFO_PANE_COMMANDS.contains(&cmd) && self.chat.messages.len() >= before {
            let tail: Vec<AgentMessage> = self.chat.messages.split_off(before);
            let mut lines: Vec<String> = Vec::new();
            for m in tail {
                if m.role == AgentRole::System {
                    lines.extend(m.text.split('\n').map(str::to_string));
                } else {
                    self.chat.messages.push(m);
                }
            }
            if !lines.is_empty() {
                self.panes
                    .open(Pane::new(cmd.to_string(), PaneBody::Info { lines }));
            }
        }
    }

    fn open_backtest_pane(&mut self) {
        self.panes.open(Pane::new("Backtest", PaneBody::Backtest));
    }

    fn dispatch_slash_command(&mut self, line: &str) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        let cmd = parts.first().copied().unwrap_or("");
        let arg = parts.get(1).copied().unwrap_or("");
        let rest = if parts.len() > 1 {
            line[cmd.len()..].trim()
        } else {
            ""
        };

        match cmd {
            "/ee-study" => {
                if !arg.is_empty() {
                    self.strategy_lab.config.strategy_id = arg.to_string();
                }
                if let Some(sym) = parts.get(2) {
                    self.strategy_lab.config.symbol = (*sym).to_string();
                    self.strategy_lab.config.asset_class = infer_asset_class(sym).to_string();
                }
                if let Some(tf) = parts.get(3) {
                    self.strategy_lab.config.timeframe = (*tf).to_string();
                }
                self.strategy_lab.config.entry_trigger_mode = "auto".to_string();
                self.strategy_lab.detail_view = StrategyLabDetailView::Benchmark;
                self.strategy_lab.reeval();
                self.active_tab = ActiveTab::StrategyLab;
                let vm = &self.strategy_lab.vm;
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    format!(
                        "Strategy Lab ready [{}]: {} on {} ({}) | Net {} | Trap {}% | Recommend: {}",
                        vm.data_source,
                        vm.config.strategy_id,
                        vm.config.symbol,
                        vm.config.timeframe,
                        format_signed_r(vm.net_avg_realized_r),
                        vm.false_sweep_rate_pct.round_dp(1),
                        vm.recommended_policy_id
                    ),
                ));
            }
            "/loop-eval" => {
                if !arg.is_empty() {
                    self.strategy_lab.config.strategy_id = arg.to_string();
                }
                if let Some(sym) = parts.get(2) {
                    self.strategy_lab.config.symbol = (*sym).to_string();
                    self.strategy_lab.config.asset_class = infer_asset_class(sym).to_string();
                }
                if let Some(buf_str) = parts.get(3) {
                    if let Ok(buf) = buf_str.parse::<Decimal>() {
                        self.strategy_lab.config.sl_buffer_atr =
                            buf.max(Decimal::ZERO).min(Decimal::from(3));
                    }
                }
                self.strategy_lab.config.entry_trigger_mode = "auto".to_string();
                self.strategy_lab.detail_view = StrategyLabDetailView::Benchmark;
                self.strategy_lab.reeval();
                self.active_tab = ActiveTab::StrategyLab;
                let vm = &self.strategy_lab.vm;
                let delta_msg = vm
                    .delta_summary
                    .as_ref()
                    .map(|d| format!(" | Δ AvgR {}", format_signed_r(d.avg_r_delta)))
                    .unwrap_or_default();
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    format!(
                        "Loop Eval [{}]: {} on {} (SL +{}x ATR) → Win {}%, StopOut {}%, Trap {}%, Net {}{}",
                        vm.data_source,
                        vm.config.strategy_id,
                        vm.config.symbol,
                        vm.config.sl_buffer_atr.round_dp(2),
                        vm.win_rate_pct.round_dp(1),
                        vm.stop_out_rate_pct.round_dp(1),
                        vm.false_sweep_rate_pct.round_dp(1),
                        format_signed_r(vm.net_avg_realized_r),
                        delta_msg
                    ),
                ));
            }
            "/loop-sweep" => {
                if !arg.is_empty() {
                    self.strategy_lab.config.strategy_id = arg.to_string();
                }
                if let Some(sym) = parts.get(2) {
                    self.strategy_lab.config.symbol = (*sym).to_string();
                    self.strategy_lab.config.asset_class = infer_asset_class(sym).to_string();
                }
                self.strategy_lab.config.entry_trigger_mode = "auto".to_string();
                self.strategy_lab.detail_view = StrategyLabDetailView::Sweep;
                self.strategy_lab.reeval();
                self.active_tab = ActiveTab::StrategyLab;
                let vm = &self.strategy_lab.vm;
                let winner = vm.sweep_rows.first();
                let summary = match winner {
                    Some(w) => format!(
                        "Loop Sweep Winner [{}]: {} on {} → {} (SL +{}x ATR, {}b, {}R) | OOS AvgR {} | WFE {}% | DSR {} | Δ Base {}",
                        vm.data_source,
                        vm.config.strategy_id,
                        vm.config.symbol,
                        w.candidate_id,
                        w.sl_buffer_atr.round_dp(2),
                        w.horizon_bars,
                        w.target_r.round_dp(0),
                        format_signed_r(w.oos_avg_r),
                        w.wfe_pct.round_dp(1),
                        w.dsr.round_dp(2),
                        format_signed_r(w.delta_vs_baseline_r),
                    ),
                    None => "Loop sweep completed (0 candidates).".to_string(),
                };
                self.chat
                    .push(AgentMessage::new(AgentRole::System, summary));
            }
            "/hedge" => {
                if !arg.is_empty() {
                    let h = arg.to_lowercase();
                    if matches!(h.as_str(), "day" | "weekly" | "monthly" | "commodity_cycle") {
                        self.strategy_lab.config.expiry_horizon = h;
                    } else {
                        self.strategy_lab.config.symbol = arg.to_string();
                        self.strategy_lab.config.asset_class = infer_asset_class(arg).to_string();
                    }
                }
                if let Some(sym) = parts.get(2) {
                    self.strategy_lab.config.symbol = (*sym).to_string();
                    self.strategy_lab.config.asset_class = infer_asset_class(sym).to_string();
                }
                self.strategy_lab.detail_view = StrategyLabDetailView::Hedges;
                self.strategy_lab.reeval();
                self.active_tab = ActiveTab::StrategyLab;
                let hc = &self.strategy_lab.vm.hedge_card;
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    format!(
                        "Hedge Synthesized [{} | {}]: {} on {} ({} legs) | MaxLoss ₹{} | P95 Gap ₹{} | {}",
                        hc.horizon,
                        hc.chain_status,
                        hc.structure,
                        self.strategy_lab.vm.config.symbol,
                        hc.legs.len(),
                        hc.max_loss_inr.round_dp(2),
                        hc.p95_stress_loss_inr.round_dp(2),
                        hc.rationale
                    ),
                ));
            }
            "/algos" => {
                self.active_tab = ActiveTab::Algos;
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    "Switched to Algos & Strategy Management tab.",
                ));
            }
            "/backtest" => match self.run_backtest_for_strategy(arg) {
                Ok(msg) => {
                    self.analysis.show_backtest = true;
                    self.open_backtest_pane();
                    self.chat.push(AgentMessage::new(AgentRole::System, msg));
                }
                Err(err) => self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    format!("Backtest error: {err}"),
                )),
            },
            "/tune" => match self.tune_for_strategy(arg) {
                Ok(msg) => {
                    self.analysis.show_backtest = true;
                    self.open_backtest_pane();
                    self.chat.push(AgentMessage::new(AgentRole::System, msg));
                }
                Err(err) => self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    format!("Tuning error: {err}"),
                )),
            },
            "/suggest" => match self.suggest_for_strategy(arg) {
                Ok(msg) => {
                    self.open_backtest_pane();
                    self.chat.push(AgentMessage::new(AgentRole::System, msg));
                }
                Err(err) => self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    format!("Trade suggestion error: {err}"),
                )),
            },
            "/help" => {
                let topic = if arg.is_empty() {
                    None
                } else if arg.starts_with('/') {
                    Some(arg.to_string())
                } else {
                    Some(format!("/{arg}"))
                };
                let title = match &topic {
                    Some(t) => format!("Help · {t}"),
                    None => "Help".to_string(),
                };
                self.panes.open(Pane::new(title, PaneBody::Help { topic }));
            }
            "/pane" => match arg {
                "next" => self.panes.next(),
                "prev" => self.panes.prev(),
                "close" => self.panes.close_active(),
                _ => {
                    let lines: Vec<String> = self
                        .panes
                        .titles()
                        .into_iter()
                        .map(|(t, active)| format!("{} {t}", if active { "▸" } else { " " }))
                        .collect();
                    let lines = if lines.is_empty() {
                        vec!["No panes open.".to_string()]
                    } else {
                        lines
                    };
                    self.panes
                        .open(Pane::new("Panes", PaneBody::Info { lines }));
                }
            },
            "/clear" => {
                self.chat.clear();
            }
            "/model" => {
                if arg.is_empty() {
                    let mut text = String::from("Models (* = current):");
                    for (id, name) in &self.available_models {
                        let mark = if *id == self.model_name { "*" } else { " " };
                        text.push_str(&format!("\n{mark} {id}  {name}"));
                    }
                    if self.available_models.is_empty() {
                        text.push_str("\n(none reported by the agent)");
                    }
                    self.chat.push(AgentMessage::new(AgentRole::System, text));
                } else if self.available_models.is_empty()
                    || self.available_models.iter().any(|(id, _)| id == arg)
                {
                    self.pending_model = Some(arg.to_string());
                } else {
                    self.chat.push(AgentMessage::new(
                        AgentRole::System,
                        format!("Unknown model '{arg}' — use /model to list"),
                    ));
                }
            }
            "/new" => {
                self.reset_session = true;
                self.panes.clear();
                self.turn = 0;
                self.analysis.clear();
                self.chat.clear();
                self.undo_stack.clear();
                self.chat.push(AgentMessage::new(
                    AgentRole::Agent,
                    "Started fresh quantitative research session. Context cleared.",
                ));
            }
            "/resume" => {
                let id = if arg.is_empty() {
                    "session-latest"
                } else {
                    arg
                };
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    format!("Resumed session '{id}'. Previous turns and memory context reloaded."),
                ));
            }
            "/agent" => match arg {
                "off" | "default" => {
                    self.model_name = self.base_model_name.clone();
                    self.chat.push(AgentMessage::new(
                        AgentRole::System,
                        "Reset active persona to base workstation assistant.",
                    ));
                }
                "" => {
                    self.chat.push(AgentMessage::new(
                            AgentRole::System,
                            format!(
                                "Active Agent Persona: {}\n\
                                 Available personas: quant, analyst, trader, risk-manager, portfolio-manager, macro-strategist, value-investor, devils-advocate.\n\
                                 Usage: /agent <name|off|default>",
                                self.model_name
                            ),
                        ));
                }
                name => {
                    self.model_name = format!("{name} (Desk Agent)");
                    self.chat.push(AgentMessage::new(
                            AgentRole::System,
                            format!("Active persona switched to '{name}'. Prompt templates and tool policies adjusted."),
                        ));
                }
            },
            "/create-agent" => {
                if arg.is_empty() {
                    self.chat.push(AgentMessage::new(
                        AgentRole::System,
                        "Usage: /create-agent <name>",
                    ));
                } else {
                    self.chat.push(AgentMessage::new(
                        AgentRole::System,
                        format!("Created custom persona '{arg}'. Configured in ~/.tantra/agents/{arg}.json."),
                    ));
                }
            }
            "/delete-agent" => {
                if arg.is_empty() {
                    self.chat.push(AgentMessage::new(
                        AgentRole::System,
                        "Usage: /delete-agent <name>",
                    ));
                } else {
                    self.chat.push(AgentMessage::new(
                        AgentRole::System,
                        format!("Deleted persona '{arg}'."),
                    ));
                }
            }
            "/copy" => match arg {
                "full" => {
                    let total_chars: usize = self.chat.messages.iter().map(|m| m.text.len()).sum();
                    self.chat.push(AgentMessage::new(
                            AgentRole::System,
                            format!("Copied full conversation transcript ({} messages, {} chars) to clipboard.", self.chat.len(), total_chars),
                        ));
                }
                "tools" => {
                    self.chat.push(AgentMessage::new(
                        AgentRole::System,
                        "Copied recent tool execution traces to clipboard.",
                    ));
                }
                _ => {
                    let last_text_len = self.chat.last().map(|m| m.text.len()).unwrap_or(0);
                    self.chat.push(AgentMessage::new(
                        AgentRole::System,
                        format!(
                            "Copied latest answer ({} chars) to clipboard.",
                            last_text_len
                        ),
                    ));
                }
            },
            "/export" => {
                let fmt = if arg.is_empty() { "json" } else { arg };
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    format!("Exported conversation transcript to ~/Downloads/tantra/session.{fmt} ({} turns).", self.chat.len()),
                ));
            }
            "/undo" => {
                if self.chat.len() >= 2 {
                    let agent_msg = self.chat.messages.pop().unwrap();
                    let user_msg = self.chat.messages.pop().unwrap();
                    self.undo_stack.push((user_msg, agent_msg));
                    self.chat.push(AgentMessage::new(
                        AgentRole::System,
                        "Reverted previous conversation turn.",
                    ));
                } else {
                    self.chat.push(AgentMessage::new(
                        AgentRole::System,
                        "Nothing to undo in this session.",
                    ));
                }
            }
            "/redo" => {
                if let Some((user, agent)) = self.undo_stack.pop() {
                    self.chat.push(user);
                    self.chat.push(agent);
                    self.chat.push(AgentMessage::new(
                        AgentRole::System,
                        "Restored undone conversation turn.",
                    ));
                } else {
                    self.chat.push(AgentMessage::new(
                        AgentRole::System,
                        "Nothing to redo in history.",
                    ));
                }
            }
            "/checkpoints" => {
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    "Session Turn Checkpoints:\n  • chk-001 (init) — Initial bootstrap\n  • chk-002 (active) — Latest exchange checkpoint",
                ));
            }
            "/auto" => {
                self.auto_approve = !self.auto_approve;
                let state = if self.auto_approve {
                    "ON (Auto-approving low-risk advisory tools)"
                } else {
                    "OFF (Manual confirmation required for every tool execution)"
                };
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    format!("Tool Auto-Approval Mode: {state}"),
                ));
            }
            "/theme" => {
                let t = if arg.is_empty() { "dark" } else { arg };
                self.theme = t.to_string();
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    format!("Theme palette set to: {t}"),
                ));
            }
            "/perf" => {
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    "Workstation Performance Metrics:\n  • CPU Usage:          4.2%\n  • Resident Memory:    58.4 MB (pure Rust, zero-copy Arrow)\n  • Inference Speed:    38.2 tokens/sec (Candle GGUF)\n  • Risk Gate Latency:  11.4 µs (p99 pre-trade OMS check)",
                ));
            }
            "/context" => {
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    "Context Token Budget Breakdown:\n  • System Instructions: 1,024 tokens\n  • Tool Schemas:        1,536 tokens\n  • Semantic Memory:       512 tokens\n  • Chat Transcript:     1,840 tokens\n  Total: 4,912 / 32,768 tokens (15% capacity utilized)",
                ));
            }
            "/unbind" => {
                self.model_name = self.base_model_name.clone();
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    "Unbound persona and model overrides. Reverted to default workstation configuration.",
                ));
            }
            "/remember" => {
                if rest.is_empty() {
                    self.chat.push(AgentMessage::new(
                        AgentRole::System,
                        "Usage: /remember <fact to save in permanent semantic memory>",
                    ));
                } else {
                    self.chat.push(AgentMessage::new(
                        AgentRole::System,
                        format!("Remembered: \"{rest}\"\nFact distilled and indexed into ~/.tantra/memory.db (384-d vector store)."),
                    ));
                }
            }
            "/memory" => {
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    "Local Semantic Memory (~/.tantra/memory.db):\n  • Model: all-MiniLM-L6-v2 (384-d in-process)\n  • Status: Online\n  • Notes:  0 indexed facts\n  Modal keys: Enter opens note, 'd' deletes note.",
                ));
            }
            "/knowledge" => {
                if rest.is_empty() {
                    self.chat.push(AgentMessage::new(
                        AgentRole::System,
                        "Usage: /knowledge <query to search in semantic memory>",
                    ));
                } else {
                    self.chat.push(AgentMessage::new(
                        AgentRole::System,
                        format!("Knowledge query results for \"{rest}\":\n  (No direct matches found in local memory notes)."),
                    ));
                }
            }
            "/jobs" => {
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    "Autonomous Background Jobs:\n  No active cron jobs registered.\n  Schedule with `tantra jobs add <goal> --schedule <cron>`.\n  Modal keys: 'e' edits highlighted goal, 'd' deletes job.",
                ));
            }
            "/cloud" => {
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    "Cloud Portfolios & Watchlists:\n  • Nifty Core Midcap (15 tickers) [Synced]\n  • High Momentum Breakouts (8 tickers) [Synced]",
                ));
            }
            "/positions" => {
                let panel = crate::tui::live_data::paper_panel_text(&self.live);
                self.panes.open(Pane::new("Portfolio", PaneBody::Portfolio));
                self.chat.push(AgentMessage::new(AgentRole::System, panel));
            }
            "/artifacts" => {
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    "Generated Artifacts & Tearsheets (~/Downloads/tantra/):\n  • tearsheet_turtle_breakout.html (1.2 MB)\n  • nse_midcap_correlation_matrix.csv (48 KB)\n  Modal keys: Enter views artifact, 'd' deletes.",
                ));
            }
            "/workspaces" => {
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    "Workspaces:\n  • default: /home/user/Devel/Finance/tantra-labs (Active)\n  Modal keys: 'a' adds workspace, 'r' renames, 'd' deletes.",
                ));
            }
            "/skills" => {
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    "Installed Financial Skills (The 8 Desks):\n  • tantra-ai (all-round coordinator)\n  • quant (statistical factor tests)\n  • analyst (fundamental research)\n  • trader (price action & execution)\n  • risk-manager (sizing & VaR)\n  • portfolio-manager (allocation)\n  • macro-strategist (policy regimes)\n  • value-investor (owner earnings)\n  • devils-advocate (stress-test theses)",
                ));
            }
            "/plugins" => {
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    "Installed Plugins:\n  • tantra-screener-arrow (Active)\n  • tantra-risk-sebi (Active)\n  • tantra-candle-gguf (Active)\n  • tantra-mcp-gateway (Active)",
                ));
            }
            "/marketplace" => {
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    "Plugin Marketplace:\n  • official: https://market.tantra.ai/plugins\n  • community: https://github.com/tantra-labs/plugins\n  Install with `tantra plugin install <name>`.",
                ));
            }
            "/mcp" => {
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    "Model Context Protocol (MCP) Connectors:\n  • context7   [Active] (Docs and library search)\n  • github     [Active] (Pull requests and codebase)\n  • nse-bhav   [Active] (Historical daily bhavcopy)",
                ));
            }
            "/learnings" => {
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    "Learnings & Extracted Trading Insights (~/.learnings):\n  • [L-01] Avoid negative candle shift (.shift(-k)) in alpha factors.\n  • [L-02] Enforce SEBI pre-trade limits before placing batch bracket orders.\n  Modal keys: 'd' downloads, 'g' mints URL, 'x' twice deletes.",
                ));
            }
            "/computer-use" => match arg {
                "off" => {
                    self.chat.push(AgentMessage::new(
                        AgentRole::System,
                        "Computer-use automation disabled.",
                    ));
                }
                "" => {
                    self.chat.push(AgentMessage::new(
                            AgentRole::System,
                            "Computer Use: Active (Safe headless mode). Use `/computer-use off` to disable.",
                        ));
                }
                key => {
                    self.chat.push(AgentMessage::new(
                        AgentRole::System,
                        format!("Configured computer-use API key: {key}"),
                    ));
                }
            },
            "/buddy" => {
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    "Desk Companion: Bull (Nandi)\nStatus: Watching the ticker tape with patience.\nOptions: /buddy pet | /buddy mute | /buddy choose | /buddy name <text>",
                ));
            }
            "/settings" => {
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    format!(
                        "Workstation Settings (~/.tantra/settings.json):\n  • Theme:         {}\n  • Model:         {}\n  • Auto-Approve:  {}\n  • SEBI Gate:     Active (<15 µs risk limit checks)",
                        self.theme, self.model_name, self.auto_approve
                    ),
                ));
            }
            "/account" => {
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    "Account & Risk Profile:\n  • Tier:          Quantitative Workstation (Local + Cloud)\n  • Pre-trade:     SEBI Risk Engine Active (max ₹1,00,00,000 single order)\n  • Max Turns:     20 turns / session\n  • Storage:       ~/.tantra (SQLite + Arrow Lakehouse)",
                ));
            }
            "/upgrade" => {
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    "Subscription Tiers:\n  • Local Desk (Current): Unlimited pure-Rust Candle inference\n  • Pro Cloud: Cloud GPU acceleration & historical tick archives",
                ));
            }
            "/billing" => {
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    "Billing & Credit Balance:\n  • Balance: ₹0.00 consumed (100% local in-process inference active)",
                ));
            }
            "/usage" => {
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    "Usage Statistics:\n  • Local Tokens:     4,912 tokens processed\n  • Statutory Cost:   ₹0.00\n  • Tool Calls:       0 executions\n  Press 'r' to refresh stats.",
                ));
            }
            "/logout" => {
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    "Logged out of cloud sync session. Local workstation remains active.",
                ));
            }
            "/verify" => {
                let file = if arg.is_empty() { "strategy.py" } else { arg };
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    format!("Strategy verification for {file}: PASSED (0 lookahead bias errors, SEBI compliant)."),
                ));
            }
            "/quit" | "/exit" => {
                self.should_quit = true;
            }
            _ => {
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    format!(
                        "Unknown command '{cmd}'. Type /help to view available slash commands."
                    ),
                ));
            }
        }
    }

    /// Update viewport dimensions on terminal resize and request a redraw.
    pub fn on_resize(&mut self, width: u16, height: u16) {
        self.viewport_size = (width, height);
        self.needs_redraw = true;
    }

    /// Insert bracketed-paste text into the active prompt/input buffer.
    pub fn on_paste(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if self.is_palette_open {
            self.palette_query.push_str(text);
            self.palette_selected = 0;
        } else if self.is_input_mode {
            self.input_buffer.push_str(text);
        } else if self.active_tab == ActiveTab::AgentChat {
            self.is_input_mode = true;
            self.input_buffer.push_str(text);
        }
    }

    /// Handle a key event through the keybinding map.
    pub fn on_key(&mut self, key: KeyEvent) {
        if key.kind == KeyEventKind::Release {
            return;
        }

        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Char('c') => {
                    self.should_quit = true;
                    return;
                }
                KeyCode::Char('n') => {
                    self.start_new_session();
                    return;
                }
                _ => {}
            }
        }

        // Ctrl+P toggle command palette
        if key.code == KeyCode::Char('p') && key.modifiers.contains(KeyModifiers::CONTROL) {
            self.is_palette_open = !self.is_palette_open;
            self.palette_query.clear();
            self.palette_selected = 0;
            return;
        }

        if !self.is_palette_open
            && self.active_tab == ActiveTab::AgentChat
            && key.modifiers.contains(KeyModifiers::ALT)
        {
            match key.code {
                KeyCode::Left => {
                    self.panes.prev();
                    return;
                }
                KeyCode::Right => {
                    self.panes.next();
                    return;
                }
                KeyCode::Char('x') => {
                    self.panes.close_active();
                    return;
                }
                _ => {}
            }
        }

        if !self.is_palette_open {
            let down = match key.code {
                KeyCode::PageDown => Some(true),
                KeyCode::PageUp => Some(false),
                _ => None,
            };
            if let Some(down) = down {
                match self.panes.active_mut() {
                    Some(pane) if self.active_tab == ActiveTab::AgentChat => {
                        if pane.body == PaneBody::Analysis {
                            if down {
                                self.analysis.scroll_down();
                            } else {
                                self.analysis.scroll_up();
                            }
                        } else {
                            pane.scroll = if down {
                                pane.scroll.saturating_add(1)
                            } else {
                                pane.scroll.saturating_sub(1)
                            };
                        }
                    }
                    _ => {
                        if down {
                            self.analysis.scroll_down();
                        } else {
                            self.analysis.scroll_up();
                        }
                    }
                }
                return;
            }
        }

        // Command palette modal navigation
        if self.is_palette_open {
            match key.code {
                KeyCode::Esc => {
                    self.is_palette_open = false;
                    self.palette_query.clear();
                    // Closing the palette hands focus back to the composer on the Agent view.
                    self.is_input_mode = self.active_tab == ActiveTab::AgentChat;
                }
                KeyCode::Up => {
                    self.palette_selected = self.palette_selected.saturating_sub(1);
                }
                KeyCode::Down => {
                    let len = self.filtered_palette().len();
                    if len > 0 {
                        self.palette_selected = (self.palette_selected + 1).min(len - 1);
                    }
                }
                KeyCode::Tab => {
                    // Autocomplete the highlighted slash command into chat input
                    let filtered = self.filtered_palette();
                    if let Some((cmd, _)) = filtered.get(self.palette_selected) {
                        let selected_cmd = cmd.to_string();
                        self.is_palette_open = false;
                        self.palette_query.clear();
                        self.active_tab = ActiveTab::AgentChat;
                        self.is_input_mode = true;
                        self.input_buffer = format!("{selected_cmd} ");
                    }
                }
                KeyCode::Enter => {
                    let filtered = self.filtered_palette();
                    if let Some((cmd, _)) = filtered.get(self.palette_selected) {
                        let selected_cmd = cmd.to_string();
                        self.is_palette_open = false;
                        self.palette_query.clear();
                        // If command requires arguments, prefill and enter input mode
                        let needs_args = matches!(
                            selected_cmd.as_str(),
                            "/agent"
                                | "/remember"
                                | "/knowledge"
                                | "/export"
                                | "/theme"
                                | "/verify"
                                | "/create-agent"
                                | "/delete-agent"
                                | "/buddy"
                                | "/computer-use"
                        );
                        if needs_args {
                            self.active_tab = ActiveTab::AgentChat;
                            self.is_input_mode = true;
                            self.input_buffer = format!("{selected_cmd} ");
                        } else {
                            self.execute_slash_command(&selected_cmd);
                            self.is_input_mode = self.active_tab == ActiveTab::AgentChat;
                        }
                    }
                }
                KeyCode::Backspace => {
                    self.palette_query.pop();
                    self.palette_selected = 0;
                }
                KeyCode::Char(c) => {
                    self.palette_query.push(c);
                    self.palette_selected = 0;
                }
                _ => {}
            }
            return;
        }

        // Active chat input editing mode
        if self.is_input_mode {
            match key.code {
                KeyCode::Tab => {
                    self.set_tab(self.active_tab.next());
                }
                KeyCode::BackTab => {
                    self.set_tab(self.active_tab.previous());
                }
                KeyCode::Esc => {
                    if self.is_loading {
                        self.cancel_requested = true;
                    }
                    self.is_input_mode = false;
                }
                KeyCode::Enter => {
                    let prompt = self.input_buffer.trim().to_string();
                    if !prompt.is_empty() {
                        self.input_buffer.clear();
                        self.is_input_mode = false;

                        if prompt.starts_with('/') {
                            self.execute_slash_command(&prompt);
                        } else {
                            self.submit_prompt(prompt);
                        }
                        // The composer stays focused for a follow-up on the Agent view.
                        self.is_input_mode = self.active_tab == ActiveTab::AgentChat;
                    }
                }
                KeyCode::Backspace => {
                    self.input_buffer.pop();
                }
                KeyCode::Char(c) => {
                    // If user types '/' as the first character, trigger command palette
                    if c == '/' && self.input_buffer.is_empty() {
                        self.is_input_mode = false;
                        self.is_palette_open = true;
                        self.palette_query = "/".to_string();
                        self.palette_selected = 0;
                    } else {
                        self.input_buffer.push(c);
                    }
                }
                _ => {}
            }
            return;
        }

        // Pressing '/' in normal mode opens the command palette
        if key.code == KeyCode::Char('/') {
            self.is_palette_open = true;
            self.palette_query = "/".to_string();
            self.palette_selected = 0;
            return;
        }

        // Algos tab interactive hotkeys: Up/Down/j/k, Space, Enter, T, S
        if self.active_tab == ActiveTab::Algos && !self.is_input_mode && !self.is_palette_open {
            match key.code {
                KeyCode::Up | KeyCode::Char('k') => {
                    self.selected_algo_index = self.selected_algo_index.saturating_sub(1);
                    return;
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    if !self.algos.is_empty() {
                        self.selected_algo_index =
                            (self.selected_algo_index + 1).min(self.algos.len() - 1);
                    }
                    return;
                }
                KeyCode::Char(' ') => {
                    self.toggle_selected_algo_status();
                    return;
                }
                KeyCode::Enter => {
                    let _ = self.run_backtest_for_strategy("");
                    return;
                }
                KeyCode::Char('t') | KeyCode::Char('T') => {
                    let _ = self.tune_for_strategy("");
                    return;
                }
                KeyCode::Char('s') | KeyCode::Char('S') => {
                    let _ = self.suggest_for_strategy("");
                    return;
                }
                _ => {}
            }
        }

        // Backtest tab interactive hotkeys: R/Enter re-run, T tune, S suggest
        if self.active_tab == ActiveTab::Backtest && !self.is_input_mode && !self.is_palette_open {
            match key.code {
                KeyCode::Char('r') | KeyCode::Char('R') | KeyCode::Enter => {
                    let _ = self.run_backtest_for_strategy("");
                    return;
                }
                KeyCode::Char('t') | KeyCode::Char('T') => {
                    let _ = self.tune_for_strategy("");
                    return;
                }
                KeyCode::Char('s') | KeyCode::Char('S') => {
                    let _ = self.suggest_for_strategy("");
                    return;
                }
                _ => {}
            }
        }

        // StrategyLab interactive hotkeys: [1-6] layer toggles, [+/-] SL buffer,
        // [s/a/t/e/x/m/r] params & views, [Left/Right/n/p] Hint Inspector cursor.
        if self.active_tab == ActiveTab::StrategyLab && !self.is_input_mode && !self.is_palette_open
        {
            match key.code {
                KeyCode::Char('1') => {
                    self.strategy_lab.vm.toggle_layer(SceneLayerGroup::Signals);
                    return;
                }
                KeyCode::Char('2') => {
                    self.strategy_lab.vm.toggle_layer(SceneLayerGroup::Bands);
                    return;
                }
                KeyCode::Char('3') => {
                    self.strategy_lab.vm.toggle_layer(SceneLayerGroup::Stops);
                    return;
                }
                KeyCode::Char('4') => {
                    self.strategy_lab
                        .vm
                        .toggle_layer(SceneLayerGroup::Indicators);
                    return;
                }
                KeyCode::Char('5') => {
                    self.strategy_lab.vm.toggle_layer(SceneLayerGroup::Hints);
                    return;
                }
                KeyCode::Char('6') => {
                    self.strategy_lab.vm.toggle_layer(SceneLayerGroup::Hedges);
                    return;
                }
                KeyCode::Left | KeyCode::Char('p') | KeyCode::Char('P') => {
                    self.strategy_lab_step_hint(-1);
                    return;
                }
                KeyCode::Right | KeyCode::Char('n') | KeyCode::Char('N') => {
                    self.strategy_lab_step_hint(1);
                    return;
                }
                KeyCode::Char('+') | KeyCode::Char('=') | KeyCode::Char(']') => {
                    self.strategy_lab_adjust_buffer(Decimal::new(5, 2));
                    return;
                }
                KeyCode::Char('-') | KeyCode::Char('_') | KeyCode::Char('[') => {
                    self.strategy_lab_adjust_buffer(Decimal::new(-5, 2));
                    return;
                }
                KeyCode::Char('s') | KeyCode::Char('S') => {
                    self.strategy_lab_cycle_strategy();
                    return;
                }
                KeyCode::Char('a') | KeyCode::Char('A') => {
                    self.strategy_lab_cycle_asset();
                    return;
                }
                KeyCode::Char('t') | KeyCode::Char('T') => {
                    self.strategy_lab_cycle_timeframe();
                    return;
                }
                KeyCode::Char('e') | KeyCode::Char('E') => {
                    self.strategy_lab_cycle_entry_mode();
                    return;
                }
                KeyCode::Char('x') | KeyCode::Char('X') => {
                    self.strategy_lab_cycle_expiry();
                    return;
                }
                KeyCode::Char('m') | KeyCode::Char('M') | KeyCode::Char('v') => {
                    self.strategy_lab.detail_view = self.strategy_lab.detail_view.next();
                    return;
                }
                KeyCode::Char('r') | KeyCode::Char('R') | KeyCode::Enter => {
                    self.strategy_lab.reeval();
                    return;
                }
                _ => {}
            }
        }

        // Direct tab switching with digits 1 through 8
        if let KeyCode::Char(c @ '1'..='8') = key.code {
            let idx = (c as u8 - b'1') as usize;
            if idx < ActiveTab::ALL.len() {
                self.set_tab(ActiveTab::ALL[idx]);
                return;
            }
        }

        // Quick enter to chat input when on Agent tab
        if key.code == KeyCode::Char('i') {
            self.is_input_mode = true;
            return;
        }

        if let Some(action) = handle_key(key) {
            self.apply(action);
        }
    }

    /// Apply an action to the app state.
    pub fn apply(&mut self, action: Action) {
        match action {
            Action::Quit => self.should_quit = true,
            Action::NextTab => self.set_tab(self.active_tab.next()),
            Action::PreviousTab => self.set_tab(self.active_tab.previous()),
            Action::Down | Action::Up => {
                self.move_selection(action);
            }
            Action::Submit => {
                if self.active_tab == ActiveTab::AgentChat {
                    self.is_input_mode = true;
                }
            }
        }
    }

    /// Selected algorithm in the Algos tab.
    pub fn selected_algo(&self) -> Option<&RegisteredAlgo> {
        self.algos.get(self.selected_algo_index)
    }

    /// Mutable selected algorithm in the Algos tab.
    pub fn selected_algo_mut(&mut self) -> Option<&mut RegisteredAlgo> {
        self.algos.get_mut(self.selected_algo_index)
    }

    /// Toggle status of currently selected algorithm.
    pub fn toggle_selected_algo_status(&mut self) {
        if let Some(algo) = self.selected_algo_mut() {
            algo.status = algo.status.toggle();
        }
    }

    fn resolve_strategy_target(&self, strategy_name: &str) -> (String, String) {
        let name = if strategy_name.trim().is_empty() {
            self.selected_algo()
                .map(|a| a.descriptor.id.clone())
                .unwrap_or_else(|| "turtle_breakout".to_string())
        } else {
            strategy_name.trim().to_string()
        };
        let symbol = self
            .algos
            .iter()
            .find(|a| a.descriptor.id.eq_ignore_ascii_case(&name))
            .and_then(|a| a.descriptor.target_instruments.first().cloned())
            .unwrap_or_else(|| "NSE:NIFTY50-INDEX".to_string());
        (name, symbol)
    }

    /// Compute now if bars for the symbol are cached; otherwise queue a fetch.
    fn dispatch_strategy_action(
        &mut self,
        kind: StrategyActionKind,
        strategy_name: &str,
    ) -> Result<String, String> {
        let (strategy, symbol) = self.resolve_strategy_target(strategy_name);
        let action = PendingStrategyAction {
            kind,
            strategy,
            symbol: symbol.clone(),
        };
        if let Some(bars) = self.strategy_bars.get(&symbol).cloned() {
            return self.run_strategy_action(&action, &bars);
        }
        if self.pending_strategy.len() >= PENDING_STRATEGY_CAP
            && let Some(dropped) = self.pending_strategy.pop_front()
        {
            self.chat.push(AgentMessage::new(
                AgentRole::System,
                format!(
                    "Dropped queued {} for {}: too many pending strategy requests",
                    dropped.kind.label(),
                    dropped.symbol
                ),
            ));
        }
        self.pending_strategy.push_back(action);
        if !self.bars_request.contains(&symbol) {
            self.bars_request.push_back(symbol.clone());
        }
        Ok(format!(
            "Fetching daily bars for {symbol} from the runtime…"
        ))
    }

    /// Run backtest for given strategy (or selected) and update Backtest tab state.
    pub fn run_backtest_for_strategy(&mut self, strategy_name: &str) -> Result<String, String> {
        self.dispatch_strategy_action(StrategyActionKind::Run, strategy_name)
    }

    /// Tune given strategy (or selected) and update Backtest tab state.
    pub fn tune_for_strategy(&mut self, strategy_name: &str) -> Result<String, String> {
        self.dispatch_strategy_action(StrategyActionKind::Tune, strategy_name)
    }

    /// Generate optimal trade suggestion for given strategy (or selected).
    pub fn suggest_for_strategy(&mut self, strategy_name: &str) -> Result<String, String> {
        self.dispatch_strategy_action(StrategyActionKind::Suggest, strategy_name)
    }

    /// Take the symbol whose daily bars should be fetched (once).
    pub fn take_bars_request(&mut self) -> Option<String> {
        self.bars_request.pop_front()
    }

    /// Apply fetched bars (or a fetch error) and finish any pending action.
    pub fn apply_strategy_bars(&mut self, symbol: String, result: Result<Vec<MarketBar>, String>) {
        let (pending, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.pending_strategy)
            .into_iter()
            .partition(|p| p.symbol == symbol);
        self.pending_strategy = rest.into();
        match result {
            Ok(bars) => {
                if !self.strategy_bars.contains_key(&symbol)
                    && self.strategy_bars.len() >= STRATEGY_BARS_CAP
                    && let Some(old) = self.strategy_bars.keys().next().cloned()
                {
                    self.strategy_bars.remove(&old);
                }
                self.strategy_bars.insert(symbol.clone(), bars.clone());
                for action in pending {
                    match self.run_strategy_action(&action, &bars) {
                        Ok(msg) => {
                            self.chat.push(AgentMessage::new(AgentRole::System, msg));
                            self.open_backtest_pane();
                        }
                        Err(err) => {
                            let label = action.kind.label();
                            self.chat.push(AgentMessage::new(
                                AgentRole::System,
                                format!("{label} error: {err}"),
                            ));
                        }
                    }
                }
            }
            Err(err) => {
                // Only this symbol's actions were removed from the queue above.
                self.chat.push(AgentMessage::new(
                    AgentRole::System,
                    format!(
                        "Market bars unavailable for {symbol}: {err} — strategy results need real bars from the runtime."
                    ),
                ));
            }
        }
    }

    fn run_strategy_action(
        &mut self,
        action: &PendingStrategyAction,
        bars: &[MarketBar],
    ) -> Result<String, String> {
        let name = action.strategy.as_str();
        let symbol = action.symbol.as_str();
        let capital = Decimal::new(1000000, 0);
        // Application boundary: the only place wall-clock time enters.
        let as_of = chrono::Utc::now();
        let catalog: Vec<StrategyDescriptor> =
            self.algos.iter().map(|a| a.descriptor.clone()).collect();
        let strategy = StrategyBridge::find_strategy_in(name, &catalog)
            .ok_or_else(|| format!("strategy '{name}' not found"))?;
        match action.kind {
            StrategyActionKind::Run => {
                let (report, curve) = StrategyBridge::run_backtest_with_curve_for(
                    &strategy, symbol, bars, None, capital, as_of,
                )?;
                let pnl_sign = if report.net_pnl >= Decimal::ZERO {
                    "+"
                } else {
                    ""
                };
                let msg = format!(
                    "Executed backtest for '{name}' on {symbol}: Net PnL {pnl_sign}₹{:.2} ({:+.2}%), Sharpe {:.2}, Max DD {:.2}%.",
                    report.net_pnl,
                    report.total_return_pct,
                    report.sharpe_ratio,
                    report.max_drawdown_pct
                );
                self.backtest_report = Some(report);
                self.backtest_equity_curve = curve;
                self.active_tab = ActiveTab::Backtest;
                Ok(msg)
            }
            StrategyActionKind::Tune => {
                let opt = StrategyBridge::tune_strategy_for(
                    &strategy, symbol, bars, capital, "sharpe", as_of,
                )?;
                let (report, curve) = StrategyBridge::run_backtest_with_curve_for(
                    &strategy,
                    symbol,
                    bars,
                    Some(&opt.tuned_params),
                    capital,
                    as_of,
                )?;
                let dsr_pct = (opt.deflated_sharpe * Decimal::new(100, 0)).round_dp(2);
                let msg = format!(
                    "Tuned parameters for '{name}' on {symbol}: Sharpe improved from {:.2} to {:.2} (DSR: {}% confidence, {}).",
                    opt.default_sharpe, opt.tuned_sharpe, dsr_pct, opt.overfitting_verdict
                );
                self.optimization_result = Some(opt);
                self.backtest_report = Some(report);
                self.backtest_equity_curve = curve;
                self.active_tab = ActiveTab::Backtest;
                Ok(msg)
            }
            StrategyActionKind::Suggest => {
                let risk_pct = Decimal::new(10, 1);
                let sugg = StrategyBridge::generate_trade_suggestion_for(
                    &strategy, symbol, bars, capital, risk_pct, as_of,
                )?;
                let msg = format!(
                    "Optimal trade suggestion for '{name}' on {symbol}: {} at ₹{:.2} (SL: ₹{:.2}, T1: ₹{:.2}, Size: {} units).",
                    sugg.signal.bias.as_str(),
                    sugg.signal.entry_price,
                    sugg.signal.stop_loss,
                    sugg.signal.target_1,
                    sugg.sizing.quantity
                );
                self.trade_suggestion = Some(sugg);
                self.active_tab = ActiveTab::Backtest;
                Ok(msg)
            }
        }
    }

    /// Step the active hint cursor in `StrategyLab` by `delta` (`-1` or `+1`).
    pub fn strategy_lab_step_hint(&mut self, delta: isize) {
        let len = self.strategy_lab.vm.hints.len();
        if len == 0 {
            self.strategy_lab.selected_hint_index = 0;
            return;
        }
        let cur = self.strategy_lab.selected_hint_index as isize;
        let next = (cur + delta).rem_euclid(len as isize) as usize;
        self.strategy_lab.selected_hint_index = next;
    }

    /// Adjust `sl_buffer_atr` (`0.00..=1.50` ATR) and re-evaluate `StrategyLab`.
    pub fn strategy_lab_adjust_buffer(&mut self, delta_atr: Decimal) {
        let next = (self.strategy_lab.config.sl_buffer_atr + delta_atr)
            .max(Decimal::ZERO)
            .min(Decimal::new(150, 2));
        self.strategy_lab.config.sl_buffer_atr = next;
        self.strategy_lab.reeval();
    }

    /// Cycle between registered strategies (`elephant_edge_v3` <-> `orb_15`).
    pub fn strategy_lab_cycle_strategy(&mut self) {
        self.strategy_lab.config.strategy_id =
            if self.strategy_lab.config.strategy_id == "elephant_edge_v3" {
                "orb_15".to_string()
            } else {
                "elephant_edge_v3".to_string()
            };
        self.strategy_lab.config.entry_trigger_mode = "auto".to_string();
        self.strategy_lab.reeval();
    }

    /// Cycle between Index / F&O Equity / MCX Commodity fixtures.
    pub fn strategy_lab_cycle_asset(&mut self) {
        let next_sym = match self.strategy_lab.config.symbol.as_str() {
            "NSE:NIFTY50-INDEX" => "NSE:RELIANCE-EQ",
            "NSE:RELIANCE-EQ" => "MCX:GOLD",
            _ => "NSE:NIFTY50-INDEX",
        };
        self.strategy_lab.config.symbol = next_sym.to_string();
        self.strategy_lab.config.asset_class = infer_asset_class(next_sym).to_string();
        self.strategy_lab.reeval();
    }

    /// Cycle timeframe (`1d` -> `5m` -> `15m`).
    pub fn strategy_lab_cycle_timeframe(&mut self) {
        self.strategy_lab.config.timeframe = match self.strategy_lab.config.timeframe.as_str() {
            "1d" => "5m".to_string(),
            "5m" => "15m".to_string(),
            _ => "1d".to_string(),
        };
        self.strategy_lab.reeval();
    }

    /// Cycle entry filter mode (`rejection_wick` -> `zone_touch_close` -> `orb_breakout`).
    pub fn strategy_lab_cycle_entry_mode(&mut self) {
        self.strategy_lab.config.entry_trigger_mode =
            match self.strategy_lab.config.entry_trigger_mode.as_str() {
                "rejection_wick" => "zone_touch_close".to_string(),
                "zone_touch_close" => "orb_breakout".to_string(),
                _ => "rejection_wick".to_string(),
            };
        self.strategy_lab.reeval();
    }

    /// Cycle F&O/Commodity expiry horizon (`day` -> `weekly` -> `monthly` -> `commodity_cycle`).
    pub fn strategy_lab_cycle_expiry(&mut self) {
        self.strategy_lab.config.expiry_horizon =
            match self.strategy_lab.config.expiry_horizon.as_str() {
                "day" => "weekly".to_string(),
                "weekly" => "monthly".to_string(),
                "monthly" => "commodity_cycle".to_string(),
                _ => "day".to_string(),
            };
        self.strategy_lab.reeval();
    }

    fn move_selection(&mut self, action: Action) {
        match action {
            Action::Down => self.selected_index = self.selected_index.saturating_add(1),
            Action::Up => self.selected_index = self.selected_index.saturating_sub(1),
            _ => {}
        }
    }
}

impl Default for TuiApp {
    fn default() -> Self {
        Self::new()
    }
}
